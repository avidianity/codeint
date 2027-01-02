use std::borrow::Cow;

use codeint_model::language::LowerError;

use super::{PsToken, PsTokenKind, Scanner, is_var_ident_char};

pub(super) fn is_single_quote(ch: char) -> bool {
    matches!(ch, '\'' | '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{201b}')
}

pub(super) fn is_double_quote(ch: char) -> bool {
    matches!(ch, '"' | '\u{201c}' | '\u{201d}' | '\u{201e}')
}

pub(super) fn is_quote_char(ch: char) -> bool {
    is_single_quote(ch) || is_double_quote(ch)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum StringKind {
    DoubleQuoted,
    HereString,
}

fn take_subexpression_char(scanner: &mut Scanner<'_>, enclosing: StringKind) -> Option<char> {
    let first = scanner.advance_char()?;
    let escapes_quote = enclosing == StringKind::DoubleQuoted
        && (first == '`' || is_double_quote(first))
        && scanner.peek_char().is_some_and(is_double_quote);
    if escapes_quote {
        scanner.advance_char()
    } else {
        Some(first)
    }
}

pub(super) fn take_subexpression_body<'a>(
    scanner: &mut Scanner<'a>,
    enclosing: StringKind,
) -> Result<Cow<'a, str>, LowerError> {
    let src = scanner.src;
    let start = scanner.pos;
    let mut unescaped: Option<String> = None;
    let mut open_parens = 1_usize;
    let mut before = start;
    while let Some(ch) = take_subexpression_char(scanner, enclosing) {
        if let Some(body) = &mut unescaped {
            body.push(ch);
        } else if scanner.pos - before > ch.len_utf8() {
            unescaped = Some(format!("{}{ch}", &src[start..before]));
        }
        before = scanner.pos;
        match ch {
            '(' => open_parens += 1,
            ')' => open_parens -= 1,
            _ => {}
        }
        if open_parens == 0 {
            return Ok(unescaped.map_or(Cow::Borrowed(&src[start..before]), Cow::Owned));
        }
    }
    Err(LowerError::Unparsable(format!(
        "unterminated subexpression before line {}",
        scanner.line
    )))
}

pub(super) fn try_scan_string_or_herestring(
    scanner: &mut Scanner<'_>,
) -> Result<Option<PsToken>, LowerError> {
    let rest = scanner.remaining();
    if let Some(after_at) = rest.strip_prefix('@')
        && let Some(quote) = after_at.chars().next()
    {
        if is_single_quote(quote) {
            return scan_here_string(scanner, false, 1 + quote.len_utf8()).map(Some);
        }
        if is_double_quote(quote) {
            return scan_here_string(scanner, true, 1 + quote.len_utf8()).map(Some);
        }
    }
    let Some(first) = scanner.peek_char() else {
        return Ok(None);
    };
    if is_single_quote(first) {
        return scan_single_quoted(scanner).map(Some);
    }
    if is_double_quote(first) {
        return scan_double_quoted(scanner).map(Some);
    }
    Ok(None)
}

fn scan_single_quoted(scanner: &mut Scanner<'_>) -> Result<PsToken, LowerError> {
    let start = scanner.pos;
    let start_line = scanner.line;
    scanner.advance_char();
    while let Some(ch) = scanner.advance_char() {
        if is_single_quote(ch) {
            if scanner.peek_char().is_some_and(is_single_quote) {
                scanner.advance_char();
                continue;
            }
            let end_line = scanner.line;
            scanner.mark_code_range(start_line, end_line);
            return Ok(PsToken::simple(
                PsTokenKind::String,
                scanner.src[start..scanner.pos].to_owned(),
                start_line,
                end_line,
            ));
        }
    }
    Err(LowerError::Unparsable(format!(
        "unterminated single-quoted string at line {start_line}"
    )))
}

const INLINE_SUBEXPR_MAX_BYTES: usize = 32;

struct ExpandableTextBuilder {
    buf: String,
    seg_start: usize,
    has_elided: bool,
}

impl ExpandableTextBuilder {
    fn new(start: usize) -> Self {
        Self {
            buf: String::new(),
            seg_start: start,
            has_elided: false,
        }
    }

    fn record_subexpr(&mut self, src: &str, sub_start: usize, sub_end: usize, inner: &[PsToken]) {
        let nested_sub = inner.iter().any(|tok| !tok.sub_tokens.is_empty());
        if !nested_sub && sub_end.saturating_sub(sub_start) <= INLINE_SUBEXPR_MAX_BYTES {
            return;
        }
        self.buf.push_str(&src[self.seg_start..sub_start]);
        self.buf.push_str("$(...)");
        self.seg_start = sub_end;
        self.has_elided = true;
    }

    fn finish(mut self, src: &str, end: usize) -> String {
        if !self.has_elided {
            return src[self.seg_start..end].to_owned();
        }
        self.buf.push_str(&src[self.seg_start..end]);
        self.buf
    }
}

fn scan_double_quoted(scanner: &mut Scanner<'_>) -> Result<PsToken, LowerError> {
    let start = scanner.pos;
    let start_line = scanner.line;
    let mut has_interpolation = false;
    let mut sub_tokens = Vec::new();
    let mut builder = ExpandableTextBuilder::new(start);
    scanner.advance_char();
    while let Some(ch) = scanner.advance_char() {
        if ch == '`' {
            scanner.advance_char();
            continue;
        }
        if is_double_quote(ch) {
            if scanner.peek_char().is_some_and(is_double_quote) {
                scanner.advance_char();
                continue;
            }
            let text = builder.finish(scanner.src, scanner.pos);
            return Ok(finish_string_token_text(
                scanner,
                text,
                start_line,
                has_interpolation,
                sub_tokens,
            ));
        }
        if ch == '$' {
            scan_dollar_in_expandable(
                scanner,
                StringKind::DoubleQuoted,
                &mut has_interpolation,
                &mut sub_tokens,
                &mut builder,
            )?;
        }
    }
    Err(LowerError::Unparsable(format!(
        "unterminated double-quoted string at line {start_line}"
    )))
}

fn consume_here_string_header(
    scanner: &mut Scanner<'_>,
    open_len: usize,
    start_line: u32,
) -> Result<(), LowerError> {
    scanner.pos += open_len;
    while matches!(scanner.peek(), Some(b' ' | b'\t')) {
        scanner.pos += 1;
    }
    let valid_eol = scanner.peek() == Some(b'\n')
        || (scanner.peek() == Some(b'\r') && scanner.peek_at(1) == Some(b'\n'));
    if !valid_eol {
        return Err(LowerError::Unparsable(format!(
            "here-string opener at line {start_line} must be followed by a newline"
        )));
    }
    scanner.advance_newline();
    Ok(())
}

fn finish_string_token_text(
    scanner: &mut Scanner<'_>,
    text: String,
    start_line: u32,
    has_interpolation: bool,
    sub_tokens: Vec<Vec<PsToken>>,
) -> PsToken {
    let end_line = scanner.line;
    scanner.mark_code_range(start_line, end_line);
    let mut token = PsToken::simple(PsTokenKind::String, text, start_line, end_line);
    token.has_interpolation = has_interpolation;
    token.sub_tokens = sub_tokens;
    token
}

fn step_here_string_expandable(
    scanner: &mut Scanner<'_>,
    ch: char,
    at_line_start: &mut bool,
    has_interpolation: &mut bool,
    sub_tokens: &mut Vec<Vec<PsToken>>,
    builder: &mut ExpandableTextBuilder,
) -> Result<(), LowerError> {
    if ch == '`' {
        if scanner.advance_char() == Some('\n') {
            *at_line_start = true;
        }
        return Ok(());
    }
    if ch == '$' {
        scan_dollar_in_expandable(
            scanner,
            StringKind::HereString,
            has_interpolation,
            sub_tokens,
            builder,
        )?;
    }
    Ok(())
}

fn scan_here_string(
    scanner: &mut Scanner<'_>,
    expandable: bool,
    open_len: usize,
) -> Result<PsToken, LowerError> {
    let start = scanner.pos;
    let start_line = scanner.line;
    consume_here_string_header(scanner, open_len, start_line)?;
    let mut has_interpolation = false;
    let mut sub_tokens = Vec::new();
    let mut builder = ExpandableTextBuilder::new(start);
    let mut at_line_start = true;
    while scanner.pos < scanner.bytes.len() {
        if at_line_start
            && let Some(close_len) = here_string_closer_len(scanner.remaining(), expandable)
        {
            scanner.pos += close_len;
            let text = builder.finish(scanner.src, scanner.pos);
            return Ok(finish_string_token_text(
                scanner,
                text,
                start_line,
                has_interpolation,
                sub_tokens,
            ));
        }
        let Some(ch) = scanner.advance_char() else {
            break;
        };
        if ch == '\n' {
            at_line_start = true;
            continue;
        }
        at_line_start = false;
        if expandable {
            step_here_string_expandable(
                scanner,
                ch,
                &mut at_line_start,
                &mut has_interpolation,
                &mut sub_tokens,
                &mut builder,
            )?;
        }
    }
    Err(LowerError::Unparsable(format!(
        "unterminated here-string started at line {start_line}"
    )))
}

fn here_string_closer_len(rest: &str, expandable: bool) -> Option<usize> {
    let quote = rest.chars().next()?;
    let matches_quote = if expandable {
        is_double_quote(quote)
    } else {
        is_single_quote(quote)
    };
    if !matches_quote {
        return None;
    }
    let after_quote = rest.get(quote.len_utf8()..)?;
    if after_quote.starts_with('@') {
        Some(quote.len_utf8() + 1)
    } else {
        None
    }
}

fn scan_dollar_in_expandable(
    scanner: &mut Scanner<'_>,
    enclosing: StringKind,
    has_interpolation: &mut bool,
    sub_tokens: &mut Vec<Vec<PsToken>>,
    builder: &mut ExpandableTextBuilder,
) -> Result<(), LowerError> {
    if scanner.peek() == Some(b'(') {
        let sub_start = scanner.pos - 1;
        scanner.pos += 1;
        let start_line = scanner.line;
        let body = take_subexpression_body(scanner, enclosing)?;
        let inner = scanner.scan_subexpression(body, start_line)?;
        builder.record_subexpr(scanner.src, sub_start, scanner.pos, &inner);
        *has_interpolation = true;
        sub_tokens.push(inner);
        return Ok(());
    }
    if scanner.peek() == Some(b'{') {
        *has_interpolation = true;
        let start_line = scanner.line;
        scanner.pos += 1;
        scanner.skip_braced_variable_body(start_line)?;
        return Ok(());
    }
    if scanner
        .peek_char()
        .is_some_and(|ch| is_var_ident_char(ch) || matches!(ch, '?' | '$' | '^'))
    {
        *has_interpolation = true;
    }
    Ok(())
}
