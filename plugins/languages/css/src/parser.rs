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
        let keyword = self.tokens[start].text.to_ascii_lowercase();
        let (stmt_end, brace_open) = self.find_statement_end(start, end);
        match keyword.as_str() {
            "@import" | "@use" | "@forward" => {
                let header_end = brace_open.unwrap_or(stmt_end);
                self.extract_at_import(&self.tokens[start..header_end], keyword == "@import");
                if let Some(open) = brace_open {
                    if let Some(close) = find_matching_brace(self.tokens, open, end) {
                        return close + 1;
                    }
                    return end;
                }
                (stmt_end + 1).min(end)
            }
            "@media" | "@supports" | "@container" | "@layer" | "@scope" | "@document"
            | "@starting-style" => {
                if let Some(open) = brace_open
                    && let Some(close) = find_matching_brace(self.tokens, open, end)
                {
                    self.parse_block(open + 1, close, nesting + 1);
                    return close + 1;
                }
                (stmt_end + 1).min(end)
            }
            "@mixin" | "@function" => {
                if let Some(open) = brace_open
                    && let Some(close) = find_matching_brace(self.tokens, open, end)
                {
                    self.record_rule_or_mixin(start, open, close, nesting, false);
                    return close + 1;
                }
                (stmt_end + 1).min(end)
            }
            "@keyframes" | "@-webkit-keyframes" | "@-moz-keyframes" => {
                if let Some(open) = brace_open
                    && let Some(close) = find_matching_brace(self.tokens, open, end)
                {
                    self.record_rule_or_mixin(start, open, close, nesting, false);
                    return close + 1;
                }
                (stmt_end + 1).min(end)
            }
            _ => {
                if let Some(open) = brace_open
                    && let Some(close) = find_matching_brace(self.tokens, open, end)
                {
                    self.scan_declaration_body(open + 1, close, nesting + 1);
                    return close + 1;
                }
                (stmt_end + 1).min(end)
            }
        }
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
                let kw = self.tokens[idx].text.to_ascii_lowercase();
                let (stmt_end, brace_open) = self.find_statement_end(idx, end);
                if matches!(kw.as_str(), "@import" | "@use" | "@forward") {
                    let header_end = brace_open.unwrap_or(stmt_end);
                    self.extract_at_import(&self.tokens[idx..header_end], kw == "@import");
                    idx = match brace_open.and_then(|o| find_matching_brace(self.tokens, o, end)) {
                        Some(close) => close + 1,
                        None => (stmt_end + 1).min(end),
                    };
                    continue;
                }
                if let Some(open) = brace_open
                    && let Some(close) = find_matching_brace(self.tokens, open, end)
                {
                    if is_control_or_group_at_rule(&kw) {
                        totals.decision_points = totals.decision_points.saturating_add(1);
                        totals.cognitive_complexity =
                            totals.cognitive_complexity.saturating_add(depth);
                    }
                    let nested = self.scan_declaration_body(open + 1, close, depth + 1);
                    totals.add(nested);
                    idx = close + 1;
                    continue;
                }
                idx = (stmt_end + 1).min(end);
                continue;
            }
            let (stmt_end, brace_open) = self.find_statement_end(idx, end);
            if let Some(open) = brace_open
                && let Some(close) = find_matching_brace(self.tokens, open, end)
            {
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
                idx = close + 1;
                continue;
            }
            self.scan_single_declaration(&self.tokens[idx..stmt_end]);
            idx = (stmt_end + 1).min(end);
        }
        totals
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
        let mut paren_depth = 0usize;
        let mut bracket_depth = 0usize;
        let mut interp_depth = 0usize;
        let mut idx = start;
        while idx < end {
            match self.tokens[idx].text.as_str() {
                "(" => paren_depth += 1,
                ")" => paren_depth = paren_depth.saturating_sub(1),
                "[" => bracket_depth += 1,
                "]" => bracket_depth = bracket_depth.saturating_sub(1),
                "#{" => interp_depth += 1,
                "}" if interp_depth > 0 => interp_depth -= 1,
                "{" if paren_depth == 0 && bracket_depth == 0 && interp_depth == 0 => {
                    return (idx, Some(idx));
                }
                ";" if paren_depth == 0 && bracket_depth == 0 && interp_depth == 0 => {
                    return (idx, None);
                }
                _ => {}
            }
            idx += 1;
        }
        (end, None)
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
        if tok.text == "{" || tok.text == "#{" {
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
    let mut score = 0u32;
    let mut paren_depth = 0usize;
    let mut bracket_depth = 0usize;
    let mut prev_was_compound_part = false;
    for (idx, tok) in header.iter().enumerate() {
        let text = tok.text.as_str();
        if text == "(" {
            paren_depth += 1;
            continue;
        }
        if text == ")" {
            paren_depth = paren_depth.saturating_sub(1);
            prev_was_compound_part = true;
            continue;
        }
        if text == "[" {
            if bracket_depth == 0 {
                if paren_depth == 0 && prev_was_compound_part && tok.preceded_by_space {
                    score = score.saturating_add(1);
                }
                score = score.saturating_add(1);
            }
            bracket_depth += 1;
            continue;
        }
        if text == "]" {
            bracket_depth = bracket_depth.saturating_sub(1);
            prev_was_compound_part = true;
            continue;
        }
        if bracket_depth > 0 {
            continue;
        }
        if text == "," {
            score = score.saturating_add(1);
            prev_was_compound_part = false;
            continue;
        }
        if matches!(text, ">" | "+" | "~") {
            score = score.saturating_add(1);
            prev_was_compound_part = false;
            continue;
        }
        if text == ":" {
            if paren_depth == 0 && prev_was_compound_part && tok.preceded_by_space {
                score = score.saturating_add(1);
            }
            if header
                .get(idx + 1)
                .is_some_and(|next| next.kind == CssTokenKind::Ident)
            {
                score = score.saturating_add(1);
            }
            prev_was_compound_part = true;
            continue;
        }
        if tok.kind == CssTokenKind::Hash {
            if paren_depth == 0 && prev_was_compound_part && tok.preceded_by_space {
                score = score.saturating_add(1);
            }
            score = score.saturating_add(1);
            prev_was_compound_part = true;
            continue;
        }
        if matches!(tok.kind, CssTokenKind::Ident) || matches!(text, "." | "*" | "&" | "::") {
            if paren_depth == 0 && prev_was_compound_part && tok.preceded_by_space {
                score = score.saturating_add(1);
            }
            prev_was_compound_part = true;
        }
    }
    score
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
            out.truncate(120);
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
