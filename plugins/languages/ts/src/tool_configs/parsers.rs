use codeint_model::is_valid_external_package_name;
use serde_json::Value;

const REJECTED_SPECIFIER_PREFIXES: [&str; 10] = [
    ".", "/", "#", "http:", "https:", "data:", "file:", "node:", "bun:", "virtual:",
];

pub(super) fn normalize_package_specifier(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || REJECTED_SPECIFIER_PREFIXES
            .iter()
            .any(|prefix| trimmed.starts_with(prefix))
    {
        return None;
    }
    let candidate = extract_package_name(trimmed)?;
    is_valid_external_package_name(&candidate).then_some(candidate)
}

fn extract_package_name(trimmed: &str) -> Option<String> {
    if let Some(rest) = trimmed.strip_prefix('@') {
        let mut parts = rest.split('/');
        let scope = parts.next()?;
        let name = parts.next()?;
        return Some(format!("@{scope}/{name}"));
    }
    trimmed.split('/').next().map(str::to_owned)
}

pub(super) fn parse_jsonc(text: &str) -> Option<Value> {
    serde_json::from_str::<Value>(text)
        .ok()
        .or_else(|| serde_json::from_str::<Value>(&strip_jsonc(text)).ok())
}

pub(super) fn parse_yaml_or_jsonc(text: &str) -> Option<Value> {
    parse_jsonc(text).or_else(|| serde_saphyr::from_str::<Value>(text).ok())
}

fn strip_jsonc(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let end = advance_quoted(bytes, i, b'"');
            out.push_str(&text[i..end]);
            i = end;
            continue;
        }
        if let Some(after) = skip_js_comment(bytes, i) {
            i = after;
            continue;
        }
        if bytes[i] == b',' && next_non_ws_or_comment_is_closer(bytes, i + 1) {
            i += 1;
            continue;
        }
        let ch = text[i..].chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn next_non_ws_or_comment_is_closer(bytes: &[u8], mut i: usize) -> bool {
    while i < bytes.len() {
        if bytes[i].is_ascii_whitespace() {
            i += 1;
        } else if let Some(after) = skip_js_comment(bytes, i) {
            i = after;
        } else {
            return matches!(bytes[i], b'}' | b']');
        }
    }
    false
}

pub(crate) fn advance_quoted(bytes: &[u8], start: usize, quote: u8) -> usize {
    let mut i = start + 1;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            i += 2;
            continue;
        }
        if bytes[i] == quote {
            return i + 1;
        }
        i += 1;
    }
    bytes.len()
}

fn skip_js_comment(bytes: &[u8], i: usize) -> Option<usize> {
    if bytes.get(i) != Some(&b'/') {
        return None;
    }
    match bytes.get(i + 1) {
        Some(b'/') => Some(
            bytes[i + 2..]
                .iter()
                .position(|&b| b == b'\n')
                .map_or(bytes.len(), |off| i + 2 + off),
        ),
        Some(b'*') => Some(skip_block_comment_end(bytes, i + 2)),
        _ => None,
    }
}

fn skip_block_comment_end(bytes: &[u8], start: usize) -> usize {
    bytes[start..]
        .windows(2)
        .position(|pair| pair == b"*/")
        .map_or(bytes.len(), |off| start + off + 2)
}

pub(super) fn extract_css_specifiers(text: &str) -> Vec<String> {
    let cleaned = strip_css_comments(text);
    let mut out = Vec::new();
    let bytes = cleaned.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            i = advance_quoted(bytes, i, bytes[i]);
            continue;
        }
        if bytes[i] == b'@'
            && let Some(after) = match_css_at_rule(&cleaned[i..])
        {
            if let Some(spec) = extract_css_target(&cleaned[i + after..]) {
                out.push(spec);
            }
            i += after;
            continue;
        }
        i += 1;
    }
    out
}

fn strip_css_comments(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut chunk_start = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            i = advance_quoted(bytes, i, bytes[i]);
            continue;
        }
        if bytes[i..].starts_with(b"/*") {
            out.push_str(&text[chunk_start..i]);
            out.push(' ');
            i = skip_block_comment_end(bytes, i + 2);
            chunk_start = i;
            continue;
        }
        i += 1;
    }
    out.push_str(&text[chunk_start..]);
    out
}

fn match_css_at_rule(slice: &str) -> Option<usize> {
    let bytes = slice.as_bytes();
    for keyword in ["@import", "@plugin", "@config"] {
        if bytes.len() > keyword.len()
            && bytes[..keyword.len()].eq_ignore_ascii_case(keyword.as_bytes())
            && bytes[keyword.len()].is_ascii_whitespace()
        {
            return Some(keyword.len());
        }
    }
    None
}

fn extract_css_target(rest: &str) -> Option<String> {
    let trimmed = rest.trim_start();
    let target = strip_ascii_prefix_ci(trimmed, "url(")
        .map(str::trim_start)
        .unwrap_or(trimmed);
    let quote = target.as_bytes().first().copied()?;
    if quote != b'"' && quote != b'\'' {
        let end = target.find(|c: char| c == ')' || c == ';' || c.is_whitespace())?;
        return Some(target[..end].to_owned());
    }
    read_js_string(target, 0).map(|(value, _)| value)
}

fn strip_ascii_prefix_ci<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    text.as_bytes()
        .get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix.as_bytes()))
        .then(|| &text[prefix.len()..])
}

pub(super) fn extract_js_strings_and_plugin_keys(text: &str) -> (Vec<String>, Vec<String>) {
    let mut strings = Vec::new();
    let mut plugin_keys = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if let Some(after) = skip_js_comment(bytes, i) {
            i = after;
            continue;
        }
        if let Some((literal, next)) = try_read_quoted(text, bytes, i) {
            strings.push(literal);
            i = next;
            continue;
        }
        if let Some(brace_start) = match_plugins_object_start(bytes, i) {
            collect_object_ident_keys(text, brace_start, &mut plugin_keys);
        }
        i += 1;
    }
    (strings, plugin_keys)
}

fn try_read_quoted(text: &str, bytes: &[u8], i: usize) -> Option<(String, usize)> {
    matches!(bytes.get(i), Some(b'"' | b'\'')).then(|| read_js_string(text, i))?
}

fn match_plugins_object_start(bytes: &[u8], i: usize) -> Option<usize> {
    if !bytes[i..].starts_with(b"plugins") || !is_ident_boundary(bytes, i, 7) {
        return None;
    }
    find_plugins_object_start(bytes, i + 7)
}

fn is_ident_boundary(bytes: &[u8], start: usize, len: usize) -> bool {
    let before_ok = start == 0 || !is_ident_byte(bytes[start - 1]);
    let after_ok = start + len >= bytes.len() || !is_ident_byte(bytes[start + len]);
    before_ok && after_ok
}

fn is_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$'
}

fn read_js_string(text: &str, start: usize) -> Option<(String, usize)> {
    let bytes = text.as_bytes();
    let quote = bytes[start];
    let mut i = start + 1;
    let mut has_escape = false;
    while i < bytes.len() {
        let ch = bytes[i];
        if ch == b'\\' && i + 1 < bytes.len() {
            has_escape = true;
            i += 2;
            continue;
        }
        if ch == quote {
            let raw = &text[start + 1..i];
            let value = if has_escape {
                unescape_simple(raw)
            } else {
                raw.to_owned()
            };
            return Some((value, i + 1));
        }
        if ch == b'\n' {
            return None;
        }
        i += 1;
    }
    None
}

fn unescape_simple(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\'
            && let Some(next) = chars.next()
        {
            out.push(next);
            continue;
        }
        out.push(ch);
    }
    out
}

fn find_plugins_object_start(bytes: &[u8], mut i: usize) -> Option<usize> {
    i = skip_ws(bytes, i);
    if bytes.get(i) != Some(&b':') {
        return None;
    }
    i = skip_ws(bytes, i + 1);
    (bytes.get(i) == Some(&b'{')).then_some(i + 1)
}

fn skip_ws(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    i
}

fn collect_object_ident_keys(text: &str, start: usize, out: &mut Vec<String>) {
    let bytes = text.as_bytes();
    let mut i = start;
    let mut depth = 1usize;
    while i < bytes.len() && depth > 0 {
        if let Some((_, next)) = try_read_quoted(text, bytes, i) {
            i = next;
            continue;
        }
        if let Some(next_depth) = update_brace_depth(bytes[i], depth) {
            depth = next_depth;
            i += 1;
            continue;
        }
        if depth == 1
            && let Some((key, next)) = read_ident_property_key(text, bytes, i)
        {
            out.push(key);
            i = next;
            continue;
        }
        i += 1;
    }
}

fn update_brace_depth(byte: u8, depth: usize) -> Option<usize> {
    match byte {
        b'{' => Some(depth + 1),
        b'}' => Some(depth - 1),
        _ => None,
    }
}

fn read_ident_property_key(text: &str, bytes: &[u8], start: usize) -> Option<(String, usize)> {
    let ch = bytes[start];
    if !(ch.is_ascii_alphabetic() || ch == b'_' || ch == b'$') {
        return None;
    }
    let mut end = start + 1;
    while end < bytes.len() && is_ident_byte(bytes[end]) {
        end += 1;
    }
    let after_ws = skip_ws(bytes, end);
    (bytes.get(after_ws) == Some(&b':')).then(|| (text[start..end].to_owned(), after_ws + 1))
}
