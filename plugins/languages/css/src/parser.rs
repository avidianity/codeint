use std::collections::BTreeSet;

use codeint_model::language::{FlaggedLine, Function, ImportEdge, ImportKind, ImportScope};
use codeint_model::scan::finalize_flagged;
use codeint_model::{Token, TokenKind, token_text_hash};

use crate::lexer::{CssToken, CssTokenKind};

pub const CSS_FLAGGED_RULES: &[&str] = &["empty-ruleset", "important-override"];

pub fn flagged_line_rules() -> Vec<String> {
    CSS_FLAGGED_RULES
        .iter()
        .map(|rule| (*rule).to_owned())
        .collect()
}

pub(crate) struct ParsedStylesheet {
    pub(crate) functions: Vec<Function>,
    pub(crate) tokens: Vec<Token>,
    pub(crate) flagged_lines: Vec<FlaggedLine>,
    pub(crate) runtime_imports: Vec<ImportEdge>,
}

pub(crate) fn parse(tokens: &[CssToken], code_lines: &BTreeSet<u32>) -> ParsedStylesheet {
    let mut parser = Parser {
        tokens,
        code_lines,
        functions: Vec::new(),
        duplication_tokens: Vec::new(),
        flagged: BTreeSet::new(),
        imports: Vec::new(),
    };
    parser.parse_block(0, tokens.len(), 0);
    parser.functions.sort_by_key(|f| (f.line, f.end_line));
    parser.duplication_tokens.sort_by_key(|t| t.line);
    ParsedStylesheet {
        functions: parser.functions,
        tokens: parser.duplication_tokens,
        flagged_lines: finalize_flagged(parser.flagged),
        runtime_imports: parser.imports,
    }
}

struct Parser<'a> {
    tokens: &'a [CssToken],
    code_lines: &'a BTreeSet<u32>,
    functions: Vec<Function>,
    duplication_tokens: Vec<Token>,
    flagged: BTreeSet<(u32, &'static str)>,
    imports: Vec<ImportEdge>,
}

impl<'a> Parser<'a> {
    fn parse_block(&mut self, start: usize, end: usize, nesting: u32) {
        let mut idx = start;
        while idx < end {
            if self.tokens[idx].text == ";" {
                idx += 1;
                continue;
            }
            if self.tokens[idx].kind == CssTokenKind::AtKeyword {
                idx = self.parse_at_rule(idx, end, nesting);
                continue;
            }
            idx = self.parse_statement_or_ruleset(idx, end, nesting);
        }
    }

    fn parse_at_rule(&mut self, start: usize, end: usize, nesting: u32) -> usize {
        let (keyword, open, close) = match self.prepare_at_rule(start, end) {
            AtRuleTarget::Done(next) => return next,
            AtRuleTarget::Block {
                keyword,
                open,
                close,
            } => (keyword, open, close),
        };
        match keyword.as_str() {
            "@media" | "@supports" | "@container" | "@layer" | "@scope" | "@document"
            | "@starting-style" => {
                self.parse_block(open + 1, close, nesting + 1);
            }
            "@mixin" | "@function" | "@keyframes" | "@-webkit-keyframes" | "@-moz-keyframes" => {
                self.record_rule_or_mixin(start, open, close, nesting, false);
            }
            _ => {
                self.scan_declaration_body(open + 1, close, nesting + 1);
            }
        }
        close + 1
    }

    fn prepare_at_rule(&mut self, start: usize, end: usize) -> AtRuleTarget {
        let keyword = self.tokens[start].text.to_ascii_lowercase();
        let (stmt_end, brace_open) = self.find_statement_end(start, end);
        if matches!(keyword.as_str(), "@import" | "@use" | "@forward") {
            let header_end = brace_open.unwrap_or(stmt_end);
            self.extract_at_import(&self.tokens[start..header_end], keyword == "@import");
            return AtRuleTarget::Done(self.skip_optional_brace_block(brace_open, stmt_end, end));
        }
        let Some((open, close)) = self.matched_brace_pair(brace_open, end) else {
            return AtRuleTarget::Done((stmt_end + 1).min(end));
        };
        AtRuleTarget::Block {
            keyword,
            open,
            close,
        }
    }

    fn matched_brace_pair(&self, brace_open: Option<usize>, end: usize) -> Option<(usize, usize)> {
        let open = brace_open?;
        let close = find_matching_brace(self.tokens, open, end)?;
        Some((open, close))
    }

    fn skip_optional_brace_block(
        &self,
        brace_open: Option<usize>,
        stmt_end: usize,
        end: usize,
    ) -> usize {
        let Some(open) = brace_open else {
            return (stmt_end + 1).min(end);
        };
        find_matching_brace(self.tokens, open, end).map_or(end, |close| close + 1)
    }

    fn parse_statement_or_ruleset(&mut self, start: usize, end: usize, nesting: u32) -> usize {
        let (stmt_end, brace_open) = self.find_statement_end(start, end);
        if let Some(open) = brace_open
            && let Some(close) = find_matching_brace(self.tokens, open, end)
        {
            self.record_rule_or_mixin(start, open, close, nesting, true);
            return close + 1;
        }
        self.scan_single_declaration(&self.tokens[start..stmt_end]);
        (stmt_end + 1).min(end)
    }

    fn record_rule_or_mixin(
        &mut self,
        header_start: usize,
        open: usize,
        close: usize,
        nesting: u32,
        is_selector: bool,
    ) {
        let start_line = self.tokens[header_start].line;
        let end_line = self.tokens[close].line;
        let header = &self.tokens[header_start..open];
        let name = summarize_header(header);
        if open + 1 == close && is_selector {
            self.flagged.insert((start_line, "empty-ruleset"));
        }
        let selector_score = if is_selector {
            selector_complexity(header)
        } else {
            0
        };
        let body_complexity = self.scan_declaration_body(open + 1, close, nesting + 1);
        let decision_points = selector_score.saturating_add(body_complexity.decision_points);
        let cognitive_complexity = selector_score
            .saturating_add(nesting)
            .saturating_add(body_complexity.cognitive_complexity);
        let source_lines = self.code_lines.range(start_line..=end_line).count() as u32;
        self.functions.push(Function {
            line: start_line,
            end_line,
            decision_points,
            source_lines,
            name,
            cognitive_complexity,
            coverage: None,
        });
    }

    fn scan_declaration_body(&mut self, start: usize, end: usize, depth: u32) -> BodyComplexity {
        let mut totals = BodyComplexity::default();
        let mut idx = start;
        while idx < end {
            if self.tokens[idx].text == ";" {
                idx += 1;
                continue;
            }
            if self.tokens[idx].kind == CssTokenKind::AtKeyword {
                idx = self.scan_body_at_rule(idx, end, depth, &mut totals);
                continue;
            }
            idx = self.scan_body_statement(idx, end, depth, &mut totals);
        }
        totals
    }

    fn scan_body_at_rule(
        &mut self,
        idx: usize,
        end: usize,
        depth: u32,
        totals: &mut BodyComplexity,
    ) -> usize {
        match self.prepare_at_rule(idx, end) {
            AtRuleTarget::Done(next) => next,
            AtRuleTarget::Block {
                keyword,
                open,
                close,
            } => {
                if is_control_or_group_at_rule(&keyword) {
                    totals.decision_points = totals.decision_points.saturating_add(1);
                    totals.cognitive_complexity = totals.cognitive_complexity.saturating_add(depth);
                }
                let nested = self.scan_declaration_body(open + 1, close, depth + 1);
                totals.add(nested);
                close + 1
            }
        }
    }

    fn scan_body_statement(
        &mut self,
        idx: usize,
        end: usize,
        depth: u32,
        totals: &mut BodyComplexity,
    ) -> usize {
        let (stmt_end, brace_open) = self.find_statement_end(idx, end);
        let Some((open, close)) = self.matched_brace_pair(brace_open, end) else {
            self.scan_single_declaration(&self.tokens[idx..stmt_end]);
            return (stmt_end + 1).min(end);
        };
        let nested_header = &self.tokens[idx..open];
        if open + 1 == close {
            self.flagged
                .insert((self.tokens[idx].line, "empty-ruleset"));
        }
        let nested_selector = selector_complexity(nested_header);
        totals.decision_points = totals
            .decision_points
            .saturating_add(1)
            .saturating_add(nested_selector);
        totals.cognitive_complexity = totals
            .cognitive_complexity
            .saturating_add(depth)
            .saturating_add(nested_selector);
        let nested = self.scan_declaration_body(open + 1, close, depth + 1);
        totals.add(nested);
        close + 1
    }

    fn scan_single_declaration(&mut self, slice: &[CssToken]) {
        if slice.is_empty() {
            return;
        }
        let colon_pos = slice.iter().position(|tok| tok.text == ":");
        for (i, tok) in slice.iter().enumerate() {
            if tok.text == "!"
                && slice
                    .get(i + 1)
                    .is_some_and(|next| next.text.eq_ignore_ascii_case("important"))
            {
                self.flagged.insert((tok.line, "important-override"));
            }
            let kind = classify_duplication_token(tok, colon_pos.is_some_and(|pos| i < pos));
            self.duplication_tokens.push(Token {
                kind,
                text_hash: token_text_hash(&tok.text),
                line: tok.line,
            });
        }
    }

    fn extract_at_import(&mut self, slice: &[CssToken], allow_multiple: bool) {
        let mut idx = 1usize;
        while idx < slice.len() {
            if slice[idx].text == "(" {
                idx = skip_balanced_parens(slice, idx);
                continue;
            }
            let specifier = match slice[idx].kind {
                CssTokenKind::String => Some(unquote_css_string(&slice[idx].text)),
                CssTokenKind::Url => extract_url_inner(&slice[idx].text),
                _ => None,
            };
            if let Some(specifier) = specifier {
                if !specifier.is_empty() {
                    self.imports.push(ImportEdge {
                        specifier,
                        kind: ImportKind::Unknown,
                        scope: ImportScope::File,
                    });
                }
                if !allow_multiple {
                    return;
                }
            }
            idx += 1;
        }
    }

    fn find_statement_end(&self, start: usize, end: usize) -> (usize, Option<usize>) {
        let mut depth = DelimiterDepth::default();
        for idx in start..end {
            let text = self.tokens[idx].text.as_str();
            if depth.step(text) {
                continue;
            }
            if depth.is_top_level() {
                if text == "{" {
                    return (idx, Some(idx));
                }
                if text == ";" {
                    return (idx, None);
                }
            }
        }
        (end, None)
    }
}

enum AtRuleTarget {
    Done(usize),
    Block {
        keyword: String,
        open: usize,
        close: usize,
    },
}

#[derive(Default)]
struct DelimiterDepth {
    paren: usize,
    bracket: usize,
    interp: usize,
}

impl DelimiterDepth {
    fn is_top_level(&self) -> bool {
        self.paren == 0 && self.bracket == 0 && self.interp == 0
    }

    fn step(&mut self, text: &str) -> bool {
        match text {
            "(" => self.paren += 1,
            ")" => self.paren = self.paren.saturating_sub(1),
            "[" => self.bracket += 1,
            "]" => self.bracket = self.bracket.saturating_sub(1),
            "#{" | "@{" => self.interp += 1,
            "}" if self.interp > 0 => self.interp -= 1,
            _ => return false,
        }
        true
    }
}

#[derive(Default)]
struct BodyComplexity {
    decision_points: u32,
    cognitive_complexity: u32,
}

impl BodyComplexity {
    fn add(&mut self, other: BodyComplexity) {
        self.decision_points = self.decision_points.saturating_add(other.decision_points);
        self.cognitive_complexity = self
            .cognitive_complexity
            .saturating_add(other.cognitive_complexity);
    }
}

fn find_matching_brace(tokens: &[CssToken], open: usize, end: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (idx, tok) in tokens.iter().enumerate().take(end).skip(open) {
        if matches!(tok.text.as_str(), "{" | "#{" | "@{") {
            depth += 1;
        } else if tok.text == "}" {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(idx);
            }
        }
    }
    None
}

fn is_control_or_group_at_rule(kw: &str) -> bool {
    matches!(
        kw,
        "@media"
            | "@supports"
            | "@container"
            | "@if"
            | "@else"
            | "@for"
            | "@each"
            | "@while"
            | "@scope"
    )
}

fn selector_complexity(header: &[CssToken]) -> u32 {
    let mut scorer = SelectorScorer::default();
    for idx in 0..header.len() {
        scorer.visit(header, idx);
    }
    scorer.score
}

#[derive(Default)]
struct SelectorScorer {
    score: u32,
    paren_depth: usize,
    bracket_depth: usize,
    prev_was_compound_part: bool,
}

impl SelectorScorer {
    fn visit(&mut self, header: &[CssToken], idx: usize) {
        let tok = &header[idx];
        let text = tok.text.as_str();
        if self.visit_delimiters(tok, text) || self.bracket_depth > 0 {
            return;
        }
        if matches!(text, "," | ">" | "+" | "~") {
            self.score = self.score.saturating_add(1);
            self.prev_was_compound_part = false;
            return;
        }
        self.visit_simple_selector(header, idx, tok, text);
    }

    fn visit_delimiters(&mut self, tok: &CssToken, text: &str) -> bool {
        match text {
            "(" => self.paren_depth += 1,
            ")" => {
                self.paren_depth = self.paren_depth.saturating_sub(1);
                self.prev_was_compound_part = true;
            }
            "[" => {
                if self.bracket_depth == 0 {
                    self.count_descendant_combinator(tok);
                    self.score = self.score.saturating_add(1);
                }
                self.bracket_depth += 1;
            }
            "]" => {
                self.bracket_depth = self.bracket_depth.saturating_sub(1);
                self.prev_was_compound_part = true;
            }
            _ => return false,
        }
        true
    }

    fn visit_simple_selector(
        &mut self,
        header: &[CssToken],
        idx: usize,
        tok: &CssToken,
        text: &str,
    ) {
        if text == ":" {
            self.count_descendant_combinator(tok);
            if header
                .get(idx + 1)
                .is_some_and(|next| next.kind == CssTokenKind::Ident)
            {
                self.score = self.score.saturating_add(1);
            }
            self.prev_was_compound_part = true;
            return;
        }
        if tok.kind == CssTokenKind::Hash {
            self.count_descendant_combinator(tok);
            self.score = self.score.saturating_add(1);
            self.prev_was_compound_part = true;
            return;
        }
        if matches!(tok.kind, CssTokenKind::Ident) || matches!(text, "." | "*" | "&" | "::") {
            self.count_descendant_combinator(tok);
            self.prev_was_compound_part = true;
        }
    }

    fn count_descendant_combinator(&mut self, tok: &CssToken) {
        if self.paren_depth == 0 && self.prev_was_compound_part && tok.preceded_by_space {
            self.score = self.score.saturating_add(1);
        }
    }
}

fn summarize_header(header: &[CssToken]) -> Option<String> {
    if header.is_empty() {
        return None;
    }
    let mut out = String::new();
    for (idx, tok) in header.iter().enumerate() {
        if idx > 0 && tok.preceded_by_space {
            out.push(' ');
        }
        out.push_str(&tok.text);
        if out.len() >= 120 {
            out.truncate(out.floor_char_boundary(120));
            break;
        }
    }
    let trimmed = out.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

fn classify_duplication_token(tok: &CssToken, is_property_name: bool) -> TokenKind {
    if is_property_name {
        return match tok.kind {
            CssTokenKind::Variable => TokenKind::Identifier,
            _ => TokenKind::Other,
        };
    }
    match tok.kind {
        CssTokenKind::Number | CssTokenKind::String | CssTokenKind::Url | CssTokenKind::Hash => {
            TokenKind::Literal
        }
        CssTokenKind::Variable => TokenKind::Identifier,
        CssTokenKind::Ident => TokenKind::Identifier,
        CssTokenKind::AtKeyword | CssTokenKind::Punct => TokenKind::Other,
    }
}

fn skip_balanced_parens(slice: &[CssToken], start: usize) -> usize {
    let mut depth = 0usize;
    let mut idx = start;
    while idx < slice.len() {
        if slice[idx].text == "(" {
            depth += 1;
        } else if slice[idx].text == ")" {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return idx + 1;
            }
        }
        idx += 1;
    }
    slice.len()
}

fn unquote_css_string(raw: &str) -> String {
    let inner = raw
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| raw.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
        .unwrap_or(raw);
    inner.trim().to_owned()
}

fn extract_url_inner(raw: &str) -> Option<String> {
    let open = raw.find('(')?;
    let close = raw.rfind(')')?;
    if close <= open {
        return None;
    }
    let inner = raw[open + 1..close].trim();
    Some(unquote_css_string(inner))
}
