use std::collections::{BTreeSet, HashSet};

use crate::commands::{
    advance_if_prefix, extract_percent_var_names, parse_commands, parse_set_assignment,
};
use crate::lexer::{BatchToken, BatchTokenKind};

use super::emit_code_line;

pub(super) fn check(
    tokens: &[BatchToken],
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    check_if_errorlevel_zero(tokens, code_lines, hits);
    check_percent_var_in_block(tokens, code_lines, hits);
}

fn check_if_errorlevel_zero(
    tokens: &[BatchToken],
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    for (idx, tok) in tokens.iter().enumerate() {
        if !(tok.cmd_start && tok.is_keyword("if")) {
            continue;
        }
        let cursor = advance_if_prefix(tokens, idx);
        if tokens
            .get(cursor)
            .is_some_and(|t| t.is_keyword("errorlevel"))
            && let Some(level_tok) = tokens.get(cursor + 1)
            && level_tok.kind == BatchTokenKind::Word
        {
            let trimmed = level_tok.text.trim_matches('"');
            if trimmed == "0" {
                emit_code_line(tok.line, "if-errorlevel-zero", code_lines, hits);
            }
        }
    }
}

fn check_percent_var_in_block(
    tokens: &[BatchToken],
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let parsed = parse_commands(tokens);
    let mut cmd_by_start: Vec<Option<usize>> = vec![None; tokens.len()];
    for (cmd_id, cmd) in parsed.commands.iter().enumerate() {
        cmd_by_start[cmd.start_token_idx] = Some(cmd_id);
    }

    let mut block_modified: Vec<HashSet<String>> = Vec::new();
    let mut in_for_list = false;
    let mut prev_was_in = false;
    let mut idx = 0usize;

    while idx < tokens.len() {
        let tok = &tokens[idx];
        if tok.is_op("(") {
            if prev_was_in {
                in_for_list = true;
            } else {
                block_modified.push(HashSet::new());
            }
            prev_was_in = false;
            idx += 1;
            continue;
        }
        if tok.is_op(")") {
            if in_for_list {
                in_for_list = false;
            } else {
                block_modified.pop();
            }
            prev_was_in = false;
            idx += 1;
            continue;
        }
        prev_was_in = tok.is_keyword("in");

        if in_for_list || block_modified.is_empty() {
            idx += 1;
            continue;
        }

        if let Some(cmd_id) = cmd_by_start[idx] {
            let cmd = &parsed.commands[cmd_id];
            if let Some(assign) = parse_set_assignment(tokens, cmd) {
                if assign.value_has_var {
                    for name in extract_percent_var_names(&assign.raw_value) {
                        if is_modified_in_blocks(&block_modified, &name) {
                            emit_code_line(
                                tokens[cmd.cmd_idx].line,
                                "percent-var-in-block",
                                code_lines,
                                hits,
                            );
                            break;
                        }
                    }
                }
                if let Some(top) = block_modified.last_mut() {
                    top.insert(assign.var_name_lower);
                }
            } else {
                for &t_idx in std::iter::once(&cmd.cmd_idx).chain(cmd.arg_indices.iter()) {
                    let arg_tok = &tokens[t_idx];
                    if !arg_tok.has_percent_var {
                        continue;
                    }
                    if extract_percent_var_names(&arg_tok.text)
                        .iter()
                        .any(|name| is_modified_in_blocks(&block_modified, name))
                    {
                        emit_code_line(arg_tok.line, "percent-var-in-block", code_lines, hits);
                    }
                }
            }
            idx = cmd.end_token_idx + 1;
            continue;
        }

        if tok.has_percent_var
            && extract_percent_var_names(&tok.text)
                .iter()
                .any(|name| is_modified_in_blocks(&block_modified, name))
        {
            emit_code_line(tok.line, "percent-var-in-block", code_lines, hits);
        }
        idx += 1;
    }
}

fn is_modified_in_blocks(stack: &[HashSet<String>], var_lower: &str) -> bool {
    stack.iter().any(|frame| frame.contains(var_lower))
}
