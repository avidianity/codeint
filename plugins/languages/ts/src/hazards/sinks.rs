use std::collections::HashSet;

use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, CallExpression, Expression, JSXAttribute,
    JSXAttributeName, JSXAttributeValue, JSXExpression, SimpleAssignmentTarget,
};
use oxc_span::{GetSpan, Span};

use super::expr::{
    arg_expr, callee_parts, identifier_name, is_numeric_literal, is_sanitizer_call,
    is_string_literal_like, member_property_name, object_property_value, string_literal_value,
    unwrap_expr,
};
use super::sensitive::{call_logs_sensitive_data, is_logger_call};
use super::taint::{
    ScopeState, is_dynamic_sql_string, is_fixed_origin_template, is_fixed_relative_path_template,
    is_path_expr_guarded, is_request_derived,
};

const AXIOS_METHODS: &[&str] = &[
    "get", "post", "put", "patch", "delete", "head", "options", "request",
];
const HTTP_METHODS: &[&str] = &["request", "get"];
const RAW_SQL_ALWAYS_METHODS: &[&str] = &[
    "$queryRawUnsafe",
    "$executeRawUnsafe",
    "queryRawUnsafe",
    "executeRawUnsafe",
];
const RAW_SQL_GENERIC_METHODS: &[&str] = &[
    "query", "execute", "exec", "prepare", "unsafe", "all", "get", "run",
];
const FS_PATH_METHODS: &[&str] = &[
    "readFile",
    "readFileSync",
    "writeFile",
    "writeFileSync",
    "appendFile",
    "appendFileSync",
    "open",
    "openSync",
    "createReadStream",
    "createWriteStream",
    "unlink",
    "unlinkSync",
    "rm",
    "rmSync",
    "rmdir",
    "rmdirSync",
    "mkdir",
    "mkdirSync",
    "readdir",
    "readdirSync",
    "stat",
    "statSync",
    "lstat",
    "lstatSync",
    "access",
    "accessSync",
    "copyFile",
    "copyFileSync",
    "rename",
    "renameSync",
    "realpath",
    "realpathSync",
    "chmod",
    "chmodSync",
    "existsSync",
];
const REDIRECT_RECEIVERS: &[&str] = &[
    "res",
    "response",
    "reply",
    "ctx",
    "c",
    "NextResponse",
    "Response",
];

#[derive(Default)]
pub(super) struct ImportedSinks {
    pub(super) fs_names: HashSet<String>,
    pub(super) path_names: HashSet<String>,
}

pub(super) fn check_call(
    call: &CallExpression<'_>,
    imports: &ImportedSinks,
    state: &ScopeState,
    hits: &mut Vec<(Span, &'static str)>,
) {
    let span = call.span();
    if is_ssrf_call(call, state) {
        hits.push((span, "ssrf-request-url"));
    }
    if is_raw_sql_call(call, state) {
        hits.push((span, "raw-sql-interpolation"));
    }
    if is_path_traversal_call(call, imports, state) {
        hits.push((span, "path-traversal-sink"));
    }
    if is_open_redirect_call(call, state) {
        hits.push((span, "open-redirect"));
    }
    if is_logger_call(call) && call_logs_sensitive_data(call) {
        hits.push((span, "sensitive-data-in-log"));
    }
}

pub(super) fn check_assignment(
    assign: &AssignmentExpression<'_>,
    state: &ScopeState,
    hits: &mut Vec<(Span, &'static str)>,
) {
    let rhs = unwrap_expr(&assign.right);
    if is_html_assignment_target(&assign.left)
        && !is_string_literal_like(rhs)
        && !is_sanitizer_call(rhs)
    {
        hits.push((assign.span(), "dangerous-html"));
    }
    if !state.has_redirect_guard
        && is_location_assignment_target(&assign.left)
        && is_unvalidated_redirect_target(rhs, state)
    {
        hits.push((assign.span(), "open-redirect"));
    }
}

pub(super) fn check_jsx_attribute(attr: &JSXAttribute<'_>, hits: &mut Vec<(Span, &'static str)>) {
    let JSXAttributeName::Identifier(ident) = &attr.name else {
        return;
    };
    if ident.name.as_str() != "dangerouslySetInnerHTML" {
        return;
    }
    let Some(JSXAttributeValue::ExpressionContainer(container)) = &attr.value else {
        return;
    };
    let Some(expr) = container.expression.as_expression() else {
        if !matches!(container.expression, JSXExpression::EmptyExpression(_)) {
            hits.push((attr.span(), "dangerous-html"));
        }
        return;
    };
    let expr = unwrap_expr(expr);
    if let Some(html_val) = object_property_value(expr, "__html") {
        if !is_string_literal_like(html_val) && !is_sanitizer_call(html_val) {
            hits.push((attr.span(), "dangerous-html"));
        }
        return;
    }
    hits.push((attr.span(), "dangerous-html"));
}

fn is_ssrf_call(call: &CallExpression<'_>, state: &ScopeState) -> bool {
    let (receiver, method) = callee_parts(&call.callee);
    let Some(first) = call.arguments.first().and_then(arg_expr) else {
        return false;
    };
    match (receiver, method) {
        (None | Some("globalThis" | "window"), Some("fetch")) => {
            is_unvalidated_ssrf_url(first, state)
        }
        (None, Some("axios")) => {
            is_unvalidated_ssrf_url(first, state)
                || object_property_value(first, "url")
                    .is_some_and(|url| is_unvalidated_ssrf_url(url, state))
        }
        (Some("axios"), Some(m)) if AXIOS_METHODS.contains(&m) => {
            is_unvalidated_ssrf_url(first, state)
        }
        (Some("http" | "https"), Some(m)) if HTTP_METHODS.contains(&m) => {
            is_unvalidated_ssrf_url(first, state) || has_tainted_http_host(first, state)
        }
        _ => false,
    }
}

fn has_tainted_http_host(expr: &Expression<'_>, state: &ScopeState) -> bool {
    ["host", "hostname", "href", "url"].iter().any(|key| {
        object_property_value(expr, key).is_some_and(|val| is_unvalidated_ssrf_url(val, state))
    })
}

fn is_unvalidated_ssrf_url(expr: &Expression<'_>, state: &ScopeState) -> bool {
    !is_fixed_origin_template(expr) && is_request_derived(expr, &state.request_tainted)
}

fn is_raw_sql_call(call: &CallExpression<'_>, state: &ScopeState) -> bool {
    let (receiver, method) = callee_parts(&call.callee);
    let Some(method) = method else {
        return false;
    };
    let Some(first) = call.arguments.first().and_then(arg_expr) else {
        return false;
    };
    let is_always_sql = RAW_SQL_ALWAYS_METHODS.contains(&method)
        || (method == "raw" && matches!(receiver, Some("sql" | "knex" | "db" | "Prisma")));
    if is_always_sql {
        return is_dynamic_sql_string(first, false)
            || identifier_name(first).is_some_and(|name| state.sql_dynamic.contains(name));
    }
    if RAW_SQL_GENERIC_METHODS.contains(&method) {
        return is_dynamic_sql_string(first, true)
            || identifier_name(first).is_some_and(|name| state.sql_dynamic.contains(name));
    }
    false
}

fn is_path_traversal_call(
    call: &CallExpression<'_>,
    imports: &ImportedSinks,
    state: &ScopeState,
) -> bool {
    if state.has_path_guard.has_body_wide_guard
        || state
            .has_path_guard
            .guarded_call_spans
            .contains(&call.span())
    {
        return false;
    }
    let (receiver, Some(method)) = callee_parts(&call.callee) else {
        return false;
    };
    is_fs_or_send_file_sink(call, receiver, method, imports, state)
        || is_path_join_sink(call, receiver, method, imports, state)
}

fn is_fs_or_send_file_sink(
    call: &CallExpression<'_>,
    receiver: Option<&str>,
    method: &str,
    imports: &ImportedSinks,
    state: &ScopeState,
) -> bool {
    let is_fs_call = FS_PATH_METHODS.contains(&method)
        && (matches!(receiver, Some("fs" | "fsPromises" | "promises"))
            || (receiver.is_none() && imports.fs_names.contains(method)));
    if is_fs_call {
        let check_second = matches!(
            method,
            "copyFile" | "copyFileSync" | "rename" | "renameSync"
        );
        return arg_is_unguarded_tainted_path(call, 0, state)
            || (check_second && arg_is_unguarded_tainted_path(call, 1, state));
    }
    matches!(method, "sendFile" | "download")
        && matches!(receiver, Some("res" | "response" | "reply"))
        && arg_is_unguarded_tainted_path(call, 0, state)
}

fn is_path_join_sink(
    call: &CallExpression<'_>,
    receiver: Option<&str>,
    method: &str,
    imports: &ImportedSinks,
    state: &ScopeState,
) -> bool {
    let is_path_join = matches!(method, "join" | "resolve")
        && (receiver == Some("path")
            || (receiver.is_none() && imports.path_names.contains(method)));
    is_path_join
        && call
            .arguments
            .iter()
            .filter_map(arg_expr)
            .any(|arg| is_unguarded_tainted_path(arg, state))
}

fn arg_is_unguarded_tainted_path(
    call: &CallExpression<'_>,
    index: usize,
    state: &ScopeState,
) -> bool {
    call.arguments
        .get(index)
        .and_then(arg_expr)
        .is_some_and(|arg| is_unguarded_tainted_path(arg, state))
}

fn is_unguarded_tainted_path(expr: &Expression<'_>, state: &ScopeState) -> bool {
    is_request_derived(expr, &state.request_tainted) && !is_path_expr_guarded(expr, state)
}

fn is_open_redirect_call(call: &CallExpression<'_>, state: &ScopeState) -> bool {
    if state.has_redirect_guard {
        return false;
    }
    let (receiver, Some(method)) = callee_parts(&call.callee) else {
        return false;
    };
    is_redirect_method_call(call, receiver, method, state)
        || is_location_redirect_call(call, receiver, method, state)
}

fn is_redirect_method_call(
    call: &CallExpression<'_>,
    receiver: Option<&str>,
    method: &str,
    state: &ScopeState,
) -> bool {
    if method != "redirect" || !receiver.is_none_or(|r| REDIRECT_RECEIVERS.contains(&r)) {
        return false;
    }
    let has_status = call.arguments.len() >= 2
        && call
            .arguments
            .first()
            .and_then(arg_expr)
            .is_some_and(is_numeric_literal);
    redirect_arg_is_unvalidated(call, usize::from(has_status), state)
}

fn is_location_redirect_call(
    call: &CallExpression<'_>,
    receiver: Option<&str>,
    method: &str,
    state: &ScopeState,
) -> bool {
    if matches!(method, "setHeader" | "header")
        && matches!(receiver, Some("res" | "response" | "reply" | "ctx" | "c"))
        && call
            .arguments
            .first()
            .and_then(arg_expr)
            .and_then(string_literal_value)
            .is_some_and(|name| name.eq_ignore_ascii_case("location"))
    {
        return redirect_arg_is_unvalidated(call, 1, state);
    }
    let is_direct_location = (method == "location" && matches!(receiver, Some("res" | "response")))
        || (matches!(method, "assign" | "replace") && receiver == Some("location"));
    is_direct_location && redirect_arg_is_unvalidated(call, 0, state)
}

fn redirect_arg_is_unvalidated(
    call: &CallExpression<'_>,
    index: usize,
    state: &ScopeState,
) -> bool {
    call.arguments
        .get(index)
        .and_then(arg_expr)
        .is_some_and(|arg| is_unvalidated_redirect_target(arg, state))
}

fn is_unvalidated_redirect_target(expr: &Expression<'_>, state: &ScopeState) -> bool {
    !is_fixed_relative_path_template(expr)
        && !is_fixed_origin_template(expr)
        && is_request_derived(expr, &state.request_tainted)
}

fn is_html_assignment_target(target: &AssignmentTarget<'_>) -> bool {
    match target {
        AssignmentTarget::StaticMemberExpression(member) => {
            matches!(member.property.name.as_str(), "innerHTML" | "outerHTML")
        }
        AssignmentTarget::ComputedMemberExpression(member) => {
            matches!(
                string_literal_value(&member.expression),
                Some("innerHTML" | "outerHTML")
            )
        }
        _ => false,
    }
}

fn is_location_assignment_target(target: &AssignmentTarget<'_>) -> bool {
    let Some(simple) = target.as_simple_assignment_target() else {
        return false;
    };
    match simple {
        SimpleAssignmentTarget::StaticMemberExpression(member) => {
            let prop = member.property.name.as_str();
            let obj = unwrap_expr(&member.object);
            (prop == "location" && identifier_name(obj) == Some("window"))
                || (prop == "href"
                    && (identifier_name(obj) == Some("location")
                        || member_property_name(obj).is_some_and(|(_, inner)| inner == "location")))
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use oxc_allocator::Allocator;
    use oxc_parser::Parser;
    use oxc_span::SourceType;

    use crate::functions::CodeLines;
    use crate::hazards::evaluate;

    fn hazard_rules(source: &str) -> Vec<String> {
        let allocator = Allocator::default();
        let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
        assert!(parsed.diagnostics.is_empty());
        let lines = CodeLines::new(source);
        evaluate(&parsed.program, &lines)
            .expect("evaluate hazards")
            .into_iter()
            .map(|hit| hit.rule)
            .collect()
    }

    #[test]
    fn unrelated_starts_with_does_not_suppress_path_traversal_sink() {
        let source = r#"
import fs from "node:fs";
export function handler(req: any) {
  if (req.headers.accept.startsWith("image/")) {
    return fs.readFileSync(req.query.file, "utf8");
  }
  return "";
}
"#;
        assert_eq!(hazard_rules(source), vec!["path-traversal-sink".to_owned()]);
    }

    #[test]
    fn receiver_matched_starts_with_still_suppresses_path_traversal_sink() {
        let source = r#"
import fs from "node:fs";
import path from "node:path";
export function handler(req: any) {
  const baseDir = "/srv/uploads";
  const resolved = path.resolve(baseDir, req.query.file);
  if (!resolved.startsWith(baseDir)) {
    return "";
  }
  return fs.readFileSync(resolved, "utf8");
}
"#;
        assert!(hazard_rules(source).is_empty());
    }
}
