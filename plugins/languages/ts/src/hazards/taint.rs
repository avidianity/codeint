use std::collections::HashSet;

use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, BinaryOperator, BindingPattern, CallExpression,
    Expression, FunctionBody, ObjectPropertyKind, TemplateLiteral, VariableDeclarator,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::{GetSpan, Span};

use super::expr::{
    arg_expr, callee_parts, identifier_name, is_string_literal_like, member_property_name,
    string_literal_value, unwrap_expr,
};

const REQUEST_ROOTS: &[&str] = &["req", "request", "ctx", "event"];
const REQUEST_PROPS: &[&str] = &[
    "query",
    "params",
    "body",
    "headers",
    "cookies",
    "url",
    "originalUrl",
    "path",
    "hostname",
    "ip",
    "searchParams",
    "nextUrl",
];
const REQUEST_METHODS: &[&str] = &[
    "query", "param", "header", "get", "json", "text", "formData", "valid",
];

#[derive(Default, Clone)]
pub(super) struct PathGuard {
    pub(super) has_body_wide_guard: bool,
    pub(super) starts_with_receivers: HashSet<String>,
    pub(super) guarded_call_spans: HashSet<Span>,
}

#[derive(Default, Clone)]
pub(super) struct ScopeState {
    pub(super) request_tainted: HashSet<String>,
    pub(super) sql_dynamic: HashSet<String>,
    pub(super) has_path_guard: PathGuard,
    pub(super) has_redirect_guard: bool,
}

pub(super) fn scan_body_guards(body: &FunctionBody<'_>) -> (PathGuard, bool) {
    let mut scanner = GuardScanner::default();
    scanner.visit_function_body(body);
    let mut guarded_call_spans = scanner.guarded_call_spans;
    for (var_name, span) in scanner.var_path_calls {
        if scanner.starts_with_receivers.contains(&var_name) {
            guarded_call_spans.insert(span);
        }
    }
    let path_guard = PathGuard {
        has_body_wide_guard: scanner.has_path_relative || scanner.has_dotdot_check,
        starts_with_receivers: scanner.starts_with_receivers,
        guarded_call_spans,
    };
    let redirect_guard =
        scanner.has_double_slash_check || scanner.has_origin_check || scanner.has_allowlist_check;
    (path_guard, redirect_guard)
}

pub(super) fn expr_guard_key(expr: &Expression<'_>) -> Option<String> {
    let expr = unwrap_expr(expr);
    if let Some(ident) = identifier_name(expr) {
        return Some(ident.to_owned());
    }
    if let Some((obj, prop)) = member_property_name(expr) {
        let prefix = expr_guard_key(obj)?;
        return Some(format!("{prefix}.{prop}"));
    }
    None
}

pub(super) fn is_path_expr_guarded(expr: &Expression<'_>, state: &ScopeState) -> bool {
    if state.has_path_guard.has_body_wide_guard {
        return true;
    }
    let expr = unwrap_expr(expr);
    if expr_guard_key(expr)
        .is_some_and(|key| state.has_path_guard.starts_with_receivers.contains(&key))
    {
        return true;
    }
    match expr {
        Expression::CallExpression(call) => {
            if state
                .has_path_guard
                .guarded_call_spans
                .contains(&call.span())
            {
                return true;
            }
            let (receiver, method) = callee_parts(&call.callee);
            if matches!(method, Some("join" | "resolve" | "normalize"))
                && matches!(receiver, None | Some("path"))
            {
                return call
                    .arguments
                    .iter()
                    .filter_map(arg_expr)
                    .filter(|arg| is_request_derived(arg, &state.request_tainted))
                    .all(|arg| is_path_expr_guarded(arg, state));
            }
            false
        }
        Expression::TemplateLiteral(template) => template
            .expressions
            .iter()
            .filter(|item| is_request_derived(item, &state.request_tainted))
            .all(|item| is_path_expr_guarded(item, state)),
        Expression::BinaryExpression(bin) if bin.operator == BinaryOperator::Addition => {
            let left_ok = !is_request_derived(&bin.left, &state.request_tainted)
                || is_path_expr_guarded(&bin.left, state);
            let right_ok = !is_request_derived(&bin.right, &state.request_tainted)
                || is_path_expr_guarded(&bin.right, state);
            left_ok && right_ok
        }
        _ => false,
    }
}

#[derive(Default)]
struct GuardScanner {
    starts_with_receivers: HashSet<String>,
    guarded_call_spans: HashSet<Span>,
    var_path_calls: Vec<(String, Span)>,
    has_path_relative: bool,
    has_dotdot_check: bool,
    has_double_slash_check: bool,
    has_origin_check: bool,
    has_allowlist_check: bool,
}

impl GuardScanner {
    fn first_string_arg<'a>(call: &'a CallExpression<'a>) -> Option<&'a str> {
        call.arguments
            .first()
            .and_then(arg_expr)
            .and_then(string_literal_value)
    }

    fn record_starts_with(&mut self, call: &CallExpression<'_>) {
        if let Some((obj, _)) = member_property_name(&call.callee) {
            if let Some(key) = expr_guard_key(obj) {
                self.starts_with_receivers.insert(key);
            }
            if let Expression::CallExpression(inner_call) = unwrap_expr(obj) {
                self.guarded_call_spans.insert(inner_call.span());
                for arg in &inner_call.arguments {
                    if let Some(arg_e) = arg_expr(arg)
                        && let Some(key) = expr_guard_key(arg_e)
                    {
                        self.starts_with_receivers.insert(key);
                    }
                }
            }
        }
        if Self::first_string_arg(call) == Some("//") {
            self.has_double_slash_check = true;
        }
    }

    fn record_var_path_call(&mut self, var_name: &str, rhs: &Expression<'_>) {
        if let Expression::CallExpression(call) = unwrap_expr(rhs) {
            let (_, method) = callee_parts(&call.callee);
            if matches!(method, Some("join" | "resolve" | "normalize")) {
                self.var_path_calls.push((var_name.to_owned(), call.span()));
            }
        }
    }

    fn record_includes_or_has(
        &mut self,
        call: &CallExpression<'_>,
        receiver: Option<&str>,
        method: &str,
    ) {
        if method == "includes" && Self::first_string_arg(call) == Some("..") {
            self.has_dotdot_check = true;
        }
        if receiver.is_some_and(is_allowlist_name) {
            self.has_allowlist_check = true;
        }
    }
}

fn is_allowlist_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("allow") || lower.contains("safe") || lower.contains("whitelist")
}

impl<'a> Visit<'a> for GuardScanner {
    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        if let Some(init) = &decl.init
            && let BindingPattern::BindingIdentifier(ident) = &decl.id
        {
            self.record_var_path_call(ident.name.as_str(), init);
        }
        walk::walk_variable_declarator(self, decl);
    }

    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'a>) {
        if let AssignmentTarget::AssignmentTargetIdentifier(ident) = &assign.left {
            self.record_var_path_call(ident.name.as_str(), &assign.right);
        }
        walk::walk_assignment_expression(self, assign);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let (receiver, method) = callee_parts(&call.callee);
        match method {
            Some("startsWith") => self.record_starts_with(call),
            Some("relative") if receiver == Some("path") => self.has_path_relative = true,
            Some(m @ ("includes" | "has")) => self.record_includes_or_has(call, receiver, m),
            _ => {}
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_binary_expression(&mut self, expr: &oxc_ast::ast::BinaryExpression<'a>) {
        if matches!(
            expr.operator,
            BinaryOperator::StrictEquality
                | BinaryOperator::Equality
                | BinaryOperator::StrictInequality
                | BinaryOperator::Inequality
        ) && (mentions_origin(&expr.left) || mentions_origin(&expr.right))
        {
            self.has_origin_check = true;
        }
        walk::walk_binary_expression(self, expr);
    }
}

fn mentions_origin(expr: &Expression<'_>) -> bool {
    member_property_name(expr).is_some_and(|(_, prop)| prop == "origin" || prop == "host")
}

pub(super) fn is_request_derived(expr: &Expression<'_>, tainted: &HashSet<String>) -> bool {
    let expr = unwrap_expr(expr);
    if is_basename_sanitized(expr) {
        return false;
    }
    match expr {
        Expression::Identifier(ident) => tainted.contains(ident.name.as_str()),
        Expression::StaticMemberExpression(_)
        | Expression::ComputedMemberExpression(_)
        | Expression::ChainExpression(_) => is_request_member(expr, tainted),
        Expression::CallExpression(call) => is_request_call(call, tainted),
        other => is_compound_request_derived(other, tainted),
    }
}

fn is_compound_request_derived(expr: &Expression<'_>, tainted: &HashSet<String>) -> bool {
    match expr {
        Expression::TemplateLiteral(template) => template
            .expressions
            .iter()
            .any(|item| is_request_derived(item, tainted)),
        Expression::BinaryExpression(bin) => {
            bin.operator == BinaryOperator::Addition
                && (is_request_derived(&bin.left, tainted)
                    || is_request_derived(&bin.right, tainted))
        }
        Expression::LogicalExpression(logical) => {
            is_request_derived(&logical.left, tainted)
                || is_request_derived(&logical.right, tainted)
        }
        Expression::ConditionalExpression(cond) => {
            is_request_derived(&cond.consequent, tainted)
                || is_request_derived(&cond.alternate, tainted)
        }
        Expression::ObjectExpression(obj) => is_object_request_derived(obj, tainted),
        _ => false,
    }
}

fn is_object_request_derived(
    obj: &oxc_ast::ast::ObjectExpression<'_>,
    tainted: &HashSet<String>,
) -> bool {
    obj.properties.iter().any(|prop| match prop {
        ObjectPropertyKind::ObjectProperty(entry) => is_request_derived(&entry.value, tainted),
        ObjectPropertyKind::SpreadProperty(spread) => is_request_derived(&spread.argument, tainted),
    })
}

fn is_request_member(expr: &Expression<'_>, tainted: &HashSet<String>) -> bool {
    let Some((obj, prop)) = member_property_name(expr) else {
        return false;
    };
    is_direct_request_member(obj, prop) || is_request_derived(obj, tainted)
}

fn is_direct_request_member(obj: &Expression<'_>, prop: &str) -> bool {
    if prop == "searchParams" {
        return true;
    }
    if matches!(prop, "search" | "hash")
        && member_property_name(obj).is_some_and(|(_, p)| p == "location")
    {
        return true;
    }
    let Some(root) = identifier_name(obj) else {
        return false;
    };
    (REQUEST_ROOTS.contains(&root) && REQUEST_PROPS.contains(&prop))
        || (root == "location" && matches!(prop, "search" | "hash" | "href"))
        || (root == "c" && prop == "req")
}

fn is_request_call(call: &CallExpression<'_>, tainted: &HashSet<String>) -> bool {
    let (receiver, method) = callee_parts(&call.callee);
    if matches!(
        method,
        Some("String" | "decodeURIComponent" | "decodeURI" | "encodeURIComponent" | "encodeURI")
    ) {
        return any_arg_request_derived(call, tainted);
    }
    let Some((obj, prop)) = member_property_name(&call.callee) else {
        return false;
    };
    is_request_member_call(call, receiver, obj, prop, tainted)
}

fn is_request_member_call(
    call: &CallExpression<'_>,
    receiver: Option<&str>,
    obj: &Expression<'_>,
    prop: &str,
    tainted: &HashSet<String>,
) -> bool {
    if REQUEST_METHODS.contains(&prop) {
        let is_root = identifier_name(obj)
            .is_some_and(|root| REQUEST_ROOTS.contains(&root) || root == "searchParams");
        return is_root || is_request_derived(obj, tainted);
    }
    if matches!(
        prop,
        "trim" | "toString" | "toLowerCase" | "toUpperCase" | "slice"
    ) {
        return is_request_derived(obj, tainted);
    }
    matches!(prop, "join" | "resolve")
        && receiver == Some("path")
        && any_arg_request_derived(call, tainted)
}

fn any_arg_request_derived(call: &CallExpression<'_>, tainted: &HashSet<String>) -> bool {
    call.arguments
        .iter()
        .filter_map(arg_expr)
        .any(|arg| is_request_derived(arg, tainted))
}

pub(super) fn is_basename_sanitized(expr: &Expression<'_>) -> bool {
    let Expression::CallExpression(call) = unwrap_expr(expr) else {
        return false;
    };
    let (receiver, method) = callee_parts(&call.callee);
    method == Some("basename") && matches!(receiver, None | Some("path"))
}

pub(super) fn is_fixed_origin_template(expr: &Expression<'_>) -> bool {
    let Expression::TemplateLiteral(template) = unwrap_expr(expr) else {
        return false;
    };
    first_quasi(template).is_some_and(has_fixed_origin_prefix)
}

fn has_fixed_origin_prefix(prefix: &str) -> bool {
    let rest = prefix
        .strip_prefix("https://")
        .or_else(|| prefix.strip_prefix("http://"));
    let Some(after_scheme) = rest else {
        return false;
    };
    let Some(slash_or_query) = after_scheme.find(['/', '?']) else {
        return false;
    };
    slash_or_query > 0
}

pub(super) fn is_fixed_relative_path_template(expr: &Expression<'_>) -> bool {
    let Expression::TemplateLiteral(template) = unwrap_expr(expr) else {
        return false;
    };
    let Some(prefix) = first_quasi(template) else {
        return false;
    };
    let Some(rest) = prefix.strip_prefix('/') else {
        return false;
    };
    rest.starts_with(|ch: char| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
}

fn first_quasi<'a>(template: &'a TemplateLiteral<'a>) -> Option<&'a str> {
    template
        .quasis
        .first()
        .and_then(|quasi| quasi.value.cooked)
        .and_then(|cooked| cooked.as_str())
}

pub(super) fn is_dynamic_sql_string(expr: &Expression<'_>, require_sql_keyword: bool) -> bool {
    match unwrap_expr(expr) {
        Expression::TemplateLiteral(template) if !template.expressions.is_empty() => {
            !require_sql_keyword || template_contains_sql_keyword(template)
        }
        Expression::BinaryExpression(bin) if bin.operator == BinaryOperator::Addition => {
            let mut has_literal = false;
            let mut has_dynamic = false;
            let mut has_sql_keyword = false;
            collect_concat_parts(
                expr,
                &mut has_literal,
                &mut has_dynamic,
                &mut has_sql_keyword,
            );
            has_literal && has_dynamic && (!require_sql_keyword || has_sql_keyword)
        }
        _ => false,
    }
}

fn template_contains_sql_keyword(template: &TemplateLiteral<'_>) -> bool {
    template.quasis.iter().any(|quasi| {
        quasi
            .value
            .cooked
            .and_then(|cooked| cooked.as_str())
            .is_some_and(contains_sql_keyword)
    })
}

fn collect_concat_parts(
    expr: &Expression<'_>,
    has_literal: &mut bool,
    has_dynamic: &mut bool,
    has_sql_keyword: &mut bool,
) {
    let expr = unwrap_expr(expr);
    if let Expression::BinaryExpression(bin) = expr
        && bin.operator == BinaryOperator::Addition
    {
        collect_concat_parts(&bin.left, has_literal, has_dynamic, has_sql_keyword);
        collect_concat_parts(&bin.right, has_literal, has_dynamic, has_sql_keyword);
        return;
    }
    if let Some(text) = string_literal_value(expr) {
        *has_literal = true;
        if contains_sql_keyword(text) {
            *has_sql_keyword = true;
        }
    } else if !is_string_literal_like(expr) {
        *has_dynamic = true;
    }
}

fn contains_sql_keyword(text: &str) -> bool {
    let upper = text.to_ascii_uppercase();
    [
        "SELECT ",
        "INSERT ",
        "UPDATE ",
        "DELETE ",
        "DROP ",
        "ALTER ",
        "CREATE ",
        "TRUNCATE ",
        "WITH ",
        " FROM ",
        " WHERE ",
        " INTO ",
        " SET ",
        " VALUES",
    ]
    .iter()
    .any(|kw| upper.contains(kw))
}
