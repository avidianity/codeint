#[cfg(test)]
mod tests;

use codeint_model::TestCounts;

use crate::functions::{StmtState, build_matching_delims};
use crate::lexer::{self, PsToken, PsTokenKind};

pub(crate) fn count(path: &str, text: &str) -> Option<TestCounts> {
    if !crate::is_supported_path(path) {
        return None;
    }
    let lexed = lexer::scan(text).ok()?;
    let match_close = build_matching_delims(&lexed.tokens);
    let mut counts = TestCounts::default();
    walk_range(
        &lexed.tokens,
        &match_close,
        0,
        lexed.tokens.len(),
        0,
        &mut counts,
    );
    Some(counts)
}

fn walk_range(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    end: usize,
    stopped_groups: usize,
    counts: &mut TestCounts,
) {
    let mut stmt_state = StmtState::new();
    let mut idx = start;
    while idx < end {
        if stmt_state.at_stmt_start {
            if let Some(next_idx) = try_walk_pester_block(
                tokens,
                match_close,
                idx,
                end,
                stmt_state.after_pipe,
                stopped_groups,
                counts,
            ) {
                idx = next_idx;
                stmt_state = StmtState::new();
                continue;
            }
            if stopped_groups == 0 && is_assertion_command(&tokens[idx]) {
                counts.assertions += 1;
            }
        }
        stmt_state.advance(tokens, idx);
        idx += 1;
    }
}

fn try_walk_pester_block(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    idx: usize,
    end: usize,
    after_pipe: bool,
    stopped_groups: usize,
    counts: &mut TestCounts,
) -> Option<usize> {
    if after_pipe {
        return None;
    }
    let tok = &tokens[idx];
    let is_group = tok.is_word_ci("describe") || tok.is_word_ci("context");
    if !is_group && !tok.is_word_ci("it") {
        return None;
    }
    let parsed = parse_pester_invocation(tokens, match_close, idx + 1, end);
    let Some((body_open, body_close)) = parsed.body else {
        return Some(parsed.end);
    };
    if is_group {
        let next_stopped = stopped_groups + usize::from(parsed.is_stopped);
        walk_range(
            tokens,
            match_close,
            body_open + 1,
            body_close,
            next_stopped,
            counts,
        );
    } else if stopped_groups == 0 && !parsed.is_stopped {
        counts.cases += 1;
        walk_range(tokens, match_close, body_open + 1, body_close, 0, counts);
    }
    Some(body_close + 1)
}

struct PesterInvocation {
    is_stopped: bool,
    body: Option<(usize, usize)>,
    end: usize,
}

fn parse_pester_invocation(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    limit: usize,
) -> PesterInvocation {
    let mut state = PesterInvocation {
        is_stopped: false,
        body: None,
        end: start,
    };
    let mut pos = start;
    while pos < limit && !is_invocation_terminator(&tokens[pos]) {
        pos = advance_pester_arg(tokens, match_close, pos, limit, &mut state);
    }
    state.end = pos;
    state
}

fn is_invocation_terminator(tok: &PsToken) -> bool {
    tok.is_newline()
        || (tok.kind == PsTokenKind::Operator
            && matches!(tok.text.as_str(), ";" | "|" | "&&" | "||" | "}" | ")"))
}

fn advance_pester_arg(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    pos: usize,
    limit: usize,
    state: &mut PesterInvocation,
) -> usize {
    let tok = &tokens[pos];
    if tok.is_dash_ci("-skip") || tok.is_dash_ci("-pending") {
        let (flag_active, next_pos) = read_switch_flag(tokens, pos, limit);
        state.is_stopped |= flag_active;
        return next_pos;
    }
    if tok.is_dash_ci("-foreach") || tok.is_dash_ci("-testcases") {
        return advance_foreach_arg(tokens, match_close, pos, limit, &mut state.is_stopped);
    }
    if let Some(close) = match_close[pos].filter(|&close| close < limit) {
        if tok.is_op("{") {
            state.body = Some((pos, close));
        }
        return close + 1;
    }
    pos + 1
}

fn advance_foreach_arg(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    flag_idx: usize,
    limit: usize,
    is_stopped: &mut bool,
) -> usize {
    let mut pos = flag_idx + 1;
    if pos < limit && tokens[pos].is_op(":") {
        pos += 1;
    }
    if pos < limit && is_empty_array_expr(tokens, match_close, pos, limit) {
        *is_stopped = true;
    }
    if pos < limit
        && let Some(close) = match_close[pos].filter(|&close| close < limit)
    {
        return close + 1;
    }
    pos
}

fn read_switch_flag(tokens: &[PsToken], flag_idx: usize, limit: usize) -> (bool, usize) {
    let mut pos = flag_idx + 1;
    if pos < limit && tokens[pos].is_op(":") {
        pos += 1;
        if pos < limit {
            let value = &tokens[pos];
            let active = !is_falsy_switch_value(value);
            return (active, pos + 1);
        }
    }
    (true, pos)
}

fn is_falsy_switch_value(tok: &PsToken) -> bool {
    (tok.kind == PsTokenKind::Variable && tok.text.eq_ignore_ascii_case("$false"))
        || (tok.kind == PsTokenKind::Number && tok.text == "0")
}

fn is_empty_array_expr(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    pos: usize,
    limit: usize,
) -> bool {
    if !(tokens[pos].is_op("@(") || tokens[pos].is_op("(")) {
        return false;
    }
    let Some(close) = match_close[pos] else {
        return false;
    };
    if close >= limit {
        return false;
    }
    tokens[pos + 1..close]
        .iter()
        .all(|tok| tok.is_newline() || tok.is_op(";"))
}

fn is_assertion_command(tok: &PsToken) -> bool {
    tok.is_word_ci("should")
        || tok.is_word_ci("assert-mockcalled")
        || tok.is_word_ci("assert-verifiablemock")
}
