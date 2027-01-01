mod cognitive;
#[cfg(test)]
mod tests;

use std::collections::{BTreeSet, HashMap};

use codeint_model::language::Function;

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
            let tok = &tokens[idx];
            if tok.is_newline() || tok.is_op(";") {
                idx += 1;
                continue;
            }
            if tok.is_op("[")
                && let Some(close) = self.match_close[idx]
                && !tokens.get(close + 1).is_some_and(|next| next.is_op("::"))
            {
                idx = close + 1;
                continue;
            }
            if tok.is_word_ci("param") {
                let open = skip_newlines(tokens, idx + 1, tokens.len());
                if open < tokens.len()
                    && tokens[open].is_op("(")
                    && let Some(close) = self.match_close[open]
                {
                    idx = close + 1;
                    continue;
                }
            }
            return true;
        }
        false
    }
}

pub(crate) struct SkipIndex {
    skip_end: Vec<Option<usize>>,
}

impl SkipIndex {
    fn from_ranges(ranges: impl IntoIterator<Item = (usize, usize)>, len: usize) -> Self {
        let mut skip_end = vec![None; len];
        for (start, end) in ranges {
            if let Some(slot) = skip_end.get_mut(start) {
                *slot = (*slot).max(Some(end));
            }
        }
        Self { skip_end }
    }

    pub(crate) fn empty() -> Self {
        Self {
            skip_end: Vec::new(),
        }
    }

    pub(crate) fn skip_end(&self, idx: usize) -> Option<usize> {
        self.skip_end.get(idx).copied().flatten()
    }
}

fn count_uncovered_lines(
    sorted_lines: &[u32],
    range_start: u32,
    range_end: u32,
    excluded: &[(u32, u32)],
) -> u32 {
    let lo = sorted_lines.partition_point(|&line| line < range_start);
    let hi = sorted_lines.partition_point(|&line| line <= range_end);
    let slice = &sorted_lines[lo..hi];
    if excluded.is_empty() {
        return slice.len() as u32;
    }
    let mut intervals = excluded.to_vec();
    intervals.sort_unstable();
    let mut count = 0u32;
    let mut excl_idx = 0usize;
    for &line in slice {
        while excl_idx < intervals.len() && intervals[excl_idx].1 < line {
            excl_idx += 1;
        }
        if excl_idx >= intervals.len() || line < intervals[excl_idx].0 {
            count += 1;
        }
    }
    count
}

pub(crate) fn build_matching_delims(tokens: &[PsToken]) -> Vec<Option<usize>> {
    let mut matches = vec![None; tokens.len()];
    let mut stack: Vec<(u8, usize)> = Vec::new();
    for (idx, tok) in tokens.iter().enumerate() {
        if tok.kind != PsTokenKind::Operator {
            continue;
        }
        match tok.text.as_str() {
            "(" | "$(" | "@(" => stack.push((b'(', idx)),
            "{" | "@{" => stack.push((b'{', idx)),
            "[" => stack.push((b'[', idx)),
            ")" | "}" | "]" => {
                let expected = match tok.text.as_str() {
                    ")" => b'(',
                    "}" => b'{',
                    _ => b'[',
                };
                if let Some(&(open_kind, open_idx)) = stack.last()
                    && open_kind == expected
                {
                    stack.pop();
                    matches[open_idx] = Some(idx);
                }
            }
            _ => {}
        }
    }
    matches
}

pub(crate) fn extract(tokens: &[PsToken], code_lines: &BTreeSet<u32>) -> ExtractedFunctions {
    let match_close = build_matching_delims(tokens);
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

    let mut paired: Vec<(Function, Option<(usize, usize)>)> = spans
        .iter()
        .map(|span| {
            (
                build_named_function(tokens, &match_close, &sorted_lines, &fn_skip, span),
                Some((span.decl_start, span.body_end + 1)),
            )
        })
        .collect();

    if let Some(script_fn) =
        build_script_function(tokens, &match_close, &sorted_lines, &top_excluded, &fn_skip)
    {
        paired.push((script_fn, None));
    }

    paired.sort_by_key(|(f, _)| (f.line, f.end_line));
    let (functions, raw_token_spans): (Vec<_>, Vec<_>) = paired.into_iter().unzip();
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
        span.body_start + 1,
        span.body_end,
        skip,
    );
    let cognitive_complexity = cognitive::score_range(
        tokens,
        match_close,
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
    sorted_lines: &[u32],
    excluded: &[(u32, u32)],
    skip: &SkipIndex,
) -> Option<Function> {
    let (first_line, last_line) = top_level_line_bounds(tokens, skip)?;
    let source_lines = count_uncovered_lines(sorted_lines, 0, u32::MAX, excluded);
    let decision_points = count_decisions_in_range(tokens, match_close, 0, tokens.len(), skip);
    let cognitive_complexity =
        cognitive::score_range(tokens, match_close, 0, tokens.len(), skip, None);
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

fn top_level_line_bounds(tokens: &[PsToken], skip: &SkipIndex) -> Option<(u32, u32)> {
    let mut first: Option<u32> = None;
    let mut last = 0u32;
    let mut idx = 0usize;
    while idx < tokens.len() {
        if let Some(end) = skip.skip_end(idx) {
            idx = end + 1;
            continue;
        }
        let tok = &tokens[idx];
        if !tok.is_newline() {
            first.get_or_insert(tok.line);
            last = last.max(tok.end_line);
        }
        idx += 1;
    }
    first.map(|start| (start, last.max(start)))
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
    let mut idx = start;
    while idx < end {
        if stmt_state.at_stmt_start {
            if let Some(span) = try_parse_function_at(tokens, match_close, idx, end) {
                direct_children.push((span.start_line, span.end_line));
                idx = record_callable_and_descend(tokens, match_close, span, spans, type_spans);
                stmt_state = StmtState::new();
                continue;
            }
            if let Some((ts, class_name, body_open)) =
                try_parse_class_at(tokens, match_close, idx, end)
            {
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
                idx = next_idx;
                stmt_state = StmtState::new();
                continue;
            }
            if let Some(ts) = try_parse_enum_at(tokens, match_close, idx, end) {
                let next_idx = ts.body_end + 1;
                direct_children.push((ts.start_line, ts.end_line));
                type_spans.push(ts);
                idx = next_idx;
                stmt_state = StmtState::new();
                continue;
            }
        }
        stmt_state.advance(tokens, idx);
        idx += 1;
    }
    direct_children
}

fn try_parse_function_at(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    idx: usize,
    end: usize,
) -> Option<FunctionSpan> {
    let first = tokens.get(idx)?;
    if !(first.is_word_ci("function")
        || first.is_word_ci("filter")
        || first.is_word_ci("workflow")
        || first.is_word_ci("configuration"))
    {
        return None;
    }
    let (name, mut pos) = parse_callable_name(tokens, idx + 1, end)?;
    pos = skip_newlines(tokens, pos, end);
    if pos < end && tokens[pos].is_op("(") {
        let close_paren = match_close[pos]?;
        if close_paren >= end {
            return None;
        }
        pos = skip_newlines(tokens, close_paren + 1, end);
    }
    if pos >= end || !tokens[pos].is_op("{") {
        return None;
    }
    let body_end = match_close[pos]?;
    if body_end >= end {
        return None;
    }
    Some(FunctionSpan {
        decl_start: idx,
        body_start: pos,
        body_end,
        start_line: tokens[idx].line,
        end_line: tokens[body_end].end_line,
        name,
        excluded_lines: Vec::new(),
    })
}

fn parse_callable_name(tokens: &[PsToken], idx: usize, end: usize) -> Option<(String, usize)> {
    let first = tokens.get(idx)?;
    if idx >= end || first.kind != PsTokenKind::Word {
        return None;
    }
    if idx + 2 < end && tokens[idx + 1].is_op(":") && tokens[idx + 2].kind == PsTokenKind::Word {
        let scoped = format!("{}:{}", first.text, tokens[idx + 2].text);
        return Some((scoped, idx + 3));
    }
    Some((first.text.clone(), idx + 1))
}

fn try_parse_class_at(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    idx: usize,
    end: usize,
) -> Option<(TypeSpan, String, usize)> {
    if !tokens.get(idx)?.is_word_ci("class") {
        return None;
    }
    let name_idx = skip_newlines(tokens, idx + 1, end);
    let name_tok = tokens.get(name_idx)?;
    if name_idx >= end || name_tok.kind != PsTokenKind::Word {
        return None;
    }
    let class_name = name_tok.text.clone();
    let mut pos = name_idx + 1;
    while pos < end {
        let tok = &tokens[pos];
        if tok.is_op("{") {
            let body_end = match_close[pos]?;
            if body_end >= end {
                return None;
            }
            return Some((
                TypeSpan {
                    decl_start: idx,
                    body_end,
                    start_line: tokens[idx].line,
                    end_line: tokens[body_end].end_line,
                },
                class_name,
                pos,
            ));
        }
        if tok.is_op(";") {
            return None;
        }
        if tok.is_op("[")
            && let Some(close) = match_close[pos]
        {
            pos = close + 1;
            continue;
        }
        pos += 1;
    }
    None
}

fn try_parse_enum_at(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    idx: usize,
    end: usize,
) -> Option<TypeSpan> {
    if !tokens.get(idx)?.is_word_ci("enum") {
        return None;
    }
    let name_idx = skip_newlines(tokens, idx + 1, end);
    if name_idx >= end || tokens[name_idx].kind != PsTokenKind::Word {
        return None;
    }
    let open = skip_newlines(tokens, name_idx + 1, end);
    if open >= end || !tokens[open].is_op("{") {
        return None;
    }
    let body_end = match_close[open]?;
    if body_end >= end {
        return None;
    }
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
    let mut pos = member_start;
    while pos < end {
        if tokens[pos].is_newline() {
            pos += 1;
            continue;
        }
        if tokens[pos].is_op("[") {
            let close = match_close[pos]?;
            if close >= end {
                return None;
            }
            pos = close + 1;
            continue;
        }
        if tokens[pos].is_word_ci("hidden") || tokens[pos].is_word_ci("static") {
            pos += 1;
            continue;
        }
        break;
    }
    if pos >= end || tokens[pos].kind != PsTokenKind::Word {
        return None;
    }
    let method_name = &tokens[pos].text;
    pos = skip_newlines(tokens, pos + 1, end);
    if pos >= end || !tokens[pos].is_op("(") {
        return None;
    }
    let close_paren = match_close[pos]?;
    if close_paren >= end {
        return None;
    }
    pos = skip_newlines(tokens, close_paren + 1, end);
    if pos >= end || !tokens[pos].is_op("{") {
        return None;
    }
    let body_end = match_close[pos]?;
    if body_end >= end {
        return None;
    }
    Some(FunctionSpan {
        decl_start: member_start,
        body_start: pos,
        body_end,
        start_line: tokens[member_start].line,
        end_line: tokens[body_end].end_line,
        name: format!("{class_name}.{method_name}"),
        excluded_lines: Vec::new(),
    })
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
}

impl StmtState {
    pub(crate) fn new() -> Self {
        Self {
            at_stmt_start: true,
            after_pipe: false,
            pending_label_word: false,
        }
    }

    pub(crate) fn advance(&mut self, tokens: &[PsToken], idx: usize) {
        let tok = &tokens[idx];
        if self.pending_label_word {
            self.pending_label_word = false;
            self.at_stmt_start = tok.kind == PsTokenKind::Word;
            self.after_pipe = false;
            return;
        }
        if tok.is_newline() {
            self.at_stmt_start = true;
            self.after_pipe = false;
            return;
        }
        if self.at_stmt_start && tok.is_op(":") {
            self.pending_label_word = true;
            self.at_stmt_start = false;
            self.after_pipe = false;
            return;
        }
        if tok.kind == PsTokenKind::Operator {
            match tok.text.as_str() {
                "|" => {
                    self.at_stmt_start = true;
                    self.after_pipe = true;
                }
                ";" | "{" | "}" | "(" | "$(" | "@(" | "&&" | "||" | "=" | "+=" | "-=" | "*="
                | "/=" | "%=" | "??=" => {
                    self.at_stmt_start = true;
                    self.after_pipe = false;
                }
                _ => {
                    self.at_stmt_start = false;
                    self.after_pipe = false;
                }
            }
            return;
        }
        if self.at_stmt_start && (tok.is_word_ci("return") || tok.is_word_ci("throw")) {
            self.at_stmt_start = true;
            self.after_pipe = false;
            return;
        }
        self.at_stmt_start = false;
        self.after_pipe = false;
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

pub(crate) fn find_do_closer_index(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    do_idx: usize,
    end: usize,
) -> Option<(usize, usize)> {
    let open_brace = skip_newlines(tokens, do_idx + 1, end);
    if open_brace >= end || !tokens[open_brace].is_op("{") {
        return None;
    }
    let close_brace = match_close[open_brace]?;
    if close_brace >= end {
        return None;
    }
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
        if tokens[pos].is_newline() {
            pos += 1;
            continue;
        }
        if tokens[pos].kind == PsTokenKind::DashWord {
            let is_file_flag = tokens[pos].is_dash_ci("-file");
            pos += 1;
            if is_file_flag && pos < end && !tokens[pos].is_op("{") && !tokens[pos].is_op("(") {
                pos += 1;
            }
            continue;
        }
        if tokens[pos].is_op("(") {
            let close = match_close[pos]?;
            if close >= end {
                return None;
            }
            pos = close + 1;
            continue;
        }
        if tokens[pos].is_op("{") {
            return Some(pos);
        }
        return None;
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

pub(crate) fn is_ternary_question(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    q_idx: usize,
    end: usize,
    at_stmt_start: bool,
) -> bool {
    if at_stmt_start {
        return false;
    }
    let mut pos = q_idx + 1;
    let mut saw_newline_after_expr = false;
    while pos < end {
        let tok = &tokens[pos];
        if tok.is_op(":") {
            return true;
        }
        if tok.is_op(";") || tok.is_op(")") || tok.is_op("}") || tok.is_op("]") {
            return false;
        }
        if tok.is_newline() {
            if pos == q_idx + 1 {
                pos += 1;
                continue;
            }
            if saw_newline_after_expr {
                return false;
            }
            saw_newline_after_expr = true;
            pos += 1;
            continue;
        }
        if let Some(close) = match_close[pos]
            && close < end
        {
            pos = close + 1;
            continue;
        }
        pos += 1;
    }
    false
}

fn count_decisions_in_range(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    end: usize,
    skip: &SkipIndex,
) -> u32 {
    let mut total = 0u32;
    let mut stmt_state = StmtState::new();
    let mut do_closers: HashMap<usize, ()> = HashMap::new();
    let mut idx = start;
    while idx < end {
        if let Some(skip_end) = skip.skip_end(idx) {
            idx = skip_end + 1;
            stmt_state = StmtState::new();
            continue;
        }
        let tok = &tokens[idx];
        total += count_token_decision(tokens, match_close, idx, end, &stmt_state, &mut do_closers);
        for sub in &tok.sub_tokens {
            let sub_matches = build_matching_delims(sub);
            total += count_decisions_in_range(sub, &sub_matches, 0, sub.len(), &SkipIndex::empty());
        }
        stmt_state.advance(tokens, idx);
        idx += 1;
    }
    total
}

fn count_token_decision(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    idx: usize,
    end: usize,
    stmt_state: &StmtState,
    do_closers: &mut HashMap<usize, ()>,
) -> u32 {
    let tok = &tokens[idx];
    if tok.is_dash_ci("-and") || tok.is_dash_ci("-or") || tok.is_dash_ci("-xor") {
        return 1;
    }
    if tok.is_op("&&") || tok.is_op("||") || tok.is_op("??") || tok.is_op("??=") {
        return 1;
    }
    if tok.is_op("?")
        && is_ternary_question(tokens, match_close, idx, end, stmt_state.at_stmt_start)
    {
        return 1;
    }
    if !stmt_state.at_stmt_start || tok.kind != PsTokenKind::Word || tok.has_escape {
        return 0;
    }
    if tok.is_word_ci("switch") {
        if let Some(body_open) = find_switch_body_open(tokens, match_close, idx, end)
            && let Some(body_end) = match_close[body_open]
            && body_end < end
        {
            return collect_switch_clauses(tokens, match_close, body_open, body_end)
                .into_iter()
                .filter(|clause| !clause.is_default)
                .count() as u32;
        }
        return 0;
    }
    if tok.is_word_ci("do") {
        if let Some((_, closer_idx)) = find_do_closer_index(tokens, match_close, idx, end) {
            do_closers.insert(closer_idx, ());
        }
        return 1;
    }
    if tok.is_word_ci("while") || tok.is_word_ci("until") {
        if do_closers.remove(&idx).is_some() {
            return 0;
        }
        return u32::from(tok.is_word_ci("while"));
    }
    if tok.is_word_ci("foreach") {
        return u32::from(is_foreach_loop(tokens, idx, end, stmt_state.after_pipe));
    }
    if tok.is_word_ci("if")
        || tok.is_word_ci("elseif")
        || tok.is_word_ci("for")
        || tok.is_word_ci("catch")
        || tok.is_word_ci("trap")
    {
        return 1;
    }
    0
}
