use std::collections::BTreeMap;

use codeint_model::{RepoPath, token_text_hash};
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    BindingPattern, Declaration, ExportAllDeclaration, ExportDefaultDeclaration,
    ExportDefaultDeclarationKind, ExportFromDeclaration, Expression, FunctionBody,
    ImportDeclaration, ImportDeclarationSpecifier, Program, Statement, StringLiteral,
    VariableDeclarator,
};
use oxc_ast_visit::Visit;
use oxc_parser::config::TokensParserConfig;
use oxc_parser::{Kind, Parser};
use oxc_span::{GetSpan, SourceType, Span};

use super::reach::{Reach, reach_of};
use crate::declarations::declaration_names_and_is_type;
use crate::local_bindings::binding_names;
use crate::tokens::is_code_token;
use crate::{nesting, sfc, source_type};

const IDENTIFIER: u64 = 1;

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Selected {
    Name(String),
    Namespace,
}

#[derive(Clone)]
pub(super) struct Imported {
    pub(super) specifier: String,
    pub(super) selected: Selected,
}

pub(super) enum Exported {
    Local(String),
    From(Imported),
}

pub(super) struct Declared {
    pub(super) reach: Reach,
    pub(super) code: Vec<u64>,
}

#[derive(Default)]
pub(super) struct Script {
    pub(super) words: Vec<u64>,
    pub(super) shape: Vec<u64>,
    pub(super) imports: BTreeMap<String, Imported>,
    pub(super) exports: BTreeMap<String, Exported>,
    pub(super) star_exports: Vec<String>,
    pub(super) declared: BTreeMap<String, Vec<Declared>>,
    pub(super) runs_code: bool,
}

impl Script {
    pub(super) fn read_module(path: &RepoPath, text: &str) -> Option<Script> {
        read_program(path, text, |program, tokens| {
            Script::of_program(program, tokens)
        })
    }

    pub(super) fn read_blocks(path: &RepoPath, text: &str) -> Option<Vec<Script>> {
        if !sfc::is_sfc(path.as_str()) {
            return Some(vec![Script::read_module(path, text)?]);
        }
        let blocks = sfc::extract(path.as_str(), text).ok()?.scripts;
        blocks
            .into_iter()
            .map(|block| parse(block.body, block.source_type, Script::of_program))
            .collect()
    }

    fn of_program(program: &Program<'_>, tokens: &Tokens) -> Script {
        let mut script = Script {
            words: tokens.words.clone(),
            shape: tokens.shape.clone(),
            ..Script::default()
        };
        for statement in &program.body {
            script.read_statement(statement, tokens);
        }
        script
    }

    pub(super) fn names(&self) -> impl Iterator<Item = &String> {
        self.declared.keys().chain(self.exports.keys())
    }

    fn read_statement(&mut self, statement: &Statement<'_>, tokens: &Tokens) {
        match statement {
            Statement::ImportDeclaration(import) => {
                self.runs_code |= has_only_side_effects(import);
                self.imports.extend(imported_names(import));
            }
            Statement::ExportFromDeclaration(export) => {
                self.exports.extend(exports_from(export));
            }
            Statement::ExportAllDeclaration(export) => self.export_all(export),
            Statement::ExportNamedDeclaration(export) => {
                for specifier in &export.specifiers {
                    self.export_local(
                        specifier.exported.name().as_str(),
                        specifier.local.name().as_str(),
                    );
                }
            }
            Statement::ExportDeclaration(export) => {
                for name in self.declare(&export.declaration, tokens) {
                    self.export_local(&name, &name);
                }
            }
            Statement::ExportDefaultDeclaration(export) => self.declare_default(export, tokens),
            _ => match statement.as_declaration() {
                Some(declaration) => {
                    self.declare(declaration, tokens);
                }
                None => self.runs_code = true,
            },
        }
    }

    fn export_all(&mut self, export: &ExportAllDeclaration<'_>) {
        let specifier = text_of(&export.source);
        let Some(name) = &export.exported else {
            self.star_exports.push(specifier);
            return;
        };
        let from = Imported {
            specifier,
            selected: Selected::Namespace,
        };
        self.export(name.name().as_str(), Exported::From(from));
    }

    fn export(&mut self, name: &str, exported: Exported) {
        self.exports.insert(name.to_owned(), exported);
    }

    fn export_local(&mut self, exported: &str, local: &str) {
        self.export(exported, Exported::Local(local.to_owned()));
    }

    fn add(&mut self, name: String, declared: Declared) {
        self.declared.entry(name).or_default().push(declared);
    }

    fn declare(&mut self, declaration: &Declaration<'_>, tokens: &Tokens) -> Vec<String> {
        if let Declaration::VariableDeclaration(variables) = declaration {
            return variables
                .declarations
                .iter()
                .flat_map(|declarator| self.declare_variable(declarator, tokens))
                .collect();
        }
        self.runs_code |= matches!(declaration, Declaration::TSImportEqualsDeclaration(_));
        let names = declaration_names_and_is_type(declaration).0;
        for name in &names {
            let reach = reach_of(declaration.span(), |walker| {
                walker.visit_declaration(declaration);
            });
            let code = tokens.shape_of(declaration_code(declaration));
            self.add(name.clone(), Declared { reach, code });
        }
        names
    }

    fn declare_variable(
        &mut self,
        declarator: &VariableDeclarator<'_>,
        tokens: &Tokens,
    ) -> Vec<String> {
        let names = binding_names(&declarator.id);
        let code = declarator.init.as_ref().map(expression_code);
        for name in &names {
            let reach = reach_of(declarator.span, |walker| {
                walker.visit_variable_declarator(declarator);
            });
            let code = code.map(|span| tokens.shape_of(span)).unwrap_or_default();
            self.add(name.clone(), Declared { reach, code });
        }
        names
    }

    fn declare_default(&mut self, export: &ExportDefaultDeclaration<'_>, tokens: &Tokens) {
        let (own_name, code) = match &export.declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(function) => (
                function.id.as_ref(),
                function.body.as_deref().map(body_code),
            ),
            ExportDefaultDeclarationKind::ClassDeclaration(class) => {
                (class.id.as_ref(), Some(class.body.span))
            }
            other => (None, other.as_expression().map(expression_code)),
        };
        let name = own_name.map_or("default", |id| id.name.as_str());
        let reach = reach_of(export.span, |walker| {
            walker.visit_export_default_declaration(export);
        });
        let code = code.map(|span| tokens.shape_of(span)).unwrap_or_default();
        self.add(name.to_owned(), Declared { reach, code });
        self.export_local("default", name);
    }
}

pub(super) fn text_of(literal: &StringLiteral<'_>) -> String {
    literal.value.as_str().unwrap_or_default().to_owned()
}

pub(super) fn has_only_side_effects(import: &ImportDeclaration<'_>) -> bool {
    import.specifiers.iter().flatten().next().is_none()
}

fn exports_from(export: &ExportFromDeclaration<'_>) -> impl Iterator<Item = (String, Exported)> {
    export.specifiers.iter().map(|specifier| {
        let from = Imported {
            specifier: text_of(&export.source),
            selected: Selected::Name(specifier.local.name().to_string()),
        };
        (specifier.exported.name().to_string(), Exported::From(from))
    })
}

fn imported_names(import: &ImportDeclaration<'_>) -> impl Iterator<Item = (String, Imported)> {
    import.specifiers.iter().flatten().map(|specifier| {
        let selected = match specifier {
            ImportDeclarationSpecifier::ImportSpecifier(named) => {
                Selected::Name(named.imported.name().to_string())
            }
            ImportDeclarationSpecifier::ImportDefaultSpecifier(_) => {
                Selected::Name("default".to_owned())
            }
            ImportDeclarationSpecifier::ImportNamespaceSpecifier(_) => Selected::Namespace,
        };
        let imported = Imported {
            specifier: text_of(&import.source),
            selected,
        };
        (specifier.local().name.to_string(), imported)
    })
}

fn declaration_code(declaration: &Declaration<'_>) -> Span {
    match declaration {
        Declaration::FunctionDeclaration(function) => {
            function.body.as_deref().map_or(function.span, body_code)
        }
        Declaration::ClassDeclaration(class) => class.body.span,
        Declaration::TSEnumDeclaration(declared) => declared.body.span,
        _ => declaration.span(),
    }
}

fn expression_code(expression: &Expression<'_>) -> Span {
    match expression.get_inner_expression() {
        Expression::ArrowFunctionExpression(arrow) => match arrow.body.as_expression() {
            Some(result) => result.get_inner_expression().span(),
            None => arrow.body.as_function_body().map_or(arrow.span, body_code),
        },
        Expression::FunctionExpression(function) => {
            function.body.as_deref().map_or(function.span, body_code)
        }
        Expression::ClassExpression(class) => class.body.span,
        inner => inner.span(),
    }
}

fn body_code(body: &FunctionBody<'_>) -> Span {
    match (body.statements.first(), body.statements.last()) {
        (Some(Statement::ReturnStatement(only)), _) if body.statements.len() == 1 => only
            .argument
            .as_ref()
            .map_or(only.span, |result| result.get_inner_expression().span()),
        (Some(first), Some(last)) => Span::new(first.span().start, last.span().end),
        _ => Span::empty(body.span.start),
    }
}

pub(super) struct Tokens {
    starts: Vec<u32>,
    words: Vec<u64>,
    shape: Vec<u64>,
}

impl Tokens {
    fn new(text: &str, lexed: &[oxc_parser::Token]) -> Tokens {
        let mut tokens = Tokens {
            starts: Vec::new(),
            words: Vec::new(),
            shape: Vec::new(),
        };
        let mut after_dot = false;
        let code = lexed
            .iter()
            .filter(|token| is_code_token(token.kind()) && token.kind() != Kind::Semicolon);
        for token in code {
            let word = token_text_hash(&text[token.start() as usize..token.end() as usize]);
            let is_name = is_name(token.kind()) && !after_dot;
            tokens.starts.push(token.start());
            tokens.words.push(word);
            tokens.shape.push(if is_name { IDENTIFIER } else { word });
            after_dot = matches!(token.kind(), Kind::Dot | Kind::QuestionDot);
        }
        tokens
    }

    fn shape_of(&self, span: Span) -> Vec<u64> {
        let start = self.starts.partition_point(|&at| at < span.start);
        let end = self.starts.partition_point(|&at| at < span.end);
        self.shape[start..end].to_vec()
    }
}

fn is_name(kind: Kind) -> bool {
    kind.is_identifier_name() && !kind.is_reserved_keyword()
}

pub(super) fn read_program<T>(
    path: &RepoPath,
    text: &str,
    read: impl FnOnce(&Program<'_>, &Tokens) -> T,
) -> Option<T> {
    if sfc::is_sfc(path.as_str()) {
        return None;
    }
    parse(text, source_type(path.as_str()).ok()?, read)
}

fn parse<T>(
    text: &str,
    source_type: SourceType,
    read: impl FnOnce(&Program<'_>, &Tokens) -> T,
) -> Option<T> {
    nesting::check_nesting_depth(text).ok()?;
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, text, source_type)
        .with_config(TokensParserConfig)
        .parse();
    parsed
        .diagnostics
        .is_empty()
        .then(|| read(&parsed.program, &Tokens::new(text, &parsed.tokens)))
}

pub(super) fn is_plain_function(pattern: &BindingPattern<'_>, init: &Expression<'_>) -> bool {
    matches!(pattern, BindingPattern::BindingIdentifier(_)) && crate::expressions::is_function(init)
}
