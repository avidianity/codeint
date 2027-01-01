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

type BatchFlaggedCheck = fn(&[BatchToken], &BTreeSet<u32>, &mut BTreeSet<(u32, &'static str)>);

pub(crate) fn evaluate(tokens: &[BatchToken], code_lines: &BTreeSet<u32>) -> Vec<FlaggedLine> {
    const CHECKS: &[BatchFlaggedCheck] = &[
        check_else_after_return,
        check_redundant_echo_off,
        check_unnecessary_goto_next_line,
    ];
    let mut hits = BTreeSet::new();
    for check in CHECKS {
        check(tokens, code_lines, &mut hits);
    }
    finalize_flagged(hits)
}

pub fn flagged_line_rules() -> impl Iterator<Item = &'static str> {
    BATCH_FLAGGED_RULES.iter().copied()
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

fn find_last_unconditional_stmt(slice: &[BatchToken], body_depth: usize) -> Option<usize> {
    let mut last_stmt_idx: Option<usize> = None;
    let mut last_stmt_conditional = false;
    let mut current_conditional = false;

    for (idx, tok) in slice.iter().enumerate() {
        if tok.paren_depth != body_depth {
            continue;
        }
        if tok.is_newline() || tok.is_op("&") {
            current_conditional = false;
        } else if is_conditional_connector(tok) {
            current_conditional = true;
            last_stmt_conditional = true;
        } else if tok.cmd_start && tok.kind == BatchTokenKind::Word {
            last_stmt_idx = Some(idx);
            last_stmt_conditional = current_conditional;
            current_conditional |= tok.is_keyword("if") || tok.is_keyword("for");
        }
    }

    (!last_stmt_conditional).then_some(last_stmt_idx).flatten()
}

fn is_conditional_connector(tok: &BatchToken) -> bool {
    tok.kind == BatchTokenKind::Operator && matches!(tok.text.as_str(), "&&" | "||" | "|")
}

fn block_ends_with_unconditional_exit(slice: &[BatchToken], body_depth: usize) -> bool {
    let Some(stmt_idx) = find_last_unconditional_stmt(slice, body_depth) else {
        return false;
    };
    let head = &slice[stmt_idx];
    if head.is_keyword("exit") {
        return true;
    }
    head.is_keyword("goto")
        && slice.get(stmt_idx + 1).is_some_and(|target| {
            target.kind == BatchTokenKind::Word && normalize_label_target(&target.text) == ":eof"
        })
}

fn is_unconditional_top_level(cmd: &crate::commands::BatchCommand<'_>) -> bool {
    cmd.paren_depth == 0
        && !cmd.inline_conditional
        && !matches!(cmd.preceded_by_op, Some("&&" | "||" | "|"))
}

fn single_unquoted_echo_arg<'a>(
    tokens: &'a [BatchToken],
    cmd: &crate::commands::BatchCommand<'_>,
) -> Option<&'a BatchToken> {
    if !tokens[cmd.cmd_idx].is_keyword("echo") || cmd.arg_indices.len() != 1 {
        return None;
    }
    let arg = &tokens[cmd.arg_indices[0]];
    (!arg.has_quotes).then_some(arg)
}

fn check_redundant_echo_off(
    tokens: &[BatchToken],
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let parsed = parse_commands(tokens);
    let mut echo_is_off = false;

    for cmd in &parsed.commands {
        let Some(arg) = single_unquoted_echo_arg(tokens, cmd) else {
            continue;
        };
        if arg.is_keyword("on") {
            echo_is_off = false;
            continue;
        }
        if arg.is_keyword("off") && is_unconditional_top_level(cmd) {
            let line = tokens[cmd.cmd_idx].line;
            if echo_is_off && code_lines.contains(&line) {
                hits.insert((line, "redundant-echo-off"));
            } else {
                echo_is_off = true;
            }
        }
    }
}

fn unconditional_goto_target(
    tokens: &[BatchToken],
    cmd: &crate::commands::BatchCommand<'_>,
) -> Option<String> {
    if !tokens[cmd.cmd_idx].is_keyword("goto")
        || cmd.inline_conditional
        || matches!(cmd.preceded_by_op, Some("&&" | "||" | "|"))
        || matches!(cmd.followed_by_op, Some("&&" | "||" | "|"))
    {
        return None;
    }
    let &target_idx = cmd.arg_indices.first()?;
    let target_norm = normalize_label_target(&tokens[target_idx].text);
    (target_norm != ":eof").then_some(target_norm)
}

fn next_non_newline(tokens: &[BatchToken], start: usize) -> Option<&BatchToken> {
    tokens[start..].iter().find(|tok| !tok.is_newline())
}

fn check_unnecessary_goto_next_line(
    tokens: &[BatchToken],
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let parsed = parse_commands(tokens);
    for cmd in &parsed.commands {
        let Some(target_norm) = unconditional_goto_target(tokens, cmd) else {
            continue;
        };
        let line = tokens[cmd.cmd_idx].line;
        let matches_next_label =
            next_non_newline(tokens, cmd.end_token_idx + 1).is_some_and(|tok| {
                tok.kind == BatchTokenKind::Label && tok.text.to_ascii_lowercase() == target_norm
            });
        if matches_next_label && code_lines.contains(&line) {
            hits.insert((line, "unnecessary-goto-next-line"));
        }
    }
}
