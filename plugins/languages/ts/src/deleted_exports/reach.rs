use std::collections::BTreeSet;

use oxc_ast::AstKind;
use oxc_ast::ast::{
    BindingIdentifier, Expression, IdentifierReference, StaticMemberExpression, TSClassImplements,
    TSInterfaceDeclaration, TSType, TSTypeAliasDeclaration, TSTypeParameterDeclaration,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::{GetSpan, Span};

const READS_CONSTRUCTOR: &str = "it reads `constructor`, which can run code from text";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Reference {
    pub(super) name: String,
    pub(super) member: Option<String>,
}

#[derive(Clone, Default)]
pub(super) struct Reach {
    pub(super) references: BTreeSet<Reference>,
    pub(super) unproven: Option<&'static str>,
    pub(super) reads_this: bool,
}

pub(super) fn reach_of(root: Span, walk_root: impl FnOnce(&mut ReachWalker)) -> Reach {
    let mut walker = ReachWalker {
        scopes: vec![root],
        bindings: Vec::new(),
        references: Vec::new(),
        unproven: None,
        reads_this: false,
    };
    walk_root(&mut walker);
    let bindings = walker.bindings;
    let is_local = |reference: &Reference, at: Span| {
        bindings
            .iter()
            .any(|(name, scope)| *name == reference.name && scope.contains_inclusive(at))
    };
    Reach {
        references: walker
            .references
            .into_iter()
            .filter(|(reference, at)| !is_local(reference, *at))
            .map(|(reference, _)| reference)
            .collect(),
        unproven: walker.unproven,
        reads_this: walker.reads_this,
    }
}

pub(super) struct ReachWalker {
    scopes: Vec<Span>,
    bindings: Vec<(String, Span)>,
    references: Vec<(Reference, Span)>,
    unproven: Option<&'static str>,
    reads_this: bool,
}

impl ReachWalker {
    fn bind(&mut self, name: &str) {
        if let Some(scope) = self.scopes.last() {
            self.bindings.push((name.to_owned(), *scope));
        }
    }

    fn refer(&mut self, identifier: &IdentifierReference<'_>, member: Option<&str>) {
        let reference = Reference {
            name: identifier.name.as_str().to_owned(),
            member: member.map(str::to_owned),
        };
        self.references.push((reference, identifier.span));
    }
}

fn unproven_reason(kind: &AstKind<'_>) -> Option<&'static str> {
    match kind {
        AstKind::ImportExpression(_) | AstKind::ImportMeta(_) => {
            Some("it loads modules at run time")
        }
        AstKind::JSXElement(_) | AstKind::JSXFragment(_) => Some("it renders JSX"),
        AstKind::StringLiteral(text) if text.value == "constructor" => Some(READS_CONSTRUCTOR),
        AstKind::BindingProperty(property)
            if property.key.is_specific_static_name("constructor") =>
        {
            Some(READS_CONSTRUCTOR)
        }
        _ => None,
    }
}

fn opens_scope(kind: &AstKind<'_>) -> bool {
    matches!(
        kind,
        AstKind::BlockStatement(_)
            | AstKind::Function(_)
            | AstKind::FunctionBody(_)
            | AstKind::ArrowFunctionExpression(_)
            | AstKind::ForStatement(_)
            | AstKind::ForInStatement(_)
            | AstKind::ForOfStatement(_)
            | AstKind::CatchClause(_)
            | AstKind::SwitchStatement(_)
            | AstKind::StaticBlock(_)
            | AstKind::Class(_)
            | AstKind::TSModuleBlock(_)
    )
}

impl<'a> Visit<'a> for ReachWalker {
    fn enter_node(&mut self, kind: AstKind<'a>) {
        match kind {
            AstKind::Function(function) if function.is_declaration() => {
                function
                    .id
                    .iter()
                    .for_each(|id| self.bind(id.name.as_str()));
            }
            AstKind::Class(class) if class.is_declaration() => {
                class.id.iter().for_each(|id| self.bind(id.name.as_str()));
            }
            AstKind::ThisExpression(_) => self.reads_this = true,
            _ => {}
        }
        self.unproven = self.unproven.or_else(|| unproven_reason(&kind));
        if opens_scope(&kind) {
            self.scopes.push(kind.span());
        }
    }

    fn visit_ts_type(&mut self, _: &TSType<'a>) {}
    fn visit_ts_type_parameter_declaration(&mut self, _: &TSTypeParameterDeclaration<'a>) {}

    fn visit_binding_identifier(&mut self, identifier: &BindingIdentifier<'a>) {
        self.bind(identifier.name.as_str());
    }

    fn visit_identifier_reference(&mut self, identifier: &IdentifierReference<'a>) {
        self.refer(identifier, None);
    }

    fn visit_ts_class_implements(&mut self, _: &TSClassImplements<'a>) {}

    fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
        if member.property.name == "constructor" {
            self.unproven = Some(READS_CONSTRUCTOR);
        }
        match member.object.get_inner_expression() {
            Expression::Identifier(object) => {
                self.refer(object, Some(member.property.name.as_str()));
            }
            _ => walk::walk_static_member_expression(self, member),
        }
    }

    fn visit_ts_type_alias_declaration(&mut self, _: &TSTypeAliasDeclaration<'a>) {}
    fn visit_ts_interface_declaration(&mut self, _: &TSInterfaceDeclaration<'a>) {}

    fn leave_node(&mut self, kind: AstKind<'a>) {
        if opens_scope(&kind) {
            self.scopes.pop();
        }
    }
}
