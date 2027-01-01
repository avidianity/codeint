use std::collections::BTreeSet;

use codeint_model::scan::{
    has_known_secret_token, is_secret_literal_value, is_sensitive_secret_name,
};

use crate::commands::{parse_commands, parse_set_assignment};
use crate::lexer::{BatchToken, BatchTokenKind};

use super::emit_code_line;

pub(super) fn check(
    tokens: &[BatchToken],
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let parsed = parse_commands(tokens);
    for cmd in &parsed.commands {
        let Some(assign) = parse_set_assignment(tokens, cmd) else {
            continue;
        };
        if !assign.is_prompt
            && !assign.value_has_var
            && is_sensitive_secret_name(&assign.var_name_lower)
            && is_secret_literal_value(assign.raw_value.trim().trim_matches('"'))
        {
            emit_code_line(
                tokens[cmd.cmd_idx].line,
                "hardcoded-secret",
                code_lines,
                hits,
            );
        }
    }
    check_secret_tokens(tokens, code_lines, hits);
}

fn check_secret_tokens(
    tokens: &[BatchToken],
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    for tok in tokens {
        if tok.kind == BatchTokenKind::Word
            && !tok.has_var_expansion()
            && has_known_secret_token(&tok.text)
        {
            emit_code_line(tok.line, "hardcoded-secret", code_lines, hits);
        }
    }
}
