mod mssql;

use sqlparser::keywords::{Keyword, RESERVED_FOR_COLUMN_ALIAS};
use sqlparser::tokenizer::{Token, TokenWithSpan, Word};

use crate::SqlDialect;
use crate::tokenize::{ExpandedRoutineBody, TokenChunk, tokenize_pg_routine_body};

pub(crate) struct ExtractedStatement {
    pub(crate) start_line: u32,
    pub(crate) end_line: u32,
    pub(crate) name: Option<String>,
    pub(crate) decision_points: u32,
    pub(crate) cognitive_complexity: u32,
    pub(crate) tokens: Vec<TokenWithSpan>,
    pub(crate) routine_body_tokens: Vec<ExpandedRoutineBody>,
}

pub(crate) fn extract_statements(
    chunks: &[TokenChunk],
    dialect: SqlDialect,
) -> Vec<ExtractedStatement> {
    let mut statements = Vec::new();
    for chunk in chunks {
        extract_chunk_statements(chunk, dialect, &mut statements);
    }
    statements
}

fn extract_chunk_statements(
    chunk: &TokenChunk,
    dialect: SqlDialect,
    out: &mut Vec<ExtractedStatement>,
) {
    if chunk.is_custom_delimited {
        out.extend(finalize_statement(chunk.tokens.clone(), dialect));
        return;
    }
    let split = if dialect == SqlDialect::Mssql {
        mssql::split_mssql_batch(&chunk.tokens)
    } else {
        split_standard_chunk(&chunk.tokens)
    };
    out.extend(
        split
            .into_iter()
            .filter_map(|raw_tokens| finalize_statement(raw_tokens, dialect)),
    );
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SplitBlock {
    Begin,
    Case,
}

struct SplitState {
    paren_depth: usize,
    blocks: Vec<SplitBlock>,
    is_routine_stmt: bool,
    stmt_start: usize,
}

fn split_standard_chunk(tokens: &[TokenWithSpan]) -> Vec<Vec<TokenWithSpan>> {
    let mut result = Vec::new();
    let mut state = SplitState {
        paren_depth: 0,
        blocks: Vec::new(),
        is_routine_stmt: false,
        stmt_start: 0,
    };
    let mut idx = 0usize;

    while idx < tokens.len() {
        idx = step_split_token(tokens, idx, &mut state, &mut result);
    }
    push_trimmed_slice(tokens, state.stmt_start, tokens.len(), &mut result);
    result
}

fn step_split_token(
    tokens: &[TokenWithSpan],
    idx: usize,
    state: &mut SplitState,
    result: &mut Vec<Vec<TokenWithSpan>>,
) -> usize {
    let tok = &tokens[idx].token;
    if matches!(tok, Token::Whitespace(_) | Token::EOF) {
        return idx + 1;
    }
    detect_routine_start(tokens, idx, state);
    match tok {
        Token::LParen => state.paren_depth += 1,
        Token::RParen => state.paren_depth = state.paren_depth.saturating_sub(1),
        Token::SemiColon if state.paren_depth == 0 && state.blocks.is_empty() => {
            finish_top_level_stmt(tokens, idx, state, result);
        }
        Token::Word(_) if state.is_routine_stmt => {
            return update_routine_split_blocks(tokens, idx, &mut state.blocks);
        }
        _ => {}
    }
    idx + 1
}

fn detect_routine_start(tokens: &[TokenWithSpan], idx: usize, state: &mut SplitState) {
    if state.stmt_start <= idx && !has_code_before(tokens, state.stmt_start, idx) {
        state.is_routine_stmt = starts_routine_header(tokens, idx);
    }
}

fn finish_top_level_stmt(
    tokens: &[TokenWithSpan],
    idx: usize,
    state: &mut SplitState,
    result: &mut Vec<Vec<TokenWithSpan>>,
) {
    push_trimmed_slice(tokens, state.stmt_start, idx, result);
    state.stmt_start = idx + 1;
    state.is_routine_stmt = false;
}

fn has_code_before(tokens: &[TokenWithSpan], start: usize, end: usize) -> bool {
    tokens[start..end]
        .iter()
        .any(|t| !matches!(t.token, Token::Whitespace(_) | Token::EOF))
}

fn starts_routine_header(tokens: &[TokenWithSpan], start: usize) -> bool {
    if !is_unquoted_kw(&tokens[start], "CREATE") {
        return false;
    }
    let header_code: Vec<&TokenWithSpan> = tokens[start..]
        .iter()
        .filter(|t| !matches!(t.token, Token::Whitespace(_) | Token::EOF))
        .take_while(|t| !matches!(t.token, Token::SemiColon | Token::LParen))
        .take(32)
        .collect();
    let pos = skip_create_modifiers(&header_code, 1, SqlDialect::Generic);
    header_code
        .get(pos)
        .copied()
        .is_some_and(|tok| is_routine_object_kind(tok, SqlDialect::Generic))
}

fn is_routine_object_kind(tok: &TokenWithSpan, dialect: SqlDialect) -> bool {
    is_unquoted_kw(tok, "FUNCTION")
        || is_unquoted_kw(tok, "PROCEDURE")
        || is_unquoted_kw(tok, "TRIGGER")
        || (dialect == SqlDialect::Mssql && is_unquoted_kw(tok, "PROC"))
}

fn update_routine_split_blocks(
    tokens: &[TokenWithSpan],
    idx: usize,
    blocks: &mut Vec<SplitBlock>,
) -> usize {
    let tok = &tokens[idx];
    if is_unquoted_kw(tok, "BEGIN") {
        blocks.push(SplitBlock::Begin);
        return idx + 1;
    }
    if is_unquoted_kw(tok, "CASE") && !blocks.is_empty() {
        blocks.push(SplitBlock::Case);
        return idx + 1;
    }
    if is_unquoted_kw(tok, "END") && !blocks.is_empty() {
        return handle_split_end(tokens, idx, blocks);
    }
    idx + 1
}

fn handle_split_end(tokens: &[TokenWithSpan], idx: usize, blocks: &mut Vec<SplitBlock>) -> usize {
    if let Some(next) = next_code_idx(tokens, idx + 1) {
        if is_unquoted_kw(&tokens[next], "CASE") {
            pop_matching_split_block(blocks, SplitBlock::Case);
            return next + 1;
        }
        if is_compound_end_tail(&tokens[next]) {
            return next + 1;
        }
    }
    blocks.pop();
    idx + 1
}

fn pop_matching_split_block(blocks: &mut Vec<SplitBlock>, target: SplitBlock) {
    if let Some(pos) = blocks.iter().rposition(|&b| b == target) {
        blocks.truncate(pos);
    }
}

fn is_compound_end_tail(tok: &TokenWithSpan) -> bool {
    is_unquoted_kw(tok, "IF")
        || is_unquoted_kw(tok, "LOOP")
        || is_unquoted_kw(tok, "WHILE")
        || is_unquoted_kw(tok, "REPEAT")
}

fn push_trimmed_slice(
    tokens: &[TokenWithSpan],
    start: usize,
    end: usize,
    out: &mut Vec<Vec<TokenWithSpan>>,
) {
    let slice = &tokens[start..end];
    let first = slice
        .iter()
        .position(|t| !matches!(t.token, Token::Whitespace(_) | Token::EOF));
    let last = slice
        .iter()
        .rposition(|t| !matches!(t.token, Token::Whitespace(_) | Token::EOF));
    if let (Some(first), Some(last)) = (first, last) {
        out.push(slice[first..=last].to_vec());
    }
}

fn finalize_statement(
    tokens: Vec<TokenWithSpan>,
    dialect: SqlDialect,
) -> Option<ExtractedStatement> {
    let code_tokens: Vec<&TokenWithSpan> = tokens
        .iter()
        .filter(|t| !matches!(t.token, Token::Whitespace(_) | Token::EOF))
        .collect();
    let first = *code_tokens.first()?;
    let last = *code_tokens.last()?;
    let start_line = first.span.start.line as u32;
    let end_line = (last.span.end.line as u32).max(start_line);
    let name = extract_object_name(&code_tokens, dialect);
    let scored = score_statement(&code_tokens, dialect);
    Some(ExtractedStatement {
        start_line,
        end_line,
        name,
        decision_points: scored.decision_points,
        cognitive_complexity: scored.cognitive_complexity,
        tokens,
        routine_body_tokens: scored.routine_body_tokens,
    })
}

fn extract_object_name(code: &[&TokenWithSpan], dialect: SqlDialect) -> Option<String> {
    let mut pos = object_kind_start_pos(code, dialect)?;
    let kind_tok = *code.get(pos)?;
    if !is_named_object_kind(kind_tok, dialect) {
        return None;
    }
    let is_index = is_unquoted_kw(kind_tok, "INDEX");
    pos = advance_index_prefix(code, pos + 1, is_index);
    let name_tok = *code.get(pos)?;
    if is_index && is_unnamed_index_target(name_tok, dialect) {
        return None;
    }
    read_qualified_name(code, pos)
}

fn object_kind_start_pos(code: &[&TokenWithSpan], dialect: SqlDialect) -> Option<usize> {
    let first = *code.first()?;
    if is_unquoted_kw(first, "CREATE") {
        Some(skip_create_modifiers(code, 1, dialect))
    } else if dialect == SqlDialect::Mssql
        && is_unquoted_kw(first, "ALTER")
        && code
            .get(1)
            .copied()
            .is_some_and(|tok| is_routine_object_kind(tok, dialect))
    {
        Some(1)
    } else {
        None
    }
}

fn advance_index_prefix(code: &[&TokenWithSpan], mut pos: usize, is_index: bool) -> usize {
    if is_index
        && code
            .get(pos)
            .is_some_and(|t| is_unquoted_kw(t, "CONCURRENTLY"))
    {
        pos += 1;
    }
    skip_if_not_exists(code, pos)
}

fn is_unnamed_index_target(name_tok: &TokenWithSpan, dialect: SqlDialect) -> bool {
    is_unquoted_kw(name_tok, "ON")
        || (dialect == SqlDialect::Mssql && is_unquoted_kw(name_tok, "ALL"))
}

fn skip_create_modifiers(code: &[&TokenWithSpan], mut pos: usize, dialect: SqlDialect) -> usize {
    while let Some(next_pos) = step_create_modifier(code, pos, dialect) {
        pos = next_pos;
    }
    pos
}

fn step_create_modifier(code: &[&TokenWithSpan], pos: usize, dialect: SqlDialect) -> Option<usize> {
    let tok = *code.get(pos)?;
    if is_create_or_modifier(code, pos, dialect) {
        return Some(pos + 2);
    }
    if is_single_create_modifier(tok, dialect) {
        return Some(pos + 1);
    }
    if is_unquoted_kw(tok, "DEFINER") {
        return Some(skip_definer_clause(code, pos + 1, dialect));
    }
    if is_unquoted_kw(tok, "ALGORITHM") {
        return Some(skip_key_eq_val(code, pos + 1));
    }
    if is_unquoted_kw(tok, "SQL")
        && code
            .get(pos + 1)
            .is_some_and(|t| is_unquoted_kw(t, "SECURITY"))
    {
        return Some((pos + 3).min(code.len()));
    }
    None
}

fn is_create_or_modifier(code: &[&TokenWithSpan], pos: usize, dialect: SqlDialect) -> bool {
    is_unquoted_kw(code[pos], "OR")
        && code.get(pos + 1).is_some_and(|t| {
            is_unquoted_kw(t, "REPLACE")
                || (dialect == SqlDialect::Mssql && is_unquoted_kw(t, "ALTER"))
        })
}

fn is_single_create_modifier(tok: &TokenWithSpan, dialect: SqlDialect) -> bool {
    let Some(word) = unquoted_word(tok) else {
        return false;
    };
    let upper = word.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "TEMP"
            | "TEMPORARY"
            | "UNLOGGED"
            | "MATERIALIZED"
            | "UNIQUE"
            | "RECURSIVE"
            | "GLOBAL"
            | "LOCAL"
            | "FULLTEXT"
            | "SPATIAL"
            | "CONSTRAINT"
    ) || (dialect == SqlDialect::Mssql && matches!(upper.as_str(), "CLUSTERED" | "NONCLUSTERED"))
}

fn skip_key_eq_val(code: &[&TokenWithSpan], mut pos: usize) -> usize {
    if code.get(pos).is_some_and(|t| t.token == Token::Eq) {
        pos += 1;
    }
    (pos + 1).min(code.len())
}

fn skip_definer_clause(code: &[&TokenWithSpan], mut pos: usize, dialect: SqlDialect) -> usize {
    if code.get(pos).is_some_and(|t| t.token == Token::Eq) {
        pos += 1;
    }
    while pos < code.len() {
        let tok = code[pos];
        if is_named_object_kind(tok, dialect)
            || is_unquoted_kw(tok, "SQL")
            || is_unquoted_kw(tok, "ALGORITHM")
        {
            break;
        }
        pos += 1;
    }
    pos
}

fn is_named_object_kind(tok: &TokenWithSpan, dialect: SqlDialect) -> bool {
    let Some(word) = unquoted_word(tok) else {
        return false;
    };
    let upper = word.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "TABLE" | "VIEW" | "INDEX" | "FUNCTION" | "PROCEDURE" | "TRIGGER" | "TYPE" | "MACRO"
    ) || (dialect == SqlDialect::Mssql && upper == "PROC")
}

fn skip_if_not_exists(code: &[&TokenWithSpan], pos: usize) -> usize {
    if code.get(pos).is_some_and(|t| is_unquoted_kw(t, "IF"))
        && code.get(pos + 1).is_some_and(|t| is_unquoted_kw(t, "NOT"))
        && code
            .get(pos + 2)
            .is_some_and(|t| is_unquoted_kw(t, "EXISTS"))
    {
        pos + 3
    } else {
        pos
    }
}

fn read_qualified_name(code: &[&TokenWithSpan], mut pos: usize) -> Option<String> {
    let Token::Word(first) = &code.get(pos)?.token else {
        return None;
    };
    let mut name = first.value.clone();
    pos += 1;
    while code.get(pos).is_some_and(|t| t.token == Token::Period)
        && let Some(Token::Word(part)) = code.get(pos + 1).map(|t| &t.token)
    {
        name.push('.');
        name.push_str(&part.value);
        pos += 2;
    }
    Some(name)
}

struct StatementScore {
    decision_points: u32,
    cognitive_complexity: u32,
    routine_body_tokens: Vec<ExpandedRoutineBody>,
}

fn score_statement(code: &[&TokenWithSpan], dialect: SqlDialect) -> StatementScore {
    let routine_kind = classify_routine_statement(code, dialect);
    let mut scorer = ComplexityScorer::new(routine_kind.is_inline_routine(), dialect);
    let mut routine_body_tokens = Vec::new();
    let mut idx = 0usize;

    while idx < code.len() {
        if routine_kind.allows_dollar_body()
            && dialect != SqlDialect::Mssql
            && is_routine_dollar_body(code, idx, routine_kind)
            && let Token::DollarQuotedString(dq) = &code[idx].token
        {
            if let Some(inner) =
                tokenize_pg_routine_body(&dq.value, code[idx].span.start.line as u32)
            {
                let inner_code: Vec<&TokenWithSpan> = inner
                    .iter()
                    .filter(|t| !matches!(t.token, Token::Whitespace(_) | Token::EOF))
                    .collect();
                scorer.score_slice(&inner_code, true);
                routine_body_tokens.push(ExpandedRoutineBody {
                    outer_start: code[idx].span.start,
                    tokens: inner,
                });
            }
            idx += 1;
            continue;
        }
        idx = scorer.step(code, idx);
    }

    StatementScore {
        decision_points: scorer.decision_points,
        cognitive_complexity: scorer.cognitive_complexity,
        routine_body_tokens,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RoutineKind {
    None,
    CreateRoutine,
    PgDo,
}

impl RoutineKind {
    fn is_inline_routine(self) -> bool {
        self == RoutineKind::CreateRoutine
    }

    fn allows_dollar_body(self) -> bool {
        self != RoutineKind::None
    }
}

fn classify_routine_statement(code: &[&TokenWithSpan], dialect: SqlDialect) -> RoutineKind {
    let Some(first) = code.first() else {
        return RoutineKind::None;
    };
    if dialect == SqlDialect::Mssql {
        return classify_mssql_routine(code, first);
    }
    if is_unquoted_kw(first, "DO") {
        return RoutineKind::PgDo;
    }
    if !is_unquoted_kw(first, "CREATE") {
        return RoutineKind::None;
    }
    let pos = skip_create_modifiers(code, 1, dialect);
    let is_routine = code
        .get(pos)
        .copied()
        .is_some_and(|tok| is_routine_object_kind(tok, dialect));
    if is_routine {
        RoutineKind::CreateRoutine
    } else {
        RoutineKind::None
    }
}

fn classify_mssql_routine(code: &[&TokenWithSpan], first: &TokenWithSpan) -> RoutineKind {
    if mssql::is_mssql_top_level_procedural_start(code) {
        return RoutineKind::CreateRoutine;
    }
    let pos = if is_unquoted_kw(first, "CREATE") {
        skip_create_modifiers(code, 1, SqlDialect::Mssql)
    } else if is_unquoted_kw(first, "ALTER") {
        1
    } else {
        return RoutineKind::None;
    };
    if code
        .get(pos)
        .copied()
        .is_some_and(|tok| is_routine_object_kind(tok, SqlDialect::Mssql))
    {
        RoutineKind::CreateRoutine
    } else {
        RoutineKind::None
    }
}

fn is_routine_dollar_body(code: &[&TokenWithSpan], idx: usize, kind: RoutineKind) -> bool {
    if !matches!(code[idx].token, Token::DollarQuotedString(_)) {
        return false;
    }
    if !has_sql_compatible_language(code) {
        return false;
    }
    match kind {
        RoutineKind::PgDo => true,
        RoutineKind::CreateRoutine => idx > 0 && is_unquoted_kw(code[idx - 1], "AS"),
        RoutineKind::None => false,
    }
}

fn has_sql_compatible_language(code: &[&TokenWithSpan]) -> bool {
    let Some(lang_idx) = code.iter().position(|t| is_unquoted_kw(t, "LANGUAGE")) else {
        return true;
    };
    let Some(next) = code.get(lang_idx + 1) else {
        return true;
    };
    let lang = match &next.token {
        Token::Word(w) => w.value.as_str(),
        Token::SingleQuotedString(s) => s.as_str(),
        _ => return true,
    };
    lang.eq_ignore_ascii_case("sql") || lang.eq_ignore_ascii_case("plpgsql")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActiveBlock {
    Case,
    Begin { has_exception: bool },
    If,
    Loop,
    Try,
    Catch,
    MssqlCtrlBegin { is_if: bool },
}

impl mssql::TryCatchBlock for ActiveBlock {
    fn try_catch_kind(self) -> Option<mssql::TryCatchKind> {
        match self {
            Self::Try => Some(mssql::TryCatchKind::Try),
            Self::Catch => Some(mssql::TryCatchKind::Catch),
            _ => None,
        }
    }
}

struct ComplexityScorer {
    decision_points: u32,
    cognitive_complexity: u32,
    in_routine: bool,
    dialect: SqlDialect,
    paren_subquery_stack: Vec<bool>,
    subquery_depth: u32,
    routine_block_depth: u32,
    blocks: Vec<ActiveBlock>,
    mssql_try_catch: mssql::TryCatchCounts,
    between_paren_depths: Vec<usize>,
    mssql_option_paren_depths: Vec<usize>,
    expect_loop_keyword: bool,
    mssql_ctrl: mssql::MssqlCtrlTracker,
}

impl ComplexityScorer {
    fn new(in_routine: bool, dialect: SqlDialect) -> Self {
        Self {
            decision_points: 0,
            cognitive_complexity: 0,
            in_routine,
            dialect,
            paren_subquery_stack: Vec::new(),
            subquery_depth: 0,
            routine_block_depth: 0,
            blocks: Vec::new(),
            mssql_try_catch: mssql::TryCatchCounts::new(),
            between_paren_depths: Vec::new(),
            mssql_option_paren_depths: Vec::new(),
            expect_loop_keyword: false,
            mssql_ctrl: mssql::MssqlCtrlTracker::new(),
        }
    }

    fn score_slice(&mut self, code: &[&TokenWithSpan], in_routine: bool) {
        let saved = self.in_routine;
        self.in_routine = in_routine;
        let mut idx = 0usize;
        while idx < code.len() {
            idx = self.step(code, idx);
        }
        self.in_routine = saved;
    }

    fn depth(&self) -> u32 {
        self.subquery_depth.saturating_add(self.routine_block_depth)
    }

    fn add_decision(&mut self, depth: u32) {
        self.decision_points = self.decision_points.saturating_add(1);
        self.cognitive_complexity = self
            .cognitive_complexity
            .saturating_add(depth.saturating_add(1));
    }

    fn step(&mut self, code: &[&TokenWithSpan], idx: usize) -> usize {
        if self.dialect == SqlDialect::Mssql && self.in_routine {
            let popped = self.mssql_ctrl.before_token(
                code,
                idx,
                self.paren_subquery_stack.len(),
                self.blocks.len(),
                self.blocks.last() == Some(&ActiveBlock::Case),
            );
            self.routine_block_depth = self.routine_block_depth.saturating_sub(popped);
        }
        let tok = code[idx];
        match &tok.token {
            Token::LParen => {
                self.handle_lparen(code, idx);
                idx + 1
            }
            Token::RParen => {
                self.handle_rparen();
                idx + 1
            }
            Token::Word(_) => self.handle_word(code, idx),
            _ => idx + 1,
        }
    }

    fn handle_lparen(&mut self, code: &[&TokenWithSpan], idx: usize) {
        let is_subquery = code
            .get(idx + 1)
            .is_some_and(|next| is_unquoted_kw(next, "SELECT") || is_unquoted_kw(next, "WITH"));
        if is_subquery {
            self.add_decision(self.depth());
            self.subquery_depth += 1;
        }
        self.paren_subquery_stack.push(is_subquery);
        if self.dialect == SqlDialect::Mssql
            && !is_subquery
            && idx > 0
            && is_unquoted_kw(code[idx - 1], "OPTION")
        {
            self.mssql_option_paren_depths
                .push(self.paren_subquery_stack.len());
        }
    }

    fn handle_rparen(&mut self) {
        let closing_depth = self.paren_subquery_stack.len();
        while self.between_paren_depths.last() == Some(&closing_depth) {
            self.between_paren_depths.pop();
        }
        if self.mssql_option_paren_depths.last() == Some(&closing_depth) {
            self.mssql_option_paren_depths.pop();
        }
        if self.paren_subquery_stack.pop() == Some(true) {
            self.subquery_depth = self.subquery_depth.saturating_sub(1);
        }
    }

    fn handle_word(&mut self, code: &[&TokenWithSpan], idx: usize) -> usize {
        let Some(word) = unquoted_word(code[idx]) else {
            return idx + 1;
        };
        let upper = word.to_ascii_uppercase();
        if upper == "INSERT"
            && let Some(end) = literal_seed_end(code, idx + 1, self.dialect)
        {
            return end;
        }
        if self.handle_query_keyword(code, idx, &upper) {
            return idx + 1;
        }
        if self.in_routine {
            return self.handle_routine_keyword(code, idx, &upper);
        }
        if upper == "END" {
            self.pop_case_block();
        }
        idx + 1
    }

    fn handle_query_keyword(&mut self, code: &[&TokenWithSpan], idx: usize, upper: &str) -> bool {
        if self.handle_case_or_between(upper) {
            return true;
        }
        if upper == "AND" {
            self.handle_and_keyword(code, idx);
            return true;
        }
        if let Some(scores) = classify_query_decision_keyword(
            code,
            idx,
            upper,
            self.dialect,
            !self.mssql_option_paren_depths.is_empty(),
        ) {
            if scores {
                self.add_decision(self.depth());
            }
            return true;
        }
        false
    }

    fn handle_case_or_between(&mut self, upper: &str) -> bool {
        match upper {
            "CASE" => self.blocks.push(ActiveBlock::Case),
            "WHEN" if self.blocks.last() == Some(&ActiveBlock::Case) => {
                self.add_decision(self.depth());
            }
            "WHEN" => {}
            "BETWEEN" => self
                .between_paren_depths
                .push(self.paren_subquery_stack.len()),
            _ => return false,
        }
        true
    }

    fn handle_and_keyword(&mut self, code: &[&TokenWithSpan], idx: usize) {
        let current_paren = self.paren_subquery_stack.len();
        if self.between_paren_depths.last() == Some(&current_paren) {
            self.between_paren_depths.pop();
            return;
        }
        if is_transaction_chain_and(code, idx) {
            return;
        }
        self.add_decision(self.depth());
    }

    fn handle_routine_keyword(
        &mut self,
        code: &[&TokenWithSpan],
        idx: usize,
        upper: &str,
    ) -> usize {
        if self.dialect == SqlDialect::Mssql {
            return self.handle_mssql_routine_keyword(code, idx, upper);
        }
        if upper == "END" {
            return self.handle_routine_end(code, idx);
        }
        if !self.handle_routine_branch_keyword(code, idx, upper) {
            self.handle_routine_loop_keyword(code, idx, upper);
        }
        idx + 1
    }

    fn handle_mssql_routine_keyword(
        &mut self,
        code: &[&TokenWithSpan],
        idx: usize,
        upper: &str,
    ) -> usize {
        match upper {
            "BEGIN" => self.handle_mssql_begin(code, idx),
            "END" => self.handle_mssql_end(code, idx),
            "IF" if !is_ddl_if_guard(code, idx) => {
                self.enter_mssql_ctrl(idx, true);
                idx + 1
            }
            "WHILE" => {
                self.enter_mssql_ctrl(idx, false);
                idx + 1
            }
            "ELSE" if self.blocks.last() != Some(&ActiveBlock::Case) => {
                self.handle_mssql_else(code, idx);
                idx + 1
            }
            _ => idx + 1,
        }
    }

    fn enter_mssql_ctrl(&mut self, idx: usize, is_if: bool) {
        self.add_decision(self.depth());
        self.routine_block_depth += 1;
        self.mssql_ctrl.enter_condition(
            idx,
            self.paren_subquery_stack.len(),
            self.blocks.len(),
            is_if,
        );
    }

    fn handle_mssql_else(&mut self, code: &[&TokenWithSpan], idx: usize) {
        let is_else_if = code
            .get(idx + 1)
            .is_some_and(|t| is_unquoted_kw(t, "IF") && !is_ddl_if_guard(code, idx + 1));
        if !is_else_if {
            self.routine_block_depth += 1;
            self.mssql_ctrl
                .enter_else(self.paren_subquery_stack.len(), self.blocks.len());
        }
    }

    fn handle_mssql_begin(&mut self, code: &[&TokenWithSpan], idx: usize) -> usize {
        if code.get(idx + 1).is_some_and(|t| is_unquoted_kw(t, "TRY")) {
            self.mssql_try_catch
                .push(&mut self.blocks, ActiveBlock::Try);
            return idx + 2;
        }
        if code
            .get(idx + 1)
            .is_some_and(|t| is_unquoted_kw(t, "CATCH"))
        {
            self.add_decision(self.depth());
            self.mssql_try_catch
                .push(&mut self.blocks, ActiveBlock::Catch);
            self.routine_block_depth += 1;
            return idx + 2;
        }
        if mssql::is_mssql_non_block_begin(code, idx) {
            return idx + 1;
        }
        let block = if let Some(is_if) = self.mssql_ctrl.take_ctrl_block_begin(
            idx,
            self.paren_subquery_stack.len(),
            self.blocks.len(),
        ) {
            ActiveBlock::MssqlCtrlBegin { is_if }
        } else {
            ActiveBlock::Begin {
                has_exception: false,
            }
        };
        self.mssql_try_catch.push(&mut self.blocks, block);
        idx + 1
    }

    fn handle_mssql_end(&mut self, code: &[&TokenWithSpan], idx: usize) -> usize {
        if self.blocks.last() == Some(&ActiveBlock::Case) {
            self.blocks.pop();
            return idx + 1;
        }
        if mssql::is_mssql_non_block_end(code, idx) {
            return idx + 2;
        }
        if code.get(idx + 1).is_some_and(|t| is_unquoted_kw(t, "TRY")) {
            self.pop_mssql_block_until(ActiveBlock::Try);
            return idx + 2;
        }
        if code
            .get(idx + 1)
            .is_some_and(|t| is_unquoted_kw(t, "CATCH"))
        {
            self.pop_mssql_block_until(ActiveBlock::Catch);
            self.unwind_mssql_child_frames(code, idx + 2, false);
            return idx + 2;
        }
        if let Some(popped) = self.mssql_try_catch.pop(&mut self.blocks) {
            self.finish_mssql_popped_block(popped, code, idx + 1);
        }
        idx + 1
    }

    fn finish_mssql_popped_block(
        &mut self,
        popped: ActiveBlock,
        code: &[&TokenWithSpan],
        next_idx: usize,
    ) {
        if let ActiveBlock::MssqlCtrlBegin { is_if } = popped {
            self.routine_block_depth = self.routine_block_depth.saturating_sub(1);
            self.unwind_mssql_child_frames(code, next_idx, is_if);
        } else if popped == ActiveBlock::Catch {
            self.routine_block_depth = self.routine_block_depth.saturating_sub(1);
        }
    }

    fn unwind_mssql_child_frames(&mut self, code: &[&TokenWithSpan], next_idx: usize, is_if: bool) {
        let popped = self.mssql_ctrl.after_ctrl_block_end(
            code,
            next_idx,
            self.paren_subquery_stack.len(),
            self.blocks.len(),
            is_if,
        );
        self.routine_block_depth = self.routine_block_depth.saturating_sub(popped);
    }

    fn pop_mssql_block_until(&mut self, target: ActiveBlock) {
        let depth = &mut self.routine_block_depth;
        self.mssql_try_catch
            .pop_until(&mut self.blocks, target, |popped| {
                if matches!(
                    popped,
                    ActiveBlock::Catch | ActiveBlock::MssqlCtrlBegin { .. }
                ) {
                    *depth = depth.saturating_sub(1);
                }
            });
        let stale = self.mssql_ctrl.pop_frames_above_blocks(self.blocks.len());
        self.routine_block_depth = self.routine_block_depth.saturating_sub(stale);
    }

    fn handle_routine_branch_keyword(
        &mut self,
        code: &[&TokenWithSpan],
        idx: usize,
        upper: &str,
    ) -> bool {
        match upper {
            "BEGIN" => self.blocks.push(ActiveBlock::Begin {
                has_exception: false,
            }),
            "IF" => self.handle_routine_if(code, idx),
            "ELSIF" | "ELSEIF" => {
                let d = self.depth().saturating_sub(1);
                self.add_decision(d);
            }
            "EXCEPTION" => self.handle_routine_exception(),
            "HANDLER" => self.add_decision(self.depth()),
            _ => return false,
        }
        true
    }

    fn handle_routine_loop_keyword(&mut self, code: &[&TokenWithSpan], idx: usize, upper: &str) {
        match upper {
            "WHILE" => self.enter_loop_block(true),
            "FOR" if is_routine_for_loop(code, idx, self.paren_subquery_stack.len()) => {
                self.enter_loop_block(true);
            }
            "REPEAT" if !code.get(idx + 1).is_some_and(|t| t.token == Token::LParen) => {
                self.enter_loop_block(false);
            }
            "LOOP" => self.handle_routine_loop(),
            _ => {}
        }
    }

    fn handle_routine_if(&mut self, code: &[&TokenWithSpan], idx: usize) {
        if is_ddl_if_guard(code, idx) || is_scalar_if_call(code, idx) {
            return;
        }
        self.add_decision(self.depth());
        self.blocks.push(ActiveBlock::If);
        self.routine_block_depth += 1;
    }

    fn enter_loop_block(&mut self, expects_loop: bool) {
        self.add_decision(self.depth());
        self.blocks.push(ActiveBlock::Loop);
        self.routine_block_depth += 1;
        self.expect_loop_keyword = expects_loop;
    }

    fn handle_routine_loop(&mut self) {
        if self.expect_loop_keyword {
            self.expect_loop_keyword = false;
        } else {
            self.enter_loop_block(false);
        }
    }

    fn handle_routine_exception(&mut self) {
        self.add_decision(self.depth());
        if let Some(ActiveBlock::Begin { has_exception }) = self
            .blocks
            .iter_mut()
            .rev()
            .find(|b| matches!(b, ActiveBlock::Begin { .. }))
            && !*has_exception
        {
            *has_exception = true;
            self.routine_block_depth += 1;
        }
    }

    fn handle_routine_end(&mut self, code: &[&TokenWithSpan], idx: usize) -> usize {
        if let Some(next) = code.get(idx + 1) {
            if is_unquoted_kw(next, "IF") {
                self.pop_routine_block(ActiveBlock::If);
                return idx + 2;
            }
            if is_unquoted_kw(next, "LOOP")
                || is_unquoted_kw(next, "WHILE")
                || is_unquoted_kw(next, "REPEAT")
            {
                self.pop_routine_block(ActiveBlock::Loop);
                return idx + 2;
            }
            if is_unquoted_kw(next, "CASE") {
                self.pop_case_block();
                return idx + 2;
            }
        }
        match self.blocks.pop() {
            Some(ActiveBlock::Begin {
                has_exception: true,
            }) => {
                self.routine_block_depth = self.routine_block_depth.saturating_sub(1);
            }
            Some(ActiveBlock::If | ActiveBlock::Loop) => {
                self.routine_block_depth = self.routine_block_depth.saturating_sub(1);
            }
            _ => {}
        }
        idx + 1
    }

    fn pop_routine_block(&mut self, target: ActiveBlock) {
        if let Some(pos) = self.blocks.iter().rposition(|&b| b == target) {
            self.blocks.remove(pos);
            self.routine_block_depth = self.routine_block_depth.saturating_sub(1);
        }
    }

    fn pop_case_block(&mut self) {
        if let Some(pos) = self.blocks.iter().rposition(|&b| b == ActiveBlock::Case) {
            self.blocks.remove(pos);
        }
    }
}

pub(super) fn is_ddl_if_guard(code: &[&TokenWithSpan], idx: usize) -> bool {
    let next_exists = code
        .get(idx + 1)
        .is_some_and(|t| is_unquoted_kw(t, "EXISTS"))
        && !code.get(idx + 2).is_some_and(|t| t.token == Token::LParen);
    let next_not_exists = code.get(idx + 1).is_some_and(|t| is_unquoted_kw(t, "NOT"))
        && code
            .get(idx + 2)
            .is_some_and(|t| is_unquoted_kw(t, "EXISTS"))
        && !code.get(idx + 3).is_some_and(|t| t.token == Token::LParen);
    next_exists || next_not_exists
}

fn is_scalar_if_call(code: &[&TokenWithSpan], idx: usize) -> bool {
    if !code.get(idx + 1).is_some_and(|t| t.token == Token::LParen) {
        return false;
    }
    let Some(close) = find_matching_rparen(code, idx + 1) else {
        return false;
    };
    !code
        .get(close + 1)
        .is_some_and(|t| is_unquoted_kw(t, "THEN"))
}

pub(crate) fn find_matching_rparen(code: &[&TokenWithSpan], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (idx, tok) in code.iter().enumerate().skip(open) {
        match tok.token {
            Token::LParen => depth += 1,
            Token::RParen => {
                depth -= 1;
                if depth == 0 {
                    return Some(idx);
                }
            }
            _ => {}
        }
    }
    None
}

fn is_routine_for_loop(code: &[&TokenWithSpan], idx: usize, paren_depth: usize) -> bool {
    if paren_depth > 0 || is_non_loop_for_prefix(code, idx) {
        return false;
    }
    code.get(idx + 1)
        .copied()
        .is_some_and(|next| !is_non_loop_for_target(next))
}

fn is_non_loop_for_prefix(code: &[&TokenWithSpan], idx: usize) -> bool {
    idx > 0 && (is_unquoted_kw(code[idx - 1], "HANDLER") || is_unquoted_kw(code[idx - 1], "CURSOR"))
}

fn is_non_loop_for_target(tok: &TokenWithSpan) -> bool {
    let Some(word) = unquoted_word(tok) else {
        return false;
    };
    matches!(
        word.to_ascii_uppercase().as_str(),
        "EACH" | "UPDATE" | "SHARE" | "NO" | "KEY" | "SELECT" | "EXECUTE" | "VALUES" | "WITH"
    )
}

fn classify_query_decision_keyword(
    code: &[&TokenWithSpan],
    idx: usize,
    upper: &str,
    dialect: SqlDialect,
    in_mssql_option: bool,
) -> Option<bool> {
    match upper {
        "OR" => Some(!is_non_condition_or(code, idx, dialect)),
        "JOIN" => Some(
            !in_mssql_option
                && !(dialect == SqlDialect::Mssql && mssql::is_mssql_alter_ag_join(code, idx)),
        ),
        "UNION" => Some(!in_mssql_option),
        "STRAIGHT_JOIN" | "INTERSECT" => Some(true),
        "EXCEPT" => Some(!is_wildcard_except(code, idx)),
        _ => None,
    }
}

fn is_non_condition_or(code: &[&TokenWithSpan], idx: usize, dialect: SqlDialect) -> bool {
    if idx == 0 {
        return false;
    }
    let prev = code[idx - 1];
    let Some(next) = code.get(idx + 1) else {
        return false;
    };
    if is_unquoted_kw(prev, "CREATE")
        && (is_unquoted_kw(next, "REPLACE")
            || (dialect == SqlDialect::Mssql && is_unquoted_kw(next, "ALTER")))
    {
        return true;
    }
    let is_dml = is_unquoted_kw(prev, "INSERT") || is_unquoted_kw(prev, "UPDATE");
    is_dml && is_conflict_action(next)
}

fn is_conflict_action(tok: &TokenWithSpan) -> bool {
    let Some(word) = unquoted_word(tok) else {
        return false;
    };
    matches!(
        word.to_ascii_uppercase().as_str(),
        "REPLACE" | "IGNORE" | "ABORT" | "FAIL" | "ROLLBACK"
    )
}

fn is_transaction_chain_and(code: &[&TokenWithSpan], idx: usize) -> bool {
    if idx == 0 {
        return false;
    }
    let prev = code[idx - 1];
    if !(is_unquoted_kw(prev, "COMMIT") || is_unquoted_kw(prev, "ROLLBACK")) {
        return false;
    }
    let direct_chain = code
        .get(idx + 1)
        .is_some_and(|t| is_unquoted_kw(t, "CHAIN"));
    let no_chain = code.get(idx + 1).is_some_and(|t| is_unquoted_kw(t, "NO"))
        && code
            .get(idx + 2)
            .is_some_and(|t| is_unquoted_kw(t, "CHAIN"));
    direct_chain || no_chain
}

fn is_wildcard_except(code: &[&TokenWithSpan], idx: usize) -> bool {
    idx > 0 && code[idx - 1].token == Token::Mul
}

fn next_code_idx(tokens: &[TokenWithSpan], mut pos: usize) -> Option<usize> {
    while pos < tokens.len() {
        if !matches!(tokens[pos].token, Token::Whitespace(_) | Token::EOF) {
            return Some(pos);
        }
        pos += 1;
    }
    None
}

fn unquoted_word(tok: &TokenWithSpan) -> Option<&str> {
    match &tok.token {
        Token::Word(w) if w.quote_style.is_none() => Some(w.value.as_str()),
        _ => None,
    }
}

pub(crate) fn is_unquoted_kw(tok: &TokenWithSpan, expected: &str) -> bool {
    unquoted_word(tok).is_some_and(|w| w.eq_ignore_ascii_case(expected))
}

fn insert_source(code: &[&TokenWithSpan], mut i: usize) -> Option<usize> {
    let kw = |i: usize, word| code.get(i).is_some_and(|t| is_unquoted_kw(t, word));
    if kw(i, "INTO") {
        i += 1;
    }
    while matches!(code.get(i)?.token, Token::Word(_) | Token::Period) && !kw(i, "SELECT") {
        if kw(i, "INSERT") || kw(i, "UNION") {
            return None;
        }
        i += 1;
    }
    if matches!(code.get(i)?.token, Token::LParen) {
        i = find_matching_rparen(code, i)? + 1;
    }
    Some(i)
}

fn literal_end(code: &[&TokenWithSpan], mut i: usize) -> Option<usize> {
    let start = i;
    while matches!(code.get(i)?.token, Token::LParen) {
        i += 1;
    }
    let parens = i - start;
    if matches!(code.get(i)?.token, Token::Minus | Token::Plus) {
        i += 1;
    }
    if !matches!(
        code.get(i)?.token,
        Token::Number(..)
            | Token::SingleQuotedString(_)
            | Token::NationalStringLiteral(_)
            | Token::HexStringLiteral(_)
    ) && !is_unquoted_kw(code[i], "NULL")
    {
        return None;
    }
    i += 1;
    for _ in 0..parens {
        if !matches!(code.get(i)?.token, Token::RParen) {
            return None;
        }
        i += 1;
    }
    Some(i)
}

fn literal_row_end(code: &[&TokenWithSpan], mut i: usize, dialect: SqlDialect) -> Option<usize> {
    if !is_unquoted_kw(code.get(i)?, "SELECT") {
        return None;
    }
    loop {
        i = literal_end(code, i + 1)?;
        i = projection_alias_end(code, i, dialect)?;
        if !matches!(code.get(i).map(|t| &t.token), Some(Token::Comma)) {
            return Some(i);
        }
    }
}

const STATEMENT_KEYWORDS_RESERVED_FOR_ALIAS: [Keyword; 23] = [
    Keyword::IF,
    Keyword::ELSE,
    Keyword::DECLARE,
    Keyword::EXEC,
    Keyword::EXECUTE,
    Keyword::INSERT,
    Keyword::UPDATE,
    Keyword::DELETE,
    Keyword::DROP,
    Keyword::CREATE,
    Keyword::ALTER,
    Keyword::TRUNCATE,
    Keyword::PRINT,
    Keyword::WHILE,
    Keyword::RETURN,
    Keyword::THROW,
    Keyword::RAISERROR,
    Keyword::MERGE,
    Keyword::FOR,
    Keyword::OPTION,
    Keyword::WINDOW,
    Keyword::QUALIFY,
    Keyword::ON,
];

fn can_alias_projection(word: &Word) -> bool {
    word.quote_style.is_some()
        || !(RESERVED_FOR_COLUMN_ALIAS.contains(&word.keyword)
            || STATEMENT_KEYWORDS_RESERVED_FOR_ALIAS.contains(&word.keyword))
}

fn projection_alias_end(code: &[&TokenWithSpan], i: usize, dialect: SqlDialect) -> Option<usize> {
    let Some(token) = code.get(i) else {
        return Some(i);
    };
    if is_unquoted_kw(token, "AS") {
        return match &code.get(i + 1)?.token {
            Token::Word(alias) if can_alias_projection(alias) => Some(i + 2),
            Token::SingleQuotedString(_) | Token::DoubleQuotedString(_) => Some(i + 2),
            _ => None,
        };
    }
    let is_bare_alias = match &token.token {
        Token::Word(alias) => can_alias_projection(alias) && !seed_boundary(code, i, dialect),
        _ => false,
    };
    Some(if is_bare_alias { i + 1 } else { i })
}

fn literal_seed_end(code: &[&TokenWithSpan], start: usize, dialect: SqlDialect) -> Option<usize> {
    let kw = |i: usize, word| code.get(i).is_some_and(|t| is_unquoted_kw(t, word));
    let mut i = literal_row_end(code, insert_source(code, start)?, dialect)?;
    let first_end = i;
    while kw(i, "UNION") && kw(i + 1, "ALL") {
        i = literal_row_end(code, i + 2, dialect)?;
    }
    if i == first_end {
        return None;
    }
    seed_boundary(code, i, dialect).then_some(i)
}

fn seed_boundary(code: &[&TokenWithSpan], i: usize, dialect: SqlDialect) -> bool {
    let Some(next) = code.get(i) else {
        return true;
    };
    is_unquoted_kw(next, "END")
        || matches!(next.token, Token::SemiColon)
        || (dialect == SqlDialect::Mssql && is_unquoted_kw(next, "ELSE"))
        || (dialect == SqlDialect::Mssql
            && unquoted_word(next).is_some_and(|word| {
                mssql::is_mssql_stmt_starter(code, i, &word.to_ascii_uppercase())
            }))
}
