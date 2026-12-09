mod cognitive;
mod context;

use std::collections::BTreeSet;

use codeint_model::language::Function;

use crate::functions::cognitive::compute_cognitive;
use crate::functions::context::{
    TokenContext, angle_close_count, is_close_delim, is_open_delim, is_primitive_type_kw,
    match_type_args,
};
use crate::lexer::{CSharpKind, CSharpToken};

pub(crate) struct BlockBodyInfo {
    pub(crate) member_start: usize,
    pub(crate) open_brace: usize,
    pub(crate) close_brace: usize,
    pub(crate) ctor_parens: Option<(usize, usize)>,
    pub(crate) has_attributes: bool,
}

pub(crate) struct ExtractedFunctions {
    pub(crate) functions: Vec<Function>,
    pub(crate) block_bodies: Vec<BlockBodyInfo>,
    pub(crate) program_start: bool,
}

struct FunctionSpan {
    header_start: usize,
    body_start: usize,
    body_end: usize,
    start_line: u32,
    end_line: u32,
    name: Option<String>,
    is_block: bool,
}

pub(crate) fn extract(tokens: &[CSharpToken], code_lines: &BTreeSet<u32>) -> ExtractedFunctions {
    let ctx = TokenContext::analyze(tokens);
    let mut collector = SpanCollector {
        tokens,
        ctx: &ctx,
        spans: Vec::new(),
        block_bodies: Vec::new(),
        claimed_arrows: vec![false; tokens.len()],
        top_level_ranges: Vec::new(),
        has_static_main: false,
    };
    collector.collect_top_level(0, tokens.len(), true);

    let has_top_level = !collector.top_level_ranges.is_empty();
    let program_start = has_top_level || collector.has_static_main;

    let mut spans = collector.spans;
    spans.sort_by_key(|span| (span.header_start, std::cmp::Reverse(span.body_end)));
    let direct_children = build_direct_children(&spans);

    let mut functions: Vec<Function> = spans
        .iter()
        .enumerate()
        .map(|(owner, span)| {
            score_span(
                tokens,
                code_lines,
                &ctx,
                span,
                &direct_children[owner],
                &spans,
            )
        })
        .collect();

    if has_top_level
        && let Some(top_fn) = score_top_level(
            tokens,
            code_lines,
            &ctx,
            &collector.top_level_ranges,
            &spans,
        )
    {
        functions.push(top_fn);
    }

    functions.sort_by_key(|func| (func.line, func.end_line));
    ExtractedFunctions {
        functions,
        block_bodies: collector.block_bodies,
        program_start,
    }
}

struct SpanCollector<'a> {
    tokens: &'a [CSharpToken],
    ctx: &'a TokenContext,
    spans: Vec<FunctionSpan>,
    block_bodies: Vec<BlockBodyInfo>,
    claimed_arrows: Vec<bool>,
    top_level_ranges: Vec<(usize, usize)>,
    has_static_main: bool,
}

impl SpanCollector<'_> {
    fn collect_top_level(&mut self, start: usize, end: usize, allow_top_level_stmts: bool) {
        let mut idx = start;
        let mut in_file_scoped_namespace = false;
        while idx < end {
            if allow_top_level_stmts && !in_file_scoped_namespace {
                if let Some(next) = self.try_skip_file_using(idx, end) {
                    idx = next;
                    continue;
                }
                if let Some(next) = self.try_skip_assembly_attr(idx, end) {
                    idx = next;
                    continue;
                }
            }
            if let Some(decl_end) =
                self.try_collect_top_decl(idx, end, &mut in_file_scoped_namespace)
            {
                idx = decl_end;
                continue;
            }
            if allow_top_level_stmts && !in_file_scoped_namespace {
                let stmt_end = self.find_top_level_stmt_end(idx, end);
                if stmt_end > idx {
                    self.top_level_ranges.push((idx, stmt_end));
                    self.scan_body_nested(idx, stmt_end, true);
                    idx = stmt_end;
                    continue;
                }
            }
            idx += 1;
        }
    }

    fn try_skip_file_using(&self, start: usize, end: usize) -> Option<usize> {
        let mut cursor = start;
        if self.tokens[cursor].kind == CSharpKind::Ident && self.tokens[cursor].text == "global" {
            cursor += 1;
        }
        if cursor >= end || !self.tokens[cursor].is_kw("using") {
            return None;
        }
        let after_using = cursor + 1;
        if after_using >= end {
            return None;
        }
        if matches!(self.tokens[after_using].text.as_str(), "(" | "var") {
            return None;
        }
        if self.is_using_var_declaration(after_using, end) {
            return None;
        }
        let semi = find_stmt_semi(self.tokens, after_using, end);
        Some((semi + 1).min(end))
    }

    fn is_using_var_declaration(&self, after_using: usize, end: usize) -> bool {
        let mut depth = 0usize;
        for idx in after_using..end {
            let text = self.tokens[idx].text.as_str();
            if is_open_delim(text) {
                depth += 1;
            } else if is_close_delim(text) {
                if depth == 0 {
                    return false;
                }
                depth -= 1;
            } else if depth == 0 {
                if text == ";" {
                    return false;
                }
                if text == "=" {
                    return idx > after_using + 1;
                }
            }
        }
        false
    }

    fn try_skip_assembly_attr(&self, start: usize, end: usize) -> Option<usize> {
        if self.tokens[start].text != "[" {
            return None;
        }
        let close = self.ctx.matching_within(start, end)?;
        if start + 2 < close
            && self.tokens[start + 1].kind == CSharpKind::Ident
            && matches!(self.tokens[start + 1].text.as_str(), "assembly" | "module")
            && self.tokens[start + 2].text == ":"
        {
            return Some(close + 1);
        }
        None
    }

    fn try_collect_top_decl(
        &mut self,
        start: usize,
        end: usize,
        in_file_scoped_namespace: &mut bool,
    ) -> Option<usize> {
        let after_attrs = self.skip_attributes(start, end);
        let mut cursor = after_attrs;
        while cursor < end && is_decl_modifier(&self.tokens[cursor]) {
            cursor += 1;
        }
        if cursor >= end {
            return None;
        }
        let tok = &self.tokens[cursor];
        if tok.is_kw("namespace") {
            return Some(self.advance_namespace_decl(cursor + 1, end, in_file_scoped_namespace));
        }
        if is_type_decl_at(self.tokens, cursor) {
            return Some(self.advance_type_decl(cursor + 1, end));
        }
        if tok.is_kw("enum") || tok.is_kw("delegate") {
            return Some(self.skip_braced_or_semi(cursor + 1, end));
        }
        None
    }

    fn find_top_level_stmt_end(&self, start: usize, end: usize) -> usize {
        let mut idx = start;
        while idx < end {
            if self.starts_top_decl(idx, end) {
                return idx;
            }
            let text = self.tokens[idx].text.as_str();
            if is_open_delim(text)
                && let Some(close) = self.ctx.matching_within(idx, end)
            {
                idx = close + 1;
                continue;
            }
            idx += 1;
        }
        end
    }

    fn starts_top_decl(&self, start: usize, end: usize) -> bool {
        let after_attrs = self.skip_attributes(start, end);
        let mut cursor = after_attrs;
        while cursor < end && is_decl_modifier(&self.tokens[cursor]) {
            cursor += 1;
        }
        if cursor >= end {
            return false;
        }
        let tok = &self.tokens[cursor];
        tok.is_kw("namespace")
            || is_type_decl_at(self.tokens, cursor)
            || tok.is_kw("enum")
            || (tok.is_kw("delegate") && self.is_delegate_type_decl(cursor, end))
    }

    fn is_delegate_type_decl(&self, delegate_idx: usize, end: usize) -> bool {
        !self
            .tokens
            .get(delegate_idx + 1)
            .is_some_and(|next| next.text == "{" || next.text == "(")
            && delegate_idx + 1 < end
    }

    fn advance_namespace_decl(
        &mut self,
        start: usize,
        end: usize,
        in_file_scoped_namespace: &mut bool,
    ) -> usize {
        let mut idx = start;
        while idx < end {
            match self.tokens[idx].text.as_str() {
                ";" => {
                    *in_file_scoped_namespace = true;
                    return idx + 1;
                }
                "{" => {
                    let Some(close) = self.ctx.matching_within(idx, end) else {
                        return end;
                    };
                    self.collect_top_level(idx + 1, close, false);
                    return self.skip_optional_semi(close + 1, end);
                }
                _ => idx += 1,
            }
        }
        end
    }

    fn advance_type_decl(&mut self, start: usize, end: usize) -> usize {
        let mut idx = start;
        let type_name = self.extract_type_name(start, end);
        let mut after_colon = false;
        while idx < end {
            match self.tokens[idx].text.as_str() {
                ";" => return idx + 1,
                ":" => {
                    after_colon = true;
                    idx += 1;
                }
                "(" | "[" | "?[" => {
                    let close = self.ctx.matching_within(idx, end).unwrap_or(end);
                    if after_colon && self.tokens[idx].text == "(" && close < end {
                        self.scan_body_nested(idx + 1, close, false);
                    }
                    idx = if close < end { close + 1 } else { end };
                }
                "{" => {
                    let Some(close) = self.ctx.matching_within(idx, end) else {
                        return end;
                    };
                    self.collect_type_members(idx + 1, close, type_name.as_deref());
                    return self.skip_optional_semi(close + 1, end);
                }
                _ => idx += 1,
            }
        }
        end
    }

    fn skip_optional_semi(&self, next: usize, end: usize) -> usize {
        if next < end && self.tokens[next].text == ";" {
            next + 1
        } else {
            next
        }
    }

    fn extract_type_name(&self, start: usize, end: usize) -> Option<String> {
        let mut idx = start;
        if idx < end && (self.tokens[idx].is_kw("class") || self.tokens[idx].is_kw("struct")) {
            idx += 1;
        }
        self.tokens
            .get(idx)
            .filter(|t| t.kind == CSharpKind::Ident)
            .map(|t| t.text.trim_start_matches('@').to_owned())
    }

    fn collect_type_members(&mut self, start: usize, end: usize, type_name: Option<&str>) {
        let mut idx = start;
        while idx < end {
            idx = self.scan_next_type_member(idx, end, type_name);
        }
    }

    fn scan_next_type_member(
        &mut self,
        start: usize,
        end: usize,
        type_name: Option<&str>,
    ) -> usize {
        let member_start = self.skip_attributes(start, end);
        let has_attributes = member_start > start;
        if member_start >= end {
            return end;
        }
        let mut cursor = member_start;
        if type_name != Some("extension")
            && let Some(open_brace) = self.match_extension_block_brace(member_start, end)
            && let Some(close_brace) = self.ctx.matching_within(open_brace, end)
        {
            self.collect_type_members(open_brace + 1, close_brace, None);
            return close_brace + 1;
        }
        while cursor < end {
            let tok = &self.tokens[cursor];
            if is_type_decl_at(self.tokens, cursor) {
                return self.advance_type_decl(cursor + 1, end);
            }
            if tok.is_kw("enum") || tok.is_kw("delegate") {
                return self.skip_braced_or_semi(cursor + 1, end);
            }
            match tok.text.as_str() {
                ";" => return cursor + 1,
                "=" => {
                    let semi = find_stmt_semi(self.tokens, cursor + 1, end);
                    self.scan_body_nested(cursor + 1, semi, false);
                    return (semi + 1).min(end);
                }
                "=>" => {
                    self.claimed_arrows[cursor] = true;
                    let semi = find_stmt_semi(self.tokens, cursor + 1, end);
                    let name = extract_property_or_indexer_name(self.tokens, member_start, cursor);
                    self.push_span(member_start, cursor + 1, semi, name, false);
                    self.scan_body_nested(cursor + 1, semi, false);
                    return (semi + 1).min(end);
                }
                "{" => {
                    return self.parse_accessor_block(member_start, cursor, end);
                }
                "[" | "?[" => {
                    cursor = self.ctx.matching_within(cursor, end).map_or(end, |c| c + 1);
                }
                "(" => {
                    let Some(close_paren) = self.ctx.matching_within(cursor, end) else {
                        return end;
                    };
                    if is_tuple_type_paren(self.tokens, member_start, cursor, close_paren) {
                        cursor = close_paren + 1;
                    } else {
                        return self.parse_callable_member(
                            member_start,
                            cursor,
                            close_paren,
                            end,
                            type_name,
                            has_attributes,
                        );
                    }
                }
                _ => cursor += 1,
            }
        }
        end
    }

    fn match_extension_block_brace(&self, start: usize, end: usize) -> Option<usize> {
        let first = self.tokens.get(start)?;
        if first.kind != CSharpKind::Ident || first.text != "extension" {
            return None;
        }
        let mut cursor = start + 1;
        if cursor < end && self.tokens[cursor].text == "<" {
            cursor = match_type_args(self.tokens, cursor)?;
        }
        if cursor >= end || self.tokens[cursor].text != "(" {
            return None;
        }
        let close_paren = self.ctx.matching_within(cursor, end)?;
        let brace = self.skip_where_clauses(close_paren + 1, end)?;
        (brace < end && self.tokens[brace].text == "{").then_some(brace)
    }

    fn parse_accessor_block(
        &mut self,
        member_start: usize,
        open_brace: usize,
        end: usize,
    ) -> usize {
        let Some(close_brace) = self.ctx.matching_within(open_brace, end) else {
            return end;
        };
        let prop_name = extract_property_or_indexer_name(self.tokens, member_start, open_brace);
        self.scan_property_accessors(open_brace + 1, close_brace, prop_name.as_deref());
        let after = close_brace + 1;
        if after < end && self.tokens[after].text == "=" {
            let semi = find_stmt_semi(self.tokens, after + 1, end);
            self.scan_body_nested(after + 1, semi, false);
            return (semi + 1).min(end);
        }
        after
    }

    fn scan_property_accessors(&mut self, start: usize, end: usize, prop_name: Option<&str>) {
        let mut idx = start;
        while idx < end {
            let acc_start = self.skip_attributes(idx, end);
            if acc_start >= end {
                break;
            }
            let mut cursor = acc_start;
            while cursor < end && is_accessor_modifier(&self.tokens[cursor]) {
                cursor += 1;
            }
            if cursor >= end {
                break;
            }
            let tok = &self.tokens[cursor];
            if tok.kind == CSharpKind::Ident
                && matches!(tok.text.as_str(), "get" | "set" | "init" | "add" | "remove")
            {
                let accessor = tok.text.as_str();
                let body_idx = cursor + 1;
                if body_idx >= end {
                    break;
                }
                let name = prop_name.map(|base| format!("{base}.{accessor}"));
                match self.tokens[body_idx].text.as_str() {
                    ";" => {
                        idx = body_idx + 1;
                    }
                    "{" => {
                        let Some(close) = self.ctx.matching_within(body_idx, end) else {
                            break;
                        };
                        self.push_block_span(acc_start, body_idx, close, name, None, false);
                        self.scan_body_nested(body_idx + 1, close, true);
                        idx = close + 1;
                    }
                    "=>" => {
                        self.claimed_arrows[body_idx] = true;
                        let semi = find_stmt_semi(self.tokens, body_idx + 1, end);
                        self.push_span(acc_start, body_idx + 1, semi, name, false);
                        self.scan_body_nested(body_idx + 1, semi, false);
                        idx = (semi + 1).min(end);
                    }
                    _ => idx = body_idx + 1,
                }
                continue;
            }
            idx = cursor + 1;
        }
    }

    fn parse_callable_member(
        &mut self,
        member_start: usize,
        open_paren: usize,
        close_paren: usize,
        end: usize,
        type_name: Option<&str>,
        has_attributes: bool,
    ) -> usize {
        let name = extract_callable_name(self.tokens, member_start, open_paren);
        let is_ctor =
            is_constructor_header(self.tokens, member_start, open_paren, &name, type_name);
        let body_idx = self.skip_callable_suffix(close_paren + 1, end);
        if body_idx >= end {
            return end;
        }
        if name.as_deref() == Some("Main")
            && !is_ctor
            && has_static_modifier(self.tokens, member_start, open_paren)
            && matches!(self.tokens[body_idx].text.as_str(), "{" | "=>")
        {
            self.has_static_main = true;
        }
        match self.tokens[body_idx].text.as_str() {
            "{" => {
                let Some(close_brace) = self.ctx.matching_within(body_idx, end) else {
                    return end;
                };
                let ctor_parens = is_ctor.then_some((open_paren, close_paren));
                self.push_block_span(
                    member_start,
                    body_idx,
                    close_brace,
                    name,
                    ctor_parens,
                    has_attributes,
                );
                if body_idx > close_paren + 1 {
                    self.scan_body_nested(close_paren + 1, body_idx, false);
                }
                self.scan_body_nested(body_idx + 1, close_brace, true);
                close_brace + 1
            }
            "=>" => {
                self.claimed_arrows[body_idx] = true;
                let semi = find_stmt_semi(self.tokens, body_idx + 1, end);
                self.push_span(member_start, body_idx + 1, semi, name, false);
                if body_idx > close_paren + 1 {
                    self.scan_body_nested(close_paren + 1, body_idx, false);
                }
                self.scan_body_nested(body_idx + 1, semi, false);
                (semi + 1).min(end)
            }
            _ => body_idx + 1,
        }
    }

    fn scan_body_nested(&mut self, start: usize, end: usize, allow_local_fns: bool) {
        let mut idx = start;
        let mut at_stmt_start = allow_local_fns;
        let mut paren_depth = 0usize;
        while idx < end {
            if allow_local_fns
                && at_stmt_start
                && paren_depth == 0
                && let Some(after) = self.try_parse_local_function(idx, end)
            {
                idx = after;
                at_stmt_start = true;
                continue;
            }
            if let Some(after) = self.try_parse_anonymous_method(idx, start, end) {
                idx = after;
                at_stmt_start = false;
                continue;
            }
            if self.tokens[idx].text == "=>"
                && !self.claimed_arrows[idx]
                && !self.ctx.switch_expr_arrows[idx]
                && let Some(after) = self.try_parse_lambda(idx, start, end)
            {
                idx = after;
                at_stmt_start = false;
                continue;
            }
            let text = self.tokens[idx].text.as_str();
            match text {
                "(" | "[" | "?[" => {
                    paren_depth += 1;
                    at_stmt_start = false;
                }
                ")" | "]" => {
                    paren_depth = paren_depth.saturating_sub(1);
                    at_stmt_start = false;
                }
                "{" | "}" | ";" if paren_depth == 0 => {
                    at_stmt_start = allow_local_fns;
                }
                ":" if paren_depth == 0 && !self.ctx.ternary_mask[idx] => {
                    at_stmt_start = allow_local_fns;
                }
                _ => {
                    at_stmt_start = false;
                }
            }
            idx += 1;
        }
    }

    fn try_parse_local_function(&mut self, start: usize, end: usize) -> Option<usize> {
        let mut cursor = self.skip_attributes(start, end);
        let header_start = cursor;
        while cursor < end && is_local_fn_modifier(&self.tokens[cursor]) {
            cursor += 1;
        }
        let after_type = self.skip_return_type(cursor, end)?;
        if after_type >= end {
            return None;
        }
        let name_tok = &self.tokens[after_type];
        if name_tok.kind != CSharpKind::Ident || is_non_local_fn_name(&name_tok.text) {
            return None;
        }
        let name = name_tok.text.trim_start_matches('@').to_owned();
        let mut after_name = after_type + 1;
        if after_name < end && self.tokens[after_name].text == "<" {
            after_name = match_type_args(self.tokens, after_name)?;
        }
        if after_name >= end || self.tokens[after_name].text != "(" {
            return None;
        }
        let close_paren = self.ctx.matching_within(after_name, end)?;
        let body_idx = self.skip_where_clauses(close_paren + 1, end)?;
        if body_idx >= end {
            return None;
        }
        match self.tokens[body_idx].text.as_str() {
            "{" => {
                let close_brace = self.ctx.matching_within(body_idx, end)?;
                self.push_block_span(header_start, body_idx, close_brace, Some(name), None, false);
                self.scan_body_nested(body_idx + 1, close_brace, true);
                Some(close_brace + 1)
            }
            "=>" => {
                self.claimed_arrows[body_idx] = true;
                let semi = find_stmt_semi(self.tokens, body_idx + 1, end);
                self.push_span(header_start, body_idx + 1, semi, Some(name), false);
                self.scan_body_nested(body_idx + 1, semi, false);
                Some((semi + 1).min(end))
            }
            _ => None,
        }
    }

    fn skip_return_type(&self, start: usize, end: usize) -> Option<usize> {
        if start >= end {
            return None;
        }
        let first = &self.tokens[start];
        let mut idx = if first.text == "(" {
            self.ctx.matching_within(start, end)? + 1
        } else if is_primitive_type_kw(first)
            || (first.kind == CSharpKind::Ident && !is_non_return_type_ident(&first.text))
        {
            start + 1
        } else {
            return None;
        };
        while idx < end {
            let text = self.tokens[idx].text.as_str();
            match text {
                "." | "::" => {
                    if idx + 1 < end && self.tokens[idx + 1].kind == CSharpKind::Ident {
                        idx += 2;
                    } else {
                        return None;
                    }
                }
                "<" => {
                    idx = match_type_args(self.tokens, idx)?;
                }
                "?" | "*" => idx += 1,
                "[" | "?[" => {
                    idx = self.ctx.matching_within(idx, end)? + 1;
                }
                _ => break,
            }
        }
        Some(idx)
    }

    fn skip_where_clauses(&self, mut idx: usize, end: usize) -> Option<usize> {
        while idx < end {
            let tok = &self.tokens[idx];
            if matches!(tok.text.as_str(), "{" | "=>") {
                return Some(idx);
            }
            if tok.kind == CSharpKind::Ident && tok.text == "where" {
                idx += 1;
                while idx < end && !matches!(self.tokens[idx].text.as_str(), "{" | "=>" | ";") {
                    if matches!(self.tokens[idx].text.as_str(), "(" | "[" | "?[") {
                        idx = self.ctx.matching_within(idx, end)? + 1;
                    } else {
                        idx += 1;
                    }
                }
                continue;
            }
            return None;
        }
        None
    }

    fn try_parse_anonymous_method(
        &mut self,
        idx: usize,
        start: usize,
        end: usize,
    ) -> Option<usize> {
        if !self.tokens[idx].is_kw("delegate") {
            return None;
        }
        let mut body_idx = idx + 1;
        if body_idx < end && self.tokens[body_idx].text == "(" {
            body_idx = self.ctx.matching_within(body_idx, end)? + 1;
        }
        if body_idx >= end || self.tokens[body_idx].text != "{" {
            return None;
        }
        let close_brace = self.ctx.matching_within(body_idx, end)?;
        let header_start = walk_back_lambda_modifiers(self.tokens, idx, start);
        self.push_block_span(header_start, body_idx, close_brace, None, None, false);
        self.scan_body_nested(body_idx + 1, close_brace, true);
        Some(close_brace + 1)
    }

    fn try_parse_lambda(&mut self, arrow_idx: usize, start: usize, end: usize) -> Option<usize> {
        if arrow_idx <= start {
            return None;
        }
        let prev = &self.tokens[arrow_idx - 1];
        let param_start = if prev.text == ")" {
            let open = self.ctx.matching_delim[arrow_idx - 1]?;
            if open < start {
                return None;
            }
            open
        } else if prev.kind == CSharpKind::Ident {
            arrow_idx - 1
        } else {
            return None;
        };
        let header_start = walk_back_lambda_modifiers(self.tokens, param_start, start);
        self.claimed_arrows[arrow_idx] = true;
        let body_start = arrow_idx + 1;
        if body_start >= end {
            return None;
        }
        if self.tokens[body_start].text == "{" {
            let close_brace = self.ctx.matching_within(body_start, end)?;
            self.push_block_span(header_start, body_start, close_brace, None, None, false);
            self.scan_body_nested(body_start + 1, close_brace, true);
            return Some(close_brace + 1);
        }
        let body_end = find_lambda_expr_end(self.tokens, body_start, end, self.ctx);
        if body_end < body_start {
            return None;
        }
        self.push_span(header_start, body_start, body_end, None, false);
        self.scan_body_nested(body_start, body_end + 1, false);
        Some(body_end + 1)
    }

    fn push_block_span(
        &mut self,
        header_start: usize,
        open_brace: usize,
        close_brace: usize,
        name: Option<String>,
        ctor_parens: Option<(usize, usize)>,
        has_attributes: bool,
    ) {
        self.block_bodies.push(BlockBodyInfo {
            member_start: header_start,
            open_brace,
            close_brace,
            ctor_parens,
            has_attributes,
        });
        self.push_span(header_start, open_brace, close_brace, name, true);
    }

    fn push_span(
        &mut self,
        header_start: usize,
        body_start: usize,
        body_end: usize,
        name: Option<String>,
        is_block: bool,
    ) {
        self.spans.push(FunctionSpan {
            header_start,
            body_start,
            body_end,
            start_line: self.tokens[header_start].line,
            end_line: self.tokens[body_end].end_line,
            name,
            is_block,
        });
    }

    fn skip_callable_suffix(&self, start: usize, end: usize) -> usize {
        let mut idx = start;
        while idx < end {
            match self.tokens[idx].text.as_str() {
                "{" | "=>" | ";" => return idx,
                "(" | "[" | "?[" => {
                    idx = self.ctx.matching_within(idx, end).map_or(end, |c| c + 1);
                }
                _ => idx += 1,
            }
        }
        end
    }

    fn skip_attributes(&self, start: usize, end: usize) -> usize {
        let mut idx = start;
        while idx < end && self.tokens[idx].text == "[" {
            idx = self.ctx.matching_within(idx, end).map_or(end, |c| c + 1);
        }
        idx
    }

    fn skip_braced_or_semi(&self, start: usize, end: usize) -> usize {
        let mut idx = start;
        while idx < end {
            match self.tokens[idx].text.as_str() {
                ";" => return idx + 1,
                "{" => {
                    return self
                        .ctx
                        .matching_within(idx, end)
                        .map_or(end, |c| self.skip_optional_semi(c + 1, end));
                }
                _ => idx += 1,
            }
        }
        end
    }
}

fn build_direct_children(spans: &[FunctionSpan]) -> Vec<Vec<usize>> {
    let mut children = vec![Vec::new(); spans.len()];
    let mut stack: Vec<usize> = Vec::new();
    for (idx, span) in spans.iter().enumerate() {
        while let Some(&top) = stack.last() {
            if spans[top].body_end < span.header_start {
                stack.pop();
            } else {
                break;
            }
        }
        if let Some(&parent) = stack.last() {
            children[parent].push(idx);
        }
        stack.push(idx);
    }
    children
}

fn score_span(
    tokens: &[CSharpToken],
    code_lines: &BTreeSet<u32>,
    ctx: &TokenContext,
    span: &FunctionSpan,
    child_indices: &[usize],
    all_spans: &[FunctionSpan],
) -> Function {
    let (scan_start, scan_end) = if span.is_block {
        (span.body_start + 1, span.body_end)
    } else {
        (span.body_start, span.body_end + 1)
    };
    let child_skips: Vec<(usize, usize)> = child_indices
        .iter()
        .map(|&idx| (all_spans[idx].header_start, all_spans[idx].body_end))
        .collect();
    let child_lines: Vec<(u32, u32)> = child_indices
        .iter()
        .map(|&idx| (all_spans[idx].start_line, all_spans[idx].end_line))
        .collect();

    let decision_points =
        count_decisions_in_ranges(tokens, &[(scan_start, scan_end)], &child_skips, ctx);
    let cognitive_complexity =
        compute_cognitive(tokens, &[(scan_start, scan_end)], &child_skips, ctx);
    let source_lines =
        count_lines_excluding(code_lines, span.start_line, span.end_line, &child_lines);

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

fn score_top_level(
    tokens: &[CSharpToken],
    code_lines: &BTreeSet<u32>,
    ctx: &TokenContext,
    top_ranges: &[(usize, usize)],
    all_spans: &[FunctionSpan],
) -> Option<Function> {
    let first_tok = top_ranges.first()?.0;
    let last_tok = top_ranges.last()?.1.checked_sub(1)?;
    let start_line = tokens[first_tok].line;
    let end_line = tokens[last_tok].end_line;

    let mut top_children: Vec<usize> = Vec::new();
    let mut covered_until: Option<usize> = None;
    for (idx, span) in all_spans.iter().enumerate() {
        let inside_top = top_ranges
            .iter()
            .any(|&(s, e)| span.header_start >= s && span.body_end < e);
        if !inside_top {
            continue;
        }
        if covered_until.is_some_and(|end| span.header_start <= end) {
            continue;
        }
        covered_until = Some(span.body_end);
        top_children.push(idx);
    }

    let child_skips: Vec<(usize, usize)> = top_children
        .iter()
        .map(|&idx| (all_spans[idx].header_start, all_spans[idx].body_end))
        .collect();
    let child_lines: Vec<(u32, u32)> = top_children
        .iter()
        .map(|&idx| (all_spans[idx].start_line, all_spans[idx].end_line))
        .collect();

    let mut source_lines = 0u32;
    for &(s, e) in top_ranges {
        if let Some(last) = e.checked_sub(1) {
            source_lines = source_lines.saturating_add(count_lines_excluding(
                code_lines,
                tokens[s].line,
                tokens[last].end_line,
                &child_lines,
            ));
        }
    }

    let decision_points = count_decisions_in_ranges(tokens, top_ranges, &child_skips, ctx);
    let cognitive_complexity = compute_cognitive(tokens, top_ranges, &child_skips, ctx);

    Some(Function {
        line: start_line,
        end_line,
        decision_points,
        source_lines,
        name: Some("<top-level>".to_owned()),
        cognitive_complexity,
        coverage: None,
    })
}

fn count_lines_excluding(
    code_lines: &BTreeSet<u32>,
    start_line: u32,
    end_line: u32,
    excluded: &[(u32, u32)],
) -> u32 {
    if start_line > end_line {
        return 0;
    }
    let total = code_lines.range(start_line..=end_line).count();
    if excluded.is_empty() {
        return total as u32;
    }
    let mut clipped: Vec<(u32, u32)> = excluded
        .iter()
        .filter_map(|&(a, b)| {
            let lo = a.max(start_line);
            let hi = b.min(end_line);
            (lo <= hi).then_some((lo, hi))
        })
        .collect();
    clipped.sort_unstable();
    let mut removed = 0usize;
    let mut cur: Option<(u32, u32)> = None;
    for (lo, hi) in clipped {
        match cur {
            Some((c_lo, c_hi)) if lo <= c_hi.saturating_add(1) => {
                cur = Some((c_lo, c_hi.max(hi)));
            }
            Some((c_lo, c_hi)) => {
                removed += code_lines.range(c_lo..=c_hi).count();
                cur = Some((lo, hi));
            }
            None => cur = Some((lo, hi)),
        }
    }
    if let Some((c_lo, c_hi)) = cur {
        removed += code_lines.range(c_lo..=c_hi).count();
    }
    total.saturating_sub(removed) as u32
}

fn count_decisions_in_ranges(
    tokens: &[CSharpToken],
    ranges: &[(usize, usize)],
    child_skips: &[(usize, usize)],
    ctx: &TokenContext,
) -> u32 {
    let mut decisions = 0u32;
    let mut child_pos = 0usize;
    for &(start, end) in ranges {
        let mut cursor = start;
        while cursor < end {
            while child_pos < child_skips.len() && child_skips[child_pos].1 < cursor {
                child_pos += 1;
            }
            if child_pos < child_skips.len()
                && cursor >= child_skips[child_pos].0
                && cursor <= child_skips[child_pos].1
            {
                cursor = child_skips[child_pos].1 + 1;
                child_pos += 1;
                continue;
            }
            decisions = decisions.saturating_add(decision_weight(tokens, cursor, ctx));
            cursor += 1;
        }
    }
    decisions
}

fn decision_weight(tokens: &[CSharpToken], idx: usize, ctx: &TokenContext) -> u32 {
    if ctx.is_pattern_combinator(tokens, idx) {
        return 1;
    }
    let tok = &tokens[idx];
    match tok.kind {
        CSharpKind::Keyword => match tok.text.as_str() {
            "if" | "for" | "foreach" | "while" | "catch" => 1,
            "case" => u32::from(ctx.case_is_non_fallthrough[idx]),
            _ => 0,
        },
        CSharpKind::Punct => match tok.text.as_str() {
            "&&" | "||" | "??" | "??=" => 1,
            "?" => u32::from(ctx.ternary_mask[idx]),
            "=>" => ctx.switch_expr_arm_weight[idx],
            _ => 0,
        },
        _ => 0,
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
    if let Some(op_idx) = (member_start..open_paren)
        .rev()
        .find(|&idx| tokens[idx].is_kw("operator"))
    {
        let conv_prefix = if op_idx > member_start
            && (tokens[op_idx - 1].is_kw("implicit") || tokens[op_idx - 1].is_kw("explicit"))
        {
            format!("{} ", tokens[op_idx - 1].text)
        } else {
            String::new()
        };
        let target: String = tokens[op_idx + 1..open_paren]
            .iter()
            .map(|t| t.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        return Some(format!("{conv_prefix}operator {target}").trim().to_owned());
    }
    let mut idx = open_paren - 1;
    if angle_close_count(tokens[idx].text.as_str()) > 0 {
        idx = find_matching_open_angle(tokens, member_start, idx)?.checked_sub(1)?;
    }
    if idx < member_start {
        return None;
    }
    let tok = &tokens[idx];
    if tok.kind != CSharpKind::Ident {
        return None;
    }
    let clean = tok.text.trim_start_matches('@');
    if idx > member_start && tokens[idx - 1].text == "~" {
        Some(format!("~{clean}"))
    } else {
        Some(clean.to_owned())
    }
}

fn extract_property_or_indexer_name(
    tokens: &[CSharpToken],
    member_start: usize,
    delim_idx: usize,
) -> Option<String> {
    if delim_idx <= member_start {
        return None;
    }
    if tokens[delim_idx - 1].text == "]"
        && (member_start..delim_idx).any(|idx| tokens[idx].is_kw("this"))
    {
        return Some("this[]".to_owned());
    }
    let tok = &tokens[delim_idx - 1];
    (tok.kind == CSharpKind::Ident).then(|| tok.text.trim_start_matches('@').to_owned())
}

fn is_constructor_header(
    tokens: &[CSharpToken],
    member_start: usize,
    open_paren: usize,
    name: &Option<String>,
    type_name: Option<&str>,
) -> bool {
    let Some(fn_name) = name.as_deref() else {
        return false;
    };
    if fn_name.starts_with('~') || fn_name.contains("operator") {
        return false;
    }
    if type_name.is_some_and(|tn| tn != fn_name) {
        return false;
    }
    let name_idx = open_paren.saturating_sub(1);
    tokens[member_start..name_idx].iter().all(is_ctor_modifier)
}

fn has_static_modifier(tokens: &[CSharpToken], start: usize, end: usize) -> bool {
    tokens[start..end].iter().any(|tok| tok.is_kw("static"))
}

fn is_tuple_type_paren(
    tokens: &[CSharpToken],
    member_start: usize,
    open_paren: usize,
    close_paren: usize,
) -> bool {
    if open_paren == member_start {
        return true;
    }
    let prev = &tokens[open_paren - 1];
    if prev.is_kw("operator") {
        return tokens
            .get(close_paren + 1)
            .is_some_and(|next| next.text == "(");
    }
    is_decl_modifier(prev)
        || matches!(prev.text.as_str(), "<" | "," | "(" | "ref" | "readonly")
        || prev.is_kw("override")
        || prev.is_kw("virtual")
        || prev.is_kw("extern")
        || prev.is_kw("new")
}

fn find_matching_open_angle(
    tokens: &[CSharpToken],
    min_idx: usize,
    close_angle: usize,
) -> Option<usize> {
    let mut depth = 0usize;
    for idx in (min_idx..=close_angle).rev() {
        let text = tokens[idx].text.as_str();
        let closes = angle_close_count(text);
        if closes > 0 {
            depth += closes;
        } else if text == "<" {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(idx);
            }
        }
    }
    None
}

fn walk_back_lambda_modifiers(tokens: &[CSharpToken], mut pos: usize, min_idx: usize) -> usize {
    while pos > min_idx {
        let prev = &tokens[pos - 1];
        let is_mod =
            prev.is_kw("static") || (prev.kind == CSharpKind::Ident && prev.text == "async");
        let preceded_by_dot =
            pos >= 2 && matches!(tokens[pos - 2].text.as_str(), "." | "?." | "::");
        if is_mod && !preceded_by_dot {
            pos -= 1;
        } else {
            break;
        }
    }
    pos
}

fn find_lambda_expr_end(
    tokens: &[CSharpToken],
    start: usize,
    end: usize,
    ctx: &TokenContext,
) -> usize {
    let mut depth = 0usize;
    let mut nested_ternary = 0usize;
    let mut idx = start;
    while idx < end {
        let text = tokens[idx].text.as_str();
        if is_open_delim(text) {
            depth += 1;
            idx += 1;
            continue;
        }
        if is_close_delim(text) {
            if depth == 0 {
                return idx.saturating_sub(1);
            }
            depth -= 1;
            idx += 1;
            continue;
        }
        if depth > 0 {
            idx += 1;
            continue;
        }
        if ctx.ternary_mask[idx] {
            nested_ternary += 1;
            idx += 1;
            continue;
        }
        if text == ":" {
            if nested_ternary == 0 {
                return idx.saturating_sub(1);
            }
            nested_ternary -= 1;
            idx += 1;
            continue;
        }
        if matches!(text, ";" | ",") {
            return idx.saturating_sub(1);
        }
        if text == "<"
            && let Some(after) = match_type_args(tokens, idx)
        {
            idx = after.min(end);
            continue;
        }
        idx += 1;
    }
    end.saturating_sub(1)
}

fn find_stmt_semi(tokens: &[CSharpToken], start: usize, end: usize) -> usize {
    let mut depth = 0usize;
    for (idx, tok) in tokens.iter().enumerate().take(end).skip(start) {
        let text = tok.text.as_str();
        if is_open_delim(text) {
            depth += 1;
        } else if is_close_delim(text) {
            depth = depth.saturating_sub(1);
        } else if text == ";" && depth == 0 {
            return idx;
        }
    }
    end.saturating_sub(1)
}

fn is_type_decl_at(tokens: &[CSharpToken], idx: usize) -> bool {
    let tok = &tokens[idx];
    if tok.is_kw("class") || tok.is_kw("struct") || tok.is_kw("interface") {
        return true;
    }
    tok.kind == CSharpKind::Ident
        && tok.text == "record"
        && tokens.get(idx + 1).is_some_and(|next| {
            next.is_kw("class") || next.is_kw("struct") || next.kind == CSharpKind::Ident
        })
}

fn is_decl_modifier(tok: &CSharpToken) -> bool {
    matches!(
        tok.kind,
        CSharpKind::Keyword
            if matches!(
                tok.text.as_str(),
                "public"
                    | "private"
                    | "protected"
                    | "internal"
                    | "static"
                    | "abstract"
                    | "sealed"
                    | "readonly"
                    | "ref"
                    | "unsafe"
                    | "new"
            )
    ) || (tok.kind == CSharpKind::Ident
        && matches!(
            tok.text.as_str(),
            "partial" | "file" | "async" | "required" | "scoped"
        ))
}

fn is_ctor_modifier(tok: &CSharpToken) -> bool {
    tok.kind == CSharpKind::Keyword
        && matches!(
            tok.text.as_str(),
            "public" | "private" | "protected" | "internal" | "static" | "extern" | "unsafe"
        )
}

fn is_accessor_modifier(tok: &CSharpToken) -> bool {
    (tok.kind == CSharpKind::Keyword
        && matches!(
            tok.text.as_str(),
            "public"
                | "private"
                | "protected"
                | "internal"
                | "readonly"
                | "unsafe"
                | "extern"
                | "ref"
        ))
        || (tok.kind == CSharpKind::Ident && tok.text == "scoped")
}

fn is_local_fn_modifier(tok: &CSharpToken) -> bool {
    (tok.kind == CSharpKind::Keyword
        && matches!(
            tok.text.as_str(),
            "static" | "unsafe" | "extern" | "ref" | "readonly"
        ))
        || (tok.kind == CSharpKind::Ident && matches!(tok.text.as_str(), "async" | "scoped"))
}

fn is_non_return_type_ident(word: &str) -> bool {
    matches!(word, "var" | "await" | "yield")
}

fn is_non_local_fn_name(word: &str) -> bool {
    matches!(
        word,
        "var" | "await" | "yield" | "when" | "where" | "and" | "or" | "not"
    )
}
