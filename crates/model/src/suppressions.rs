use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

const NEXT_LINE_PREFIX: &str = "codeint-ignore-next-line";
const FILE_PREFIX: &str = "codeint-ignore-file";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SuppressionKind {
    NextLine,
    File,
}

impl SuppressionKind {
    pub const fn key(self) -> &'static str {
        match self {
            SuppressionKind::NextLine => "next_line",
            SuppressionKind::File => "file",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InlineSuppression {
    pub line: u32,
    pub target_line: Option<u32>,
    pub kind: SuppressionKind,
    pub target: String,
    pub reason: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScanState {
    Code,
    BlockComment,
    HtmlComment,
    RawString(usize),
    BacktickString,
    TripleQuote(u8),
}

pub fn scan_suppressions(source: &str) -> Vec<InlineSuppression> {
    let mut state = ScanState::Code;
    let mut found = Vec::new();
    for (index, raw_line) in source.lines().enumerate() {
        let Some(line_number) = u32::try_from(index + 1).ok() else {
            break;
        };
        scan_line(raw_line, line_number, &mut state, &mut found);
    }
    resolve_next_line_targets(&mut found);
    found
}

fn resolve_next_line_targets(suppressions: &mut [InlineSuppression]) {
    let next_line_lines: BTreeSet<u32> = suppressions
        .iter()
        .filter(|entry| entry.kind == SuppressionKind::NextLine)
        .map(|entry| entry.line)
        .collect();
    for entry in suppressions {
        if entry.kind == SuppressionKind::NextLine {
            let mut target = entry.line.saturating_add(1);
            while next_line_lines.contains(&target) {
                target = target.saturating_add(1);
            }
            entry.target_line = Some(target);
        }
    }
}

fn scan_line(
    line: &str,
    line_number: u32,
    state: &mut ScanState,
    found: &mut Vec<InlineSuppression>,
) {
    let bytes = line.as_bytes();
    let mut pos = 0;
    while pos < bytes.len() {
        pos = match *state {
            ScanState::Code => scan_code_step(line, bytes, pos, line_number, state, found),
            ScanState::BlockComment => {
                scan_delimited_comment(line, pos, "*/", line_number, state, found)
            }
            ScanState::HtmlComment => {
                scan_delimited_comment(line, pos, "-->", line_number, state, found)
            }
            ScanState::RawString(hashes) => scan_raw_string_end(bytes, pos, hashes, state),
            ScanState::BacktickString => scan_backtick_end(bytes, pos, state),
            ScanState::TripleQuote(quote) => scan_triple_quote_end(bytes, pos, quote, state),
        };
    }
}

fn scan_code_step(
    line: &str,
    bytes: &[u8],
    pos: usize,
    line_number: u32,
    state: &mut ScanState,
    found: &mut Vec<InlineSuppression>,
) -> usize {
    if let Some((body_start, close)) = delimited_comment_opener(bytes, pos) {
        return consume_delimited_comment(line, body_start, close, line_number, state, found);
    }
    if let Some(body_start) = line_comment_opener(bytes, pos) {
        record_directive(&line[body_start..], line_number, found);
        return bytes.len();
    }
    if let Some((after_opener, hashes)) = raw_string_opener(bytes, pos) {
        *state = ScanState::RawString(hashes);
        return after_opener;
    }
    if let Some(quote) = triple_quote_opener(bytes, pos) {
        *state = ScanState::TripleQuote(quote);
        return pos + 3;
    }
    match bytes[pos] {
        b'"' => skip_quoted_string(bytes, pos, b'"'),
        b'\'' => skip_single_quoted(bytes, pos),
        b'`' => {
            *state = ScanState::BacktickString;
            pos + 1
        }
        _ => pos + 1,
    }
}

fn line_comment_opener(bytes: &[u8], pos: usize) -> Option<usize> {
    if bytes.get(pos..pos + 2) == Some(b"//") || bytes.get(pos..pos + 2) == Some(b"--") {
        return Some(pos + 2);
    }
    if bytes[pos] == b'#' {
        return Some(pos + 1);
    }
    None
}

fn delimited_comment_opener(bytes: &[u8], pos: usize) -> Option<(usize, &'static str)> {
    if bytes.get(pos..pos + 2) == Some(b"/*") {
        return Some((pos + 2, "*/"));
    }
    if bytes.get(pos..pos + 4) == Some(b"<!--") {
        return Some((pos + 4, "-->"));
    }
    None
}

fn consume_delimited_comment(
    line: &str,
    body_start: usize,
    close: &'static str,
    line_number: u32,
    state: &mut ScanState,
    found: &mut Vec<InlineSuppression>,
) -> usize {
    let rest = &line[body_start..];
    if let Some(end_offset) = rest.find(close) {
        record_directive(&rest[..end_offset], line_number, found);
        return body_start + end_offset + close.len();
    }
    record_directive(rest, line_number, found);
    *state = if close == "*/" {
        ScanState::BlockComment
    } else {
        ScanState::HtmlComment
    };
    line.len()
}

fn scan_delimited_comment(
    line: &str,
    pos: usize,
    close: &str,
    line_number: u32,
    state: &mut ScanState,
    found: &mut Vec<InlineSuppression>,
) -> usize {
    let rest = &line[pos..];
    if let Some(end_offset) = rest.find(close) {
        record_directive(&rest[..end_offset], line_number, found);
        *state = ScanState::Code;
        return pos + end_offset + close.len();
    }
    record_directive(rest, line_number, found);
    line.len()
}

fn raw_string_opener(bytes: &[u8], pos: usize) -> Option<(usize, usize)> {
    if bytes[pos] != b'r' {
        return None;
    }
    if pos > 0 && is_ident_byte(bytes[pos - 1]) {
        return None;
    }
    let mut cursor = pos + 1;
    while bytes.get(cursor) == Some(&b'#') {
        cursor += 1;
    }
    if bytes.get(cursor) == Some(&b'"') {
        return Some((cursor + 1, cursor - pos - 1));
    }
    None
}

fn is_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn triple_quote_opener(bytes: &[u8], pos: usize) -> Option<u8> {
    let quote = bytes[pos];
    if (quote == b'"' || quote == b'\'')
        && bytes.get(pos + 1) == Some(&quote)
        && bytes.get(pos + 2) == Some(&quote)
    {
        return Some(quote);
    }
    None
}

fn skip_quoted_string(bytes: &[u8], pos: usize, quote: u8) -> usize {
    let mut cursor = pos + 1;
    while cursor < bytes.len() {
        if bytes[cursor] == b'\\' {
            cursor = (cursor + 2).min(bytes.len());
            continue;
        }
        if bytes[cursor] == quote {
            return cursor + 1;
        }
        cursor += 1;
    }
    bytes.len()
}

fn skip_single_quoted(bytes: &[u8], pos: usize) -> usize {
    let mut cursor = pos + 1;
    while cursor < bytes.len() {
        if bytes[cursor] == b'\\' {
            cursor = (cursor + 2).min(bytes.len());
            continue;
        }
        if bytes[cursor] == b'\'' {
            return cursor + 1;
        }
        cursor += 1;
    }
    pos + 1
}

fn scan_raw_string_end(bytes: &[u8], pos: usize, hashes: usize, state: &mut ScanState) -> usize {
    let mut cursor = pos;
    while cursor < bytes.len() {
        if bytes[cursor] == b'"' && has_hashes(bytes, cursor + 1, hashes) {
            *state = ScanState::Code;
            return cursor + 1 + hashes;
        }
        cursor += 1;
    }
    bytes.len()
}

fn has_hashes(bytes: &[u8], start: usize, count: usize) -> bool {
    bytes
        .get(start..start + count)
        .is_some_and(|slice| slice.iter().all(|&byte| byte == b'#'))
}

fn scan_backtick_end(bytes: &[u8], pos: usize, state: &mut ScanState) -> usize {
    let mut cursor = pos;
    while cursor < bytes.len() {
        if bytes[cursor] == b'\\' {
            cursor = (cursor + 2).min(bytes.len());
            continue;
        }
        if bytes[cursor] == b'`' {
            *state = ScanState::Code;
            return cursor + 1;
        }
        cursor += 1;
    }
    bytes.len()
}

fn scan_triple_quote_end(bytes: &[u8], pos: usize, quote: u8, state: &mut ScanState) -> usize {
    let mut cursor = pos;
    while cursor < bytes.len() {
        if bytes[cursor] == b'\\' {
            cursor = (cursor + 2).min(bytes.len());
            continue;
        }
        if bytes.get(cursor..cursor + 3) == Some(&[quote, quote, quote]) {
            *state = ScanState::Code;
            return cursor + 3;
        }
        cursor += 1;
    }
    bytes.len()
}

fn record_directive(comment_body: &str, line: u32, found: &mut Vec<InlineSuppression>) {
    if let Some(parsed) = parse_directive(comment_body, line) {
        found.push(parsed);
    }
}

fn parse_directive(comment_body: &str, line: u32) -> Option<InlineSuppression> {
    let trimmed = comment_body.trim().trim_start_matches('*').trim();
    let (kind, remainder) = if let Some(rest) = strip_keyword(trimmed, NEXT_LINE_PREFIX) {
        (SuppressionKind::NextLine, rest)
    } else {
        let rest = strip_keyword(trimmed, FILE_PREFIX)?;
        (SuppressionKind::File, rest)
    };
    let remainder = remainder.trim();
    let target_end = remainder
        .find(char::is_whitespace)
        .unwrap_or(remainder.len());
    let target = &remainder[..target_end];
    if target.is_empty() || target == "--" {
        return None;
    }
    let after_target = remainder[target_end..].trim();
    let reason = parse_reason(after_target);
    Some(InlineSuppression {
        line,
        target_line: None,
        kind,
        target: target.to_owned(),
        reason,
    })
}

fn strip_keyword<'a>(text: &'a str, keyword: &str) -> Option<&'a str> {
    let rest = text.strip_prefix(keyword)?;
    if rest.is_empty() || rest.starts_with(char::is_whitespace) {
        Some(rest)
    } else {
        None
    }
}

fn parse_reason(after_target: &str) -> Option<String> {
    let rest = after_target.strip_prefix("--")?;
    if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let reason = rest.trim();
    (!reason.is_empty()).then(|| reason.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_all_comment_syntaxes() {
        let source = concat!(
            "// codeint-ignore-next-line else-after-return -- slash reason\n",
            "const a = 1;\n",
            "/* codeint-ignore-file erosion -- block reason */\n",
            "# codeint-ignore-next-line verbosity -- hash reason\n",
            "x = 1\n",
            "-- codeint-ignore-next-line select-star -- sql reason\n",
            "SELECT * FROM t;\n",
            "<!-- codeint-ignore-file hazards -- html reason -->\n",
        );
        let found = scan_suppressions(source);
        assert_eq!(found.len(), 5);
        assert_eq!(found[0].line, 1);
        assert_eq!(found[0].target_line, Some(2));
        assert_eq!(found[0].kind, SuppressionKind::NextLine);
        assert_eq!(found[0].target, "else-after-return");
        assert_eq!(found[0].reason.as_deref(), Some("slash reason"));
        assert_eq!(found[1].kind, SuppressionKind::File);
        assert_eq!(found[1].target, "erosion");
        assert_eq!(found[1].reason.as_deref(), Some("block reason"));
        assert_eq!(found[2].line, 4);
        assert_eq!(found[2].target_line, Some(5));
        assert_eq!(found[2].target, "verbosity");
        assert_eq!(found[3].line, 6);
        assert_eq!(found[3].target_line, Some(7));
        assert_eq!(found[3].target, "select-star");
        assert_eq!(found[4].line, 8);
        assert_eq!(found[4].kind, SuppressionKind::File);
        assert_eq!(found[4].target, "hazards");
        assert_eq!(found[4].reason.as_deref(), Some("html reason"));
    }

    #[test]
    fn skips_directives_inside_strings_and_raw_strings() {
        let source = concat!(
            "let a = \"// codeint-ignore-next-line erosion -- in string\";\n",
            "let b = r#\"\n",
            "// codeint-ignore-file verbosity -- in raw string\n",
            "\"#;\n",
            "let c: &'static str = \"ok\"; // codeint-ignore-file duplication\n",
        );
        let found = scan_suppressions(source);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].line, 5);
        assert_eq!(found[0].target, "duplication");
        assert_eq!(found[0].reason, None);
    }

    #[test]
    fn stacked_next_line_suppressions_target_the_following_code_line() {
        let source = concat!(
            "// codeint-ignore-next-line erosion -- first\n",
            "// codeint-ignore-next-line cognitive_complexity -- second\n",
            "function big() {}\n",
        );
        let found = scan_suppressions(source);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].target_line, Some(3));
        assert_eq!(found[1].target_line, Some(3));
    }
}
