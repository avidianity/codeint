use std::collections::{BTreeSet, HashSet};

use crate::commands::{
    ParsedCommands, advance_if_prefix, extract_percent_var_names, parse_set_assignment,
};
use crate::lexer::{BatchToken, BatchTokenKind};

use super::emit_code_line;

pub(super) fn check(
    tokens: &[BatchToken],
    parsed: &ParsedCommands<'_>,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    check_if_errorlevel_zero(tokens, code_lines, hits);
    check_percent_var_in_block(tokens, parsed, code_lines, hits);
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
        let is_zero_level = tokens
            .get(cursor)
            .is_some_and(|t| t.is_keyword("errorlevel"))
            && tokens.get(cursor + 1).is_some_and(|level_tok| {
                level_tok.kind == BatchTokenKind::Word && level_tok.text.trim_matches('"') == "0"
            });
        if is_zero_level {
            emit_code_line(tok.line, "if-errorlevel-zero", code_lines, hits);
        }
    }
}

struct BlockVarState {
    modified: Vec<HashSet<String>>,
    in_for_list: bool,
    prev_was_in: bool,
}

impl BlockVarState {
    fn new() -> Self {
        Self {
            modified: Vec::new(),
            in_for_list: false,
            prev_was_in: false,
        }
    }

    fn handle_paren(&mut self, tok: &BatchToken) -> bool {
        if tok.is_op("(") {
            if self.prev_was_in {
                self.in_for_list = true;
            } else {
                self.modified.push(HashSet::new());
            }
            self.prev_was_in = false;
            return true;
        }
        if tok.is_op(")") {
            if self.in_for_list {
                self.in_for_list = false;
            } else {
                self.modified.pop();
            }
            self.prev_was_in = false;
            return true;
        }
        false
    }

    fn references_modified(&self, text: &str) -> bool {
        extract_percent_var_names(text)
            .iter()
            .any(|name| self.modified.iter().any(|frame| frame.contains(name)))
    }

    fn inspect_command(
        &mut self,
        tokens: &[BatchToken],
        cmd: &crate::commands::BatchCommand<'_>,
        code_lines: &BTreeSet<u32>,
        hits: &mut BTreeSet<(u32, &'static str)>,
    ) {
        if let Some(assign) = parse_set_assignment(tokens, cmd) {
            if assign.value_has_var && self.references_modified(&assign.raw_value) {
                emit_code_line(
                    tokens[cmd.cmd_idx].line,
                    "percent-var-in-block",
                    code_lines,
                    hits,
                );
            }
            if let Some(top) = self.modified.last_mut() {
                top.insert(assign.var_name_lower);
            }
            return;
        }
        for &t_idx in std::iter::once(&cmd.cmd_idx).chain(cmd.arg_indices.iter()) {
            let arg_tok = &tokens[t_idx];
            if arg_tok.has_percent_var && self.references_modified(&arg_tok.text) {
                emit_code_line(arg_tok.line, "percent-var-in-block", code_lines, hits);
            }
        }
    }
}

fn check_percent_var_in_block(
    tokens: &[BatchToken],
    parsed: &ParsedCommands<'_>,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let mut cmd_by_start: Vec<Option<usize>> = vec![None; tokens.len()];
    for (cmd_id, cmd) in parsed.commands.iter().enumerate() {
        cmd_by_start[cmd.start_token_idx] = Some(cmd_id);
    }

    let mut state = BlockVarState::new();
    let mut idx = 0usize;
    while idx < tokens.len() {
        let tok = &tokens[idx];
        if state.handle_paren(tok) {
            idx += 1;
            continue;
        }
        state.prev_was_in = tok.is_keyword("in");
        if state.in_for_list || state.modified.is_empty() {
            idx += 1;
            continue;
        }
        if let Some(cmd_id) = cmd_by_start[idx] {
            let cmd = &parsed.commands[cmd_id];
            state.inspect_command(tokens, cmd, code_lines, hits);
            idx = cmd.end_token_idx + 1;
            continue;
        }
        if tok.has_percent_var && state.references_modified(&tok.text) {
            emit_code_line(tok.line, "percent-var-in-block", code_lines, hits);
        }
        idx += 1;
    }
}
