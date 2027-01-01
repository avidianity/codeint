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
            let tok = &tokens[idx];
            if !stmt_state.after_pipe && (tok.is_word_ci("describe") || tok.is_word_ci("context")) {
                let parsed = parse_pester_invocation(tokens, match_close, idx + 1, end);
                if let Some((body_open, body_close)) = parsed.body {
                    let next_stopped = stopped_groups + usize::from(parsed.is_stopped);
                    walk_range(
                        tokens,
                        match_close,
                        body_open + 1,
                        body_close,
                        next_stopped,
                        counts,
                    );
                    idx = body_close + 1;
                } else {
                    idx = parsed.end;
                }
                stmt_state = StmtState::new();
                continue;
            }
            if !stmt_state.after_pipe && tok.is_word_ci("it") {
                let parsed = parse_pester_invocation(tokens, match_close, idx + 1, end);
                if let Some((body_open, body_close)) = parsed.body {
                    if stopped_groups == 0 && !parsed.is_stopped {
                        counts.cases += 1;
                        walk_range(tokens, match_close, body_open + 1, body_close, 0, counts);
                    }
                    idx = body_close + 1;
                } else {
                    idx = parsed.end;
                }
                stmt_state = StmtState::new();
                continue;
            }
            if stopped_groups == 0 && is_assertion_command(tok) {
                counts.assertions += 1;
            }
        }
        stmt_state.advance(tokens, idx);
        idx += 1;
    }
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
    let mut is_stopped = false;
    let mut body: Option<(usize, usize)> = None;
    let mut pos = start;
    while pos < limit {
        let tok = &tokens[pos];
        if tok.is_newline()
            || tok.is_op(";")
            || tok.is_op("|")
            || tok.is_op("&&")
            || tok.is_op("||")
            || tok.is_op("}")
            || tok.is_op(")")
        {
            break;
        }
        if tok.is_dash_ci("-skip") || tok.is_dash_ci("-pending") {
            let (flag_active, next_pos) = read_switch_flag(tokens, pos, limit);
            is_stopped |= flag_active;
            pos = next_pos;
            continue;
        }
        if tok.is_dash_ci("-foreach") || tok.is_dash_ci("-testcases") {
            pos += 1;
            if pos < limit && tokens[pos].is_op(":") {
                pos += 1;
            }
            if pos < limit && is_empty_array_expr(tokens, match_close, pos, limit) {
                is_stopped = true;
            }
            if pos < limit
                && let Some(close) = match_close[pos]
                && close < limit
            {
                pos = close + 1;
                continue;
            }
            continue;
        }
        if tok.is_op("{")
            && let Some(close) = match_close[pos]
            && close < limit
        {
            body = Some((pos, close));
            pos = close + 1;
            continue;
        }
        if let Some(close) = match_close[pos]
            && close < limit
        {
            pos = close + 1;
            continue;
        }
        pos += 1;
    }
    PesterInvocation {
        is_stopped,
        body,
        end: pos,
    }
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
