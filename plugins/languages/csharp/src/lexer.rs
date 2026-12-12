use std::collections::BTreeSet;

use codeint_model::contains_ascii_ignore_case;
use codeint_model::language::LowerError;
use codeint_model::scan::{ScanToken, track_delim};

use crate::preprocessor::LocalSymbols;

const MAX_NESTING_DEPTH: usize = 256;
const HEADER_COMMENT_MAX_LINE: u32 = 20;

pub(crate) struct ScannedCSharp {
    pub(crate) tokens: Vec<CSharpToken>,
    pub(crate) code_lines: BTreeSet<u32>,
    pub(crate) header_comments: String,
}

#[derive(Debug, Clone)]
pub(crate) struct CSharpToken {
    pub(crate) kind: CSharpKind,
    pub(crate) line: u32,
    pub(crate) end_line: u32,
    pub(crate) preproc_scope: u64,
    pub(crate) escaped: bool,
    pub(crate) text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CSharpKind {
    Ident,
    Keyword,
    NumberLit,
    CharLit,
    StringLit,
    Punct,
}

impl ScanToken for CSharpToken {
    fn line(&self) -> u32 {
        self.line
    }

    fn text(&self) -> &str {
        &self.text
    }

    fn is_keyword(&self, kw: &str) -> bool {
        self.is_kw(kw)
    }
}

impl CSharpToken {
    pub(crate) fn is_kw(&self, kw: &str) -> bool {
        matches!(self.kind, CSharpKind::Keyword) && self.text == kw
    }

    pub(crate) fn is_any_kw(&self, kws: &[&str]) -> bool {
        matches!(self.kind, CSharpKind::Keyword) && kws.contains(&self.text.as_str())
    }

    pub(crate) fn is_contextual_kw(&self, kw: &str) -> bool {
        matches!(self.kind, CSharpKind::Ident) && !self.escaped && self.text == kw
    }

    pub(crate) fn is_any_contextual_kw(&self, kws: &[&str]) -> bool {
        matches!(self.kind, CSharpKind::Ident) && !self.escaped && kws.contains(&self.text.as_str())
    }
}

pub(crate) fn find_matching_delim_cs(tokens: &[CSharpToken], open_idx: usize) -> Option<usize> {
    let open_tok = tokens.get(open_idx)?;
    if open_tok.kind != CSharpKind::Punct {
        return None;
    }
    let (is_bracket, inc, dec) = delim_pair_for(open_tok.text.as_str())?;
    let mut depth = 0usize;
    for (idx, token) in tokens.iter().enumerate().skip(open_idx) {
        if token.kind != CSharpKind::Punct {
            continue;
        }
        depth = step_delim_pair(depth, token.text.as_str(), is_bracket, inc, dec);
        if depth == 0 {
            return Some(idx);
        }
    }
    None
}

fn delim_pair_for(open: &str) -> Option<(bool, &'static str, &'static str)> {
    match open {
        "(" => Some((false, "(", ")")),
        "{" => Some((false, "{", "}")),
        "[" | "?[" => Some((true, "[", "]")),
        _ => None,
    }
}

fn step_delim_pair(depth: usize, text: &str, is_bracket: bool, inc: &str, dec: &str) -> usize {
    if text == inc || (is_bracket && text == "?[") {
        depth + 1
    } else if text == dec {
        depth.saturating_sub(1)
    } else {
        depth
    }
}

const CSHARP_KEYWORDS: &str = "abstract as base bool break byte case catch char checked class const continue decimal default delegate do double else enum event explicit extern false finally fixed float for foreach goto if implicit in int interface internal is lock long namespace new null object operator out override params private protected public readonly ref return sbyte sealed short sizeof stackalloc static string struct switch this throw true try typeof uint ulong unchecked unsafe ushort using virtual void volatile while";

const MULTI_CHAR_OPS: &str = ">>>= <<= >>= >>> ??= => ?? && || == != <= >= ++ -- << >> += -= *= /= %= &= |= ^= ?. ?[ :: .. ->";

fn match_multi_op(rest: &str) -> Option<&'static str> {
    let op = MULTI_CHAR_OPS.split(' ').find(|&op| rest.starts_with(op))?;
    if op == "?."
        && rest
            .as_bytes()
            .get(2)
            .is_some_and(|byte| byte.is_ascii_digit() || *byte == b'.')
    {
        return None;
    }
    Some(op)
}

fn is_csharp_keyword(word: &str) -> bool {
    CSHARP_KEYWORDS.split(' ').any(|kw| kw == word)
}

pub(crate) fn scan(text: &str) -> Result<ScannedCSharp, LowerError> {
    let mut state = LexState::new(text.strip_prefix('\u{feff}').unwrap_or(text));
    while state.pos < state.src.len() {
        state.next_token()?;
    }
    if let Some(&(open, open_line)) = state.delims.last() {
        return Err(LowerError::Unparsable(format!(
            "unclosed {:?} opened at line {open_line}",
            open as char
        )));
    }
    Ok(state.out)
}

struct PreprocFrame {
    id: u32,
    branch_taken: bool,
    in_else: bool,
}

enum StringStep {
    Continue,
    Closed,
    Unterminated,
}

#[derive(Clone, Copy)]
struct StringSegment {
    open_line: u32,
    start: usize,
    start_line: u32,
    continuation: bool,
}

enum StringStart {
    Regular {
        interpolated: bool,
    },
    Verbatim {
        interpolated: bool,
        prefix_len: usize,
    },
    Raw {
        dollar_count: usize,
        quote_count: usize,
    },
}

struct LexState<'a> {
    src: &'a str,
    pos: usize,
    line: u32,
    line_start: bool,
    delims: Vec<(u8, u32)>,
    interp_depth: usize,
    preproc: Vec<PreprocFrame>,
    local_symbols: LocalSymbols,
    next_preproc_id: u32,
    out: ScannedCSharp,
}

impl<'a> LexState<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            src,
            pos: 0,
            line: 1,
            line_start: true,
            delims: Vec::new(),
            interp_depth: 0,
            preproc: Vec::new(),
            local_symbols: LocalSymbols::default(),
            next_preproc_id: 1,
            out: ScannedCSharp {
                tokens: Vec::new(),
                code_lines: BTreeSet::new(),
                header_comments: String::new(),
            },
        }
    }

    fn alloc_preproc_id(&mut self) -> u32 {
        let id = self.next_preproc_id;
        self.next_preproc_id = self.next_preproc_id.wrapping_add(1);
        id
    }

    fn current_preproc_scope(&self) -> u64 {
        let mut hash = 0u64;
        for frame in &self.preproc {
            hash = hash
                .wrapping_mul(0x1000_0000_01b3)
                .wrapping_add(u64::from(frame.id));
        }
        hash
    }

    fn remaining(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn next_token(&mut self) -> Result<(), LowerError> {
        let rest = self.remaining();
        let first = rest.as_bytes()[0];
        if first.is_ascii_whitespace() {
            self.advance_space(first);
            return Ok(());
        }
        if !first.is_ascii()
            && let Some(ch) = rest.chars().next()
            && (ch.is_whitespace() || is_ignorable_format_char(ch))
        {
            self.pos += ch.len_utf8();
            return Ok(());
        }
        if self.try_skip_trivia(rest, first)? {
            return Ok(());
        }
        if self.try_scan_literal(rest, first)? {
            return Ok(());
        }
        self.scan_word_or_punct(rest, first)
    }

    fn advance_space(&mut self, byte: u8) {
        if byte == b'\n' {
            self.line += 1;
            self.line_start = true;
        }
        self.pos += 1;
    }

    fn try_skip_trivia(&mut self, rest: &str, first: u8) -> Result<bool, LowerError> {
        if first == b'#' && self.line_start {
            self.scan_preprocessor_directive();
            return Ok(true);
        }
        if rest.starts_with("//") {
            let start = self.pos;
            let start_line = self.line;
            self.advance_to_newline();
            self.record_header_comment(&self.src[start..self.pos], start_line);
            return Ok(true);
        }
        if rest.starts_with("/*") {
            self.scan_block_comment()?;
            return Ok(true);
        }
        Ok(false)
    }

    fn scan_preprocessor_directive(&mut self) {
        let line_start_pos = self.pos;
        self.advance_to_newline();
        let line_text = &self.src[line_start_pos..self.pos];
        let (directive, cond) = parse_directive_line(line_text);
        match directive {
            "if" => self.enter_preproc_if(cond),
            "elif" => self.handle_preproc_elif(cond),
            "else" => self.handle_preproc_else(),
            "endif" => {
                self.preproc.pop();
            }
            "define" | "undef" if !self.preproc.is_empty() => {
                self.local_symbols.set_inside_condition(cond);
            }
            "define" => self.local_symbols.define(cond),
            "undef" => self.local_symbols.undefine(cond),
            _ => {}
        }
    }

    fn enter_preproc_if(&mut self, cond: &str) {
        let active = self.local_symbols.condition_can_be_true(cond);
        let id = self.alloc_preproc_id();
        self.preproc.push(PreprocFrame {
            id,
            branch_taken: active,
            in_else: false,
        });
        if !active {
            self.skip_inactive_preproc();
        }
    }

    fn handle_preproc_elif(&mut self, cond: &str) {
        let id = self.alloc_preproc_id();
        let Some(frame) = self.preproc.last_mut().filter(|frame| !frame.in_else) else {
            return;
        };
        frame.id = id;
        let activate = !frame.branch_taken && self.local_symbols.condition_can_be_true(cond);
        if activate {
            frame.branch_taken = true;
        } else {
            self.skip_inactive_preproc();
        }
    }

    fn handle_preproc_else(&mut self) {
        let id = self.alloc_preproc_id();
        let Some(frame) = self.preproc.last_mut().filter(|frame| !frame.in_else) else {
            return;
        };
        frame.id = id;
        frame.in_else = true;
        if frame.branch_taken {
            self.skip_inactive_preproc();
        } else {
            frame.branch_taken = true;
        }
    }

    fn skip_inactive_preproc(&mut self) {
        let mut nested = 0usize;
        while self.pos < self.src.len() {
            if self.src.as_bytes()[self.pos] == b'\n' {
                self.pos += 1;
                self.line += 1;
                self.line_start = true;
            }
            let line_begin = self.pos;
            self.advance_to_newline();
            let trimmed = self.src[line_begin..self.pos].trim_start_matches([' ', '\t', '\r']);
            if !trimmed.starts_with('#') {
                continue;
            }
            let (directive, cond) = parse_directive_line(trimmed);
            if self.step_skipped_directive(directive, cond, &mut nested) {
                return;
            }
        }
    }

    fn step_skipped_directive(&mut self, directive: &str, cond: &str, nested: &mut usize) -> bool {
        match directive {
            "if" => {
                *nested += 1;
                false
            }
            "endif" => self.step_skipped_endif(nested),
            "elif" if *nested == 0 => self.try_activate_skipped_elif(cond),
            "else" if *nested == 0 => self.try_activate_skipped_else(),
            _ => false,
        }
    }

    fn step_skipped_endif(&mut self, nested: &mut usize) -> bool {
        if *nested > 0 {
            *nested -= 1;
            false
        } else {
            self.preproc.pop();
            true
        }
    }

    fn try_activate_skipped_elif(&mut self, cond: &str) -> bool {
        let id = self.alloc_preproc_id();
        let Some(frame) = self.preproc.last_mut() else {
            return false;
        };
        if frame.branch_taken || frame.in_else || !self.local_symbols.condition_can_be_true(cond) {
            return false;
        }
        frame.id = id;
        frame.branch_taken = true;
        true
    }

    fn try_activate_skipped_else(&mut self) -> bool {
        let id = self.alloc_preproc_id();
        let Some(frame) = self.preproc.last_mut().filter(|frame| !frame.in_else) else {
            return false;
        };
        frame.id = id;
        frame.in_else = true;
        if frame.branch_taken {
            return false;
        }
        frame.branch_taken = true;
        true
    }

    fn try_scan_literal(&mut self, rest: &str, first: u8) -> Result<bool, LowerError> {
        if let Some(kind) = detect_string_start(rest) {
            match kind {
                StringStart::Regular { interpolated } => self.scan_regular_string(interpolated)?,
                StringStart::Verbatim {
                    interpolated,
                    prefix_len,
                } => self.scan_verbatim_string(interpolated, prefix_len)?,
                StringStart::Raw {
                    dollar_count,
                    quote_count,
                } => self.scan_raw_string(dollar_count, quote_count)?,
            }
            return Ok(true);
        }
        if first == b'\'' {
            self.scan_char_literal()?;
            return Ok(true);
        }
        Ok(false)
    }

    fn scan_word_or_punct(&mut self, rest: &str, first: u8) -> Result<(), LowerError> {
        if first == b'@' && rest.get(1..).is_some_and(starts_ident) {
            self.pos += 1;
            let (word, _) = self.scan_ident_word(true);
            self.emit_token(CSharpKind::Ident, &word, self.line, true);
            return Ok(());
        }
        if starts_ident(rest) {
            let (word, had_escape) = self.scan_ident_word(false);
            let kind = if !had_escape && is_csharp_keyword(&word) {
                CSharpKind::Keyword
            } else {
                CSharpKind::Ident
            };
            self.emit_token(kind, &word, self.line, had_escape);
            return Ok(());
        }
        if starts_number(rest.as_bytes()) {
            self.scan_number();
            return Ok(());
        }
        self.scan_punct(rest, first)
    }

    fn advance_to_newline(&mut self) {
        let len = self
            .remaining()
            .find('\n')
            .unwrap_or(self.remaining().len());
        self.pos += len;
    }

    fn record_header_comment(&mut self, text: &str, start_line: u32) {
        if self.out.tokens.is_empty()
            && start_line <= HEADER_COMMENT_MAX_LINE
            && (!text.starts_with("///") || contains_ascii_ignore_case(text, "<auto-generated"))
        {
            self.out.header_comments.push_str(text);
            self.out.header_comments.push('\n');
        }
    }

    fn scan_block_comment(&mut self) -> Result<(), LowerError> {
        let start = self.pos;
        let start_line = self.line;
        let body = &self.src[self.pos + 2..];
        let Some(end_rel) = body.find("*/") else {
            return Err(LowerError::Unparsable(format!(
                "unclosed block comment opened at line {start_line}"
            )));
        };
        let comment_end = self.pos + 2 + end_rel + 2;
        self.line += self.src[start..comment_end]
            .bytes()
            .filter(|&b| b == b'\n')
            .count() as u32;
        self.pos = comment_end;
        self.record_header_comment(&self.src[start..comment_end], start_line);
        Ok(())
    }

    fn scan_regular_string(&mut self, interpolated: bool) -> Result<(), LowerError> {
        let mut seg = self.begin_string_segment(if interpolated { 2 } else { 1 });
        while self.pos < self.src.len() {
            match self.step_regular_string_byte(&mut seg, interpolated)? {
                StringStep::Continue => {}
                StringStep::Closed => return Ok(()),
                StringStep::Unterminated => break,
            }
        }
        Err(LowerError::Unparsable(format!(
            "unterminated string literal at line {}",
            seg.open_line
        )))
    }

    fn step_regular_string_byte(
        &mut self,
        seg: &mut StringSegment,
        interpolated: bool,
    ) -> Result<StringStep, LowerError> {
        match self.src.as_bytes()[self.pos] {
            b'\\' => Ok(if self.advance_escape_in_line() {
                StringStep::Continue
            } else {
                StringStep::Unterminated
            }),
            b'\n' | b'\r' => Ok(StringStep::Unterminated),
            b'"' => {
                self.pos += 1;
                self.finish_string_segment(*seg, !interpolated);
                Ok(StringStep::Closed)
            }
            byte if interpolated && matches!(byte, b'{' | b'}') => {
                self.step_interpolated_brace(seg, byte, false)?;
                Ok(StringStep::Continue)
            }
            _ => {
                self.pos += 1;
                Ok(StringStep::Continue)
            }
        }
    }

    fn step_interpolated_brace(
        &mut self,
        seg: &mut StringSegment,
        byte: u8,
        multiline_format: bool,
    ) -> Result<(), LowerError> {
        if byte == b'{' {
            self.step_interpolated_open(seg, multiline_format)
        } else {
            self.step_interpolated_close();
            Ok(())
        }
    }

    fn scan_verbatim_string(
        &mut self,
        interpolated: bool,
        prefix_len: usize,
    ) -> Result<(), LowerError> {
        let mut seg = self.begin_string_segment(prefix_len);
        while self.pos < self.src.len() {
            match self.src.as_bytes()[self.pos] {
                b'"' => {
                    if self.step_verbatim_quote(seg, !interpolated) {
                        return Ok(());
                    }
                }
                b'{' if interpolated => self.step_interpolated_open(&mut seg, true)?,
                b'}' if interpolated => self.step_interpolated_close(),
                b'\n' => {
                    self.line += 1;
                    self.pos += 1;
                }
                _ => self.pos += 1,
            }
        }
        Err(LowerError::Unparsable(format!(
            "unterminated verbatim string literal at line {}",
            seg.open_line
        )))
    }

    fn begin_string_segment(&mut self, prefix_len: usize) -> StringSegment {
        let seg = StringSegment {
            open_line: self.line,
            start: self.pos,
            start_line: self.line,
            continuation: false,
        };
        self.pos += prefix_len;
        seg
    }

    fn finish_string_segment(&mut self, seg: StringSegment, allow_utf8_suffix: bool) {
        if allow_utf8_suffix {
            self.consume_utf8_suffix();
        }
        self.emit_string_segment(seg.start, seg.start_line, seg.continuation);
    }

    fn step_verbatim_quote(&mut self, seg: StringSegment, allow_utf8_suffix: bool) -> bool {
        if self.src.as_bytes().get(self.pos + 1) == Some(&b'"') {
            self.pos += 2;
            return false;
        }
        self.pos += 1;
        self.finish_string_segment(seg, allow_utf8_suffix);
        true
    }

    fn step_interpolated_open(
        &mut self,
        seg: &mut StringSegment,
        multiline_format: bool,
    ) -> Result<(), LowerError> {
        if self.src.as_bytes().get(self.pos + 1) == Some(&b'{') {
            self.pos += 2;
            return Ok(());
        }
        self.emit_string_segment(seg.start, seg.start_line, seg.continuation);
        self.scan_interpolation_hole(1, seg.open_line, multiline_format)?;
        seg.start = self.pos;
        seg.start_line = self.line;
        seg.continuation = true;
        Ok(())
    }

    fn step_interpolated_close(&mut self) {
        if self.src.as_bytes().get(self.pos + 1) == Some(&b'}') {
            self.pos += 2;
        } else {
            self.pos += 1;
        }
    }

    fn scan_raw_string(
        &mut self,
        dollar_count: usize,
        quote_count: usize,
    ) -> Result<(), LowerError> {
        let mut seg = self.begin_string_segment(dollar_count + quote_count);
        while self.pos < self.src.len() {
            match self.src.as_bytes()[self.pos] {
                b'"' => {
                    let run = count_leading_byte(&self.src.as_bytes()[self.pos..], b'"');
                    self.pos += run;
                    if run >= quote_count {
                        self.finish_string_segment(seg, dollar_count == 0);
                        return Ok(());
                    }
                }
                b'{' if dollar_count > 0 => {
                    self.step_raw_interpolation_open(&mut seg, dollar_count)?;
                }
                b'\n' => {
                    self.line += 1;
                    self.pos += 1;
                }
                _ => self.pos += 1,
            }
        }
        Err(LowerError::Unparsable(format!(
            "unterminated raw string literal at line {}",
            seg.open_line
        )))
    }

    fn step_raw_interpolation_open(
        &mut self,
        seg: &mut StringSegment,
        dollar_count: usize,
    ) -> Result<(), LowerError> {
        let run = count_leading_byte(&self.src.as_bytes()[self.pos..], b'{');
        if run < dollar_count {
            self.pos += run;
            return Ok(());
        }
        self.pos += run - dollar_count;
        self.emit_string_segment(seg.start, seg.start_line, seg.continuation);
        self.scan_interpolation_hole(dollar_count, seg.open_line, true)?;
        seg.start = self.pos;
        seg.start_line = self.line;
        seg.continuation = true;
        Ok(())
    }

    fn scan_interpolation_hole(
        &mut self,
        brace_count: usize,
        open_line: u32,
        multiline_format: bool,
    ) -> Result<(), LowerError> {
        if self.interp_depth >= MAX_NESTING_DEPTH || self.delims.len() >= MAX_NESTING_DEPTH {
            return Err(LowerError::Unparsable(format!(
                "delimiters nested deeper than {MAX_NESTING_DEPTH} at line {}",
                self.line
            )));
        }
        self.pos += brace_count;
        let open_tok_line = self.line;
        self.delims.push((b'{', open_tok_line));
        self.emit(CSharpKind::Punct, "{", open_tok_line);
        let base_depth = self.delims.len();
        self.interp_depth += 1;
        let result =
            self.run_interpolation_body(brace_count, base_depth, open_line, multiline_format);
        self.interp_depth -= 1;
        result
    }

    fn run_interpolation_body(
        &mut self,
        brace_count: usize,
        base_depth: usize,
        open_line: u32,
        multiline_format: bool,
    ) -> Result<(), LowerError> {
        while self.pos < self.src.len() {
            let first = self.src.as_bytes()[self.pos];
            if first.is_ascii_whitespace() {
                self.advance_space(first);
                continue;
            }
            if self.delims.len() == base_depth {
                if has_leading_bytes(&self.src.as_bytes()[self.pos..], b'}', brace_count) {
                    self.close_interpolation_hole(brace_count);
                    return Ok(());
                }
                if first == b':' && self.src.as_bytes().get(self.pos + 1) != Some(&b':') {
                    return self.consume_interpolation_format(
                        brace_count,
                        open_line,
                        multiline_format,
                    );
                }
            }
            self.next_token()?;
        }
        Err(LowerError::Unparsable(format!(
            "unterminated string interpolation at line {open_line}"
        )))
    }

    fn consume_interpolation_format(
        &mut self,
        brace_count: usize,
        open_line: u32,
        multiline_format: bool,
    ) -> Result<(), LowerError> {
        self.pos += 1;
        while self.pos < self.src.len() {
            let byte = self.src.as_bytes()[self.pos];
            if has_leading_bytes(&self.src.as_bytes()[self.pos..], b'}', brace_count) {
                self.close_interpolation_hole(brace_count);
                return Ok(());
            }
            if matches!(byte, b'\n' | b'\r') {
                if !multiline_format {
                    break;
                }
                if byte == b'\n' {
                    self.line += 1;
                }
            }
            self.pos += 1;
        }
        Err(LowerError::Unparsable(format!(
            "unterminated string interpolation at line {open_line}"
        )))
    }

    fn close_interpolation_hole(&mut self, brace_count: usize) {
        self.pos += brace_count;
        self.delims.pop();
        self.emit(CSharpKind::Punct, "}", self.line);
    }

    fn advance_escape_in_line(&mut self) -> bool {
        let next_pos = self.pos + 1;
        let Some(ch) = self.src.get(next_pos..).and_then(|s| s.chars().next()) else {
            return false;
        };
        if matches!(ch, '\n' | '\r') {
            return false;
        }
        self.pos = next_pos + ch.len_utf8();
        true
    }

    fn consume_utf8_suffix(&mut self) {
        let rest = self.remaining();
        if (rest.starts_with("u8") || rest.starts_with("U8"))
            && !rest
                .get(2..)
                .and_then(|tail| tail.chars().next())
                .is_some_and(|ch| ch == '_' || ch.is_alphanumeric())
        {
            self.pos += 2;
        }
    }

    fn scan_char_literal(&mut self) -> Result<(), LowerError> {
        let start = self.pos;
        let start_line = self.line;
        self.pos += 1;
        let mut units = 0usize;
        while self.pos < self.src.len() {
            let byte = self.src.as_bytes()[self.pos];
            match byte {
                b'\\' => {
                    if !self.advance_escape_in_line() {
                        break;
                    }
                    units += 1;
                }
                b'\n' | b'\r' => break,
                b'\'' if units > 0 => {
                    self.pos += 1;
                    self.emit(CSharpKind::CharLit, &self.src[start..self.pos], start_line);
                    return Ok(());
                }
                b'\'' => {
                    return Err(LowerError::Unparsable(format!(
                        "empty character literal at line {start_line}"
                    )));
                }
                _ => {
                    let ch = self.remaining().chars().next().unwrap_or('\0');
                    self.pos += ch.len_utf8();
                    units += 1;
                }
            }
        }
        Err(LowerError::Unparsable(format!(
            "unterminated character literal at line {start_line}"
        )))
    }

    fn scan_ident_word(&mut self, verbatim: bool) -> (String, bool) {
        let start = self.pos;
        let mut decoded = String::new();
        let mut had_escape = false;
        while let Some((ch, len, escaped)) = next_ident_char(self.remaining()) {
            if !is_ident_continue(ch) {
                break;
            }
            if escaped && !had_escape {
                if verbatim {
                    decoded.push('@');
                }
                decoded.push_str(&self.src[start..self.pos]);
                had_escape = true;
            }
            if had_escape {
                decoded.push(ch);
            }
            self.pos += len;
        }
        if had_escape {
            (decoded, true)
        } else if verbatim {
            (self.src[start - 1..self.pos].to_owned(), false)
        } else {
            (self.src[start..self.pos].to_owned(), false)
        }
    }

    fn scan_number(&mut self) {
        let start = self.pos;
        if self.has_radix_prefix(b'x', b'X') {
            self.pos += 2;
            self.consume_while(|b| b.is_ascii_hexdigit() || b == b'_');
        } else if self.has_radix_prefix(b'b', b'B') {
            self.pos += 2;
            self.consume_while(|b| matches!(b, b'0' | b'1' | b'_'));
        } else {
            self.scan_decimal_body();
        }
        self.consume_number_suffix();
        self.emit(CSharpKind::NumberLit, &self.src[start..self.pos], self.line);
    }

    fn has_radix_prefix(&self, lower: u8, upper: u8) -> bool {
        let bytes = self.src.as_bytes();
        bytes[self.pos] == b'0'
            && bytes
                .get(self.pos + 1)
                .is_some_and(|&b| b == lower || b == upper)
    }

    fn scan_decimal_body(&mut self) {
        let bytes = self.src.as_bytes();
        self.consume_while(|b| b.is_ascii_digit() || b == b'_');
        if bytes.get(self.pos) == Some(&b'.')
            && bytes.get(self.pos + 1).is_some_and(u8::is_ascii_digit)
        {
            self.pos += 1;
            self.consume_while(|b| b.is_ascii_digit() || b == b'_');
        }
        if bytes
            .get(self.pos)
            .is_some_and(|b| matches!(b, b'e' | b'E'))
        {
            self.consume_exponent();
        }
    }

    fn consume_while(&mut self, predicate: impl Fn(u8) -> bool) {
        let bytes = self.src.as_bytes();
        while self.pos < bytes.len() && predicate(bytes[self.pos]) {
            self.pos += 1;
        }
    }

    fn consume_exponent(&mut self) {
        let bytes = self.src.as_bytes();
        let mut look = self.pos + 1;
        if bytes.get(look).is_some_and(|b| matches!(b, b'+' | b'-')) {
            look += 1;
        }
        if bytes.get(look).is_some_and(u8::is_ascii_digit) {
            self.pos = look;
            self.consume_while(|b| b.is_ascii_digit() || b == b'_');
        }
    }

    fn consume_number_suffix(&mut self) {
        let bytes = self.src.as_bytes();
        let mut count = 0usize;
        while count < 2
            && self.pos < bytes.len()
            && matches!(
                bytes[self.pos],
                b'f' | b'F' | b'd' | b'D' | b'm' | b'M' | b'u' | b'U' | b'l' | b'L'
            )
        {
            self.pos += 1;
            count += 1;
        }
    }

    fn scan_punct(&mut self, rest: &str, first: u8) -> Result<(), LowerError> {
        let line = self.line;
        if let Some(op) = match_multi_op(rest) {
            self.pos += op.len();
            if op == "?[" {
                self.push_delim_checked(b'[', line)?;
            }
            self.emit(CSharpKind::Punct, op, line);
            return Ok(());
        }
        if !is_single_punct(first) {
            let bad = rest.chars().next().unwrap_or(first as char);
            return Err(LowerError::Unparsable(format!(
                "unexpected character {bad:?} at line {line}"
            )));
        }
        let slice = &self.src[self.pos..self.pos + 1];
        self.pos += 1;
        if matches!(slice, "(" | "{" | "[") {
            self.push_delim_checked(slice.as_bytes()[0], line)?;
        } else {
            track_delim(&mut self.delims, slice, line)?;
        }
        self.emit(CSharpKind::Punct, slice, line);
        Ok(())
    }

    fn push_delim_checked(&mut self, delim: u8, line: u32) -> Result<(), LowerError> {
        if self.delims.len() >= MAX_NESTING_DEPTH {
            return Err(LowerError::Unparsable(format!(
                "delimiters nested deeper than {MAX_NESTING_DEPTH} at line {line}"
            )));
        }
        self.delims.push((delim, line));
        Ok(())
    }

    fn emit(&mut self, kind: CSharpKind, text: &str, line: u32) {
        self.emit_token(kind, text, line, false);
    }

    fn emit_token(&mut self, kind: CSharpKind, text: &str, line: u32, escaped: bool) {
        self.out.code_lines.insert(line);
        self.line_start = false;
        let preproc_scope = self.current_preproc_scope();
        self.out.tokens.push(CSharpToken {
            kind,
            line,
            end_line: line,
            preproc_scope,
            escaped,
            text: text.to_owned(),
        });
    }

    fn emit_string_segment(&mut self, start: usize, start_line: u32, continuation: bool) {
        for ln in start_line..=self.line {
            self.out.code_lines.insert(ln);
        }
        self.line_start = false;
        let preproc_scope = self.current_preproc_scope();
        let raw = &self.src[start..self.pos];
        let text = if continuation {
            format!("\"{raw}")
        } else {
            raw.to_owned()
        };
        self.out.tokens.push(CSharpToken {
            kind: CSharpKind::StringLit,
            line: start_line,
            end_line: self.line,
            preproc_scope,
            escaped: false,
            text,
        });
    }
}

fn parse_directive_line(line: &str) -> (&str, &str) {
    let after_hash = line
        .trim_start()
        .strip_prefix('#')
        .unwrap_or(line)
        .trim_start();
    let name_len = after_hash
        .bytes()
        .take_while(u8::is_ascii_alphabetic)
        .count();
    let name = &after_hash[..name_len];
    let rest = after_hash[name_len..].trim();
    let cond = rest.split("//").next().unwrap_or("").trim();
    (name, cond)
}

fn count_leading_byte(bytes: &[u8], target: u8) -> usize {
    bytes.iter().take_while(|&&b| b == target).count()
}

fn has_leading_bytes(bytes: &[u8], target: u8, count: usize) -> bool {
    bytes.len() >= count && bytes[..count].iter().all(|&b| b == target)
}

fn detect_string_start(rest: &str) -> Option<StringStart> {
    let bytes = rest.as_bytes();
    let dollars = count_leading_byte(bytes, b'$');
    if dollars > 0 {
        let quotes = count_leading_byte(&bytes[dollars..], b'"');
        if quotes >= 3 {
            return Some(StringStart::Raw {
                dollar_count: dollars,
                quote_count: quotes,
            });
        }
        if dollars == 1 {
            if rest.starts_with("$@\"") {
                return Some(StringStart::Verbatim {
                    interpolated: true,
                    prefix_len: 3,
                });
            }
            if rest.starts_with("$\"") {
                return Some(StringStart::Regular { interpolated: true });
            }
        }
        return None;
    }
    let quotes = count_leading_byte(bytes, b'"');
    if quotes >= 3 {
        return Some(StringStart::Raw {
            dollar_count: 0,
            quote_count: quotes,
        });
    }
    if rest.starts_with("@$\"") {
        return Some(StringStart::Verbatim {
            interpolated: true,
            prefix_len: 3,
        });
    }
    if rest.starts_with("@\"") {
        return Some(StringStart::Verbatim {
            interpolated: false,
            prefix_len: 2,
        });
    }
    if quotes >= 1 {
        return Some(StringStart::Regular {
            interpolated: false,
        });
    }
    None
}

fn is_ignorable_format_char(ch: char) -> bool {
    matches!(
        ch,
        '\u{00ad}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{feff}'
    )
}

fn starts_ident(rest: &str) -> bool {
    next_ident_char(rest).is_some_and(|(ch, _, _)| ch == '_' || ch.is_alphabetic())
}

fn is_ident_continue(ch: char) -> bool {
    ch == '_' || ch.is_alphanumeric() || is_ignorable_format_char(ch)
}

fn next_ident_char(rest: &str) -> Option<(char, usize, bool)> {
    if rest.starts_with('\\') {
        let (ch, len) = parse_unicode_escape(rest)?;
        return Some((ch, len, true));
    }
    let ch = rest.chars().next()?;
    Some((ch, ch.len_utf8(), false))
}

fn parse_unicode_escape(rest: &str) -> Option<(char, usize)> {
    let bytes = rest.as_bytes();
    let hex_len = match *bytes.get(1)? {
        b'u' => 4,
        b'U' => 8,
        _ => return None,
    };
    let hex = rest.get(2..2 + hex_len)?;
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let code = u32::from_str_radix(hex, 16).ok()?;
    Some((char::from_u32(code)?, 2 + hex_len))
}

fn starts_number(bytes: &[u8]) -> bool {
    bytes[0].is_ascii_digit() || (bytes[0] == b'.' && bytes.get(1).is_some_and(u8::is_ascii_digit))
}

fn is_single_punct(byte: u8) -> bool {
    matches!(
        byte,
        b'(' | b')'
            | b'{'
            | b'}'
            | b'['
            | b']'
            | b';'
            | b','
            | b'.'
            | b'+'
            | b'-'
            | b'*'
            | b'/'
            | b'%'
            | b'&'
            | b'|'
            | b'^'
            | b'!'
            | b'~'
            | b'<'
            | b'>'
            | b'='
            | b'?'
            | b':'
    )
}
