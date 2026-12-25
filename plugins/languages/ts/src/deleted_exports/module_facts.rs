use std::collections::{BTreeMap, HashMap};

use codeint_model::RepoPath;
use oxc_allocator::Allocator;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    Declaration, ExportAllDeclaration, ExportDefaultDeclaration, ExportDefaultDeclarationKind,
    ExportFromDeclaration, Expression, ImportDeclaration, ImportDeclarationSpecifier, Program,
    Statement, StaticMemberExpression, TSImportEqualsDeclaration, TSModuleReference,
    VariableDeclarator,
};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;
use oxc_parser::config::TokensParserConfig;
use oxc_span::{GetSpan, SourceType, Span};

use super::fingerprint::{Fingerprint, TokenTable};
use crate::exports::collect_binding_names;
use crate::{nesting, sfc, source_type};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum Selection {
    Named(String),
    All,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) struct ImportedBinding {
    pub(super) specifier: String,
    pub(super) selection: Selection,
}

pub(super) enum ExportSource {
    Local(String),
    Forwarded(ImportedBinding),
}

#[derive(Clone)]
pub(super) enum Alias {
    Name(String),
    Member { object: String, property: String },
}

#[derive(Default)]
pub(super) struct Declared {
    pub(super) value: Fingerprint,
    pub(super) alias: Option<Alias>,
}

#[derive(Default)]
pub(super) struct ModuleFacts {
    pub(super) exports: BTreeMap<String, ExportSource>,
    pub(super) star_specifiers: Vec<String>,
    pub(super) imports: HashMap<String, ImportedBinding>,
    pub(super) declared: BTreeMap<String, Declared>,
    pub(super) units: Vec<Fingerprint>,
    pub(super) whole: Option<Fingerprint>,
    pub(super) loads_modules_at_runtime: bool,
}

impl ModuleFacts {
    pub(super) fn read(path: &RepoPath, text: &str) -> Option<ModuleFacts> {
        let raw = path.as_str();
        let mut facts = ModuleFacts::default();
        if sfc::is_sfc(raw) {
            for block in sfc::extract(raw, text).ok()?.scripts {
                facts.read_script(block.body, block.source_type)?;
            }
            facts.whole = Some(Fingerprint::of_words(text));
        } else {
            facts.read_script(text, source_type(raw).ok()?)?;
        }
        Some(facts)
    }

    pub(super) fn hides_export_names(&self) -> bool {
        self.whole.is_some()
    }

    fn read_script(&mut self, text: &str, source_type: SourceType) -> Option<()> {
        with_program(text, source_type, |program, tokens| {
            for statement in &program.body {
                self.read_statement(statement, tokens);
            }
            let mut units = UnitCollector {
                tokens,
                facts: self,
                assigns_exports: false,
            };
            units.visit_program(program);
            if units.assigns_exports {
                self.whole = Some(Fingerprint::of_words(text));
            }
        })
    }

    fn read_statement(&mut self, statement: &Statement<'_>, tokens: &TokenTable) {
        match statement {
            Statement::ImportDeclaration(declaration) => {
                self.imports.extend(import_bindings(declaration));
            }
            Statement::ExportFromDeclaration(declaration) => {
                self.read_forwarded_names(declaration);
            }
            Statement::ExportAllDeclaration(declaration) => self.read_forwarded_all(declaration),
            Statement::ExportNamedDeclaration(declaration) => {
                self.exports
                    .extend(declaration.specifiers.iter().map(|specifier| {
                        (
                            specifier.exported.name().as_str().to_owned(),
                            ExportSource::Local(specifier.local.name().as_str().to_owned()),
                        )
                    }));
            }
            Statement::ExportDeclaration(declaration) => {
                let names = self.declare(&declaration.declaration, tokens);
                self.exports.extend(
                    names
                        .into_iter()
                        .map(|name| (name.clone(), ExportSource::Local(name))),
                );
            }
            Statement::ExportDefaultDeclaration(declaration) => {
                self.read_default_export(declaration, tokens);
            }
            _ => {
                if let Some(declaration) = statement.as_declaration() {
                    self.declare(declaration, tokens);
                }
            }
        }
    }

    fn read_forwarded_names(&mut self, declaration: &ExportFromDeclaration<'_>) {
        for specifier in &declaration.specifiers {
            self.forward(
                specifier.exported.name().as_str(),
                source_text(&declaration.source),
                Selection::Named(specifier.local.name().as_str().to_owned()),
            );
        }
    }

    fn read_forwarded_all(&mut self, declaration: &ExportAllDeclaration<'_>) {
        let specifier = source_text(&declaration.source);
        match &declaration.exported {
            Some(exported) => self.forward(exported.name().as_str(), specifier, Selection::All),
            None => self.star_specifiers.push(specifier),
        }
    }

    fn forward(&mut self, exported: &str, specifier: String, selection: Selection) {
        self.exports.insert(
            exported.to_owned(),
            ExportSource::Forwarded(ImportedBinding {
                specifier,
                selection,
            }),
        );
    }

    fn read_default_export(
        &mut self,
        declaration: &ExportDefaultDeclaration<'_>,
        tokens: &TokenTable,
    ) {
        let own_name = match &declaration.declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(function) => function.id.as_ref(),
            ExportDefaultDeclarationKind::ClassDeclaration(class) => class.id.as_ref(),
            ExportDefaultDeclarationKind::TSInterfaceDeclaration(interface) => Some(&interface.id),
            _ => None,
        };
        let local = own_name.map_or("default", |id| id.name.as_str()).to_owned();
        let value = tokens.shape_of(declaration.declaration.span());
        let alias = declaration.declaration.as_expression().and_then(alias_of);
        self.units.push(value.clone());
        self.declared
            .insert(local.clone(), Declared { value, alias });
        self.exports
            .insert("default".to_owned(), ExportSource::Local(local));
    }

    fn declare(&mut self, declaration: &Declaration<'_>, tokens: &TokenTable) -> Vec<String> {
        if let Declaration::TSImportEqualsDeclaration(import) = declaration {
            let name = import.id.name.as_str().to_owned();
            if let Some(binding) = import_equals_binding(import) {
                self.imports.insert(name.clone(), binding);
            }
            return vec![name];
        }
        if let Declaration::VariableDeclaration(variables) = declaration {
            return variables
                .declarations
                .iter()
                .flat_map(|declarator| self.declare_variable(declarator, tokens))
                .collect();
        }
        let name = match declaration {
            Declaration::FunctionDeclaration(function) => {
                function.id.as_ref().map(|id| id.name.as_str())
            }
            Declaration::ClassDeclaration(class) => class.id.as_ref().map(|id| id.name.as_str()),
            Declaration::TSTypeAliasDeclaration(alias) => Some(alias.id.name.as_str()),
            Declaration::TSInterfaceDeclaration(interface) => Some(interface.id.name.as_str()),
            Declaration::TSEnumDeclaration(declared) => Some(declared.id.name.as_str()),
            Declaration::TSNamespaceDeclaration(namespace) => Some(namespace.id.name.as_str()),
            _ => None,
        };
        let value = tokens.shape_of(declaration.span());
        self.units.push(value.clone());
        name.map(|name| {
            self.declared
                .insert(name.to_owned(), Declared { value, alias: None });
            name.to_owned()
        })
        .into_iter()
        .collect()
    }

    fn declare_variable(
        &mut self,
        declarator: &VariableDeclarator<'_>,
        tokens: &TokenTable,
    ) -> Vec<String> {
        let mut names = Vec::new();
        collect_binding_names(&declarator.id, &mut names);
        let value = tokens.shape_of(
            declarator
                .init
                .as_ref()
                .map_or(declarator.span, GetSpan::span),
        );
        let alias = declarator.init.as_ref().and_then(alias_of);
        self.units.push(value.clone());
        for name in &names {
            self.declared.insert(
                name.clone(),
                Declared {
                    value: value.clone(),
                    alias: alias.clone(),
                },
            );
        }
        names
    }
}

pub(super) fn with_program(
    text: &str,
    source_type: SourceType,
    read: impl FnOnce(&Program<'_>, &TokenTable),
) -> Option<()> {
    nesting::check_nesting_depth(text).ok()?;
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, text, source_type)
        .with_config(TokensParserConfig)
        .parse();
    if !parsed.diagnostics.is_empty() {
        return None;
    }
    read(&parsed.program, &TokenTable::new(text, &parsed.tokens));
    Some(())
}

fn alias_of(expression: &Expression<'_>) -> Option<Alias> {
    match expression.get_inner_expression() {
        Expression::Identifier(identifier) => {
            Some(Alias::Name(identifier.name.as_str().to_owned()))
        }
        Expression::StaticMemberExpression(member) => match member.object.get_inner_expression() {
            Expression::Identifier(object) => Some(Alias::Member {
                object: object.name.as_str().to_owned(),
                property: member.property.name.as_str().to_owned(),
            }),
            _ => None,
        },
        _ => None,
    }
}

fn source_text(source: &oxc_ast::ast::StringLiteral<'_>) -> String {
    source.value.as_str().unwrap_or_default().to_owned()
}

pub(super) fn import_bindings(
    declaration: &ImportDeclaration<'_>,
) -> Vec<(String, ImportedBinding)> {
    declaration
        .specifiers
        .iter()
        .flatten()
        .map(|specifier| {
            let (local, selection) = match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(named) => (
                    &named.local,
                    Selection::Named(named.imported.name().as_str().to_owned()),
                ),
                ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => {
                    (&default.local, Selection::Named("default".to_owned()))
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(namespace) => {
                    (&namespace.local, Selection::All)
                }
            };
            (
                local.name.as_str().to_owned(),
                ImportedBinding {
                    specifier: source_text(&declaration.source),
                    selection,
                },
            )
        })
        .collect()
}

pub(super) fn import_equals_binding(
    declaration: &TSImportEqualsDeclaration<'_>,
) -> Option<ImportedBinding> {
    match &declaration.module_reference {
        TSModuleReference::ExternalModuleReference(reference) => Some(ImportedBinding {
            specifier: source_text(&reference.expression),
            selection: Selection::All,
        }),
        _ => None,
    }
}

struct UnitCollector<'facts, 'tokens> {
    tokens: &'tokens TokenTable,
    facts: &'facts mut ModuleFacts,
    assigns_exports: bool,
}

impl UnitCollector<'_, '_> {
    fn push(&mut self, span: Span) {
        self.facts.units.push(self.tokens.shape_of(span));
    }
}

impl<'a> Visit<'a> for UnitCollector<'_, '_> {
    fn enter_node(&mut self, kind: AstKind<'a>) {
        match kind {
            AstKind::Function(function) => {
                let end = function.span.end;
                self.push(Span::new(function.params.span.start, end));
            }
            AstKind::ArrowFunctionExpression(arrow) => self.push(arrow.span),
            AstKind::Class(class) => self.push(class.body.span),
            AstKind::ImportExpression(_) => self.facts.loads_modules_at_runtime = true,
            AstKind::TSExportAssignment(_) => self.assigns_exports = true,
            AstKind::IdentifierReference(identifier) => match identifier.name.as_str() {
                "exports" => self.assigns_exports = true,
                "require" => self.facts.loads_modules_at_runtime = true,
                _ => {}
            },
            _ => {}
        }
    }

    fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
        if member.object.is_specific_id("module") && member.property.name.as_str() == "exports" {
            self.assigns_exports = true;
        }
        walk::walk_static_member_expression(self, member);
    }
}
