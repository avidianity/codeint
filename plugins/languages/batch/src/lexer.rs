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
    pub(crate) text: String,
    pub(crate) kind: BatchTokenKind,
    pub(crate) line: u32,
    pub(crate) end_line: u32,
    pub(crate) paren_depth: usize,
    pub(crate) cmd_start: bool,
    pub(crate) has_quotes: bool,
    pub(crate) is_fully_quoted: bool,
    pub(crate) has_percent_var: bool,
    pub(crate) has_delayed_var: bool,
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
    ForListStart,
    ForListRest,
}

pub(crate) struct LexedBatch {
    pub(crate) tokens: Vec<BatchToken>,
    pub(crate) code_lines: BTreeSet<u32>,
    pub(crate) header_comments: Vec<String>,
    pub(crate) double_colon_in_block_lines: BTreeSet<u32>,
}

struct WordTokenSpec {
    text: String,
    start_line: u32,
    end_line: u32,
    has_quotes: bool,
    is_fully_quoted: bool,
    cmd_start: bool,
    advance_state: bool,
}

struct BatchLexer<'a> {
    bytes: &'a [u8],
    src: &'a str,
    line: u32,
    pos: usize,
    expect: CmdExpect,
    expect_redirect_target: bool,
    header_window: HeaderWindow,
    at_line_start: bool,
    paren_stack: Vec<(ParenKind, u32)>,
    tokens: Vec<BatchToken>,
    code_lines: BTreeSet<u32>,
    header_comments: Vec<String>,
    double_colon_in_block_lines: BTreeSet<u32>,
}

pub(crate) fn scan(source: &str) -> Result<LexedBatch, LowerError> {
    let mut lexer = BatchLexer::new(source.strip_prefix('\u{feff}').unwrap_or(source));
    lexer.run()?;
    Ok(lexer.into_lexed())
}

impl<'a> BatchLexer<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            bytes: src.as_bytes(),
            src,
            line: 1,
            pos: 0,
            expect: CmdExpect::CmdStart,
            expect_redirect_target: false,
            header_window: HeaderWindow::BeforeCode,
            at_line_start: true,
            paren_stack: Vec::new(),
            tokens: Vec::new(),
            code_lines: BTreeSet::new(),
            header_comments: Vec::new(),
            double_colon_in_block_lines: BTreeSet::new(),
        }
    }

    fn into_lexed(self) -> LexedBatch {
        LexedBatch {
            tokens: self.tokens,
            code_lines: self.code_lines,
            header_comments: self.header_comments,
            double_colon_in_block_lines: self.double_colon_in_block_lines,
        }
    }

    fn paren_depth(&self) -> usize {
        self.paren_stack.len()
    }

    fn in_for_list(&self) -> bool {
        self.paren_stack.last().is_some_and(|&(kind, _)| {
            matches!(kind, ParenKind::ForListStart | ParenKind::ForListRest)
        })
    }

    fn push_simple_token(
        &mut self,
        kind: BatchTokenKind,
        text: String,
        line: u32,
        paren_depth: usize,
        cmd_start: bool,
    ) {
        self.tokens.push(BatchToken {
            kind,
            text,
            line,
            end_line: line,
            has_quotes: false,
            is_fully_quoted: false,
            has_percent_var: false,
            has_delayed_var: false,
            paren_depth,
            cmd_start,
        });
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
            self.scan_next_unit()?;
        }
        if let Some(&(_, open_line)) = self.paren_stack.last() {
            return Err(LowerError::Unparsable(format!(
                "unclosed parenthesized block starting at line {open_line}"
            )));
        }
        Ok(())
    }

    fn scan_next_unit(&mut self) -> Result<(), LowerError> {
        if self.is_physical_newline() {
            self.consume_newline_token();
            return Ok(());
        }
        if self.is_line_continuation() {
            self.advance_line_continuation();
            return Ok(());
        }
        if self.in_for_list() {
            self.scan_for_list_item();
            return Ok(());
        }
        self.scan_command_item()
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
        while self.pos < self.bytes.len() && !self.is_physical_newline() {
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
        while self.pos < self.bytes.len() && !self.is_physical_newline() {
            self.pos += 1;
        }
        if !name.is_empty() {
            self.header_window = HeaderWindow::Closed;
            self.code_lines.insert(line);
            let label = self.src[colon_pos..name_start + name.len()].to_owned();
            let depth = self.paren_depth();
            self.push_simple_token(BatchTokenKind::Label, label, line, depth, true);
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
            let depth = self.paren_depth();
            self.push_simple_token(BatchTokenKind::Operator, ")".to_owned(), line, depth, false);
            self.expect = CmdExpect::ForHeader;
            return;
        }
        let at_list_start = matches!(self.paren_stack.last(), Some((ParenKind::ForListStart, _)));
        if let Some((kind, _)) = self.paren_stack.last_mut()
            && *kind == ParenKind::ForListStart
        {
            *kind = ParenKind::ForListRest;
        }
        if at_list_start && matches!(b, b'\'' | b'`') {
            self.scan_for_f_command(b);
            return;
        }
        if b == b',' || b == b';' {
            self.pos += 1;
            return;
        }
        self.scan_word(true);
    }

    fn scan_for_f_command(&mut self, quote: u8) {
        let start_line = self.line;
        let mut acc = WordAccumulator {
            last_line: start_line,
            ..WordAccumulator::default()
        };
        acc.text.push(quote as char);
        self.pos += 1;
        while self.pos < self.bytes.len() {
            if let Some(cont) = self.step_word_control(&mut acc) {
                if !cont {
                    break;
                }
                continue;
            }
            let b = self.bytes[self.pos];
            acc.last_line = self.line;
            if b == quote && self.next_non_blank_is_close_paren(self.pos + 1) {
                acc.text.push(quote as char);
                self.pos += 1;
                break;
            }
            self.push_char(&mut acc.text);
        }
        self.push_word_token(WordTokenSpec {
            is_fully_quoted: false,
            cmd_start: false,
            text: acc.text,
            start_line,
            end_line: acc.last_line,
            has_quotes: false,
            advance_state: false,
        });
    }

    fn next_non_blank_is_close_paren(&self, mut pos: usize) -> bool {
        while pos < self.bytes.len() && matches!(self.bytes[pos], b' ' | b'\t' | b'\r' | b'\n') {
            pos += 1;
        }
        self.bytes.get(pos) == Some(&b')')
    }

    fn try_scan_prefix_or_paren(&mut self) -> Result<bool, LowerError> {
        let b = self.bytes[self.pos];
        if !self.expect_redirect_target && self.try_scan_cmd_prefix_or_open_paren(b)? {
            return Ok(true);
        }
        if b == b')' && self.paren_depth() > 0 {
            self.consume_close_paren();
            return Ok(true);
        }
        Ok(false)
    }

    fn try_scan_cmd_prefix_or_open_paren(&mut self, b: u8) -> Result<bool, LowerError> {
        if b == b'@' && self.expect == CmdExpect::CmdStart {
            self.pos += 1;
            return Ok(true);
        }
        if self.expect == CmdExpect::CmdStart && self.starts_rem_comment() {
            self.consume_rem_comment();
            return Ok(true);
        }
        if b == b'(' && self.can_open_paren() {
            self.consume_open_paren()?;
            return Ok(true);
        }
        Ok(false)
    }

    fn scan_command_item(&mut self) -> Result<(), LowerError> {
        if self.try_scan_prefix_or_paren()? {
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
        self.expect_redirect_target = false;
        let cmd_start = self.expect == CmdExpect::CmdStart;
        let kind = if self.expect == CmdExpect::ForAfterIn {
            ParenKind::ForListStart
        } else {
            ParenKind::Block
        };
        let depth_before = self.paren_depth();
        self.pos += 1;
        self.paren_stack.push((kind, line));
        self.header_window = HeaderWindow::Closed;
        self.code_lines.insert(line);
        self.push_simple_token(
            BatchTokenKind::Operator,
            "(".to_owned(),
            line,
            depth_before,
            cmd_start,
        );
        self.expect = match kind {
            ParenKind::ForListStart | ParenKind::ForListRest => CmdExpect::ForInList,
            ParenKind::Block => CmdExpect::CmdStart,
        };
        Ok(())
    }

    fn consume_close_paren(&mut self) {
        let line = self.line;
        self.expect_redirect_target = false;
        self.pos += 1;
        self.paren_stack.pop();
        self.code_lines.insert(line);
        let depth = self.paren_depth();
        self.push_simple_token(BatchTokenKind::Operator, ")".to_owned(), line, depth, false);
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
        self.expect_redirect_target = false;
        self.pos += op.len();
        self.header_window = HeaderWindow::Closed;
        self.code_lines.insert(line);
        let depth = self.paren_depth();
        self.push_simple_token(BatchTokenKind::Operator, op.to_owned(), line, depth, false);
        self.expect = if op == "==" {
            CmdExpect::IfCmpRhs
        } else {
            CmdExpect::CmdStart
        };
    }

    fn redirect_fd_prefix_len(&self, rem: &[u8]) -> usize {
        let starts_fd = rem[0].is_ascii_digit()
            && rem.get(1).is_some_and(|&c| c == b'>' || c == b'<')
            && (self.pos == 0 || is_redirect_boundary(self.bytes[self.pos - 1]));
        usize::from(starts_fd)
    }

    fn match_redirect(&self) -> Option<usize> {
        let rem = &self.bytes[self.pos..];
        if rem.is_empty() {
            return None;
        }
        let idx = self.redirect_fd_prefix_len(rem);
        let op = *rem.get(idx)?;
        if op != b'>' && op != b'<' {
            return None;
        }
        let mut len = idx + 1;
        if op == b'>' && rem.get(len) == Some(&b'>') {
            len += 1;
        }
        if rem.get(len) == Some(&b'&') && rem.get(len + 1).is_some_and(u8::is_ascii_digit) {
            len += 2;
        }
        Some(len)
    }

    fn consume_redirect(&mut self, len: usize) {
        let line = self.line;
        let text = self.src[self.pos..self.pos + len].to_owned();
        self.expect_redirect_target = !text.contains('&');
        self.pos += len;
        self.header_window = HeaderWindow::Closed;
        self.code_lines.insert(line);
        let depth = self.paren_depth();
        self.push_simple_token(BatchTokenKind::Redirect, text, line, depth, false);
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

    fn step_rem_escaped(&mut self, comment: &mut String) {
        if self.is_physical_newline() {
            self.consume_physical_newline();
            comment.push(' ');
        } else if self.is_stray_cr() {
            self.pos += 1;
        } else {
            self.push_char(comment);
        }
    }

    fn step_rem_paren(&self, b: u8, inner_parens: &mut usize, phase: RemArgPhase) -> bool {
        if self.paren_depth() == 0 || phase == RemArgPhase::PastFirstArg {
            return false;
        }
        if b == b'(' {
            *inner_parens += 1;
        } else if b == b')' {
            if *inner_parens == 0 {
                return true;
            }
            *inner_parens -= 1;
        }
        false
    }

    fn consume_rem_comment(&mut self) {
        self.pos += 3;
        let mut comment = String::new();
        let mut inner_parens = 0usize;
        let mut escaped_next = false;
        let mut phase = RemArgPhase::LeadingWs;

        while self.pos < self.bytes.len() {
            if escaped_next {
                escaped_next = false;
                self.step_rem_escaped(&mut comment);
                phase = advance_rem_phase(phase, false);
                continue;
            }
            if self.is_line_continuation() {
                self.advance_line_continuation();
                escaped_next = true;
                comment.push(' ');
                phase = advance_rem_phase(phase, true);
                continue;
            }
            if self.is_physical_newline() {
                break;
            }
            if self.is_stray_cr() {
                self.pos += 1;
                continue;
            }
            let b = self.bytes[self.pos];
            if self.step_rem_paren(b, &mut inner_parens, phase) {
                break;
            }
            if b == b'^' {
                self.pos += 1;
                escaped_next = true;
                continue;
            }
            phase = advance_rem_phase(phase, matches!(b, b' ' | b'\t'));
            self.push_char(&mut comment);
        }
        let trimmed = comment.trim();
        if self.header_window != HeaderWindow::Closed && !trimmed.is_empty() {
            self.header_comments.push(trimmed.to_owned());
        }
    }

    fn step_word_escape(&mut self, acc: &mut WordAccumulator) {
        if self.is_physical_newline() {
            self.consume_physical_newline();
        } else if self.is_stray_cr() {
            self.pos += 1;
        } else {
            acc.last_line = self.line;
            self.push_char(&mut acc.text);
            acc.ended_with_quote = false;
        }
    }

    fn toggle_double_quote(&mut self, acc: &mut WordAccumulator) {
        acc.has_quotes = true;
        acc.in_double = !acc.in_double;
        if !acc.in_double {
            acc.quote_spans += 1;
        }
        acc.ended_with_quote = !acc.in_double;
        acc.text.push('"');
        self.pos += 1;
    }

    fn step_word_control(&mut self, acc: &mut WordAccumulator) -> Option<bool> {
        if acc.escaped_next {
            acc.escaped_next = false;
            self.step_word_escape(acc);
            return Some(true);
        }
        if !acc.in_double && self.is_line_continuation() {
            self.advance_line_continuation();
            acc.escaped_next = true;
            return Some(true);
        }
        if self.is_physical_newline() {
            return Some(false);
        }
        if self.is_stray_cr() {
            if acc.is_unquoted() {
                return Some(false);
            }
            self.pos += 1;
            return Some(true);
        }
        None
    }

    fn step_word_byte(
        &mut self,
        acc: &mut WordAccumulator,
        for_list: bool,
        split_equality: bool,
        split_glued_cmd: bool,
    ) -> bool {
        if let Some(cont) = self.step_word_control(acc) {
            return cont;
        }
        let b = self.bytes[self.pos];
        if acc.is_unquoted() {
            if self.is_word_delimiter(b, for_list, split_equality)
                || (split_glued_cmd
                    && !acc.has_quotes
                    && is_glued_cmd_sep(b)
                    && is_glued_builtin_command(&acc.text))
            {
                return false;
            }
            if b == b'^' {
                acc.last_line = self.line;
                self.pos += 1;
                acc.escaped_next = true;
                return true;
            }
        }
        acc.last_line = self.line;
        if b == b'"' {
            self.toggle_double_quote(acc);
        } else {
            self.push_char(&mut acc.text);
            acc.ended_with_quote = false;
        }
        true
    }

    fn scan_word(&mut self, for_list: bool) {
        let start_line = self.line;
        let is_redirect_target = !for_list && std::mem::take(&mut self.expect_redirect_target);
        let can_advance = !for_list && !is_redirect_target;
        let split_equality = can_advance && self.should_split_equality(false);
        let split_glued_cmd = can_advance && self.expect == CmdExpect::CmdStart;
        let started_with_quote = self.bytes.get(self.pos) == Some(&b'"');
        let mut acc = WordAccumulator {
            last_line: start_line,
            ..WordAccumulator::default()
        };
        while self.pos < self.bytes.len()
            && self.step_word_byte(&mut acc, for_list, split_equality, split_glued_cmd)
        {}

        self.push_word_token(WordTokenSpec {
            is_fully_quoted: started_with_quote && acc.ended_with_quote && acc.quote_spans == 1,
            cmd_start: can_advance && self.is_word_cmd_start(false, &acc),
            text: acc.text,
            start_line,
            end_line: acc.last_line,
            has_quotes: acc.has_quotes,
            advance_state: can_advance,
        });
    }

    fn should_split_equality(&self, for_list: bool) -> bool {
        !for_list
            && matches!(
                self.expect,
                CmdExpect::IfAfterKw | CmdExpect::IfCondStart | CmdExpect::IfCmpOp
            )
    }

    fn is_word_cmd_start(&self, for_list: bool, acc: &WordAccumulator) -> bool {
        if for_list {
            return false;
        }
        self.expect == CmdExpect::CmdStart
            || (self.expect == CmdExpect::AfterCloseParen
                && !acc.has_quotes
                && acc.text.eq_ignore_ascii_case("else"))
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
            CmdExpect::CmdStart => expect_after_cmd_start(tok),
            CmdExpect::IfAfterKw
            | CmdExpect::IfCondStart
            | CmdExpect::IfUnaryArg
            | CmdExpect::IfCmpOp
            | CmdExpect::IfCmpRhs => advance_if_expect(self.expect, tok),
            CmdExpect::ForHeader => expect_after_for_header(tok),
            CmdExpect::ForAfterIn => CmdExpect::ForHeader,
            CmdExpect::ForInList => CmdExpect::ForInList,
            CmdExpect::AfterCloseParen if tok.is_keyword("else") => CmdExpect::CmdStart,
            CmdExpect::AfterCloseParen | CmdExpect::Args => CmdExpect::Args,
        };
    }

    fn consume_newline_token(&mut self) {
        let line = self.line;
        self.expect_redirect_target = false;
        self.consume_physical_newline();
        self.at_line_start = true;
        if !self.in_for_list() {
            self.expect = CmdExpect::CmdStart;
        }
        if self.tokens.last().is_some_and(|t| !t.is_newline()) {
            let depth = self.paren_depth();
            self.push_simple_token(BatchTokenKind::Newline, "\n".to_owned(), line, depth, false);
        }
    }

    fn is_physical_newline_at(&self, pos: usize) -> bool {
        self.bytes.get(pos) == Some(&b'\n')
            || (self.bytes.get(pos) == Some(&b'\r') && self.bytes.get(pos + 1) == Some(&b'\n'))
    }

    fn is_physical_newline(&self) -> bool {
        self.is_physical_newline_at(self.pos)
    }

    fn is_stray_cr(&self) -> bool {
        self.bytes.get(self.pos) == Some(&b'\r') && self.bytes.get(self.pos + 1) != Some(&b'\n')
    }

    fn consume_physical_newline(&mut self) {
        if self.bytes.get(self.pos) == Some(&b'\r') && self.bytes.get(self.pos + 1) == Some(&b'\n')
        {
            self.pos += 2;
            self.line = self.line.saturating_add(1);
        } else if self.bytes.get(self.pos) == Some(&b'\n') {
            self.pos += 1;
            self.line = self.line.saturating_add(1);
        }
    }

    fn is_line_continuation(&self) -> bool {
        self.bytes.get(self.pos) == Some(&b'^') && self.is_physical_newline_at(self.pos + 1)
    }

    fn advance_line_continuation(&mut self) {
        self.pos += 1;
        self.consume_physical_newline();
    }

    fn skip_horizontal_ws(&mut self) {
        while self.pos < self.bytes.len()
            && (matches!(self.bytes[self.pos], b' ' | b'\t') || self.is_stray_cr())
        {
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum RemArgPhase {
    LeadingWs,
    FirstArg,
    PastFirstArg,
}

fn advance_rem_phase(phase: RemArgPhase, is_ws: bool) -> RemArgPhase {
    match (phase, is_ws) {
        (RemArgPhase::LeadingWs, false) => RemArgPhase::FirstArg,
        (RemArgPhase::FirstArg, true) => RemArgPhase::PastFirstArg,
        _ => phase,
    }
}

fn is_glued_cmd_sep(b: u8) -> bool {
    matches!(b, b':' | b'/' | b'.' | b'\\')
}

fn is_glued_builtin_command(text: &str) -> bool {
    const GLUED_BUILTIN_COMMANDS: &[&str] = &[
        "call", "cd", "chdir", "del", "echo", "endlocal", "erase", "exit", "for", "goto", "if",
        "popd", "pushd", "rd", "rem", "rmdir", "set", "setlocal", "shift",
    ];
    GLUED_BUILTIN_COMMANDS
        .iter()
        .any(|kw| text.eq_ignore_ascii_case(kw))
}

#[derive(Default)]
struct WordAccumulator {
    text: String,
    last_line: u32,
    has_quotes: bool,
    in_double: bool,
    quote_spans: usize,
    ended_with_quote: bool,
    escaped_next: bool,
}

impl WordAccumulator {
    fn is_unquoted(&self) -> bool {
        !self.in_double
    }
}

fn expect_after_cmd_start(tok: &BatchToken) -> CmdExpect {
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

fn advance_if_expect(current: CmdExpect, tok: &BatchToken) -> CmdExpect {
    match current {
        CmdExpect::IfAfterKw => expect_after_if_kw(tok),
        CmdExpect::IfCondStart => expect_after_if_cond_start(tok),
        CmdExpect::IfCmpOp => expect_after_if_cmp_op(tok),
        _ => CmdExpect::CmdStart,
    }
}

fn expect_after_if_kw(tok: &BatchToken) -> CmdExpect {
    if tok.is_keyword("/i") {
        CmdExpect::IfAfterKw
    } else if tok.is_keyword("not") {
        CmdExpect::IfCondStart
    } else {
        expect_after_if_cond_start(tok)
    }
}

fn expect_after_if_cond_start(tok: &BatchToken) -> CmdExpect {
    if is_if_unary_predicate(tok) {
        CmdExpect::IfUnaryArg
    } else {
        CmdExpect::IfCmpOp
    }
}

fn expect_after_if_cmp_op(tok: &BatchToken) -> CmdExpect {
    if is_if_cmp_keyword(tok) {
        CmdExpect::IfCmpRhs
    } else {
        CmdExpect::CmdStart
    }
}

fn expect_after_for_header(tok: &BatchToken) -> CmdExpect {
    if tok.is_keyword("in") {
        CmdExpect::ForAfterIn
    } else if tok.is_keyword("do") {
        CmdExpect::CmdStart
    } else {
        CmdExpect::ForHeader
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

fn scan_tilde_percent(bytes: &[u8], pos: usize) -> (bool, usize) {
    let mut end = pos + 2;
    while end < bytes.len() && bytes[end].is_ascii_alphabetic() {
        end += 1;
    }
    if bytes.get(end).is_some_and(u8::is_ascii_digit) {
        (true, end + 1)
    } else {
        (true, end)
    }
}

fn scan_named_percent(bytes: &[u8], pos: usize) -> Option<(bool, usize)> {
    let rel_close = bytes[pos + 1..].iter().position(|&b| b == b'%')?;
    let inner = &bytes[pos + 1..pos + 1 + rel_close];
    if rel_close == 0
        || inner
            .iter()
            .any(|&b| matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
    {
        return None;
    }
    Some((true, pos + 1 + rel_close + 1))
}

fn scan_percent_at(bytes: &[u8], pos: usize) -> Option<(bool, usize)> {
    let next = *bytes.get(pos + 1)?;
    if next == b'%' {
        let is_for_var = bytes
            .get(pos + 2)
            .is_some_and(|&after| after.is_ascii_alphabetic() || after == b'~');
        return Some(if is_for_var {
            (true, pos + 3)
        } else {
            (false, pos + 2)
        });
    }
    if next.is_ascii_digit() || next == b'*' {
        return Some((true, pos + 2));
    }
    if next == b'~' {
        return Some(scan_tilde_percent(bytes, pos));
    }
    scan_named_percent(bytes, pos)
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
