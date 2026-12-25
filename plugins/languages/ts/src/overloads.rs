use oxc_ast::ast::{
    ClassElement, Declaration, ExportDefaultDeclarationKind, FormalParameter, Function,
    MethodDefinition, MethodDefinitionType, Statement,
};

use crate::local_bindings::declaration_of;

pub(crate) fn is_overloaded_function(
    previous: Option<&Statement<'_>>,
    stmt: &Statement<'_>,
) -> bool {
    let (Some(overload), Some(function)) = (previous.and_then(function_of), function_of(stmt))
    else {
        return false;
    };
    overload.body.is_none() && function.body.is_some() && overload.name() == function.name()
}

pub(crate) fn is_overloaded_method(
    previous: Option<&ClassElement<'_>>,
    method: &MethodDefinition<'_>,
) -> bool {
    let Some(ClassElement::MethodDefinition(overload)) = previous else {
        return false;
    };
    overload.value.body.is_none()
        && method.value.body.is_some()
        && overload.r#type != MethodDefinitionType::TSAbstractMethodDefinition
        && overload.r#static == method.r#static
        && overload.key.static_name() == method.key.static_name()
}

pub(crate) fn declares_property(parameter: &FormalParameter<'_>) -> bool {
    parameter.accessibility.is_some() || parameter.readonly || parameter.r#override
}

fn function_of<'b, 'a>(stmt: &'b Statement<'a>) -> Option<&'b Function<'a>> {
    if let Statement::ExportDefaultDeclaration(export) = stmt {
        return match &export.declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(function) => Some(function),
            _ => None,
        };
    }
    match declaration_of(stmt)? {
        Declaration::FunctionDeclaration(function) => Some(function),
        _ => None,
    }
}
