use std::collections::BTreeSet;

use codeint_model::language::Function;
use codeint_model::scan::{find_matching_delim, score_function_spans};

use crate::lexer::{CSharpKind, CSharpToken};

pub(crate) struct ExtractedFunctions {
    pub(crate) functions: Vec<Function>,
}

struct FunctionSpan {
    body_start: usize,
    body_end: usize,
    start_line: u32,
    end_line: u32,
    name: Option<String>,
}

pub(crate) fn extract(tokens: &[CSharpToken], code_lines: &BTreeSet<u32>) -> ExtractedFunctions {
    let mut spans = Vec::new();
    collect_namespace_members(tokens, 0, tokens.len(), &mut spans);
    spans.sort_by_key(|span| (span.start_line, span.end_line));
    let raw: Vec<(usize, usize, u32, u32)> = spans
        .iter()
        .map(|span| {
            (
                span.body_start,
                span.body_end,
                span.start_line,
                span.end_line,
            )
        })
        .collect();
    let mut functions = score_function_spans(tokens, code_lines, &raw, decision_weight);
    for (func, span) in functions.iter_mut().zip(&spans) {
        func.name = span.name.clone();
        func.cognitive_complexity = compute_cognitive(tokens, span.body_start, span.body_end);
    }
    ExtractedFunctions { functions }
}

#[derive(Clone, Copy)]
enum DeclScope {
    Namespace,
    Type,
}

fn collect_namespace_members(
    tokens: &[CSharpToken],
    start: usize,
    end: usize,
    spans: &mut Vec<FunctionSpan>,
) {
    let mut idx = start;
    while idx < end {
        let tok = &tokens[idx];
        if tok.text == "["
            && let Some(close) = matching_within(tokens, idx, end)
        {
            idx = close + 1;
            continue;
        }
        if tok.is_kw("namespace") {
            idx = advance_scoped_decl(tokens, idx + 1, end, DeclScope::Namespace, spans);
            continue;
        }
        if is_type_keyword(tok) {
            idx = advance_scoped_decl(tokens, idx + 1, end, DeclScope::Type, spans);
            continue;
        }
        if tok.is_kw("enum") {
            idx = skip_braced_or_semi(tokens, idx + 1, end);
            continue;
        }
        idx += 1;
    }
}

fn advance_scoped_decl(
    tokens: &[CSharpToken],
    start: usize,
    end: usize,
    scope: DeclScope,
    spans: &mut Vec<FunctionSpan>,
) -> usize {
    let mut idx = start;
    while idx < end {
        match tokens[idx].text.as_str() {
            ";" => return idx + 1,
            "(" | "[" if matches!(scope, DeclScope::Type) => {
                idx = matching_within(tokens, idx, end).map_or(end, |close| close + 1);
            }
            "{" => {
                let Some(close) = matching_within(tokens, idx, end) else {
                    return end;
                };
                match scope {
                    DeclScope::Namespace => {
                        collect_namespace_members(tokens, idx + 1, close, spans)
                    }
                    DeclScope::Type => collect_type_members(tokens, idx + 1, close, spans),
                }
                return close + 1;
            }
            _ => idx += 1,
        }
    }
    end
}

fn collect_type_members(
    tokens: &[CSharpToken],
    start: usize,
    end: usize,
    spans: &mut Vec<FunctionSpan>,
) {
    let mut idx = start;
    while idx < end {
        idx = scan_next_type_member(tokens, idx, end, spans);
    }
}

fn scan_next_type_member(
    tokens: &[CSharpToken],
    start: usize,
    end: usize,
    spans: &mut Vec<FunctionSpan>,
) -> usize {
    let member_start = skip_attributes(tokens, start, end);
    if member_start >= end {
        return end;
    }
    let mut cursor = member_start;
    while cursor < end {
        let tok = &tokens[cursor];
        if is_type_keyword(tok) {
            return advance_scoped_decl(tokens, cursor + 1, end, DeclScope::Type, spans);
        }
        if tok.is_kw("enum") || tok.is_kw("delegate") {
            return skip_braced_or_semi(tokens, cursor + 1, end);
        }
        if tok.text == ";" {
            return cursor + 1;
        }
        if tok.text == "{" {
            return matching_within(tokens, cursor, end).map_or(end, |close| close + 1);
        }
        if tok.text == "(" {
            return parse_callable_member(tokens, member_start, cursor, end, spans);
        }
        cursor += 1;
    }
    end
}

fn parse_callable_member(
    tokens: &[CSharpToken],
    member_start: usize,
    open_paren: usize,
    end: usize,
    spans: &mut Vec<FunctionSpan>,
) -> usize {
    let Some(close_paren) = matching_within(tokens, open_paren, end) else {
        return end;
    };
    let name = extract_callable_name(tokens, member_start, open_paren);
    let body_idx = skip_callable_suffix(tokens, close_paren + 1, end);
    if body_idx >= end {
        return end;
    }
    match tokens[body_idx].text.as_str() {
        "{" => {
            let Some(close_brace) = matching_within(tokens, body_idx, end) else {
                return end;
            };
            push_named_span(spans, tokens, member_start, body_idx, close_brace, name);
            close_brace + 1
        }
        "=>" => {
            let semi = find_stmt_semi(tokens, body_idx + 1, end);
            push_named_span(spans, tokens, member_start, body_idx + 1, semi, name);
            (semi + 1).min(end)
        }
        _ => body_idx + 1,
    }
}

fn push_named_span(
    spans: &mut Vec<FunctionSpan>,
    tokens: &[CSharpToken],
    member_start: usize,
    body_start: usize,
    body_end: usize,
    name: Option<String>,
) {
    if let Some(name) = name {
        spans.push(FunctionSpan {
            body_start,
            body_end,
            start_line: tokens[member_start].line,
            end_line: tokens[body_end].line,
            name: Some(name),
        });
    }
}

fn extract_callable_name(
    tokens: &[CSharpToken],
    member_start: usize,
    open_paren: usize,
) -> Option<String> {
    if open_paren <= member_start {
        return None;
    }
    let mut idx = open_paren - 1;
    if tokens[idx].text == ">" {
        idx = find_matching_open_angle(tokens, member_start, idx)?.checked_sub(1)?;
    }
    if idx < member_start {
        return None;
    }
    let tok = &tokens[idx];
    (tok.kind == CSharpKind::Ident).then(|| tok.text.trim_start_matches('@').to_owned())
}

fn find_matching_open_angle(
    tokens: &[CSharpToken],
    min_idx: usize,
    close_angle: usize,
) -> Option<usize> {
    let mut depth = 0usize;
    for idx in (min_idx..=close_angle).rev() {
        match tokens[idx].text.as_str() {
            ">" => depth += 1,
            "<" => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(idx);
                }
            }
            _ => {}
        }
    }
    None
}

fn skip_callable_suffix(tokens: &[CSharpToken], start: usize, end: usize) -> usize {
    let mut idx = start;
    while idx < end {
        match tokens[idx].text.as_str() {
            "{" | "=>" | ";" => return idx,
            "(" | "[" => {
                idx = matching_within(tokens, idx, end).map_or(end, |close| close + 1);
            }
            _ => idx += 1,
        }
    }
    end
}

fn skip_attributes(tokens: &[CSharpToken], start: usize, end: usize) -> usize {
    let mut idx = start;
    while idx < end && tokens[idx].text == "[" {
        idx = matching_within(tokens, idx, end).map_or(end, |close| close + 1);
    }
    idx
}

fn skip_braced_or_semi(tokens: &[CSharpToken], start: usize, end: usize) -> usize {
    let mut idx = start;
    while idx < end {
        match tokens[idx].text.as_str() {
            ";" => return idx + 1,
            "{" => return matching_within(tokens, idx, end).map_or(end, |close| close + 1),
            _ => idx += 1,
        }
    }
    end
}

fn find_stmt_semi(tokens: &[CSharpToken], start: usize, end: usize) -> usize {
    let mut depth = 0usize;
    for (idx, tok) in tokens.iter().enumerate().take(end).skip(start) {
        match tok.text.as_str() {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth = depth.saturating_sub(1),
            ";" if depth == 0 => return idx,
            _ => {}
        }
    }
    end.saturating_sub(1)
}

fn matching_within(tokens: &[CSharpToken], open: usize, limit: usize) -> Option<usize> {
    find_matching_delim(tokens, open).filter(|&close| close < limit)
}

fn is_type_keyword(tok: &CSharpToken) -> bool {
    tok.is_kw("class")
        || tok.is_kw("struct")
        || tok.is_kw("interface")
        || (tok.kind == CSharpKind::Ident && tok.text == "record")
}

fn decision_weight(tokens: &[CSharpToken], idx: usize) -> u32 {
    let tok = &tokens[idx];
    match tok.kind {
        CSharpKind::Keyword => u32::from(matches!(
            tok.text.as_str(),
            "if" | "for" | "foreach" | "while" | "catch" | "case"
        )),
        CSharpKind::Punct => u32::from(
            matches!(tok.text.as_str(), "&&" | "||")
                || (tok.text == "?" && is_ternary_question(tokens, idx)),
        ),
        _ => 0,
    }
}

fn is_ternary_question(tokens: &[CSharpToken], q_idx: usize) -> bool {
    if q_idx == 0 || is_nullable_follower(tokens.get(q_idx + 1).map(|t| t.text.as_str())) {
        return false;
    }
    let mut depth = 0usize;
    let mut nested_q = 0usize;
    for tok in tokens.iter().skip(q_idx + 1) {
        if let Some(verdict) = step_ternary_scan(tok.text.as_str(), &mut depth, &mut nested_q) {
            return verdict;
        }
    }
    false
}

fn is_nullable_follower(next: Option<&str>) -> bool {
    matches!(next, None | Some("," | ")" | "]" | ">" | "{" | ";" | "="))
}

fn step_ternary_scan(text: &str, depth: &mut usize, nested_q: &mut usize) -> Option<bool> {
    if matches!(text, "(" | "[" | "{") {
        *depth += 1;
        return None;
    }
    if matches!(text, ")" | "]" | "}") {
        if *depth == 0 {
            return Some(false);
        }
        *depth -= 1;
        return None;
    }
    if *depth > 0 {
        return None;
    }
    match text {
        ";" | "," | "=>" => Some(false),
        "?" => {
            *nested_q += 1;
            None
        }
        ":" if *nested_q == 0 => Some(true),
        ":" => {
            *nested_q -= 1;
            None
        }
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LogicalKind {
    And,
    Or,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NextClause {
    None,
    HeaderThenBlock,
    DoBlock,
    DoWhileHeader,
    Block,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NestFrame {
    Brace {
        nested: bool,
        is_do: bool,
    },
    Paren {
        opens_block: bool,
        isolated_logic: bool,
    },
    Bracket,
    Ternary {
        past_colon: bool,
    },
}

struct CognitiveScorer<'a> {
    tokens: &'a [CSharpToken],
    score: u32,
    depth: u32,
    next: NextClause,
    awaiting_do_while: bool,
    stack: Vec<NestFrame>,
    logic: Vec<Option<LogicalKind>>,
}

fn compute_cognitive(tokens: &[CSharpToken], body_start: usize, body_end: usize) -> u32 {
    let mut scorer = CognitiveScorer {
        tokens,
        score: 0,
        depth: 0,
        next: NextClause::None,
        awaiting_do_while: false,
        stack: Vec::new(),
        logic: vec![None],
    };
    let start = body_start + usize::from(tokens[body_start].text == "{");
    let end = body_end + usize::from(tokens[body_end].text != "}");
    for idx in start..end {
        scorer.visit(idx);
    }
    scorer.score
}

impl<'a> CognitiveScorer<'a> {
    fn visit(&mut self, idx: usize) {
        let tok = &self.tokens[idx];
        match tok.kind {
            CSharpKind::Keyword => self.visit_keyword(tok.text.as_str(), idx),
            CSharpKind::Punct => self.visit_punct(tok.text.as_str(), idx),
            _ => {}
        }
    }

    fn visit_keyword(&mut self, kw: &str, idx: usize) {
        match kw {
            "if" => self.on_if(idx),
            "else" => self.on_else(idx),
            "for" | "foreach" | "switch" => self.enter_header_clause(),
            "while" => self.on_while(),
            "do" => self.on_do(),
            "catch" => self.on_catch(idx),
            _ => {}
        }
    }

    fn on_if(&mut self, idx: usize) {
        if idx > 0 && self.tokens[idx - 1].is_kw("else") {
            self.score += 1;
        } else {
            self.score += 1 + self.depth;
        }
        self.next = NextClause::HeaderThenBlock;
        self.reset_logic();
    }

    fn on_else(&mut self, idx: usize) {
        if self.tokens.get(idx + 1).is_some_and(|t| t.is_kw("if")) {
            return;
        }
        self.score += 1;
        self.next = NextClause::Block;
        self.reset_logic();
    }

    fn enter_header_clause(&mut self) {
        self.score += 1 + self.depth;
        self.next = NextClause::HeaderThenBlock;
        self.reset_logic();
    }

    fn on_while(&mut self) {
        if self.awaiting_do_while {
            self.awaiting_do_while = false;
            self.next = NextClause::DoWhileHeader;
            self.reset_logic();
        } else {
            self.enter_header_clause();
        }
    }

    fn on_do(&mut self) {
        self.score += 1 + self.depth;
        self.next = NextClause::DoBlock;
        self.reset_logic();
    }

    fn on_catch(&mut self, idx: usize) {
        self.score += 1 + self.depth;
        self.next = if self.tokens.get(idx + 1).is_some_and(|t| t.text == "(") {
            NextClause::HeaderThenBlock
        } else {
            NextClause::Block
        };
        self.reset_logic();
    }

    fn visit_punct(&mut self, text: &str, idx: usize) {
        match text {
            "{" => self.open_brace(),
            "}" => self.close_brace(),
            "(" => self.open_paren(),
            ")" => self.close_paren(),
            "[" => self.open_bracket(),
            "]" => self.close_bracket(),
            _ => self.visit_expr_punct(text, idx),
        }
    }

    fn visit_expr_punct(&mut self, text: &str, idx: usize) {
        match text {
            "&&" => self.bump_logic(LogicalKind::And),
            "||" => self.bump_logic(LogicalKind::Or),
            "?" if is_ternary_question(self.tokens, idx) => self.open_ternary(),
            ":" => self.mark_ternary_colon(),
            ";" | "," | "=>" => self.finish_expr_segment(),
            _ => {}
        }
    }

    fn open_brace(&mut self) {
        let frame = match self.next {
            NextClause::Block => NestFrame::Brace {
                nested: true,
                is_do: false,
            },
            NextClause::DoBlock => NestFrame::Brace {
                nested: true,
                is_do: true,
            },
            _ => NestFrame::Brace {
                nested: false,
                is_do: false,
            },
        };
        self.next = NextClause::None;
        self.push_nested(frame);
        self.logic.push(None);
    }

    fn close_brace(&mut self) {
        self.unwind_ternaries(false);
        if matches!(
            self.pop_nested(),
            Some(NestFrame::Brace { is_do: true, .. })
        ) {
            self.awaiting_do_while = true;
        }
        self.pop_logic();
    }

    fn open_paren(&mut self) {
        let (opens_block, isolated_logic) = match self.next {
            NextClause::HeaderThenBlock => (true, true),
            NextClause::DoWhileHeader => (false, true),
            _ => (false, false),
        };
        self.next = NextClause::None;
        self.stack.push(NestFrame::Paren {
            opens_block,
            isolated_logic,
        });
        if isolated_logic {
            self.logic.push(None);
        }
    }

    fn close_paren(&mut self) {
        self.unwind_ternaries(false);
        let Some(NestFrame::Paren {
            opens_block,
            isolated_logic,
        }) = self.stack.pop()
        else {
            return;
        };
        if isolated_logic {
            self.pop_logic();
        }
        if opens_block {
            self.next = NextClause::Block;
        }
    }

    fn open_bracket(&mut self) {
        self.stack.push(NestFrame::Bracket);
        self.logic.push(None);
    }

    fn close_bracket(&mut self) {
        self.unwind_ternaries(false);
        if self.stack.last() == Some(&NestFrame::Bracket) {
            self.stack.pop();
            self.pop_logic();
        }
    }

    fn open_ternary(&mut self) {
        self.score += 1 + self.depth;
        self.push_nested(NestFrame::Ternary { past_colon: false });
        self.reset_logic();
    }

    fn mark_ternary_colon(&mut self) {
        if let Some(NestFrame::Ternary { past_colon }) = self.stack.last_mut()
            && !*past_colon
        {
            *past_colon = true;
            self.reset_logic();
        }
    }

    fn finish_expr_segment(&mut self) {
        self.unwind_ternaries(true);
        self.reset_logic();
    }

    fn push_nested(&mut self, frame: NestFrame) {
        if frame_adds_depth(frame) {
            self.depth += 1;
        }
        self.stack.push(frame);
    }

    fn pop_nested(&mut self) -> Option<NestFrame> {
        let frame = self.stack.pop()?;
        if frame_adds_depth(frame) {
            self.depth = self.depth.saturating_sub(1);
        }
        Some(frame)
    }

    fn unwind_ternaries(&mut self, only_past_colon: bool) {
        while let Some(NestFrame::Ternary { past_colon }) = self.stack.last().copied() {
            if only_past_colon && !past_colon {
                break;
            }
            self.pop_nested();
        }
    }

    fn bump_logic(&mut self, kind: LogicalKind) {
        if let Some(slot) = self.logic.last_mut()
            && *slot != Some(kind)
        {
            self.score += 1;
            *slot = Some(kind);
        }
    }

    fn reset_logic(&mut self) {
        if let Some(slot) = self.logic.last_mut() {
            *slot = None;
        }
    }

    fn pop_logic(&mut self) {
        if self.logic.len() > 1 {
            self.logic.pop();
        }
    }
}

fn frame_adds_depth(frame: NestFrame) -> bool {
    matches!(
        frame,
        NestFrame::Brace { nested: true, .. } | NestFrame::Ternary { .. }
    )
}
