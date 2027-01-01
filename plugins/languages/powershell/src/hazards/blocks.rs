use std::collections::{BTreeSet, HashSet};

use crate::flagged::{comparison_operands, find_catch_body, is_equality_dash_op};
use crate::functions::{StmtState, find_do_closer_index, is_foreach_loop, skip_newlines};
use crate::lexer::{PsToken, PsTokenKind};

use super::{HazardCtx, emit_line, normalize_var_name};

pub(super) fn check_stream(ctx: &mut HazardCtx<'_>) {
    check_null_and_empty_catch(ctx);
    let mut array_vars = HashSet::new();
    check_loops(ctx, 0, ctx.tokens.len(), false, &mut array_vars);
}

fn check_null_and_empty_catch(ctx: &mut HazardCtx<'_>) {
    let mut stmt_state = StmtState::new();
    for idx in 0..ctx.tokens.len() {
        if stmt_state.at_stmt_start && ctx.tokens[idx].is_word_ci("catch") {
            check_empty_catch(ctx, idx);
        }
        if is_equality_dash_op(&ctx.tokens[idx]) {
            check_null_on_right(ctx.tokens, idx, ctx.code_lines, ctx.hits);
        }
        stmt_state.advance(ctx.tokens, idx);
    }
}

fn check_empty_catch(ctx: &mut HazardCtx<'_>, catch_idx: usize) {
    let Some((open, close)) = find_catch_body(ctx.tokens, ctx.match_close, catch_idx) else {
        return;
    };
    let is_empty = ctx.tokens[open + 1..close]
        .iter()
        .all(|tok| tok.is_newline() || tok.is_op(";"));
    if is_empty {
        ctx.emit(ctx.tokens[catch_idx].line, "empty-catch-block");
    }
}

fn check_null_on_right(
    tokens: &[PsToken],
    op_idx: usize,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let Some((lhs_idx, rhs_idx)) = comparison_operands(tokens, op_idx) else {
        return;
    };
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

fn check_var_assignment(
    ctx: &mut HazardCtx<'_>,
    idx: usize,
    end: usize,
    in_loop: bool,
    array_vars: &mut HashSet<String>,
) {
    if ctx.tokens[idx].kind != PsTokenKind::Variable || idx + 1 >= end {
        return;
    }
    let op = &ctx.tokens[idx + 1];
    if op.is_op("=") {
        record_array_init(ctx.tokens, idx, end, array_vars);
    } else if in_loop && op.is_op("+=") {
        check_loop_array_append(ctx, idx, end, array_vars);
    }
}

fn record_array_init(tokens: &[PsToken], idx: usize, end: usize, array_vars: &mut HashSet<String>) {
    let rhs = skip_newlines(tokens, idx + 2, end);
    if rhs < end && is_array_init(tokens, idx, rhs) {
        array_vars.insert(normalize_var_name(&tokens[idx].text));
    }
}

fn check_loop_array_append(
    ctx: &mut HazardCtx<'_>,
    idx: usize,
    end: usize,
    array_vars: &HashSet<String>,
) {
    let tok = &ctx.tokens[idx];
    let name = normalize_var_name(&tok.text);
    let rhs = skip_newlines(ctx.tokens, idx + 2, end);
    let is_array_rhs =
        rhs < end && is_explicit_array_or_object_rhs(ctx.tokens, ctx.match_close, rhs, end);
    if array_vars.contains(&name) || is_array_rhs {
        ctx.emit(tok.line, "array-addition-in-loop");
    }
}

fn try_visit_nested_block(
    ctx: &mut HazardCtx<'_>,
    idx: usize,
    end: usize,
    in_loop: bool,
    stmt_state: &StmtState,
    array_vars: &mut HashSet<String>,
) -> Option<usize> {
    if let Some(next) = try_visit_piped_foreach(ctx, idx, end, stmt_state, array_vars) {
        return Some(next);
    }
    let tok = &ctx.tokens[idx];
    if stmt_state.at_stmt_start && tok.kind == PsTokenKind::Word && !tok.has_escape {
        return try_visit_word_block(ctx, idx, end, stmt_state.after_pipe, array_vars);
    }
    try_visit_bare_brace(ctx, idx, end, in_loop, array_vars)
}

fn try_visit_piped_foreach(
    ctx: &mut HazardCtx<'_>,
    idx: usize,
    end: usize,
    stmt_state: &StmtState,
    array_vars: &mut HashSet<String>,
) -> Option<usize> {
    if !stmt_state.at_stmt_start
        || !stmt_state.after_pipe
        || !is_foreach_object_cmd(&ctx.tokens[idx])
    {
        return None;
    }
    let (open, close) = find_brace_body_in_range(ctx.tokens, ctx.match_close, idx + 1, end, true)?;
    check_loops(ctx, open + 1, close, true, array_vars);
    Some(close + 1)
}

fn try_visit_bare_brace(
    ctx: &mut HazardCtx<'_>,
    idx: usize,
    end: usize,
    in_loop: bool,
    array_vars: &mut HashSet<String>,
) -> Option<usize> {
    if !ctx.tokens[idx].is_op("{") {
        return None;
    }
    let close = ctx.match_close[idx].filter(|&c| c < end)?;
    check_loops(ctx, idx + 1, close, in_loop, array_vars);
    Some(close + 1)
}

fn try_visit_word_block(
    ctx: &mut HazardCtx<'_>,
    idx: usize,
    end: usize,
    after_pipe: bool,
    array_vars: &mut HashSet<String>,
) -> Option<usize> {
    let tok = &ctx.tokens[idx];
    if is_callable_start(tok)
        && let Some((open, close)) =
            find_brace_body_in_range(ctx.tokens, ctx.match_close, idx + 1, end, false)
    {
        let mut fn_arrays = HashSet::new();
        check_loops(ctx, open + 1, close, false, &mut fn_arrays);
        return Some(close + 1);
    }
    let (open, close) = try_loop_body(ctx.tokens, ctx.match_close, idx, end, after_pipe)?;
    check_loops(ctx, open + 1, close, true, array_vars);
    Some(close + 1)
}

fn check_loops(
    ctx: &mut HazardCtx<'_>,
    start: usize,
    end: usize,
    in_loop: bool,
    array_vars: &mut HashSet<String>,
) {
    let mut stmt_state = StmtState::new();
    let mut idx = start;
    while idx < end {
        check_var_assignment(ctx, idx, end, in_loop, array_vars);
        if let Some(next_idx) =
            try_visit_nested_block(ctx, idx, end, in_loop, &stmt_state, array_vars)
        {
            idx = next_idx;
            stmt_state = StmtState::new();
            continue;
        }
        stmt_state.advance(ctx.tokens, idx);
        idx += 1;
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

fn find_paren_loop_body(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    end: usize,
) -> Option<(usize, usize)> {
    let mut pos = start;
    while pos < end && tokens[pos].kind == PsTokenKind::DashWord {
        pos += 1;
    }
    let paren_open = skip_newlines(tokens, pos, end);
    let paren_close = tokens
        .get(paren_open)
        .filter(|tok| paren_open < end && tok.is_op("("))
        .and_then(|_| match_close[paren_open])
        .filter(|&close| close < end)?;
    let brace_open = skip_newlines(tokens, paren_close + 1, end);
    let brace_close = tokens
        .get(brace_open)
        .filter(|tok| brace_open < end && tok.is_op("{"))
        .and_then(|_| match_close[brace_open])
        .filter(|&close| close < end)?;
    Some((brace_open, brace_close))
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
    is_paren_loop
        .then(|| find_paren_loop_body(tokens, match_close, idx + 1, end))
        .flatten()
}

fn is_foreach_object_cmd(tok: &PsToken) -> bool {
    tok.is_word_ci("foreach-object") || tok.is_word_ci("foreach") || tok.text == "%"
}

fn find_brace_body_in_range(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    end: usize,
    stop_at_pipeline_end: bool,
) -> Option<(usize, usize)> {
    let mut pos = start;
    while pos < end {
        let tok = &tokens[pos];
        if tok.is_op("{") {
            return match_close[pos]
                .filter(|&close| close < end)
                .map(|close| (pos, close));
        }
        if is_brace_search_stop(tok, stop_at_pipeline_end) {
            return None;
        }
        pos = next_brace_search_pos(match_close, pos, end, stop_at_pipeline_end);
    }
    None
}

fn is_brace_search_stop(tok: &PsToken, stop_at_pipeline_end: bool) -> bool {
    tok.is_op(";")
        || (stop_at_pipeline_end && (tok.is_newline() || tok.is_op("|") || tok.is_op("}")))
}

fn next_brace_search_pos(
    match_close: &[Option<usize>],
    pos: usize,
    end: usize,
    stop_at_pipeline_end: bool,
) -> usize {
    if !stop_at_pipeline_end && let Some(close) = match_close[pos].filter(|&c| c < end) {
        return close + 1;
    }
    pos + 1
}

fn is_callable_start(tok: &PsToken) -> bool {
    tok.is_word_ci("function")
        || tok.is_word_ci("filter")
        || tok.is_word_ci("workflow")
        || tok.is_word_ci("configuration")
}
