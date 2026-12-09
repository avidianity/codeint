use crate::functions::context::TokenContext;
use crate::lexer::{CSharpKind, CSharpToken};

#[derive(Clone, Copy, PartialEq, Eq)]
enum LogicalKind {
    And,
    Or,
    Coalesce,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pending {
    None,
    CondThenBody,
    CatchParen,
    CatchWhen,
    DoBody,
    DoWhileCond,
    Body,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NestFrame {
    NestingBrace,
    PlainBrace,
    DoBrace,
    SingleStmt,
    DoSingleStmt,
    CondParen { after_do: bool },
    CatchParen,
    CallParen,
    GroupParen,
    Bracket,
    Ternary { past_colon: bool },
}

pub(crate) fn compute_cognitive(
    tokens: &[CSharpToken],
    ranges: &[(usize, usize)],
    child_skips: &[(usize, usize)],
    ctx: &TokenContext,
) -> u32 {
    let mut scorer = CognitiveScorer {
        tokens,
        ctx,
        score: 0,
        depth: 0,
        pending: Pending::None,
        awaiting_do_while: false,
        stack: Vec::new(),
        logic: vec![None],
    };
    let mut child_pos = 0usize;
    for &(start, end) in ranges {
        scorer.run_range(start, end, child_skips, &mut child_pos);
    }
    scorer.score
}

struct CognitiveScorer<'a> {
    tokens: &'a [CSharpToken],
    ctx: &'a TokenContext,
    score: u32,
    depth: u32,
    pending: Pending,
    awaiting_do_while: bool,
    stack: Vec<NestFrame>,
    logic: Vec<Option<LogicalKind>>,
}

impl CognitiveScorer<'_> {
    fn run_range(
        &mut self,
        start: usize,
        end: usize,
        child_skips: &[(usize, usize)],
        child_pos: &mut usize,
    ) {
        let mut idx = start;
        while idx < end {
            while *child_pos < child_skips.len() && child_skips[*child_pos].1 < idx {
                *child_pos += 1;
            }
            if *child_pos < child_skips.len()
                && idx >= child_skips[*child_pos].0
                && idx <= child_skips[*child_pos].1
            {
                self.materialize_pending_single_stmt();
                idx = child_skips[*child_pos].1 + 1;
                *child_pos += 1;
                self.reset_logic();
                continue;
            }
            idx = self.visit(idx, start, end);
        }
    }

    fn visit(&mut self, idx: usize, range_start: usize, range_end: usize) -> usize {
        let tok = &self.tokens[idx];
        if self.pending_expects_body() && tok.text != "{" {
            self.materialize_pending_single_stmt();
        }
        if self.pending == Pending::CatchWhen && tok.kind == CSharpKind::Ident && tok.text == "when"
        {
            self.pending = Pending::CondThenBody;
            self.reset_logic();
            return idx + 1;
        }
        if self.ctx.is_pattern_combinator(self.tokens, idx) {
            match tok.text.as_str() {
                "and" => self.bump_logic(LogicalKind::And),
                "or" => self.bump_logic(LogicalKind::Or),
                _ => {}
            }
            return idx + 1;
        }
        match tok.kind {
            CSharpKind::Keyword => self.visit_keyword(tok.text.as_str(), idx, range_end),
            CSharpKind::Punct => {
                self.visit_punct(tok.text.as_str(), idx, range_start, range_end);
                idx + 1
            }
            _ => idx + 1,
        }
    }

    fn visit_keyword(&mut self, kw: &str, idx: usize, range_end: usize) -> usize {
        match kw {
            "if" => {
                self.add_nested();
                self.pending = Pending::CondThenBody;
                self.reset_logic();
                idx + 1
            }
            "else" => {
                self.score = self.score.saturating_add(1);
                self.reset_logic();
                if idx + 1 < range_end && self.tokens[idx + 1].is_kw("if") {
                    self.pending = Pending::CondThenBody;
                    idx + 2
                } else {
                    self.pending = Pending::Body;
                    idx + 1
                }
            }
            "for" | "foreach" => {
                self.add_nested();
                self.pending = Pending::CondThenBody;
                self.reset_logic();
                idx + 1
            }
            "switch" => {
                self.add_nested();
                self.pending = if self.tokens.get(idx + 1).is_some_and(|t| t.text == "(") {
                    Pending::CondThenBody
                } else {
                    Pending::Body
                };
                self.reset_logic();
                idx + 1
            }
            "while" => {
                if self.awaiting_do_while {
                    self.awaiting_do_while = false;
                    self.pending = Pending::DoWhileCond;
                    self.reset_logic();
                } else {
                    self.add_nested();
                    self.pending = Pending::CondThenBody;
                    self.reset_logic();
                }
                idx + 1
            }
            "do" => {
                self.add_nested();
                self.pending = Pending::DoBody;
                self.reset_logic();
                idx + 1
            }
            "catch" => {
                self.add_nested();
                self.pending = match self.tokens.get(idx + 1) {
                    Some(next) if next.text == "(" => Pending::CatchParen,
                    Some(next) if next.kind == CSharpKind::Ident && next.text == "when" => {
                        Pending::CatchWhen
                    }
                    _ => Pending::Body,
                };
                self.reset_logic();
                idx + 1
            }
            "goto" => {
                if self
                    .tokens
                    .get(idx + 1)
                    .is_some_and(|next| next.kind == CSharpKind::Ident)
                {
                    self.score = self.score.saturating_add(1);
                }
                self.reset_logic();
                idx + 1
            }
            "try" | "finally" | "return" | "throw" | "case" | "default" => {
                self.reset_logic();
                idx + 1
            }
            _ => idx + 1,
        }
    }

    fn visit_punct(&mut self, text: &str, idx: usize, range_start: usize, range_end: usize) {
        match text {
            "{" => self.open_brace(),
            "}" => self.close_brace(idx, range_end),
            "(" => self.open_paren(idx, range_start),
            ")" => self.close_paren(idx, range_end),
            "[" | "?[" => self.open_bracket(),
            "]" => self.close_bracket(),
            "&&" => self.bump_logic(LogicalKind::And),
            "||" => self.bump_logic(LogicalKind::Or),
            "??" => self.bump_logic(LogicalKind::Coalesce),
            "??=" => {
                self.score = self.score.saturating_add(1);
                self.reset_logic();
            }
            "?" if self.ctx.ternary_mask[idx] => self.open_ternary(),
            ":" => self.mark_ternary_colon(),
            ";" => self.handle_semicolon(idx, range_end),
            "," | "=>" => {
                self.unwind_ternaries(true);
                self.reset_logic();
            }
            "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "&=" | "|=" | "^=" | "<<=" | ">>="
            | ">>>=" => self.reset_logic(),
            _ => {}
        }
    }

    fn open_brace(&mut self) {
        let frame = match self.pending {
            Pending::Body => NestFrame::NestingBrace,
            Pending::DoBody => NestFrame::DoBrace,
            _ => NestFrame::PlainBrace,
        };
        self.pending = Pending::None;
        self.push_nested(frame);
        self.logic.push(None);
    }

    fn close_brace(&mut self, idx: usize, range_end: usize) {
        self.unwind_ternaries(false);
        let popped = self.pop_nested();
        self.pop_logic();
        if popped == Some(NestFrame::DoBrace) {
            self.awaiting_do_while = true;
        }
        self.unwind_single_stmts(idx + 1, range_end);
    }

    fn open_paren(&mut self, idx: usize, range_start: usize) {
        let frame = match self.pending {
            Pending::CondThenBody => NestFrame::CondParen { after_do: false },
            Pending::DoWhileCond => NestFrame::CondParen { after_do: true },
            Pending::CatchParen => NestFrame::CatchParen,
            _ if is_call_paren(self.tokens, idx, range_start) => NestFrame::CallParen,
            _ => NestFrame::GroupParen,
        };
        self.pending = Pending::None;
        self.stack.push(frame);
        if frame != NestFrame::GroupParen {
            self.logic.push(None);
        }
    }

    fn close_paren(&mut self, idx: usize, range_end: usize) {
        self.unwind_ternaries(false);
        let Some(frame) = self.stack.pop() else {
            return;
        };
        if frame != NestFrame::GroupParen {
            self.pop_logic();
        }
        match frame {
            NestFrame::CondParen { after_do: false } => {
                self.pending = Pending::Body;
            }
            NestFrame::CatchParen => {
                self.pending = if idx + 1 < range_end
                    && self.tokens[idx + 1].kind == CSharpKind::Ident
                    && self.tokens[idx + 1].text == "when"
                {
                    Pending::CatchWhen
                } else {
                    Pending::Body
                };
            }
            _ => {}
        }
    }

    fn open_bracket(&mut self) {
        self.stack.push(NestFrame::Bracket);
        self.logic.push(None);
    }

    fn close_bracket(&mut self) {
        self.unwind_ternaries(false);
        if self.stack.last() == Some(&NestFrame::Bracket) {
            self.stack.pop();
            self.pop_logic();
        }
    }

    fn open_ternary(&mut self) {
        self.add_nested();
        self.push_nested(NestFrame::Ternary { past_colon: false });
        self.reset_logic();
    }

    fn mark_ternary_colon(&mut self) {
        if let Some(NestFrame::Ternary { past_colon }) = self.stack.last_mut()
            && !*past_colon
        {
            *past_colon = true;
            self.reset_logic();
        }
    }

    fn handle_semicolon(&mut self, idx: usize, range_end: usize) {
        self.unwind_ternaries(true);
        self.reset_logic();
        self.unwind_single_stmts(idx + 1, range_end);
    }

    fn unwind_single_stmts(&mut self, next_idx: usize, range_end: usize) {
        let has_else = next_idx < range_end && self.tokens[next_idx].is_kw("else");
        let has_catch_finally = next_idx < range_end
            && (self.tokens[next_idx].is_kw("catch") || self.tokens[next_idx].is_kw("finally"));
        if has_catch_finally {
            return;
        }
        if has_else {
            if self.stack.last() == Some(&NestFrame::SingleStmt) {
                self.pop_nested();
            }
            return;
        }
        while matches!(
            self.stack.last(),
            Some(NestFrame::SingleStmt | NestFrame::DoSingleStmt)
        ) {
            if self.pop_nested() == Some(NestFrame::DoSingleStmt) {
                self.awaiting_do_while = true;
                break;
            }
        }
    }

    fn pending_expects_body(&self) -> bool {
        matches!(self.pending, Pending::Body | Pending::DoBody)
    }

    fn materialize_pending_single_stmt(&mut self) {
        let frame = match self.pending {
            Pending::Body => NestFrame::SingleStmt,
            Pending::DoBody => NestFrame::DoSingleStmt,
            _ => return,
        };
        self.pending = Pending::None;
        self.push_nested(frame);
    }

    fn add_nested(&mut self) {
        self.score = self.score.saturating_add(self.depth.saturating_add(1));
    }

    fn push_nested(&mut self, frame: NestFrame) {
        if frame_adds_depth(frame) {
            self.depth = self.depth.saturating_add(1);
        }
        self.stack.push(frame);
    }

    fn pop_nested(&mut self) -> Option<NestFrame> {
        let frame = self.stack.pop()?;
        if frame_adds_depth(frame) {
            self.depth = self.depth.saturating_sub(1);
        }
        Some(frame)
    }

    fn unwind_ternaries(&mut self, only_past_colon: bool) {
        while let Some(NestFrame::Ternary { past_colon }) = self.stack.last().copied() {
            if only_past_colon && !past_colon {
                break;
            }
            self.pop_nested();
        }
    }

    fn bump_logic(&mut self, kind: LogicalKind) {
        if let Some(slot) = self.logic.last_mut()
            && *slot != Some(kind)
        {
            self.score = self.score.saturating_add(1);
            *slot = Some(kind);
        }
    }

    fn reset_logic(&mut self) {
        if let Some(slot) = self.logic.last_mut() {
            *slot = None;
        }
    }

    fn pop_logic(&mut self) {
        if self.logic.len() > 1 {
            self.logic.pop();
        }
    }
}

fn frame_adds_depth(frame: NestFrame) -> bool {
    matches!(
        frame,
        NestFrame::NestingBrace
            | NestFrame::DoBrace
            | NestFrame::SingleStmt
            | NestFrame::DoSingleStmt
            | NestFrame::Ternary { .. }
    )
}

fn is_call_paren(tokens: &[CSharpToken], idx: usize, range_start: usize) -> bool {
    if idx <= range_start {
        return false;
    }
    let prev = &tokens[idx - 1];
    prev.kind == CSharpKind::Ident || matches!(prev.text.as_str(), ")" | "]" | ">" | ">>" | ">>>")
}
