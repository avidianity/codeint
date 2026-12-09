use std::collections::BTreeSet;

use codeint_model::language::FlaggedLine;
use codeint_model::scan::{
    check_c_style_if_else, check_ternary_bool, finalize_flagged, flag_range, paren_then_brace,
};

use crate::functions::BlockBodyInfo;
use crate::lexer::{CSharpKind, CSharpToken, find_matching_delim_cs};

const CSHARP_RULE_IDS: [&str; 6] = [
    "else-after-return",
    "if-else-returns-boolean",
    "ternary-yields-boolean",
    "catch-only-rethrows",
    "trailing-bare-return",
    "constructor-only-forwards",
];

pub(crate) fn evaluate(
    tokens: &[CSharpToken],
    code_lines: &BTreeSet<u32>,
    block_bodies: &[BlockBodyInfo],
) -> Vec<FlaggedLine> {
    let mut hits = BTreeSet::new();
    evaluate_token_rules(tokens, code_lines, &mut hits);
    evaluate_body_rules(tokens, block_bodies, code_lines, &mut hits);
    finalize_flagged(hits)
}

fn evaluate_token_rules(
    tokens: &[CSharpToken],
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    for (idx, tok) in tokens.iter().enumerate() {
        match tok.kind {
            CSharpKind::Keyword if tok.text == "if" => {
                check_if_rules(tokens, idx, code_lines, hits);
            }
            CSharpKind::Keyword if tok.text == "catch" => {
                check_catch(tokens, idx, code_lines, hits);
            }
            CSharpKind::Punct if tok.text == "?" => {
                check_csharp_ternary_bool(tokens, idx, code_lines, hits);
            }
            _ => {}
        }
    }
}

fn evaluate_body_rules(
    tokens: &[CSharpToken],
    block_bodies: &[BlockBodyInfo],
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    for body in block_bodies {
        check_trailing_bare_return(tokens, body, code_lines, hits);
        check_forwarding_constructor(tokens, body, code_lines, hits);
    }
}

pub fn flagged_line_rules() -> impl Iterator<Item = &'static str> {
    CSHARP_RULE_IDS.into_iter()
}

const CSHARP_EXITS: [&str; 4] = ["return", "throw", "break", "continue"];

fn check_if_rules(
    tokens: &[CSharpToken],
    if_idx: usize,
    code_lines: &BTreeSet<u32>,
    out: &mut BTreeSet<(u32, &'static str)>,
) {
    if if_idx > 0 && tokens[if_idx - 1].is_kw("else") {
        return;
    }
    let same_else_scope = paren_then_brace(tokens, if_idx).is_none_or(|(_, _, _, then_close)| {
        tokens
            .get(then_close + 1)
            .is_none_or(|next| next.preproc_scope == tokens[if_idx].preproc_scope)
    });
    if same_else_scope {
        check_c_style_if_else(tokens, if_idx, &CSHARP_EXITS, code_lines, out);
    }
    check_if_returns_bool_without_else(tokens, if_idx, code_lines, out);
    check_braceless_if_else_bool(tokens, if_idx, code_lines, out);
}

fn check_if_returns_bool_without_else(
    tokens: &[CSharpToken],
    if_idx: usize,
    code_lines: &BTreeSet<u32>,
    out: &mut BTreeSet<(u32, &'static str)>,
) {
    if if_idx > 0 && !matches!(tokens[if_idx - 1].text.as_str(), "{" | ";" | "}" | ":") {
        return;
    }
    let Some((then_bool, after_if)) = match_if_then_bool(tokens, if_idx) else {
        return;
    };
    if tokens
        .get(after_if)
        .is_none_or(|t| t.is_kw("else") || t.preproc_scope != tokens[if_idx].preproc_scope)
    {
        return;
    }
    if let Some((next_bool, end_idx)) = match_return_bool_at(tokens, after_if)
        && then_bool != next_bool
    {
        flag_range(
            tokens[if_idx].line,
            tokens[end_idx].line,
            "if-else-returns-boolean",
            code_lines,
            out,
        );
    }
}

fn check_braceless_if_else_bool(
    tokens: &[CSharpToken],
    if_idx: usize,
    code_lines: &BTreeSet<u32>,
    out: &mut BTreeSet<(u32, &'static str)>,
) {
    let paren_open = if_idx + 1;
    if tokens.get(paren_open).is_none_or(|t| t.text != "(") {
        return;
    }
    let Some(paren_close) = find_matching_delim_cs(tokens, paren_open) else {
        return;
    };
    let Some((then_bool, then_semi)) = match_return_bool_at(tokens, paren_close + 1) else {
        return;
    };
    let else_idx = then_semi + 1;
    if tokens
        .get(else_idx)
        .is_none_or(|t| !t.is_kw("else") || t.preproc_scope != tokens[if_idx].preproc_scope)
    {
        return;
    }
    if let Some((else_bool, else_semi)) = match_return_bool_at(tokens, else_idx + 1)
        && then_bool != else_bool
    {
        flag_range(
            tokens[if_idx].line,
            tokens[else_semi].line,
            "if-else-returns-boolean",
            code_lines,
            out,
        );
    }
}

fn match_if_then_bool(tokens: &[CSharpToken], if_idx: usize) -> Option<(bool, usize)> {
    if let Some((_, _, then_open, then_close)) = paren_then_brace(tokens, if_idx) {
        let slice = &tokens[then_open + 1..then_close];
        if slice.len() == 3 {
            let (val, _) = match_return_bool_at(tokens, then_open + 1)?;
            return Some((val, then_close + 1));
        }
        return None;
    }
    let paren_open = if_idx + 1;
    if tokens.get(paren_open)?.text != "(" {
        return None;
    }
    let paren_close = find_matching_delim_cs(tokens, paren_open)?;
    let (val, semi) = match_return_bool_at(tokens, paren_close + 1)?;
    Some((val, semi + 1))
}

fn match_return_bool_at(tokens: &[CSharpToken], start: usize) -> Option<(bool, usize)> {
    if start + 2 >= tokens.len() || !tokens[start].is_kw("return") || tokens[start + 2].text != ";"
    {
        return None;
    }
    if tokens[start + 1].is_kw("true") {
        Some((true, start + 2))
    } else if tokens[start + 1].is_kw("false") {
        Some((false, start + 2))
    } else {
        None
    }
}

fn check_csharp_ternary_bool(
    tokens: &[CSharpToken],
    q_idx: usize,
    code_lines: &BTreeSet<u32>,
    out: &mut BTreeSet<(u32, &'static str)>,
) {
    if tokens.get(q_idx + 4).is_some_and(|after| {
        matches!(
            after.text.as_str(),
            "." | "?."
                | "?["
                | "["
                | "("
                | "&&"
                | "||"
                | "??"
                | "=="
                | "!="
                | "&"
                | "|"
                | "^"
                | "?"
                | "as"
                | "is"
        )
    }) {
        return;
    }
    check_ternary_bool(tokens, q_idx, code_lines, out);
}

fn check_catch(
    tokens: &[CSharpToken],
    catch_idx: usize,
    code_lines: &BTreeSet<u32>,
    out: &mut BTreeSet<(u32, &'static str)>,
) {
    let Some((caught_var, open_brace, close_brace)) = parse_catch_clause(tokens, catch_idx) else {
        return;
    };
    if has_following_catch_or_finally(tokens, close_brace) {
        return;
    }
    let body = &tokens[open_brace + 1..close_brace];
    if is_rethrow_only_body(body, caught_var) {
        flag_range(
            tokens[catch_idx].line,
            tokens[close_brace].line,
            "catch-only-rethrows",
            code_lines,
            out,
        );
    }
}

fn has_following_catch_or_finally(tokens: &[CSharpToken], close_brace: usize) -> bool {
    tokens
        .get(close_brace + 1)
        .is_some_and(|next| next.is_kw("catch") || next.is_kw("finally"))
}

fn is_rethrow_only_body(body: &[CSharpToken], caught_var: Option<&str>) -> bool {
    if body.len() == 2 {
        return body[0].is_kw("throw") && body[1].text == ";";
    }
    body.len() == 3
        && body[0].is_kw("throw")
        && caught_var.is_some_and(|var| body[1].kind == CSharpKind::Ident && body[1].text == var)
        && body[2].text == ";"
}

fn parse_catch_clause(
    tokens: &[CSharpToken],
    catch_idx: usize,
) -> Option<(Option<&str>, usize, usize)> {
    let next = tokens.get(catch_idx + 1)?;
    if next.text == "{" {
        let close = find_matching_delim_cs(tokens, catch_idx + 1)?;
        return Some((None, catch_idx + 1, close));
    }
    if next.text != "(" {
        return None;
    }
    let paren_close = find_matching_delim_cs(tokens, catch_idx + 1)?;
    let brace_open = paren_close + 1;
    if tokens.get(brace_open)?.text != "{" {
        return None;
    }
    let brace_close = find_matching_delim_cs(tokens, brace_open)?;
    let caught_var = extract_catch_var(&tokens[catch_idx + 2..paren_close]);
    Some((caught_var, brace_open, brace_close))
}

fn extract_catch_var(params: &[CSharpToken]) -> Option<&str> {
    if params.len() < 2 {
        return None;
    }
    let last = params.last()?;
    let prev = &params[params.len() - 2];
    if last.kind == CSharpKind::Ident && !matches!(prev.text.as_str(), "." | "::" | "<" | ",") {
        Some(last.text.as_str())
    } else {
        None
    }
}

fn check_trailing_bare_return(
    tokens: &[CSharpToken],
    body_info: &BlockBodyInfo,
    code_lines: &BTreeSet<u32>,
    out: &mut BTreeSet<(u32, &'static str)>,
) {
    let body = &tokens[body_info.open_brace + 1..body_info.close_brace];
    let [prefix @ .., ret, semi] = body else {
        return;
    };
    let standalone = prefix
        .last()
        .is_none_or(|prev| matches!(prev.text.as_str(), ";" | "}" | "{"));
    if standalone && ret.is_kw("return") && semi.text == ";" {
        flag_range(ret.line, semi.line, "trailing-bare-return", code_lines, out);
    }
}

fn check_forwarding_constructor(
    tokens: &[CSharpToken],
    body_info: &BlockBodyInfo,
    code_lines: &BTreeSet<u32>,
    out: &mut BTreeSet<(u32, &'static str)>,
) {
    let Some((open_paren, close_paren)) = body_info.ctor_parens else {
        return;
    };
    if body_info.has_attributes || body_info.open_brace + 1 != body_info.close_brace {
        return;
    }
    if has_restrictive_ctor_modifier(&tokens[body_info.member_start..open_paren]) {
        return;
    }
    let Some(base_args) = extract_base_call_args(tokens, close_paren + 1, body_info.open_brace)
    else {
        return;
    };
    let Some(param_names) = parse_plain_ctor_params(&tokens[open_paren + 1..close_paren]) else {
        return;
    };
    let Some(arg_names) = parse_plain_base_args(base_args) else {
        return;
    };
    if param_names == arg_names {
        flag_range(
            tokens[body_info.member_start].line,
            tokens[body_info.close_brace].line,
            "constructor-only-forwards",
            code_lines,
            out,
        );
    }
}

fn has_restrictive_ctor_modifier(header: &[CSharpToken]) -> bool {
    header.iter().any(|tok| {
        tok.kind == CSharpKind::Keyword
            && matches!(
                tok.text.as_str(),
                "private" | "protected" | "internal" | "static"
            )
    })
}

fn extract_base_call_args(
    tokens: &[CSharpToken],
    after_params: usize,
    open_brace: usize,
) -> Option<&[CSharpToken]> {
    if after_params + 3 >= open_brace {
        return None;
    }
    if tokens[after_params].text != ":"
        || !tokens[after_params + 1].is_kw("base")
        || tokens[after_params + 2].text != "("
    {
        return None;
    }
    let close = find_matching_delim_cs(tokens, after_params + 2)?;
    if close + 1 != open_brace {
        return None;
    }
    Some(&tokens[after_params + 3..close])
}

fn parse_plain_ctor_params(slice: &[CSharpToken]) -> Option<Vec<&str>> {
    if slice.is_empty() {
        return Some(Vec::new());
    }
    split_top_level_commas(slice)
        .into_iter()
        .map(parse_plain_ctor_param)
        .collect()
}

fn parse_plain_ctor_param(chunk: &[CSharpToken]) -> Option<&str> {
    if chunk.len() < 2 || chunk[0].text == "[" || chunk.iter().any(is_disallowed_ctor_param_token) {
        return None;
    }
    let name = chunk.last()?;
    (name.kind == CSharpKind::Ident).then_some(name.text.as_str())
}

fn is_disallowed_ctor_param_token(tok: &CSharpToken) -> bool {
    tok.text == "=" || tok.is_kw("params") || tok.is_kw("out") || tok.is_kw("ref")
}

fn parse_plain_base_args(slice: &[CSharpToken]) -> Option<Vec<&str>> {
    if slice.is_empty() {
        return Some(Vec::new());
    }
    let mut names = Vec::new();
    for chunk in split_top_level_commas(slice) {
        if chunk.len() != 1 || chunk[0].kind != CSharpKind::Ident {
            return None;
        }
        names.push(chunk[0].text.as_str());
    }
    Some(names)
}

fn split_top_level_commas(slice: &[CSharpToken]) -> Vec<&[CSharpToken]> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (idx, tok) in slice.iter().enumerate() {
        match tok.text.as_str() {
            "(" | "[" | "?[" | "{" | "<" => depth += 1,
            ")" | "]" | "}" | ">" => depth = depth.saturating_sub(1),
            ">>" => depth = depth.saturating_sub(2),
            ">>>" => depth = depth.saturating_sub(3),
            "," if depth == 0 => {
                parts.push(&slice[start..idx]);
                start = idx + 1;
            }
            _ => {}
        }
    }
    parts.push(&slice[start..]);
    parts
}
