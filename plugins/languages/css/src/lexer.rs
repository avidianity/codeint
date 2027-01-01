use std::collections::BTreeSet;

use codeint_model::language::LowerError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CssTokenKind {
    Ident,
    AtKeyword,
    Hash,
    String,
    Url,
    Number,
    Variable,
    Punct,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CssToken {
    pub(crate) kind: CssTokenKind,
    pub(crate) text: String,
    pub(crate) line: u32,
    pub(crate) preceded_by_space: bool,
}

pub(crate) struct LexedStylesheet {
    pub(crate) tokens: Vec<CssToken>,
    pub(crate) code_lines: BTreeSet<u32>,
    pub(crate) header_comments: Vec<String>,
}

pub(crate) fn scan(
    text: &str,
    line_offset: u32,
    allow_line_comments: bool,
) -> Result<LexedStylesheet, LowerError> {
    let mut scanner = Scanner::new(text, line_offset, allow_line_comments);
    scanner.run()?;
    Ok(LexedStylesheet {
        tokens: scanner.tokens,
        code_lines: scanner.code_lines,
        header_comments: scanner.header_comments,
    })
}

struct Scanner<'a> {
    text: &'a str,
    bytes: &'a [u8],
    pos: usize,
    line: u32,
    allow_line_comments: bool,
    brace_depth: usize,
    tokens: Vec<CssToken>,
    code_lines: BTreeSet<u32>,
    header_comments: Vec<String>,
    saw_space: bool,
}

impl<'a> Scanner<'a> {
    fn new(text: &'a str, line_offset: u32, allow_line_comments: bool) -> Self {
        Self {
            text,
            bytes: text.as_bytes(),
            pos: 0,
            line: line_offset.saturating_add(1),
            allow_line_comments,
            brace_depth: 0,
            tokens: Vec::new(),
            code_lines: BTreeSet::new(),
            header_comments: Vec::new(),
            saw_space: false,
        }
    }

    fn run(&mut self) -> Result<(), LowerError> {
        while self.pos < self.bytes.len() {
            self.step()?;
        }
        if self.brace_depth > 0 {
            return Err(LowerError::Unparsable(format!(
                "unclosed '{{' block ({} remaining at end of file)",
                self.brace_depth
            )));
        }
        Ok(())
    }

    fn step(&mut self) -> Result<(), LowerError> {
        let b = self.bytes[self.pos];
        if self.try_consume_trivia(b)? {
            return Ok(());
        }
        match b {
            b'"' | b'\'' => self.consume_string(b),
            b'@' => {
                self.consume_at();
                Ok(())
            }
            b'$' => {
                self.consume_prefixed_ident(CssTokenKind::Variable);
                Ok(())
            }
            b'#' => {
                self.consume_hash();
                Ok(())
            }
            _ => self.consume_value_or_punct(b),
        }
    }

    fn try_consume_trivia(&mut self, b: u8) -> Result<bool, LowerError> {
        if b.is_ascii_whitespace() {
            self.consume_whitespace();
            self.saw_space = true;
            return Ok(true);
        }
        if b == b'/' && self.peek(1) == Some(b'*') {
            self.consume_block_comment()?;
            self.saw_space = true;
            return Ok(true);
        }
        if self.allow_line_comments && b == b'/' && self.peek(1) == Some(b'/') {
            self.consume_line_comment();
            self.saw_space = true;
            return Ok(true);
        }
        Ok(false)
    }

    fn consume_value_or_punct(&mut self, b: u8) -> Result<(), LowerError> {
        if b.is_ascii_digit()
            || (b == b'.' && self.peek(1).is_some_and(|next| next.is_ascii_digit()))
        {
            self.consume_number();
            return Ok(());
        }
        if is_ident_start(b)
            || self.starts_valid_escape_at(self.pos)
            || (b == b'-' && self.starts_ident_after_dash())
        {
            return self.consume_ident_or_url();
        }
        let line = self.line;
        self.track_brace_balance(b, line)?;
        let text = self.consume_punct();
        self.push_token(CssTokenKind::Punct, text, line);
        Ok(())
    }

    fn track_brace_balance(&mut self, b: u8, line: u32) -> Result<(), LowerError> {
        if b == b'{' {
            self.brace_depth += 1;
        } else if b == b'}' {
            if self.brace_depth == 0 {
                return Err(LowerError::Unparsable(format!(
                    "unexpected closing brace '}}' at line {line}"
                )));
            }
            self.brace_depth -= 1;
        }
        Ok(())
    }

    fn peek(&self, offset: usize) -> Option<u8> {
        self.bytes.get(self.pos + offset).copied()
    }

    fn push_token(&mut self, kind: CssTokenKind, text: String, line: u32) {
        self.code_lines.insert(line);
        let preceded_by_space = self.saw_space;
        self.saw_space = false;
        self.tokens.push(CssToken {
            kind,
            text,
            line,
            preceded_by_space,
        });
    }

    fn consume_whitespace(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.advance_byte_tracking_lines();
        }
    }

    fn consume_block_comment(&mut self) -> Result<(), LowerError> {
        let start = self.pos;
        let start_line = self.line;
        self.pos += 2;
        while self.pos + 1 < self.bytes.len() {
            if self.bytes[self.pos] == b'*' && self.bytes[self.pos + 1] == b'/' {
                self.pos += 2;
                if self.tokens.is_empty() {
                    self.header_comments
                        .push(self.text[start..self.pos].to_owned());
                }
                return Ok(());
            }
            self.advance_byte_tracking_lines();
        }
        Err(LowerError::Unparsable(format!(
            "unclosed block comment starting at line {start_line}"
        )))
    }

    fn consume_line_comment(&mut self) {
        let start = self.pos;
        self.pos += 2;
        while self.pos < self.bytes.len()
            && self.bytes[self.pos] != b'\n'
            && self.bytes[self.pos] != b'\r'
        {
            self.pos += 1;
        }
        if self.tokens.is_empty() {
            self.header_comments
                .push(self.text[start..self.pos].to_owned());
        }
    }

    fn consume_string(&mut self, quote: u8) -> Result<(), LowerError> {
        let start = self.pos;
        let start_line = self.line;
        if self.scan_quoted_literal(quote, false) {
            let text = self.text[start..self.pos].to_owned();
            self.push_token(CssTokenKind::String, text, start_line);
            return Ok(());
        }
        Err(LowerError::Unparsable(format!(
            "unclosed string literal at line {start_line}"
        )))
    }

    fn scan_quoted_literal(&mut self, quote: u8, allow_newlines: bool) -> bool {
        self.pos += 1;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'\\' {
                self.pos += 1;
                if self.pos < self.bytes.len() {
                    self.advance_byte_tracking_lines();
                }
                continue;
            }
            if b == quote {
                self.pos += 1;
                return true;
            }
            if !allow_newlines && (b == b'\n' || b == b'\r') {
                return false;
            }
            self.advance_byte_tracking_lines();
        }
        false
    }

    fn consume_prefixed_ident(&mut self, kind: CssTokenKind) {
        let start = self.pos;
        let line = self.line;
        self.pos += 1;
        self.consume_ident_tail();
        let text = self.text[start..self.pos].to_owned();
        self.push_token(kind, text, line);
    }

    fn consume_interpolation_or_prefixed(
        &mut self,
        allow_interpolation: bool,
        open_token: &str,
        kind: CssTokenKind,
    ) {
        if allow_interpolation && self.peek(1) == Some(b'{') {
            let line = self.line;
            self.pos += 2;
            self.brace_depth += 1;
            self.push_token(CssTokenKind::Punct, open_token.to_owned(), line);
            return;
        }
        self.consume_prefixed_ident(kind);
    }

    fn consume_at(&mut self) {
        self.consume_interpolation_or_prefixed(
            self.allow_line_comments,
            "@{",
            CssTokenKind::AtKeyword,
        );
    }

    fn consume_hash(&mut self) {
        self.consume_interpolation_or_prefixed(true, "#{", CssTokenKind::Hash);
    }

    fn consume_number(&mut self) {
        let start = self.pos;
        let line = self.line;
        let mut saw_dot = false;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b.is_ascii_digit() {
                self.pos += 1;
            } else if b == b'.'
                && !saw_dot
                && self.peek(1).is_some_and(|next| next.is_ascii_digit())
            {
                saw_dot = true;
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos < self.bytes.len() && self.bytes[self.pos] == b'%' {
            self.pos += 1;
        } else {
            self.consume_ident_tail();
        }
        let text = self.text[start..self.pos].to_owned();
        self.push_token(CssTokenKind::Number, text, line);
    }

    fn consume_ident_or_url(&mut self) -> Result<(), LowerError> {
        let start = self.pos;
        let line = self.line;
        self.consume_ident_tail();
        let ident = &self.text[start..self.pos];
        if ident.eq_ignore_ascii_case("url") && self.peek(0) == Some(b'(') {
            return self.consume_url_token(start, line);
        }
        let kind = if ident.starts_with("--") {
            CssTokenKind::Variable
        } else {
            CssTokenKind::Ident
        };
        self.push_token(kind, ident.to_owned(), line);
        Ok(())
    }

    fn consume_ident_tail(&mut self) {
        while self.pos < self.bytes.len() {
            if self.starts_valid_escape_at(self.pos) {
                self.consume_escape();
            } else if is_ident_continue(self.bytes[self.pos]) {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn starts_valid_escape_at(&self, pos: usize) -> bool {
        self.bytes.get(pos) == Some(&b'\\')
            && self
                .bytes
                .get(pos + 1)
                .is_some_and(|&next| !matches!(next, b'\n' | b'\r' | 0x0c))
    }

    fn consume_escape(&mut self) {
        self.pos += 1;
        if self.pos >= self.bytes.len() {
            return;
        }
        if self.bytes[self.pos].is_ascii_hexdigit() {
            let mut digits = 0usize;
            while digits < 6
                && self.pos < self.bytes.len()
                && self.bytes[self.pos].is_ascii_hexdigit()
            {
                self.pos += 1;
                digits += 1;
            }
            if self.pos < self.bytes.len()
                && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\n' | b'\r' | 0x0c)
            {
                self.advance_byte_tracking_lines();
            }
        } else {
            let ch_len = self.text[self.pos..]
                .chars()
                .next()
                .map_or(1, char::len_utf8);
            self.pos += ch_len;
        }
    }

    fn consume_url_token(&mut self, start: usize, start_line: u32) -> Result<(), LowerError> {
        self.pos += 1;
        self.consume_whitespace();
        if let Some(quote @ (b'"' | b'\'')) = self.peek(0) {
            self.scan_quoted_literal(quote, true);
        }
        while self.pos < self.bytes.len() && self.bytes[self.pos] != b')' {
            self.advance_byte_tracking_lines();
        }
        if self.pos >= self.bytes.len() {
            return Err(LowerError::Unparsable(format!(
                "unclosed url() starting at line {start_line}"
            )));
        }
        self.pos += 1;
        let text = self.text[start..self.pos].to_owned();
        self.push_token(CssTokenKind::Url, text, start_line);
        Ok(())
    }

    fn consume_punct(&mut self) -> String {
        let start = self.pos;
        let b = self.bytes[self.pos];
        self.pos += 1;
        if (b == b':' && self.peek(0) == Some(b':'))
            || (matches!(b, b'~' | b'|' | b'^' | b'$' | b'*') && self.peek(0) == Some(b'='))
        {
            self.pos += 1;
        }
        self.text[start..self.pos].to_owned()
    }

    fn starts_ident_after_dash(&self) -> bool {
        match self.peek(1) {
            Some(b'-') => {
                self.peek(2).is_some_and(is_ident_continue)
                    || self.starts_valid_escape_at(self.pos + 2)
            }
            Some(next) => is_ident_start(next) || self.starts_valid_escape_at(self.pos + 1),
            None => false,
        }
    }

    fn advance_byte_tracking_lines(&mut self) {
        if self.bytes[self.pos] == b'\r' {
            self.line = self.line.saturating_add(1);
            self.pos += 1;
            if self.pos < self.bytes.len() && self.bytes[self.pos] == b'\n' {
                self.pos += 1;
            }
        } else if self.bytes[self.pos] == b'\n' {
            self.line = self.line.saturating_add(1);
            self.pos += 1;
        } else {
            self.pos += 1;
        }
    }
}

fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_' || !b.is_ascii()
}

fn is_ident_continue(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || !b.is_ascii()
}
