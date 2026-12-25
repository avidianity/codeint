use codeint_model::{SignatureNode, SignaturePart};
use oxc_ast::AstKind;
use oxc_ast::ast::{
    ArrowFunctionBody, BindingPattern, ClassBody, ClassElement, ClassHeritage, Declaration,
    Decorator, ExportDefaultDeclarationKind, Expression, FormalParameter, FormalParameters,
    FunctionBody, Program, PropertyKey, Statement, TSAccessibility, TSClassImplements,
    TSConditionalType, TSInterfaceHeritage, TSMappedType, TSNamespaceDeclaration,
    TSNamespaceDeclarationBody, TSType, TSTypeAnnotation, TSTypeName, TSTypeParameterDeclaration,
    TSTypeParameterInstantiation, TSTypeReference, VariableDeclaration, VariableDeclarationKind,
    VariableDeclarator,
};
use oxc_ast_visit::{Visit, walk};

use crate::declarations::declaration_names_and_is_type;
use crate::expressions::{
    CallShape, argument_expression, call_shape, is_const_assertion, is_function, member_object,
    parts_with_the_same_type, read_source,
};
use crate::inner_type_names::{ShadowedNames, inferred_type_names, namespace_type_names};
use crate::local_bindings::{LocalBindings, binding_names, declaration_of};
use crate::overloads::{declares_property, is_overloaded_function, is_overloaded_method};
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

const COMPONENT_WRAPPERS: [&str; 3] = ["memo", "forwardRef", "defineComponent"];

pub(crate) fn collect_signatures(program: &Program<'_>) -> Signatures {
    let mut collector = SignatureCollector {
        locals: LocalBindings::of(program),
        owner: SignatureNode::new(SignaturePart::Value, DEFAULT_EXPORT),
        inferred: false,
        shadowed: ShadowedNames::default(),
        scope_starts: Vec::new(),
        signatures: Signatures::default(),
    };
    let mut previous = None;
    for stmt in &program.body {
        if !is_overloaded_function(previous, stmt) {
            collector.collect_statement(stmt);
        }
        previous = Some(stmt);
    }
    collector.signatures
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Usage {
    Value,
    LibraryArgument,
    MethodArgument,
}

fn is_component_macro(call: &CallShape<'_, '_>) -> bool {
    matches!(call.callee, Expression::Identifier(id) if COMPONENT_MACROS.contains(&id.name.as_str()))
}

fn is_component_wrapper(callee: &Expression<'_>) -> bool {
    let name = match callee {
        Expression::Identifier(id) => id.name.as_str(),
        Expression::StaticMemberExpression(member) => member.property.name.as_str(),
        _ => return false,
    };
    COMPONENT_WRAPPERS.contains(&name)
}

fn is_private_member(accessibility: Option<TSAccessibility>, key: &PropertyKey<'_>) -> bool {
    matches!(accessibility, Some(TSAccessibility::Private))
        || matches!(key, PropertyKey::PrivateIdentifier(_))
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

struct SignatureCollector {
    locals: LocalBindings,
    owner: SignatureNode,
    inferred: bool,
    shadowed: ShadowedNames,
    scope_starts: Vec<usize>,
    signatures: Signatures,
}

impl SignatureCollector {
    fn record(&mut self, part: SignaturePart, name: &str) {
        let is_shadowed = part == SignaturePart::Type && self.shadowed.contains(name);
        if !is_shadowed {
            self.signatures
                .record(&self.owner, SignatureNode::new(part, name));
        }
    }

    fn record_written(&mut self, part: SignaturePart, name: &str, offset: u32) {
        self.record(part, name);
        if !self.inferred && !self.shadowed.contains(name) {
            self.signatures
                .record_written(&self.owner.name, name, offset);
        }
    }

    fn record_named_type(
        &mut self,
        type_name: &TSTypeName<'_>,
        type_arguments: Option<&TSTypeParameterInstantiation<'_>>,
    ) {
        match type_name {
            TSTypeName::IdentifierReference(id) => {
                self.record_written(SignaturePart::Type, id.name.as_str(), id.span.start);
            }
            _ => self.visit_ts_type_name(type_name),
        }
        if let Some(type_arguments) = type_arguments {
            self.visit_ts_type_parameter_instantiation(type_arguments);
        }
    }

    fn with_owner(&mut self, part: SignaturePart, name: &str, collect: impl FnOnce(&mut Self)) {
        let previous = std::mem::replace(&mut self.owner, SignatureNode::new(part, name));
        collect(self);
        self.owner = previous;
    }

    fn infer(&mut self, collect: impl FnOnce(&mut Self)) {
        let previous = std::mem::replace(&mut self.inferred, true);
        collect(self);
        self.inferred = previous;
    }

    fn with_inner_types(&mut self, names: Vec<String>, collect: impl FnOnce(&mut Self)) {
        let start = self.shadowed.len();
        self.shadowed.extend(names);
        collect(self);
        self.shadowed.truncate(start);
    }

    fn collect_statement(&mut self, stmt: &Statement<'_>) {
        match stmt {
            Statement::ExportDefaultDeclaration(export) => {
                self.collect_default(&export.declaration);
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
            self.with_owner(SignaturePart::Value, COMPONENT, |this| {
                this.infer(|this| this.visit_variable_declaration(variables));
            });
        }
    }

    fn collect_default(&mut self, declaration: &ExportDefaultDeclarationKind<'_>) {
        let part = match declaration {
            ExportDefaultDeclarationKind::TSInterfaceDeclaration(_) => SignaturePart::Type,
            _ => SignaturePart::Value,
        };
        self.with_owner(part, DEFAULT_EXPORT, |this| {
            match declaration.as_expression() {
                Some(expression) => this.collect_initializer(expression),
                None => this.visit_export_default_declaration_kind(declaration),
            }
        });
    }

    fn collect_declaration(&mut self, decl: &Declaration<'_>) {
        if let Declaration::VariableDeclaration(variables) = decl {
            self.collect_variables(variables);
            return;
        }
        let (names, is_type) = declaration_names_and_is_type(decl);
        for name in names {
            if is_type {
                self.with_owner(SignaturePart::Type, &name, |this| {
                    this.visit_declaration(decl);
                });
                continue;
            }
            self.with_owner(SignaturePart::Value, &name, |this| {
                this.visit_declaration(decl);
            });
            if let Declaration::FunctionDeclaration(function) = decl {
                self.collect_result_of(&name, |this| {
                    this.collect_result(
                        function.type_parameters.as_deref(),
                        function.return_type.as_deref(),
                    );
                });
            } else {
                self.link_type_and_value(&name);
            }
        }
    }

    fn link_type_and_value(&mut self, name: &str) {
        let type_node = SignatureNode::new(SignaturePart::Type, name);
        let value_node = SignatureNode::new(SignaturePart::Value, name);
        self.signatures.record(&type_node, value_node.clone());
        self.signatures.record(&value_node, type_node);
    }

    fn collect_result_of(&mut self, name: &str, collect: impl FnOnce(&mut Self)) {
        self.with_owner(SignaturePart::CallResult, name, |this| this.infer(collect));
    }

    fn collect_result(
        &mut self,
        type_parameters: Option<&TSTypeParameterDeclaration<'_>>,
        return_type: Option<&TSTypeAnnotation<'_>>,
    ) {
        self.with_inner_types(Vec::new(), |this| {
            if let Some(type_parameters) = type_parameters {
                this.visit_ts_type_parameter_declaration(type_parameters);
            }
            if let Some(return_type) = return_type {
                this.visit_ts_type_annotation(return_type);
            }
        });
    }

    fn collect_function(
        &mut self,
        type_parameters: Option<&TSTypeParameterDeclaration<'_>>,
        parameters: &FormalParameters<'_>,
        return_type: Option<&TSTypeAnnotation<'_>>,
    ) {
        self.with_inner_types(Vec::new(), |this| {
            if let Some(type_parameters) = type_parameters {
                this.visit_ts_type_parameter_declaration(type_parameters);
            }
            this.visit_formal_parameters(parameters);
            if let Some(return_type) = return_type {
                this.visit_ts_type_annotation(return_type);
            }
        });
    }

    fn collect_parameter_properties(&mut self, parameters: &FormalParameters<'_>) {
        for parameter in &parameters.items {
            if declares_property(parameter)
                && parameter.accessibility != Some(TSAccessibility::Private)
            {
                self.visit_formal_parameter(parameter);
            }
        }
    }

    fn collect_function_expression(&mut self, expression: &Expression<'_>, usage: Usage) {
        let (type_parameters, parameters, return_type) = match expression {
            Expression::ArrowFunctionExpression(arrow) => {
                (&arrow.type_parameters, &arrow.params, &arrow.return_type)
            }
            Expression::FunctionExpression(function) => (
                &function.type_parameters,
                &function.params,
                &function.return_type,
            ),
            _ => return,
        };
        if usage == Usage::Value {
            self.collect_function(
                type_parameters.as_deref(),
                parameters,
                return_type.as_deref(),
            );
        } else {
            self.collect_result(type_parameters.as_deref(), return_type.as_deref());
        }
    }

    fn collect_variables(&mut self, variables: &VariableDeclaration<'_>) {
        for declarator in &variables.declarations {
            if let BindingPattern::BindingIdentifier(id) = &declarator.id {
                let name = id.name.as_str();
                self.with_owner(SignaturePart::Value, name, |this| {
                    this.visit_variable_declarator(declarator);
                });
                if self.locals.is_function(name) {
                    self.collect_result_of(name, |this| this.collect_variable_result(declarator));
                }
            } else {
                self.collect_destructured(declarator);
            }
            if let Some(init) = &declarator.init {
                self.collect_component_macro(init, Some(declarator));
            }
        }
    }

    fn collect_destructured(&mut self, declarator: &VariableDeclarator<'_>) {
        let names = binding_names(&declarator.id);
        let Some(first) = names.first() else {
            return;
        };
        let source = SignatureNode::new(SignaturePart::Value, &format!("<source of {first}>"));
        for name in &names {
            let node = SignatureNode::new(SignaturePart::Value, name);
            self.signatures.record(&node, source.clone());
        }
        self.with_owner(source.part, &source.name, |this| {
            this.infer(
                |this| match (&declarator.type_annotation, &declarator.init) {
                    (Some(annotation), _) => this.visit_ts_type_annotation(annotation),
                    (None, Some(init)) => this.collect_destructured_source(init),
                    (None, None) => {}
                },
            );
        });
    }

    fn collect_destructured_source(&mut self, init: &Expression<'_>) {
        match call_shape(read_source(init)) {
            Some(call) if self.locals.is_local_callee(call.callee) => self.collect_call(&call),
            _ => self.collect_read(init),
        }
    }

    fn collect_variable_result(&mut self, declarator: &VariableDeclarator<'_>) {
        if let Some(annotation) = &declarator.type_annotation {
            if let TSType::TSFunctionType(function) = &annotation.type_annotation {
                self.collect_result(
                    function.type_parameters.as_deref(),
                    Some(&function.return_type),
                );
            }
        } else if let Some(init) = &declarator.init {
            self.collect_function_expression(init.without_parentheses(), Usage::MethodArgument);
        }
    }

    fn collect_component_macro(
        &mut self,
        expression: &Expression<'_>,
        declarator: Option<&VariableDeclarator<'_>>,
    ) {
        let Some(call) = call_shape(expression).filter(is_component_macro) else {
            return;
        };
        self.with_owner(SignaturePart::Value, COMPONENT, |this| {
            this.infer(|this| {
                this.collect_library_call(&call, Usage::Value);
                if let Some(annotation) = declarator.and_then(|item| item.type_annotation.as_ref())
                {
                    this.visit_ts_type_annotation(annotation);
                }
            });
        });
    }

    fn collect_annotation_or(
        &mut self,
        annotation: Option<&TSTypeAnnotation<'_>>,
        value: Option<&Expression<'_>>,
    ) {
        if let Some(annotation) = annotation {
            self.visit_ts_type_annotation(annotation);
        } else if let Some(value) = value {
            self.collect_initializer(value);
        }
    }

    fn collect_initializer(&mut self, init: &Expression<'_>) {
        let init = init.without_parentheses();
        if is_function(init) {
            self.collect_function_expression(init, Usage::Value);
        } else {
            self.infer(|this| this.collect_expression(init, Usage::Value));
        }
    }

    fn collect_expression(&mut self, expression: &Expression<'_>, usage: Usage) {
        let expression = expression.without_parentheses();
        if is_function(expression) {
            self.collect_function_expression(expression, usage);
        } else if let Expression::Identifier(id) = expression {
            self.collect_identifier(id.name.as_str(), usage);
        } else if usage != Usage::MethodArgument {
            self.collect_compound(expression, usage);
        }
    }

    fn collect_identifier(&mut self, name: &str, usage: Usage) {
        let is_function = self.locals.is_function(name);
        if usage == Usage::MethodArgument {
            if is_function {
                self.record(SignaturePart::CallResult, name);
            }
        } else if usage == Usage::Value
            || is_function
            || self.locals.is_class(name)
            || self.locals.is_library_result(name)
        {
            self.record(SignaturePart::Value, name);
        }
    }

    fn collect_compound(&mut self, expression: &Expression<'_>, usage: Usage) {
        for part in parts_with_the_same_type(expression) {
            self.collect_expression(part, usage);
        }
        if let Some(call) = call_shape(expression) {
            self.collect_call(&call);
        } else if member_object(expression).is_some() {
            self.collect_read(expression);
        }
        match expression {
            Expression::ClassExpression(class) => self.visit_class(class),
            Expression::TSAsExpression(item) => {
                self.collect_assertion(&item.type_annotation, &item.expression, usage);
            }
            Expression::TSTypeAssertion(item) => {
                self.collect_assertion(&item.type_annotation, &item.expression, usage);
            }
            Expression::TSInstantiationExpression(item) => {
                self.visit_ts_type_parameter_instantiation(&item.type_arguments);
                self.collect_expression(&item.expression, usage);
            }
            _ => {}
        }
    }

    fn collect_assertion(
        &mut self,
        asserted: &TSType<'_>,
        expression: &Expression<'_>,
        usage: Usage,
    ) {
        if is_const_assertion(asserted) {
            self.collect_expression(expression, usage);
        } else {
            self.visit_ts_type(asserted);
        }
    }

    fn collect_call(&mut self, call: &CallShape<'_, '_>) {
        if !self.locals.is_local_callee(call.callee) {
            let usage = if is_component_wrapper(call.callee) {
                Usage::Value
            } else if self.locals.is_from_library(call.callee) {
                Usage::LibraryArgument
            } else {
                Usage::MethodArgument
            };
            self.collect_library_call(call, usage);
            return;
        }
        if let Some(type_arguments) = call.type_arguments {
            self.visit_ts_type_parameter_instantiation(type_arguments);
        }
        match call.callee {
            Expression::Identifier(id) if self.locals.is_class(id.name.as_str()) => {
                self.record(SignaturePart::Type, id.name.as_str());
            }
            Expression::Identifier(id) => {
                self.record(SignaturePart::CallResult, id.name.as_str());
            }
            _ => self.collect_function_expression(call.callee, Usage::MethodArgument),
        }
    }

    fn collect_library_call(&mut self, call: &CallShape<'_, '_>, usage: Usage) {
        if let Some(type_arguments) = call.type_arguments {
            self.visit_ts_type_parameter_instantiation(type_arguments);
        }
        self.collect_read(call.callee);
        let is_method =
            member_object(call.callee).is_some_and(|object| !self.locals.is_module(object));
        let usage = if is_method {
            Usage::MethodArgument
        } else {
            usage
        };
        for argument in call.arguments.iter().filter_map(argument_expression) {
            self.collect_expression(argument, usage);
        }
    }

    fn collect_read(&mut self, expression: &Expression<'_>) {
        if !self.locals.is_from_library(expression) {
            return;
        }
        let source = read_source(expression);
        if let Some(call) = call_shape(source) {
            self.collect_call(&call);
        } else if let Expression::Identifier(id) = source {
            self.record(SignaturePart::Value, id.name.as_str());
        }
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

    fn visit_property_key(&mut self, _key: &PropertyKey<'a>) {}

    fn visit_expression(&mut self, expression: &Expression<'a>) {
        self.infer(|this| this.collect_expression(expression, Usage::Value));
    }

    fn visit_formal_parameter(&mut self, parameter: &FormalParameter<'a>) {
        if let Some(annotation) = &parameter.type_annotation {
            self.visit_ts_type_annotation(annotation);
            return;
        }
        self.visit_binding_pattern(&parameter.pattern);
        if let Some(initializer) = &parameter.initializer {
            self.collect_expression(initializer, Usage::Value);
        }
    }

    fn visit_class_heritage(&mut self, heritage: &ClassHeritage<'a>) {
        if let Expression::Identifier(id) = &heritage.expression {
            self.record_written(SignaturePart::Value, id.name.as_str(), id.span.start);
        } else {
            self.visit_expression(&heritage.expression);
        }
        if let Some(arguments) = &heritage.type_arguments {
            self.visit_ts_type_parameter_instantiation(arguments);
        }
    }

    fn visit_class_body(&mut self, body: &ClassBody<'a>) {
        let mut previous = None;
        for element in &body.body {
            match element {
                ClassElement::MethodDefinition(method)
                    if is_overloaded_method(previous, method) =>
                {
                    self.collect_parameter_properties(&method.value.params);
                }
                _ => self.visit_class_element(element),
            }
            previous = Some(element);
        }
    }

    fn visit_class_element(&mut self, element: &ClassElement<'a>) {
        if is_private_element(element) {
            return;
        }
        match element {
            ClassElement::PropertyDefinition(item) => {
                self.collect_annotation_or(item.type_annotation.as_deref(), item.value.as_ref())
            }
            ClassElement::AccessorProperty(item) => {
                self.collect_annotation_or(item.type_annotation.as_deref(), item.value.as_ref())
            }
            ClassElement::TSIndexSignature(signature) => {
                self.infer(|this| this.visit_ts_index_signature(signature));
            }
            _ => walk::walk_class_element(self, element),
        }
    }

    fn visit_variable_declarator(&mut self, declarator: &VariableDeclarator<'a>) {
        self.collect_annotation_or(
            declarator.type_annotation.as_deref(),
            declarator.init.as_ref(),
        );
    }

    fn visit_ts_namespace_declaration(&mut self, namespace: &TSNamespaceDeclaration<'a>) {
        self.infer(|this| match &namespace.body {
            TSNamespaceDeclarationBody::TSNamespaceDeclaration(inner) => {
                this.visit_ts_namespace_declaration(inner);
            }
            TSNamespaceDeclarationBody::TSModuleBlock(block) => {
                this.with_inner_types(namespace_type_names(block), |this| {
                    let mut previous = None;
                    for stmt in &block.body {
                        let is_visible =
                            namespace.declare || matches!(stmt, Statement::ExportDeclaration(_));
                        if is_visible
                            && !is_overloaded_function(previous, stmt)
                            && let Some(decl) = declaration_of(stmt)
                        {
                            this.visit_declaration(decl);
                        }
                        previous = Some(stmt);
                    }
                });
            }
        });
    }

    fn visit_ts_conditional_type(&mut self, conditional: &TSConditionalType<'a>) {
        self.visit_ts_type(&conditional.check_type);
        let inferred = inferred_type_names(&conditional.extends_type);
        self.with_inner_types(inferred, |this| {
            this.visit_ts_type(&conditional.extends_type);
            this.visit_ts_type(&conditional.true_type);
        });
        self.visit_ts_type(&conditional.false_type);
    }

    fn visit_ts_type_name(&mut self, type_name: &TSTypeName<'a>) {
        let mut root = type_name;
        while let TSTypeName::QualifiedName(qualified) = root {
            root = &qualified.left;
        }
        if let TSTypeName::IdentifierReference(id) = root {
            self.record(SignaturePart::Value, id.name.as_str());
        }
    }

    fn visit_ts_type_reference(&mut self, reference: &TSTypeReference<'a>) {
        self.record_named_type(&reference.type_name, reference.type_arguments.as_deref());
    }

    fn visit_ts_interface_heritage(&mut self, heritage: &TSInterfaceHeritage<'a>) {
        self.record_named_type(&heritage.type_name, heritage.type_arguments.as_deref());
    }

    fn visit_ts_class_implements(&mut self, implemented: &TSClassImplements<'a>) {
        self.record_named_type(
            &implemented.expression,
            implemented.type_arguments.as_deref(),
        );
    }

    fn visit_ts_mapped_type(&mut self, mapped: &TSMappedType<'a>) {
        self.visit_ts_type(&mapped.constraint);
        self.with_inner_types(vec![mapped.key.name.as_str().to_owned()], |this| {
            if let Some(name_type) = &mapped.name_type {
                this.visit_ts_type(name_type);
            }
            if let Some(annotation) = &mapped.type_annotation {
                this.visit_ts_type(annotation);
            }
        });
    }
}
