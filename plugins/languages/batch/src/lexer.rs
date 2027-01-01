use std::collections::BTreeSet;

use codeint_model::language::LowerError;

#[cfg(test)]
mod tests;

const MAX_PAREN_DEPTH: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BatchTokenKind {
    Word,
    Operator,
    Redirect,
    Label,
    Newline,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BatchToken {
    pub(crate) kind: BatchTokenKind,
    pub(crate) text: String,
    pub(crate) line: u32,
    pub(crate) end_line: u32,
    pub(crate) has_quotes: bool,
    pub(crate) is_fully_quoted: bool,
    pub(crate) has_percent_var: bool,
    pub(crate) has_delayed_var: bool,
    pub(crate) at_suppressed: bool,
    pub(crate) paren_depth: usize,
    pub(crate) cmd_start: bool,
}

impl BatchToken {
    pub(crate) fn is_newline(&self) -> bool {
        self.kind == BatchTokenKind::Newline
    }

    pub(crate) fn is_op(&self, op: &str) -> bool {
        self.kind == BatchTokenKind::Operator && self.text == op
    }

    pub(crate) fn is_keyword(&self, kw: &str) -> bool {
        self.kind == BatchTokenKind::Word && !self.has_quotes && self.text.eq_ignore_ascii_case(kw)
    }

    pub(crate) fn has_var_expansion(&self) -> bool {
        self.has_percent_var || self.has_delayed_var
    }
}

pub(crate) struct LexedBatch {
    pub(crate) tokens: Vec<BatchToken>,
    pub(crate) code_lines: BTreeSet<u32>,
    pub(crate) header_comments: Vec<String>,
    pub(crate) double_colon_in_block_lines: BTreeSet<u32>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HeaderWindow {
    BeforeCode,
    SawInitialEcho,
    AfterInitialEchoOff,
    Closed,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CmdExpect {
    CmdStart,
    IfAfterKw,
    IfCondStart,
    IfUnaryArg,
    IfCmpOp,
    IfCmpRhs,
    ForHeader,
    ForAfterIn,
    ForInList,
    Args,
    AfterCloseParen,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ParenKind {
    Block,
    ForList,
}

struct WordTokenSpec {
    text: String,
    start_line: u32,
    end_line: u32,
    has_quotes: bool,
    is_fully_quoted: bool,
    at_suppressed: bool,
    cmd_start: bool,
    advance_state: bool,
}

pub(crate) fn scan(source: &str) -> Result<LexedBatch, LowerError> {
    let stripped = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut scanner = Scanner::new(stripped);
    scanner.run()?;
    Ok(LexedBatch {
        tokens: scanner.tokens,
        code_lines: scanner.code_lines,
        header_comments: scanner.header_comments,
        double_colon_in_block_lines: scanner.double_colon_in_block_lines,
    })
}

struct Scanner<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
    line: u32,
    at_line_start: bool,
    pending_at: bool,
    expect: CmdExpect,
    paren_stack: Vec<(ParenKind, u32)>,
    header_window: HeaderWindow,
    tokens: Vec<BatchToken>,
    code_lines: BTreeSet<u32>,
    header_comments: Vec<String>,
    double_colon_in_block_lines: BTreeSet<u32>,
}

impl<'a> Scanner<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            src,
            bytes: src.as_bytes(),
            pos: 0,
            line: 1,
            at_line_start: true,
            pending_at: false,
            expect: CmdExpect::CmdStart,
            paren_stack: Vec::new(),
            header_window: HeaderWindow::BeforeCode,
            tokens: Vec::new(),
            code_lines: BTreeSet::new(),
            header_comments: Vec::new(),
            double_colon_in_block_lines: BTreeSet::new(),
        }
    }

    fn paren_depth(&self) -> usize {
        self.paren_stack.len()
    }

    fn in_for_list(&self) -> bool {
        self.paren_stack
            .last()
            .is_some_and(|&(kind, _)| kind == ParenKind::ForList)
    }

    fn run(&mut self) -> Result<(), LowerError> {
        while self.pos < self.bytes.len() {
            if self.at_line_start && self.handle_line_start() {
                continue;
            }
            self.skip_horizontal_ws();
            if self.pos >= self.bytes.len() {
                break;
            }
            let b = self.bytes[self.pos];
            if b == b'\r' || b == b'\n' {
                self.consume_newline_token();
                continue;
            }
            if self.is_line_continuation() {
                self.advance_line_continuation();
                continue;
            }
            if self.in_for_list() {
                self.scan_for_list_item();
                continue;
            }
            self.scan_command_item()?;
        }
        if let Some(&(_, open_line)) = self.paren_stack.last() {
            return Err(LowerError::Unparsable(format!(
                "unclosed parenthesized block starting at line {open_line}"
            )));
        }
        Ok(())
    }

    fn handle_line_start(&mut self) -> bool {
        self.at_line_start = false;
        self.skip_horizontal_ws();
        if self.pos >= self.bytes.len() || self.in_for_list() {
            return false;
        }
        if self.bytes[self.pos] == b':' {
            if self.bytes.get(self.pos + 1) == Some(&b':') {
                self.consume_double_colon_comment();
            } else {
                self.consume_label_line();
            }
            return true;
        }
        false
    }

    fn consume_double_colon_comment(&mut self) {
        let start_line = self.line;
        let text_start = self.pos + 2;
        while self.pos < self.bytes.len()
            && self.bytes[self.pos] != b'\n'
            && self.bytes[self.pos] != b'\r'
        {
            self.pos += 1;
        }
        let comment = self.src[text_start..self.pos].trim().to_owned();
        if self.paren_depth() > 0 {
            self.code_lines.insert(start_line);
            self.double_colon_in_block_lines.insert(start_line);
        }
        if self.header_window != HeaderWindow::Closed && !comment.is_empty() {
            self.header_comments.push(comment);
        }
        if self.pos < self.bytes.len() {
            self.consume_physical_newline();
            self.at_line_start = true;
        }
    }

    fn consume_label_line(&mut self) {
        let line = self.line;
        let colon_pos = self.pos;
        self.pos += 1;
        let name_start = self.pos;
        while self.pos < self.bytes.len() && !is_label_terminator(self.bytes[self.pos]) {
            self.pos += 1;
        }
        let name = &self.src[name_start..self.pos];
        while self.pos < self.bytes.len()
            && self.bytes[self.pos] != b'\n'
            && self.bytes[self.pos] != b'\r'
        {
            self.pos += 1;
        }
        if !name.is_empty() {
            self.header_window = HeaderWindow::Closed;
            self.code_lines.insert(line);
            self.tokens.push(BatchToken {
                kind: BatchTokenKind::Label,
                text: self.src[colon_pos..name_start + name.len()].to_owned(),
                line,
                end_line: line,
                has_quotes: false,
                is_fully_quoted: false,
                has_percent_var: false,
                has_delayed_var: false,
                at_suppressed: false,
                paren_depth: self.paren_depth(),
                cmd_start: true,
            });
            self.expect = CmdExpect::CmdStart;
        }
        if self.pos < self.bytes.len() {
            self.consume_newline_token();
        }
    }

    fn scan_for_list_item(&mut self) {
        let b = self.bytes[self.pos];
        if b == b')' {
            let line = self.line;
            self.pos += 1;
            self.paren_stack.pop();
            self.code_lines.insert(line);
            self.tokens.push(BatchToken {
                kind: BatchTokenKind::Operator,
                text: ")".to_owned(),
                line,
                end_line: line,
                has_quotes: false,
                is_fully_quoted: false,
                has_percent_var: false,
                has_delayed_var: false,
                at_suppressed: false,
                paren_depth: self.paren_depth(),
                cmd_start: false,
            });
            self.expect = CmdExpect::ForHeader;
            return;
        }
        if b == b',' || b == b';' {
            self.pos += 1;
            return;
        }
        self.scan_word(true);
    }

    fn scan_command_item(&mut self) -> Result<(), LowerError> {
        let b = self.bytes[self.pos];
        if b == b'@' && self.expect == CmdExpect::CmdStart {
            self.pos += 1;
            self.pending_at = true;
            return Ok(());
        }
        if self.expect == CmdExpect::CmdStart && self.starts_rem_comment() {
            self.pending_at = false;
            self.consume_rem_comment();
            return Ok(());
        }
        if b == b'(' && self.can_open_paren() {
            return self.consume_open_paren();
        }
        if b == b')' && self.paren_depth() > 0 {
            self.consume_close_paren();
            return Ok(());
        }
        if let Some(op) = self.match_operator() {
            self.consume_operator(op);
            return Ok(());
        }
        if let Some(len) = self.match_redirect() {
            self.consume_redirect(len);
            return Ok(());
        }
        self.scan_word(false);
        Ok(())
    }

    fn can_open_paren(&self) -> bool {
        matches!(self.expect, CmdExpect::CmdStart | CmdExpect::ForAfterIn)
    }

    fn consume_open_paren(&mut self) -> Result<(), LowerError> {
        if self.paren_stack.len() >= MAX_PAREN_DEPTH {
            return Err(LowerError::Unparsable(format!(
                "parenthesized blocks nested deeper than {MAX_PAREN_DEPTH} levels"
            )));
        }
        let line = self.line;
        let at_suppressed = std::mem::take(&mut self.pending_at);
        let cmd_start = self.expect == CmdExpect::CmdStart;
        let kind = if self.expect == CmdExpect::ForAfterIn {
            ParenKind::ForList
        } else {
            ParenKind::Block
        };
        let depth_before = self.paren_depth();
        self.pos += 1;
        self.paren_stack.push((kind, line));
        self.header_window = HeaderWindow::Closed;
        self.code_lines.insert(line);
        self.tokens.push(BatchToken {
            kind: BatchTokenKind::Operator,
            text: "(".to_owned(),
            line,
            end_line: line,
            has_quotes: false,
            is_fully_quoted: false,
            has_percent_var: false,
            has_delayed_var: false,
            at_suppressed,
            paren_depth: depth_before,
            cmd_start,
        });
        self.expect = match kind {
            ParenKind::ForList => CmdExpect::ForInList,
            ParenKind::Block => CmdExpect::CmdStart,
        };
        Ok(())
    }

    fn consume_close_paren(&mut self) {
        let line = self.line;
        self.pending_at = false;
        self.pos += 1;
        self.paren_stack.pop();
        self.code_lines.insert(line);
        self.tokens.push(BatchToken {
            kind: BatchTokenKind::Operator,
            text: ")".to_owned(),
            line,
            end_line: line,
            has_quotes: false,
            is_fully_quoted: false,
            has_percent_var: false,
            has_delayed_var: false,
            at_suppressed: false,
            paren_depth: self.paren_depth(),
            cmd_start: false,
        });
        self.expect = CmdExpect::AfterCloseParen;
    }

    fn match_operator(&self) -> Option<&'static str> {
        let rem = &self.bytes[self.pos..];
        if rem.starts_with(b"&&") {
            Some("&&")
        } else if rem.starts_with(b"||") {
            Some("||")
        } else if rem.starts_with(b"==")
            && matches!(
                self.expect,
                CmdExpect::IfCmpOp | CmdExpect::IfAfterKw | CmdExpect::IfCondStart
            )
        {
            Some("==")
        } else if rem.starts_with(b"&") {
            Some("&")
        } else if rem.starts_with(b"|") {
            Some("|")
        } else {
            None
        }
    }

    fn consume_operator(&mut self, op: &'static str) {
        let line = self.line;
        self.pending_at = false;
        self.pos += op.len();
        self.header_window = HeaderWindow::Closed;
        self.code_lines.insert(line);
        self.tokens.push(BatchToken {
            kind: BatchTokenKind::Operator,
            text: op.to_owned(),
            line,
            end_line: line,
            has_quotes: false,
            is_fully_quoted: false,
            has_percent_var: false,
            has_delayed_var: false,
            at_suppressed: false,
            paren_depth: self.paren_depth(),
            cmd_start: false,
        });
        self.expect = if op == "==" {
            CmdExpect::IfCmpRhs
        } else {
            CmdExpect::CmdStart
        };
    }

    fn match_redirect(&self) -> Option<usize> {
        let rem = &self.bytes[self.pos..];
        if rem.is_empty() {
            return None;
        }
        let mut idx = 0usize;
        if rem[0].is_ascii_digit()
            && rem.get(1).is_some_and(|&c| c == b'>' || c == b'<')
            && (self.pos == 0 || is_redirect_boundary(self.bytes[self.pos - 1]))
        {
            idx = 1;
        }
        match rem.get(idx)? {
            b'>' => {
                let mut len = idx + 1;
                if rem.get(len) == Some(&b'>') {
                    len += 1;
                }
                if rem.get(len) == Some(&b'&') && rem.get(len + 1).is_some_and(u8::is_ascii_digit) {
                    len += 2;
                }
                Some(len)
            }
            b'<' => {
                let mut len = idx + 1;
                if rem.get(len) == Some(&b'&') && rem.get(len + 1).is_some_and(u8::is_ascii_digit) {
                    len += 2;
                }
                Some(len)
            }
            _ => None,
        }
    }

    fn consume_redirect(&mut self, len: usize) {
        let line = self.line;
        self.pending_at = false;
        let text = self.src[self.pos..self.pos + len].to_owned();
        self.pos += len;
        self.header_window = HeaderWindow::Closed;
        self.code_lines.insert(line);
        self.tokens.push(BatchToken {
            kind: BatchTokenKind::Redirect,
            text,
            line,
            end_line: line,
            has_quotes: false,
            is_fully_quoted: false,
            has_percent_var: false,
            has_delayed_var: false,
            at_suppressed: false,
            paren_depth: self.paren_depth(),
            cmd_start: false,
        });
    }

    fn starts_rem_comment(&self) -> bool {
        let rem = &self.bytes[self.pos..];
        if rem.len() < 3 {
            return false;
        }
        if !rem[..3].eq_ignore_ascii_case(b"rem") {
            return false;
        }
        match rem.get(3) {
            None => true,
            Some(&b) => matches!(
                b,
                b' ' | b'\t'
                    | b'\r'
                    | b'\n'
                    | b'&'
                    | b'|'
                    | b')'
                    | b'<'
                    | b'>'
                    | b';'
                    | b','
                    | b'^'
            ),
        }
    }

    fn consume_rem_comment(&mut self) {
        self.pos += 3;
        let mut comment = String::new();
        let mut inner_parens = 0usize;
        let mut escaped_next = false;

        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if escaped_next {
                escaped_next = false;
                if b == b'\r' || b == b'\n' {
                    self.consume_physical_newline();
                    comment.push(' ');
                    continue;
                }
                self.push_char(&mut comment);
                continue;
            }
            if self.is_line_continuation() {
                self.advance_line_continuation();
                escaped_next = true;
                comment.push(' ');
                continue;
            }
            if b == b'\r' || b == b'\n' {
                break;
            }
            if b == b'^' {
                self.pos += 1;
                escaped_next = true;
                continue;
            }
            if self.paren_depth() > 0 {
                if b == b'(' {
                    inner_parens += 1;
                } else if b == b')' {
                    if inner_parens == 0 {
                        break;
                    }
                    inner_parens -= 1;
                }
            }
            self.push_char(&mut comment);
        }
        let trimmed = comment.trim();
        if self.header_window != HeaderWindow::Closed && !trimmed.is_empty() {
            self.header_comments.push(trimmed.to_owned());
        }
    }

    fn scan_word(&mut self, for_list: bool) {
        let start_line = self.line;
        let at_suppressed = if for_list {
            false
        } else {
            std::mem::take(&mut self.pending_at)
        };
        let split_equality = !for_list
            && matches!(
                self.expect,
                CmdExpect::IfAfterKw | CmdExpect::IfCondStart | CmdExpect::IfCmpOp
            );
        let mut text = String::new();
        let mut has_quotes = false;
        let mut in_double = false;
        let mut in_single = false;
        let mut in_backtick = false;
        let mut quote_spans = 0usize;
        let started_with_quote = self.bytes.get(self.pos) == Some(&b'"');
        let mut ended_with_quote = false;
        let mut escaped_next = false;

        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if escaped_next {
                escaped_next = false;
                if b == b'\r' || b == b'\n' {
                    self.consume_physical_newline();
                    continue;
                }
                self.push_char(&mut text);
                ended_with_quote = false;
                continue;
            }
            let unquoted = !in_double && !in_single && !in_backtick;
            if unquoted && self.is_line_continuation() {
                self.advance_line_continuation();
                escaped_next = true;
                continue;
            }
            if b == b'\r' || b == b'\n' {
                break;
            }
            if unquoted {
                if self.is_word_delimiter(b, for_list, split_equality) {
                    break;
                }
                if b == b'^' {
                    self.pos += 1;
                    escaped_next = true;
                    continue;
                }
            }
            if b == b'"' && !in_single && !in_backtick {
                has_quotes = true;
                in_double = !in_double;
                if !in_double {
                    quote_spans += 1;
                }
                ended_with_quote = !in_double;
                text.push('"');
                self.pos += 1;
                continue;
            }
            if for_list && b == b'\'' && !in_double && !in_backtick {
                in_single = !in_single;
                text.push('\'');
                self.pos += 1;
                ended_with_quote = false;
                continue;
            }
            if for_list && b == b'`' && !in_double && !in_single {
                in_backtick = !in_backtick;
                text.push('`');
                self.pos += 1;
                ended_with_quote = false;
                continue;
            }
            self.push_char(&mut text);
            ended_with_quote = false;
        }

        let end_line = self.line;
        let is_fully_quoted = started_with_quote && ended_with_quote && quote_spans == 1;
        let cmd_start = !for_list
            && (self.expect == CmdExpect::CmdStart
                || (self.expect == CmdExpect::AfterCloseParen
                    && !has_quotes
                    && text.eq_ignore_ascii_case("else")));
        self.push_word_token(WordTokenSpec {
            text,
            start_line,
            end_line,
            has_quotes,
            is_fully_quoted,
            at_suppressed,
            cmd_start,
            advance_state: !for_list,
        });
    }

    fn is_word_delimiter(&self, b: u8, for_list: bool, split_equality: bool) -> bool {
        if for_list {
            return matches!(b, b' ' | b'\t' | b')' | b',' | b';');
        }
        matches!(b, b' ' | b'\t' | b'&' | b'|' | b'<' | b'>')
            || (b == b')' && self.paren_depth() > 0)
            || (split_equality && self.bytes[self.pos..].starts_with(b"=="))
    }

    fn push_word_token(&mut self, spec: WordTokenSpec) {
        self.record_lines(spec.start_line, spec.end_line);
        let (has_percent_var, has_delayed_var) = detect_var_expansions(&spec.text);
        let tok = BatchToken {
            kind: BatchTokenKind::Word,
            text: spec.text,
            line: spec.start_line,
            end_line: spec.end_line,
            has_quotes: spec.has_quotes,
            is_fully_quoted: spec.is_fully_quoted,
            has_percent_var,
            has_delayed_var,
            at_suppressed: spec.at_suppressed,
            paren_depth: self.paren_depth(),
            cmd_start: spec.cmd_start,
        };
        if spec.advance_state {
            self.update_header_window(&tok);
            self.advance_expect_for_word(&tok);
        }
        self.tokens.push(tok);
    }

    fn update_header_window(&mut self, tok: &BatchToken) {
        self.header_window = match self.header_window {
            HeaderWindow::BeforeCode if tok.is_keyword("echo") => HeaderWindow::SawInitialEcho,
            HeaderWindow::SawInitialEcho if tok.is_keyword("off") => {
                HeaderWindow::AfterInitialEchoOff
            }
            _ => HeaderWindow::Closed,
        };
    }

    fn advance_expect_for_word(&mut self, tok: &BatchToken) {
        self.expect = match self.expect {
            CmdExpect::CmdStart => {
                if tok.is_keyword("if") {
                    CmdExpect::IfAfterKw
                } else if tok.is_keyword("for") {
                    CmdExpect::ForHeader
                } else if tok.is_keyword("else") {
                    CmdExpect::CmdStart
                } else {
                    CmdExpect::Args
                }
            }
            CmdExpect::IfAfterKw => {
                if tok.is_keyword("/i") {
                    CmdExpect::IfAfterKw
                } else if tok.is_keyword("not") {
                    CmdExpect::IfCondStart
                } else if is_if_unary_predicate(tok) {
                    CmdExpect::IfUnaryArg
                } else {
                    CmdExpect::IfCmpOp
                }
            }
            CmdExpect::IfCondStart => {
                if is_if_unary_predicate(tok) {
                    CmdExpect::IfUnaryArg
                } else {
                    CmdExpect::IfCmpOp
                }
            }
            CmdExpect::IfUnaryArg | CmdExpect::IfCmpRhs => CmdExpect::CmdStart,
            CmdExpect::IfCmpOp => {
                if is_if_cmp_keyword(tok) {
                    CmdExpect::IfCmpRhs
                } else {
                    CmdExpect::CmdStart
                }
            }
            CmdExpect::ForHeader => {
                if tok.is_keyword("in") {
                    CmdExpect::ForAfterIn
                } else if tok.is_keyword("do") {
                    CmdExpect::CmdStart
                } else {
                    CmdExpect::ForHeader
                }
            }
            CmdExpect::ForAfterIn => CmdExpect::ForHeader,
            CmdExpect::ForInList => CmdExpect::ForInList,
            CmdExpect::AfterCloseParen => {
                if tok.is_keyword("else") {
                    CmdExpect::CmdStart
                } else {
                    CmdExpect::Args
                }
            }
            CmdExpect::Args => CmdExpect::Args,
        };
    }

    fn consume_newline_token(&mut self) {
        let line = self.line;
        self.pending_at = false;
        self.consume_physical_newline();
        self.at_line_start = true;
        if !self.in_for_list() {
            self.expect = CmdExpect::CmdStart;
        }
        if self.tokens.last().is_some_and(|t| !t.is_newline()) {
            self.tokens.push(BatchToken {
                kind: BatchTokenKind::Newline,
                text: "\n".to_owned(),
                line,
                end_line: line,
                has_quotes: false,
                is_fully_quoted: false,
                has_percent_var: false,
                has_delayed_var: false,
                at_suppressed: false,
                paren_depth: self.paren_depth(),
                cmd_start: false,
            });
        }
    }

    fn consume_physical_newline(&mut self) {
        if self.bytes.get(self.pos) == Some(&b'\r') {
            self.pos += 1;
            if self.bytes.get(self.pos) == Some(&b'\n') {
                self.pos += 1;
            }
        } else if self.bytes.get(self.pos) == Some(&b'\n') {
            self.pos += 1;
        }
        self.line = self.line.saturating_add(1);
    }

    fn is_line_continuation(&self) -> bool {
        self.bytes.get(self.pos) == Some(&b'^')
            && matches!(self.bytes.get(self.pos + 1), Some(&b'\n' | &b'\r'))
    }

    fn advance_line_continuation(&mut self) {
        self.pos += 1;
        self.consume_physical_newline();
    }

    fn skip_horizontal_ws(&mut self) {
        while self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b' ' | b'\t') {
            self.pos += 1;
        }
    }

    fn push_char(&mut self, out: &mut String) {
        if let Some(ch) = self.src[self.pos..].chars().next() {
            out.push(ch);
            self.pos += ch.len_utf8();
        }
    }

    fn record_lines(&mut self, start_line: u32, end_line: u32) {
        for line in start_line..=end_line {
            self.code_lines.insert(line);
        }
    }
}

fn is_label_terminator(b: u8) -> bool {
    matches!(
        b,
        b' ' | b'\t'
            | b'\r'
            | b'\n'
            | b':'
            | b'+'
            | b','
            | b';'
            | b'='
            | b'&'
            | b'|'
            | b'<'
            | b'>'
            | b'('
            | b')'
    )
}

fn is_redirect_boundary(prev: u8) -> bool {
    matches!(
        prev,
        b' ' | b'\t' | b'\r' | b'\n' | b'&' | b'|' | b'(' | b')'
    )
}

fn is_if_unary_predicate(tok: &BatchToken) -> bool {
    tok.is_keyword("exist")
        || tok.is_keyword("defined")
        || tok.is_keyword("errorlevel")
        || tok.is_keyword("cmdextversion")
}

fn is_if_cmp_keyword(tok: &BatchToken) -> bool {
    tok.is_keyword("equ")
        || tok.is_keyword("neq")
        || tok.is_keyword("lss")
        || tok.is_keyword("leq")
        || tok.is_keyword("gtr")
        || tok.is_keyword("geq")
}

pub(crate) fn detect_var_expansions(text: &str) -> (bool, bool) {
    let bytes = text.as_bytes();
    let mut has_percent = false;
    let mut has_delayed = false;
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'%' => {
                if let Some((is_var, next)) = scan_percent_at(bytes, i) {
                    has_percent |= is_var;
                    i = next;
                } else {
                    i += 1;
                }
            }
            b'!' => {
                if let Some(next) = scan_delayed_at(bytes, i) {
                    has_delayed = true;
                    i = next;
                } else {
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }
    (has_percent, has_delayed)
}

fn scan_percent_at(bytes: &[u8], pos: usize) -> Option<(bool, usize)> {
    let next = *bytes.get(pos + 1)?;
    if next == b'%' {
        if let Some(&after) = bytes.get(pos + 2)
            && (after.is_ascii_alphabetic() || after == b'~')
        {
            return Some((true, pos + 3));
        }
        return Some((false, pos + 2));
    }
    if next.is_ascii_digit() || next == b'*' {
        return Some((true, pos + 2));
    }
    if next == b'~' {
        let mut end = pos + 2;
        while end < bytes.len() && bytes[end].is_ascii_alphabetic() {
            end += 1;
        }
        if bytes.get(end).is_some_and(u8::is_ascii_digit) {
            return Some((true, end + 1));
        }
        return Some((true, end));
    }
    if let Some(rel_close) = bytes[pos + 1..].iter().position(|&b| b == b'%')
        && rel_close > 0
        && !bytes[pos + 1..pos + 1 + rel_close]
            .iter()
            .any(|&b| matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
    {
        return Some((true, pos + 1 + rel_close + 1));
    }
    None
}

fn scan_delayed_at(bytes: &[u8], pos: usize) -> Option<usize> {
    let rel_close = bytes[pos + 1..].iter().position(|&b| b == b'!')?;
    if rel_close == 0 {
        return None;
    }
    let inner = &bytes[pos + 1..pos + 1 + rel_close];
    let first = inner[0];
    if !first.is_ascii_alphabetic() && first != b'_' {
        return None;
    }
    if inner
        .iter()
        .any(|&b| matches!(b, b' ' | b'\t' | b'\r' | b'\n' | b'"'))
    {
        return None;
    }
    Some(pos + 1 + rel_close + 1)
}
