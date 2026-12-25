use std::collections::BTreeSet;

use oxc_ast::AstKind;
use oxc_ast::ast::{
    ArrowFunctionBody, BindingPattern, CallExpression, ClassElement, ClassHeritage, Declaration,
    Decorator, ExportDefaultDeclarationKind, Expression, FunctionBody, IdentifierReference,
    Program, PropertyKey, Statement, TSAccessibility, TSClassImplements, TSInterfaceHeritage,
    TSMappedType, TSNamespaceDeclaration, TSNamespaceDeclarationBody, TSTypeAnnotation, TSTypeName,
    TSTypeReference, VariableDeclaration, VariableDeclarationKind, VariableDeclarator,
};
use oxc_ast_visit::{Visit, walk};

use crate::declarations::{collect_binding_names, declaration_names_and_is_type};
use crate::signatures::{COMPONENT, DEFAULT_EXPORT, Signatures};

const COMPONENT_MACROS: [&str; 7] = [
    "defineProps",
    "withDefaults",
    "defineEmits",
    "defineSlots",
    "defineModel",
    "defineExpose",
    "$props",
];

pub(crate) fn collect_signatures(program: &Program<'_>) -> Signatures {
    let mut collector = SignatureCollector {
        callables: collect_callables(program),
        owner: String::new(),
        inferred: false,
        shadowed: Vec::new(),
        scope_starts: Vec::new(),
        signatures: Signatures::default(),
    };
    for stmt in &program.body {
        collector.collect_statement(stmt);
    }
    collector.signatures
}

fn collect_callables(program: &Program<'_>) -> BTreeSet<String> {
    let mut callables = BTreeSet::new();
    for stmt in &program.body {
        let Some(decl) = declaration_of(stmt) else {
            continue;
        };
        match decl {
            Declaration::FunctionDeclaration(_) | Declaration::ClassDeclaration(_) => {
                callables.extend(declaration_names_and_is_type(decl).0);
            }
            Declaration::VariableDeclaration(variables) => {
                for declarator in &variables.declarations {
                    if declarator.init.as_ref().is_some_and(is_callable) {
                        callables.extend(binding_names(&declarator.id));
                    }
                }
            }
            _ => {}
        }
    }
    callables
}

fn declaration_of<'b, 'a>(stmt: &'b Statement<'a>) -> Option<&'b Declaration<'a>> {
    match stmt {
        Statement::ExportDeclaration(export) => Some(&export.declaration),
        _ => stmt.as_declaration(),
    }
}

fn is_callable(init: &Expression<'_>) -> bool {
    matches!(
        init,
        Expression::ArrowFunctionExpression(_)
            | Expression::FunctionExpression(_)
            | Expression::ClassExpression(_)
            | Expression::CallExpression(_)
    )
}

fn binding_names(pattern: &BindingPattern<'_>) -> Vec<String> {
    let mut names = Vec::new();
    collect_binding_names(pattern, &mut names);
    names
}

fn is_component_macro(call: &CallExpression<'_>) -> bool {
    matches!(&call.callee, Expression::Identifier(id) if COMPONENT_MACROS.contains(&id.name.as_str()))
}

fn is_private_member(accessibility: Option<TSAccessibility>, key: &PropertyKey<'_>) -> bool {
    matches!(accessibility, Some(TSAccessibility::Private))
        || matches!(key, PropertyKey::PrivateIdentifier(_))
}

struct SignatureCollector {
    callables: BTreeSet<String>,
    owner: String,
    inferred: bool,
    shadowed: Vec<String>,
    scope_starts: Vec<usize>,
    signatures: Signatures,
}

impl SignatureCollector {
    fn record(&mut self, name: &str, declared_at: Option<u32>) {
        if self.shadowed.iter().any(|shadow| shadow == name) {
            return;
        }
        let declared_at = declared_at.filter(|_| !self.inferred);
        self.signatures.record(&self.owner, name, declared_at);
    }

    fn record_declared(&mut self, type_name: &TSTypeName<'_>) {
        if let TSTypeName::IdentifierReference(id) = type_name {
            self.record(id.name.as_str(), Some(id.span.start));
        }
    }

    fn with_owner(&mut self, owner: &str, collect: impl FnOnce(&mut Self)) {
        let previous = std::mem::replace(&mut self.owner, owner.to_owned());
        collect(self);
        self.owner = previous;
    }

    fn infer(&mut self, collect: impl FnOnce(&mut Self)) {
        let previous = std::mem::replace(&mut self.inferred, true);
        collect(self);
        self.inferred = previous;
    }

    fn collect_statement(&mut self, stmt: &Statement<'_>) {
        match stmt {
            Statement::ExportDefaultDeclaration(export) => {
                self.collect_default(&export.declaration)
            }
            Statement::ExpressionStatement(statement) => {
                self.collect_component_macro(&statement.expression, None);
            }
            _ => {
                if let Some(decl) = declaration_of(stmt) {
                    self.collect_declaration(decl);
                }
            }
        }
        if let Statement::ExportDeclaration(export) = stmt
            && let Declaration::VariableDeclaration(variables) = &export.declaration
            && variables.kind == VariableDeclarationKind::Let
        {
            self.with_owner(COMPONENT, |this| {
                this.infer(|this| this.visit_variable_declaration(variables));
            });
        }
    }

    fn collect_default(&mut self, declaration: &ExportDefaultDeclarationKind<'_>) {
        let is_declared = matches!(
            declaration,
            ExportDefaultDeclarationKind::FunctionDeclaration(_)
                | ExportDefaultDeclarationKind::ClassDeclaration(_)
                | ExportDefaultDeclarationKind::TSInterfaceDeclaration(_)
                | ExportDefaultDeclarationKind::ArrowFunctionExpression(_)
                | ExportDefaultDeclarationKind::FunctionExpression(_)
        );
        self.with_owner(DEFAULT_EXPORT, |this| {
            if is_declared {
                this.visit_export_default_declaration_kind(declaration);
            } else {
                this.infer(|this| this.visit_export_default_declaration_kind(declaration));
            }
        });
    }

    fn collect_declaration(&mut self, decl: &Declaration<'_>) {
        if let Declaration::VariableDeclaration(variables) = decl {
            self.collect_variables(variables);
            return;
        }
        for name in declaration_names_and_is_type(decl).0 {
            self.with_owner(&name, |this| this.visit_declaration(decl));
        }
    }

    fn collect_variables(&mut self, variables: &VariableDeclaration<'_>) {
        for declarator in &variables.declarations {
            let is_destructured = !matches!(declarator.id, BindingPattern::BindingIdentifier(_));
            for name in binding_names(&declarator.id) {
                self.with_owner(&name, |this| {
                    if is_destructured {
                        this.infer(|this| this.visit_variable_declarator(declarator));
                    } else {
                        this.visit_variable_declarator(declarator);
                    }
                });
            }
            if let Some(init) = &declarator.init {
                self.collect_component_macro(init, Some(declarator));
            }
        }
    }

    fn collect_component_macro(
        &mut self,
        expression: &Expression<'_>,
        declarator: Option<&VariableDeclarator<'_>>,
    ) {
        let Expression::CallExpression(call) = expression else {
            return;
        };
        if !is_component_macro(call) {
            return;
        }
        self.with_owner(COMPONENT, |this| {
            this.infer(|this| {
                this.visit_call_expression(call);
                if let Some(annotation) = declarator.and_then(|item| item.type_annotation.as_ref())
                {
                    this.visit_ts_type_annotation(annotation);
                }
            });
        });
    }

    fn collect_property(
        &mut self,
        annotation: Option<&TSTypeAnnotation<'_>>,
        value: Option<&Expression<'_>>,
    ) {
        if let Some(annotation) = annotation {
            self.visit_ts_type_annotation(annotation);
        } else if let Some(value) = value {
            self.infer(|this| this.visit_expression(value));
        }
    }
}

fn is_private_element(element: &ClassElement<'_>) -> bool {
    match element {
        ClassElement::PropertyDefinition(item) => is_private_member(item.accessibility, &item.key),
        ClassElement::AccessorProperty(item) => is_private_member(item.accessibility, &item.key),
        ClassElement::MethodDefinition(item) => is_private_member(item.accessibility, &item.key),
        ClassElement::TSIndexSignature(_) => false,
        ClassElement::StaticBlock(_) => true,
    }
}

impl<'a> Visit<'a> for SignatureCollector {
    fn enter_node(&mut self, kind: AstKind<'a>) {
        if let AstKind::TSTypeParameterDeclaration(declaration) = kind {
            let names = declaration.params.iter().map(|param| &param.name.name);
            self.shadowed
                .extend(names.map(|name| name.as_str().to_owned()));
        }
        self.scope_starts.push(self.shadowed.len());
    }

    fn leave_node(&mut self, _kind: AstKind<'a>) {
        if let Some(start) = self.scope_starts.pop() {
            self.shadowed.truncate(start);
        }
    }

    fn visit_function_body(&mut self, _body: &FunctionBody<'a>) {}

    fn visit_arrow_function_body(&mut self, _body: &ArrowFunctionBody<'a>) {}

    fn visit_decorator(&mut self, _decorator: &Decorator<'a>) {}

    fn visit_class_heritage(&mut self, heritage: &ClassHeritage<'a>) {
        if let Expression::Identifier(id) = &heritage.expression {
            self.record(id.name.as_str(), Some(id.span.start));
        } else {
            self.infer(|this| this.visit_expression(&heritage.expression));
        }
        if let Some(arguments) = &heritage.type_arguments {
            self.visit_ts_type_parameter_instantiation(arguments);
        }
    }

    fn visit_class_element(&mut self, element: &ClassElement<'a>) {
        if is_private_element(element) {
            return;
        }
        match element {
            ClassElement::PropertyDefinition(item) => {
                self.collect_property(item.type_annotation.as_deref(), item.value.as_ref());
            }
            ClassElement::AccessorProperty(item) => {
                self.collect_property(item.type_annotation.as_deref(), item.value.as_ref());
            }
            ClassElement::TSIndexSignature(signature) => {
                self.infer(|this| this.visit_ts_index_signature(signature));
            }
            _ => walk::walk_class_element(self, element),
        }
    }

    fn visit_variable_declarator(&mut self, declarator: &VariableDeclarator<'a>) {
        if let Some(annotation) = &declarator.type_annotation {
            self.visit_ts_type_annotation(annotation);
        }
        match &declarator.init {
            Some(
                init @ (Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)),
            ) => self.visit_expression(init),
            _ if declarator.type_annotation.is_some() => {}
            Some(Expression::Identifier(id)) => self.record(id.name.as_str(), None),
            Some(init) => self.infer(|this| this.visit_expression(init)),
            None => {}
        }
    }

    fn visit_ts_namespace_declaration(&mut self, namespace: &TSNamespaceDeclaration<'a>) {
        self.infer(|this| match &namespace.body {
            TSNamespaceDeclarationBody::TSNamespaceDeclaration(inner) => {
                this.visit_ts_namespace_declaration(inner);
            }
            TSNamespaceDeclarationBody::TSModuleBlock(block) => {
                for stmt in &block.body {
                    if (namespace.declare || matches!(stmt, Statement::ExportDeclaration(_)))
                        && let Some(decl) = declaration_of(stmt)
                    {
                        this.visit_declaration(decl);
                    }
                }
            }
        });
    }

    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        if self.callables.contains(id.name.as_str()) {
            self.record(id.name.as_str(), None);
        }
    }

    fn visit_ts_type_name(&mut self, type_name: &TSTypeName<'a>) {
        let mut root = type_name;
        while let TSTypeName::QualifiedName(qualified) = root {
            root = &qualified.left;
        }
        if let TSTypeName::IdentifierReference(id) = root {
            self.record(id.name.as_str(), None);
        }
    }

    fn visit_ts_type_reference(&mut self, reference: &TSTypeReference<'a>) {
        self.record_declared(&reference.type_name);
        walk::walk_ts_type_reference(self, reference);
    }

    fn visit_ts_interface_heritage(&mut self, heritage: &TSInterfaceHeritage<'a>) {
        self.record_declared(&heritage.type_name);
        walk::walk_ts_interface_heritage(self, heritage);
    }

    fn visit_ts_class_implements(&mut self, implemented: &TSClassImplements<'a>) {
        self.record_declared(&implemented.expression);
        walk::walk_ts_class_implements(self, implemented);
    }

    fn visit_ts_mapped_type(&mut self, mapped: &TSMappedType<'a>) {
        self.visit_ts_type(&mapped.constraint);
        self.shadowed.push(mapped.key.name.as_str().to_owned());
        if let Some(name_type) = &mapped.name_type {
            self.visit_ts_type(name_type);
        }
        if let Some(annotation) = &mapped.type_annotation {
            self.visit_ts_type(annotation);
        }
        self.shadowed.pop();
    }
}
