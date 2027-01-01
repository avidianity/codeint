use std::collections::{BTreeSet, HashSet};

use crate::flagged::{find_catch_body, is_equality_dash_op};
use crate::functions::{StmtState, find_do_closer_index, is_foreach_loop, skip_newlines};
use crate::lexer::{PsToken, PsTokenKind};

use super::{emit_line, normalize_var_name};

struct LoopScan<'a> {
    tokens: &'a [PsToken],
    match_close: &'a [Option<usize>],
    code_lines: &'a BTreeSet<u32>,
    hits: &'a mut BTreeSet<(u32, &'static str)>,
}

pub(super) fn check_stream(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    check_null_and_empty_catch(tokens, match_close, code_lines, hits);
    let mut scan = LoopScan {
        tokens,
        match_close,
        code_lines,
        hits,
    };
    let mut array_vars = HashSet::new();
    scan.check_loops(0, tokens.len(), false, &mut array_vars);
}

fn check_null_and_empty_catch(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let mut stmt_state = StmtState::new();
    for (idx, tok) in tokens.iter().enumerate() {
        if stmt_state.at_stmt_start && tok.is_word_ci("catch") {
            check_empty_catch(tokens, match_close, idx, code_lines, hits);
        }
        if is_equality_dash_op(tok) {
            check_null_on_right(tokens, idx, code_lines, hits);
        }
        stmt_state.advance(tokens, idx);
    }
}

fn check_empty_catch(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    catch_idx: usize,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let Some((open, close)) = find_catch_body(tokens, match_close, catch_idx) else {
        return;
    };
    let is_empty = tokens[open + 1..close]
        .iter()
        .all(|tok| tok.is_newline() || tok.is_op(";"));
    if is_empty {
        emit_line(
            tokens[catch_idx].line,
            "empty-catch-block",
            code_lines,
            hits,
        );
    }
}

fn check_null_on_right(
    tokens: &[PsToken],
    op_idx: usize,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let Some(lhs_idx) = prev_non_newline(tokens, op_idx) else {
        return;
    };
    let rhs_idx = skip_newlines(tokens, op_idx + 1, tokens.len());
    if rhs_idx >= tokens.len() {
        return;
    }
    let rhs = &tokens[rhs_idx];
    if rhs.kind != PsTokenKind::Variable || !rhs.text.eq_ignore_ascii_case("$null") {
        return;
    }
    let lhs = &tokens[lhs_idx];
    let valid_lhs = match lhs.kind {
        PsTokenKind::Variable => !lhs.text.eq_ignore_ascii_case("$null"),
        PsTokenKind::Operator => matches!(lhs.text.as_str(), ")" | "]"),
        PsTokenKind::Word => lhs_idx > 0 && tokens[lhs_idx - 1].is_op("."),
        _ => false,
    };
    if valid_lhs {
        emit_line(
            tokens[op_idx].line,
            "null-comparison-on-right",
            code_lines,
            hits,
        );
    }
}

impl LoopScan<'_> {
    fn check_loops(
        &mut self,
        start: usize,
        end: usize,
        in_loop: bool,
        array_vars: &mut HashSet<String>,
    ) {
        let mut stmt_state = StmtState::new();
        let mut idx = start;
        while idx < end {
            let tok = &self.tokens[idx];

            if tok.kind == PsTokenKind::Variable && idx + 1 < end {
                if self.tokens[idx + 1].is_op("=") {
                    let rhs = skip_newlines(self.tokens, idx + 2, end);
                    if rhs < end && is_array_init(self.tokens, idx, rhs) {
                        array_vars.insert(normalize_var_name(&tok.text));
                    }
                } else if in_loop && self.tokens[idx + 1].is_op("+=") {
                    let name = normalize_var_name(&tok.text);
                    let rhs = skip_newlines(self.tokens, idx + 2, end);
                    if array_vars.contains(&name)
                        || (rhs < end
                            && is_explicit_array_or_object_rhs(
                                self.tokens,
                                self.match_close,
                                rhs,
                                end,
                            ))
                    {
                        emit_line(
                            tok.line,
                            "array-addition-in-loop",
                            self.code_lines,
                            self.hits,
                        );
                    }
                }
            }

            if stmt_state.at_stmt_start
                && stmt_state.after_pipe
                && is_foreach_object_cmd(tok)
                && let Some((body_open, body_close)) =
                    find_scriptblock_arg(self.tokens, self.match_close, idx + 1, end)
            {
                self.check_loops(body_open + 1, body_close, true, array_vars);
                idx = body_close + 1;
                stmt_state = StmtState::new();
                continue;
            }

            if stmt_state.at_stmt_start && tok.kind == PsTokenKind::Word && !tok.has_escape {
                if is_callable_start(tok)
                    && let Some((body_open, body_close)) =
                        find_next_brace_body(self.tokens, self.match_close, idx + 1, end)
                {
                    let mut fn_arrays = HashSet::new();
                    self.check_loops(body_open + 1, body_close, false, &mut fn_arrays);
                    idx = body_close + 1;
                    stmt_state = StmtState::new();
                    continue;
                }
                if let Some((body_open, body_close)) = try_loop_body(
                    self.tokens,
                    self.match_close,
                    idx,
                    end,
                    stmt_state.after_pipe,
                ) {
                    self.check_loops(body_open + 1, body_close, true, array_vars);
                    idx = body_close + 1;
                    stmt_state = StmtState::new();
                    continue;
                }
            }

            if tok.is_op("{")
                && let Some(close) = self.match_close[idx]
                && close < end
            {
                self.check_loops(idx + 1, close, in_loop, array_vars);
                idx = close + 1;
                stmt_state = StmtState::new();
                continue;
            }

            stmt_state.advance(self.tokens, idx);
            idx += 1;
        }
    }
}

fn is_array_init(tokens: &[PsToken], var_idx: usize, rhs_idx: usize) -> bool {
    if tokens[rhs_idx].is_op("@(") {
        return true;
    }
    if var_idx >= 3 && tokens[var_idx - 1].is_op("]") {
        let mut cursor = var_idx - 2;
        while cursor > 0 && !tokens[cursor].is_op("[") {
            if tokens[cursor].is_word_ci("array") {
                return true;
            }
            cursor -= 1;
        }
    }
    false
}

fn is_explicit_array_or_object_rhs(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    rhs_idx: usize,
    end: usize,
) -> bool {
    let tok = &tokens[rhs_idx];
    if tok.is_op("@(") || tok.is_word_ci("new-object") {
        return true;
    }
    if tok.is_op("[")
        && let Some(close) = match_close[rhs_idx]
        && close < end
    {
        return tokens[rhs_idx + 1..close]
            .iter()
            .any(|t| t.is_word_ci("pscustomobject") || t.is_word_ci("psobject"));
    }
    false
}

fn try_loop_body(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    idx: usize,
    end: usize,
    after_pipe: bool,
) -> Option<(usize, usize)> {
    let tok = &tokens[idx];
    if tok.is_word_ci("do") {
        let (open, _) = find_do_closer_index(tokens, match_close, idx, end)?;
        let close = match_close[open]?;
        return (close < end).then_some((open, close));
    }
    let is_paren_loop = tok.is_word_ci("for")
        || tok.is_word_ci("while")
        || (tok.is_word_ci("foreach") && is_foreach_loop(tokens, idx, end, after_pipe));
    if !is_paren_loop {
        return None;
    }
    let mut pos = idx + 1;
    while pos < end && tokens[pos].kind == PsTokenKind::DashWord {
        pos += 1;
    }
    let paren_open = skip_newlines(tokens, pos, end);
    if paren_open >= end || !tokens[paren_open].is_op("(") {
        return None;
    }
    let paren_close = match_close[paren_open]?;
    if paren_close >= end {
        return None;
    }
    let brace_open = skip_newlines(tokens, paren_close + 1, end);
    if brace_open >= end || !tokens[brace_open].is_op("{") {
        return None;
    }
    let brace_close = match_close[brace_open]?;
    (brace_close < end).then_some((brace_open, brace_close))
}

fn is_foreach_object_cmd(tok: &PsToken) -> bool {
    tok.is_word_ci("foreach-object") || tok.is_word_ci("foreach") || tok.text == "%"
}

fn find_scriptblock_arg(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    end: usize,
) -> Option<(usize, usize)> {
    let mut pos = start;
    while pos < end {
        let tok = &tokens[pos];
        if tok.is_op("{") {
            let close = match_close[pos]?;
            return (close < end).then_some((pos, close));
        }
        if tok.is_newline() || tok.is_op("|") || tok.is_op(";") || tok.is_op("}") {
            return None;
        }
        pos += 1;
    }
    None
}

fn find_next_brace_body(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    end: usize,
) -> Option<(usize, usize)> {
    let mut pos = start;
    while pos < end {
        let tok = &tokens[pos];
        if tok.is_op("{") {
            let close = match_close[pos]?;
            return (close < end).then_some((pos, close));
        }
        if tok.is_op(";") {
            return None;
        }
        if let Some(close) = match_close[pos]
            && close < end
        {
            pos = close + 1;
            continue;
        }
        pos += 1;
    }
    None
}

fn is_callable_start(tok: &PsToken) -> bool {
    tok.is_word_ci("function")
        || tok.is_word_ci("filter")
        || tok.is_word_ci("workflow")
        || tok.is_word_ci("configuration")
}

fn prev_non_newline(tokens: &[PsToken], idx: usize) -> Option<usize> {
    let mut cur = idx;
    while cur > 0 {
        cur -= 1;
        if !tokens[cur].is_newline() {
            return Some(cur);
        }
    }
    None
}
