use std::collections::BTreeSet;

use codeint_model::language::FlaggedLine;
use codeint_model::scan::{finalize_flagged, flag_range};

use crate::commands::{ParsedCommands, find_matching_paren, skip_if_header};
use crate::functions::normalize_label_target;
use crate::lexer::{BatchToken, BatchTokenKind};

pub const BATCH_FLAGGED_RULES: &[&str] = &[
    "else-after-return",
    "redundant-echo-off",
    "unnecessary-goto-next-line",
];

struct FlaggedEval<'a> {
    tokens: &'a [BatchToken],
    parsed: &'a ParsedCommands<'a>,
    code_lines: &'a BTreeSet<u32>,
    hits: BTreeSet<(u32, &'static str)>,
}

pub(crate) fn evaluate(
    tokens: &[BatchToken],
    parsed: &ParsedCommands<'_>,
    code_lines: &BTreeSet<u32>,
) -> Vec<FlaggedLine> {
    let mut eval = FlaggedEval {
        tokens,
        parsed,
        code_lines,
        hits: BTreeSet::new(),
    };
    eval.check_else_after_return();
    eval.check_redundant_echo_off();
    eval.check_unnecessary_goto_next_line();
    finalize_flagged(eval.hits)
}

pub fn flagged_line_rules() -> impl Iterator<Item = &'static str> {
    BATCH_FLAGGED_RULES.iter().copied()
}

impl FlaggedEval<'_> {
    fn check_else_after_return(&mut self) {
        let line_end_lines = build_line_end_lines(self.tokens);
        for (idx, tok) in self.tokens.iter().enumerate() {
            if !(tok.cmd_start && tok.is_keyword("if")) {
                continue;
            }
            let body_start = skip_if_header(self.tokens, idx);
            let Some(then_close) = find_matching_paren(self.tokens, body_start) else {
                continue;
            };
            let else_idx = then_close + 1;
            if !self
                .tokens
                .get(else_idx)
                .is_some_and(|t| t.is_keyword("else"))
            {
                continue;
            }
            let else_body_start = else_idx + 1;
            if self
                .tokens
                .get(else_body_start)
                .is_some_and(|t| t.is_keyword("if"))
            {
                continue;
            }
            let then_body = &self.tokens[body_start + 1..then_close];
            if block_ends_with_unconditional_exit(
                then_body,
                self.tokens[body_start].paren_depth + 1,
            ) {
                let else_end_line =
                    if let Some(else_close) = find_matching_paren(self.tokens, else_body_start) {
                        self.tokens[else_close].end_line
                    } else {
                        line_end_lines.get(else_body_start).copied().unwrap_or(0)
                    };
                flag_range(
                    self.tokens[else_idx].line,
                    else_end_line,
                    "else-after-return",
                    self.code_lines,
                    &mut self.hits,
                );
            }
        }
    }

    fn check_redundant_echo_off(&mut self) {
        let mut echo_is_off = false;
        for cmd in &self.parsed.commands {
            let Some(arg) = single_unquoted_echo_arg(self.tokens, cmd) else {
                continue;
            };
            if arg.is_keyword("on") {
                echo_is_off = false;
                continue;
            }
            if arg.is_keyword("off") && is_unconditional_top_level(cmd) {
                let line = self.tokens[cmd.cmd_idx].line;
                if echo_is_off && self.code_lines.contains(&line) {
                    self.hits.insert((line, "redundant-echo-off"));
                } else {
                    echo_is_off = true;
                }
            }
        }
    }

    fn check_unnecessary_goto_next_line(&mut self) {
        for cmd in &self.parsed.commands {
            let Some(target_norm) = unconditional_goto_target(self.tokens, cmd) else {
                continue;
            };
            let line = self.tokens[cmd.cmd_idx].line;
            let matches_next_label = next_non_newline(self.tokens, cmd.end_token_idx + 1)
                .is_some_and(|tok| {
                    tok.kind == BatchTokenKind::Label
                        && tok.text.to_ascii_lowercase() == target_norm
                });
            if matches_next_label && self.code_lines.contains(&line) {
                self.hits.insert((line, "unnecessary-goto-next-line"));
            }
        }
    }
}

fn build_line_end_lines(tokens: &[BatchToken]) -> Vec<u32> {
    let mut end_lines = vec![0u32; tokens.len()];
    let mut current_max = 0u32;
    for (idx, tok) in tokens.iter().enumerate().rev() {
        if tok.is_newline() {
            end_lines[idx] = tok.end_line;
            current_max = 0;
        } else {
            current_max = current_max.max(tok.end_line);
            end_lines[idx] = current_max;
        }
    }
    end_lines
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
