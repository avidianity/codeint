use sqlparser::tokenizer::{Token, TokenWithSpan};

use super::{find_matching_rparen, is_ddl_if_guard, is_unquoted_kw, unquoted_word};

#[derive(Clone, Copy, PartialEq, Eq)]
enum MssqlBlock {
    Begin,
    Try,
    Catch,
    Case,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StmtClauseExpect {
    None,
    CteMainDml,
    UpdateSet,
    InsertSource,
    AlterTable,
    AlterDatabase,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CtrlPhase {
    None,
    InCondition { start: usize },
    AfterElse,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum MssqlCtrlTarget {
    BlockBegin(usize),
    SingleEnd(usize),
}

struct MssqlSplitState {
    paren_depth: usize,
    blocks: Vec<MssqlBlock>,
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
            stmt_expect: StmtClauseExpect::None,
            ctrl_phase: CtrlPhase::None,
            pending_else: 0,
            just_ended_try: false,
            stmt_start: 0,
        }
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
        state.blocks.push(MssqlBlock::Case);
        return ci + 1;
    }
    if is_unquoted_kw(tok, "BEGIN") {
        return handle_begin_inside_block(code, ci, &mut state.blocks);
    }
    if is_unquoted_kw(tok, "END") {
        return handle_end_inside_block(code, ci, state);
    }
    ci + 1
}

fn handle_begin_inside_block(
    code: &[&TokenWithSpan],
    ci: usize,
    blocks: &mut Vec<MssqlBlock>,
) -> usize {
    if is_next_kw(code, ci, "TRY") {
        blocks.push(MssqlBlock::Try);
        return ci + 2;
    }
    if is_next_kw(code, ci, "CATCH") {
        blocks.push(MssqlBlock::Catch);
        return ci + 2;
    }
    if !is_mssql_non_block_begin(code, ci) {
        blocks.push(MssqlBlock::Begin);
    }
    ci + 1
}

fn handle_end_inside_block(
    code: &[&TokenWithSpan],
    ci: usize,
    state: &mut MssqlSplitState,
) -> usize {
    if is_next_kw(code, ci, "TRY") {
        pop_matching_block(&mut state.blocks, MssqlBlock::Try);
        if state.blocks.is_empty() {
            state.just_ended_try = true;
        }
        return ci + 2;
    }
    if is_next_kw(code, ci, "CATCH") {
        pop_matching_block(&mut state.blocks, MssqlBlock::Catch);
        return ci + 2;
    }
    state.blocks.pop();
    ci + 1
}

fn pop_matching_block(blocks: &mut Vec<MssqlBlock>, target: MssqlBlock) {
    if let Some(pos) = blocks.iter().rposition(|&b| b == target) {
        blocks.truncate(pos);
    }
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
        state.blocks.push(MssqlBlock::Case);
    }
    state.ctrl_phase = CtrlPhase::None;
    state.stmt_expect = initial_stmt_expect(code, ci);
    ci + 1
}

fn enter_top_level_begin(code: &[&TokenWithSpan], ci: usize, state: &mut MssqlSplitState) -> usize {
    state.ctrl_phase = CtrlPhase::None;
    state.stmt_expect = StmtClauseExpect::None;
    if is_next_kw(code, ci, "TRY") {
        state.blocks.push(MssqlBlock::Try);
        return ci + 2;
    }
    if is_next_kw(code, ci, "CATCH") {
        state.blocks.push(MssqlBlock::Catch);
        return ci + 2;
    }
    if !is_mssql_non_block_begin(code, ci) {
        state.blocks.push(MssqlBlock::Begin);
    }
    ci + 1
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
        state.blocks.push(MssqlBlock::Catch);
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
        state.blocks.push(MssqlBlock::Case);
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
        state.blocks.push(MssqlBlock::Case);
        return ci + 1;
    }
    if ci > cond_start && is_mssql_body_start(code, ci) {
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
    if state.pending_else > 0 && next_non_semi_is_else(code, ci + 1) {
        return ci + 1;
    }
    ranges.push((state.stmt_start, ci));
    state.reset_for_next(ci + 1);
    ci + 1
}

fn next_non_semi_is_else(code: &[&TokenWithSpan], mut ci: usize) -> bool {
    while ci < code.len() && code[ci].token == Token::SemiColon {
        ci += 1;
    }
    code.get(ci).is_some_and(|tok| is_unquoted_kw(tok, "ELSE"))
}

fn initial_stmt_expect(code: &[&TokenWithSpan], ci: usize) -> StmtClauseExpect {
    let Some(word) = unquoted_word(code[ci]) else {
        return StmtClauseExpect::None;
    };
    match word.to_ascii_uppercase().as_str() {
        "WITH" if is_cte_with_start(code, ci) => StmtClauseExpect::CteMainDml,
        "UPDATE" if !is_next_kw(code, ci, "STATISTICS") => StmtClauseExpect::UpdateSet,
        "INSERT" => StmtClauseExpect::InsertSource,
        "ALTER" => alter_clause_expect(code, ci),
        _ => StmtClauseExpect::None,
    }
}

fn alter_clause_expect(code: &[&TokenWithSpan], ci: usize) -> StmtClauseExpect {
    let Some(next) = code.get(ci + 1).copied().and_then(unquoted_word) else {
        return StmtClauseExpect::None;
    };
    match next.to_ascii_uppercase().as_str() {
        "TABLE" | "ROLE" => StmtClauseExpect::AlterTable,
        "DATABASE" | "INDEX" | "AVAILABILITY" | "WORKLOAD" | "RESOURCE" => {
            StmtClauseExpect::AlterDatabase
        }
        _ => StmtClauseExpect::None,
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
        _ => false,
    }
}

fn should_split_before(code: &[&TokenWithSpan], ci: usize, stmt_expect: StmtClauseExpect) -> bool {
    if ci == 0 || is_continuation_prev(code[ci - 1]) {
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
    if upper == "SELECT" && is_set_op_all_prev(code, ci) {
        return true;
    }
    if upper == "SET" && is_unquoted_kw(code[ci - 1], "UPDATE") {
        return true;
    }
    if upper == "FETCH"
        && (is_unquoted_kw(code[ci - 1], "ROW") || is_unquoted_kw(code[ci - 1], "ROWS"))
    {
        return true;
    }
    if is_alter_internal_keyword(code, ci, upper, stmt_expect) {
        return true;
    }
    upper == "WITH" && !is_cte_with_start(code, ci)
}

fn is_set_op_all_prev(code: &[&TokenWithSpan], ci: usize) -> bool {
    ci >= 2
        && is_unquoted_kw(code[ci - 1], "ALL")
        && (is_unquoted_kw(code[ci - 2], "UNION")
            || is_unquoted_kw(code[ci - 2], "INTERSECT")
            || is_unquoted_kw(code[ci - 2], "EXCEPT"))
}

fn is_alter_internal_keyword(
    code: &[&TokenWithSpan],
    ci: usize,
    upper: &str,
    stmt_expect: StmtClauseExpect,
) -> bool {
    match stmt_expect {
        StmtClauseExpect::AlterTable => is_alter_table_internal_keyword(code, ci, upper),
        StmtClauseExpect::AlterDatabase => upper == "SET" && !next_is_variable(code, ci),
        _ => false,
    }
}

fn is_alter_table_internal_keyword(code: &[&TokenWithSpan], ci: usize, upper: &str) -> bool {
    match upper {
        "DROP" => is_alter_drop_target(code, ci),
        "ALTER" => is_next_kw(code, ci, "COLUMN"),
        "DELETE" | "UPDATE" => is_unquoted_kw(code[ci - 1], "ON"),
        "SET" => {
            is_unquoted_kw(code[ci - 1], "DELETE")
                || code.get(ci + 1).is_some_and(|t| t.token == Token::LParen)
        }
        _ => false,
    }
}

fn is_alter_drop_target(code: &[&TokenWithSpan], ci: usize) -> bool {
    let Some(next) = code.get(ci + 1).copied().and_then(unquoted_word) else {
        return false;
    };
    matches!(
        next.to_ascii_uppercase().as_str(),
        "COLUMN" | "CONSTRAINT" | "MEMBER" | "DEFAULT"
    )
}

fn next_is_variable(code: &[&TokenWithSpan], ci: usize) -> bool {
    code.get(ci + 1)
        .copied()
        .and_then(unquoted_word)
        .is_some_and(|word| word.starts_with('@'))
}

fn is_mssql_stmt_starter(code: &[&TokenWithSpan], ci: usize, upper: &str) -> bool {
    match upper {
        "SELECT" | "INSERT" | "UPDATE" | "DELETE" | "MERGE" | "CREATE" | "ALTER" | "DROP"
        | "TRUNCATE" | "GRANT" | "REVOKE" | "DENY" | "SET" | "DECLARE" | "USE" | "PRINT"
        | "EXEC" | "EXECUTE" | "WHILE" | "BEGIN" | "COMMIT" | "ROLLBACK" | "RETURN" | "THROW"
        | "RAISERROR" | "WAITFOR" | "BREAK" | "CONTINUE" | "GOTO" | "OPEN" | "CLOSE"
        | "DEALLOCATE" | "FETCH" | "DBCC" | "BACKUP" | "RESTORE" | "CHECKPOINT" => true,
        "IF" => !is_ddl_if_guard(code, ci),
        "WITH" => is_cte_with_start(code, ci),
        "SAVE" => is_next_kw(code, ci, "TRAN") || is_next_kw(code, ci, "TRANSACTION"),
        "BULK" => is_next_kw(code, ci, "INSERT"),
        _ => false,
    }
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

pub(super) fn mssql_ctrl_body_target(code: &[&TokenWithSpan], idx: usize) -> MssqlCtrlTarget {
    let Some(body_start) = find_ctrl_body_start(code, idx) else {
        return MssqlCtrlTarget::SingleEnd(code.len());
    };
    if is_unquoted_kw(code[body_start], "BEGIN")
        && !is_mssql_non_block_begin(code, body_start)
        && !is_next_kw(code, body_start, "TRY")
        && !is_next_kw(code, body_start, "CATCH")
    {
        return MssqlCtrlTarget::BlockBegin(body_start);
    }
    MssqlCtrlTarget::SingleEnd(find_single_body_end(code, body_start))
}

fn find_ctrl_body_start(code: &[&TokenWithSpan], ctrl_idx: usize) -> Option<usize> {
    let mut paren_depth = 0usize;
    let mut case_depth = 0usize;
    for ci in (ctrl_idx + 1)..code.len() {
        match code[ci].token {
            Token::LParen => paren_depth += 1,
            Token::RParen => paren_depth = paren_depth.saturating_sub(1),
            Token::SemiColon if paren_depth == 0 && case_depth == 0 => return None,
            _ if paren_depth == 0 => {
                if let Some(found) = check_ctrl_body_token(code, ctrl_idx, ci, &mut case_depth) {
                    return found;
                }
            }
            _ => {}
        }
    }
    None
}

fn check_ctrl_body_token(
    code: &[&TokenWithSpan],
    ctrl_idx: usize,
    ci: usize,
    case_depth: &mut usize,
) -> Option<Option<usize>> {
    if is_unquoted_kw(code[ci], "CASE") {
        *case_depth += 1;
        return None;
    }
    if is_unquoted_kw(code[ci], "END") {
        if *case_depth == 0 {
            return Some(None);
        }
        *case_depth -= 1;
        return None;
    }
    if *case_depth == 0 && ci > ctrl_idx + 1 && is_mssql_body_start(code, ci) {
        return Some(Some(ci));
    }
    None
}

fn find_single_body_end(code: &[&TokenWithSpan], body_start: usize) -> usize {
    let mut state = MssqlSplitState::new();
    state.stmt_start = body_start;
    let mut ranges = Vec::new();
    let mut ci = body_start;

    while ci < code.len() {
        if state.paren_depth == 0 && state.blocks.is_empty() && ci > body_start {
            if is_unquoted_kw(code[ci], "END") {
                return ci;
            }
            if is_unquoted_kw(code[ci], "ELSE") && state.pending_else == 0 {
                return ci;
            }
        }
        ci = step_mssql_split(code, ci, &mut state, &mut ranges);
        if let Some(&(_, end)) = ranges.first() {
            return end;
        }
    }
    code.len()
}

fn is_next_kw(code: &[&TokenWithSpan], ci: usize, expected: &str) -> bool {
    code.get(ci + 1)
        .is_some_and(|tok| is_unquoted_kw(tok, expected))
}
