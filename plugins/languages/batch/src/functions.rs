mod cognitive;
#[cfg(test)]
mod tests;

use std::collections::{BTreeSet, HashSet};

use codeint_model::language::Function;

use crate::lexer::{BatchToken, BatchTokenKind};

#[derive(Clone, Debug)]
pub(crate) struct SubroutineSpan {
    pub(crate) decl_start: usize,
    pub(crate) body_end: usize,
    pub(crate) start_line: u32,
    pub(crate) end_line: u32,
    pub(crate) name: String,
}

pub(crate) struct ExtractedBatchFunctions {
    pub(crate) functions: Vec<Function>,
    pub(crate) raw_token_spans: Vec<Option<(usize, usize)>>,
}

pub(crate) struct SpanSkipMap {
    skip_to: Vec<Option<usize>>,
}

impl SpanSkipMap {
    fn from_spans(spans: &[SubroutineSpan], len: usize) -> Self {
        let mut skip_to = vec![None; len];
        for span in spans {
            if let Some(slot) = skip_to.get_mut(span.decl_start) {
                *slot = (*slot).max(Some(span.body_end));
            }
        }
        Self { skip_to }
    }

    pub(crate) fn skip_end(&self, idx: usize) -> Option<usize> {
        self.skip_to.get(idx).copied().flatten()
    }
}

pub(crate) fn extract(
    tokens: &[BatchToken],
    code_lines: &BTreeSet<u32>,
) -> ExtractedBatchFunctions {
    let spans = discover_subroutines(tokens);
    let skip_map = SpanSkipMap::from_spans(&spans, tokens.len());
    let sorted_lines: Vec<u32> = code_lines.iter().copied().collect();

    let mut paired: Vec<(Function, Option<(usize, usize)>)> = spans
        .iter()
        .map(|span| {
            let fn_model = build_subroutine_function(tokens, &sorted_lines, span);
            (fn_model, Some((span.decl_start, span.body_end + 1)))
        })
        .collect();

    if let Some(script_fn) = build_script_function(tokens, &sorted_lines, &spans, &skip_map) {
        paired.push((script_fn, None));
    }

    paired.sort_by_key(|(func, _)| (func.line, func.end_line));
    let (functions, raw_token_spans) = paired.into_iter().unzip();
    ExtractedBatchFunctions {
        functions,
        raw_token_spans,
    }
}

fn discover_subroutines(tokens: &[BatchToken]) -> Vec<SubroutineSpan> {
    let called_labels = collect_called_labels(tokens);
    if called_labels.is_empty() {
        return Vec::new();
    }

    let mut seen_decls: HashSet<String> = HashSet::new();
    let mut sub_starts: Vec<(usize, String)> = Vec::new();
    for (idx, tok) in tokens.iter().enumerate() {
        if tok.kind != BatchTokenKind::Label || tok.paren_depth != 0 {
            continue;
        }
        let lower = tok.text.to_ascii_lowercase();
        if lower == ":eof" || !called_labels.contains(&lower) {
            continue;
        }
        if seen_decls.insert(lower) {
            sub_starts.push((idx, tok.text.clone()));
        }
    }

    let mut spans = Vec::with_capacity(sub_starts.len());
    for (pos, &(decl_start, ref name)) in sub_starts.iter().enumerate() {
        let hard_limit = sub_starts
            .get(pos + 1)
            .map_or(tokens.len(), |&(next_idx, _)| next_idx);
        let body_end = find_subroutine_end(tokens, decl_start, hard_limit);
        let start_line = tokens[decl_start].line;
        let end_line = tokens[decl_start..=body_end]
            .iter()
            .filter(|t| !t.is_newline())
            .map(|t| t.end_line)
            .max()
            .unwrap_or(start_line);
        spans.push(SubroutineSpan {
            decl_start,
            body_end,
            start_line,
            end_line,
            name: name.clone(),
        });
    }
    spans
}

fn collect_called_labels(tokens: &[BatchToken]) -> HashSet<String> {
    let mut called = HashSet::new();
    for idx in 0..tokens.len() {
        let tok = &tokens[idx];
        if !tok.cmd_start || !tok.is_keyword("call") {
            continue;
        }
        if let Some(target) = tokens.get(idx + 1)
            && target.kind == BatchTokenKind::Word
            && !target.has_quotes
            && target.text.starts_with(':')
            && target.text.len() > 1
            && !target.text.starts_with("::")
        {
            let lower = target.text.to_ascii_lowercase();
            if lower != ":eof" {
                called.insert(lower);
            }
        }
    }
    called
}

fn find_subroutine_end(tokens: &[BatchToken], decl_start: usize, hard_limit: usize) -> usize {
    let mut local_goto_targets: HashSet<String> = HashSet::new();
    let mut last_non_newline = decl_start;
    let mut line_conditional = false;
    let mut idx = decl_start + 1;

    while idx < hard_limit {
        let tok = &tokens[idx];
        if tok.is_newline() {
            line_conditional = false;
            idx += 1;
            continue;
        }
        last_non_newline = idx;
        if tok.paren_depth == 0 {
            if (tok.cmd_start && (tok.is_keyword("if") || tok.is_keyword("for")))
                || tok.is_op("&&")
                || tok.is_op("||")
            {
                line_conditional = true;
            } else if tok.is_op("&") {
                line_conditional = false;
            }
        }

        if tok.cmd_start
            && tok.is_keyword("goto")
            && let Some(target) = tokens.get(idx + 1)
            && target.kind == BatchTokenKind::Word
        {
            let normalized = normalize_label_target(&target.text);
            if normalized != ":eof" {
                local_goto_targets.insert(normalized);
            } else if tok.paren_depth == 0 && !line_conditional {
                let stmt_end = advance_to_stmt_end(tokens, idx, hard_limit);
                if !next_is_local_label(tokens, stmt_end + 1, hard_limit, &local_goto_targets) {
                    return stmt_end;
                }
                last_non_newline = stmt_end;
                idx = stmt_end + 1;
                continue;
            }
        }

        if tok.cmd_start && tok.is_keyword("exit") && tok.paren_depth == 0 && !line_conditional {
            let stmt_end = advance_to_stmt_end(tokens, idx, hard_limit);
            if !next_is_local_label(tokens, stmt_end + 1, hard_limit, &local_goto_targets) {
                return stmt_end;
            }
            last_non_newline = stmt_end;
            idx = stmt_end + 1;
            continue;
        }

        idx += 1;
    }

    last_non_newline
}

fn advance_to_stmt_end(tokens: &[BatchToken], start: usize, limit: usize) -> usize {
    let mut end = start;
    let mut idx = start + 1;
    while idx < limit {
        let tok = &tokens[idx];
        if tok.is_newline() || tok.is_op("&") || tok.is_op("&&") || tok.is_op("||") {
            break;
        }
        end = idx;
        idx += 1;
    }
    end
}

fn next_is_local_label(
    tokens: &[BatchToken],
    mut idx: usize,
    limit: usize,
    local_goto_targets: &HashSet<String>,
) -> bool {
    while idx < limit && tokens[idx].is_newline() {
        idx += 1;
    }
    if let Some(tok) = tokens.get(idx)
        && idx < limit
        && tok.kind == BatchTokenKind::Label
    {
        return local_goto_targets.contains(&tok.text.to_ascii_lowercase());
    }
    false
}

pub(crate) fn normalize_label_target(raw: &str) -> String {
    let trimmed = raw.trim_matches('"');
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with(':') {
        lower
    } else {
        format!(":{lower}")
    }
}

fn build_subroutine_function(
    tokens: &[BatchToken],
    sorted_lines: &[u32],
    span: &SubroutineSpan,
) -> Function {
    let source_lines = count_lines_in_range(sorted_lines, span.start_line, span.end_line);
    let empty_skip = SpanSkipMap {
        skip_to: Vec::new(),
    };
    let decision_points = count_decisions(tokens, span.decl_start, span.body_end + 1, &empty_skip);
    let cognitive_complexity = cognitive::score_range(
        tokens,
        span.decl_start,
        span.body_end + 1,
        &empty_skip,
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
    tokens: &[BatchToken],
    sorted_lines: &[u32],
    spans: &[SubroutineSpan],
    skip_map: &SpanSkipMap,
) -> Option<Function> {
    let (first_line, last_line) = top_level_bounds(tokens, skip_map)?;
    let excluded: Vec<(u32, u32)> = spans.iter().map(|s| (s.start_line, s.end_line)).collect();
    let source_lines = count_lines_excluding(sorted_lines, &excluded);
    let decision_points = count_decisions(tokens, 0, tokens.len(), skip_map);
    let cognitive_complexity = cognitive::score_range(tokens, 0, tokens.len(), skip_map, None);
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

fn top_level_bounds(tokens: &[BatchToken], skip_map: &SpanSkipMap) -> Option<(u32, u32)> {
    let mut first: Option<u32> = None;
    let mut last = 0u32;
    let mut idx = 0usize;
    while idx < tokens.len() {
        if let Some(end) = skip_map.skip_end(idx) {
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

fn count_lines_in_range(sorted_lines: &[u32], first: u32, last: u32) -> u32 {
    let from = sorted_lines.partition_point(|&line| line < first);
    let to = sorted_lines.partition_point(|&line| line <= last);
    to.saturating_sub(from) as u32
}

fn count_lines_excluding(sorted_lines: &[u32], excluded: &[(u32, u32)]) -> u32 {
    let mut count = 0u32;
    for &line in sorted_lines {
        if !excluded.iter().any(|&(s, e)| line >= s && line <= e) {
            count += 1;
        }
    }
    count
}

fn count_decisions(tokens: &[BatchToken], start: usize, end: usize, skip_map: &SpanSkipMap) -> u32 {
    let mut total = 0u32;
    let mut idx = start;
    while idx < end {
        if let Some(skip_end) = skip_map.skip_end(idx) {
            idx = skip_end + 1;
            continue;
        }
        let tok = &tokens[idx];
        if tok.is_op("&&")
            || tok.is_op("||")
            || (tok.cmd_start && (tok.is_keyword("if") || tok.is_keyword("for")))
        {
            total += 1;
        }
        idx += 1;
    }
    total
}
