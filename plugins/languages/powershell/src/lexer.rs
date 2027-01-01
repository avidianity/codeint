mod strings;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use codeint_model::language::LowerError;

pub(crate) const MAX_NESTING_DEPTH: usize = 256;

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

#[derive(Clone, Debug)]
pub(crate) struct PsToken {
    pub(crate) kind: PsTokenKind,
    pub(crate) text: String,
    pub(crate) line: u32,
    pub(crate) end_line: u32,
    pub(crate) has_escape: bool,
    pub(crate) has_interpolation: bool,
    pub(crate) sub_tokens: Vec<Vec<PsToken>>,
}

impl PsToken {
    pub(crate) fn simple(kind: PsTokenKind, text: String, line: u32, end_line: u32) -> Self {
        Self {
            kind,
            text,
            line,
            end_line,
            has_escape: false,
            has_interpolation: false,
            sub_tokens: Vec::new(),
        }
    }

    pub(crate) fn is_newline(&self) -> bool {
        self.kind == PsTokenKind::Newline
    }

    pub(crate) fn is_op(&self, expected: &str) -> bool {
        self.kind == PsTokenKind::Operator && self.text == expected
    }

    pub(crate) fn is_word_ci(&self, expected: &str) -> bool {
        self.kind == PsTokenKind::Word
            && !self.has_escape
            && self.text.eq_ignore_ascii_case(expected)
    }

    pub(crate) fn is_dash_ci(&self, expected: &str) -> bool {
        self.kind == PsTokenKind::DashWord && self.text.eq_ignore_ascii_case(expected)
    }
}

pub(crate) struct LexedPowerShell {
    pub(crate) tokens: Vec<PsToken>,
    pub(crate) code_lines: BTreeSet<u32>,
    pub(crate) header_comments: Vec<String>,
    pub(crate) requires_directives: Vec<(u32, String)>,
}

pub(crate) fn scan(source: &str) -> Result<LexedPowerShell, LowerError> {
    let mut scanner = Scanner::new(source);
    let tokens = scanner.scan_stream(false)?;
    Ok(LexedPowerShell {
        tokens,
        code_lines: scanner.code_lines,
        header_comments: scanner.header_comments,
        requires_directives: scanner.requires_directives,
    })
}

pub(crate) struct Scanner<'a> {
    pub(crate) src: &'a str,
    pub(crate) bytes: &'a [u8],
    pub(crate) pos: usize,
    pub(crate) line: u32,
    pub(crate) code_lines: BTreeSet<u32>,
    pub(crate) header_comments: Vec<String>,
    pub(crate) requires_directives: Vec<(u32, String)>,
    pub(crate) saw_code: bool,
    nesting: usize,
}

impl<'a> Scanner<'a> {
    fn new(src: &'a str) -> Self {
        let pos = if src.starts_with('\u{feff}') { 3 } else { 0 };
        Self {
            src,
            bytes: src.as_bytes(),
            pos,
            line: 1,
            code_lines: BTreeSet::new(),
            header_comments: Vec::new(),
            requires_directives: Vec::new(),
            saw_code: false,
            nesting: 0,
        }
    }

    pub(crate) fn remaining(&self) -> &'a str {
        &self.src[self.pos..]
    }

    pub(crate) fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    pub(crate) fn peek_at(&self, offset: usize) -> Option<u8> {
        self.bytes.get(self.pos + offset).copied()
    }

    pub(crate) fn peek_char(&self) -> Option<char> {
        self.remaining().chars().next()
    }

    pub(crate) fn mark_code_line(&mut self, line: u32) {
        self.saw_code = true;
        self.code_lines.insert(line);
    }

    pub(crate) fn mark_code_range(&mut self, start_line: u32, end_line: u32) {
        self.saw_code = true;
        for line in start_line..=end_line {
            self.code_lines.insert(line);
        }
    }

    pub(crate) fn advance_newline(&mut self) {
        if self.peek() == Some(b'\r') && self.peek_at(1) == Some(b'\n') {
            self.pos += 2;
        } else {
            self.pos += 1;
        }
        self.line += 1;
    }

    pub(crate) fn advance_char(&mut self) -> Option<char> {
        let ch = self.peek_char()?;
        self.pos += ch.len_utf8();
        if ch == '\n' {
            self.line += 1;
        }
        Some(ch)
    }

    pub(crate) fn consume_line_continuation(&mut self) -> bool {
        if self.peek() != Some(b'`') {
            return false;
        }
        if self.peek_at(1) == Some(b'\n') {
            self.pos += 2;
            self.line += 1;
            return true;
        }
        if self.peek_at(1) == Some(b'\r') && self.peek_at(2) == Some(b'\n') {
            self.pos += 3;
            self.line += 1;
            return true;
        }
        false
    }

    pub(crate) fn enter_nesting(&mut self) -> Result<(), LowerError> {
        self.nesting += 1;
        if self.nesting > MAX_NESTING_DEPTH {
            return Err(LowerError::Unparsable(format!(
                "delimiters and subexpressions nested deeper than {MAX_NESTING_DEPTH} levels at line {}",
                self.line
            )));
        }
        Ok(())
    }

    pub(crate) fn leave_nesting(&mut self) {
        self.nesting -= 1;
    }

    pub(crate) fn scan_subexpression(&mut self) -> Result<Vec<PsToken>, LowerError> {
        self.enter_nesting()?;
        let result = self.scan_stream(true);
        self.leave_nesting();
        result
    }

    fn scan_stream(&mut self, stop_on_close_paren: bool) -> Result<Vec<PsToken>, LowerError> {
        let mut tokens = Vec::new();
        let mut delims: Vec<(u8, u32)> = Vec::new();
        while self.pos < self.bytes.len() {
            if self.skip_inline_whitespace() {
                continue;
            }
            if self.pos >= self.bytes.len() {
                break;
            }
            if self.try_scan_trivia(&mut tokens)? {
                continue;
            }
            if stop_on_close_paren && delims.is_empty() && self.peek() == Some(b')') {
                self.pos += 1;
                return Ok(tokens);
            }
            let tok = self.scan_next_token(&mut delims)?;
            tokens.push(tok);
        }
        if let Some(&(open, open_line)) = delims.last() {
            return Err(LowerError::Unparsable(format!(
                "unclosed {:?} opened at line {open_line}",
                open as char
            )));
        }
        if stop_on_close_paren {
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
            let byte = self.bytes[self.pos];
            if matches!(byte, b' ' | b'\t' | 0x0b | 0x0c)
                || (byte == b'\r' && self.peek_at(1) != Some(b'\n'))
            {
                self.pos += 1;
                continue;
            }
            if self.consume_line_continuation() {
                continue;
            }
            if !byte.is_ascii()
                && let Some(ch) = self.peek_char()
                && ch.is_whitespace()
                && ch != '\n'
                && ch != '\r'
            {
                self.pos += ch.len_utf8();
                continue;
            }
            break;
        }
        self.pos > start
    }

    fn try_scan_trivia(&mut self, tokens: &mut Vec<PsToken>) -> Result<bool, LowerError> {
        let ch = self.bytes[self.pos];
        if ch == b'\n' || (ch == b'\r' && self.peek_at(1) == Some(b'\n')) {
            let line = self.line;
            self.advance_newline();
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
            self.requires_directives.push((line, comment.to_owned()));
        } else if !self.saw_code {
            self.header_comments.push(comment.to_owned());
        }
    }

    fn scan_block_comment(&mut self) -> Result<(), LowerError> {
        let start = self.pos;
        let start_line = self.line;
        self.pos += 2;
        while self.pos < self.bytes.len() {
            if self.bytes[self.pos] == b'#' && self.peek_at(1) == Some(b'>') {
                self.pos += 2;
                if !self.saw_code {
                    self.header_comments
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

    fn scan_next_token(&mut self, delims: &mut Vec<(u8, u32)>) -> Result<PsToken, LowerError> {
        if let Some(tok) = strings::try_scan_string_or_herestring(self)? {
            return Ok(tok);
        }
        let first = self.bytes[self.pos];
        if first == b'$' {
            return self.scan_dollar_token(delims);
        }
        if first == b'@' {
            return self.scan_at_token(delims);
        }
        if let Some(tok) = self.try_scan_dash_word() {
            return Ok(tok);
        }
        if let Some(tok) = self.try_scan_redirection() {
            return Ok(tok);
        }
        if let Some(tok) = self.try_scan_number() {
            return Ok(tok);
        }
        if let Some(tok) = self.try_scan_operator(delims)? {
            return Ok(tok);
        }
        Ok(self.scan_word())
    }

    fn scan_dollar_token(&mut self, delims: &mut Vec<(u8, u32)>) -> Result<PsToken, LowerError> {
        let start_line = self.line;
        if self.peek_at(1) == Some(b'(') {
            self.pos += 2;
            self.mark_code_line(start_line);
            self.push_delim(delims, b'(', start_line)?;
            return Ok(PsToken::simple(
                PsTokenKind::Operator,
                "$(".to_owned(),
                start_line,
                start_line,
            ));
        }
        if self.peek_at(1) == Some(b'{') {
            return self.scan_braced_variable();
        }
        if let Some(next) = self.peek_at(1)
            && matches!(next, b'?' | b'$' | b'^')
        {
            let start = self.pos;
            self.pos += 2;
            self.mark_code_line(start_line);
            return Ok(PsToken::simple(
                PsTokenKind::Variable,
                self.src[start..self.pos].to_owned(),
                start_line,
                start_line,
            ));
        }
        if self
            .src
            .get(self.pos + 1..)
            .and_then(|s| s.chars().next())
            .is_some_and(is_var_ident_char)
        {
            return Ok(self.scan_named_variable(b'$'));
        }
        self.pos += 1;
        self.mark_code_line(start_line);
        Ok(PsToken::simple(
            PsTokenKind::Operator,
            "$".to_owned(),
            start_line,
            start_line,
        ))
    }

    fn scan_braced_variable(&mut self) -> Result<PsToken, LowerError> {
        let start = self.pos;
        let start_line = self.line;
        self.pos += 2;
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b'`' => {
                    self.pos += 1;
                    self.advance_char();
                }
                b'}' => {
                    self.pos += 1;
                    let end_line = self.line;
                    self.mark_code_range(start_line, end_line);
                    return Ok(PsToken::simple(
                        PsTokenKind::Variable,
                        self.src[start..self.pos].to_owned(),
                        start_line,
                        end_line,
                    ));
                }
                b'\n' => {
                    self.line += 1;
                    self.pos += 1;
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

    fn scan_at_token(&mut self, delims: &mut Vec<(u8, u32)>) -> Result<PsToken, LowerError> {
        let start_line = self.line;
        if self.peek_at(1) == Some(b'(') {
            self.pos += 2;
            self.mark_code_line(start_line);
            self.push_delim(delims, b'(', start_line)?;
            return Ok(PsToken::simple(
                PsTokenKind::Operator,
                "@(".to_owned(),
                start_line,
                start_line,
            ));
        }
        if self.peek_at(1) == Some(b'{') {
            self.pos += 2;
            self.mark_code_line(start_line);
            self.push_delim(delims, b'{', start_line)?;
            return Ok(PsToken::simple(
                PsTokenKind::Operator,
                "@{".to_owned(),
                start_line,
                start_line,
            ));
        }
        if self
            .src
            .get(self.pos + 1..)
            .and_then(|s| s.chars().next())
            .is_some_and(is_var_ident_char)
        {
            return Ok(self.scan_named_variable(b'@'));
        }
        self.pos += 1;
        self.mark_code_line(start_line);
        Ok(PsToken::simple(
            PsTokenKind::Operator,
            "@".to_owned(),
            start_line,
            start_line,
        ))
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
        let mut cursor = self.pos;
        if self.bytes[cursor] == b'0'
            && matches!(self.bytes.get(cursor + 1), Some(b'x' | b'X' | b'b' | b'B'))
        {
            cursor += 2;
            while self
                .bytes
                .get(cursor)
                .is_some_and(|b| b.is_ascii_hexdigit() || *b == b'_')
            {
                cursor += 1;
            }
        } else {
            while self
                .bytes
                .get(cursor)
                .is_some_and(|b| b.is_ascii_digit() || *b == b'_')
            {
                cursor += 1;
            }
            if self.bytes.get(cursor) == Some(&b'.')
                && self.bytes.get(cursor + 1).is_some_and(u8::is_ascii_digit)
            {
                cursor += 1;
                while self
                    .bytes
                    .get(cursor)
                    .is_some_and(|b| b.is_ascii_digit() || *b == b'_')
                {
                    cursor += 1;
                }
            }
            if matches!(self.bytes.get(cursor), Some(b'e' | b'E')) {
                let mut exp = cursor + 1;
                if matches!(self.bytes.get(exp), Some(b'+' | b'-')) {
                    exp += 1;
                }
                if self.bytes.get(exp).is_some_and(u8::is_ascii_digit) {
                    cursor = exp;
                    while self
                        .bytes
                        .get(cursor)
                        .is_some_and(|b| b.is_ascii_digit() || *b == b'_')
                    {
                        cursor += 1;
                    }
                }
            }
        }
        let suffix_start = cursor;
        while self.bytes.get(cursor).is_some_and(u8::is_ascii_alphabetic) {
            cursor += 1;
        }
        let suffix = &self.src[suffix_start..cursor];
        if !suffix.is_empty() && !is_numeric_suffix(suffix) {
            return None;
        }
        if self
            .bytes
            .get(cursor)
            .is_some_and(|&b| b == b'.' && self.bytes.get(cursor + 1) != Some(&b'.'))
        {
            return None;
        }
        if self.bytes.get(cursor).is_some_and(|&b| {
            b == b'-' && self.bytes.get(cursor + 1).is_some_and(u8::is_ascii_digit)
        }) {
            return None;
        }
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
    ) -> Result<Option<PsToken>, LowerError> {
        let rest = self.remaining();
        if (rest.starts_with("./")
            || rest.starts_with(".\\")
            || rest.starts_with("../")
            || rest.starts_with("..\\"))
            && rest.len() >= 2
        {
            return Ok(None);
        }
        if let Some(dash_len) = dash_char_len(rest)
            && dash_len > 1
        {
            let start_line = self.line;
            self.pos += dash_len;
            self.mark_code_line(start_line);
            return Ok(Some(PsToken::simple(
                PsTokenKind::Operator,
                "-".to_owned(),
                start_line,
                start_line,
            )));
        }
        let Some(op) = match_operator(rest.as_bytes()) else {
            return Ok(None);
        };
        let start_line = self.line;
        self.pos += op.len();
        self.mark_code_line(start_line);
        self.track_operator_delim(delims, op, start_line)?;
        Ok(Some(PsToken::simple(
            PsTokenKind::Operator,
            op.to_owned(),
            start_line,
            start_line,
        )))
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
        match op {
            "(" => self.push_delim(delims, b'(', line),
            "{" => self.push_delim(delims, b'{', line),
            "[" => self.push_delim(delims, b'[', line),
            ")" | "}" | "]" => {
                let expected = match op {
                    ")" => b'(',
                    "}" => b'{',
                    _ => b'[',
                };
                if !matches!(delims.pop(), Some((open, _)) if open == expected) {
                    return Err(LowerError::Unparsable(format!(
                        "unexpected {op:?} at line {line}"
                    )));
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn scan_word(&mut self) -> PsToken {
        let start_line = self.line;
        let mut text = String::new();
        let mut has_escape = false;
        while self.pos < self.bytes.len() {
            if self.consume_line_continuation() {
                continue;
            }
            let byte = self.bytes[self.pos];
            if byte == b'`' {
                has_escape = true;
                self.pos += 1;
                if let Some(escaped) = self.advance_char() {
                    text.push(escaped);
                }
                continue;
            }
            if is_word_terminator(byte) {
                break;
            }
            if !byte.is_ascii()
                && let Some(ch) = self.peek_char()
                && (ch.is_whitespace()
                    || strings::is_quote_char(ch)
                    || dash_char_len(self.remaining()).is_some())
            {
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
    if rest.len() >= 4
        && matches!(rest[0], b'*' | b'1'..=b'6')
        && rest[1] == b'>'
        && rest[2] == b'&'
        && rest[3] == b'1'
    {
        return Some(4);
    }
    if rest.len() >= 3
        && matches!(rest[0], b'*' | b'1'..=b'6')
        && rest[1] == b'>'
        && rest[2] == b'>'
    {
        return Some(3);
    }
    if rest.len() >= 2 && matches!(rest[0], b'*' | b'1'..=b'6') && rest[1] == b'>' {
        return Some(2);
    }
    if rest.starts_with(b">>&1") {
        return Some(4);
    }
    if rest.starts_with(b">&1") {
        return Some(3);
    }
    None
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

fn match_operator(rest: &[u8]) -> Option<&'static str> {
    if let Some((_, label)) = MULTI_BYTE_OPS
        .iter()
        .find(|&&(prefix, _)| rest.starts_with(prefix))
    {
        return Some(label);
    }
    let single = match *rest.first()? {
        b'|' => "|",
        b';' => ";",
        b',' => ",",
        b'(' => "(",
        b')' => ")",
        b'{' => "{",
        b'}' => "}",
        b'[' => "[",
        b']' => "]",
        b'=' => "=",
        b'!' => "!",
        b'?' => "?",
        b':' => ":",
        b'.' => ".",
        b'&' => "&",
        b'+' => "+",
        b'-' => "-",
        b'*' => "*",
        b'/' => "/",
        b'%' => "%",
        b'>' => ">",
        b'<' => "<",
        _ => return None,
    };
    Some(single)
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
