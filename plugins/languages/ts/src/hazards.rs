mod expr;
mod sensitive;
mod sfc_html;
mod sinks;
mod taint;

use std::collections::BTreeSet;

use codeint_model::language::{HazardLine, LowerError};
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, CallExpression, FunctionBody, ImportDeclaration,
    ImportDeclarationSpecifier, JSXAttribute, Program, VariableDeclarator,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::Span;

use crate::declarations::collect_binding_names;
use crate::functions::CodeLines;

use self::expr::unwrap_expr;
use self::sinks::{ImportedSinks, check_assignment, check_call, check_jsx_attribute};
use self::taint::{ScopeState, is_dynamic_sql_string, is_request_derived, scan_body_guards};

pub const TS_HAZARD_RULES: &[&str] = &[
    "ssrf-request-url",
    "raw-sql-interpolation",
    "path-traversal-sink",
    "open-redirect",
    "dangerous-html",
    "sensitive-data-in-log",
];

pub fn hazard_line_rules() -> impl Iterator<Item = &'static str> {
    TS_HAZARD_RULES.iter().copied()
}

pub(crate) fn evaluate(
    program: &Program<'_>,
    code_lines: &CodeLines,
) -> Result<Vec<HazardLine>, LowerError> {
    let imports = collect_imported_sinks(program);
    let mut visitor = HazardVisitor {
        imports,
        scopes: vec![ScopeState::default()],
        hits: Vec::new(),
    };
    visitor.visit_program(program);

    let mut deduped: BTreeSet<(usize, &'static str)> = BTreeSet::new();
    for (span, rule) in visitor.hits {
        if let Some(first_line) = code_lines.source_line_indexes_in(span).next() {
            deduped.insert((first_line, rule));
        }
    }
    deduped
        .into_iter()
        .map(|(line_index, rule)| {
            Ok(HazardLine {
                line: u32::try_from(line_index + 1).map_err(|_| LowerError::TooLarge)?,
                rule: rule.to_owned(),
            })
        })
        .collect()
}

pub(crate) fn evaluate_sfc_markup(path: &str, text: &str) -> Vec<HazardLine> {
    sfc_html::evaluate_sfc_markup(path, text)
}

fn collect_imported_sinks(program: &Program<'_>) -> ImportedSinks {
    let mut collector = ImportSinkCollector::default();
    collector.visit_program(program);
    collector.imports
}

#[derive(Default)]
struct ImportSinkCollector {
    imports: ImportedSinks,
}

impl<'a> Visit<'a> for ImportSinkCollector {
    fn visit_import_declaration(&mut self, declaration: &ImportDeclaration<'a>) {
        let Some(source) = declaration.source.value.as_str() else {
            return;
        };
        let is_fs = matches!(
            source,
            "fs" | "node:fs" | "fs/promises" | "node:fs/promises"
        );
        let is_path = matches!(source, "path" | "node:path" | "path/posix" | "path/win32");
        if !is_fs && !is_path {
            return;
        }
        let Some(specifiers) = &declaration.specifiers else {
            return;
        };
        for specifier in specifiers {
            if let ImportDeclarationSpecifier::ImportSpecifier(named) = specifier {
                let local = named.local.name.as_str().to_owned();
                if is_fs {
                    self.imports.fs_names.insert(local);
                } else if is_path {
                    self.imports.path_names.insert(local);
                }
            }
        }
    }
}

struct HazardVisitor {
    imports: ImportedSinks,
    scopes: Vec<ScopeState>,
    hits: Vec<(Span, &'static str)>,
}

impl HazardVisitor {
    fn current_scope(&self) -> &ScopeState {
        self.scopes.last().expect("at least one scope")
    }

    fn current_scope_mut(&mut self) -> &mut ScopeState {
        self.scopes.last_mut().expect("at least one scope")
    }

    fn push_function_scope(&mut self, body: Option<&FunctionBody<'_>>) {
        let mut next = self.current_scope().clone();
        if let Some(body) = body {
            let (path_guard, redirect_guard) = scan_body_guards(body);
            next.has_path_guard = path_guard;
            next.has_redirect_guard = redirect_guard;
        }
        self.scopes.push(next);
    }
}

impl<'a> Visit<'a> for HazardVisitor {
    fn visit_function_body(&mut self, body: &FunctionBody<'a>) {
        self.push_function_scope(Some(body));
        walk::walk_function_body(self, body);
        self.scopes.pop();
    }

    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        if let Some(init) = &decl.init {
            let init = unwrap_expr(init);
            let req_tainted = is_request_derived(init, &self.current_scope().request_tainted);
            let sql_tainted = is_dynamic_sql_string(init, true);
            let mut names = Vec::new();
            collect_binding_names(&decl.id, &mut names);
            let scope = self.current_scope_mut();
            for name in names {
                if req_tainted {
                    scope.request_tainted.insert(name.clone());
                } else {
                    scope.request_tainted.remove(&name);
                }
                if sql_tainted {
                    scope.sql_dynamic.insert(name);
                } else {
                    scope.sql_dynamic.remove(&name);
                }
            }
        }
        walk::walk_variable_declarator(self, decl);
    }

    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'a>) {
        if let AssignmentTarget::AssignmentTargetIdentifier(ident) = &assign.left {
            let name = ident.name.as_str().to_owned();
            let rhs = unwrap_expr(&assign.right);
            let req_tainted = is_request_derived(rhs, &self.current_scope().request_tainted);
            let sql_tainted = is_dynamic_sql_string(rhs, true);
            let scope = self.current_scope_mut();
            if req_tainted {
                scope.request_tainted.insert(name.clone());
            } else {
                scope.request_tainted.remove(&name);
            }
            if sql_tainted {
                scope.sql_dynamic.insert(name);
            } else {
                scope.sql_dynamic.remove(&name);
            }
        }
        let scope = self.scopes.last().expect("at least one scope");
        check_assignment(assign, scope, &mut self.hits);
        walk::walk_assignment_expression(self, assign);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let scope = self.scopes.last().expect("at least one scope");
        check_call(call, &self.imports, scope, &mut self.hits);
        walk::walk_call_expression(self, call);
    }

    fn visit_jsx_attribute(&mut self, attr: &JSXAttribute<'a>) {
        check_jsx_attribute(attr, &mut self.hits);
        walk::walk_jsx_attribute(self, attr);
    }
}
