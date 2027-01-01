use std::collections::BTreeSet;

use codeint_model::language::FlaggedLine;
use codeint_model::scan::{finalize_flagged, flag_range};

use crate::commands::{find_matching_paren, parse_commands, skip_if_header};
use crate::functions::normalize_label_target;
use crate::lexer::{BatchToken, BatchTokenKind};

pub const BATCH_FLAGGED_RULES: &[&str] = &[
    "else-after-return",
    "redundant-echo-off",
    "unnecessary-goto-next-line",
];

pub fn flagged_line_rules() -> impl Iterator<Item = &'static str> {
    BATCH_FLAGGED_RULES.iter().copied()
}

pub(crate) fn evaluate(tokens: &[BatchToken], code_lines: &BTreeSet<u32>) -> Vec<FlaggedLine> {
    let mut hits = BTreeSet::new();
    check_else_after_return(tokens, code_lines, &mut hits);
    check_redundant_echo_off(tokens, code_lines, &mut hits);
    check_unnecessary_goto_next_line(tokens, code_lines, &mut hits);
    finalize_flagged(hits)
}

fn check_else_after_return(
    tokens: &[BatchToken],
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let mut idx = 0usize;
    while idx < tokens.len() {
        let tok = &tokens[idx];
        if !(tok.cmd_start && tok.is_keyword("if")) {
            idx += 1;
            continue;
        }
        let body_start = skip_if_header(tokens, idx);
        let Some(then_close) = find_matching_paren(tokens, body_start) else {
            idx += 1;
            continue;
        };
        let else_idx = then_close + 1;
        if !tokens.get(else_idx).is_some_and(|t| t.is_keyword("else")) {
            idx += 1;
            continue;
        }
        let else_body_start = else_idx + 1;
        if tokens
            .get(else_body_start)
            .is_some_and(|t| t.is_keyword("if"))
        {
            idx += 1;
            continue;
        }
        let then_body = &tokens[body_start + 1..then_close];
        if block_ends_with_unconditional_exit(then_body, tokens[body_start].paren_depth + 1) {
            let else_end_line =
                if let Some(else_close) = find_matching_paren(tokens, else_body_start) {
                    tokens[else_close].end_line
                } else {
                    line_end_of_command(tokens, else_body_start)
                };
            flag_range(
                tokens[else_idx].line,
                else_end_line,
                "else-after-return",
                code_lines,
                hits,
            );
        }
        idx += 1;
    }
}

fn line_end_of_command(tokens: &[BatchToken], start: usize) -> u32 {
    let mut end_line = tokens.get(start).map_or(0, |t| t.end_line);
    for tok in tokens.iter().skip(start) {
        if tok.is_newline() {
            break;
        }
        end_line = end_line.max(tok.end_line);
    }
    end_line
}

fn block_ends_with_unconditional_exit(slice: &[BatchToken], body_depth: usize) -> bool {
    let mut last_stmt_idx: Option<usize> = None;
    let mut last_stmt_conditional = false;
    let mut current_conditional = false;

    for (idx, tok) in slice.iter().enumerate() {
        if tok.is_newline() && tok.paren_depth == body_depth {
            current_conditional = false;
            continue;
        }
        if tok.paren_depth != body_depth {
            continue;
        }
        if tok.is_op("&&") || tok.is_op("||") || tok.is_op("|") {
            current_conditional = true;
            last_stmt_conditional = true;
            continue;
        }
        if tok.is_op("&") {
            current_conditional = false;
            continue;
        }
        if tok.cmd_start && tok.kind == BatchTokenKind::Word {
            last_stmt_idx = Some(idx);
            last_stmt_conditional = current_conditional;
            if tok.is_keyword("if") || tok.is_keyword("for") {
                current_conditional = true;
            }
        }
    }

    if last_stmt_conditional {
        return false;
    }
    let Some(stmt_idx) = last_stmt_idx else {
        return false;
    };
    let head = &slice[stmt_idx];
    if head.is_keyword("exit") {
        return true;
    }
    if head.is_keyword("goto")
        && let Some(target) = slice.get(stmt_idx + 1)
        && target.kind == BatchTokenKind::Word
        && normalize_label_target(&target.text) == ":eof"
    {
        return true;
    }
    false
}

fn check_redundant_echo_off(
    tokens: &[BatchToken],
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let parsed = parse_commands(tokens);
    let mut echo_is_off = false;

    for cmd in &parsed.commands {
        let head = &tokens[cmd.cmd_idx];
        if !head.is_keyword("echo") || cmd.arg_indices.len() != 1 {
            continue;
        }
        let arg = &tokens[cmd.arg_indices[0]];
        if arg.has_quotes {
            continue;
        }
        let is_unconditional_top = cmd.paren_depth == 0
            && !cmd.inline_conditional
            && !matches!(cmd.preceded_by_op, Some("&&" | "||" | "|"));
        if arg.is_keyword("off") {
            if echo_is_off && is_unconditional_top && code_lines.contains(&head.line) {
                hits.insert((head.line, "redundant-echo-off"));
            } else if is_unconditional_top {
                echo_is_off = true;
            }
        } else if arg.is_keyword("on") {
            echo_is_off = false;
        }
    }
}

fn check_unnecessary_goto_next_line(
    tokens: &[BatchToken],
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let parsed = parse_commands(tokens);
    for cmd in &parsed.commands {
        let head = &tokens[cmd.cmd_idx];
        if !head.is_keyword("goto") {
            continue;
        }
        if cmd.inline_conditional
            || matches!(cmd.preceded_by_op, Some("&&" | "||" | "|"))
            || matches!(cmd.followed_by_op, Some("&&" | "||" | "|"))
        {
            continue;
        }
        let Some(&target_idx) = cmd.arg_indices.first() else {
            continue;
        };
        let target_norm = normalize_label_target(&tokens[target_idx].text);
        if target_norm == ":eof" {
            continue;
        }
        let mut next_idx = cmd.end_token_idx + 1;
        while next_idx < tokens.len() && tokens[next_idx].is_newline() {
            next_idx += 1;
        }
        if let Some(next_tok) = tokens.get(next_idx)
            && next_tok.kind == BatchTokenKind::Label
            && next_tok.text.to_ascii_lowercase() == target_norm
            && code_lines.contains(&head.line)
        {
            hits.insert((head.line, "unnecessary-goto-next-line"));
        }
    }
}
