use std::collections::{BTreeSet, HashMap, HashSet};

use codeint_model::RepoPath;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    BindingIdentifier, BindingPattern, CallExpression, ExportAllDeclaration, ExportFromDeclaration,
    Expression, IdentifierReference, ImportDeclaration, ImportExpression, Program, Statement,
    StaticMemberExpression, StringLiteral, TSImportEqualsDeclaration, TSImportType,
    TSImportTypeQualifier, VariableDeclaration, VariableDeclarationKind, VariableDeclarator,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::{GetSpan, Span};

use super::fingerprint::{Fingerprint, TokenTable};
use super::globals::is_runtime_global;
use super::module_facts::{
    ImportedBinding, Selection, import_bindings, import_equals_binding, with_program,
};
use super::test_calls::{self, TestCall};
use crate::exports::collect_binding_names;
use crate::runtime_imports::literal_text;
use crate::{sfc, source_type};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum ModuleUse {
    Binding(ImportedBinding),
    RelativePath(String),
    Unknown,
}

pub(super) struct TestItem {
    pub(super) span: Span,
    pub(super) titles: Vec<String>,
    pub(super) wording: Fingerprint,
    groups: Vec<Span>,
}

enum Origin {
    Import(ImportedBinding),
    Declared(Owner),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Owner {
    Value,
    Unassigned,
    Parameter,
}

struct Binding {
    name: String,
    scope: Span,
    span: Span,
    origin: Origin,
}

struct Reference {
    offset: u32,
    name: String,
    member: Option<String>,
}

#[derive(Default)]
struct Collected {
    bindings: Vec<Binding>,
    references: Vec<Reference>,
    module_uses: Vec<(u32, ModuleUse)>,
    writes: Vec<(Span, Span)>,
    statements: Vec<Span>,
    setup_declarations: Vec<Span>,
    groups: Vec<Span>,
    cases: Vec<TestItem>,
    assertions: Vec<TestItem>,
}

pub(super) struct TestFile {
    facts: Collected,
    targets: Vec<Vec<usize>>,
    references_of: Vec<Vec<usize>>,
    shared_setup: Vec<SharedSetup>,
}

struct SharedSetup {
    group: Option<Span>,
    found: Found,
}

#[derive(Clone, Copy)]
enum Found {
    Reference(usize),
    ModuleUse(usize),
}

fn encloses(outer: Span, inner: Span) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

fn covers(span: Span, offset: u32) -> bool {
    span.start <= offset && offset < span.end
}

fn width(span: Span) -> u32 {
    span.end - span.start
}

impl TestFile {
    pub(super) fn read(path: &RepoPath, text: &str) -> Option<TestFile> {
        if sfc::is_sfc(path.as_str()) {
            return None;
        }
        let mut facts = Collected::default();
        with_program(text, source_type(path.as_str()).ok()?, |program, tokens| {
            let mut collector = Collector::new(text, tokens, program.span);
            collector.visit_program(program);
            facts = collector.facts;
        })?;
        facts.references.sort_by_key(|reference| reference.offset);
        facts.module_uses.sort();
        let targets = resolve_references(&facts);
        let mut references_of = vec![Vec::new(); facts.bindings.len()];
        for (reference, bindings) in targets.iter().enumerate() {
            for &binding in bindings {
                references_of[binding].push(reference);
            }
        }
        let shared_setup = shared_setup(&facts);
        Some(TestFile {
            facts,
            targets,
            references_of,
            shared_setup,
        })
    }

    pub(super) fn cases(&self) -> &[TestItem] {
        &self.facts.cases
    }

    pub(super) fn assertions(&self) -> &[TestItem] {
        &self.facts.assertions
    }

    pub(super) fn case_of(&self, assertion: &TestItem) -> Option<usize> {
        self.facts
            .cases
            .iter()
            .position(|case| encloses(case.span, assertion.span))
    }

    pub(super) fn all_uses(&self) -> BTreeSet<ModuleUse> {
        let imported = self
            .facts
            .bindings
            .iter()
            .enumerate()
            .filter_map(|(index, binding)| match &binding.origin {
                Origin::Import(import) if self.references_of[index].is_empty() => {
                    Some(ModuleUse::Binding(import.clone()))
                }
                _ => None,
            });
        let mut reach = Reach::new(self);
        for reference in 0..self.facts.references.len() {
            reach.follow_reference(reference);
        }
        imported
            .chain(reach.uses)
            .chain(self.facts.module_uses.iter().map(|(_, used)| used.clone()))
            .collect()
    }

    pub(super) fn direct_uses(&self, item: &TestItem) -> BTreeSet<ModuleUse> {
        let mut reach = Reach::new(self);
        reach.follow_span(item.span);
        reach.finish();
        reach.uses
    }

    pub(super) fn case_uses(&self, case: &TestItem) -> Option<BTreeSet<ModuleUse>> {
        if self
            .facts
            .setup_declarations
            .iter()
            .any(|declaration| encloses(*declaration, case.span))
        {
            return None;
        }
        let mut reach = Reach::new(self);
        reach.follow_span(case.span);
        for setup in &self.shared_setup {
            if setup.group.is_none_or(|group| case.groups.contains(&group)) {
                match setup.found {
                    Found::Reference(index) => reach.follow_reference(index),
                    Found::ModuleUse(index) => {
                        reach.uses.insert(self.facts.module_uses[index].1.clone());
                    }
                }
            }
        }
        reach.finish();
        reach.proven()
    }

    pub(super) fn assertion_uses(&self, assertion: &TestItem) -> Option<BTreeSet<ModuleUse>> {
        let mut reach = Reach::new(self);
        reach.assertion = Some(assertion.span);
        reach.follow_span(assertion.span);
        reach.finish();
        reach.proven()
    }

    fn supporting_statement(&self, reference: usize) -> Option<Span> {
        let offset = self.facts.references[reference].offset;
        self.facts
            .statements
            .iter()
            .filter(|statement| covers(**statement, offset))
            .min_by_key(|statement| width(**statement))
            .filter(|statement| {
                let holds = |item: &TestItem| encloses(**statement, item.span);
                !self.facts.cases.iter().any(holds) && !self.facts.assertions.iter().any(holds)
            })
            .copied()
    }
}

fn shared_setup(facts: &Collected) -> Vec<SharedSetup> {
    let references = facts
        .references
        .iter()
        .enumerate()
        .map(|(index, reference)| (reference.offset, Found::Reference(index)));
    let module_uses = facts
        .module_uses
        .iter()
        .enumerate()
        .map(|(index, (offset, _))| (*offset, Found::ModuleUse(index)));
    references
        .chain(module_uses)
        .filter(|(offset, _)| {
            !facts.cases.iter().any(|case| covers(case.span, *offset))
                && !facts
                    .setup_declarations
                    .iter()
                    .any(|declaration| covers(*declaration, *offset))
        })
        .map(|(offset, found)| SharedSetup {
            group: facts
                .groups
                .iter()
                .filter(|group| covers(**group, offset))
                .min_by_key(|group| width(**group))
                .copied(),
            found,
        })
        .collect()
}

fn resolve_references(facts: &Collected) -> Vec<Vec<usize>> {
    let mut by_name: HashMap<&str, Vec<usize>> = HashMap::new();
    for (index, binding) in facts.bindings.iter().enumerate() {
        by_name
            .entry(binding.name.as_str())
            .or_default()
            .push(index);
    }
    facts
        .references
        .iter()
        .map(|reference| {
            let visible: Vec<usize> = by_name
                .get(reference.name.as_str())
                .into_iter()
                .flatten()
                .copied()
                .filter(|&index| covers(facts.bindings[index].scope, reference.offset))
                .collect();
            let nearest = visible
                .iter()
                .map(|&index| width(facts.bindings[index].scope))
                .min();
            visible
                .into_iter()
                .filter(|&index| Some(width(facts.bindings[index].scope)) == nearest)
                .collect()
        })
        .collect()
}

struct Reach<'file> {
    file: &'file TestFile,
    uses: BTreeSet<ModuleUse>,
    unproven: bool,
    assertion: Option<Span>,
    seen_references: HashSet<usize>,
    seen_spans: HashSet<Span>,
    pending: Vec<Span>,
}

impl<'file> Reach<'file> {
    fn new(file: &'file TestFile) -> Reach<'file> {
        Reach {
            file,
            uses: BTreeSet::new(),
            unproven: false,
            assertion: None,
            seen_references: HashSet::new(),
            seen_spans: HashSet::new(),
            pending: Vec::new(),
        }
    }

    fn proven(self) -> Option<BTreeSet<ModuleUse>> {
        (!self.unproven && !self.uses.contains(&ModuleUse::Unknown)).then_some(self.uses)
    }

    fn finish(&mut self) {
        while let Some(span) = self.pending.pop() {
            self.follow_span(span);
        }
    }

    fn follow_span(&mut self, span: Span) {
        if !self.seen_spans.insert(span) {
            return;
        }
        let facts = &self.file.facts;
        let first = facts
            .references
            .partition_point(|reference| reference.offset < span.start);
        let last = facts
            .references
            .partition_point(|reference| reference.offset < span.end);
        for reference in first..last {
            self.follow_reference(reference);
        }
        for (offset, used) in &facts.module_uses {
            if covers(span, *offset) {
                self.uses.insert(used.clone());
            }
        }
    }

    fn follow_reference(&mut self, index: usize) {
        if !self.seen_references.insert(index) {
            return;
        }
        let file = self.file;
        let reference = &file.facts.references[index];
        if file.targets[index].is_empty() {
            self.unproven |= !is_runtime_global(&reference.name);
        }
        for &target in &file.targets[index] {
            let binding = &file.facts.bindings[target];
            match &binding.origin {
                Origin::Import(import) => {
                    self.uses
                        .insert(ModuleUse::Binding(selected(import, reference)));
                }
                Origin::Declared(Owner::Parameter) => self.follow_parameter(binding),
                Origin::Declared(_) => self.follow_value(target),
            }
        }
    }

    fn follow_parameter(&mut self, binding: &Binding) {
        self.unproven |= self
            .assertion
            .is_some_and(|assertion| !encloses(assertion, binding.span));
    }

    fn follow_value(&mut self, target: usize) {
        let file = self.file;
        let binding = &file.facts.bindings[target];
        self.pending.push(binding.span);
        let mut assigned = !matches!(binding.origin, Origin::Declared(Owner::Unassigned));
        for &reference in &file.references_of[target] {
            let offset = file.facts.references[reference].offset;
            for (written, whole) in &file.facts.writes {
                if covers(*written, offset) {
                    self.pending.push(*whole);
                    assigned = true;
                }
            }
            if self.assertion.is_some() {
                self.pending.extend(file.supporting_statement(reference));
            }
        }
        self.unproven |= self.assertion.is_some() && !assigned;
    }
}

fn selected(import: &ImportedBinding, reference: &Reference) -> ImportedBinding {
    match (&import.selection, &reference.member) {
        (Selection::All, Some(member)) => ImportedBinding {
            specifier: import.specifier.clone(),
            selection: Selection::Named(member.clone()),
        },
        _ => import.clone(),
    }
}

struct Collector<'run> {
    text: &'run str,
    tokens: &'run TokenTable,
    facts: Collected,
    scopes: Vec<(Span, bool)>,
    owners: Vec<(Span, Owner)>,
    groups: Vec<(Span, String)>,
    claimed: HashSet<u32>,
    chains: HashSet<u32>,
}

impl<'run> Collector<'run> {
    fn new(text: &'run str, tokens: &'run TokenTable, program: Span) -> Collector<'run> {
        Collector {
            text,
            tokens,
            facts: Collected::default(),
            scopes: vec![(Span::new(0, program.end.max(1)), true)],
            owners: Vec::new(),
            groups: Vec::new(),
            claimed: HashSet::new(),
            chains: HashSet::new(),
        }
    }

    fn scope(&self) -> Span {
        self.scopes[self.scopes.len() - 1].0
    }

    fn function_scope(&self) -> Span {
        self.scopes
            .iter()
            .rev()
            .find(|(_, hoists)| *hoists)
            .map_or_else(|| self.scope(), |(span, _)| *span)
    }

    fn bind(&mut self, name: &str, scope: Span, span: Span, origin: Origin) {
        self.facts.bindings.push(Binding {
            name: name.to_owned(),
            scope,
            span,
            origin,
        });
    }

    fn declare_in_scope(&mut self, id: Option<&BindingIdentifier<'_>>, span: Span) {
        if let Some(id) = id {
            self.bind(
                id.name.as_str(),
                self.scope(),
                span,
                Origin::Declared(Owner::Value),
            );
        }
    }

    fn declare_named(&mut self, kind: &AstKind<'_>) {
        let id = match kind {
            AstKind::Function(node) => node.id.as_ref(),
            AstKind::Class(node) => node.id.as_ref(),
            AstKind::TSTypeAliasDeclaration(node) => Some(&node.id),
            AstKind::TSInterfaceDeclaration(node) => Some(&node.id),
            AstKind::TSNamespaceDeclaration(node) => Some(&node.id),
            _ => None,
        };
        self.declare_in_scope(id, kind.span());
    }

    fn declare_hoisted(&mut self, declaration: &VariableDeclaration<'_>) {
        for declarator in &declaration.declarations {
            let mut names = Vec::new();
            collect_binding_names(&declarator.id, &mut names);
            for name in names {
                self.bind(
                    &name,
                    self.function_scope(),
                    declarator.span,
                    Origin::Declared(Owner::Value),
                );
            }
        }
    }

    fn use_module(&mut self, offset: u32, specifier: Option<&str>, selection: Selection) {
        let used = specifier.map_or(ModuleUse::Unknown, |specifier| {
            ModuleUse::Binding(ImportedBinding {
                specifier: specifier.to_owned(),
                selection,
            })
        });
        self.facts.module_uses.push((offset, used));
    }

    fn record_setup_declarations(&mut self, statements: &[Statement<'_>]) {
        let spans = statements.iter().filter_map(|statement| match statement {
            Statement::ExportDeclaration(declaration) => Some(declaration.span),
            Statement::ExportDefaultDeclaration(declaration) => Some(declaration.span),
            _ => statement.as_declaration().map(GetSpan::span),
        });
        self.facts.setup_declarations.extend(spans);
    }

    fn item(&self, span: Span, own_title: Option<String>) -> TestItem {
        TestItem {
            span,
            titles: self
                .groups
                .iter()
                .map(|(_, title)| title.clone())
                .chain(own_title)
                .collect(),
            wording: self.tokens.wording_of(span),
            groups: self.groups.iter().map(|(span, _)| *span).collect(),
        }
    }

    fn enter_scope(&mut self, kind: &AstKind<'_>) {
        if let Some(scope) = scope_of(kind) {
            self.scopes.push(scope);
        }
    }

    fn declare_loaded_module(&mut self, declarator: &VariableDeclarator<'_>) {
        let Some((load, specifier)) = declarator.init.as_ref().and_then(loaded_module) else {
            return;
        };
        match &declarator.id {
            BindingPattern::BindingIdentifier(id) => {
                let Some(specifier) = specifier else {
                    return;
                };
                self.claimed.insert(load.start);
                self.bind(
                    id.name.as_str(),
                    self.scope(),
                    declarator.span,
                    Origin::Import(ImportedBinding {
                        specifier: specifier.to_owned(),
                        selection: Selection::All,
                    }),
                );
            }
            BindingPattern::ObjectPattern(pattern) if pattern.rest.is_none() => {
                let keys: Option<Vec<_>> = pattern
                    .properties
                    .iter()
                    .map(|property| property.key.static_name()?.as_str().map(str::to_owned))
                    .collect();
                let Some(keys) = keys else {
                    return;
                };
                self.claimed.insert(load.start);
                for key in keys {
                    self.use_module(load.start, specifier, Selection::Named(key));
                }
            }
            _ => {}
        }
    }

    fn visit_test_call(&mut self, call: &CallExpression<'_>) -> bool {
        let Some(kind) = test_calls::classify(call) else {
            return false;
        };
        if !self.chains.insert(call.span.start) {
            return false;
        }
        match kind {
            TestCall::Assertion => {
                let item = self.item(call.span, None);
                self.facts.assertions.push(item);
                false
            }
            TestCall::Case => {
                let title = test_calls::title(call, self.text);
                self.claim_title(call);
                let item = self.item(call.span, Some(title));
                self.facts.cases.push(item);
                false
            }
            TestCall::Group => {
                self.claim_title(call);
                self.facts.groups.push(call.span);
                self.groups
                    .push((call.span, test_calls::title(call, self.text)));
                if let Some(body) = test_calls::callback_body(call) {
                    self.record_setup_declarations(&body.statements);
                }
                true
            }
        }
    }

    fn claim_title(&mut self, call: &CallExpression<'_>) {
        if let Some(first) = call.arguments.first() {
            self.claimed.insert(first.span().start);
        }
    }
}

fn scope_of(kind: &AstKind<'_>) -> Option<(Span, bool)> {
    let hoists = matches!(
        kind,
        AstKind::Function(_)
            | AstKind::ArrowFunctionExpression(_)
            | AstKind::StaticBlock(_)
            | AstKind::TSNamespaceDeclaration(_)
    );
    let nests = matches!(
        kind,
        AstKind::BlockStatement(_)
            | AstKind::ForStatement(_)
            | AstKind::ForInStatement(_)
            | AstKind::ForOfStatement(_)
            | AstKind::SwitchStatement(_)
            | AstKind::CatchClause(_)
            | AstKind::Class(_)
            | AstKind::TSTypeAliasDeclaration(_)
            | AstKind::TSInterfaceDeclaration(_)
            | AstKind::TSMappedType(_)
            | AstKind::TSConditionalType(_)
            | AstKind::TSFunctionType(_)
            | AstKind::TSMethodSignature(_)
    );
    (hoists || nests).then(|| (kind.span(), hoists))
}

fn owner_of(kind: &AstKind<'_>) -> Option<(Span, Owner)> {
    let owner = match kind {
        AstKind::VariableDeclarator(node) if node.init.is_none() => Owner::Unassigned,
        _ if declares_a_parameter(kind) => Owner::Parameter,
        _ if declares_a_value(kind) => Owner::Value,
        _ => return None,
    };
    Some((kind.span(), owner))
}

fn declares_a_parameter(kind: &AstKind<'_>) -> bool {
    matches!(
        kind,
        AstKind::FormalParameter(_) | AstKind::FormalParameterRest(_) | AstKind::CatchParameter(_)
    )
}

fn declares_a_value(kind: &AstKind<'_>) -> bool {
    matches!(
        kind,
        AstKind::VariableDeclarator(_)
            | AstKind::Function(_)
            | AstKind::Class(_)
            | AstKind::TSEnumDeclaration(_)
            | AstKind::TSTypeAliasDeclaration(_)
            | AstKind::TSInterfaceDeclaration(_)
            | AstKind::TSNamespaceDeclaration(_)
            | AstKind::TSTypeParameter(_)
    )
}

fn loaded_module<'e, 'a>(expression: &'e Expression<'a>) -> Option<(Span, Option<&'e str>)> {
    match expression.get_inner_expression() {
        Expression::AwaitExpression(awaited) => loaded_module(&awaited.argument),
        Expression::ImportExpression(import) => Some((import.span, literal_text(&import.source))),
        Expression::CallExpression(call) if test_calls::loads_module(call) => Some((
            call.span,
            call.arguments
                .first()
                .and_then(oxc_ast::ast::Argument::as_expression)
                .and_then(literal_text),
        )),
        _ => None,
    }
}

impl<'a> Visit<'a> for Collector<'_> {
    fn enter_node(&mut self, kind: AstKind<'a>) {
        self.declare_named(&kind);
        match &kind {
            AstKind::VariableDeclaration(node) if node.kind == VariableDeclarationKind::Var => {
                self.declare_hoisted(node);
            }
            AstKind::ExpressionStatement(node) => self.facts.statements.push(node.span),
            AstKind::AssignmentExpression(node) => {
                self.facts.writes.push((node.left.span(), node.span));
            }
            _ => {}
        }
        self.enter_scope(&kind);
        self.owners.extend(owner_of(&kind));
    }

    fn leave_node(&mut self, kind: AstKind<'a>) {
        if scope_of(&kind).is_some() {
            self.scopes.pop();
        }
        if owner_of(&kind).is_some() {
            self.owners.pop();
        }
    }

    fn visit_program(&mut self, program: &Program<'a>) {
        self.record_setup_declarations(&program.body);
        walk::walk_program(self, program);
    }

    fn visit_binding_identifier(&mut self, id: &BindingIdentifier<'a>) {
        let (span, owner) = self
            .owners
            .last()
            .copied()
            .unwrap_or((id.span, Owner::Value));
        self.bind(
            id.name.as_str(),
            self.scope(),
            span,
            Origin::Declared(owner),
        );
    }

    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        self.facts.references.push(Reference {
            offset: id.span.start,
            name: id.name.as_str().to_owned(),
            member: None,
        });
    }

    fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
        let property = member.property.name.as_str().to_owned();
        if let Some((load, specifier)) = loaded_module(&member.object)
            && self.claimed.insert(load.start)
        {
            self.use_module(load.start, specifier, Selection::Named(property));
            walk::walk_static_member_expression(self, member);
            return;
        }
        match &member.object {
            Expression::Identifier(object) => self.facts.references.push(Reference {
                offset: object.span.start,
                name: object.name.as_str().to_owned(),
                member: Some(property),
            }),
            _ => walk::walk_static_member_expression(self, member),
        }
    }

    fn visit_variable_declarator(&mut self, declarator: &VariableDeclarator<'a>) {
        self.declare_loaded_module(declarator);
        walk::walk_variable_declarator(self, declarator);
    }

    fn visit_import_expression(&mut self, import: &ImportExpression<'a>) {
        if self.claimed.insert(import.span.start) {
            self.use_module(
                import.span.start,
                literal_text(&import.source),
                Selection::All,
            );
        }
        self.claimed.insert(import.source.span().start);
        walk::walk_import_expression(self, import);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let opens_group = self.visit_test_call(call);
        if test_calls::registers_mock(call) {
            self.claim_title(call);
        }
        if test_calls::loads_matching_modules(call) {
            self.use_module(call.span.start, None, Selection::All);
        }
        if test_calls::loads_module(call) {
            if self.claimed.insert(call.span.start) {
                let specifier = call
                    .arguments
                    .first()
                    .and_then(oxc_ast::ast::Argument::as_expression)
                    .and_then(literal_text);
                self.use_module(call.span.start, specifier, Selection::All);
            }
            self.claim_title(call);
        }
        walk::walk_call_expression(self, call);
        if opens_group {
            self.groups.pop();
        }
    }

    fn visit_string_literal(&mut self, literal: &StringLiteral<'a>) {
        if let Some(text) = literal.value.as_str()
            && (text.starts_with("./") || text.starts_with("../"))
            && !self.claimed.contains(&literal.span.start)
        {
            self.facts
                .module_uses
                .push((literal.span.start, ModuleUse::RelativePath(text.to_owned())));
        }
    }

    fn visit_import_declaration(&mut self, declaration: &ImportDeclaration<'a>) {
        for (local, binding) in import_bindings(declaration) {
            self.bind(
                &local,
                self.scope(),
                declaration.span,
                Origin::Import(binding),
            );
        }
    }

    fn visit_ts_import_equals_declaration(&mut self, declaration: &TSImportEqualsDeclaration<'a>) {
        let name = declaration.id.name.as_str();
        match import_equals_binding(declaration) {
            Some(binding) => {
                self.bind(
                    name,
                    self.scope(),
                    declaration.span,
                    Origin::Import(binding),
                );
            }
            None => {
                self.bind(
                    name,
                    self.scope(),
                    declaration.span,
                    Origin::Declared(Owner::Value),
                );
                walk::walk_ts_module_reference(self, &declaration.module_reference);
            }
        }
    }

    fn visit_ts_import_type(&mut self, import: &TSImportType<'a>) {
        let selection = match &import.qualifier {
            Some(TSImportTypeQualifier::Identifier(name)) => {
                Selection::Named(name.name.as_str().to_owned())
            }
            _ => Selection::All,
        };
        self.use_module(import.span.start, import.source.value.as_str(), selection);
        self.claimed.insert(import.source.span.start);
        walk::walk_ts_import_type(self, import);
    }

    fn visit_export_from_declaration(&mut self, _declaration: &ExportFromDeclaration<'a>) {}

    fn visit_export_all_declaration(&mut self, _declaration: &ExportAllDeclaration<'a>) {}
}
