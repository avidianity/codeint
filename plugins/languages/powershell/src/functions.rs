mod cognitive;
#[cfg(test)]
mod tests;

use std::collections::{BTreeSet, HashSet};

use codeint_model::language::Function;
use codeint_model::scan::{SkipIndex, count_uncovered_lines, top_level_line_bounds};

use crate::lexer::{PsToken, PsTokenKind};

#[derive(Clone, Debug)]
pub(crate) struct FunctionSpan {
    pub(crate) decl_start: usize,
    pub(crate) body_start: usize,
    pub(crate) body_end: usize,
    pub(crate) start_line: u32,
    pub(crate) end_line: u32,
    pub(crate) name: String,
    pub(crate) excluded_lines: Vec<(u32, u32)>,
}

#[derive(Clone, Copy, Debug)]
struct TypeSpan {
    decl_start: usize,
    body_end: usize,
    start_line: u32,
    end_line: u32,
}

pub(crate) struct ExtractedFunctions {
    pub(crate) functions: Vec<Function>,
    pub(crate) raw_token_spans: Vec<Option<(usize, usize)>>,
    pub(crate) fn_skip: SkipIndex,
    pub(crate) match_close: Vec<Option<usize>>,
}

impl ExtractedFunctions {
    pub(crate) fn has_top_level_executable_code(
        &self,
        tokens: &[PsToken],
        excluded_indices: &BTreeSet<usize>,
    ) -> bool {
        let mut idx = 0usize;
        while idx < tokens.len() {
            if let Some(end) = self.fn_skip.skip_end(idx) {
                idx = end + 1;
                continue;
            }
            if excluded_indices.contains(&idx) {
                idx += 1;
                continue;
            }
            if let Some(next_idx) = skip_top_level_non_executable(tokens, &self.match_close, idx) {
                idx = next_idx;
                continue;
            }
            return true;
        }
        false
    }
}

fn skip_top_level_non_executable(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    idx: usize,
) -> Option<usize> {
    let tok = &tokens[idx];
    if tok.is_newline() || tok.is_op(";") {
        return Some(idx + 1);
    }
    if tok.is_op("[")
        && let Some(close) = match_close[idx]
        && !tokens.get(close + 1).is_some_and(|next| next.is_op("::"))
    {
        return Some(close + 1);
    }
    if tok.is_word_ci("param") {
        let open = skip_newlines(tokens, idx + 1, tokens.len());
        if open < tokens.len()
            && tokens[open].is_op("(")
            && let Some(close) = match_close[open]
        {
            return Some(close + 1);
        }
    }
    None
}

pub(crate) fn build_matching_delims(tokens: &[PsToken]) -> Vec<Option<usize>> {
    let mut matches = vec![None; tokens.len()];
    let mut stack: Vec<(u8, usize)> = Vec::new();
    for (idx, tok) in tokens.iter().enumerate() {
        if tok.kind != PsTokenKind::Operator {
            continue;
        }
        if let Some(open_kind) = opening_delim_kind(&tok.text) {
            stack.push((open_kind, idx));
        } else if let Some(expected) = closing_delim_kind(&tok.text)
            && stack.last().is_some_and(|&(kind, _)| kind == expected)
            && let Some((_, open_idx)) = stack.pop()
        {
            matches[open_idx] = Some(idx);
        }
    }
    matches
}

fn opening_delim_kind(op: &str) -> Option<u8> {
    match op {
        "(" | "$(" | "@(" => Some(b'('),
        "{" | "@{" => Some(b'{'),
        "[" => Some(b'['),
        _ => None,
    }
}

fn closing_delim_kind(op: &str) -> Option<u8> {
    match op {
        ")" => Some(b'('),
        "}" => Some(b'{'),
        "]" => Some(b'['),
        _ => None,
    }
}

pub(crate) fn extract(tokens: &[PsToken], code_lines: &BTreeSet<u32>) -> ExtractedFunctions {
    let match_close = build_matching_delims(tokens);
    let ternary_questions = build_ternary_questions(tokens);
    let mut spans = Vec::new();
    let mut type_spans = Vec::new();
    let top_excluded = discover_callables(
        tokens,
        &match_close,
        0,
        tokens.len(),
        &mut spans,
        &mut type_spans,
    );
    spans.sort_by_key(|span| (span.decl_start, span.body_end));

    let fn_skip = SkipIndex::from_ranges(
        spans
            .iter()
            .map(|span| (span.decl_start, span.body_end))
            .chain(type_spans.iter().map(|ts| (ts.decl_start, ts.body_end))),
        tokens.len(),
    );
    let sorted_lines: Vec<u32> = code_lines.iter().copied().collect();

    let mut paired = Vec::with_capacity(spans.len() + 1);
    for span in &spans {
        let model = build_named_function(
            tokens,
            &match_close,
            &ternary_questions,
            &sorted_lines,
            &fn_skip,
            span,
        );
        paired.push((model, Some((span.decl_start, span.body_end + 1))));
    }
    if let Some(script_fn) = build_script_function(
        tokens,
        &match_close,
        &ternary_questions,
        &sorted_lines,
        &top_excluded,
        &fn_skip,
    ) {
        paired.push((script_fn, None));
    }
    paired.sort_by_key(|(func, _)| (func.line, func.end_line));
    let mut functions = Vec::with_capacity(paired.len());
    let mut raw_token_spans = Vec::with_capacity(paired.len());
    for (func, token_span) in paired {
        functions.push(func);
        raw_token_spans.push(token_span);
    }
    ExtractedFunctions {
        functions,
        raw_token_spans,
        fn_skip,
        match_close,
    }
}

fn build_named_function(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    ternary_questions: &[bool],
    sorted_lines: &[u32],
    skip: &SkipIndex,
    span: &FunctionSpan,
) -> Function {
    let source_lines = count_uncovered_lines(
        sorted_lines,
        span.start_line,
        span.end_line,
        &span.excluded_lines,
    );
    let decision_points = count_decisions_in_range(
        tokens,
        match_close,
        ternary_questions,
        span.body_start + 1,
        span.body_end,
        skip,
    );
    let cognitive_complexity = cognitive::score_range(
        tokens,
        match_close,
        ternary_questions,
        span.body_start + 1,
        span.body_end,
        skip,
        Some(span.name.as_str()),
    );
    Function {
        line: span.start_line,
        end_line: span.end_line,
        decision_points,
        source_lines,
        name: Some(span.name.clone()),
        cognitive_complexity,
        coverage: None,
    }
}

fn build_script_function(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    ternary_questions: &[bool],
    sorted_lines: &[u32],
    excluded: &[(u32, u32)],
    skip: &SkipIndex,
) -> Option<Function> {
    let (first_line, last_line) = top_level_line_bounds(tokens, skip, |tok| {
        (!tok.is_newline()).then_some((tok.line, tok.end_line))
    })?;
    let source_lines = count_uncovered_lines(sorted_lines, 0, u32::MAX, excluded);
    let decision_points = count_decisions_in_range(
        tokens,
        match_close,
        ternary_questions,
        0,
        tokens.len(),
        skip,
    );
    let cognitive_complexity = cognitive::score_range(
        tokens,
        match_close,
        ternary_questions,
        0,
        tokens.len(),
        skip,
        None,
    );
    Some(Function {
        line: first_line,
        end_line: last_line,
        decision_points,
        source_lines,
        name: Some("<script>".to_owned()),
        cognitive_complexity,
        coverage: None,
    })
}

fn record_callable_and_descend(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    mut span: FunctionSpan,
    spans: &mut Vec<FunctionSpan>,
    type_spans: &mut Vec<TypeSpan>,
) -> usize {
    let inner_start = span.body_start + 1;
    let inner_end = span.body_end;
    let next_idx = span.body_end + 1;
    span.excluded_lines = discover_callables(
        tokens,
        match_close,
        inner_start,
        inner_end,
        spans,
        type_spans,
    );
    spans.push(span);
    next_idx
}

enum TypeDecl {
    Class(TypeSpan, String, usize),
    Enum(TypeSpan),
}

fn discover_callables(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    end: usize,
    spans: &mut Vec<FunctionSpan>,
    type_spans: &mut Vec<TypeSpan>,
) -> Vec<(u32, u32)> {
    let mut direct_children = Vec::new();
    let mut stmt_state = StmtState::new();
    let mut non_type_attr_end = start;
    let mut idx = start;
    while idx < end {
        if stmt_state.at_stmt_start {
            if let Some(span) = try_parse_function_at(tokens, match_close, idx, end) {
                direct_children.push((span.start_line, span.end_line));
                idx = record_callable_and_descend(tokens, match_close, span, spans, type_spans);
                stmt_state = StmtState::new();
                continue;
            }
            if let Some(decl) =
                try_parse_type_decl(tokens, match_close, idx, end, &mut non_type_attr_end)
            {
                idx = record_type_decl(
                    tokens,
                    match_close,
                    decl,
                    &mut direct_children,
                    spans,
                    type_spans,
                );
                stmt_state = StmtState::new();
                continue;
            }
        }
        stmt_state.advance(tokens, idx);
        idx += 1;
    }
    direct_children
}

fn try_parse_type_decl(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    idx: usize,
    end: usize,
    non_type_attr_end: &mut usize,
) -> Option<TypeDecl> {
    let kw_idx = resolve_type_keyword_idx(tokens, match_close, idx, end, non_type_attr_end)?;
    if let Some((ts, class_name, body_open)) =
        try_parse_class_at_kw(tokens, match_close, idx, kw_idx, end)
    {
        return Some(TypeDecl::Class(ts, class_name, body_open));
    }
    if let Some(ts) = try_parse_enum_at_kw(tokens, match_close, idx, kw_idx, end) {
        return Some(TypeDecl::Enum(ts));
    }
    if kw_idx > idx {
        *non_type_attr_end = kw_idx;
    }
    None
}

fn record_type_decl(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    decl: TypeDecl,
    direct_children: &mut Vec<(u32, u32)>,
    spans: &mut Vec<FunctionSpan>,
    type_spans: &mut Vec<TypeSpan>,
) -> usize {
    match decl {
        TypeDecl::Class(ts, class_name, body_open) => {
            let next_idx = ts.body_end + 1;
            direct_children.push((ts.start_line, ts.end_line));
            type_spans.push(ts);
            discover_class_methods(
                tokens,
                match_close,
                body_open + 1,
                ts.body_end,
                &class_name,
                spans,
                type_spans,
            );
            next_idx
        }
        TypeDecl::Enum(ts) => {
            let next_idx = ts.body_end + 1;
            direct_children.push((ts.start_line, ts.end_line));
            type_spans.push(ts);
            next_idx
        }
    }
}

fn resolve_type_keyword_idx(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    idx: usize,
    end: usize,
    non_type_attr_end: &mut usize,
) -> Option<usize> {
    if tokens[idx].is_op("[") {
        if idx < *non_type_attr_end {
            return None;
        }
        let kw_idx = skip_leading_attributes(tokens, match_close, idx, end);
        if kw_idx < end && is_type_decl_keyword(&tokens[kw_idx]) {
            return Some(kw_idx);
        }
        *non_type_attr_end = kw_idx;
        return None;
    }
    is_type_decl_keyword(&tokens[idx]).then_some(idx)
}

fn is_type_decl_keyword(tok: &PsToken) -> bool {
    tok.is_word_ci("class") || tok.is_word_ci("enum")
}

const CALLABLE_KEYWORDS: &[&str] = &["function", "filter", "workflow", "configuration"];

pub(crate) fn find_callable_body(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    idx: usize,
    end: usize,
) -> Option<(usize, usize)> {
    let first = tokens.get(idx)?;
    if !CALLABLE_KEYWORDS.iter().any(|kw| first.is_word_ci(kw)) {
        return None;
    }
    let (_, after_name) = parse_callable_name(tokens, idx + 1, end)?;
    let pos = skip_optional_paren_block(tokens, match_close, after_name, end)?;
    expect_brace_block(tokens, match_close, pos, end)
}

fn try_parse_function_at(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    idx: usize,
    end: usize,
) -> Option<FunctionSpan> {
    let first = tokens.get(idx)?;
    if !CALLABLE_KEYWORDS.iter().any(|kw| first.is_word_ci(kw)) {
        return None;
    }
    let (name, after_name) = parse_callable_name(tokens, idx + 1, end)?;
    let pos = skip_optional_paren_block(tokens, match_close, after_name, end)?;
    let (body_start, body_end) = expect_brace_block(tokens, match_close, pos, end)?;
    Some(FunctionSpan {
        decl_start: idx,
        body_start,
        body_end,
        start_line: tokens[idx].line,
        end_line: tokens[body_end].end_line,
        name,
        excluded_lines: Vec::new(),
    })
}

fn skip_optional_paren_block(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    end: usize,
) -> Option<usize> {
    let pos = skip_newlines(tokens, start, end);
    if pos < end && tokens[pos].is_op("(") {
        let close = match_close[pos].filter(|&c| c < end)?;
        return Some(skip_newlines(tokens, close + 1, end));
    }
    Some(pos)
}

fn expect_brace_block(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    pos: usize,
    end: usize,
) -> Option<(usize, usize)> {
    if pos >= end || !tokens[pos].is_op("{") {
        return None;
    }
    let body_end = match_close[pos].filter(|&c| c < end)?;
    Some((pos, body_end))
}

fn parse_callable_name(tokens: &[PsToken], idx: usize, end: usize) -> Option<(String, usize)> {
    let first = tokens.get(idx)?;
    if idx >= end || first.kind != PsTokenKind::Word {
        return None;
    }
    let mut name = first.text.clone();
    let mut pos = idx + 1;
    while pos < end
        && tokens[pos - 1].is_adjacent(&tokens[pos])
        && is_callable_name_part(&tokens[pos])
    {
        name.push_str(&tokens[pos].text);
        pos += 1;
    }
    Some((name, pos))
}

fn is_callable_name_part(tok: &PsToken) -> bool {
    matches!(
        tok.kind,
        PsTokenKind::Word | PsTokenKind::Number | PsTokenKind::DashWord
    ) || (tok.kind == PsTokenKind::Operator
        && matches!(
            tok.text.as_str(),
            ":" | "[" | "]" | "?" | "*" | "." | "-" | "/"
        ))
}

fn skip_leading_attributes(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    idx: usize,
    end: usize,
) -> usize {
    let mut pos = idx;
    while pos < end && tokens[pos].is_op("[") {
        let Some(close) = match_close[pos].filter(|&c| c < end) else {
            break;
        };
        if tokens.get(close + 1).is_some_and(|next| next.is_op("::")) {
            break;
        }
        pos = skip_newlines(tokens, close + 1, end);
    }
    pos
}

fn try_parse_class_at_kw(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    idx: usize,
    kw_idx: usize,
    end: usize,
) -> Option<(TypeSpan, String, usize)> {
    if !tokens.get(kw_idx)?.is_word_ci("class") {
        return None;
    }
    let name_idx = skip_newlines(tokens, kw_idx + 1, end);
    let name_tok = tokens
        .get(name_idx)
        .filter(|t| name_idx < end && t.kind == PsTokenKind::Word)?;
    let (body_open, body_end) = find_class_body(tokens, match_close, name_idx + 1, end)?;
    Some((
        TypeSpan {
            decl_start: idx,
            body_end,
            start_line: tokens[idx].line,
            end_line: tokens[body_end].end_line,
        },
        name_tok.text.clone(),
        body_open,
    ))
}

fn find_class_body(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    end: usize,
) -> Option<(usize, usize)> {
    let mut pos = skip_newlines(tokens, start, end);
    if pos < end && tokens[pos].is_op(":") {
        pos = skip_class_base_list(tokens, match_close, pos + 1, end)?;
    }
    expect_brace_block(tokens, match_close, pos, end)
}

fn skip_class_base_list(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    mut pos: usize,
    end: usize,
) -> Option<usize> {
    loop {
        pos = skip_newlines(tokens, pos, end);
        pos = skip_class_type_ref(tokens, match_close, pos, end)?;
        pos = skip_newlines(tokens, pos, end);
        if pos < end && tokens[pos].is_op(",") {
            pos += 1;
        } else {
            return Some(pos);
        }
    }
}

fn skip_class_type_ref(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    mut pos: usize,
    end: usize,
) -> Option<usize> {
    if pos >= end || tokens[pos].kind != PsTokenKind::Word {
        return None;
    }
    pos += 1;
    while pos < end {
        if tokens[pos].is_op(".") && pos + 1 < end && tokens[pos + 1].kind == PsTokenKind::Word {
            pos += 2;
        } else if tokens[pos].is_op("[")
            && let Some(close) = match_close[pos].filter(|&c| c < end)
        {
            pos = close + 1;
        } else {
            break;
        }
    }
    Some(pos)
}

fn try_parse_enum_at_kw(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    idx: usize,
    kw_idx: usize,
    end: usize,
) -> Option<TypeSpan> {
    if !tokens.get(kw_idx)?.is_word_ci("enum") {
        return None;
    }
    let name_idx = skip_newlines(tokens, kw_idx + 1, end);
    if name_idx >= end || tokens[name_idx].kind != PsTokenKind::Word {
        return None;
    }
    let open = skip_newlines(tokens, name_idx + 1, end);
    let (_, body_end) = expect_brace_block(tokens, match_close, open, end)?;
    Some(TypeSpan {
        decl_start: idx,
        body_end,
        start_line: tokens[idx].line,
        end_line: tokens[body_end].end_line,
    })
}

fn discover_class_methods(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    end: usize,
    class_name: &str,
    spans: &mut Vec<FunctionSpan>,
    type_spans: &mut Vec<TypeSpan>,
) {
    let mut idx = start;
    while idx < end {
        if tokens[idx].is_newline() || tokens[idx].is_op(";") {
            idx += 1;
            continue;
        }
        let member_start = idx;
        if let Some(span) =
            try_parse_class_method(tokens, match_close, member_start, end, class_name)
        {
            idx = record_callable_and_descend(tokens, match_close, span, spans, type_spans);
            continue;
        }
        idx = skip_class_member_statement(tokens, match_close, member_start, end);
    }
}

fn try_parse_class_method(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    member_start: usize,
    end: usize,
    class_name: &str,
) -> Option<FunctionSpan> {
    let name_idx = skip_class_member_prefix(tokens, match_close, member_start, end)?;
    if name_idx >= end || tokens[name_idx].kind != PsTokenKind::Word {
        return None;
    }
    let paren_open = skip_newlines(tokens, name_idx + 1, end);
    if paren_open >= end || !tokens[paren_open].is_op("(") {
        return None;
    }
    let close_paren = match_close[paren_open].filter(|&c| c < end)?;
    let brace_pos = skip_optional_base_ctor_call(tokens, match_close, close_paren + 1, end)?;
    let (body_start, body_end) = expect_brace_block(tokens, match_close, brace_pos, end)?;
    Some(FunctionSpan {
        decl_start: member_start,
        body_start,
        body_end,
        start_line: tokens[member_start].line,
        end_line: tokens[body_end].end_line,
        name: format!("{class_name}.{}", tokens[name_idx].text),
        excluded_lines: Vec::new(),
    })
}

fn skip_optional_base_ctor_call(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    end: usize,
) -> Option<usize> {
    let pos = skip_newlines(tokens, start, end);
    if pos >= end || !tokens[pos].is_op(":") {
        return Some(pos);
    }
    let base_idx = skip_newlines(tokens, pos + 1, end);
    if base_idx >= end || !tokens[base_idx].is_word_ci("base") {
        return None;
    }
    let open_paren = skip_newlines(tokens, base_idx + 1, end);
    if open_paren >= end || !tokens[open_paren].is_op("(") {
        return None;
    }
    let close_paren = match_close[open_paren].filter(|&c| c < end)?;
    Some(skip_newlines(tokens, close_paren + 1, end))
}

fn skip_class_member_prefix(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    end: usize,
) -> Option<usize> {
    let mut pos = start;
    while pos < end {
        if tokens[pos].is_newline()
            || tokens[pos].is_word_ci("hidden")
            || tokens[pos].is_word_ci("static")
        {
            pos += 1;
            continue;
        }
        if tokens[pos].is_op("[") {
            let close = match_close[pos].filter(|&c| c < end)?;
            pos = close + 1;
            continue;
        }
        break;
    }
    Some(pos)
}

fn skip_class_member_statement(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    end: usize,
) -> usize {
    let mut pos = start;
    while pos < end {
        if tokens[pos].is_newline() || tokens[pos].is_op(";") {
            return pos + 1;
        }
        if let Some(close) = match_close[pos]
            && close < end
        {
            pos = close + 1;
            continue;
        }
        pos += 1;
    }
    end
}

pub(crate) fn skip_newlines(tokens: &[PsToken], mut idx: usize, end: usize) -> usize {
    while idx < end && tokens[idx].is_newline() {
        idx += 1;
    }
    idx
}

#[derive(Clone, Copy)]
pub(crate) struct StmtState {
    pub(crate) at_stmt_start: bool,
    pub(crate) after_pipe: bool,
    pending_label_word: bool,
    awaiting_param_open: bool,
    paren_depth: usize,
    param_depths: u64,
}

const STMT_START_OPERATORS: &[&str] = &[
    ";", "{", "}", "(", "$(", "@(", "&&", "||", "=", "+=", "-=", "*=", "/=", "%=", "??=",
];

impl StmtState {
    pub(crate) fn new() -> Self {
        Self {
            at_stmt_start: true,
            after_pipe: false,
            pending_label_word: false,
            awaiting_param_open: false,
            paren_depth: 0,
            param_depths: 0,
        }
    }

    pub(crate) fn advance(&mut self, tokens: &[PsToken], idx: usize) {
        let tok = &tokens[idx];
        if self.pending_label_word {
            self.pending_label_word = false;
            self.awaiting_param_open = false;
            self.set_state(tok.kind == PsTokenKind::Word, false);
            return;
        }
        if tok.is_newline() {
            self.set_state(true, false);
            return;
        }
        if self.at_stmt_start && tok.is_op(":") {
            self.pending_label_word = true;
            self.awaiting_param_open = false;
            self.set_state(false, false);
            return;
        }
        if tok.kind == PsTokenKind::Operator {
            self.advance_operator(tok);
            return;
        }
        self.advance_word(tokens, idx);
    }

    fn advance_word(&mut self, tokens: &[PsToken], idx: usize) {
        let tok = &tokens[idx];
        let after_attr = idx > 0 && tokens[idx - 1].is_op("]");
        self.awaiting_param_open = (self.at_stmt_start || after_attr) && tok.is_word_ci("param");
        let keeps_start =
            self.at_stmt_start && (tok.is_word_ci("return") || tok.is_word_ci("throw"));
        self.set_state(keeps_start, false);
    }

    fn advance_operator(&mut self, tok: &PsToken) {
        if matches!(tok.text.as_str(), "(" | "$(" | "@(") {
            if self.awaiting_param_open && tok.is_op("(") && self.paren_depth < 64 {
                self.param_depths |= 1u64 << self.paren_depth;
            }
            self.awaiting_param_open = false;
            self.paren_depth += 1;
            self.set_state(true, false);
            return;
        }
        self.awaiting_param_open = false;
        if tok.is_op(")") {
            self.paren_depth = self.paren_depth.saturating_sub(1);
            let closed_param =
                self.paren_depth < 64 && (self.param_depths & (1u64 << self.paren_depth)) != 0;
            if closed_param {
                self.param_depths &= !(1u64 << self.paren_depth);
            }
            self.set_state(closed_param, false);
            return;
        }
        let is_pipe = tok.text == "|";
        let at_start = is_pipe || STMT_START_OPERATORS.contains(&tok.text.as_str());
        self.set_state(at_start, is_pipe);
    }

    fn set_state(&mut self, at_stmt_start: bool, after_pipe: bool) {
        self.at_stmt_start = at_stmt_start;
        self.after_pipe = after_pipe;
    }
}

pub(crate) fn is_foreach_loop(
    tokens: &[PsToken],
    idx: usize,
    end: usize,
    after_pipe: bool,
) -> bool {
    if after_pipe {
        return false;
    }
    let mut pos = idx + 1;
    while pos < end && tokens[pos].kind == PsTokenKind::DashWord {
        pos += 1;
    }
    pos = skip_newlines(tokens, pos, end);
    pos < end && tokens[pos].is_op("(")
}

pub(crate) fn expect_delim_block(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    end: usize,
    open_op: &str,
) -> Option<(usize, usize)> {
    let open = skip_newlines(tokens, start, end);
    if open >= end || !tokens[open].is_op(open_op) {
        return None;
    }
    let close = match_close[open].filter(|&c| c < end)?;
    Some((open, close))
}

pub(crate) fn find_do_closer_index(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    do_idx: usize,
    end: usize,
) -> Option<(usize, usize)> {
    let (open_brace, close_brace) = expect_delim_block(tokens, match_close, do_idx + 1, end, "{")?;
    let after = skip_newlines(tokens, close_brace + 1, end);
    let closer_idx = if after < end
        && (tokens[after].is_word_ci("while") || tokens[after].is_word_ci("until"))
    {
        after
    } else {
        close_brace
    };
    Some((open_brace, closer_idx))
}

pub(crate) fn find_switch_body_open(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    switch_idx: usize,
    end: usize,
) -> Option<usize> {
    let mut pos = switch_idx + 1;
    while pos < end {
        if tokens[pos].is_op("{") {
            return Some(pos);
        }
        pos = step_switch_header(tokens, match_close, pos, end)?;
    }
    None
}

fn step_switch_header(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    pos: usize,
    end: usize,
) -> Option<usize> {
    let tok = &tokens[pos];
    if tok.is_newline() {
        return Some(pos + 1);
    }
    if tok.kind == PsTokenKind::DashWord {
        let next = pos + 1;
        let skip_file_arg = tok.is_dash_ci("-file")
            && next < end
            && !tokens[next].is_op("{")
            && !tokens[next].is_op("(");
        return Some(next + usize::from(skip_file_arg));
    }
    if tok.is_op("(") {
        return match_close[pos].filter(|&c| c < end).map(|c| c + 1);
    }
    None
}

pub(crate) struct SwitchClause {
    pub(crate) is_default: bool,
    pub(crate) action_open: usize,
}

pub(crate) fn collect_switch_clauses(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    body_open: usize,
    body_end: usize,
) -> Vec<SwitchClause> {
    let mut clauses = Vec::new();
    let mut pos = body_open + 1;
    while pos < body_end {
        if tokens[pos].is_newline() || tokens[pos].is_op(";") {
            pos += 1;
            continue;
        }
        let cond_start = pos;
        let is_default = tokens[cond_start].is_word_ci("default");
        if tokens[pos].is_op("{") {
            let Some(cond_close) = match_close[pos] else {
                break;
            };
            pos = skip_newlines(tokens, cond_close + 1, body_end);
        } else {
            pos = advance_switch_condition(tokens, match_close, pos, body_end);
        }
        if pos < body_end && tokens[pos].is_op("{") {
            let Some(action_close) = match_close[pos] else {
                break;
            };
            if action_close < body_end {
                clauses.push(SwitchClause {
                    is_default,
                    action_open: pos,
                });
                pos = action_close + 1;
                continue;
            }
        }
        pos += 1;
    }
    clauses
}

fn advance_switch_condition(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    body_end: usize,
) -> usize {
    let mut pos = start;
    while pos < body_end {
        if tokens[pos].is_op("{") || tokens[pos].is_op(";") {
            return pos;
        }
        if tokens[pos].is_newline() {
            let next = skip_newlines(tokens, pos + 1, body_end);
            if next < body_end && tokens[next].is_op("{") {
                return next;
            }
            return pos + 1;
        }
        if let Some(close) = match_close[pos]
            && close < body_end
        {
            pos = close + 1;
            continue;
        }
        pos += 1;
    }
    body_end
}

struct PendingTernary {
    idx: usize,
    saw_newline_after_expr: bool,
}

pub(crate) fn build_ternary_questions(tokens: &[PsToken]) -> Vec<bool> {
    let mut is_ternary = vec![false; tokens.len()];
    let mut frames: Vec<Vec<PendingTernary>> = vec![Vec::new()];
    let mut stmt_state = StmtState::new();
    for (idx, tok) in tokens.iter().enumerate() {
        step_ternary_token(tok, idx, &stmt_state, &mut frames, &mut is_ternary);
        stmt_state.advance(tokens, idx);
    }
    is_ternary
}

fn step_ternary_token(
    tok: &PsToken,
    idx: usize,
    stmt_state: &StmtState,
    frames: &mut Vec<Vec<PendingTernary>>,
    is_ternary: &mut [bool],
) {
    if tok.is_newline() {
        if let Some(frame) = frames.last_mut() {
            retain_questions_across_newline(frame, idx);
        }
        return;
    }
    if tok.kind == PsTokenKind::Operator {
        step_ternary_operator(&tok.text, idx, stmt_state.at_stmt_start, frames, is_ternary);
    }
}

fn step_ternary_operator(
    op: &str,
    idx: usize,
    at_stmt_start: bool,
    frames: &mut Vec<Vec<PendingTernary>>,
    is_ternary: &mut [bool],
) {
    match op {
        "(" | "$(" | "@(" | "{" | "@{" | "[" => frames.push(Vec::new()),
        ")" | "}" | "]" => close_ternary_frame(frames),
        ";" => clear_top_frame(frames),
        "?" if !at_stmt_start => push_pending_ternary(frames, idx),
        ":" => resolve_pending_ternary(frames, is_ternary),
        _ => {}
    }
}

fn close_ternary_frame(frames: &mut Vec<Vec<PendingTernary>>) {
    if frames.len() > 1 {
        frames.pop();
    } else {
        frames[0].clear();
    }
}

fn clear_top_frame(frames: &mut [Vec<PendingTernary>]) {
    if let Some(frame) = frames.last_mut() {
        frame.clear();
    }
}

fn push_pending_ternary(frames: &mut [Vec<PendingTernary>], idx: usize) {
    if let Some(frame) = frames.last_mut() {
        frame.push(PendingTernary {
            idx,
            saw_newline_after_expr: false,
        });
    }
}

fn resolve_pending_ternary(frames: &mut [Vec<PendingTernary>], is_ternary: &mut [bool]) {
    if let Some(pending) = frames.last_mut().and_then(Vec::pop) {
        is_ternary[pending.idx] = true;
    }
}

fn retain_questions_across_newline(frame: &mut Vec<PendingTernary>, newline_idx: usize) {
    frame.retain_mut(|q| {
        if newline_idx == q.idx + 1 {
            return true;
        }
        if q.saw_newline_after_expr {
            return false;
        }
        q.saw_newline_after_expr = true;
        true
    });
}

fn count_decisions_in_range(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    ternary_questions: &[bool],
    start: usize,
    end: usize,
    skip: &SkipIndex,
) -> u32 {
    let mut total = 0u32;
    let mut stmt_state = StmtState::new();
    let mut do_closers: HashSet<usize> = HashSet::new();
    let mut idx = start;
    while idx < end {
        if let Some(skip_end) = skip.skip_end(idx) {
            idx = skip_end + 1;
            stmt_state = StmtState::new();
            continue;
        }
        let tok = &tokens[idx];
        total += count_token_decision(
            tokens,
            match_close,
            ternary_questions,
            idx,
            end,
            &stmt_state,
            &mut do_closers,
        );
        for sub in &tok.sub_tokens {
            let sub_matches = build_matching_delims(sub);
            let sub_ternaries = build_ternary_questions(sub);
            total += count_decisions_in_range(
                sub,
                &sub_matches,
                &sub_ternaries,
                0,
                sub.len(),
                &SkipIndex::empty(),
            );
        }
        stmt_state.advance(tokens, idx);
        idx += 1;
    }
    total
}

const DECISION_DASH_OPS: &[&str] = &["-and", "-or", "-xor"];
const PIPELINE_CHAIN_OPS: &[&str] = &["&&", "||"];
const NULL_COALESCE_OPS: &[&str] = &["??", "??="];
const SINGLE_DECISION_KEYWORDS: &[&str] = &["if", "elseif", "for", "catch", "trap"];

pub(crate) fn is_null_coalesce_lhs(tokens: &[PsToken], idx: usize) -> bool {
    let Some(prev) = idx.checked_sub(1).and_then(|i| tokens.get(i)) else {
        return false;
    };
    match prev.kind {
        PsTokenKind::Variable | PsTokenKind::Number | PsTokenKind::String => true,
        PsTokenKind::Operator => matches!(prev.text.as_str(), ")" | "]"),
        PsTokenKind::Word => {
            idx >= 2 && (tokens[idx - 2].is_op(".") || tokens[idx - 2].is_op("::"))
        }
        PsTokenKind::DashWord | PsTokenKind::Newline => false,
    }
}

fn count_token_decision(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    ternary_questions: &[bool],
    idx: usize,
    end: usize,
    stmt_state: &StmtState,
    do_closers: &mut HashSet<usize>,
) -> u32 {
    let tok = &tokens[idx];
    if is_expression_decision_token(tokens, ternary_questions, idx) {
        return 1;
    }
    if !stmt_state.at_stmt_start || tok.kind != PsTokenKind::Word || tok.has_escape {
        return 0;
    }
    count_stmt_keyword_decision(tokens, match_close, idx, end, stmt_state, do_closers)
}

fn is_expression_decision_token(
    tokens: &[PsToken],
    ternary_questions: &[bool],
    idx: usize,
) -> bool {
    let tok = &tokens[idx];
    DECISION_DASH_OPS.iter().any(|op| tok.is_dash_ci(op))
        || PIPELINE_CHAIN_OPS.iter().any(|op| tok.is_op(op))
        || (NULL_COALESCE_OPS.iter().any(|op| tok.is_op(op)) && is_null_coalesce_lhs(tokens, idx))
        || ternary_questions[idx]
}

fn count_stmt_keyword_decision(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    idx: usize,
    end: usize,
    stmt_state: &StmtState,
    do_closers: &mut HashSet<usize>,
) -> u32 {
    let tok = &tokens[idx];
    if tok.is_word_ci("switch") {
        return count_switch_decisions(tokens, match_close, idx, end);
    }
    if tok.is_word_ci("do") {
        if let Some((_, closer_idx)) = find_do_closer_index(tokens, match_close, idx, end) {
            do_closers.insert(closer_idx);
        }
        return 1;
    }
    if tok.is_word_ci("while") || tok.is_word_ci("until") {
        return if do_closers.remove(&idx) {
            0
        } else {
            u32::from(tok.is_word_ci("while"))
        };
    }
    if tok.is_word_ci("foreach") {
        return u32::from(is_foreach_loop(tokens, idx, end, stmt_state.after_pipe));
    }
    u32::from(SINGLE_DECISION_KEYWORDS.iter().any(|kw| tok.is_word_ci(kw)))
}

fn count_switch_decisions(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    idx: usize,
    end: usize,
) -> u32 {
    let Some(body_open) = find_switch_body_open(tokens, match_close, idx, end) else {
        return 0;
    };
    let Some(body_end) = match_close[body_open].filter(|&b| b < end) else {
        return 0;
    };
    collect_switch_clauses(tokens, match_close, body_open, body_end)
        .into_iter()
        .filter(|clause| !clause.is_default)
        .count() as u32
}
