use codeint_model::scan::literals::{
    JsRegexState, csharp_raw_string_quotes, csharp_verbatim_string_quote, dart_raw_string_opener,
    find_doubled_delimiter, find_js_regex_end, js_regex_can_start, rust_raw_string_opener,
};

use super::ExportLanguage;

struct StripState {
    out: String,
    out_line_start: usize,
    line_start: usize,
    line_end: usize,
    js: JsRegexState,
}

impl StripState {
    fn new(bytes: &[u8]) -> Self {
        Self {
            out: String::with_capacity(bytes.len()),
            out_line_start: 0,
            line_start: 0,
            line_end: find_line_end(bytes, 0),
            js: JsRegexState::default(),
        }
    }

    fn advance_newline(&mut self, bytes: &[u8], next_line_start: usize) {
        self.out_line_start = self.out.len();
        self.line_start = next_line_start;
        self.line_end = find_line_end(bytes, next_line_start);
        self.js.begin_line();
    }

    fn blank_range(&mut self, bytes: &[u8], start: usize, end: usize) {
        self.blank_with_placeholder(bytes, start, end, None);
    }

    fn blank_literal(&mut self, bytes: &[u8], start: usize, end: usize) {
        let placeholder_pos = bytes[start..end]
            .iter()
            .rposition(|&byte| byte != b'\n')
            .map(|rel| start + rel);
        self.blank_with_placeholder(bytes, start, end, placeholder_pos);
    }

    fn blank_with_placeholder(
        &mut self,
        bytes: &[u8],
        start: usize,
        end: usize,
        placeholder_pos: Option<usize>,
    ) {
        for (offset, &byte) in bytes[start..end].iter().enumerate() {
            let abs = start + offset;
            if byte == b'\n' {
                self.out.push('\n');
                self.advance_newline(bytes, abs + 1);
            } else if placeholder_pos == Some(abs) {
                self.out.push('0');
            } else {
                self.out.push(' ');
            }
        }
    }
}

pub(super) fn strip_comments_and_strings(source: &str, language: ExportLanguage) -> String {
    let bytes = source.as_bytes();
    let mut state = StripState::new(bytes);
    let mut index = 0;
    while index < bytes.len() {
        if let Some(next) = try_skip_comment(bytes, index, language, &mut state)
            .or_else(|| try_skip_literal(source, bytes, index, language, &mut state))
        {
            index = next;
            continue;
        }
        let ch = source[index..].chars().next().unwrap_or(' ');
        if language == ExportLanguage::JsTs {
            record_js_paren(ch, &mut state);
        }
        state.out.push(ch);
        index += ch.len_utf8();
        if ch == '\n' {
            state.advance_newline(bytes, index);
        }
    }
    state.out
}

fn record_js_paren(ch: char, state: &mut StripState) {
    let line_bytes = &state.out.as_bytes()[state.out_line_start..];
    let pos_in_line = line_bytes.len();
    match ch {
        '(' => state.js.record_open_paren(line_bytes, pos_in_line),
        ')' => state.js.record_close_paren(pos_in_line),
        _ => {}
    }
}

fn find_line_end(bytes: &[u8], start: usize) -> usize {
    bytes[start..]
        .iter()
        .position(|&byte| byte == b'\n')
        .map_or(bytes.len(), |rel| start + rel)
}

fn find_block_comment_end(bytes: &[u8], start: usize) -> usize {
    let mut index = start;
    while index < bytes.len() {
        if bytes[index] == b'*' && bytes.get(index + 1) == Some(&b'/') {
            return index + 2;
        }
        index += 1;
    }
    bytes.len()
}

fn try_skip_comment(
    bytes: &[u8],
    index: usize,
    language: ExportLanguage,
    state: &mut StripState,
) -> Option<usize> {
    let byte = bytes[index];
    if language != ExportLanguage::Python && byte == b'/' {
        if bytes.get(index + 1) == Some(&b'/') {
            let end = find_line_end(bytes, index + 2);
            state.blank_range(bytes, index, end);
            return Some(end);
        }
        if bytes.get(index + 1) == Some(&b'*') {
            let end = find_block_comment_end(bytes, index + 2);
            state.blank_range(bytes, index, end);
            return Some(end);
        }
    }
    if matches!(language, ExportLanguage::Python | ExportLanguage::Php) && byte == b'#' {
        let end = find_line_end(bytes, index + 1);
        state.blank_range(bytes, index, end);
        return Some(end);
    }
    None
}

fn try_skip_literal(
    source: &str,
    bytes: &[u8],
    index: usize,
    language: ExportLanguage,
    state: &mut StripState,
) -> Option<usize> {
    match language {
        ExportLanguage::JsTs => try_skip_jsts_literal(bytes, index, state),
        ExportLanguage::Rust => try_skip_rust_literal(source, bytes, index, state),
        ExportLanguage::Python => try_skip_python_literal(bytes, index, state),
        ExportLanguage::Go => try_skip_go_literal(bytes, index, state),
        ExportLanguage::Php => try_skip_php_literal(bytes, index, state),
        ExportLanguage::Dart => try_skip_dart_literal(bytes, index, state),
        ExportLanguage::CSharp => try_skip_csharp_literal(bytes, index, state),
    }
}

fn try_skip_jsts_literal(bytes: &[u8], index: usize, state: &mut StripState) -> Option<usize> {
    match bytes[index] {
        b'/' => try_skip_jsts_regex(bytes, index, state),
        b'`' => Some(skip_delimited_multiline(bytes, index, b'`', 1, true, state)),
        quote @ (b'"' | b'\'') => try_skip_line_string(bytes, index, quote, true, true, state),
        _ => None,
    }
}

fn try_skip_jsts_regex(bytes: &[u8], index: usize, state: &mut StripState) -> Option<usize> {
    let out_line = &state.out.as_bytes()[state.out_line_start..];
    if !js_regex_can_start(out_line, out_line.len(), &state.js) {
        return None;
    }
    let source_line = &bytes[state.line_start..state.line_end];
    let pos_in_line = index - state.line_start;
    let end_in_line =
        find_js_regex_end(source_line, pos_in_line + 1, state.js.failed_states_mut())?;
    let end = state.line_start + end_in_line + 1;
    state.blank_literal(bytes, index, end);
    Some(end)
}

fn try_skip_rust_literal(
    source: &str,
    bytes: &[u8],
    index: usize,
    state: &mut StripState,
) -> Option<usize> {
    if let Some((after_opener, hashes)) = rust_raw_string_opener(bytes, index) {
        let end = find_rust_raw_string_end(bytes, after_opener, hashes);
        state.blank_literal(bytes, index, end);
        return Some(end);
    }
    match bytes[index] {
        b'\'' => try_skip_rust_char_literal(source, index, state),
        b'"' => Some(skip_delimited_multiline(bytes, index, b'"', 1, true, state)),
        _ => None,
    }
}

fn try_skip_python_literal(bytes: &[u8], index: usize, state: &mut StripState) -> Option<usize> {
    let byte = bytes[index];
    if !matches!(byte, b'"' | b'\'') {
        return None;
    }
    if is_quote_run(bytes, index, byte, 3) {
        return Some(skip_delimited_multiline(bytes, index, byte, 3, true, state));
    }
    try_skip_line_string(bytes, index, byte, true, true, state)
}

fn try_skip_go_literal(bytes: &[u8], index: usize, state: &mut StripState) -> Option<usize> {
    match bytes[index] {
        b'`' => Some(skip_delimited_multiline(
            bytes, index, b'`', 1, false, state,
        )),
        quote @ (b'"' | b'\'') => try_skip_line_string(bytes, index, quote, true, false, state),
        _ => None,
    }
}

fn try_skip_php_literal(bytes: &[u8], index: usize, state: &mut StripState) -> Option<usize> {
    let byte = bytes[index];
    matches!(byte, b'"' | b'\'' | b'`')
        .then(|| skip_delimited_multiline(bytes, index, byte, 1, true, state))
}

fn try_skip_dart_literal(bytes: &[u8], index: usize, state: &mut StripState) -> Option<usize> {
    if let Some((quote, delim_len)) = dart_raw_string_opener(bytes, index) {
        let end = if delim_len == 3 {
            find_delimited_multiline_end(bytes, index + 4, quote, 3, false)
        } else {
            find_line_string_end(bytes, index + 1, quote, false, false)? + 1
        };
        state.blank_literal(bytes, index, end);
        return Some(end);
    }
    let byte = bytes[index];
    if !matches!(byte, b'"' | b'\'') {
        return None;
    }
    if is_quote_run(bytes, index, byte, 3) {
        return Some(skip_delimited_multiline(bytes, index, byte, 3, true, state));
    }
    try_skip_line_string(bytes, index, byte, true, false, state)
}

fn try_skip_csharp_literal(bytes: &[u8], index: usize, state: &mut StripState) -> Option<usize> {
    if let Some(quote_pos) = csharp_verbatim_string_quote(bytes, index) {
        let end =
            find_doubled_delimiter(bytes, quote_pos + 1, b'"').map_or(bytes.len(), |pos| pos + 1);
        state.blank_literal(bytes, index, end);
        return Some(end);
    }
    if let Some(count) = csharp_raw_string_quotes(bytes, index) {
        let end = find_csharp_raw_string_end(bytes, index + count, count);
        state.blank_literal(bytes, index, end);
        return Some(end);
    }
    match bytes[index] {
        quote @ (b'"' | b'\'') => try_skip_line_string(bytes, index, quote, true, false, state),
        _ => None,
    }
}

fn is_quote_run(bytes: &[u8], index: usize, quote: u8, len: usize) -> bool {
    bytes
        .get(index..index + len)
        .is_some_and(|slice| slice.iter().all(|&byte| byte == quote))
}

fn find_delimited_multiline_end(
    bytes: &[u8],
    start: usize,
    quote: u8,
    delimiter_len: usize,
    escape: bool,
) -> usize {
    let mut index = start;
    while index < bytes.len() {
        if escape && bytes[index] == b'\\' && index + 1 < bytes.len() {
            index += 2;
            continue;
        }
        if is_quote_run(bytes, index, quote, delimiter_len) {
            return index + delimiter_len;
        }
        index += 1;
    }
    bytes.len()
}

fn skip_delimited_multiline(
    bytes: &[u8],
    start: usize,
    quote: u8,
    delimiter_len: usize,
    escape: bool,
    state: &mut StripState,
) -> usize {
    let end =
        find_delimited_multiline_end(bytes, start + delimiter_len, quote, delimiter_len, escape);
    state.blank_literal(bytes, start, end);
    end
}

fn find_line_string_end(
    bytes: &[u8],
    start: usize,
    quote: u8,
    escape: bool,
    allow_line_continuation: bool,
) -> Option<usize> {
    let mut index = start + 1;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'\n' {
            return None;
        }
        if escape && byte == b'\\' && index + 1 < bytes.len() {
            index = advance_line_escape(bytes, index, allow_line_continuation)?;
            continue;
        }
        if byte == quote {
            return Some(index);
        }
        index += 1;
    }
    None
}

fn advance_line_escape(bytes: &[u8], index: usize, allow_line_continuation: bool) -> Option<usize> {
    let next = bytes[index + 1];
    if next == b'\n' {
        return allow_line_continuation.then_some(index + 2);
    }
    if next == b'\r' && bytes.get(index + 2) == Some(&b'\n') {
        return allow_line_continuation.then_some(index + 3);
    }
    Some(index + 2)
}

fn try_skip_line_string(
    bytes: &[u8],
    start: usize,
    quote: u8,
    escape: bool,
    allow_line_continuation: bool,
    state: &mut StripState,
) -> Option<usize> {
    let end = find_line_string_end(bytes, start, quote, escape, allow_line_continuation)?;
    state.blank_literal(bytes, start, end + 1);
    Some(end + 1)
}

fn find_rust_raw_string_end(bytes: &[u8], start: usize, hashes: usize) -> usize {
    let mut cursor = start;
    while cursor < bytes.len() {
        if bytes[cursor] == b'"'
            && bytes
                .get(cursor + 1..cursor + 1 + hashes)
                .is_some_and(|slice| slice.iter().all(|&byte| byte == b'#'))
        {
            return cursor + 1 + hashes;
        }
        cursor += 1;
    }
    bytes.len()
}

fn find_csharp_raw_string_end(bytes: &[u8], start: usize, count: usize) -> usize {
    let mut cursor = start;
    while cursor < bytes.len() {
        if bytes[cursor] == b'"' {
            let run = bytes[cursor..]
                .iter()
                .take_while(|&&byte| byte == b'"')
                .count();
            cursor += run;
            if run >= count {
                return cursor;
            }
            continue;
        }
        cursor += 1;
    }
    bytes.len()
}

fn skip_escaped_rust_char(source: &str, start: usize, state: &mut StripState) -> Option<usize> {
    let bytes = source.as_bytes();
    let escaped = source[start + 2..].chars().next()?;
    if escaped == '\n' {
        return None;
    }
    let after_escape = start + 2 + escaped.len_utf8();
    let limit = bytes.len().min(start + 13);
    let tail = &bytes[after_escape..limit];
    let nl = tail.iter().position(|&b| b == b'\n').unwrap_or(tail.len());
    let close = tail[..nl].iter().position(|&b| b == b'\'')?;
    let end = after_escape + close + 1;
    state.blank_literal(bytes, start, end);
    Some(end)
}

fn try_skip_rust_char_literal(source: &str, start: usize, state: &mut StripState) -> Option<usize> {
    let bytes = source.as_bytes();
    let first = *bytes.get(start + 1)?;
    if first == b'\\' {
        return skip_escaped_rust_char(source, start, state);
    }
    let ch = source[start + 1..].chars().next()?;
    if ch == '\n' || ch == '\'' {
        return None;
    }
    let close = start + 1 + ch.len_utf8();
    if bytes.get(close) != Some(&b'\'') {
        return None;
    }
    state.blank_literal(bytes, start, close + 1);
    Some(close + 1)
}
