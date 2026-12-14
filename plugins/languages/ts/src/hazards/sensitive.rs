use oxc_ast::ast::{CallExpression, Expression, ObjectPropertyKind};

use super::expr::{
    arg_expr, callee_parts, member_property_name, property_key_name, string_literal_value,
    unwrap_expr,
};

const LOGGER_RECEIVERS: &[&str] = &[
    "console", "logger", "log", "pino", "winston", "bunyan", "consola",
];
const LOGGER_METHODS: &[&str] = &[
    "log", "info", "warn", "warning", "error", "debug", "trace", "fatal", "verbose", "silly", "dir",
];

const SENSITIVE_LAST_SEGMENTS: &[&str] = &[
    "password",
    "passwd",
    "pwd",
    "passphrase",
    "secret",
    "token",
    "apikey",
    "authorization",
    "cookie",
    "cookies",
    "credential",
    "credentials",
    "jwt",
    "otp",
    "cvv",
    "ssn",
    "email",
    "phone",
];

const SENSITIVE_COMPOUND_NAMES: &[&str] = &[
    "api_key",
    "private_key",
    "access_key",
    "secret_key",
    "client_secret",
    "credit_card",
    "card_number",
    "phone_number",
    "date_of_birth",
    "social_security",
    "session_id",
    "e_mail",
];

const SAFE_PREFIXES: &[&str] = &["has", "is"];
const SAFE_SUFFIXES: &[&str] = &[
    "count", "length", "len", "verified", "changed", "expired", "valid", "invalid", "required",
    "missing", "masked", "redacted", "at", "date", "time", "status", "enabled", "sent",
];

pub(super) fn is_logger_call(call: &CallExpression<'_>) -> bool {
    let (receiver, method) = callee_parts(&call.callee);
    let Some(method) = method else {
        return false;
    };
    if !LOGGER_METHODS.contains(&method) {
        return false;
    }
    let Some(receiver) = receiver else {
        return false;
    };
    let lower = receiver.to_ascii_lowercase();
    LOGGER_RECEIVERS.contains(&lower.as_str()) || lower.ends_with("logger")
}

pub(super) fn call_logs_sensitive_data(call: &CallExpression<'_>) -> bool {
    call.arguments
        .iter()
        .filter_map(arg_expr)
        .any(expr_mentions_sensitive_data)
}

fn expr_mentions_sensitive_data(expr: &Expression<'_>) -> bool {
    match unwrap_expr(expr) {
        Expression::Identifier(ident) => is_sensitive_field_name(ident.name.as_str()),
        Expression::StaticMemberExpression(_)
        | Expression::ComputedMemberExpression(_)
        | Expression::ChainExpression(_) => {
            member_property_name(expr).is_some_and(|(obj, prop)| {
                is_sensitive_field_name(prop) || expr_mentions_sensitive_data(obj)
            })
        }
        Expression::ObjectExpression(obj) => object_mentions_sensitive_data(obj),
        other => compound_mentions_sensitive_data(other),
    }
}

fn object_mentions_sensitive_data(obj: &oxc_ast::ast::ObjectExpression<'_>) -> bool {
    obj.properties.iter().any(|prop| match prop {
        ObjectPropertyKind::ObjectProperty(entry) => {
            !is_redacted_or_empty_value(&entry.value)
                && (property_key_name(&entry.key).is_some_and(is_sensitive_field_name)
                    || expr_mentions_sensitive_data(&entry.value))
        }
        ObjectPropertyKind::SpreadProperty(spread) => {
            expr_mentions_sensitive_data(&spread.argument)
        }
    })
}

fn compound_mentions_sensitive_data(expr: &Expression<'_>) -> bool {
    match expr {
        Expression::ArrayExpression(arr) => arr
            .elements
            .iter()
            .filter_map(|elem| elem.as_expression())
            .any(expr_mentions_sensitive_data),
        Expression::TemplateLiteral(template) => template
            .expressions
            .iter()
            .any(expr_mentions_sensitive_data),
        Expression::BinaryExpression(bin) => {
            expr_mentions_sensitive_data(&bin.left) || expr_mentions_sensitive_data(&bin.right)
        }
        Expression::LogicalExpression(logical) => {
            expr_mentions_sensitive_data(&logical.left)
                || expr_mentions_sensitive_data(&logical.right)
        }
        Expression::ConditionalExpression(cond) => {
            expr_mentions_sensitive_data(&cond.consequent)
                || expr_mentions_sensitive_data(&cond.alternate)
        }
        _ => false,
    }
}

fn is_redacted_or_empty_value(expr: &Expression<'_>) -> bool {
    match unwrap_expr(expr) {
        Expression::NullLiteral(_) | Expression::BooleanLiteral(_) => true,
        Expression::Identifier(ident) => ident.name.as_str() == "undefined",
        other => string_literal_value(other).is_some_and(is_redacted_literal),
    }
}

fn is_redacted_literal(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.chars().all(|ch| ch == '*') {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    lower.contains("redacted") || lower.contains("masked") || lower == "<hidden>"
}

pub(super) fn is_sensitive_field_name(raw: &str) -> bool {
    let segments = split_identifier_segments(raw);
    if segments.is_empty() {
        return false;
    }
    if segments
        .first()
        .is_some_and(|first| SAFE_PREFIXES.contains(&first.as_str()))
    {
        return false;
    }
    if segments.len() > 1
        && segments
            .last()
            .is_some_and(|last| SAFE_SUFFIXES.contains(&last.as_str()))
    {
        return false;
    }
    let joined = segments.join("_");
    if SENSITIVE_COMPOUND_NAMES
        .iter()
        .any(|compound| joined == *compound || joined.ends_with(&format!("_{compound}")))
    {
        return true;
    }
    segments
        .last()
        .is_some_and(|last| SENSITIVE_LAST_SEGMENTS.contains(&last.as_str()))
}

fn split_identifier_segments(raw: &str) -> Vec<String> {
    let mut segments = Vec::new();
    let mut current = String::new();
    let chars: Vec<char> = raw.chars().collect();
    for (idx, &ch) in chars.iter().enumerate() {
        if !ch.is_ascii_alphanumeric() {
            if !current.is_empty() {
                segments.push(std::mem::take(&mut current));
            }
            continue;
        }
        let prev_lower = idx > 0 && chars[idx - 1].is_ascii_lowercase();
        if ch.is_ascii_uppercase() && prev_lower && !current.is_empty() {
            segments.push(std::mem::take(&mut current));
        }
        current.push(ch.to_ascii_lowercase());
    }
    if !current.is_empty() {
        segments.push(current);
    }
    segments
}
