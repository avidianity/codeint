use sqlparser::tokenizer::{Token, TokenWithSpan};

use super::{find_matching_rparen, is_ddl_if_guard, is_unquoted_kw, unquoted_word};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TryCatchKind {
    Try,
    Catch,
}

pub(super) trait TryCatchBlock: Copy + Eq {
    fn try_catch_kind(self) -> Option<TryCatchKind>;
}

pub(super) struct TryCatchCounts {
    open_try: usize,
    open_catch: usize,
}

impl TryCatchCounts {
    pub(super) fn new() -> Self {
        Self {
            open_try: 0,
            open_catch: 0,
        }
    }

    pub(super) fn push<T: TryCatchBlock>(&mut self, blocks: &mut Vec<T>, block: T) {
        if let Some(kind) = block.try_catch_kind() {
            match kind {
                TryCatchKind::Try => self.open_try += 1,
                TryCatchKind::Catch => self.open_catch += 1,
            }
        }
        blocks.push(block);
    }

    pub(super) fn pop<T: TryCatchBlock>(&mut self, blocks: &mut Vec<T>) -> Option<T> {
        let popped = blocks.pop()?;
        if let Some(kind) = popped.try_catch_kind() {
            match kind {
                TryCatchKind::Try => self.open_try = self.open_try.saturating_sub(1),
                TryCatchKind::Catch => self.open_catch = self.open_catch.saturating_sub(1),
            }
        }
        Some(popped)
    }

    pub(super) fn pop_until<T: TryCatchBlock>(
        &mut self,
        blocks: &mut Vec<T>,
        target: T,
        mut on_pop: impl FnMut(T),
    ) {
        let has_target = match target.try_catch_kind() {
            Some(TryCatchKind::Try) => self.open_try > 0,
            Some(TryCatchKind::Catch) => self.open_catch > 0,
            None => false,
        };
        if !has_target {
            return;
        }
        while let Some(popped) = self.pop(blocks) {
            on_pop(popped);
            if popped == target {
                break;
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MssqlBlock {
    Begin,
    Try,
    Catch,
    Case,
}

impl TryCatchBlock for MssqlBlock {
    fn try_catch_kind(self) -> Option<TryCatchKind> {
        match self {
            Self::Try => Some(TryCatchKind::Try),
            Self::Catch => Some(TryCatchKind::Catch),
            Self::Begin | Self::Case => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StmtClauseExpect {
    None,
    CteMainDml,
    UpdateSet,
    InsertSource,
    AlterTable,
    AlterSet,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CtrlPhase {
    None,
    InCondition { start: usize },
    AfterElse,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MssqlFramePhase {
    InCondition { start: usize },
    AfterElse,
    SingleStmt { expect: StmtClauseExpect },
    ChildStmt,
}

#[derive(Clone, Copy)]
struct MssqlCtrlFrame {
    phase: MssqlFramePhase,
    base_paren: usize,
    base_blocks: usize,
    is_if: bool,
}

pub(super) struct MssqlCtrlTracker {
    frames: Vec<MssqlCtrlFrame>,
    pending_block_else: bool,
    semi_run_cache: Option<(usize, usize, bool)>,
}

impl MssqlCtrlTracker {
    pub(super) fn new() -> Self {
        Self {
            frames: Vec::new(),
            pending_block_else: false,
            semi_run_cache: None,
        }
    }

    pub(super) fn enter_condition(
        &mut self,
        start: usize,
        paren: usize,
        blocks: usize,
        is_if: bool,
    ) {
        self.frames.push(MssqlCtrlFrame {
            phase: MssqlFramePhase::InCondition { start },
            base_paren: paren,
            base_blocks: blocks,
            is_if,
        });
    }

    pub(super) fn enter_else(&mut self, paren: usize, blocks: usize) {
        self.frames.push(MssqlCtrlFrame {
            phase: MssqlFramePhase::AfterElse,
            base_paren: paren,
            base_blocks: blocks,
            is_if: false,
        });
    }

    pub(super) fn take_ctrl_block_begin(
        &mut self,
        idx: usize,
        paren: usize,
        blocks: usize,
    ) -> Option<bool> {
        let top = self.frames.last()?;
        if top.base_paren != paren || top.base_blocks != blocks {
            return None;
        }
        let matches_body = match top.phase {
            MssqlFramePhase::InCondition { start } => idx > start + 1,
            MssqlFramePhase::AfterElse => true,
            MssqlFramePhase::SingleStmt { .. } | MssqlFramePhase::ChildStmt => false,
        };
        matches_body
            .then(|| self.frames.pop().map(|f| f.is_if))
            .flatten()
    }

    pub(super) fn before_token(
        &mut self,
        code: &[&TokenWithSpan],
        idx: usize,
        paren: usize,
        blocks: usize,
        in_case: bool,
    ) -> u32 {
        if self.consume_pending_block_else(code[idx], in_case) {
            return 0;
        }
        if !self.top_matches_depth(paren, blocks) {
            return 0;
        }
        if let Some(popped) = self.pop_boundary_token(code, idx, paren, blocks, in_case) {
            return popped;
        }
        self.advance_top_frame(code, idx, paren, blocks)
    }

    fn consume_pending_block_else(&mut self, tok: &TokenWithSpan, in_case: bool) -> bool {
        if !in_case && is_unquoted_kw(tok, "ELSE") && self.pending_block_else {
            self.pending_block_else = false;
            return true;
        }
        false
    }

    fn top_matches_depth(&self, paren: usize, blocks: usize) -> bool {
        self.frames
            .last()
            .is_some_and(|top| top.base_paren == paren && top.base_blocks == blocks)
    }

    fn pop_boundary_token(
        &mut self,
        code: &[&TokenWithSpan],
        idx: usize,
        paren: usize,
        blocks: usize,
        in_case: bool,
    ) -> Option<u32> {
        if code[idx].token == Token::SemiColon {
            return Some(self.pop_on_semicolon(code, idx, paren, blocks));
        }
        if in_case {
            return None;
        }
        if is_unquoted_kw(code[idx], "END") && !is_mssql_non_block_end(code, idx) {
            return Some(self.pop_all_at(paren, blocks));
        }
        if is_unquoted_kw(code[idx], "ELSE") {
            return Some(self.pop_for_else(paren, blocks));
        }
        None
    }

    pub(super) fn pop_frames_above_blocks(&mut self, blocks: usize) -> u32 {
        let mut popped = 0u32;
        while let Some(top) = self.frames.last() {
            if top.base_blocks <= blocks {
                break;
            }
            self.frames.pop();
            popped += 1;
        }
        popped
    }

    pub(super) fn after_ctrl_block_end(
        &mut self,
        code: &[&TokenWithSpan],
        next_idx: usize,
        paren: usize,
        blocks: usize,
        is_if: bool,
    ) -> u32 {
        if self.cached_next_non_semi_is_else(code, next_idx) {
            if is_if {
                self.pending_block_else = true;
            }
            return 0;
        }
        self.pop_child_frames(paren, blocks)
    }

    fn cached_next_non_semi_is_else(&mut self, code: &[&TokenWithSpan], idx: usize) -> bool {
        if let Some((start, end, has_else)) = self.semi_run_cache
            && idx >= start
            && idx <= end
        {
            return has_else;
        }
        let end = skip_semicolons(code, idx);
        let has_else = code.get(end).is_some_and(|tok| is_unquoted_kw(tok, "ELSE"));
        self.semi_run_cache = Some((idx, end, has_else));
        has_else
    }

    fn pop_on_semicolon(
        &mut self,
        code: &[&TokenWithSpan],
        idx: usize,
        paren: usize,
        blocks: usize,
    ) -> u32 {
        let has_else = self.cached_next_non_semi_is_else(code, idx + 1);
        if self
            .frames
            .last()
            .is_some_and(|f| f.phase == MssqlFramePhase::ChildStmt)
        {
            return if has_else {
                0
            } else {
                self.pop_child_frames(paren, blocks)
            };
        }
        let Some(popped) = self.frames.pop() else {
            return 0;
        };
        if has_else {
            if popped.is_if {
                self.pending_block_else = true;
            }
            return 1;
        }
        1 + self.pop_child_frames(paren, blocks)
    }

    fn pop_all_at(&mut self, paren: usize, blocks: usize) -> u32 {
        let mut popped = 0u32;
        while let Some(top) = self.frames.last() {
            if top.base_paren != paren || top.base_blocks != blocks {
                break;
            }
            self.frames.pop();
            popped += 1;
        }
        popped
    }

    fn pop_for_else(&mut self, paren: usize, blocks: usize) -> u32 {
        let mut popped = 0u32;
        while let Some(top) = self.frames.last() {
            if top.base_paren != paren || top.base_blocks != blocks {
                break;
            }
            let was_if = top.is_if;
            self.frames.pop();
            popped += 1;
            if was_if {
                break;
            }
        }
        popped
    }

    fn pop_child_frames(&mut self, paren: usize, blocks: usize) -> u32 {
        let mut popped = 0u32;
        while let Some(top) = self.frames.last() {
            if top.base_paren != paren
                || top.base_blocks != blocks
                || top.phase != MssqlFramePhase::ChildStmt
            {
                break;
            }
            self.frames.pop();
            popped += 1;
        }
        popped
    }

    fn advance_top_frame(
        &mut self,
        code: &[&TokenWithSpan],
        idx: usize,
        paren: usize,
        blocks: usize,
    ) -> u32 {
        let Some(top) = self.frames.last_mut() else {
            return 0;
        };
        match &mut top.phase {
            MssqlFramePhase::SingleStmt { expect } => {
                if advance_stmt_expect(code, idx, expect)
                    || !should_split_before(code, idx, *expect)
                {
                    return 0;
                }
                self.frames.pop();
                1 + self.pop_child_frames(paren, blocks)
            }
            MssqlFramePhase::InCondition { start } => {
                if idx > *start + 1 && is_mssql_body_start(code, idx) {
                    transition_body_start(code, idx, &mut top.phase);
                }
                0
            }
            MssqlFramePhase::AfterElse => {
                transition_body_start(code, idx, &mut top.phase);
                0
            }
            MssqlFramePhase::ChildStmt => 0,
        }
    }
}

fn transition_body_start(code: &[&TokenWithSpan], idx: usize, phase: &mut MssqlFramePhase) {
    if is_ctrl_block_begin(code, idx) {
        return;
    }
    *phase = if is_compound_child_start(code, idx) {
        MssqlFramePhase::ChildStmt
    } else {
        MssqlFramePhase::SingleStmt {
            expect: initial_stmt_expect(code, idx),
        }
    };
}

fn is_ctrl_block_begin(code: &[&TokenWithSpan], idx: usize) -> bool {
    is_unquoted_kw(code[idx], "BEGIN")
        && !is_mssql_non_block_begin(code, idx)
        && !is_next_kw(code, idx, "TRY")
        && !is_next_kw(code, idx, "CATCH")
}

fn is_compound_child_start(code: &[&TokenWithSpan], idx: usize) -> bool {
    (is_unquoted_kw(code[idx], "IF") && !is_ddl_if_guard(code, idx))
        || is_unquoted_kw(code[idx], "WHILE")
        || (is_unquoted_kw(code[idx], "BEGIN") && is_next_kw(code, idx, "TRY"))
}

struct MssqlSplitState {
    paren_depth: usize,
    blocks: Vec<MssqlBlock>,
    try_catch: TryCatchCounts,
    stmt_expect: StmtClauseExpect,
    ctrl_phase: CtrlPhase,
    pending_else: usize,
    just_ended_try: bool,
    stmt_start: usize,
}

impl MssqlSplitState {
    fn new() -> Self {
        Self {
            paren_depth: 0,
            blocks: Vec::new(),
            try_catch: TryCatchCounts::new(),
            stmt_expect: StmtClauseExpect::None,
            ctrl_phase: CtrlPhase::None,
            pending_else: 0,
            just_ended_try: false,
            stmt_start: 0,
        }
    }

    fn push_block(&mut self, block: MssqlBlock) {
        self.try_catch.push(&mut self.blocks, block);
    }

    fn pop_block(&mut self) -> Option<MssqlBlock> {
        self.try_catch.pop(&mut self.blocks)
    }

    fn pop_matching_block(&mut self, target: MssqlBlock) {
        self.try_catch.pop_until(&mut self.blocks, target, |_| {});
    }

    fn reset_for_next(&mut self, next_start: usize) {
        self.stmt_expect = StmtClauseExpect::None;
        self.ctrl_phase = CtrlPhase::None;
        self.pending_else = 0;
        self.just_ended_try = false;
        self.stmt_start = next_start;
    }
}

pub(super) fn split_mssql_batch(tokens: &[TokenWithSpan]) -> Vec<Vec<TokenWithSpan>> {
    let mut code = Vec::new();
    let mut raw_idx = Vec::new();
    for (idx, tok) in tokens.iter().enumerate() {
        if !matches!(tok.token, Token::Whitespace(_) | Token::EOF) {
            code.push(tok);
            raw_idx.push(idx);
        }
    }
    if code.is_empty() {
        return Vec::new();
    }

    let mut state = MssqlSplitState::new();
    let mut ranges = Vec::new();
    let mut ci = 0usize;

    while ci < code.len() {
        if ci == state.stmt_start
            && state.paren_depth == 0
            && state.blocks.is_empty()
            && is_mssql_batch_definition_start(&code, ci)
        {
            ranges.push((state.stmt_start, code.len()));
            return collect_raw_slices(tokens, &raw_idx, &ranges);
        }
        ci = step_mssql_split(&code, ci, &mut state, &mut ranges);
    }

    if state.stmt_start < code.len() {
        ranges.push((state.stmt_start, code.len()));
    }
    collect_raw_slices(tokens, &raw_idx, &ranges)
}

fn collect_raw_slices(
    tokens: &[TokenWithSpan],
    raw_idx: &[usize],
    ranges: &[(usize, usize)],
) -> Vec<Vec<TokenWithSpan>> {
    ranges
        .iter()
        .filter(|(start, end)| start < end)
        .map(|&(start, end)| tokens[raw_idx[start]..=raw_idx[end - 1]].to_vec())
        .collect()
}

fn step_mssql_split(
    code: &[&TokenWithSpan],
    ci: usize,
    state: &mut MssqlSplitState,
    ranges: &mut Vec<(usize, usize)>,
) -> usize {
    match code[ci].token {
        Token::LParen => {
            state.paren_depth += 1;
            return ci + 1;
        }
        Token::RParen => {
            state.paren_depth = state.paren_depth.saturating_sub(1);
            return ci + 1;
        }
        _ => {}
    }
    if state.paren_depth > 0 {
        return ci + 1;
    }
    if !state.blocks.is_empty() {
        return step_inside_block(code, ci, state);
    }
    if ci == state.stmt_start {
        return step_at_stmt_start(code, ci, state);
    }
    step_at_top_level(code, ci, state, ranges)
}

fn step_inside_block(code: &[&TokenWithSpan], ci: usize, state: &mut MssqlSplitState) -> usize {
    let tok = code[ci];
    if is_unquoted_kw(tok, "CASE") {
        state.push_block(MssqlBlock::Case);
        return ci + 1;
    }
    if is_unquoted_kw(tok, "BEGIN") {
        return handle_begin_inside_block(code, ci, state);
    }
    if is_unquoted_kw(tok, "END") {
        return handle_end_inside_block(code, ci, state);
    }
    ci + 1
}

fn handle_begin_inside_block(
    code: &[&TokenWithSpan],
    ci: usize,
    state: &mut MssqlSplitState,
) -> usize {
    if is_next_kw(code, ci, "TRY") {
        state.push_block(MssqlBlock::Try);
        return ci + 2;
    }
    if is_next_kw(code, ci, "CATCH") {
        state.push_block(MssqlBlock::Catch);
        return ci + 2;
    }
    if !is_mssql_non_block_begin(code, ci) {
        state.push_block(MssqlBlock::Begin);
    }
    ci + 1
}

fn handle_end_inside_block(
    code: &[&TokenWithSpan],
    ci: usize,
    state: &mut MssqlSplitState,
) -> usize {
    if state.blocks.last() == Some(&MssqlBlock::Case) {
        state.pop_block();
        return ci + 1;
    }
    if is_mssql_non_block_end(code, ci) {
        return ci + 2;
    }
    if is_next_kw(code, ci, "TRY") {
        state.pop_matching_block(MssqlBlock::Try);
        if state.blocks.is_empty() {
            state.just_ended_try = true;
        }
        return ci + 2;
    }
    if is_next_kw(code, ci, "CATCH") {
        state.pop_matching_block(MssqlBlock::Catch);
        return ci + 2;
    }
    state.pop_block();
    ci + 1
}

fn step_at_stmt_start(code: &[&TokenWithSpan], ci: usize, state: &mut MssqlSplitState) -> usize {
    if code[ci].token == Token::SemiColon {
        state.reset_for_next(ci + 1);
        return ci + 1;
    }
    enter_stmt_head(code, ci, state)
}

fn enter_stmt_head(code: &[&TokenWithSpan], ci: usize, state: &mut MssqlSplitState) -> usize {
    let tok = code[ci];
    if is_unquoted_kw(tok, "IF") {
        state.pending_else += 1;
        state.ctrl_phase = CtrlPhase::InCondition { start: ci };
        state.stmt_expect = StmtClauseExpect::None;
        return ci + 1;
    }
    if is_unquoted_kw(tok, "WHILE") {
        state.ctrl_phase = CtrlPhase::InCondition { start: ci };
        state.stmt_expect = StmtClauseExpect::None;
        return ci + 1;
    }
    if is_unquoted_kw(tok, "BEGIN") {
        return enter_top_level_begin(code, ci, state);
    }
    if is_unquoted_kw(tok, "CASE") {
        state.push_block(MssqlBlock::Case);
    }
    state.ctrl_phase = CtrlPhase::None;
    state.stmt_expect = initial_stmt_expect(code, ci);
    ci + 1
}

fn enter_top_level_begin(code: &[&TokenWithSpan], ci: usize, state: &mut MssqlSplitState) -> usize {
    state.ctrl_phase = CtrlPhase::None;
    state.stmt_expect = StmtClauseExpect::None;
    handle_begin_inside_block(code, ci, state)
}

fn step_at_top_level(
    code: &[&TokenWithSpan],
    ci: usize,
    state: &mut MssqlSplitState,
    ranges: &mut Vec<(usize, usize)>,
) -> usize {
    if let Some(next) = try_enter_post_try_catch(code, ci, state) {
        return next;
    }
    match state.ctrl_phase {
        CtrlPhase::AfterElse => enter_stmt_head(code, ci, state),
        CtrlPhase::InCondition { start } => step_in_condition(code, ci, start, state),
        CtrlPhase::None => step_plain_top_level(code, ci, state, ranges),
    }
}

fn try_enter_post_try_catch(
    code: &[&TokenWithSpan],
    ci: usize,
    state: &mut MssqlSplitState,
) -> Option<usize> {
    let was_try = std::mem::take(&mut state.just_ended_try);
    if was_try && is_unquoted_kw(code[ci], "BEGIN") && is_next_kw(code, ci, "CATCH") {
        state.push_block(MssqlBlock::Catch);
        return Some(ci + 2);
    }
    None
}

fn step_plain_top_level(
    code: &[&TokenWithSpan],
    ci: usize,
    state: &mut MssqlSplitState,
    ranges: &mut Vec<(usize, usize)>,
) -> usize {
    if code[ci].token == Token::SemiColon {
        return handle_top_level_semicolon(code, ci, state, ranges);
    }
    if is_unquoted_kw(code[ci], "ELSE") && state.pending_else > 0 {
        state.pending_else -= 1;
        state.ctrl_phase = CtrlPhase::AfterElse;
        state.stmt_expect = StmtClauseExpect::None;
        return ci + 1;
    }
    if is_unquoted_kw(code[ci], "CASE") {
        state.push_block(MssqlBlock::Case);
        return ci + 1;
    }
    if advance_stmt_expect(code, ci, &mut state.stmt_expect) {
        return ci + 1;
    }
    if should_split_before(code, ci, state.stmt_expect) {
        ranges.push((state.stmt_start, ci));
        state.reset_for_next(ci);
        return ci;
    }
    ci + 1
}

fn step_in_condition(
    code: &[&TokenWithSpan],
    ci: usize,
    cond_start: usize,
    state: &mut MssqlSplitState,
) -> usize {
    if is_unquoted_kw(code[ci], "CASE") {
        state.push_block(MssqlBlock::Case);
        return ci + 1;
    }
    if ci > cond_start + 1 && is_mssql_body_start(code, ci) {
        return enter_stmt_head(code, ci, state);
    }
    ci + 1
}

fn handle_top_level_semicolon(
    code: &[&TokenWithSpan],
    ci: usize,
    state: &mut MssqlSplitState,
    ranges: &mut Vec<(usize, usize)>,
) -> usize {
    if state.pending_else > 0 {
        let after_semis = skip_semicolons(code, ci + 1);
        if code
            .get(after_semis)
            .is_some_and(|tok| is_unquoted_kw(tok, "ELSE"))
        {
            return after_semis;
        }
        ranges.push((state.stmt_start, ci));
        state.reset_for_next(after_semis);
        return after_semis;
    }
    ranges.push((state.stmt_start, ci));
    state.reset_for_next(ci + 1);
    ci + 1
}

fn skip_semicolons(code: &[&TokenWithSpan], mut ci: usize) -> usize {
    while ci < code.len() && code[ci].token == Token::SemiColon {
        ci += 1;
    }
    ci
}

fn initial_stmt_expect(code: &[&TokenWithSpan], ci: usize) -> StmtClauseExpect {
    let Some(word) = unquoted_word(code[ci]) else {
        return StmtClauseExpect::None;
    };
    match word.to_ascii_uppercase().as_str() {
        "WITH" if is_mssql_with_query_start(code, ci) => StmtClauseExpect::CteMainDml,
        "UPDATE" if !is_next_kw(code, ci, "STATISTICS") => StmtClauseExpect::UpdateSet,
        "INSERT" => StmtClauseExpect::InsertSource,
        "ALTER" => alter_clause_expect(code, ci),
        _ => StmtClauseExpect::None,
    }
}

fn alter_clause_expect(code: &[&TokenWithSpan], ci: usize) -> StmtClauseExpect {
    if is_next_kw(code, ci, "TABLE") {
        StmtClauseExpect::AlterTable
    } else {
        StmtClauseExpect::AlterSet
    }
}

fn advance_stmt_expect(code: &[&TokenWithSpan], ci: usize, expect: &mut StmtClauseExpect) -> bool {
    let Some(word) = unquoted_word(code[ci]) else {
        return false;
    };
    let upper = word.to_ascii_uppercase();
    match *expect {
        StmtClauseExpect::CteMainDml
            if matches!(
                upper.as_str(),
                "SELECT" | "INSERT" | "UPDATE" | "DELETE" | "MERGE"
            ) =>
        {
            *expect = initial_stmt_expect(code, ci);
            true
        }
        StmtClauseExpect::UpdateSet if upper == "SET" => {
            *expect = StmtClauseExpect::None;
            true
        }
        StmtClauseExpect::InsertSource
            if matches!(upper.as_str(), "VALUES" | "SELECT" | "EXEC" | "EXECUTE") =>
        {
            *expect = StmtClauseExpect::None;
            true
        }
        StmtClauseExpect::AlterSet if upper == "SET" && is_alter_internal_set(code, ci) => {
            *expect = StmtClauseExpect::None;
            true
        }
        _ => false,
    }
}

fn is_alter_internal_set(code: &[&TokenWithSpan], ci: usize) -> bool {
    if ci == 0 || is_continuation_prev(code[ci - 1]) || next_is_variable(code, ci) {
        return false;
    }
    is_alter_database_direct_set(code, ci) || !is_next_mssql_session_set_option(code, ci)
}

const MSSQL_SESSION_SET_OPTIONS: &[&str] = &[
    "ANSI_DEFAULTS",
    "ANSI_NULLS",
    "ANSI_NULL_DFLT_OFF",
    "ANSI_NULL_DFLT_ON",
    "ANSI_PADDING",
    "ANSI_WARNINGS",
    "ARITHABORT",
    "ARITHIGNORE",
    "CONCAT_NULL_YIELDS_NULL",
    "CONTEXT_INFO",
    "CURSOR_CLOSE_ON_COMMIT",
    "DATEFIRST",
    "DATEFORMAT",
    "DEADLOCK_PRIORITY",
    "FIPS_FLAGGER",
    "FMTONLY",
    "FORCEPLAN",
    "IDENTITY_INSERT",
    "IMPLICIT_TRANSACTIONS",
    "LANGUAGE",
    "LOCK_TIMEOUT",
    "NOCOUNT",
    "NOEXEC",
    "NO_BROWSETABLE",
    "NUMERIC_ROUNDABORT",
    "OFFSETS",
    "PARSEONLY",
    "QUERY_GOVERNOR_COST_LIMIT",
    "QUOTED_IDENTIFIER",
    "REMOTE_PROC_TRANSACTIONS",
    "ROWCOUNT",
    "SHOWPLAN_ALL",
    "SHOWPLAN_TEXT",
    "SHOWPLAN_XML",
    "STATISTICS",
    "TEXTSIZE",
    "TRANSACTION",
    "XACT_ABORT",
];

const MSSQL_UNCONDITIONAL_STMT_STARTERS: &[&str] = &[
    "BACKUP",
    "BEGIN",
    "BREAK",
    "CHECKPOINT",
    "CLOSE",
    "COMMIT",
    "CONTINUE",
    "CREATE",
    "DBCC",
    "DEALLOCATE",
    "DECLARE",
    "DELETE",
    "DENY",
    "EXEC",
    "EXECUTE",
    "FETCH",
    "GOTO",
    "GRANT",
    "INSERT",
    "OPEN",
    "PRINT",
    "RAISERROR",
    "RESTORE",
    "RETURN",
    "REVERT",
    "REVOKE",
    "ROLLBACK",
    "SELECT",
    "SET",
    "THROW",
    "TRUNCATE",
    "USE",
    "WAITFOR",
    "WHILE",
];

fn has_unquoted_prefix_before_word(code: &[&TokenWithSpan], ci: usize, prefix: &[&str]) -> bool {
    let needed = prefix.len() + 1;
    ci >= needed
        && matches!(code[ci - 1].token, Token::Word(_))
        && prefix
            .iter()
            .enumerate()
            .all(|(offset, kw)| is_unquoted_kw(code[ci - needed + offset], kw))
}

fn is_alter_database_direct_set(code: &[&TokenWithSpan], ci: usize) -> bool {
    has_unquoted_prefix_before_word(code, ci, &["ALTER", "DATABASE"])
}

fn is_next_mssql_session_set_option(code: &[&TokenWithSpan], ci: usize) -> bool {
    code.get(ci + 1)
        .copied()
        .and_then(unquoted_word)
        .is_some_and(|word| is_mssql_session_set_option(&word.to_ascii_uppercase()))
}

fn is_mssql_session_set_option(upper: &str) -> bool {
    MSSQL_SESSION_SET_OPTIONS.contains(&upper)
}

pub(super) fn is_mssql_alter_ag_join(code: &[&TokenWithSpan], ci: usize) -> bool {
    is_unquoted_kw(code[ci], "JOIN") && is_after_alter_availability_group_name(code, ci)
}

fn is_after_alter_availability_group_name(code: &[&TokenWithSpan], ci: usize) -> bool {
    has_unquoted_prefix_before_word(code, ci, &["ALTER", "AVAILABILITY", "GROUP"])
}

fn is_blocked_by_prev(code: &[&TokenWithSpan], ci: usize) -> bool {
    if is_mssql_alter_ag_join(code, ci - 1) {
        return false;
    }
    is_continuation_prev(code[ci - 1])
}

fn should_split_before(code: &[&TokenWithSpan], ci: usize, stmt_expect: StmtClauseExpect) -> bool {
    if ci == 0 || is_blocked_by_prev(code, ci) {
        return false;
    }
    let Some(word) = unquoted_word(code[ci]) else {
        return false;
    };
    let upper = word.to_ascii_uppercase();
    if is_suppressed_clause_keyword(code, ci, &upper, stmt_expect) {
        return false;
    }
    is_mssql_stmt_starter(code, ci, &upper)
}

fn is_suppressed_clause_keyword(
    code: &[&TokenWithSpan],
    ci: usize,
    upper: &str,
    stmt_expect: StmtClauseExpect,
) -> bool {
    is_alter_table_suppressed(code, ci, upper, stmt_expect)
        || is_suppressed_dml_clause(code[ci - 1], upper)
        || is_suppressed_non_dml_clause(code, ci, upper)
}

fn is_alter_table_suppressed(
    code: &[&TokenWithSpan],
    ci: usize,
    upper: &str,
    stmt_expect: StmtClauseExpect,
) -> bool {
    stmt_expect == StmtClauseExpect::AlterTable && is_alter_table_internal_keyword(code, ci, upper)
}

fn is_suppressed_dml_clause(prev: &TokenWithSpan, upper: &str) -> bool {
    match upper {
        "INSERT" => is_unquoted_kw(prev, "BULK") || is_dml_event_timing_prev(prev),
        "UPDATE" | "DELETE" => is_dml_event_timing_prev(prev),
        _ => false,
    }
}

fn is_suppressed_non_dml_clause(code: &[&TokenWithSpan], ci: usize, upper: &str) -> bool {
    match upper {
        "SELECT" => is_set_op_all_prev(code, ci),
        "SET" => is_suppressed_set_clause(code, ci),
        "FETCH" => is_fetch_row_prev(code[ci - 1]),
        "WITH" => !is_mssql_with_query_start(code, ci),
        "GRANT" | "DENY" | "REVOKE" => is_after_alter_availability_group_name(code, ci),
        _ => false,
    }
}

fn is_suppressed_set_clause(code: &[&TokenWithSpan], ci: usize) -> bool {
    is_unquoted_kw(code[ci - 1], "UPDATE") && !(ci >= 2 && is_dml_event_timing_prev(code[ci - 2]))
}

fn is_fetch_row_prev(tok: &TokenWithSpan) -> bool {
    is_unquoted_kw(tok, "ROW") || is_unquoted_kw(tok, "ROWS")
}

fn is_dml_event_timing_prev(tok: &TokenWithSpan) -> bool {
    is_unquoted_kw(tok, "AFTER") || is_unquoted_kw(tok, "BEFORE")
}

fn is_set_op_all_prev(code: &[&TokenWithSpan], ci: usize) -> bool {
    ci >= 2
        && is_unquoted_kw(code[ci - 1], "ALL")
        && (is_unquoted_kw(code[ci - 2], "UNION")
            || is_unquoted_kw(code[ci - 2], "INTERSECT")
            || is_unquoted_kw(code[ci - 2], "EXCEPT"))
}

fn is_alter_table_internal_keyword(code: &[&TokenWithSpan], ci: usize, upper: &str) -> bool {
    match upper {
        "DROP" => is_alter_table_column_drop(code, ci),
        "DELETE" | "UPDATE" => is_unquoted_kw(code[ci - 1], "ON"),
        "SET" => {
            is_unquoted_kw(code[ci - 1], "DELETE")
                || code.get(ci + 1).is_some_and(|t| t.token == Token::LParen)
        }
        _ => false,
    }
}

fn is_alter_table_column_drop(code: &[&TokenWithSpan], ci: usize) -> bool {
    let Some(next) = code.get(ci + 1).copied().and_then(unquoted_word) else {
        return false;
    };
    match next.to_ascii_uppercase().as_str() {
        "DEFAULT" | "MASKED" | "PERSISTED" | "SPARSE" | "ROWGUIDCOL" | "HIDDEN" => true,
        "NOT" => is_next_kw(code, ci + 1, "FOR") && is_next_kw(code, ci + 2, "REPLICATION"),
        _ => false,
    }
}

fn is_non_standalone_drop(code: &[&TokenWithSpan], ci: usize) -> bool {
    let Some(next_tok) = code.get(ci + 1) else {
        return false;
    };
    if matches!(
        next_tok.token,
        Token::LParen | Token::SingleQuotedString(_) | Token::NationalStringLiteral(_)
    ) {
        return true;
    }
    let Some(next) = unquoted_word(next_tok) else {
        return false;
    };
    match next.to_ascii_uppercase().as_str() {
        "CONSTRAINT" | "MEMBER" | "PERIOD" | "FILTER" | "BLOCK" | "TARGET" | "ENCRYPTION"
        | "FILE" | "VALUE" | "ALL" => true,
        "COLUMN" => {
            !((is_next_kw(code, ci + 1, "ENCRYPTION") || is_next_kw(code, ci + 1, "MASTER"))
                && is_next_kw(code, ci + 2, "KEY"))
        }
        "CREDENTIAL" => has_unquoted_prefix_before_word(code, ci, &["ALTER", "LOGIN"]),
        "EVENT" => {
            !(is_next_kw(code, ci + 1, "SESSION") || is_next_kw(code, ci + 1, "NOTIFICATION"))
        }
        _ => false,
    }
}

fn next_is_variable(code: &[&TokenWithSpan], ci: usize) -> bool {
    code.get(ci + 1)
        .copied()
        .and_then(unquoted_word)
        .is_some_and(|word| word.starts_with('@'))
}

pub(super) fn is_mssql_stmt_starter(code: &[&TokenWithSpan], ci: usize, upper: &str) -> bool {
    MSSQL_UNCONDITIONAL_STMT_STARTERS.contains(&upper)
        || is_guarded_mssql_stmt_starter(code, ci, upper)
        || is_prefixed_mssql_stmt_starter(code, ci, upper)
}

fn is_guarded_mssql_stmt_starter(code: &[&TokenWithSpan], ci: usize, upper: &str) -> bool {
    match upper {
        "DROP" => !is_non_standalone_drop(code, ci),
        "MERGE" => !is_next_kw(code, ci, "RANGE") && !is_next_kw(code, ci, "JOIN"),
        "ALTER" => !is_next_kw(code, ci, "COLUMN"),
        "UPDATE" => !code.get(ci + 1).is_some_and(|t| t.token == Token::LParen),
        "IF" => !is_ddl_if_guard(code, ci),
        "RECONFIGURE" => ci == 0 || !is_unquoted_kw(code[ci - 1], "GOVERNOR"),
        _ => false,
    }
}

fn is_prefixed_mssql_stmt_starter(code: &[&TokenWithSpan], ci: usize, upper: &str) -> bool {
    match upper {
        "WITH" => is_mssql_with_query_start(code, ci),
        "END" => is_mssql_non_block_end(code, ci),
        "SAVE" => is_next_kw(code, ci, "TRAN") || is_next_kw(code, ci, "TRANSACTION"),
        "BULK" => is_next_kw(code, ci, "INSERT"),
        "ENABLE" | "DISABLE" => is_standalone_trigger_toggle(code, ci),
        _ => false,
    }
}

fn is_standalone_trigger_toggle(code: &[&TokenWithSpan], ci: usize) -> bool {
    if !is_next_kw(code, ci, "TRIGGER") {
        return false;
    }
    let mut expect_word = true;
    for tok in &code[ci + 2..] {
        if expect_word {
            if !matches!(tok.token, Token::Word(_)) || is_unquoted_kw(tok, "ON") {
                return false;
            }
            expect_word = false;
            continue;
        }
        if is_unquoted_kw(tok, "ON") {
            return true;
        }
        if !matches!(tok.token, Token::Period | Token::Comma) {
            return false;
        }
        expect_word = true;
    }
    false
}

fn is_mssql_body_start(code: &[&TokenWithSpan], ci: usize) -> bool {
    if is_continuation_prev(code[ci - 1]) {
        return false;
    }
    let Some(word) = unquoted_word(code[ci]) else {
        return false;
    };
    let upper = word.to_ascii_uppercase();
    is_mssql_stmt_starter(code, ci, &upper)
}

fn is_continuation_prev(tok: &TokenWithSpan) -> bool {
    if is_continuation_punct(&tok.token) {
        return true;
    }
    let Some(word) = unquoted_word(tok) else {
        return false;
    };
    is_continuation_keyword(&word.to_ascii_uppercase())
}

fn is_continuation_punct(token: &Token) -> bool {
    matches!(
        token,
        Token::Period
            | Token::Comma
            | Token::LParen
            | Token::Plus
            | Token::Minus
            | Token::Mul
            | Token::Div
            | Token::Mod
            | Token::Eq
            | Token::Neq
            | Token::Lt
            | Token::LtEq
            | Token::Gt
            | Token::GtEq
            | Token::Ampersand
            | Token::Pipe
            | Token::Caret
            | Token::Tilde
            | Token::Colon
            | Token::DoubleColon
            | Token::Assignment
    )
}

fn is_continuation_keyword(upper: &str) -> bool {
    matches!(
        upper,
        "SELECT"
            | "FROM"
            | "WHERE"
            | "JOIN"
            | "AND"
            | "OR"
            | "NOT"
            | "IN"
            | "IS"
            | "LIKE"
            | "BETWEEN"
            | "CASE"
            | "WHEN"
            | "THEN"
            | "ELSE"
            | "AS"
            | "BY"
            | "HAVING"
            | "INTO"
            | "UNION"
            | "INTERSECT"
            | "EXCEPT"
            | "FOR"
            | "TO"
            | "OF"
            | "WITH"
            | "USING"
            | "OVER"
            | "PARTITION"
            | "ORDER"
            | "GROUP"
            | "TOP"
            | "DISTINCT"
            | "OFFSET"
            | "GRANT"
            | "REVOKE"
            | "DENY"
            | "CREATE"
            | "EXEC"
            | "EXECUTE"
            | "DECLARE"
    )
}

fn is_mssql_with_query_start(code: &[&TokenWithSpan], ci: usize) -> bool {
    is_cte_with_start(code, ci) || is_xmlnamespaces_with_start(code, ci)
}

fn is_xmlnamespaces_with_start(code: &[&TokenWithSpan], ci: usize) -> bool {
    is_next_kw(code, ci, "XMLNAMESPACES")
        && code.get(ci + 2).is_some_and(|t| t.token == Token::LParen)
}

fn is_cte_with_start(code: &[&TokenWithSpan], ci: usize) -> bool {
    let Some(name_tok) = code.get(ci + 1) else {
        return false;
    };
    if !matches!(name_tok.token, Token::Word(_)) {
        return false;
    }
    let mut pos = ci + 2;
    if code.get(pos).is_some_and(|t| t.token == Token::LParen) {
        let Some(close) = find_matching_rparen(code, pos) else {
            return false;
        };
        pos = close + 1;
    }
    code.get(pos).is_some_and(|t| is_unquoted_kw(t, "AS"))
        && code.get(pos + 1).is_some_and(|t| t.token == Token::LParen)
}

pub(super) fn is_mssql_non_block_begin(code: &[&TokenWithSpan], ci: usize) -> bool {
    let Some(next) = code.get(ci + 1).copied().and_then(unquoted_word) else {
        return false;
    };
    matches!(
        next.to_ascii_uppercase().as_str(),
        "TRAN" | "TRANSACTION" | "WORK" | "DISTRIBUTED" | "DIALOG" | "CONVERSATION"
    )
}

pub(super) fn is_mssql_non_block_end(code: &[&TokenWithSpan], ci: usize) -> bool {
    is_next_kw(code, ci, "CONVERSATION")
}

pub(super) fn is_mssql_batch_definition_start(code: &[&TokenWithSpan], ci: usize) -> bool {
    let Some(first) = code.get(ci) else {
        return false;
    };
    let pos = if is_unquoted_kw(first, "CREATE") {
        if is_next_kw(code, ci, "OR")
            && code.get(ci + 2).is_some_and(|t| is_unquoted_kw(t, "ALTER"))
        {
            ci + 3
        } else {
            ci + 1
        }
    } else if is_unquoted_kw(first, "ALTER") {
        ci + 1
    } else {
        return false;
    };
    code.get(pos)
        .copied()
        .and_then(unquoted_word)
        .is_some_and(|word| {
            matches!(
                word.to_ascii_uppercase().as_str(),
                "PROC" | "PROCEDURE" | "FUNCTION" | "TRIGGER" | "VIEW"
            )
        })
}

pub(super) fn is_mssql_top_level_procedural_start(code: &[&TokenWithSpan]) -> bool {
    let Some(first) = code.first() else {
        return false;
    };
    if is_unquoted_kw(first, "IF") || is_unquoted_kw(first, "WHILE") {
        return true;
    }
    is_unquoted_kw(first, "BEGIN") && !is_mssql_non_block_begin(code, 0)
}

fn is_next_kw(code: &[&TokenWithSpan], ci: usize, expected: &str) -> bool {
    code.get(ci + 1)
        .is_some_and(|tok| is_unquoted_kw(tok, expected))
}
