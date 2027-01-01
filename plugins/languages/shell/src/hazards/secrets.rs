use std::collections::BTreeSet;

use codeint_model::scan::{
    has_known_secret_token, is_secret_literal_value, is_sensitive_secret_name,
};

use crate::commands::parse_commands;
use crate::lexer::{ShellToken, ShellTokenKind, is_assignment_word};

use super::emit_line;

pub(super) fn check_stream(
    tokens: &[ShellToken],
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let parsed = parse_commands(tokens);
    for cmd in &parsed.commands {
        for &idx in &cmd.assignments {
            check_assignment_token(&tokens[idx], code_lines, hits);
        }
        if let Some(cmd_idx) = cmd.cmd_idx
            && is_decl_builtin(&tokens[cmd_idx])
        {
            for &idx in &cmd.arg_indices {
                check_assignment_token(&tokens[idx], code_lines, hits);
            }
        }
    }
    for tok in tokens {
        if tok.kind == ShellTokenKind::Word
            && !tok.has_var_expansion
            && has_known_secret_token(&tok.text)
        {
            emit_line(tok.line, "hardcoded-secret", code_lines, hits);
        }
    }
}

fn is_decl_builtin(tok: &ShellToken) -> bool {
    !tok.has_quotes
        && matches!(
            tok.text.as_str(),
            "export" | "local" | "readonly" | "declare" | "typeset"
        )
}

fn check_assignment_token(
    tok: &ShellToken,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    if tok.has_var_expansion || !is_assignment_word(&tok.text) {
        return;
    }
    let Some((name, raw_value)) = tok.text.split_once('=') else {
        return;
    };
    let clean_name = name.strip_suffix('+').unwrap_or(name);
    if !is_sensitive_secret_name(clean_name) {
        return;
    }
    let value = strip_outer_quotes(raw_value);
    if is_secret_literal_value(value) {
        emit_line(tok.line, "hardcoded-secret", code_lines, hits);
    }
}

fn strip_outer_quotes(value: &str) -> &str {
    if let Some(inner) = value.strip_prefix("$'").and_then(|s| s.strip_suffix('\'')) {
        return inner;
    }
    if let Some(inner) = value.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) {
        return inner;
    }
    if let Some(inner) = value.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        return inner;
    }
    value
}
