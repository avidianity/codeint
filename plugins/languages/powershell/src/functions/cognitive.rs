use std::collections::{HashMap, HashSet};

use codeint_model::scan::SkipIndex;

use crate::lexer::{PsToken, PsTokenKind};

use super::{
    StmtState, build_matching_delims, collect_switch_clauses, find_do_closer_index,
    find_switch_body_open, is_foreach_loop, is_null_coalesce_lhs, is_ternary_question,
    skip_newlines,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum LogicalOp {
    And,
    Or,
    Xor,
    NullCoalesce,
}

struct CognitiveScorer<'a> {
    tokens: &'a [PsToken],
    match_close: &'a [Option<usize>],
    skip: &'a SkipIndex,
    fn_short_name: Option<&'a str>,
    score: u32,
    nesting: u32,
    brace_deltas: HashMap<usize, u32>,
    nesting_stack: Vec<u32>,
    do_closers: HashSet<usize>,
    current_logical: Option<LogicalOp>,
    counted_recursion: bool,
}

pub(super) fn score_range(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    end: usize,
    skip: &SkipIndex,
    fn_name: Option<&str>,
) -> u32 {
    let fn_short_name = fn_name.map(unqualified_callable_name);
    let mut scorer = CognitiveScorer {
        tokens,
        match_close,
        skip,
        fn_short_name,
        score: 0,
        nesting: 0,
        brace_deltas: HashMap::new(),
        nesting_stack: Vec::new(),
        do_closers: HashSet::new(),
        current_logical: None,
        counted_recursion: false,
    };
    scorer.walk(start, end);
    scorer.score
}

fn unqualified_callable_name(name: &str) -> &str {
    if let Some((_, short)) = name.rsplit_once(':') {
        return short;
    }
    if let Some((_, short)) = name.rsplit_once('.') {
        return short;
    }
    name
}

impl CognitiveScorer<'_> {
    fn walk(&mut self, start: usize, end: usize) {
        let mut stmt_state = StmtState::new();
        let mut idx = start;
        while idx < end {
            if let Some(skip_end) = self.skip.skip_end(idx) {
                idx = skip_end + 1;
                stmt_state = StmtState::new();
                self.current_logical = None;
                continue;
            }
            self.visit_token(idx, end, &stmt_state);
            stmt_state.advance(self.tokens, idx);
            idx += 1;
        }
    }

    fn try_visit_brace(&mut self, idx: usize, tok: &PsToken) -> bool {
        if tok.is_op("{") {
            let delta = self.brace_deltas.remove(&idx).unwrap_or(1);
            self.nesting = self.nesting.saturating_add(delta);
            self.nesting_stack.push(delta);
            self.current_logical = None;
            return true;
        }
        if tok.is_op("@{") {
            self.nesting_stack.push(0);
            self.current_logical = None;
            return true;
        }
        if tok.is_op("}") {
            if let Some(delta) = self.nesting_stack.pop() {
                self.nesting = self.nesting.saturating_sub(delta);
            }
            self.current_logical = None;
            return true;
        }
        false
    }

    fn visit_token(&mut self, idx: usize, end: usize, stmt_state: &StmtState) {
        let tok = &self.tokens[idx];
        if self.try_visit_brace(idx, tok) || self.try_visit_logical_or_ternary(idx, end, stmt_state)
        {
            return;
        }
        if tok.is_newline() || (tok.kind == PsTokenKind::Operator && resets_logical(&tok.text)) {
            self.current_logical = None;
        }
        if stmt_state.at_stmt_start && tok.kind == PsTokenKind::Word && !tok.has_escape {
            self.visit_stmt_word(idx, end, stmt_state.after_pipe);
        }
        self.score_sub_tokens(tok);
    }

    fn try_visit_logical_or_ternary(
        &mut self,
        idx: usize,
        end: usize,
        stmt_state: &StmtState,
    ) -> bool {
        let tok = &self.tokens[idx];
        if let Some(op) = logical_operator(self.tokens, idx) {
            self.observe_logical(op);
            return true;
        }
        if tok.is_op("?")
            && is_ternary_question(
                self.tokens,
                self.match_close,
                idx,
                end,
                stmt_state.at_stmt_start,
            )
        {
            self.add_nested();
            self.current_logical = None;
            return true;
        }
        false
    }

    fn score_sub_tokens(&mut self, tok: &PsToken) {
        for sub in &tok.sub_tokens {
            let sub_matches = build_matching_delims(sub);
            let sub_score = score_range(sub, &sub_matches, 0, sub.len(), &SkipIndex::empty(), None);
            self.score = self.score.saturating_add(sub_score);
        }
    }

    fn try_visit_loop_word(&mut self, idx: usize, end: usize, after_pipe: bool) -> bool {
        let tok = &self.tokens[idx];
        if tok.is_word_ci("if") || tok.is_word_ci("for") {
            self.add_nested();
            self.mark_header_body(idx, end, 1);
            self.current_logical = None;
            return true;
        }
        if tok.is_word_ci("foreach") {
            if is_foreach_loop(self.tokens, idx, end, after_pipe) {
                self.add_nested();
                self.mark_header_body(idx, end, 1);
                self.current_logical = None;
            }
            return true;
        }
        if tok.is_word_ci("while") {
            if !self.do_closers.remove(&idx) {
                self.add_nested();
                self.mark_header_body(idx, end, 1);
            }
            self.current_logical = None;
            return true;
        }
        if tok.is_word_ci("until") {
            self.do_closers.remove(&idx);
            self.current_logical = None;
            return true;
        }
        if tok.is_word_ci("do") {
            self.add_nested();
            if let Some((body_open, closer_idx)) =
                find_do_closer_index(self.tokens, self.match_close, idx, end)
            {
                self.brace_deltas.insert(body_open, 1);
                self.do_closers.insert(closer_idx);
            }
            self.current_logical = None;
            return true;
        }
        false
    }

    fn try_visit_branch_or_block_word(&mut self, idx: usize, end: usize) -> bool {
        let tok = &self.tokens[idx];
        if tok.is_word_ci("switch") {
            self.add_nested();
            self.mark_switch_braces(idx, end);
            self.current_logical = None;
            return true;
        }
        if tok.is_word_ci("elseif") {
            self.score = self.score.saturating_add(1);
            self.mark_header_body(idx, end, 1);
            self.current_logical = None;
            return true;
        }
        if tok.is_word_ci("else") {
            self.score = self.score.saturating_add(1);
            self.mark_next_brace(idx + 1, end, 1);
            self.current_logical = None;
            return true;
        }
        if tok.is_word_ci("catch") || tok.is_word_ci("trap") {
            self.add_nested();
            self.mark_catch_or_trap_body(idx, end);
            self.current_logical = None;
            return true;
        }
        if is_zero_nest_block_keyword(tok) {
            self.mark_next_brace(idx + 1, end, 0);
            self.current_logical = None;
            return true;
        }
        false
    }

    fn visit_stmt_word(&mut self, idx: usize, end: usize, after_pipe: bool) {
        if self.try_visit_loop_word(idx, end, after_pipe)
            || self.try_visit_branch_or_block_word(idx, end)
        {
            return;
        }
        let tok = &self.tokens[idx];
        if tok.is_word_ci("break") || tok.is_word_ci("continue") {
            self.check_labeled_jump(idx, end);
            return;
        }
        self.check_recursion(&tok.text);
    }

    fn add_nested(&mut self) {
        self.score = self.score.saturating_add(self.nesting.saturating_add(1));
    }

    fn observe_logical(&mut self, op: LogicalOp) {
        if self.current_logical != Some(op) {
            self.score = self.score.saturating_add(1);
            self.current_logical = Some(op);
        }
    }

    fn mark_next_brace(&mut self, from: usize, end: usize, delta: u32) {
        let pos = skip_newlines(self.tokens, from, end);
        if pos < end && self.tokens[pos].is_op("{") {
            self.brace_deltas.insert(pos, delta);
        }
    }

    fn mark_header_body(&mut self, kw_idx: usize, end: usize, delta: u32) {
        let mut pos = kw_idx + 1;
        while pos < end && self.tokens[pos].kind == PsTokenKind::DashWord {
            pos += 1;
        }
        pos = skip_newlines(self.tokens, pos, end);
        if pos < end
            && self.tokens[pos].is_op("(")
            && let Some(close_paren) = self.match_close[pos]
            && close_paren < end
        {
            self.mark_next_brace(close_paren + 1, end, delta);
        }
    }

    fn mark_catch_or_trap_body(&mut self, kw_idx: usize, end: usize) {
        let mut pos = kw_idx + 1;
        while pos < end {
            if self.tokens[pos].is_newline() || self.tokens[pos].is_op(",") {
                pos += 1;
                continue;
            }
            if self.tokens[pos].is_op("[")
                && let Some(close) = self.match_close[pos]
                && close < end
            {
                pos = close + 1;
                continue;
            }
            if self.tokens[pos].is_op("{") {
                self.brace_deltas.insert(pos, 1);
            }
            break;
        }
    }

    fn mark_switch_braces(&mut self, sw_idx: usize, end: usize) {
        let Some(body_open) = find_switch_body_open(self.tokens, self.match_close, sw_idx, end)
        else {
            return;
        };
        let Some(body_end) = self.match_close[body_open] else {
            return;
        };
        if body_end >= end {
            return;
        }
        self.brace_deltas.insert(body_open, 1);
        for clause in collect_switch_clauses(self.tokens, self.match_close, body_open, body_end) {
            self.brace_deltas.insert(clause.action_open, 0);
        }
    }

    fn check_labeled_jump(&mut self, idx: usize, end: usize) {
        self.current_logical = None;
        if idx + 1 < end
            && self.tokens[idx + 1].line == self.tokens[idx].line
            && matches!(
                self.tokens[idx + 1].kind,
                PsTokenKind::Word | PsTokenKind::Variable | PsTokenKind::String
            )
        {
            self.score = self.score.saturating_add(1);
        }
    }

    fn check_recursion(&mut self, called: &str) {
        if !self.counted_recursion
            && let Some(expected) = self.fn_short_name
            && unqualified_callable_name(called).eq_ignore_ascii_case(expected)
        {
            self.counted_recursion = true;
            self.score = self.score.saturating_add(1);
        }
    }
}

const ZERO_NEST_BLOCK_KEYWORDS: &[&str] = &[
    "try",
    "finally",
    "begin",
    "process",
    "end",
    "clean",
    "dynamicparam",
    "parallel",
    "sequence",
    "inlinescript",
];

fn is_zero_nest_block_keyword(tok: &PsToken) -> bool {
    ZERO_NEST_BLOCK_KEYWORDS.iter().any(|kw| tok.is_word_ci(kw))
}

fn logical_operator(tokens: &[PsToken], idx: usize) -> Option<LogicalOp> {
    let tok = &tokens[idx];
    if tok.is_dash_ci("-and") || tok.is_op("&&") {
        Some(LogicalOp::And)
    } else if tok.is_dash_ci("-or") || tok.is_op("||") {
        Some(LogicalOp::Or)
    } else if tok.is_dash_ci("-xor") {
        Some(LogicalOp::Xor)
    } else if (tok.is_op("??") || tok.is_op("??=")) && is_null_coalesce_lhs(tokens, idx) {
        Some(LogicalOp::NullCoalesce)
    } else {
        None
    }
}

fn resets_logical(op: &str) -> bool {
    matches!(op, ";" | "|" | "," | "=" | "+=" | "-=" | "*=" | "/=" | "%=")
}
