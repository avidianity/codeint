use codeint_model::scan::SkipIndex;

use crate::lexer::{BatchToken, BatchTokenKind};

use super::normalize_label_target;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ChainOp {
    And,
    Or,
}

struct CognitiveWalker<'a> {
    tokens: &'a [BatchToken],
    skip_map: &'a SkipIndex,
    sub_name_lower: Option<String>,
    score: u32,
    nesting: u32,
    pending_branch_block: bool,
    in_for_header: bool,
    paren_nesting: Vec<bool>,
    chain_op: Option<ChainOp>,
    counted_recursion: bool,
}

pub(super) fn score_range(
    tokens: &[BatchToken],
    start: usize,
    end: usize,
    skip_map: &SkipIndex,
    sub_name: Option<&str>,
) -> u32 {
    let mut walker = CognitiveWalker {
        tokens,
        skip_map,
        sub_name_lower: sub_name.map(str::to_ascii_lowercase),
        score: 0,
        nesting: 0,
        pending_branch_block: false,
        in_for_header: false,
        paren_nesting: Vec::new(),
        chain_op: None,
        counted_recursion: false,
    };
    walker.walk(start, end);
    walker.score
}

impl CognitiveWalker<'_> {
    fn walk(&mut self, start: usize, end: usize) {
        let mut idx = start;
        while idx < end {
            if let Some(skip_end) = self.skip_map.skip_end(idx) {
                idx = skip_end + 1;
                self.reset_line_state();
                continue;
            }
            let step = self.visit(idx, end);
            idx += step;
        }
    }

    fn reset_line_state(&mut self) {
        self.chain_op = None;
        self.pending_branch_block = false;
        self.in_for_header = false;
    }

    fn visit_operator(&mut self, op: &str) {
        match op {
            "&&" => self.record_chain(ChainOp::And),
            "||" => self.record_chain(ChainOp::Or),
            "(" => {
                self.chain_op = None;
                let adds_nest = self.pending_branch_block && !self.in_for_header;
                self.pending_branch_block = false;
                self.paren_nesting.push(adds_nest);
                if adds_nest {
                    self.nesting = self.nesting.saturating_add(1);
                }
            }
            ")" => {
                self.chain_op = None;
                if self.paren_nesting.pop().unwrap_or(false) {
                    self.nesting = self.nesting.saturating_sub(1);
                }
            }
            _ => self.chain_op = None,
        }
    }

    fn visit(&mut self, idx: usize, end: usize) -> usize {
        let tok = &self.tokens[idx];
        if tok.is_newline() {
            self.reset_line_state();
            return 1;
        }
        if tok.kind == BatchTokenKind::Operator {
            self.visit_operator(tok.text.as_str());
            return 1;
        }
        if self.in_for_header && tok.is_keyword("do") {
            self.in_for_header = false;
            self.pending_branch_block = true;
            self.chain_op = None;
            return 1;
        }
        if !tok.cmd_start {
            return 1;
        }
        self.visit_command(idx, end)
    }

    fn visit_command(&mut self, idx: usize, end: usize) -> usize {
        let tok = &self.tokens[idx];
        if tok.is_keyword("else") {
            self.score = self.score.saturating_add(1);
            self.chain_op = None;
            self.pending_branch_block = true;
            if idx + 1 < end && self.tokens[idx + 1].is_keyword("if") {
                return 2;
            }
            return 1;
        }
        if tok.is_keyword("if") {
            self.score = self.score.saturating_add(self.nesting.saturating_add(1));
            self.chain_op = None;
            self.pending_branch_block = true;
            return 1;
        }
        if tok.is_keyword("for") {
            self.score = self.score.saturating_add(self.nesting.saturating_add(1));
            self.chain_op = None;
            self.in_for_header = true;
            return 1;
        }
        if tok.is_keyword("goto") {
            self.check_goto(idx, end);
            return 1;
        }
        if tok.is_keyword("call") {
            self.check_recursion(idx, end);
            return 1;
        }
        1
    }

    fn record_chain(&mut self, op: ChainOp) {
        if self.chain_op != Some(op) {
            self.score = self.score.saturating_add(1);
            self.chain_op = Some(op);
        }
    }

    fn check_goto(&mut self, idx: usize, end: usize) {
        self.chain_op = None;
        if idx + 1 < end {
            let target = &self.tokens[idx + 1];
            if target.kind == BatchTokenKind::Word && normalize_label_target(&target.text) != ":eof"
            {
                self.score = self.score.saturating_add(1);
            }
        }
    }

    fn check_recursion(&mut self, idx: usize, end: usize) {
        if self.counted_recursion {
            return;
        }
        let Some(ref own_name) = self.sub_name_lower else {
            return;
        };
        if idx + 1 < end {
            let target = &self.tokens[idx + 1];
            if target.kind == BatchTokenKind::Word
                && target.text.starts_with(':')
                && target.text.to_ascii_lowercase() == *own_name
            {
                self.counted_recursion = true;
                self.score = self.score.saturating_add(1);
            }
        }
    }
}
