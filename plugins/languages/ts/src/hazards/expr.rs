use oxc_ast::ast::{
    Argument, BindingPattern, CallExpression, ChainElement, Expression, ObjectPropertyKind,
    PropertyKey,
};

pub(super) fn unwrap_expr<'a>(mut expr: &'a Expression<'a>) -> &'a Expression<'a> {
    loop {
        expr = crate::functions::unwrap_expression(expr);
        if let Expression::AwaitExpression(inner) = expr {
            expr = &inner.argument;
        } else {
            return expr;
        }
    }
}

pub(super) fn arg_expr<'a>(arg: &'a Argument<'a>) -> Option<&'a Expression<'a>> {
    arg.as_expression().map(unwrap_expr)
}

pub(super) fn string_literal_value<'a>(expr: &'a Expression<'a>) -> Option<&'a str> {
    match unwrap_expr(expr) {
        Expression::StringLiteral(literal) => literal.value.as_str(),
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => template
            .quasis
            .first()
            .and_then(|quasi| quasi.value.cooked)
            .and_then(|cooked| cooked.as_str()),
        _ => None,
    }
}

pub(super) fn is_string_literal_like(expr: &Expression<'_>) -> bool {
    string_literal_value(expr).is_some()
}

pub(super) fn is_numeric_literal(expr: &Expression<'_>) -> bool {
    matches!(unwrap_expr(expr), Expression::NumericLiteral(_))
}

pub(super) fn property_key_name<'a>(key: &'a PropertyKey<'a>) -> Option<&'a str> {
    match key {
        PropertyKey::StaticIdentifier(ident) => Some(ident.name.as_str()),
        PropertyKey::StringLiteral(literal) => literal.value.as_str(),
        _ => None,
    }
}

pub(super) fn member_property_name<'a>(
    expr: &'a Expression<'a>,
) -> Option<(&'a Expression<'a>, &'a str)> {
    match unwrap_expr(expr) {
        Expression::StaticMemberExpression(member) => {
            Some((unwrap_expr(&member.object), member.property.name.as_str()))
        }
        Expression::ComputedMemberExpression(member) => {
            let prop = string_literal_value(&member.expression)?;
            Some((unwrap_expr(&member.object), prop))
        }
        Expression::ChainExpression(chain) => match &chain.expression {
            ChainElement::StaticMemberExpression(member) => {
                Some((unwrap_expr(&member.object), member.property.name.as_str()))
            }
            ChainElement::ComputedMemberExpression(member) => {
                let prop = string_literal_value(&member.expression)?;
                Some((unwrap_expr(&member.object), prop))
            }
            _ => None,
        },
        _ => None,
    }
}

pub(super) fn identifier_name<'a>(expr: &'a Expression<'a>) -> Option<&'a str> {
    match unwrap_expr(expr) {
        Expression::Identifier(ident) => Some(ident.name.as_str()),
        _ => None,
    }
}

pub(super) fn callee_parts<'a>(callee: &'a Expression<'a>) -> (Option<&'a str>, Option<&'a str>) {
    let callee = unwrap_expr(callee);
    if let Some(name) = identifier_name(callee) {
        return (None, Some(name));
    }
    if let Some((obj, prop)) = member_property_name(callee) {
        let root = identifier_name(obj).or_else(|| member_property_name(obj).map(|(_, p)| p));
        return (root, Some(prop));
    }
    (None, None)
}

pub(super) fn object_property_value<'a>(
    expr: &'a Expression<'a>,
    target_key: &str,
) -> Option<&'a Expression<'a>> {
    let Expression::ObjectExpression(obj) = unwrap_expr(expr) else {
        return None;
    };
    for prop in &obj.properties {
        if let ObjectPropertyKind::ObjectProperty(entry) = prop
            && property_key_name(&entry.key) == Some(target_key)
        {
            return Some(unwrap_expr(&entry.value));
        }
    }
    None
}

pub(super) fn is_sanitizer_call(expr: &Expression<'_>) -> bool {
    let Expression::CallExpression(call) = unwrap_expr(expr) else {
        return false;
    };
    is_sanitizer_callee(call)
}

fn is_sanitizer_callee(call: &CallExpression<'_>) -> bool {
    let (receiver, method) = callee_parts(&call.callee);
    match (receiver, method) {
        (_, Some("sanitizeHtml" | "sanitizeHTML" | "sanitize" | "xss")) => true,
        (Some(recv), Some(name)) => {
            let lower_recv = recv.to_ascii_lowercase();
            let lower_name = name.to_ascii_lowercase();
            (lower_recv.contains("purify") || lower_recv.contains("sanitiz"))
                && lower_name.contains("sanitiz")
        }
        _ => false,
    }
}

pub(super) fn collect_binding_names(pattern: &BindingPattern<'_>, out: &mut Vec<String>) {
    match pattern {
        BindingPattern::BindingIdentifier(ident) => out.push(ident.name.as_str().to_owned()),
        BindingPattern::ObjectPattern(obj) => {
            for prop in &obj.properties {
                collect_binding_names(&prop.value, out);
            }
            if let Some(rest) = &obj.rest {
                collect_binding_names(&rest.argument, out);
            }
        }
        BindingPattern::ArrayPattern(arr) => {
            for elem in arr.elements.iter().flatten() {
                collect_binding_names(elem, out);
            }
            if let Some(rest) = &arr.rest {
                collect_binding_names(&rest.argument, out);
            }
        }
        BindingPattern::AssignmentPattern(assign) => {
            collect_binding_names(&assign.left, out);
        }
    }
}
