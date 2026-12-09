use std::collections::BTreeSet;

use codeint_model::language::LowerError;
use codeint_model::scan::{ScanToken, track_delim};

pub(crate) struct ScannedCSharp {
    pub(crate) tokens: Vec<CSharpToken>,
    pub(crate) code_lines: BTreeSet<u32>,
    pub(crate) header_comments: String,
}

#[derive(Debug, Clone)]
pub(crate) struct CSharpToken {
    pub(crate) kind: CSharpKind,
    pub(crate) line: u32,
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
}

const CSHARP_KEYWORDS: &str = "abstract as base bool break byte case catch char checked class const continue decimal default delegate do double else enum event explicit extern false finally fixed float for foreach goto if implicit in int interface internal is lock long namespace new null object operator out override params private protected public readonly ref return sbyte sealed short sizeof stackalloc static string struct switch this throw true try typeof uint ulong unchecked unsafe ushort using virtual void volatile while";

const MULTI_CHAR_OPS: &str =
    "<<= >>= >>> ??= => ?? && || == != <= >= ++ -- << >> += -= *= /= %= &= |= ^= ?. ?[ :: .. ->";

fn match_multi_op(rest: &str) -> Option<&'static str> {
    MULTI_CHAR_OPS.split(' ').find(|&op| rest.starts_with(op))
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

struct LexState<'a> {
    src: &'a str,
    pos: usize,
    line: u32,
    line_start: bool,
    delims: Vec<(u8, u32)>,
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
            out: ScannedCSharp {
                tokens: Vec::new(),
                code_lines: BTreeSet::new(),
                header_comments: String::new(),
            },
        }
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
            self.advance_to_newline();
            return Ok(true);
        }
        if rest.starts_with("//") {
            let start = self.pos;
            self.advance_to_newline();
            self.record_header_comment(&self.src[start..self.pos]);
            return Ok(true);
        }
        if rest.starts_with("/*") {
            self.scan_block_comment()?;
            return Ok(true);
        }
        Ok(false)
    }

    fn try_scan_literal(&mut self, rest: &str, first: u8) -> Result<bool, LowerError> {
        if let Some((prefix_len, verbatim)) = detect_string_prefix(rest, first) {
            if verbatim {
                self.scan_verbatim_string(prefix_len)?;
            } else {
                self.scan_quoted_string(prefix_len)?;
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
            let start = self.pos;
            self.pos += 1;
            self.advance_ident();
            self.emit(CSharpKind::Ident, &self.src[start..self.pos], self.line);
            return Ok(());
        }
        if starts_ident(rest) {
            let start = self.pos;
            self.advance_ident();
            let word = &self.src[start..self.pos];
            let kind = if is_csharp_keyword(word) {
                CSharpKind::Keyword
            } else {
                CSharpKind::Ident
            };
            self.emit(kind, word, self.line);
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

    fn record_header_comment(&mut self, text: &str) {
        if self.out.tokens.is_empty() {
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
        self.record_header_comment(&self.src[start..comment_end]);
        Ok(())
    }

    fn scan_quoted_string(&mut self, prefix_len: usize) -> Result<(), LowerError> {
        let start = self.pos;
        let start_line = self.line;
        let bytes = self.src.as_bytes();
        let mut cursor = self.pos + prefix_len;
        while cursor < bytes.len() {
            match bytes[cursor] {
                b'\\' => cursor += 2,
                b'\n' | b'\r' => break,
                b'"' => {
                    self.pos = cursor + 1;
                    self.emit(
                        CSharpKind::StringLit,
                        &self.src[start..self.pos],
                        start_line,
                    );
                    return Ok(());
                }
                _ => cursor += 1,
            }
        }
        Err(LowerError::Unparsable(format!(
            "unterminated string literal at line {start_line}"
        )))
    }

    fn scan_verbatim_string(&mut self, prefix_len: usize) -> Result<(), LowerError> {
        let origin = (self.pos, self.line);
        let bytes = self.src.as_bytes();
        let mut idx = origin.0 + prefix_len;
        while let Some(&ch) = bytes.get(idx) {
            if ch == b'"' {
                if bytes.get(idx + 1) == Some(&b'"') {
                    idx += 2;
                } else {
                    self.pos = idx + 1;
                    self.emit_multiline(CSharpKind::StringLit, origin.0, origin.1);
                    return Ok(());
                }
            } else {
                if ch == b'\n' {
                    self.line += 1;
                }
                idx += 1;
            }
        }
        Err(LowerError::Unparsable(format!(
            "unterminated verbatim string literal at line {}",
            origin.1
        )))
    }

    fn scan_char_literal(&mut self) -> Result<(), LowerError> {
        let start = self.pos;
        let start_line = self.line;
        let bytes = self.src.as_bytes();
        let mut cursor = self.pos + 1;
        let mut units = 0usize;
        while cursor < bytes.len() {
            match bytes[cursor] {
                b'\\' if cursor + 1 < bytes.len() => {
                    cursor += 2;
                    units += 1;
                }
                b'\\' | b'\n' | b'\r' => break,
                b'\'' if units > 0 => {
                    self.pos = cursor + 1;
                    self.emit(CSharpKind::CharLit, &self.src[start..self.pos], start_line);
                    return Ok(());
                }
                b'\'' => {
                    return Err(LowerError::Unparsable(format!(
                        "empty character literal at line {start_line}"
                    )));
                }
                _ => {
                    cursor += 1;
                    units += 1;
                }
            }
        }
        Err(LowerError::Unparsable(format!(
            "unterminated character literal at line {start_line}"
        )))
    }

    fn advance_ident(&mut self) {
        for ch in self.remaining().chars() {
            if ch == '_' || ch.is_alphanumeric() {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn scan_number(&mut self) {
        let start = self.pos;
        let bytes = self.src.as_bytes();
        while self.pos < bytes.len() && is_number_byte(bytes, start, self.pos) {
            self.pos += 1;
        }
        self.emit(CSharpKind::NumberLit, &self.src[start..self.pos], self.line);
    }

    fn scan_punct(&mut self, rest: &str, first: u8) -> Result<(), LowerError> {
        let line = self.line;
        if let Some(op) = match_multi_op(rest) {
            self.pos += op.len();
            self.emit(CSharpKind::Punct, op, line);
            return Ok(());
        }
        if !is_single_punct(first) {
            return Err(LowerError::Unparsable(format!(
                "unexpected character {:?} at line {line}",
                first as char
            )));
        }
        let slice = &self.src[self.pos..self.pos + 1];
        self.pos += 1;
        track_delim(&mut self.delims, slice, line)?;
        self.emit(CSharpKind::Punct, slice, line);
        Ok(())
    }

    fn emit(&mut self, kind: CSharpKind, text: &str, line: u32) {
        self.out.code_lines.insert(line);
        self.line_start = false;
        self.out.tokens.push(CSharpToken {
            kind,
            line,
            text: text.to_owned(),
        });
    }

    fn emit_multiline(&mut self, kind: CSharpKind, start: usize, start_line: u32) {
        for ln in start_line..=self.line {
            self.out.code_lines.insert(ln);
        }
        self.line_start = false;
        self.out.tokens.push(CSharpToken {
            kind,
            line: start_line,
            text: self.src[start..self.pos].to_owned(),
        });
    }
}

fn detect_string_prefix(rest: &str, first: u8) -> Option<(usize, bool)> {
    if rest.starts_with("$@\"") || rest.starts_with("@$\"") {
        Some((3, true))
    } else if rest.starts_with("@\"") {
        Some((2, true))
    } else if rest.starts_with("$\"") {
        Some((2, false))
    } else if first == b'"' {
        Some((1, false))
    } else {
        None
    }
}

fn starts_ident(rest: &str) -> bool {
    rest.chars()
        .next()
        .is_some_and(|ch| ch == '_' || ch.is_alphabetic())
}

fn starts_number(bytes: &[u8]) -> bool {
    bytes[0].is_ascii_digit() || (bytes[0] == b'.' && bytes.get(1).is_some_and(u8::is_ascii_digit))
}

fn is_number_byte(bytes: &[u8], start: usize, pos: usize) -> bool {
    let byte = bytes[pos];
    let decimal_dot = byte == b'.' && bytes.get(pos + 1).is_some_and(u8::is_ascii_digit);
    let exp_sign =
        matches!(byte, b'+' | b'-') && pos > start && matches!(bytes[pos - 1], b'e' | b'E');
    byte.is_ascii_alphanumeric() || byte == b'_' || decimal_dot || exp_sign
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
