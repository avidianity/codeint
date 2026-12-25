use oxc_ast::ast::{
    Argument, ArrayExpressionElement, ChainElement, Expression, ObjectPropertyKind, TSType,
    TSTypeName, TSTypeParameterInstantiation,
};

pub(crate) struct CallShape<'b, 'a> {
    pub(crate) callee: &'b Expression<'a>,
    pub(crate) type_arguments: Option<&'b TSTypeParameterInstantiation<'a>>,
    pub(crate) arguments: &'b [Argument<'a>],
}

pub(crate) fn call_shape<'b, 'a>(expression: &'b Expression<'a>) -> Option<CallShape<'b, 'a>> {
    match expression {
        Expression::CallExpression(call) => Some(CallShape {
            callee: call.callee.without_parentheses(),
            type_arguments: call.type_arguments.as_deref(),
            arguments: &call.arguments,
        }),
        Expression::NewExpression(call) => Some(CallShape {
            callee: call.callee.without_parentheses(),
            type_arguments: call.type_arguments.as_deref(),
            arguments: &call.arguments,
        }),
        Expression::TaggedTemplateExpression(call) => Some(CallShape {
            callee: call.tag.without_parentheses(),
            type_arguments: call.type_arguments.as_deref(),
            arguments: &[],
        }),
        Expression::ChainExpression(chain) => match &chain.expression {
            ChainElement::CallExpression(call) => Some(CallShape {
                callee: call.callee.without_parentheses(),
                type_arguments: call.type_arguments.as_deref(),
                arguments: &call.arguments,
            }),
            _ => None,
        },
        _ => None,
    }
}

pub(crate) fn argument_expression<'b, 'a>(
    argument: &'b Argument<'a>,
) -> Option<&'b Expression<'a>> {
    match argument {
        Argument::SpreadElement(spread) => Some(&spread.argument),
        _ => argument.as_expression(),
    }
}

pub(crate) fn member_object<'b, 'a>(expression: &'b Expression<'a>) -> Option<&'b Expression<'a>> {
    let member = match expression {
        Expression::ChainExpression(chain) => chain.expression.as_member_expression(),
        _ => expression.as_member_expression(),
    };
    member.map(|member| member.object().without_parentheses())
}

pub(crate) fn read_source<'b, 'a>(expression: &'b Expression<'a>) -> &'b Expression<'a> {
    let mut source = expression.without_parentheses();
    loop {
        let inner = match source {
            Expression::AwaitExpression(item) => Some(&item.argument),
            Expression::TSNonNullExpression(item) => Some(&item.expression),
            _ => member_object(source),
        };
        match inner {
            Some(inner) => source = inner.without_parentheses(),
            None => return source,
        }
    }
}

pub(crate) fn root_name<'b>(expression: &'b Expression<'_>) -> Option<&'b str> {
    let mut source = read_source(expression);
    while let Some(call) = call_shape(source) {
        source = read_source(call.callee);
    }
    match source {
        Expression::Identifier(id) => Some(id.name.as_str()),
        _ => None,
    }
}

pub(crate) fn is_function(expression: &Expression<'_>) -> bool {
    matches!(
        expression,
        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
    )
}

pub(crate) fn is_const_assertion(assertion: &TSType<'_>) -> bool {
    matches!(
        assertion,
        TSType::TSTypeReference(reference)
            if matches!(&reference.type_name, TSTypeName::IdentifierReference(id) if id.name == "const")
    )
}

pub(crate) fn parts_with_the_same_type<'b, 'a>(
    expression: &'b Expression<'a>,
) -> Vec<&'b Expression<'a>> {
    match expression {
        Expression::ConditionalExpression(item) => vec![&item.consequent, &item.alternate],
        Expression::LogicalExpression(item) => vec![&item.left, &item.right],
        Expression::SequenceExpression(item) => item.expressions.last().into_iter().collect(),
        Expression::AssignmentExpression(item) => vec![&item.right],
        Expression::AwaitExpression(item) => vec![&item.argument],
        Expression::TSNonNullExpression(item) => vec![&item.expression],
        Expression::TSSatisfiesExpression(item) => vec![&item.expression],
        Expression::ArrayExpression(array) => array
            .elements
            .iter()
            .filter_map(array_element_expression)
            .collect(),
        Expression::ObjectExpression(object) => {
            object.properties.iter().map(property_value).collect()
        }
        _ => Vec::new(),
    }
}

fn array_element_expression<'b, 'a>(
    element: &'b ArrayExpressionElement<'a>,
) -> Option<&'b Expression<'a>> {
    match element {
        ArrayExpressionElement::SpreadElement(spread) => Some(&spread.argument),
        _ => element.as_expression(),
    }
}

fn property_value<'b, 'a>(property: &'b ObjectPropertyKind<'a>) -> &'b Expression<'a> {
    match property {
        ObjectPropertyKind::ObjectProperty(property) => &property.value,
        ObjectPropertyKind::SpreadProperty(spread) => &spread.argument,
    }
}
