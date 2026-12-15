pub(crate) fn remove_csproj_dependency(text: &str, dependency: &str) -> Option<String> {
    let span = find_package_reference_span(text, dependency)?;
    let line_start = text[..span.0].rfind('\n').map_or(0, |idx| idx + 1);
    let line_end = text[span.1..]
        .find('\n')
        .map_or(text.len(), |off| span.1 + off + 1);

    let only_ws_before = text[line_start..span.0]
        .chars()
        .all(|c| c == ' ' || c == '\t');
    let after_end = text[span.1..line_end].trim_end_matches(['\r', '\n']);
    let only_ws_after = after_end.chars().all(|c| c == ' ' || c == '\t');

    let (remove_start, remove_end) = if only_ws_before && only_ws_after {
        (line_start, line_end)
    } else {
        span
    };

    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..remove_start]);
    out.push_str(&text[remove_end..]);
    Some(out)
}

fn find_package_reference_span(text: &str, dependency: &str) -> Option<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut cursor = 0;
    while cursor < bytes.len() {
        if bytes[cursor] != b'<' {
            cursor += 1;
            continue;
        }
        if let Some(after_comment) = skip_xml_comment(text, cursor) {
            cursor = after_comment;
            continue;
        }
        if starts_with_tag_name(&text[cursor + 1..], "PackageReference") {
            let (elem_end, matched) = inspect_package_reference(text, cursor, dependency)?;
            if matched {
                return Some((cursor, elem_end));
            }
            cursor = elem_end;
            continue;
        }
        cursor += 1;
    }
    None
}

fn skip_xml_comment(text: &str, cursor: usize) -> Option<usize> {
    if !text[cursor..].starts_with("<!--") {
        return None;
    }
    match text[cursor + 4..].find("-->") {
        Some(end) => Some(cursor + 4 + end + 3),
        None => Some(text.len()),
    }
}

fn inspect_package_reference(
    text: &str,
    tag_start: usize,
    dependency: &str,
) -> Option<(usize, bool)> {
    let open_end = find_tag_end(text, tag_start + 1)?;
    let open_tag = &text[tag_start..=open_end];
    let is_self_closing = open_tag[..open_tag.len() - 1].trim_end().ends_with('/');
    let elem_end = if is_self_closing {
        open_end + 1
    } else {
        find_closing_package_reference(text, open_end + 1)?
    };
    Some((elem_end, tag_include_matches(open_tag, dependency)))
}

fn starts_with_tag_name(slice: &str, tag: &str) -> bool {
    if slice.len() < tag.len() || !slice.is_char_boundary(tag.len()) {
        return false;
    }
    if !slice[..tag.len()].eq_ignore_ascii_case(tag) {
        return false;
    }
    slice[tag.len()..]
        .chars()
        .next()
        .is_some_and(|ch| ch.is_ascii_whitespace() || ch == '/' || ch == '>')
}

fn find_tag_end(text: &str, mut cursor: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut quote: Option<u8> = None;
    while cursor < bytes.len() {
        let byte = bytes[cursor];
        match quote {
            Some(q) if byte == q => quote = None,
            Some(_) => {}
            None if byte == b'"' || byte == b'\'' => quote = Some(byte),
            None if byte == b'>' => return Some(cursor),
            None => {}
        }
        cursor += 1;
    }
    None
}

fn find_closing_package_reference(text: &str, start: usize) -> Option<usize> {
    let lower = text[start..].to_ascii_lowercase();
    let rel = lower.find("</packagereference")?;
    let close_start = start + rel;
    let close_end = text[close_start..].find('>')?;
    Some(close_start + close_end + 1)
}

fn tag_include_matches(open_tag: &str, dependency: &str) -> bool {
    let bytes = open_tag.as_bytes();
    let mut cursor = skip_tag_name(bytes);
    while cursor < bytes.len() {
        skip_ascii_ws(bytes, &mut cursor);
        if cursor >= bytes.len() || bytes[cursor] == b'>' || bytes[cursor] == b'/' {
            break;
        }
        let attr_name = read_attr_name(open_tag, &mut cursor);
        let Some(attr_val) = read_attr_value(open_tag, &mut cursor) else {
            continue;
        };
        if attr_name.eq_ignore_ascii_case("Include")
            && attr_val.trim().eq_ignore_ascii_case(dependency)
        {
            return true;
        }
    }
    false
}

fn skip_tag_name(bytes: &[u8]) -> usize {
    let mut cursor = 1;
    while cursor < bytes.len() && !bytes[cursor].is_ascii_whitespace() && bytes[cursor] != b'>' {
        cursor += 1;
    }
    cursor
}

fn skip_ascii_ws(bytes: &[u8], cursor: &mut usize) {
    let offset = bytes[*cursor..]
        .iter()
        .position(|byte| !byte.is_ascii_whitespace())
        .unwrap_or(bytes.len() - *cursor);
    *cursor += offset;
}

fn read_attr_name<'a>(open_tag: &'a str, cursor: &mut usize) -> &'a str {
    let start = *cursor;
    let rest = &open_tag.as_bytes()[start..];
    let len = rest
        .iter()
        .position(|byte| byte.is_ascii_whitespace() || matches!(byte, b'=' | b'>'))
        .unwrap_or(rest.len());
    *cursor = start + len;
    &open_tag[start..*cursor]
}

fn read_attr_value<'a>(open_tag: &'a str, cursor: &mut usize) -> Option<&'a str> {
    let bytes = open_tag.as_bytes();
    skip_ascii_ws(bytes, cursor);
    if bytes.get(*cursor) != Some(&b'=') {
        return None;
    }
    *cursor += 1;
    skip_ascii_ws(bytes, cursor);
    let &quote = bytes.get(*cursor)?;
    if quote != b'"' && quote != b'\'' {
        return None;
    }
    *cursor += 1;
    let start = *cursor;
    while *cursor < bytes.len() && bytes[*cursor] != quote {
        *cursor += 1;
    }
    let value = &open_tag[start..*cursor];
    if *cursor < bytes.len() {
        *cursor += 1;
    }
    Some(value)
}
