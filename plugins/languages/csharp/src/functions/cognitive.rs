use crate::functions::context::TokenContext;
use crate::lexer::{CSharpKind, CSharpToken};

#[derive(Clone, Copy, PartialEq, Eq)]
enum LogicalOp {
    And,
    Or,
    Coalesce,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PendingTarget {
    None,
    CondThenBody,
    CatchParen,
    CatchWhen,
    DoBody,
    DoWhileCond,
    Body,
    SwitchExprBody,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ScopeKind {
    NestingBrace,
    SwitchExprBrace,
    PlainBrace,
    ExprBrace,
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
        pending: PendingTarget::None,
        awaiting_do_while: false,
        scopes: ScopeStack::new(),
    };
    let mut child_pos = 0usize;
    for &(start, end) in ranges {
        scorer.run_range(start, end, child_skips, &mut child_pos);
    }
    scorer.score
}

struct ScopeStack {
    depth: u32,
    frames: Vec<ScopeKind>,
    logic: Vec<Option<LogicalOp>>,
}

impl ScopeStack {
    fn new() -> Self {
        Self {
            depth: 0,
            frames: Vec::new(),
            logic: vec![None],
        }
    }

    fn current_depth(&self) -> u32 {
        self.depth
    }

    fn push_frame(&mut self, frame: ScopeKind, isolate_logic: bool) {
        if adds_nesting_depth(frame) {
            self.depth = self.depth.saturating_add(1);
        }
        self.frames.push(frame);
        if isolate_logic {
            self.logic.push(None);
        }
    }

    fn pop_frame(&mut self) -> Option<ScopeKind> {
        let frame = self.frames.pop()?;
        if adds_nesting_depth(frame) {
            self.depth = self.depth.saturating_sub(1);
        }
        Some(frame)
    }

    fn pop_logic(&mut self) {
        if self.logic.len() > 1 {
            self.logic.pop();
        }
    }

    fn clear_logic(&mut self) {
        if let Some(slot) = self.logic.last_mut() {
            *slot = None;
        }
    }

    fn record_logic(&mut self, op: LogicalOp) -> u32 {
        match self.logic.last_mut() {
            Some(slot) if *slot != Some(op) => {
                *slot = Some(op);
                1
            }
            _ => 0,
        }
    }

    fn enter_ternary_colon(&mut self) {
        self.drop_ternaries(true);
        if let Some(ScopeKind::Ternary { past_colon }) = self.frames.last_mut()
            && !*past_colon
        {
            *past_colon = true;
            self.clear_logic();
        }
    }

    fn drop_ternaries(&mut self, stop_before_colon: bool) {
        while matches!(
            self.frames.last(),
            Some(ScopeKind::Ternary { past_colon }) if !stop_before_colon || *past_colon
        ) {
            self.pop_frame();
        }
    }

    fn close_bracket_frame(&mut self) {
        self.drop_ternaries(false);
        if self.frames.last() == Some(&ScopeKind::Bracket) {
            self.frames.pop();
            self.pop_logic();
        }
    }

    fn pop_single_stmt_for_else(&mut self) {
        if self.frames.last() == Some(&ScopeKind::SingleStmt) {
            self.pop_frame();
        }
    }

    fn unwind_single_stmts(&mut self) -> bool {
        while matches!(
            self.frames.last(),
            Some(ScopeKind::SingleStmt | ScopeKind::DoSingleStmt)
        ) {
            if self.pop_frame() == Some(ScopeKind::DoSingleStmt) {
                return true;
            }
        }
        false
    }
}

struct CognitiveScorer<'a> {
    tokens: &'a [CSharpToken],
    ctx: &'a TokenContext,
    score: u32,
    pending: PendingTarget,
    awaiting_do_while: bool,
    scopes: ScopeStack,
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
                self.materialize_single_stmt();
                idx = child_skips[*child_pos].1 + 1;
                *child_pos += 1;
                self.scopes.clear_logic();
                continue;
            }
            idx = self.visit(idx, start, end);
        }
    }

    fn visit(&mut self, idx: usize, range_start: usize, range_end: usize) -> usize {
        let tok = &self.tokens[idx];
        if matches!(self.pending, PendingTarget::Body | PendingTarget::DoBody) && tok.text != "{" {
            self.materialize_single_stmt();
        }
        if self.try_visit_contextual_ident(tok, idx) {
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

    fn try_visit_contextual_ident(&mut self, tok: &CSharpToken, idx: usize) -> bool {
        if self.pending == PendingTarget::CatchWhen && tok.is_contextual_kw("when") {
            self.pending = PendingTarget::CondThenBody;
            self.scopes.clear_logic();
            return true;
        }
        if self.ctx.is_pattern_combinator(self.tokens, idx) {
            let op = match tok.text.as_str() {
                "and" => Some(LogicalOp::And),
                "or" => Some(LogicalOp::Or),
                _ => None,
            };
            if let Some(op) = op {
                self.bump_logic(op);
            }
            return true;
        }
        false
    }

    fn visit_keyword(&mut self, kw: &str, idx: usize, range_end: usize) -> usize {
        match kw {
            "if" | "for" | "foreach" => {
                self.enter_nested(PendingTarget::CondThenBody);
                idx + 1
            }
            "else" => self.visit_else(idx, range_end),
            "switch" => {
                let target = if self.tokens.get(idx + 1).is_some_and(|t| t.text == "(") {
                    PendingTarget::CondThenBody
                } else {
                    PendingTarget::SwitchExprBody
                };
                self.enter_nested(target);
                idx + 1
            }
            "while" => {
                self.visit_while();
                idx + 1
            }
            "do" => {
                self.enter_nested(PendingTarget::DoBody);
                idx + 1
            }
            _ => {
                self.visit_non_loop_keyword(kw, idx);
                idx + 1
            }
        }
    }

    fn visit_else(&mut self, idx: usize, range_end: usize) -> usize {
        self.score = self.score.saturating_add(1);
        self.scopes.clear_logic();
        if idx + 1 < range_end && self.tokens[idx + 1].is_kw("if") {
            self.pending = PendingTarget::CondThenBody;
            idx + 2
        } else {
            self.pending = PendingTarget::Body;
            idx + 1
        }
    }

    fn visit_while(&mut self) {
        if self.awaiting_do_while {
            self.awaiting_do_while = false;
            self.pending = PendingTarget::DoWhileCond;
            self.scopes.clear_logic();
        } else {
            self.enter_nested(PendingTarget::CondThenBody);
        }
    }

    fn visit_non_loop_keyword(&mut self, kw: &str, idx: usize) {
        match kw {
            "catch" => {
                let next_target = match self.tokens.get(idx + 1) {
                    Some(next) if next.text == "(" => PendingTarget::CatchParen,
                    Some(next) if next.is_contextual_kw("when") => PendingTarget::CatchWhen,
                    _ => PendingTarget::Body,
                };
                self.enter_nested(next_target);
            }
            "goto" => {
                if self
                    .tokens
                    .get(idx + 1)
                    .is_some_and(|next| next.kind == CSharpKind::Ident)
                {
                    self.score = self.score.saturating_add(1);
                }
                self.scopes.clear_logic();
            }
            "try" | "finally" | "return" | "throw" | "case" | "default" => {
                self.scopes.clear_logic();
            }
            _ => {}
        }
    }

    fn visit_punct(&mut self, text: &str, idx: usize, range_start: usize, range_end: usize) {
        if self.try_visit_delim_punct(text, idx, range_start, range_end) {
            return;
        }
        if let Some(op) = logical_punct_op(text) {
            self.bump_logic(op);
            return;
        }
        self.visit_expr_punct(text, idx, range_end);
    }

    fn visit_expr_punct(&mut self, text: &str, idx: usize, range_end: usize) {
        match text {
            "??=" => {
                self.score = self.score.saturating_add(1);
                self.scopes.clear_logic();
            }
            "?" if self.ctx.ternary_mask[idx] => self.open_ternary(),
            ":" => self.scopes.enter_ternary_colon(),
            ";" => self.handle_semicolon(idx, range_end),
            "," | "=>" => {
                self.scopes.drop_ternaries(true);
                self.scopes.clear_logic();
            }
            _ if is_assignment_punct(text) => self.scopes.clear_logic(),
            _ => {}
        }
    }

    fn try_visit_delim_punct(
        &mut self,
        text: &str,
        idx: usize,
        range_start: usize,
        range_end: usize,
    ) -> bool {
        match text {
            "{" => self.open_brace(idx, range_start),
            "}" => self.close_brace(idx, range_end),
            "(" => self.open_paren(idx, range_start),
            ")" => self.close_paren(idx, range_end),
            "[" => self.scopes.push_frame(ScopeKind::Bracket, true),
            "?[" => {
                if self.ctx.ternary_mask[idx] {
                    self.open_ternary();
                }
                self.scopes.push_frame(ScopeKind::Bracket, true);
            }
            "]" => self.scopes.close_bracket_frame(),
            _ => return false,
        }
        true
    }

    fn enter_nested(&mut self, target: PendingTarget) {
        self.add_nested();
        self.pending = target;
        self.scopes.clear_logic();
    }

    fn open_brace(&mut self, idx: usize, range_start: usize) {
        let frame = match self.pending {
            PendingTarget::Body => ScopeKind::NestingBrace,
            PendingTarget::SwitchExprBody => ScopeKind::SwitchExprBrace,
            PendingTarget::DoBody => ScopeKind::DoBrace,
            _ if is_statement_brace(self.tokens, self.ctx, idx, range_start) => {
                ScopeKind::PlainBrace
            }
            _ => ScopeKind::ExprBrace,
        };
        self.pending = PendingTarget::None;
        self.scopes.push_frame(frame, true);
    }

    fn close_brace(&mut self, idx: usize, range_end: usize) {
        self.scopes.drop_ternaries(false);
        let popped = self.scopes.pop_frame();
        self.scopes.pop_logic();
        if popped == Some(ScopeKind::DoBrace) {
            self.awaiting_do_while = true;
        }
        if !matches!(
            popped,
            Some(ScopeKind::SwitchExprBrace | ScopeKind::ExprBrace)
        ) {
            self.finish_statement_boundary(idx + 1, range_end);
        }
    }

    fn open_paren(&mut self, idx: usize, range_start: usize) {
        let pending = std::mem::replace(&mut self.pending, PendingTarget::None);
        let (frame, isolate_logic) = classify_paren_scope(pending, self.tokens, idx, range_start);
        self.scopes.push_frame(frame, isolate_logic);
    }

    fn close_paren(&mut self, idx: usize, range_end: usize) {
        self.scopes.drop_ternaries(false);
        let Some(frame) = self.scopes.pop_frame() else {
            return;
        };
        if frame != ScopeKind::GroupParen {
            self.scopes.pop_logic();
        }
        self.pending = match frame {
            ScopeKind::CondParen { after_do: false } => PendingTarget::Body,
            ScopeKind::CatchParen => self.catch_after_paren_target(idx + 1, range_end),
            _ => self.pending,
        };
    }

    fn catch_after_paren_target(&self, next_idx: usize, range_end: usize) -> PendingTarget {
        if next_idx < range_end && self.tokens[next_idx].is_contextual_kw("when") {
            PendingTarget::CatchWhen
        } else {
            PendingTarget::Body
        }
    }

    fn open_ternary(&mut self) {
        self.add_nested();
        self.scopes
            .push_frame(ScopeKind::Ternary { past_colon: false }, false);
        self.scopes.clear_logic();
    }

    fn handle_semicolon(&mut self, idx: usize, range_end: usize) {
        self.scopes.drop_ternaries(true);
        self.scopes.clear_logic();
        self.finish_statement_boundary(idx + 1, range_end);
    }

    fn finish_statement_boundary(&mut self, next_idx: usize, range_end: usize) {
        let next = (next_idx < range_end).then(|| &self.tokens[next_idx]);
        if next.is_some_and(|tok| tok.is_kw("catch") || tok.is_kw("finally")) {
            return;
        }
        if next.is_some_and(|tok| tok.is_kw("else")) {
            self.scopes.pop_single_stmt_for_else();
            return;
        }
        if self.scopes.unwind_single_stmts() {
            self.awaiting_do_while = true;
        }
    }

    fn materialize_single_stmt(&mut self) {
        let frame = match self.pending {
            PendingTarget::Body => ScopeKind::SingleStmt,
            PendingTarget::DoBody => ScopeKind::DoSingleStmt,
            _ => return,
        };
        self.pending = PendingTarget::None;
        self.scopes.push_frame(frame, false);
    }

    fn add_nested(&mut self) {
        let weight = self.scopes.current_depth().saturating_add(1);
        self.score = self.score.saturating_add(weight);
    }

    fn bump_logic(&mut self, op: LogicalOp) {
        let delta = self.scopes.record_logic(op);
        self.score = self.score.saturating_add(delta);
    }
}

fn logical_punct_op(text: &str) -> Option<LogicalOp> {
    match text {
        "&&" => Some(LogicalOp::And),
        "||" => Some(LogicalOp::Or),
        "??" => Some(LogicalOp::Coalesce),
        _ => None,
    }
}

fn is_assignment_punct(text: &str) -> bool {
    matches!(
        text,
        "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "&=" | "|=" | "^=" | "<<=" | ">>=" | ">>>="
    )
}

fn adds_nesting_depth(frame: ScopeKind) -> bool {
    matches!(
        frame,
        ScopeKind::NestingBrace
            | ScopeKind::SwitchExprBrace
            | ScopeKind::DoBrace
            | ScopeKind::SingleStmt
            | ScopeKind::DoSingleStmt
            | ScopeKind::Ternary { .. }
    )
}

fn is_statement_brace(
    tokens: &[CSharpToken],
    ctx: &TokenContext,
    idx: usize,
    range_start: usize,
) -> bool {
    if ctx.in_pattern[idx] {
        return false;
    }
    if idx <= range_start {
        return true;
    }
    let prev = &tokens[idx - 1];
    if matches!(prev.text.as_str(), "{" | "}" | ";" | ":")
        || prev.is_any_kw(&["try", "finally", "checked", "unchecked", "unsafe"])
    {
        return true;
    }
    prev.text == ")"
        && ctx.matching_delim[idx - 1].is_some_and(|open| {
            open > range_start && tokens[open - 1].is_any_kw(&["lock", "using", "fixed"])
        })
}

fn classify_paren_scope(
    pending: PendingTarget,
    tokens: &[CSharpToken],
    idx: usize,
    range_start: usize,
) -> (ScopeKind, bool) {
    match pending {
        PendingTarget::CondThenBody => (ScopeKind::CondParen { after_do: false }, true),
        PendingTarget::DoWhileCond => (ScopeKind::CondParen { after_do: true }, true),
        PendingTarget::CatchParen => (ScopeKind::CatchParen, true),
        _ if is_call_paren(tokens, idx, range_start) => (ScopeKind::CallParen, true),
        _ => (ScopeKind::GroupParen, false),
    }
}

fn is_call_paren(tokens: &[CSharpToken], idx: usize, range_start: usize) -> bool {
    if idx <= range_start {
        return false;
    }
    let prev = &tokens[idx - 1];
    prev.kind == CSharpKind::Ident || matches!(prev.text.as_str(), ")" | "]" | ">" | ">>" | ">>>")
}
