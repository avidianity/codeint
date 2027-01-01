#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use codeint_model::language::FlaggedLine;
use codeint_model::scan::{finalize_flagged, flag_range};

use crate::RuleEntry;
use crate::functions::{StmtState, build_matching_delims, is_ternary_question, skip_newlines};
use crate::lexer::{PsToken, PsTokenKind};

pub const POWERSHELL_FLAGGED_RULE_CATALOG: &[RuleEntry] = &[
    RuleEntry {
        key: "else-after-return",
        description: "else block following an if/elseif branch that exits unconditionally via return, throw, or exit",
    },
    RuleEntry {
        key: "if-else-returns-boolean",
        description: "if/else statement that only returns opposite $true and $false literals",
    },
    RuleEntry {
        key: "ternary-yields-boolean",
        description: "ternary expression that yields opposite $true and $false literals",
    },
    RuleEntry {
        key: "redundant-boolean-comparison",
        description: "explicit -eq or -ne comparison against $true or $false",
    },
    RuleEntry {
        key: "useless-get-content",
        description: "Get-Content of a single file piped directly to Select-String",
    },
    RuleEntry {
        key: "catch-only-rethrows",
        description: "catch block whose sole action is rethrowing the caught exception",
    },
];

pub const POWERSHELL_FLAGGED_RULES: &[&str] = &[
    "else-after-return",
    "if-else-returns-boolean",
    "ternary-yields-boolean",
    "redundant-boolean-comparison",
    "useless-get-content",
    "catch-only-rethrows",
];

pub fn flagged_line_rules() -> impl Iterator<Item = &'static str> {
    POWERSHELL_FLAGGED_RULES.iter().copied()
}

pub(crate) fn evaluate(tokens: &[PsToken], code_lines: &BTreeSet<u32>) -> Vec<FlaggedLine> {
    let mut out = BTreeSet::new();
    evaluate_stream(tokens, code_lines, &mut out);
    finalize_flagged(out)
}

fn evaluate_stream(
    tokens: &[PsToken],
    code_lines: &BTreeSet<u32>,
    out: &mut BTreeSet<(u32, &'static str)>,
) {
    let match_close = build_matching_delims(tokens);
    let mut stmt_state = StmtState::new();
    for (idx, tok) in tokens.iter().enumerate() {
        if stmt_state.at_stmt_start && tok.kind == PsTokenKind::Word && !tok.has_escape {
            if tok.is_word_ci("if") {
                check_if_chain(tokens, &match_close, idx, code_lines, out);
            } else if tok.is_word_ci("catch") {
                check_catch_rethrow(tokens, &match_close, idx, code_lines, out);
            } else if !stmt_state.after_pipe && is_get_content_cmd(tok) {
                check_useless_get_content(tokens, idx, code_lines, out);
            }
        }
        if tok.is_op("?")
            && is_ternary_question(
                tokens,
                &match_close,
                idx,
                tokens.len(),
                stmt_state.at_stmt_start,
            )
        {
            check_ternary_bool(tokens, idx, code_lines, out);
        }
        if is_equality_dash_op(tok) {
            check_redundant_bool_cmp(tokens, idx, code_lines, out);
        }
        for sub in &tok.sub_tokens {
            evaluate_stream(sub, code_lines, out);
        }
        stmt_state.advance(tokens, idx);
    }
}

fn check_if_chain(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    if_idx: usize,
    code_lines: &BTreeSet<u32>,
    out: &mut BTreeSet<(u32, &'static str)>,
) {
    let Some((first_open, first_close)) = parse_cond_block(tokens, match_close, if_idx) else {
        return;
    };
    let in_expr = is_expression_if(tokens, if_idx);
    let mut branches = vec![(first_open, first_close)];
    let mut cursor = skip_newlines(tokens, first_close + 1, tokens.len());

    while cursor < tokens.len() && tokens[cursor].is_word_ci("elseif") {
        let Some((open, close)) = parse_cond_block(tokens, match_close, cursor) else {
            return;
        };
        branches.push((open, close));
        cursor = skip_newlines(tokens, close + 1, tokens.len());
    }

    if cursor < tokens.len() && tokens[cursor].is_word_ci("else") {
        let else_idx = cursor;
        let else_open = skip_newlines(tokens, else_idx + 1, tokens.len());
        if else_open >= tokens.len() || !tokens[else_open].is_op("{") {
            return;
        }
        let Some(else_close) = match_close[else_open] else {
            return;
        };
        let else_slice = &tokens[else_open + 1..else_close];
        if branches.len() == 1 {
            let then_slice = &tokens[first_open + 1..first_close];
            if let (Some(a), Some(b)) = (
                single_bool_return(then_slice),
                single_bool_return(else_slice),
            ) && a != b
            {
                flag_range(
                    tokens[if_idx].line,
                    tokens[else_close].end_line,
                    "if-else-returns-boolean",
                    code_lines,
                    out,
                );
                return;
            }
        }
        if !in_expr
            && branches.iter().all(|&(open, close)| {
                ends_with_unconditional_exit(tokens, match_close, open + 1, close)
            })
        {
            flag_range(
                tokens[else_idx].line,
                tokens[else_close].end_line,
                "else-after-return",
                code_lines,
                out,
            );
        }
        return;
    }

    if branches.len() == 1
        && !in_expr
        && let Some(then_bool) = single_bool_return(&tokens[first_open + 1..first_close])
        && let Some((next_bool, end_idx)) = match_following_bool_return(tokens, first_close + 1)
        && then_bool != next_bool
    {
        flag_range(
            tokens[if_idx].line,
            tokens[end_idx].end_line,
            "if-else-returns-boolean",
            code_lines,
            out,
        );
    }
}

fn parse_cond_block(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    kw_idx: usize,
) -> Option<(usize, usize)> {
    let paren_open = skip_newlines(tokens, kw_idx + 1, tokens.len());
    if paren_open >= tokens.len() || !tokens[paren_open].is_op("(") {
        return None;
    }
    let paren_close = match_close[paren_open]?;
    let brace_open = skip_newlines(tokens, paren_close + 1, tokens.len());
    if brace_open >= tokens.len() || !tokens[brace_open].is_op("{") {
        return None;
    }
    let brace_close = match_close[brace_open]?;
    Some((brace_open, brace_close))
}

fn is_expression_if(tokens: &[PsToken], if_idx: usize) -> bool {
    let Some(prev_idx) = prev_non_newline(tokens, if_idx) else {
        return false;
    };
    let prev = &tokens[prev_idx];
    prev.is_word_ci("return")
        || (prev.kind == PsTokenKind::Operator
            && matches!(
                prev.text.as_str(),
                "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "??=" | "(" | "$(" | "@(" | ","
            ))
}

fn single_bool_return(slice: &[PsToken]) -> Option<bool> {
    let significant: Vec<&PsToken> = slice
        .iter()
        .filter(|tok| !tok.is_newline() && !tok.is_op(";"))
        .collect();
    if significant.len() == 2 && significant[0].is_word_ci("return") {
        return bool_literal(significant[1]);
    }
    None
}

fn match_following_bool_return(tokens: &[PsToken], start: usize) -> Option<(bool, usize)> {
    let mut pos = start;
    while pos < tokens.len() && (tokens[pos].is_newline() || tokens[pos].is_op(";")) {
        pos += 1;
    }
    if pos + 1 >= tokens.len() || !tokens[pos].is_word_ci("return") {
        return None;
    }
    let value = bool_literal(&tokens[pos + 1])?;
    let after = pos + 2;
    let terminated = tokens
        .get(after)
        .is_none_or(|tok| tok.is_newline() || tok.is_op(";") || tok.is_op("}"));
    terminated.then_some((value, pos + 1))
}

fn ends_with_unconditional_exit(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    end: usize,
) -> bool {
    let mut last_stmt_start: Option<usize> = None;
    let mut stmt_conditional = false;
    let mut at_start = true;
    let mut idx = start;
    while idx < end {
        let tok = &tokens[idx];
        if tok.is_newline() || tok.is_op(";") {
            at_start = true;
            idx += 1;
            continue;
        }
        if at_start {
            last_stmt_start = Some(idx);
            stmt_conditional = false;
            at_start = false;
        } else if tok.is_op("&&") || tok.is_op("||") || tok.is_op("|") {
            stmt_conditional = true;
        }
        if let Some(close) = match_close[idx]
            && close < end
        {
            idx = close + 1;
            continue;
        }
        idx += 1;
    }
    let Some(stmt_idx) = last_stmt_start else {
        return false;
    };
    !stmt_conditional && is_exit_keyword(&tokens[stmt_idx])
}

fn is_exit_keyword(tok: &PsToken) -> bool {
    tok.is_word_ci("return") || tok.is_word_ci("throw") || tok.is_word_ci("exit")
}

fn check_ternary_bool(
    tokens: &[PsToken],
    q_idx: usize,
    code_lines: &BTreeSet<u32>,
    out: &mut BTreeSet<(u32, &'static str)>,
) {
    let lhs = skip_newlines(tokens, q_idx + 1, tokens.len());
    let Some(lhs_bool) = tokens.get(lhs).and_then(bool_literal) else {
        return;
    };
    let colon = skip_newlines(tokens, lhs + 1, tokens.len());
    if !tokens.get(colon).is_some_and(|t| t.is_op(":")) {
        return;
    }
    let rhs = skip_newlines(tokens, colon + 1, tokens.len());
    let Some(rhs_bool) = tokens.get(rhs).and_then(bool_literal) else {
        return;
    };
    if lhs_bool == rhs_bool {
        return;
    }
    let terminated = tokens.get(rhs + 1).is_none_or(|after| {
        after.is_newline()
            || after.is_dash_ci("-and")
            || after.is_dash_ci("-or")
            || after.is_dash_ci("-xor")
            || (after.kind == PsTokenKind::Operator
                && matches!(
                    after.text.as_str(),
                    ";" | ")" | "}" | "]" | "," | "|" | "&&" | "||"
                ))
    });
    if terminated {
        flag_range(
            tokens[q_idx].line,
            tokens[rhs].end_line,
            "ternary-yields-boolean",
            code_lines,
            out,
        );
    }
}

fn check_redundant_bool_cmp(
    tokens: &[PsToken],
    op_idx: usize,
    code_lines: &BTreeSet<u32>,
    out: &mut BTreeSet<(u32, &'static str)>,
) {
    let Some(lhs_idx) = prev_non_newline(tokens, op_idx) else {
        return;
    };
    let rhs_idx = skip_newlines(tokens, op_idx + 1, tokens.len());
    if rhs_idx >= tokens.len() {
        return;
    }
    let lhs = &tokens[lhs_idx];
    let rhs = &tokens[rhs_idx];
    let rhs_is_bool = bool_literal(rhs).is_some();
    let lhs_is_bool = bool_literal(lhs).is_some();
    let is_redundant = (rhs_is_bool && is_non_bool_expr_end(tokens, lhs_idx))
        || (lhs_is_bool && is_expr_start_context(tokens, lhs_idx) && is_non_bool_expr_start(rhs));
    if is_redundant {
        flag_range(
            lhs.line,
            rhs.end_line,
            "redundant-boolean-comparison",
            code_lines,
            out,
        );
    }
}

fn is_non_bool_expr_end(tokens: &[PsToken], idx: usize) -> bool {
    let tok = &tokens[idx];
    match tok.kind {
        PsTokenKind::Variable => bool_literal(tok).is_none() && !is_null_var(tok),
        PsTokenKind::Operator => matches!(tok.text.as_str(), ")" | "]"),
        PsTokenKind::Word => idx > 0 && tokens[idx - 1].is_op("."),
        _ => false,
    }
}

fn is_expr_start_context(tokens: &[PsToken], idx: usize) -> bool {
    let Some(before_idx) = prev_non_newline(tokens, idx) else {
        return true;
    };
    let before = &tokens[before_idx];
    before.kind == PsTokenKind::Operator
        || before.kind == PsTokenKind::DashWord
        || before.is_word_ci("return")
}

fn is_non_bool_expr_start(tok: &PsToken) -> bool {
    match tok.kind {
        PsTokenKind::Variable => bool_literal(tok).is_none() && !is_null_var(tok),
        PsTokenKind::Operator => matches!(tok.text.as_str(), "(" | "$(" | "!"),
        _ => false,
    }
}

fn check_useless_get_content(
    tokens: &[PsToken],
    cmd_idx: usize,
    code_lines: &BTreeSet<u32>,
    out: &mut BTreeSet<(u32, &'static str)>,
) {
    let mut pos = cmd_idx + 1;
    let mut file_arg: Option<&PsToken> = None;
    let mut arg_count = 0usize;
    let mut expecting_path_value = false;
    while pos < tokens.len() {
        let tok = &tokens[pos];
        if tok.is_op("|") {
            let next_cmd = skip_newlines(tokens, pos + 1, tokens.len());
            if arg_count == 1
                && !expecting_path_value
                && let Some(arg) = file_arg
                && tokens.get(next_cmd).is_some_and(is_select_string_cmd)
                && is_plain_single_file_arg(arg)
            {
                flag_range(
                    tokens[cmd_idx].line,
                    arg.end_line,
                    "useless-get-content",
                    code_lines,
                    out,
                );
            }
            return;
        }
        if tok.is_newline()
            || (tok.kind == PsTokenKind::Operator
                && matches!(tok.text.as_str(), ";" | "&&" | "||" | "}" | ")"))
        {
            return;
        }
        if tok.kind == PsTokenKind::Operator {
            return;
        }
        if tok.kind == PsTokenKind::DashWord {
            if expecting_path_value {
                return;
            }
            if tok.is_dash_ci("-path") || tok.is_dash_ci("-literalpath") {
                expecting_path_value = true;
                pos += 1;
                continue;
            }
            return;
        }
        expecting_path_value = false;
        arg_count += 1;
        file_arg = Some(tok);
        pos += 1;
    }
}

fn is_get_content_cmd(tok: &PsToken) -> bool {
    tok.is_word_ci("get-content")
        || tok.is_word_ci("gc")
        || tok.is_word_ci("cat")
        || tok.is_word_ci("type")
}

fn is_select_string_cmd(tok: &PsToken) -> bool {
    tok.is_word_ci("select-string") || tok.is_word_ci("sls")
}

fn is_plain_single_file_arg(tok: &PsToken) -> bool {
    match tok.kind {
        PsTokenKind::Variable => true,
        PsTokenKind::Word | PsTokenKind::String => {
            !tok.text.bytes().any(|b| matches!(b, b'*' | b'?' | b'['))
        }
        _ => false,
    }
}

fn check_catch_rethrow(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    catch_idx: usize,
    code_lines: &BTreeSet<u32>,
    out: &mut BTreeSet<(u32, &'static str)>,
) {
    let Some((open, close)) = find_catch_body(tokens, match_close, catch_idx) else {
        return;
    };
    let next = skip_newlines(tokens, close + 1, tokens.len());
    if tokens.get(next).is_some_and(|t| t.is_word_ci("catch")) {
        return;
    }
    let significant: Vec<&PsToken> = tokens[open + 1..close]
        .iter()
        .filter(|tok| !tok.is_newline() && !tok.is_op(";"))
        .collect();
    let is_bare_rethrow = significant.len() == 1 && significant[0].is_word_ci("throw");
    let is_item_rethrow = significant.len() == 2
        && significant[0].is_word_ci("throw")
        && significant[1].kind == PsTokenKind::Variable
        && (significant[1].text == "$_" || significant[1].text.eq_ignore_ascii_case("$psitem"));
    if is_bare_rethrow || is_item_rethrow {
        flag_range(
            tokens[catch_idx].line,
            tokens[close].end_line,
            "catch-only-rethrows",
            code_lines,
            out,
        );
    }
}

pub(crate) fn find_catch_body(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    catch_idx: usize,
) -> Option<(usize, usize)> {
    let mut pos = skip_newlines(tokens, catch_idx + 1, tokens.len());
    while pos < tokens.len() {
        let tok = &tokens[pos];
        if tok.is_op("{") {
            let close = match_close[pos]?;
            return Some((pos, close));
        }
        if tok.is_op("[") {
            let close = match_close[pos]?;
            pos = skip_newlines(tokens, close + 1, tokens.len());
            continue;
        }
        if tok.is_op(",") {
            pos = skip_newlines(tokens, pos + 1, tokens.len());
            continue;
        }
        return None;
    }
    None
}

fn prev_non_newline(tokens: &[PsToken], idx: usize) -> Option<usize> {
    let mut cur = idx;
    while cur > 0 {
        cur -= 1;
        if !tokens[cur].is_newline() {
            return Some(cur);
        }
    }
    None
}

fn bool_literal(tok: &PsToken) -> Option<bool> {
    if tok.kind != PsTokenKind::Variable {
        return None;
    }
    if tok.text.eq_ignore_ascii_case("$true") {
        Some(true)
    } else if tok.text.eq_ignore_ascii_case("$false") {
        Some(false)
    } else {
        None
    }
}

fn is_null_var(tok: &PsToken) -> bool {
    tok.kind == PsTokenKind::Variable && tok.text.eq_ignore_ascii_case("$null")
}

pub(crate) fn is_equality_dash_op(tok: &PsToken) -> bool {
    tok.kind == PsTokenKind::DashWord
        && (tok.is_dash_ci("-eq")
            || tok.is_dash_ci("-ne")
            || tok.is_dash_ci("-ieq")
            || tok.is_dash_ci("-ine")
            || tok.is_dash_ci("-ceq")
            || tok.is_dash_ci("-cne"))
}
