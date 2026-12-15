use codeint_model::language::{ImportEdge, ImportKind, ImportScope};
use oxc_ast::ast::{
    CallExpression, ExportAllDeclaration, ExportFromDeclaration, Expression, ImportDeclaration,
    ImportDeclarationSpecifier, ImportExpression, Program, TSImportEqualsDeclaration, TSImportType,
    TSModuleReference,
};
use oxc_ast_visit::{Visit, walk};

pub(crate) struct SplitImports {
    pub(crate) runtime: Vec<ImportEdge>,
    pub(crate) type_only: Vec<ImportEdge>,
}

pub(crate) fn split_imports(program: &Program<'_>) -> SplitImports {
    let mut collector = RuntimeImportCollector::default();
    collector.visit_program(program);
    SplitImports {
        runtime: collector.runtime,
        type_only: collector.type_only,
    }
}

#[derive(Default)]
struct RuntimeImportCollector {
    runtime: Vec<ImportEdge>,
    type_only: Vec<ImportEdge>,
}

pub(crate) fn is_type_only_import(declaration: &ImportDeclaration<'_>) -> bool {
    declaration.import_kind.is_type()
        || declaration.specifiers.as_ref().is_some_and(|specifiers| {
            !specifiers.is_empty()
                && specifiers.iter().all(|specifier| {
                    matches!(
                        specifier,
                        ImportDeclarationSpecifier::ImportSpecifier(named)
                            if named.import_kind.is_type()
                    )
                })
        })
}

pub(crate) fn is_type_only_export_from(declaration: &ExportFromDeclaration<'_>) -> bool {
    declaration.export_kind.is_type()
        || (!declaration.specifiers.is_empty()
            && declaration
                .specifiers
                .iter()
                .all(|specifier| specifier.export_kind.is_type()))
}

impl<'a> Visit<'a> for RuntimeImportCollector {
    fn visit_import_declaration(&mut self, declaration: &ImportDeclaration<'a>) {
        self.push(
            declaration.source.value.as_str(),
            ImportKind::Import,
            is_type_only_import(declaration),
        );
    }

    fn visit_export_from_declaration(&mut self, declaration: &ExportFromDeclaration<'a>) {
        self.push(
            declaration.source.value.as_str(),
            ImportKind::Import,
            is_type_only_export_from(declaration),
        );
    }

    fn visit_export_all_declaration(&mut self, declaration: &ExportAllDeclaration<'a>) {
        self.push(
            declaration.source.value.as_str(),
            ImportKind::Import,
            declaration.export_kind.is_type(),
        );
    }

    fn visit_ts_import_equals_declaration(&mut self, declaration: &TSImportEqualsDeclaration<'a>) {
        if let TSModuleReference::ExternalModuleReference(reference) = &declaration.module_reference
        {
            self.push(
                reference.expression.value.as_str(),
                ImportKind::Require,
                declaration.import_kind.is_type(),
            );
        }
    }

    fn visit_import_expression(&mut self, expression: &ImportExpression<'a>) {
        self.push(literal_text(&expression.source), ImportKind::Import, false);
        walk::walk_import_expression(self, expression);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let Some(specifier) = call.common_js_require() {
            self.push(specifier.value.as_str(), ImportKind::Require, false);
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_ts_import_type(&mut self, it: &TSImportType<'a>) {
        self.push(it.source.value.as_str(), ImportKind::Import, true);
        walk::walk_ts_import_type(self, it);
    }
}

impl RuntimeImportCollector {
    fn push(&mut self, specifier: Option<&str>, kind: ImportKind, type_only: bool) {
        if let Some(specifier) = specifier {
            let target = if type_only {
                &mut self.type_only
            } else {
                &mut self.runtime
            };
            target.push(ImportEdge {
                specifier: specifier.to_owned(),
                kind,
                scope: ImportScope::File,
            });
        }
    }
}

pub(crate) fn literal_text<'a>(expression: &Expression<'a>) -> Option<&'a str> {
    match expression {
        Expression::StringLiteral(literal) => literal.value.as_str(),
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => template
            .quasis
            .first()
            .and_then(|quasi| quasi.value.cooked)
            .and_then(|cooked| cooked.as_str()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use codeint_model::language::ImportKind;
    use oxc_allocator::Allocator;
    use oxc_parser::Parser;
    use oxc_span::SourceType;

    use super::split_imports;

    #[test]
    fn collects_ts_import_type_as_type_only_edges() {
        let source = concat!(
            r#"export type Remote = import("external-types").User;"#,
            "\n",
            r#"export type Local = import("./types").User;"#,
            "\n",
            r#"export type Nested = import("outer").Wrap<import("./inner").Item>;"#,
            "\n",
        );
        let allocator = Allocator::default();
        let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
        assert!(parsed.diagnostics.is_empty());

        let split = split_imports(&parsed.program);
        assert!(split.runtime.is_empty());
        let specifiers: Vec<(&str, ImportKind)> = split
            .type_only
            .iter()
            .map(|edge| (edge.specifier.as_str(), edge.kind))
            .collect();
        assert_eq!(
            specifiers,
            vec![
                ("external-types", ImportKind::Import),
                ("./types", ImportKind::Import),
                ("outer", ImportKind::Import),
                ("./inner", ImportKind::Import),
            ]
        );
    }
}
