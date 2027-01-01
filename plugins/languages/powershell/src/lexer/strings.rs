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

fn scan_double_quoted(scanner: &mut Scanner<'_>) -> Result<PsToken, LowerError> {
    let start = scanner.pos;
    let start_line = scanner.line;
    let mut has_interpolation = false;
    let mut sub_tokens = Vec::new();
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
            let end_line = scanner.line;
            scanner.mark_code_range(start_line, end_line);
            let mut token = PsToken::simple(
                PsTokenKind::String,
                scanner.src[start..scanner.pos].to_owned(),
                start_line,
                end_line,
            );
            token.has_interpolation = has_interpolation;
            token.sub_tokens = sub_tokens;
            return Ok(token);
        }
        if ch == '$' {
            scan_dollar_in_expandable(scanner, &mut has_interpolation, &mut sub_tokens)?;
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

fn finish_string_token(
    scanner: &mut Scanner<'_>,
    start: usize,
    start_line: u32,
    has_interpolation: bool,
    sub_tokens: Vec<Vec<PsToken>>,
) -> PsToken {
    let end_line = scanner.line;
    scanner.mark_code_range(start_line, end_line);
    let mut token = PsToken::simple(
        PsTokenKind::String,
        scanner.src[start..scanner.pos].to_owned(),
        start_line,
        end_line,
    );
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
) -> Result<(), LowerError> {
    if ch == '`' {
        if scanner.advance_char() == Some('\n') {
            *at_line_start = true;
        }
        return Ok(());
    }
    if ch == '$' {
        scan_dollar_in_expandable(scanner, has_interpolation, sub_tokens)?;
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
    let mut at_line_start = true;
    while scanner.pos < scanner.bytes.len() {
        if at_line_start
            && let Some(close_len) = here_string_closer_len(scanner.remaining(), expandable)
        {
            scanner.pos += close_len;
            return Ok(finish_string_token(
                scanner,
                start,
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
    has_interpolation: &mut bool,
    sub_tokens: &mut Vec<Vec<PsToken>>,
) -> Result<(), LowerError> {
    if scanner.peek() == Some(b'(') {
        scanner.pos += 1;
        let inner = scanner.scan_subexpression()?;
        *has_interpolation = true;
        sub_tokens.push(inner);
        return Ok(());
    }
    if scanner.peek() == Some(b'{') {
        *has_interpolation = true;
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
