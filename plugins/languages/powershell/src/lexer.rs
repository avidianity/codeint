mod strings;
#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::collections::BTreeSet;

use codeint_model::language::LowerError;

pub(crate) const MAX_NESTING_DEPTH: usize = 256;
const MAX_UNESCAPED_BODY_COPIES: usize = 16;

#[derive(Clone, Debug)]
pub(crate) struct PsToken {
    pub(crate) text: String,
    pub(crate) kind: PsTokenKind,
    pub(crate) line: u32,
    pub(crate) end_line: u32,
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) sub_tokens: Vec<Vec<PsToken>>,
    pub(crate) has_escape: bool,
    pub(crate) has_interpolation: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PsTokenKind {
    Word,
    Variable,
    Number,
    String,
    DashWord,
    Operator,
    Newline,
}

pub(crate) struct LexedPowerShell {
    pub(crate) tokens: Vec<PsToken>,
    pub(crate) code_lines: BTreeSet<u32>,
    pub(crate) header_comments: Vec<String>,
    pub(crate) requires_directives: Vec<(u32, String)>,
}

pub(crate) struct Scanner<'a> {
    pub(crate) bytes: &'a [u8],
    pub(crate) src: &'a str,
    pub(crate) line: u32,
    pub(crate) pos: usize,
    nesting: usize,
    body_copies: usize,
    record: SourceRecord,
}

#[derive(Default)]
struct SourceRecord {
    saw_code: bool,
    code_lines: BTreeSet<u32>,
    header_comments: Vec<String>,
    requires_directives: Vec<(u32, String)>,
}

pub(crate) fn scan(source: &str) -> Result<LexedPowerShell, LowerError> {
    let mut scanner = Scanner {
        bytes: source.as_bytes(),
        src: source,
        line: 1,
        pos: if source.starts_with('\u{feff}') { 3 } else { 0 },
        nesting: 0,
        body_copies: 0,
        record: SourceRecord::default(),
    };
    let tokens = scanner.scan_stream()?;
    Ok(LexedPowerShell {
        tokens,
        code_lines: scanner.record.code_lines,
        header_comments: scanner.record.header_comments,
        requires_directives: scanner.record.requires_directives,
    })
}

impl PsToken {
    pub(crate) fn simple(kind: PsTokenKind, text: String, line: u32, end_line: u32) -> Self {
        Self {
            text,
            kind,
            line,
            end_line,
            start: 0,
            end: 0,
            sub_tokens: Vec::new(),
            has_escape: false,
            has_interpolation: false,
        }
    }

    pub(crate) fn is_adjacent(&self, next: &Self) -> bool {
        self.end > 0 && self.end == next.start
    }

    pub(crate) fn is_word_ci(&self, expected: &str) -> bool {
        self.kind == PsTokenKind::Word
            && !self.has_escape
            && self.text.eq_ignore_ascii_case(expected)
    }

    pub(crate) fn is_dash_ci(&self, expected: &str) -> bool {
        self.kind == PsTokenKind::DashWord && self.text.eq_ignore_ascii_case(expected)
    }

    pub(crate) fn is_op(&self, expected: &str) -> bool {
        self.kind == PsTokenKind::Operator && self.text == expected
    }

    pub(crate) fn is_newline(&self) -> bool {
        self.kind == PsTokenKind::Newline
    }
}

impl<'a> Scanner<'a> {
    fn scan_subexpression(
        &mut self,
        body: Cow<'_, str>,
        line: u32,
    ) -> Result<Vec<PsToken>, LowerError> {
        let body_copies = self.body_copies + usize::from(matches!(body, Cow::Owned(_)));
        if body_copies > MAX_UNESCAPED_BODY_COPIES {
            return Err(LowerError::Unparsable(format!(
                "escaped double quotes nested deeper than {MAX_UNESCAPED_BODY_COPIES} subexpressions at line {line}"
            )));
        }
        if self.nesting >= MAX_NESTING_DEPTH {
            return Err(LowerError::Unparsable(format!(
                "delimiters and subexpressions nested deeper than {MAX_NESTING_DEPTH} levels at line {line}"
            )));
        }
        let mut nested = Scanner {
            bytes: body.as_bytes(),
            src: &body,
            line,
            pos: 0,
            nesting: self.nesting + 1,
            body_copies,
            record: std::mem::take(&mut self.record),
        };
        let result = nested.scan_stream();
        self.record = nested.record;
        result
    }

    pub(crate) fn mark_code_range(&mut self, start_line: u32, end_line: u32) {
        self.record.saw_code = true;
        self.record.code_lines.extend(start_line..=end_line);
    }

    pub(crate) fn mark_code_line(&mut self, line: u32) {
        self.mark_code_range(line, line);
    }

    pub(crate) fn consume_line_continuation(&mut self) -> bool {
        let rest = &self.bytes[self.pos..];
        let step = if rest.starts_with(b"`\r\n") {
            3
        } else if rest.starts_with(b"`\n") {
            2
        } else {
            return false;
        };
        self.pos += step;
        self.line += 1;
        true
    }

    pub(crate) fn advance_newline(&mut self) {
        self.pos += if self.bytes[self.pos..].starts_with(b"\r\n") {
            2
        } else {
            1
        };
        self.line += 1;
    }

    pub(crate) fn advance_char(&mut self) -> Option<char> {
        let ch = self.src[self.pos..].chars().next()?;
        self.pos += ch.len_utf8();
        self.line += u32::from(ch == '\n');
        Some(ch)
    }

    pub(crate) fn peek_char(&self) -> Option<char> {
        self.remaining().chars().next()
    }

    pub(crate) fn peek_at(&self, offset: usize) -> Option<u8> {
        self.bytes.get(self.pos + offset).copied()
    }

    pub(crate) fn peek(&self) -> Option<u8> {
        self.peek_at(0)
    }

    pub(crate) fn remaining(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn scan_stream(&mut self) -> Result<Vec<PsToken>, LowerError> {
        let mut tokens = Vec::new();
        let mut delims: Vec<(u8, u32)> = Vec::new();
        let mut mode = LexModeTracker::new();
        while self.pos < self.bytes.len() {
            if self.skip_inline_whitespace() || self.pos >= self.bytes.len() {
                continue;
            }
            if self.try_scan_trivia(&mut tokens, &mut mode)? {
                continue;
            }
            if self.nesting > 0 && delims.is_empty() && self.peek() == Some(b')') {
                self.pos += 1;
                return Ok(tokens);
            }
            let token_start = self.pos;
            let mut token = self.scan_next_token(&mut delims, &mut mode, &tokens)?;
            token.start = token_start;
            token.end = self.pos;
            mode.advance(&token);
            tokens.push(token);
        }
        self.finish_stream(delims, tokens)
    }

    fn finish_stream(
        &self,
        delims: Vec<(u8, u32)>,
        tokens: Vec<PsToken>,
    ) -> Result<Vec<PsToken>, LowerError> {
        if let Some(&(open, open_line)) = delims.last() {
            return Err(LowerError::Unparsable(format!(
                "unclosed {:?} opened at line {open_line}",
                open as char
            )));
        }
        if self.nesting > 0 {
            return Err(LowerError::Unparsable(format!(
                "unterminated subexpression before line {}",
                self.line
            )));
        }
        Ok(tokens)
    }

    fn skip_inline_whitespace(&mut self) -> bool {
        let start = self.pos;
        while self.pos < self.bytes.len() {
            if self.advance_ascii_inline_ws() || self.consume_line_continuation() {
                continue;
            }
            if let Some(len) = self.unicode_inline_ws_len() {
                self.pos += len;
                continue;
            }
            break;
        }
        self.pos > start
    }

    fn advance_ascii_inline_ws(&mut self) -> bool {
        let byte = self.bytes[self.pos];
        let is_ws = matches!(byte, b' ' | b'\t' | 0x0b | 0x0c)
            || (byte == b'\r' && self.peek_at(1) != Some(b'\n'));
        if is_ws {
            self.pos += 1;
        }
        is_ws
    }

    fn unicode_inline_ws_len(&self) -> Option<usize> {
        if self.bytes[self.pos].is_ascii() {
            return None;
        }
        let ch = self.peek_char()?;
        (ch.is_whitespace() && ch != '\n' && ch != '\r').then(|| ch.len_utf8())
    }

    fn try_scan_trivia(
        &mut self,
        tokens: &mut Vec<PsToken>,
        mode: &mut LexModeTracker,
    ) -> Result<bool, LowerError> {
        let ch = self.bytes[self.pos];
        if ch == b'\n' || (ch == b'\r' && self.peek_at(1) == Some(b'\n')) {
            let line = self.line;
            self.advance_newline();
            mode.on_newline();
            tokens.push(PsToken::simple(
                PsTokenKind::Newline,
                "\n".to_owned(),
                line,
                line,
            ));
            return Ok(true);
        }
        if ch == b'#' {
            self.scan_line_comment();
            return Ok(true);
        }
        if ch == b'<' && self.peek_at(1) == Some(b'#') {
            self.scan_block_comment()?;
            return Ok(true);
        }
        Ok(false)
    }

    fn scan_line_comment(&mut self) {
        let start = self.pos;
        let line = self.line;
        while let Some(ch) = self.peek() {
            if ch == b'\n' || ch == b'\r' {
                break;
            }
            self.pos += 1;
        }
        let comment = &self.src[start..self.pos];
        if is_requires_directive(comment) {
            self.record
                .requires_directives
                .push((line, comment.to_owned()));
        } else if !self.record.saw_code {
            self.record.header_comments.push(comment.to_owned());
        }
    }

    fn scan_block_comment(&mut self) -> Result<(), LowerError> {
        let start = self.pos;
        let start_line = self.line;
        self.pos += 2;
        while self.pos < self.bytes.len() {
            if self.bytes[self.pos] == b'#' && self.peek_at(1) == Some(b'>') {
                self.pos += 2;
                if !self.record.saw_code {
                    self.record
                        .header_comments
                        .push(self.src[start..self.pos].to_owned());
                }
                return Ok(());
            }
            if self.bytes[self.pos] == b'\n' {
                self.line += 1;
                self.pos += 1;
            } else {
                self.advance_char();
            }
        }
        Err(LowerError::Unparsable(format!(
            "unclosed block comment opened at line {start_line}"
        )))
    }

    fn scan_next_token(
        &mut self,
        delims: &mut Vec<(u8, u32)>,
        mode: &mut LexModeTracker,
        tokens: &[PsToken],
    ) -> Result<PsToken, LowerError> {
        if let Some(tok) = strings::try_scan_string_or_herestring(self)? {
            return Ok(tok);
        }
        let first = self.bytes[self.pos];
        if first == b'$' || first == b'@' {
            return self.scan_sigil_token(first, delims);
        }
        if let Some(tok) = self.try_scan_special_word_or_number() {
            return Ok(tok);
        }
        if let Some(tok) = self.try_scan_operator(delims, mode, tokens)? {
            return Ok(tok);
        }
        Ok(self.scan_word())
    }

    fn try_scan_special_word_or_number(&mut self) -> Option<PsToken> {
        self.try_scan_stop_parsing()
            .or_else(|| self.try_scan_dash_word())
            .or_else(|| self.try_scan_redirection())
            .or_else(|| self.try_scan_number())
    }

    fn try_scan_stop_parsing(&mut self) -> Option<PsToken> {
        if !self.bytes[self.pos..].starts_with(b"--%") {
            return None;
        }
        if self
            .bytes
            .get(self.pos + 3)
            .is_some_and(|b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n' | b'|' | b'&'))
        {
            return None;
        }
        let start = self.pos;
        let line = self.line;
        self.advance_stop_parsing_body();
        self.mark_code_line(line);
        let text = self.src[start..self.pos].trim_end().to_owned();
        Some(PsToken::simple(PsTokenKind::Word, text, line, line))
    }

    fn advance_stop_parsing_body(&mut self) {
        let mut in_double_quote = false;
        while self.pos < self.bytes.len() {
            let byte = self.bytes[self.pos];
            if matches!(byte, b'\n' | b'\r') {
                break;
            }
            if !in_double_quote && self.at_stop_parsing_chain_end(byte) {
                break;
            }
            if byte == b'"' {
                in_double_quote = !in_double_quote;
            }
            self.pos += 1;
        }
    }

    fn at_stop_parsing_chain_end(&self, byte: u8) -> bool {
        byte == b'|' || (byte == b'&' && self.bytes.get(self.pos + 1) == Some(&b'&'))
    }

    fn emit_delim_op(
        &mut self,
        delims: &mut Vec<(u8, u32)>,
        open: u8,
        op: &str,
    ) -> Result<PsToken, LowerError> {
        let line = self.line;
        self.pos += op.len();
        self.mark_code_line(line);
        self.push_delim(delims, open, line)?;
        Ok(PsToken::simple(
            PsTokenKind::Operator,
            op.to_owned(),
            line,
            line,
        ))
    }

    fn emit_single_op(&mut self, op: &str) -> PsToken {
        let line = self.line;
        self.pos += 1;
        self.mark_code_line(line);
        PsToken::simple(PsTokenKind::Operator, op.to_owned(), line, line)
    }

    fn next_starts_var_ident(&self) -> bool {
        self.src
            .get(self.pos + 1..)
            .and_then(|s| s.chars().next())
            .is_some_and(is_var_ident_char)
    }

    fn scan_sigil_token(
        &mut self,
        sigil: u8,
        delims: &mut Vec<(u8, u32)>,
    ) -> Result<PsToken, LowerError> {
        let next = self.peek_at(1);
        if next == Some(b'(') {
            let op = if sigil == b'$' { "$(" } else { "@(" };
            return self.emit_delim_op(delims, b'(', op);
        }
        if next == Some(b'{') {
            return if sigil == b'$' {
                self.scan_braced_variable()
            } else {
                self.emit_delim_op(delims, b'{', "@{")
            };
        }
        if sigil == b'$' && next.is_some_and(|b| matches!(b, b'?' | b'$' | b'^')) {
            return Ok(self.emit_two_byte_var());
        }
        if self.next_starts_var_ident() {
            return Ok(self.scan_named_variable(sigil));
        }
        Ok(self.emit_single_op(if sigil == b'$' { "$" } else { "@" }))
    }

    fn emit_two_byte_var(&mut self) -> PsToken {
        let start = self.pos;
        let line = self.line;
        self.pos += 2;
        self.mark_code_line(line);
        PsToken::simple(
            PsTokenKind::Variable,
            self.src[start..self.pos].to_owned(),
            line,
            line,
        )
    }

    fn scan_braced_variable(&mut self) -> Result<PsToken, LowerError> {
        let start = self.pos;
        let start_line = self.line;
        self.pos += 2;
        self.skip_braced_variable_body(start_line)?;
        let end_line = self.line;
        self.mark_code_range(start_line, end_line);
        Ok(PsToken::simple(
            PsTokenKind::Variable,
            self.src[start..self.pos].to_owned(),
            start_line,
            end_line,
        ))
    }

    pub(super) fn skip_braced_variable_body(&mut self, start_line: u32) -> Result<(), LowerError> {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b'`' => self.consume_braced_backtick_escape(),
                b'}' => {
                    self.pos += 1;
                    return Ok(());
                }
                _ => {
                    self.advance_char();
                }
            }
        }
        Err(LowerError::Unparsable(format!(
            "unterminated braced variable at line {start_line}"
        )))
    }

    fn consume_braced_backtick_escape(&mut self) {
        self.pos += 1;
        if self.peek() == Some(b'u') && self.peek_at(1) == Some(b'{') {
            self.pos += 2;
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_hexdigit() {
                self.pos += 1;
            }
            if self.peek() == Some(b'}') {
                self.pos += 1;
            }
            return;
        }
        self.advance_char();
    }

    fn scan_named_variable(&mut self, prefix: u8) -> PsToken {
        let start = self.pos;
        let start_line = self.line;
        self.pos += 1;
        while let Some(ch) = self.peek_char() {
            if is_var_ident_char(ch) {
                self.pos += ch.len_utf8();
            } else if ch == ':'
                && prefix == b'$'
                && self.peek_at(1) != Some(b':')
                && self
                    .src
                    .get(self.pos + 1..)
                    .and_then(|s| s.chars().next())
                    .is_some_and(is_var_ident_char)
            {
                self.pos += 1;
            } else {
                break;
            }
        }
        self.mark_code_line(start_line);
        PsToken::simple(
            PsTokenKind::Variable,
            self.src[start..self.pos].to_owned(),
            start_line,
            start_line,
        )
    }

    fn try_scan_dash_word(&mut self) -> Option<PsToken> {
        let dash_len = dash_char_len(self.remaining())?;
        let after = self.src.get(self.pos + dash_len..)?;
        let next_char = after.chars().next()?;
        if !next_char.is_ascii_alphabetic() {
            return None;
        }
        let start_line = self.line;
        self.pos += dash_len;
        let name_start = self.pos;
        while let Some(ch) = self.peek_char() {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
        let mut text = String::with_capacity(1 + (self.pos - name_start));
        text.push('-');
        text.push_str(&self.src[name_start..self.pos]);
        self.mark_code_line(start_line);
        Some(PsToken::simple(
            PsTokenKind::DashWord,
            text,
            start_line,
            start_line,
        ))
    }

    fn try_scan_redirection(&mut self) -> Option<PsToken> {
        let rest = &self.bytes[self.pos..];
        let matched_len = redirection_prefix_len(rest)?;
        let start_line = self.line;
        let text = self.src[self.pos..self.pos + matched_len].to_owned();
        self.pos += matched_len;
        self.mark_code_line(start_line);
        Some(PsToken::simple(
            PsTokenKind::Operator,
            text,
            start_line,
            start_line,
        ))
    }

    fn try_scan_number(&mut self) -> Option<PsToken> {
        if !self.peek()?.is_ascii_digit() {
            return None;
        }
        let start = self.pos;
        let start_line = self.line;
        let body_end = scan_number_mantissa(self.bytes, start);
        let cursor = validate_number_tail(self.src, self.bytes, body_end)?;
        self.pos = cursor;
        self.mark_code_line(start_line);
        Some(PsToken::simple(
            PsTokenKind::Number,
            self.src[start..cursor].to_owned(),
            start_line,
            start_line,
        ))
    }

    fn try_scan_operator(
        &mut self,
        delims: &mut Vec<(u8, u32)>,
        mode: &LexModeTracker,
        tokens: &[PsToken],
    ) -> Result<Option<PsToken>, LowerError> {
        let rest = self.remaining();
        if starts_relative_path_prefix(rest) {
            return Ok(None);
        }
        if let Some(tok) = self.try_scan_unicode_dash_op(rest) {
            return Ok(Some(tok));
        }
        let Some(op) = match_operator(rest.as_bytes()) else {
            return Ok(None);
        };
        let token_start = self.pos;
        let start_line = self.line;
        self.pos += op.len();
        self.mark_code_line(start_line);
        if mode.is_bare_bracket(op, delims, tokens, token_start) {
            return Ok(Some(PsToken::simple(
                PsTokenKind::Word,
                op.to_owned(),
                start_line,
                start_line,
            )));
        }
        self.track_operator_delim(delims, op, start_line)?;
        Ok(Some(PsToken::simple(
            PsTokenKind::Operator,
            op.to_owned(),
            start_line,
            start_line,
        )))
    }

    fn try_scan_unicode_dash_op(&mut self, rest: &str) -> Option<PsToken> {
        let dash_len = dash_char_len(rest)?;
        if dash_len <= 1 {
            return None;
        }
        let start_line = self.line;
        self.pos += dash_len;
        self.mark_code_line(start_line);
        Some(PsToken::simple(
            PsTokenKind::Operator,
            "-".to_owned(),
            start_line,
            start_line,
        ))
    }

    fn push_delim(
        &mut self,
        delims: &mut Vec<(u8, u32)>,
        open: u8,
        line: u32,
    ) -> Result<(), LowerError> {
        if self.nesting + delims.len() >= MAX_NESTING_DEPTH {
            return Err(LowerError::Unparsable(format!(
                "delimiters nested deeper than {MAX_NESTING_DEPTH} levels at line {line}"
            )));
        }
        delims.push((open, line));
        Ok(())
    }

    fn track_operator_delim(
        &mut self,
        delims: &mut Vec<(u8, u32)>,
        op: &str,
        line: u32,
    ) -> Result<(), LowerError> {
        if matches!(op, "(" | "{" | "[") && self.nesting + delims.len() >= MAX_NESTING_DEPTH {
            return Err(LowerError::Unparsable(format!(
                "delimiters nested deeper than {MAX_NESTING_DEPTH} levels at line {line}"
            )));
        }
        codeint_model::scan::track_delim(delims, op, line)
    }

    fn scan_word(&mut self) -> PsToken {
        let start_line = self.line;
        let mut text = String::new();
        let mut has_escape = false;
        while self.pos < self.bytes.len() {
            if self.consume_line_continuation() {
                continue;
            }
            if self.bytes[self.pos] == b'`' {
                has_escape = true;
                self.pos += 1;
                if let Some(escaped) = self.advance_char() {
                    text.push(escaped);
                }
                continue;
            }
            if self.at_word_boundary() {
                break;
            }
            if let Some(ch) = self.advance_char() {
                text.push(ch);
            }
        }
        let end_line = self.line;
        self.mark_code_range(start_line, end_line);
        let mut token = PsToken::simple(PsTokenKind::Word, text, start_line, end_line);
        token.has_escape = has_escape;
        token
    }

    fn at_word_boundary(&self) -> bool {
        let byte = self.bytes[self.pos];
        if is_word_terminator(byte) {
            return true;
        }
        if byte.is_ascii() {
            return false;
        }
        self.peek_char().is_some_and(|ch| {
            ch.is_whitespace()
                || strings::is_quote_char(ch)
                || dash_char_len(self.remaining()).is_some()
        })
    }
}

fn scan_number_mantissa(bytes: &[u8], start: usize) -> usize {
    if bytes[start] == b'0' && matches!(bytes.get(start + 1), Some(b'x' | b'X' | b'b' | b'B')) {
        return advance_while(bytes, start + 2, |b| b.is_ascii_hexdigit() || b == b'_');
    }
    let mut cursor = advance_while(bytes, start, |b| b.is_ascii_digit() || b == b'_');
    if bytes.get(cursor) == Some(&b'.') && bytes.get(cursor + 1).is_some_and(u8::is_ascii_digit) {
        cursor = advance_while(bytes, cursor + 1, |b| b.is_ascii_digit() || b == b'_');
    }
    scan_number_exponent(bytes, cursor)
}

fn scan_number_exponent(bytes: &[u8], cursor: usize) -> usize {
    if !matches!(bytes.get(cursor), Some(b'e' | b'E')) {
        return cursor;
    }
    let mut exp = cursor + 1;
    if matches!(bytes.get(exp), Some(b'+' | b'-')) {
        exp += 1;
    }
    if bytes.get(exp).is_some_and(u8::is_ascii_digit) {
        advance_while(bytes, exp, |b| b.is_ascii_digit() || b == b'_')
    } else {
        cursor
    }
}

fn validate_number_tail(src: &str, bytes: &[u8], body_end: usize) -> Option<usize> {
    let cursor = advance_while(bytes, body_end, |b| b.is_ascii_alphabetic());
    let suffix = &src[body_end..cursor];
    if !suffix.is_empty() && !is_numeric_suffix(suffix) {
        return None;
    }
    let bad_dot = bytes.get(cursor) == Some(&b'.') && bytes.get(cursor + 1) != Some(&b'.');
    let bad_dash =
        bytes.get(cursor) == Some(&b'-') && bytes.get(cursor + 1).is_some_and(u8::is_ascii_digit);
    (!bad_dot && !bad_dash).then_some(cursor)
}

fn advance_while(bytes: &[u8], mut cursor: usize, pred: fn(u8) -> bool) -> usize {
    while bytes.get(cursor).copied().is_some_and(pred) {
        cursor += 1;
    }
    cursor
}

fn is_requires_directive(comment: &str) -> bool {
    let Some(rest) = comment.strip_prefix('#') else {
        return false;
    };
    let Some(after) = rest.get(.."requires".len()) else {
        return false;
    };
    if !after.eq_ignore_ascii_case("requires") {
        return false;
    }
    rest.as_bytes()
        .get("requires".len())
        .is_none_or(|b| matches!(b, b' ' | b'\t'))
}

pub(crate) fn is_var_ident_char(ch: char) -> bool {
    ch == '_' || ch.is_alphanumeric()
}

pub(crate) fn dash_char_len(rest: &str) -> Option<usize> {
    if rest.starts_with('-') {
        Some(1)
    } else if rest.starts_with('\u{2013}')
        || rest.starts_with('\u{2014}')
        || rest.starts_with('\u{2015}')
    {
        Some(3)
    } else {
        None
    }
}

fn is_numeric_suffix(suffix: &str) -> bool {
    [
        "u", "l", "ul", "lu", "d", "s", "us", "y", "uy", "n", "kb", "mb", "gb", "tb", "pb",
    ]
    .iter()
    .any(|allowed| suffix.eq_ignore_ascii_case(allowed))
}

fn redirection_prefix_len(rest: &[u8]) -> Option<usize> {
    if let Some(len) = numbered_redirection_len(rest) {
        return Some(len);
    }
    if rest.starts_with(b">>&1") {
        Some(4)
    } else if rest.starts_with(b">&1") {
        Some(3)
    } else {
        None
    }
}

fn numbered_redirection_len(rest: &[u8]) -> Option<usize> {
    if rest.len() < 2 || !matches!(rest[0], b'*' | b'1'..=b'6') || rest[1] != b'>' {
        return None;
    }
    if rest.get(2..4) == Some(b"&1") {
        Some(4)
    } else if rest.get(2) == Some(&b'>') {
        Some(3)
    } else {
        Some(2)
    }
}

const MULTI_BYTE_OPS: &[(&[u8], &str)] = &[
    (b"??=", "??="),
    (b"&&", "&&"),
    (b"||", "||"),
    (b"??", "??"),
    (b"+=", "+="),
    (b"-=", "-="),
    (b"*=", "*="),
    (b"/=", "/="),
    (b"%=", "%="),
    (b"++", "++"),
    (b"--", "--"),
    (b"::", "::"),
    (b"..", ".."),
    (b">>", ">>"),
];

const SINGLE_BYTE_OPS: &[(u8, &str)] = &[
    (b'|', "|"),
    (b';', ";"),
    (b',', ","),
    (b'(', "("),
    (b')', ")"),
    (b'{', "{"),
    (b'}', "}"),
    (b'[', "["),
    (b']', "]"),
    (b'=', "="),
    (b'!', "!"),
    (b'?', "?"),
    (b':', ":"),
    (b'.', "."),
    (b'&', "&"),
    (b'+', "+"),
    (b'-', "-"),
    (b'*', "*"),
    (b'/', "/"),
    (b'%', "%"),
    (b'>', ">"),
    (b'<', "<"),
];

fn match_operator(rest: &[u8]) -> Option<&'static str> {
    if let Some((_, label)) = MULTI_BYTE_OPS
        .iter()
        .find(|&&(prefix, _)| rest.starts_with(prefix))
    {
        return Some(label);
    }
    let first = *rest.first()?;
    SINGLE_BYTE_OPS
        .iter()
        .find(|&&(byte, _)| byte == first)
        .map(|&(_, label)| label)
}

fn is_word_terminator(byte: u8) -> bool {
    matches!(
        byte,
        b' ' | b'\t'
            | b'\r'
            | b'\n'
            | 0x0b
            | 0x0c
            | b';'
            | b'|'
            | b'&'
            | b'('
            | b')'
            | b'{'
            | b'}'
            | b'['
            | b']'
            | b','
            | b'='
            | b'<'
            | b'>'
            | b':'
            | b'\''
            | b'"'
            | b'$'
            | b'@'
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LexStmtMode {
    StmtStart,
    CallTarget,
    Expr,
    CmdArgs,
}

struct LexModeTracker {
    mode: LexStmtMode,
    line_start_mode: LexStmtMode,
    after_pipe: bool,
    stack: Vec<(LexStmtMode, LexStmtMode)>,
}

const STMT_RESET_KEYWORDS: &[&str] = &[
    "return",
    "throw",
    "exit",
    "else",
    "do",
    "try",
    "catch",
    "finally",
    "trap",
    "begin",
    "process",
    "end",
    "clean",
    "dynamicparam",
    "parallel",
    "sequence",
    "inlinescript",
    "static",
    "hidden",
];

const EXPR_HEAD_KEYWORDS: &[&str] = &[
    "if",
    "elseif",
    "switch",
    "for",
    "foreach",
    "while",
    "until",
    "function",
    "filter",
    "workflow",
    "configuration",
    "class",
    "enum",
    "param",
    "using",
    "data",
];

impl LexModeTracker {
    fn new() -> Self {
        Self {
            mode: LexStmtMode::StmtStart,
            line_start_mode: LexStmtMode::StmtStart,
            after_pipe: false,
            stack: Vec::new(),
        }
    }

    fn on_newline(&mut self) {
        self.mode = self.line_start_mode;
    }

    fn is_bare_bracket(
        &self,
        op: &str,
        delims: &[(u8, u32)],
        tokens: &[PsToken],
        pos: usize,
    ) -> bool {
        (op == "[" && self.is_bare_open_bracket(tokens, pos))
            || (op == "]" && self.is_bare_close_bracket(delims))
    }

    fn is_bare_open_bracket(&self, tokens: &[PsToken], pos: usize) -> bool {
        self.mode == LexStmtMode::CmdArgs && !is_adjacent_index_base(tokens, pos)
    }

    fn is_bare_close_bracket(&self, delims: &[(u8, u32)]) -> bool {
        self.mode == LexStmtMode::CmdArgs && !delims.last().is_some_and(|&(open, _)| open == b'[')
    }

    fn push_delim(&mut self, op: &str) {
        let resume_mode = match op {
            "(" | "$(" | "@(" => match self.mode {
                LexStmtMode::StmtStart => LexStmtMode::Expr,
                LexStmtMode::CallTarget => LexStmtMode::CmdArgs,
                other => other,
            },
            "@{" => LexStmtMode::Expr,
            "{" => {
                if self.mode == LexStmtMode::CmdArgs {
                    LexStmtMode::CmdArgs
                } else {
                    LexStmtMode::StmtStart
                }
            }
            _ => self.mode,
        };
        self.stack.push((resume_mode, self.line_start_mode));
        self.line_start_mode = match op {
            "@{" | "[" => LexStmtMode::Expr,
            _ => LexStmtMode::StmtStart,
        };
        self.mode = self.line_start_mode;
    }

    fn pop_delim(&mut self) {
        if let Some((mode, line_start_mode)) = self.stack.pop() {
            self.mode = mode;
            self.line_start_mode = line_start_mode;
        }
    }

    fn advance(&mut self, tok: &PsToken) {
        if tok.kind == PsTokenKind::Newline {
            self.on_newline();
            return;
        }
        let after_pipe = std::mem::take(&mut self.after_pipe);
        match tok.kind {
            PsTokenKind::Operator => self.advance_operator(&tok.text, after_pipe),
            PsTokenKind::Word => self.advance_word(tok),
            PsTokenKind::Variable
            | PsTokenKind::Number
            | PsTokenKind::String
            | PsTokenKind::DashWord => {
                if self.mode == LexStmtMode::CallTarget {
                    self.mode = LexStmtMode::CmdArgs;
                } else if self.mode == LexStmtMode::StmtStart {
                    self.mode = LexStmtMode::Expr;
                }
            }
            PsTokenKind::Newline => {}
        }
    }

    fn advance_operator(&mut self, op: &str, after_pipe: bool) {
        if self.try_advance_delim_or_separator(op) {
            return;
        }
        self.advance_expr_or_cmd_operator(op, after_pipe);
    }

    fn try_advance_delim_or_separator(&mut self, op: &str) -> bool {
        match op {
            "(" | "$(" | "@(" | "{" | "@{" | "[" => self.push_delim(op),
            ")" | "}" | "]" => self.pop_delim(),
            ";" => self.on_newline(),
            "|" => {
                self.mode = LexStmtMode::StmtStart;
                self.after_pipe = true;
            }
            "&&" | "||" => self.mode = LexStmtMode::StmtStart,
            _ => return false,
        }
        true
    }

    fn advance_expr_or_cmd_operator(&mut self, op: &str, after_pipe: bool) {
        if (after_pipe || self.mode == LexStmtMode::CallTarget) && matches!(op, "?" | "%") {
            self.mode = LexStmtMode::CmdArgs;
        } else if self.mode == LexStmtMode::StmtStart && matches!(op, "&" | ".") {
            self.mode = LexStmtMode::CallTarget;
        } else if self.mode != LexStmtMode::CmdArgs && is_lex_assignment_op(op) {
            self.mode = LexStmtMode::StmtStart;
        } else if self.mode == LexStmtMode::StmtStart {
            self.mode = LexStmtMode::Expr;
        }
    }

    fn advance_word(&mut self, tok: &PsToken) {
        if self.mode == LexStmtMode::CallTarget {
            self.mode = LexStmtMode::CmdArgs;
            return;
        }
        if self.mode != LexStmtMode::StmtStart {
            return;
        }
        if !tok.has_escape && STMT_RESET_KEYWORDS.iter().any(|kw| tok.is_word_ci(kw)) {
            return;
        }
        if !tok.has_escape && EXPR_HEAD_KEYWORDS.iter().any(|kw| tok.is_word_ci(kw)) {
            self.mode = LexStmtMode::Expr;
            return;
        }
        self.mode = LexStmtMode::CmdArgs;
    }
}

fn is_lex_assignment_op(op: &str) -> bool {
    matches!(op, "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "??=")
}

fn starts_relative_path_prefix(rest: &str) -> bool {
    rest.starts_with("./")
        || rest.starts_with(".\\")
        || rest.starts_with("../")
        || rest.starts_with("..\\")
}

fn is_adjacent_index_base(tokens: &[PsToken], pos: usize) -> bool {
    let Some(tok) = tokens.last() else {
        return false;
    };
    if tok.end != pos {
        return false;
    }
    if tok.kind == PsTokenKind::Variable || tok.is_op(")") || tok.is_op("]") {
        return true;
    }
    matches!(tok.kind, PsTokenKind::Word | PsTokenKind::String)
        && tokens
            .len()
            .checked_sub(2)
            .and_then(|idx| tokens.get(idx))
            .is_some_and(|before| {
                before.end == tok.start && (before.is_op(".") || before.is_op("::"))
            })
}
