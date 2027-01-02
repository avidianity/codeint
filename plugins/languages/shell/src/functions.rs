mod cognitive;
mod extent;

use std::collections::BTreeSet;

use codeint_model::language::Function;

use crate::dialect::ShellDialect;
use crate::lexer::{BlockRole, ShellToken, ShellTokenKind, is_case_terminator_op};

use extent::Extents;

#[derive(Clone, Debug)]
pub(crate) struct FunctionSpan {
    pub(crate) decl_start: usize,
    pub(crate) body_start: usize,
    pub(crate) body_end: usize,
    pub(crate) start_line: u32,
    pub(crate) end_line: u32,
    pub(crate) name: Option<String>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct StreamTokenSpan {
    pub(crate) stream_id: usize,
    pub(crate) start: usize,
    pub(crate) end: usize,
}

pub(crate) struct ExtractedFunctions {
    pub(crate) functions: Vec<Function>,
    pub(crate) raw_token_spans: Vec<Option<StreamTokenSpan>>,
    pub(crate) spans: Vec<FunctionSpan>,
}

struct StreamTree {
    stream_id: usize,
    spans: Vec<FunctionSpan>,
    index: SpanIndex,
    heredocs: HeredocEnds,
    children: Vec<Vec<StreamTree>>,
    sub_fn_ranges: Vec<(usize, (u32, u32))>,
}

impl StreamTree {
    fn build(tokens: &[ShellToken], dialect: ShellDialect, next_id: &mut usize) -> Self {
        let stream_id = *next_id;
        *next_id += 1;
        let mut spans = find_functions(tokens, dialect);
        let index = SpanIndex::new(&spans, tokens.len());
        let heredocs = HeredocEnds::new(tokens);
        for span in &mut spans {
            if let Some(end) = heredocs.max_in(span.decl_start, span.body_end) {
                span.end_line = span.end_line.max(end);
            }
        }
        let mut children = Vec::with_capacity(tokens.len());
        let mut sub_fn_ranges = Vec::new();
        for (tok_idx, tok) in tokens.iter().enumerate() {
            let sub_trees: Vec<StreamTree> = tok
                .sub_tokens
                .iter()
                .map(|sub| Self::build(sub, dialect, next_id))
                .collect();
            for sub_tree in &sub_trees {
                sub_tree.push_line_ranges(tok_idx, &mut sub_fn_ranges);
            }
            children.push(sub_trees);
        }
        Self {
            stream_id,
            spans,
            index,
            heredocs,
            children,
            sub_fn_ranges,
        }
    }

    fn push_line_ranges(&self, tok_idx: usize, out: &mut Vec<(usize, (u32, u32))>) {
        out.extend(
            self.spans
                .iter()
                .map(|span| (tok_idx, (span.start_line, span.end_line))),
        );
        out.extend(
            self.sub_fn_ranges
                .iter()
                .map(|&(_, range)| (tok_idx, range)),
        );
    }
}

#[derive(Clone, Copy)]
pub(crate) struct SpanSkip {
    pub(crate) next_idx: usize,
    pub(crate) next_is_cmd_pos: bool,
}

pub(crate) struct SpanIndex {
    skips: Vec<Option<SpanSkip>>,
}

impl SpanIndex {
    pub(crate) fn new<'a>(
        spans: impl IntoIterator<Item = &'a FunctionSpan>,
        token_count: usize,
    ) -> Self {
        let mut skips = vec![None; token_count];
        for span in spans {
            if let Some(slot) = skips.get_mut(span.decl_start) {
                *slot = Some(SpanSkip {
                    next_idx: span.body_end + 1,
                    next_is_cmd_pos: span.name.is_some(),
                });
            }
        }
        Self { skips }
    }

    pub(crate) fn skip_at(&self, idx: usize) -> Option<SpanSkip> {
        self.skips.get(idx).copied().flatten()
    }
}

struct HeredocEnds {
    ends: Vec<(usize, u32)>,
}

impl HeredocEnds {
    fn new(tokens: &[ShellToken]) -> Self {
        let mut ends = Vec::new();
        let mut pending = Vec::new();
        for (idx, tok) in tokens.iter().enumerate() {
            if tok.is_op("<<") || tok.is_op("<<-") {
                pending.push(idx);
            } else if tok.is_newline() {
                ends.extend(pending.drain(..).map(|op| (op, tok.end_line)));
            }
        }
        Self { ends }
    }

    fn end_for(&self, idx: usize) -> Option<u32> {
        self.ends
            .binary_search_by_key(&idx, |&(op, _)| op)
            .ok()
            .map(|pos| self.ends[pos].1)
    }

    fn max_in(&self, first: usize, last: usize) -> Option<u32> {
        let from = self.ends.partition_point(|&(op, _)| op < first);
        let to = self.ends.partition_point(|&(op, _)| op <= last);
        self.ends[from..to].iter().map(|&(_, end)| end).max()
    }
}

struct LineCounter {
    lines: Vec<u32>,
}

impl LineCounter {
    fn new(code_lines: &BTreeSet<u32>) -> Self {
        Self {
            lines: code_lines.iter().copied().collect(),
        }
    }

    fn count_outside(&self, first: u32, last: u32, mut excluded: Vec<(u32, u32)>) -> u32 {
        let from = self.lines.partition_point(|&line| line < first);
        let to = self.lines.partition_point(|&line| line <= last);
        let total = to.saturating_sub(from) as u32;
        if excluded.is_empty() || total == 0 {
            return total;
        }
        excluded.sort_unstable();
        let slice = &self.lines[from..to];
        let mut covered = 0u32;
        let mut pos = 0usize;
        for (start, end) in excluded {
            let (start, end) = (start.max(first), end.min(last));
            if start <= end {
                covered += count_in_range(slice, &mut pos, start, end);
            }
        }
        total - covered
    }
}

fn count_in_range(slice: &[u32], pos: &mut usize, start: u32, end: u32) -> u32 {
    while *pos < slice.len() && slice[*pos] < start {
        *pos += 1;
    }
    let start_pos = *pos;
    while *pos < slice.len() && slice[*pos] <= end {
        *pos += 1;
    }
    (*pos - start_pos) as u32
}

fn is_reserved_word(word: &str) -> bool {
    matches!(
        word,
        "if" | "then"
            | "elif"
            | "else"
            | "fi"
            | "for"
            | "in"
            | "do"
            | "done"
            | "while"
            | "until"
            | "select"
            | "case"
            | "esac"
            | "function"
            | "time"
            | "coproc"
            | "{"
            | "}"
            | "[["
            | "]]"
            | "!"
    )
}

pub(crate) fn extract(
    tokens: &[ShellToken],
    code_lines: &BTreeSet<u32>,
    dialect: ShellDialect,
) -> ExtractedFunctions {
    let mut next_id = 0usize;
    let root = StreamTree::build(tokens, dialect, &mut next_id);
    let counter = LineCounter::new(code_lines);
    let mut paired = Vec::new();
    collect_stream_functions(tokens, &root, &counter, &mut paired);
    if let Some(script_fn) = build_top_level_script_function(tokens, &counter, &root) {
        paired.push((script_fn, None));
    }
    paired.sort_by_key(|(f, _)| (f.line, f.end_line));
    let (functions, raw_token_spans): (Vec<_>, Vec<_>) = paired.into_iter().unzip();
    ExtractedFunctions {
        functions,
        raw_token_spans,
        spans: root.spans,
    }
}

fn collect_stream_functions(
    tokens: &[ShellToken],
    tree: &StreamTree,
    counter: &LineCounter,
    paired: &mut Vec<(Function, Option<StreamTokenSpan>)>,
) {
    let children = child_line_ranges(&tree.spans);
    for (span, mut child_ranges) in tree.spans.iter().zip(children) {
        let from = tree
            .sub_fn_ranges
            .partition_point(|&(idx, _)| idx < span.body_start);
        let to = tree
            .sub_fn_ranges
            .partition_point(|&(idx, _)| idx <= span.body_end);
        child_ranges.extend(tree.sub_fn_ranges[from..to].iter().map(|&(_, range)| range));
        paired.push((
            build_function(tokens, counter, tree, span, child_ranges),
            Some(StreamTokenSpan {
                stream_id: tree.stream_id,
                start: span.decl_start,
                end: span.body_end + 1,
            }),
        ));
    }
    for (tok, sub_trees) in tokens.iter().zip(&tree.children) {
        for (sub, sub_tree) in tok.sub_tokens.iter().zip(sub_trees) {
            collect_stream_functions(sub, sub_tree, counter, paired);
        }
    }
}

fn build_function(
    tokens: &[ShellToken],
    counter: &LineCounter,
    tree: &StreamTree,
    span: &FunctionSpan,
    child_ranges: Vec<(u32, u32)>,
) -> Function {
    let source_lines = counter.count_outside(span.start_line, span.end_line, child_ranges);
    let decision_points =
        count_decisions_in_range(tokens, span.body_start, span.body_end + 1, tree);
    let cognitive_complexity = cognitive::score_range(
        tokens,
        span.body_start,
        span.body_end + 1,
        tree,
        span.name.as_deref(),
    );
    Function {
        line: span.start_line,
        end_line: span.end_line,
        decision_points,
        source_lines,
        name: span.name.clone(),
        cognitive_complexity,
        coverage: None,
    }
}

fn build_top_level_script_function(
    tokens: &[ShellToken],
    counter: &LineCounter,
    tree: &StreamTree,
) -> Option<Function> {
    let (first_line, last_line) = top_level_line_bounds(tokens, &tree.index, &tree.heredocs)?;
    let function_ranges = tree
        .spans
        .iter()
        .map(|span| (span.start_line, span.end_line))
        .chain(tree.sub_fn_ranges.iter().map(|&(_, range)| range))
        .collect();
    let source_lines = counter.count_outside(0, u32::MAX, function_ranges);
    let decision_points = count_decisions_in_range(tokens, 0, tokens.len(), tree);
    let cognitive_complexity = cognitive::score_range(tokens, 0, tokens.len(), tree, None);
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

fn top_level_line_bounds(
    tokens: &[ShellToken],
    index: &SpanIndex,
    heredocs: &HeredocEnds,
) -> Option<(u32, u32)> {
    let mut first: Option<u32> = None;
    let mut last = 0u32;
    let mut idx = 0usize;
    while idx < tokens.len() {
        if let Some(skip) = index.skip_at(idx) {
            idx = skip.next_idx;
            continue;
        }
        let tok = &tokens[idx];
        if !tok.is_newline() {
            first.get_or_insert(tok.line);
            last = last.max(tok.end_line);
            if let Some(heredoc_end) = heredocs.end_for(idx) {
                last = last.max(heredoc_end);
            }
        }
        idx += 1;
    }
    first.map(|start| (start, last.max(start)))
}

fn child_line_ranges(spans: &[FunctionSpan]) -> Vec<Vec<(u32, u32)>> {
    let mut children = vec![Vec::new(); spans.len()];
    let mut open: Vec<usize> = Vec::new();
    for (idx, span) in spans.iter().enumerate() {
        while open
            .last()
            .is_some_and(|&top| spans[top].body_end < span.decl_start)
        {
            open.pop();
        }
        let parent = open.iter().rev().copied().find(|&candidate| {
            span.decl_start >= spans[candidate].body_start
                && span.body_end <= spans[candidate].body_end
        });
        if let Some(parent) = parent {
            children[parent].push((span.start_line, span.end_line));
        }
        open.push(idx);
    }
    children
}

fn find_functions(tokens: &[ShellToken], dialect: ShellDialect) -> Vec<FunctionSpan> {
    let extents = Extents::new(tokens, dialect);
    let mut spans = Vec::new();
    let mut at_cmd_pos = true;
    let mut idx = 0usize;
    while idx < tokens.len() {
        if at_cmd_pos && let Some(span) = extents.function_at(idx) {
            let next_after_header = span.body_start;
            spans.push(span);
            idx = next_after_header;
            at_cmd_pos = true;
            continue;
        }
        at_cmd_pos = tokens[idx].next_is_cmd_pos();
        idx += 1;
    }
    spans
}

struct FunctionHeader {
    name: Option<String>,
    end: usize,
    has_keyword: bool,
    has_parens: bool,
}

fn function_name(token: &ShellToken) -> Option<String> {
    is_valid_fn_name(token).then(|| token.text.clone())
}

fn parse_function_header(
    tokens: &[ShellToken],
    idx: usize,
    dialect: ShellDialect,
) -> Option<FunctionHeader> {
    let has_keyword = tokens.get(idx)?.is_word("function");
    let name_idx = idx + usize::from(has_keyword);
    let name = tokens.get(name_idx).and_then(function_name);
    if name.is_none() && dialect != ShellDialect::Zsh {
        return None;
    }
    let parens_idx = name_idx + usize::from(name.is_some());
    let has_parens = has_empty_parens_at(tokens, parens_idx, name.is_none());
    (has_keyword || has_parens).then_some(FunctionHeader {
        name,
        end: if has_parens {
            parens_idx + 2
        } else {
            parens_idx
        },
        has_keyword,
        has_parens,
    })
}

fn has_empty_parens_at(tokens: &[ShellToken], idx: usize, must_be_adjacent: bool) -> bool {
    let (Some(open), Some(close)) = (tokens.get(idx), tokens.get(idx + 1)) else {
        return false;
    };
    open.is_op("(")
        && close.is_op(")")
        && !open.is_case_pattern_paren
        && (close.follows_open_paren || !must_be_adjacent)
}

fn is_valid_fn_name(tok: &ShellToken) -> bool {
    if tok.kind != ShellTokenKind::Word || tok.has_quotes || tok.has_var_expansion {
        return false;
    }
    if tok.text.is_empty() || is_reserved_word(&tok.text) {
        return false;
    }
    !tok.text
        .bytes()
        .any(|b| matches!(b, b'=' | b'$' | b'*' | b'?' | b'[' | b']'))
}

fn skip_newlines(tokens: &[ShellToken], mut idx: usize) -> usize {
    while tokens.get(idx).is_some_and(ShellToken::is_newline) {
        idx += 1;
    }
    idx
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PatternAlternative {
    Empty,
    Wildcard,
    Other,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CaseTracker {
    WaitingIn,
    InPattern {
        saw_wildcard: bool,
        has_word: bool,
        alternative: PatternAlternative,
    },
    InBody,
}

fn count_decisions_in_range(
    tokens: &[ShellToken],
    start: usize,
    end: usize,
    tree: &StreamTree,
) -> u32 {
    let mut total = 0u32;
    let mut at_cmd_pos = true;
    let mut case_stack: Vec<CaseTracker> = Vec::new();
    let mut idx = start;
    while idx < end {
        if let Some(skip) = tree.index.skip_at(idx) {
            idx = skip.next_idx;
            at_cmd_pos = skip.next_is_cmd_pos;
            continue;
        }
        let tok = &tokens[idx];
        total += count_token_decisions(tok, at_cmd_pos, &mut case_stack);
        for (sub, sub_tree) in tok.sub_tokens.iter().zip(&tree.children[idx]) {
            total += count_decisions_in_range(sub, 0, sub.len(), sub_tree);
        }
        at_cmd_pos = tok.next_is_cmd_pos();
        idx += 1;
    }
    total
}

fn count_token_decisions(
    tok: &ShellToken,
    at_cmd_pos: bool,
    case_stack: &mut Vec<CaseTracker>,
) -> u32 {
    if let Some(delta) = step_case_tracker(tok, case_stack) {
        return delta;
    }
    if tok.kind == ShellTokenKind::ArithCmd {
        return count_arith_logical_ops(&tok.text);
    }
    if tok.is_op("&&") || tok.is_op("||") {
        return 1;
    }
    if at_cmd_pos && is_decision_keyword(tok) {
        return 1;
    }
    0
}

fn is_decision_keyword(tok: &ShellToken) -> bool {
    tok.kind == ShellTokenKind::Word
        && !tok.has_quotes
        && matches!(
            tok.text.as_str(),
            "if" | "elif" | "for" | "while" | "until" | "select"
        )
}

fn step_case_tracker(tok: &ShellToken, case_stack: &mut Vec<CaseTracker>) -> Option<u32> {
    if tok.block == Some(BlockRole::OpenCase) {
        case_stack.push(CaseTracker::WaitingIn);
        return Some(0);
    }
    if tok.block == Some(BlockRole::CloseCase) {
        case_stack.pop();
        return Some(0);
    }
    match case_stack.last().copied()? {
        CaseTracker::WaitingIn => Some(step_case_waiting_in(tok, case_stack)),
        CaseTracker::InPattern { .. } => Some(step_case_in_pattern(tok, case_stack)),
        CaseTracker::InBody => step_case_in_body(tok, case_stack),
    }
}

fn step_case_waiting_in(tok: &ShellToken, case_stack: &mut [CaseTracker]) -> u32 {
    if (tok.is_word("in") || tok.block == Some(BlockRole::OpenCaseBrace))
        && let Some(top) = case_stack.last_mut()
    {
        *top = CaseTracker::InPattern {
            saw_wildcard: false,
            has_word: false,
            alternative: PatternAlternative::Empty,
        };
    }
    0
}

fn step_case_in_pattern(tok: &ShellToken, case_stack: &mut [CaseTracker]) -> u32 {
    let Some(top) = case_stack.last_mut() else {
        return 0;
    };
    let CaseTracker::InPattern {
        saw_wildcard,
        has_word,
        alternative,
    } = top
    else {
        return 0;
    };
    if tok.is_op(")") || tok.is_op("|") {
        *saw_wildcard |= *alternative == PatternAlternative::Wildcard;
        *alternative = PatternAlternative::Empty;
    }
    if tok.is_op(")") {
        let is_branch = *has_word && !*saw_wildcard;
        *top = CaseTracker::InBody;
        return u32::from(is_branch);
    }
    if tok.is_op("&") {
        *top = CaseTracker::InBody;
        return 0;
    }
    if tok.kind == ShellTokenKind::Word {
        *has_word = true;
        *alternative = if *alternative == PatternAlternative::Empty && tok.is_word("*") {
            PatternAlternative::Wildcard
        } else {
            PatternAlternative::Other
        };
    }
    0
}

fn step_case_in_body(tok: &ShellToken, case_stack: &mut [CaseTracker]) -> Option<u32> {
    if tok.kind == ShellTokenKind::Operator && is_case_terminator_op(&tok.text) {
        if let Some(top) = case_stack.last_mut() {
            *top = CaseTracker::InPattern {
                saw_wildcard: false,
                has_word: false,
                alternative: PatternAlternative::Empty,
            };
        }
        return Some(0);
    }
    None
}

pub(crate) fn count_arith_logical_ops(text: &str) -> u32 {
    let bytes = text.as_bytes();
    let mut count = 0u32;
    let mut idx = 0usize;
    while idx + 1 < bytes.len() {
        if matches!(&bytes[idx..idx + 2], b"&&" | b"||") {
            count += 1;
            idx += 2;
        } else {
            idx += 1;
        }
    }
    count
}
