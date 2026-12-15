#[derive(Debug, Clone)]
struct JsonProperty {
    key: String,
    key_start: usize,
    value_start: usize,
    value_end: usize,
    comma_pos: Option<usize>,
}

#[derive(Debug, Clone)]
struct JsonObjectSpan {
    open_brace: usize,
    close_brace: usize,
    properties: Vec<JsonProperty>,
}

pub(crate) fn remove_json_dependency(
    text: &str,
    section: &str,
    dependency: &str,
    case_insensitive: bool,
) -> Option<String> {
    let (section_obj, target_idx) =
        find_section_dependency(text, section, dependency, case_insensitive)?;
    let updated = remove_property_from_object(text, &section_obj, target_idx);
    validate_json_like(text, &updated).then_some(updated)
}

pub(crate) fn move_json_dependency(
    text: &str,
    from_section: &str,
    to_section: &str,
    dependency: &str,
    case_insensitive: bool,
) -> Option<String> {
    let (from_obj, target_idx) =
        find_section_dependency(text, from_section, dependency, case_insensitive)?;
    let prop = &from_obj.properties[target_idx];
    let raw_entry = text[prop.key_start..prop.value_end].to_owned();
    let without_source = remove_property_from_object(text, &from_obj, target_idx);

    let updated_root = parse_root_object(&without_source)?;
    let result = if let Some(to_prop) = find_property(&updated_root.properties, to_section, false) {
        let to_obj = parse_object_at(&without_source, to_prop.value_start)?;
        if to_obj
            .properties
            .iter()
            .any(|existing| keys_match(&existing.key, dependency, case_insensitive))
        {
            without_source
        } else {
            insert_property_into_object(&without_source, &to_obj, &raw_entry)
        }
    } else {
        insert_new_section_into_root(&without_source, &updated_root, to_section, &raw_entry)
    };

    validate_json_like(text, &result).then_some(result)
}

fn find_section_dependency(
    text: &str,
    section: &str,
    dependency: &str,
    case_insensitive: bool,
) -> Option<(JsonObjectSpan, usize)> {
    let root = parse_root_object(text)?;
    let section_prop = find_property(&root.properties, section, false)?;
    let section_obj = parse_object_at(text, section_prop.value_start)?;
    let target_idx = section_obj
        .properties
        .iter()
        .position(|prop| keys_match(&prop.key, dependency, case_insensitive))?;
    Some((section_obj, target_idx))
}

fn keys_match(candidate: &str, target: &str, case_insensitive: bool) -> bool {
    let trimmed = candidate.trim();
    if case_insensitive {
        trimmed.eq_ignore_ascii_case(target)
    } else {
        trimmed == target
    }
}

fn find_property<'a>(
    properties: &'a [JsonProperty],
    name: &str,
    case_insensitive: bool,
) -> Option<&'a JsonProperty> {
    properties
        .iter()
        .find(|prop| keys_match(&prop.key, name, case_insensitive))
}

fn remove_property_from_object(text: &str, obj: &JsonObjectSpan, idx: usize) -> String {
    let prop = &obj.properties[idx];
    let is_last = idx + 1 == obj.properties.len();
    let entry_end = prop.comma_pos.map_or(prop.value_end, |pos| pos + 1);

    let line_start = line_start_of(text, prop.key_start);
    let line_end = line_end_with_newline(text, entry_end);
    let own_lines = text[line_start..prop.key_start]
        .chars()
        .all(|c| c == ' ' || c == '\t')
        && text[entry_end..line_end_without_newline(text, entry_end)]
            .trim()
            .is_empty();

    let mut out = if own_lines {
        let mut s = String::with_capacity(text.len());
        s.push_str(&text[..line_start]);
        s.push_str(&text[line_end..]);
        s
    } else {
        let mut remove_start = prop.key_start;
        if is_last
            && idx > 0
            && let Some(prev_comma) = obj.properties[idx - 1].comma_pos
        {
            remove_start = prev_comma;
        }
        let mut s = String::with_capacity(text.len());
        s.push_str(&text[..remove_start]);
        s.push_str(&text[entry_end..]);
        return s;
    };

    if is_last
        && idx > 0
        && let Some(prev_comma) = obj.properties[idx - 1].comma_pos
    {
        out.remove(prev_comma);
    }
    out
}

fn insert_property_into_object(text: &str, obj: &JsonObjectSpan, raw_entry: &str) -> String {
    let is_multiline = text[obj.open_brace..obj.close_brace].contains('\n');
    if !is_multiline {
        return insert_property_compact(text, obj, raw_entry);
    }
    let newline = detect_newline(text);
    if let Some(last) = obj.properties.last() {
        let entry_indent = line_indent_at(text, last.key_start);
        let anchor = last.comma_pos.unwrap_or(last.value_end);
        let insert_line_end = line_end_with_newline(text, anchor);
        if insert_line_end > obj.close_brace {
            return insert_property_compact(text, obj, raw_entry);
        }
        let mut out = String::with_capacity(text.len() + raw_entry.len() + 16);
        if last.comma_pos.is_some() {
            out.push_str(&text[..insert_line_end]);
            if !out.ends_with('\n') {
                out.push_str(newline);
            }
            out.push_str(entry_indent);
            out.push_str(raw_entry);
            out.push_str(newline);
            out.push_str(&text[insert_line_end..]);
        } else {
            out.push_str(&text[..last.value_end]);
            out.push(',');
            let tail = &text[last.value_end..insert_line_end];
            out.push_str(tail);
            if !out.ends_with('\n') {
                out.push_str(newline);
            }
            out.push_str(entry_indent);
            out.push_str(raw_entry);
            out.push_str(newline);
            out.push_str(&text[insert_line_end..]);
        }
        return out;
    }

    let unit = detect_indent_unit(text);
    let parent_indent = line_indent_at(text, obj.open_brace);
    let entry_indent = format!("{parent_indent}{unit}");
    let mut out = String::with_capacity(text.len() + raw_entry.len() + 32);
    out.push_str(&text[..obj.open_brace + 1]);
    out.push_str(newline);
    out.push_str(&entry_indent);
    out.push_str(raw_entry);
    out.push_str(newline);
    out.push_str(parent_indent);
    out.push_str(&text[obj.close_brace..]);
    out
}

fn insert_property_compact(text: &str, obj: &JsonObjectSpan, raw_entry: &str) -> String {
    let mut out = String::with_capacity(text.len() + raw_entry.len() + 2);
    if let Some(last) = obj.properties.last() {
        if let Some(comma_pos) = last.comma_pos {
            out.push_str(&text[..comma_pos + 1]);
            out.push_str(raw_entry);
            out.push_str(&text[comma_pos + 1..]);
        } else {
            out.push_str(&text[..last.value_end]);
            out.push(',');
            out.push_str(raw_entry);
            out.push_str(&text[last.value_end..]);
        }
    } else {
        out.push_str(&text[..obj.open_brace + 1]);
        out.push_str(raw_entry);
        out.push_str(&text[obj.close_brace..]);
    }
    out
}

fn insert_new_section_into_root(
    text: &str,
    root: &JsonObjectSpan,
    section: &str,
    raw_entry: &str,
) -> String {
    let is_multiline = text[root.open_brace..root.close_brace].contains('\n');
    if !is_multiline {
        let section_block = format!("\"{section}\":{{{raw_entry}}}");
        return insert_property_into_object(text, root, &section_block);
    }
    let newline = detect_newline(text);
    let unit = detect_indent_unit(text);
    let prop_indent = root
        .properties
        .first()
        .map(|prop| line_indent_at(text, prop.key_start).to_owned())
        .unwrap_or_else(|| unit.clone());
    let entry_indent = format!("{prop_indent}{unit}");
    let section_block =
        format!("\"{section}\": {{{newline}{entry_indent}{raw_entry}{newline}{prop_indent}}}");
    insert_property_into_object(text, root, &section_block)
}

fn detect_newline(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

fn detect_indent_unit(text: &str) -> String {
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with('"') {
            let indent = &line[..line.len() - trimmed.len()];
            if !indent.is_empty() {
                return indent.to_owned();
            }
        }
    }
    "  ".to_owned()
}

fn line_start_of(text: &str, pos: usize) -> usize {
    text[..pos].rfind('\n').map_or(0, |idx| idx + 1)
}

fn line_end_without_newline(text: &str, pos: usize) -> usize {
    let rel = text[pos..].find('\n').map_or(text.len(), |off| pos + off);
    if rel > pos && text.as_bytes()[rel - 1] == b'\r' {
        rel - 1
    } else {
        rel
    }
}

fn line_end_with_newline(text: &str, pos: usize) -> usize {
    text[pos..]
        .find('\n')
        .map_or(text.len(), |off| pos + off + 1)
}

fn line_indent_at(text: &str, pos: usize) -> &str {
    let start = line_start_of(text, pos);
    let slice = &text[start..pos];
    let end = slice
        .find(|ch: char| ch != ' ' && ch != '\t')
        .unwrap_or(slice.len());
    &slice[..end]
}

fn validate_json_like(original: &str, updated: &str) -> bool {
    if serde_json::from_str::<serde_json::Value>(original).is_ok() {
        serde_json::from_str::<serde_json::Value>(updated).is_ok()
    } else {
        true
    }
}

fn parse_root_object(text: &str) -> Option<JsonObjectSpan> {
    let mut cursor = skip_ws_and_comments(text, 0);
    if text.as_bytes().get(cursor) == Some(&0xEF) && text[cursor..].starts_with('\u{feff}') {
        cursor += '\u{feff}'.len_utf8();
        cursor = skip_ws_and_comments(text, cursor);
    }
    parse_object_at(text, cursor)
}

fn parse_object_at(text: &str, open_brace: usize) -> Option<JsonObjectSpan> {
    let bytes = text.as_bytes();
    if bytes.get(open_brace) != Some(&b'{') {
        return None;
    }
    let mut cursor = skip_ws_and_comments(text, open_brace + 1);
    let mut properties = Vec::new();
    while let Some(&byte) = bytes.get(cursor) {
        if byte == b'}' {
            return Some(JsonObjectSpan {
                open_brace,
                close_brace: cursor,
                properties,
            });
        }
        let (property, next_cursor) = parse_json_property(text, cursor)?;
        properties.push(property);
        cursor = next_cursor;
    }
    None
}

fn parse_json_property(text: &str, key_start: usize) -> Option<(JsonProperty, usize)> {
    let bytes = text.as_bytes();
    let (key, after_key) = parse_json_string(text, key_start)?;
    let colon_pos = skip_ws_and_comments(text, after_key);
    if bytes.get(colon_pos) != Some(&b':') {
        return None;
    }
    let value_start = skip_ws_and_comments(text, colon_pos + 1);
    let value_end = skip_json_value(text, value_start)?;
    let mut cursor = skip_ws_and_comments(text, value_end);
    let comma_pos = if bytes.get(cursor) == Some(&b',') {
        let pos = cursor;
        cursor = skip_ws_and_comments(text, cursor + 1);
        Some(pos)
    } else {
        None
    };
    Some((
        JsonProperty {
            key,
            key_start,
            value_start,
            value_end,
            comma_pos,
        },
        cursor,
    ))
}

fn skip_ws_and_comments(text: &str, mut cursor: usize) -> usize {
    let bytes = text.as_bytes();
    while cursor < bytes.len() {
        if bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        } else if let Some(next) = skip_json_comment(text, cursor) {
            cursor = next;
        } else {
            break;
        }
    }
    cursor
}

fn skip_json_comment(text: &str, cursor: usize) -> Option<usize> {
    let rest = &text[cursor..];
    if let Some(after) = rest.strip_prefix("//") {
        let len = after.find('\n').unwrap_or(after.len());
        return Some(cursor + 2 + len);
    }
    if let Some(after) = rest.strip_prefix("/*") {
        let end = after.find("*/").map_or(after.len(), |pos| pos + 2);
        return Some(cursor + 2 + end);
    }
    None
}

fn parse_json_string(text: &str, start: usize) -> Option<(String, usize)> {
    let bytes = text.as_bytes();
    if bytes.get(start) != Some(&b'"') {
        return None;
    }
    let mut cursor = start + 1;
    let mut escaped = false;
    while cursor < bytes.len() {
        let byte = bytes[cursor];
        if escaped {
            escaped = false;
        } else if byte == b'\\' {
            escaped = true;
        } else if byte == b'"' {
            let raw = &text[start..=cursor];
            let decoded: String = serde_json::from_str(raw).ok()?;
            return Some((decoded, cursor + 1));
        }
        cursor += 1;
    }
    None
}

fn skip_json_value(text: &str, start: usize) -> Option<usize> {
    match *text.as_bytes().get(start)? {
        b'"' => parse_json_string(text, start).map(|(_, end)| end),
        b'{' => skip_json_object(text, start),
        b'[' => skip_json_array(text, start),
        _ => skip_json_primitive(text, start),
    }
}

fn skip_json_object(text: &str, start: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut cursor = skip_ws_and_comments(text, start + 1);
    while cursor < bytes.len() {
        if bytes[cursor] == b'}' {
            return Some(cursor + 1);
        }
        let (_, after_key) = parse_json_string(text, cursor)?;
        cursor = skip_ws_and_comments(text, after_key);
        if bytes.get(cursor) != Some(&b':') {
            return None;
        }
        cursor = skip_ws_and_comments(text, cursor + 1);
        cursor = skip_json_value(text, cursor)?;
        cursor = advance_past_optional_comma(text, cursor);
    }
    None
}

fn skip_json_array(text: &str, start: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut cursor = skip_ws_and_comments(text, start + 1);
    while cursor < bytes.len() {
        if bytes[cursor] == b']' {
            return Some(cursor + 1);
        }
        cursor = skip_json_value(text, cursor)?;
        cursor = advance_past_optional_comma(text, cursor);
    }
    None
}

fn advance_past_optional_comma(text: &str, pos: usize) -> usize {
    let cursor = skip_ws_and_comments(text, pos);
    if text.as_bytes().get(cursor) == Some(&b',') {
        skip_ws_and_comments(text, cursor + 1)
    } else {
        cursor
    }
}

fn skip_json_primitive(text: &str, start: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut cursor = start;
    while cursor < bytes.len() {
        match bytes[cursor] {
            b',' | b'}' | b']' | b' ' | b'\t' | b'\r' | b'\n' => break,
            b'/' if matches!(bytes.get(cursor + 1), Some(b'/' | b'*')) => break,
            _ => cursor += 1,
        }
    }
    (cursor > start).then_some(cursor)
}
