use std::collections::BTreeSet;

use codeint_model::HazardLine;

pub(super) fn evaluate_sfc_markup(path: &str, text: &str) -> Vec<HazardLine> {
    let mut lines = BTreeSet::new();
    if path.ends_with(".vue") {
        scan_sfc(text, &mut lines, match_vue_v_html);
    } else if path.ends_with(".svelte") {
        scan_sfc(text, &mut lines, match_svelte_at_html);
    }
    lines
        .into_iter()
        .map(|line| HazardLine {
            line,
            rule: "dangerous-html".to_owned(),
        })
        .collect()
}

fn scan_sfc(
    text: &str,
    out: &mut BTreeSet<u32>,
    match_sink: fn(&str, usize) -> Option<(&str, usize)>,
) {
    let mut pos = 0usize;
    let mut line = 1u32;
    while pos < text.len() {
        let rest = &text[pos..];
        if let Some(skip) = skip_comment_or_raw_block(rest) {
            advance_pos(text, &mut pos, &mut line, skip);
            continue;
        }
        if let Some((expr, consumed)) = match_sink(text, pos) {
            if !is_safe_html_expr(expr) {
                out.insert(line);
            }
            advance_pos(text, &mut pos, &mut line, consumed);
            continue;
        }
        let ch_len = rest.chars().next().map_or(1, char::len_utf8);
        advance_pos(text, &mut pos, &mut line, ch_len);
    }
}

fn skip_comment_or_raw_block(rest: &str) -> Option<usize> {
    if let Some(after_open) = rest.strip_prefix("<!--") {
        return Some(after_open.find("-->").map_or(rest.len(), |idx| 4 + idx + 3));
    }
    if starts_with_ci_tag(rest, "script") {
        return Some(skip_raw_block_len(rest, "script"));
    }
    if starts_with_ci_tag(rest, "style") {
        return Some(skip_raw_block_len(rest, "style"));
    }
    None
}

fn match_vue_v_html(text: &str, pos: usize) -> Option<(&str, usize)> {
    if !starts_with_v_html_attr(text, pos) {
        return None;
    }
    let (expr, consumed) = parse_html_attr_value(&text[pos + 6..])?;
    Some((expr, 6 + consumed))
}

fn match_svelte_at_html(text: &str, pos: usize) -> Option<(&str, usize)> {
    let rest = &text[pos..];
    let after_prefix = rest.strip_prefix("{@html")?;
    if !after_prefix
        .as_bytes()
        .first()
        .is_some_and(u8::is_ascii_whitespace)
    {
        return None;
    }
    let (expr, consumed) = parse_svelte_braced_expr(after_prefix)?;
    Some((expr, 6 + consumed))
}

fn starts_with_v_html_attr(text: &str, pos: usize) -> bool {
    if !text[pos..].starts_with("v-html") {
        return false;
    }
    let boundary_before = pos == 0
        || text.as_bytes()[pos - 1].is_ascii_whitespace()
        || text.as_bytes()[pos - 1] == b'<';
    let after = text.as_bytes().get(pos + 6).copied();
    boundary_before && matches!(after, Some(b'=' | b' ' | b'\t' | b'\r' | b'\n'))
}

fn skip_ascii_ws(bytes: &[u8], idx: usize) -> usize {
    let mut cursor = idx;
    while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
        cursor += 1;
    }
    cursor
}

fn parse_html_attr_value(rest: &str) -> Option<(&str, usize)> {
    let bytes = rest.as_bytes();
    let eq_idx = skip_ascii_ws(bytes, 0);
    if bytes.get(eq_idx) != Some(&b'=') {
        return None;
    }
    let quote_idx = skip_ascii_ws(bytes, eq_idx + 1);
    let quote = *bytes.get(quote_idx)?;
    if !matches!(quote, b'"' | b'\'') {
        return None;
    }
    let start = quote_idx + 1;
    let rel_end = rest[start..].find(quote as char);
    let end = rel_end.map_or(bytes.len(), |offset| start + offset);
    let consumed = if end < bytes.len() { end + 1 } else { end };
    Some((&rest[start..end], consumed))
}

fn parse_svelte_braced_expr(rest: &str) -> Option<(&str, usize)> {
    let mut depth = 1usize;
    let mut quote: Option<u8> = None;
    let mut escaped = false;
    for (idx, &byte) in rest.as_bytes().iter().enumerate() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == q {
                quote = None;
            }
            continue;
        }
        match byte {
            b'\'' | b'"' | b'`' => quote = Some(byte),
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((&rest[..idx], idx + 1));
                }
            }
            _ => {}
        }
    }
    None
}

fn is_safe_html_expr(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() || is_quoted_literal(trimmed) {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    lower.starts_with("dompurify.sanitize(")
        || lower.starts_with("purify.sanitize(")
        || lower.starts_with("sanitizehtml(")
        || lower.starts_with("sanitize(")
        || lower.starts_with("xss(")
}

fn is_quoted_literal(trimmed: &str) -> bool {
    if trimmed.len() < 2 {
        return false;
    }
    let bytes = trimmed.as_bytes();
    let first = bytes[0];
    let last = bytes[bytes.len() - 1];
    if first == last && matches!(first, b'\'' | b'"') {
        return !trimmed[1..trimmed.len() - 1].contains(first as char);
    }
    first == b'`' && last == b'`' && !trimmed.contains("${")
}

fn starts_with_ci_tag(rest: &str, tag: &str) -> bool {
    let bytes = rest.as_bytes();
    let tag_bytes = tag.as_bytes();
    bytes.len() > tag_bytes.len() + 1
        && bytes[0] == b'<'
        && bytes[1..1 + tag_bytes.len()].eq_ignore_ascii_case(tag_bytes)
        && matches!(
            bytes[1 + tag_bytes.len()],
            b'>' | b'/' | b' ' | b'\t' | b'\r' | b'\n'
        )
}

fn skip_raw_block_len(rest: &str, tag: &str) -> usize {
    let close = format!("</{tag}");
    let lower = rest.to_ascii_lowercase();
    let Some(close_pos) = lower.find(&close) else {
        return rest.len();
    };
    rest[close_pos..]
        .find('>')
        .map_or(rest.len(), |end| close_pos + end + 1)
}

fn advance_pos(text: &str, pos: &mut usize, line: &mut u32, delta: usize) {
    let end = (*pos + delta).min(text.len());
    *line += text.as_bytes()[*pos..end]
        .iter()
        .filter(|&&b| b == b'\n')
        .count() as u32;
    *pos = end;
}
