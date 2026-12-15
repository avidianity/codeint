struct YamlSection {
    header_line: usize,
    inline_empty_map: bool,
    entries: Vec<YamlEntry>,
}

struct YamlEntry {
    name: String,
    start_line: usize,
    end_line: usize,
    indent: usize,
}

pub(crate) fn remove_pubspec_dependency(
    text: &str,
    section: &str,
    dependency: &str,
) -> Option<String> {
    let lines = split_lines_with_endings(text);
    let (_, entry) = locate_entry(&lines, section, dependency)?;
    Some(omit_line_range(
        &lines,
        entry.start_line,
        entry.end_line,
        text.len(),
    ))
}

pub(crate) fn move_pubspec_dependency(
    text: &str,
    from_section: &str,
    to_section: &str,
    dependency: &str,
) -> Option<String> {
    let lines = split_lines_with_endings(text);
    let (target, entry) = locate_entry(&lines, from_section, dependency)?;
    let newline = detect_newline(text);
    let extracted = extract_entry_block(&lines, &entry, newline);
    let without_source = omit_line_range(&lines, entry.start_line, entry.end_line, text.len());
    let updated_lines = split_lines_with_endings(&without_source);

    if let Some(to) = find_section(&updated_lines, to_section) {
        if to.entries.iter().any(|e| e.name == target) {
            return Some(without_source);
        }
        return Some(insert_into_existing_section(
            &updated_lines,
            &to,
            to_section,
            &extracted,
            entry.indent,
            newline,
        ));
    }

    let from_again = find_section(&updated_lines, from_section)?;
    Some(insert_new_section_before(
        &updated_lines,
        from_again.header_line,
        to_section,
        &extracted,
        entry.indent,
        newline,
    ))
}

fn locate_entry(lines: &[&str], section: &str, dependency: &str) -> Option<(String, YamlEntry)> {
    let sec = find_section(lines, section)?;
    let target = normalize_pub_name(dependency);
    let entry = sec.entries.into_iter().find(|e| e.name == target)?;
    Some((target, entry))
}

fn extract_entry_block(lines: &[&str], entry: &YamlEntry, newline: &str) -> String {
    let mut extracted = String::new();
    for line in &lines[entry.start_line..entry.end_line] {
        extracted.push_str(line);
    }
    if !extracted.ends_with('\n') {
        extracted.push_str(newline);
    }
    extracted
}

fn omit_line_range(lines: &[&str], start: usize, end: usize, capacity: usize) -> String {
    let mut out = String::with_capacity(capacity);
    for (idx, line) in lines.iter().enumerate() {
        if idx < start || idx >= end {
            out.push_str(line);
        }
    }
    out
}

fn insert_into_existing_section(
    lines: &[&str],
    to: &YamlSection,
    to_section: &str,
    extracted: &str,
    old_indent: usize,
    newline: &str,
) -> String {
    let target_indent = to.entries.first().map_or(2, |e| e.indent);
    let reindented = reindent_block(extracted, old_indent, target_indent);
    if to.inline_empty_map {
        return replace_inline_empty_section(
            lines,
            to.header_line,
            to_section,
            &reindented,
            newline,
        );
    }
    let insert_at = to
        .entries
        .last()
        .map_or(to.header_line + 1, |last| last.end_line);
    insert_block_at_line(lines, insert_at, &reindented, newline)
}

fn replace_inline_empty_section(
    lines: &[&str],
    header_line: usize,
    section_name: &str,
    block: &str,
    newline: &str,
) -> String {
    let mut out = String::new();
    for (idx, line) in lines.iter().enumerate() {
        if idx == header_line {
            out.push_str(&format!("{section_name}:{newline}"));
            out.push_str(block);
        } else {
            out.push_str(line);
        }
    }
    out
}

fn insert_block_at_line(lines: &[&str], insert_at: usize, block: &str, newline: &str) -> String {
    let mut out = String::new();
    for (idx, line) in lines.iter().enumerate() {
        if idx == insert_at {
            append_block_on_new_line(&mut out, block, newline);
        }
        out.push_str(line);
    }
    if insert_at >= lines.len() {
        append_block_on_new_line(&mut out, block, newline);
    }
    out
}

fn append_block_on_new_line(out: &mut String, block: &str, newline: &str) {
    if !out.is_empty() && !out.ends_with('\n') {
        out.push_str(newline);
    }
    out.push_str(block);
}

fn insert_new_section_before(
    lines: &[&str],
    before_line: usize,
    section_name: &str,
    extracted: &str,
    old_indent: usize,
    newline: &str,
) -> String {
    let reindented = reindent_block(extracted, old_indent, 2);
    let mut out = String::new();
    for (idx, line) in lines.iter().enumerate() {
        if idx == before_line {
            out.push_str(&format!("{section_name}:{newline}"));
            out.push_str(&reindented);
            out.push_str(newline);
        }
        out.push_str(line);
    }
    out
}

fn find_section(lines: &[&str], section: &str) -> Option<YamlSection> {
    let header_line = find_section_header(lines, section)?;
    let header_code = strip_yaml_comment(lines[header_line]).trim();
    let inline_empty_map = header_code
        .split_once(':')
        .is_some_and(|(_, rest)| rest.trim() == "{}");
    let end_line = find_section_end(lines, header_line + 1);
    let entries = collect_section_entries(lines, header_line + 1, end_line);

    Some(YamlSection {
        header_line,
        inline_empty_map,
        entries,
    })
}

fn find_section_header(lines: &[&str], section: &str) -> Option<usize> {
    lines.iter().position(|line| {
        if line.starts_with(' ') || line.starts_with('\t') {
            return false;
        }
        let code = strip_yaml_comment(line).trim();
        let Some((key, rest)) = code.split_once(':') else {
            return false;
        };
        unquote_yaml_key(key.trim()) == section && matches!(rest.trim(), "" | "{}")
    })
}

fn find_section_end(lines: &[&str], start: usize) -> usize {
    let mut end_line = start;
    while end_line < lines.len() {
        let line = lines[end_line];
        let trimmed = line.trim();
        let is_top_level = !trimmed.is_empty()
            && !trimmed.starts_with('#')
            && !line.starts_with(' ')
            && !line.starts_with('\t');
        if is_top_level {
            break;
        }
        end_line += 1;
    }
    end_line
}

fn collect_section_entries(lines: &[&str], start: usize, end_line: usize) -> Vec<YamlEntry> {
    let mut entries = Vec::new();
    let mut entry_indent: Option<usize> = None;
    let mut idx = start;
    while idx < end_line {
        let line = lines[idx];
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            idx += 1;
            continue;
        }
        let indent = leading_spaces(line);
        let expected = *entry_indent.get_or_insert(indent);
        if indent == expected
            && let Some(name) = parse_yaml_entry_key(line)
        {
            let last_content = find_entry_end(lines, idx + 1, end_line, expected);
            entries.push(YamlEntry {
                name: normalize_pub_name(name),
                start_line: idx,
                end_line: last_content,
                indent: expected,
            });
            idx = last_content;
            continue;
        }
        idx += 1;
    }
    entries
}

fn find_entry_end(lines: &[&str], mut cursor: usize, end_line: usize, expected: usize) -> usize {
    let mut last_content = cursor;
    while cursor < end_line {
        let sub = lines[cursor];
        let trimmed = sub.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            cursor += 1;
            continue;
        }
        if leading_spaces(sub) > expected {
            last_content = cursor + 1;
            cursor += 1;
        } else {
            break;
        }
    }
    last_content
}

fn parse_yaml_entry_key(line: &str) -> Option<&str> {
    let code = strip_yaml_comment(line).trim();
    let (key, _) = code.split_once(':')?;
    let clean = unquote_yaml_key(key.trim());
    (!clean.is_empty()).then_some(clean)
}

fn unquote_yaml_key(raw: &str) -> &str {
    if raw.len() >= 2
        && ((raw.starts_with('"') && raw.ends_with('"'))
            || (raw.starts_with('\'') && raw.ends_with('\'')))
    {
        &raw[1..raw.len() - 1]
    } else {
        raw
    }
}

fn strip_yaml_comment(line: &str) -> &str {
    let trimmed = line.trim_end_matches(['\r', '\n']);
    let mut quote: Option<u8> = None;
    let bytes = trimmed.as_bytes();
    for (idx, &byte) in bytes.iter().enumerate() {
        if let Some(q) = quote {
            if byte == q {
                quote = None;
            }
            continue;
        }
        if matches!(byte, b'\'' | b'"') {
            quote = Some(byte);
        } else if is_yaml_comment_hash(bytes, idx) {
            return &trimmed[..idx];
        }
    }
    trimmed
}

fn is_yaml_comment_hash(bytes: &[u8], idx: usize) -> bool {
    bytes[idx] == b'#' && (idx == 0 || bytes[idx - 1].is_ascii_whitespace())
}

fn normalize_pub_name(raw: &str) -> String {
    raw.trim().to_ascii_lowercase()
}

fn leading_spaces(line: &str) -> usize {
    line.bytes().take_while(|&b| b == b' ').count()
}

fn reindent_block(block: &str, old_indent: usize, new_indent: usize) -> String {
    if old_indent == new_indent {
        return block.to_owned();
    }
    let mut out = String::with_capacity(block.len());
    for line in split_lines_with_endings(block) {
        if line.trim().is_empty() {
            out.push_str(line);
        } else {
            let current = leading_spaces(line);
            let adjusted = current.saturating_sub(old_indent) + new_indent;
            for _ in 0..adjusted {
                out.push(' ');
            }
            out.push_str(&line[current..]);
        }
    }
    out
}

fn detect_newline(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

fn split_lines_with_endings(text: &str) -> Vec<&str> {
    if text.is_empty() {
        return Vec::new();
    }
    text.split_inclusive('\n').collect()
}
