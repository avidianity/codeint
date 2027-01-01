use std::collections::BTreeSet;

use codeint_model::scan::{
    has_known_secret_token, is_secret_literal_value, is_sensitive_secret_name,
};

use crate::functions::skip_newlines;
use crate::lexer::{PsToken, PsTokenKind};

use super::{emit_line, strip_var_prefix, unquote_ps_string};

pub(super) fn check_stream(
    tokens: &[PsToken],
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    for (idx, tok) in tokens.iter().enumerate() {
        if tok.kind == PsTokenKind::String && !tok.has_interpolation {
            let content = unquote_ps_string(&tok.text);
            if has_known_secret_token(content) {
                emit_line(tok.line, "hardcoded-secret", code_lines, hits);
            }
        }
        if tok.is_op("=") && idx > 0 {
            check_assignment_secret(tokens, idx, code_lines, hits);
        }
    }
}

fn check_assignment_secret(
    tokens: &[PsToken],
    eq_idx: usize,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let lhs = &tokens[eq_idx - 1];
    let raw_name = match lhs.kind {
        PsTokenKind::Variable => strip_var_prefix(&lhs.text),
        PsTokenKind::Word if is_hashtable_key_start(tokens, eq_idx - 1) => lhs.text.as_str(),
        _ => return,
    };
    if !is_sensitive_secret_name(&to_snake_case(raw_name)) {
        return;
    }
    let rhs_idx = skip_newlines(tokens, eq_idx + 1, tokens.len());
    let Some(rhs) = tokens.get(rhs_idx) else {
        return;
    };
    if rhs.kind != PsTokenKind::String || rhs.has_interpolation {
        return;
    }
    let value = unquote_ps_string(&rhs.text);
    if is_secret_literal_value(value) {
        emit_line(lhs.line, "hardcoded-secret", code_lines, hits);
    }
}

fn is_hashtable_key_start(tokens: &[PsToken], idx: usize) -> bool {
    idx > 0 && {
        let prev = &tokens[idx - 1];
        prev.is_newline() || prev.is_op("@{") || prev.is_op(";")
    }
}

fn to_snake_case(ident: &str) -> String {
    let mut out = String::with_capacity(ident.len() + 4);
    let mut prev_lower = false;
    for ch in ident.chars() {
        if ch.is_ascii_uppercase() {
            if prev_lower {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
            prev_lower = false;
        } else {
            out.push(ch);
            prev_lower = ch.is_ascii_lowercase() || ch.is_ascii_digit();
        }
    }
    out
}
