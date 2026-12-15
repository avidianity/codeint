struct TomlTable {
    header: Vec<String>,
    header_line: usize,
    end_line: usize,
}

struct TomlEntry {
    key: String,
    start_line: usize,
    end_line: usize,
}

pub(crate) fn remove_cargo_dependency(
    text: &str,
    dependency: &str,
    is_dev: bool,
) -> Option<String> {
    let target = normalize_crate_name(dependency);
    let lines = split_lines_with_endings(text);
    let tables = parse_toml_tables(&lines);

    for table in &tables {
        if let Some(sub_key) = cargo_subtable_dep_key(&table.header, is_dev)
            && normalize_crate_name(sub_key) == target
        {
            let remove_end = trim_trailing_blank_lines(&lines, table.header_line, table.end_line);
            let updated = remove_line_range(&lines, table.header_line, remove_end);
            return validate_toml(text, &updated, &[table.header[0].as_str()]).then_some(updated);
        }
        if is_cargo_dep_table(&table.header, is_dev) {
            let entries = parse_table_entries(&lines, table.header_line + 1, table.end_line);
            if let Some(entry) = entries
                .iter()
                .find(|entry| normalize_crate_name(&entry.key) == target)
            {
                let updated = remove_line_range(&lines, entry.start_line, entry.end_line);
                return validate_toml(text, &updated, &[table.header[0].as_str()])
                    .then_some(updated);
            }
        }
    }
    None
}

pub(crate) fn move_cargo_dev_to_runtime(text: &str, dependency: &str) -> Option<String> {
    let target = normalize_crate_name(dependency);
    let lines = split_lines_with_endings(text);
    let tables = parse_toml_tables(&lines);

    if let Some(updated) = rename_cargo_dev_subtable(text, &lines, &tables, &target) {
        return Some(updated);
    }

    for table in &tables {
        if !is_cargo_dep_table(&table.header, true) {
            continue;
        }
        let target_header = cargo_runtime_counterpart(&table.header);
        if let Some(updated) = move_table_entry(
            text,
            &lines,
            table,
            &target_header,
            &target,
            normalize_crate_name,
        ) {
            return Some(updated);
        }
    }
    None
}

fn rename_cargo_dev_subtable(
    text: &str,
    lines: &[&str],
    tables: &[TomlTable],
    target: &str,
) -> Option<String> {
    let table = tables.iter().find(|table| {
        cargo_subtable_dep_key(&table.header, true)
            .is_some_and(|sub_key| normalize_crate_name(sub_key) == target)
    })?;
    let new_header = lines[table.header_line].replacen("dev-dependencies", "dependencies", 1);
    let mut updated = String::with_capacity(text.len());
    for (idx, line) in lines.iter().enumerate() {
        if idx == table.header_line {
            updated.push_str(&new_header);
        } else {
            updated.push_str(line);
        }
    }
    validate_toml(
        text,
        &updated,
        &["dependencies", "dev-dependencies", "target"],
    )
    .then_some(updated)
}

fn move_table_entry(
    text: &str,
    lines: &[&str],
    table: &TomlTable,
    target_header: &[String],
    target: &str,
    normalize: fn(&str) -> String,
) -> Option<String> {
    let entries = parse_table_entries(lines, table.header_line + 1, table.end_line);
    let entry = entries
        .iter()
        .find(|entry| normalize(&entry.key) == target)?;
    let mut extracted = join_lines(&lines[entry.start_line..entry.end_line]);
    let newline = detect_newline(text);
    if !extracted.ends_with('\n') {
        extracted.push_str(newline);
    }
    let without_source = remove_line_range(lines, entry.start_line, entry.end_line);
    let updated =
        insert_entry_into_toml_table(&without_source, target_header, &table.header, &extracted);
    let allowed = [table.header[0].as_str(), target_header[0].as_str()];
    validate_toml(text, &updated, &allowed).then_some(updated)
}

pub(crate) fn remove_pyproject_dependency(
    text: &str,
    dependency: &str,
    is_dev: bool,
) -> Option<String> {
    let target = normalize_pep503(dependency);
    let lines = split_lines_with_endings(text);
    let tables = parse_toml_tables(&lines);

    if !is_dev {
        return remove_pyproject_from_arrays(
            text,
            &lines,
            &tables,
            &[(&["project"], Some("dependencies"))],
            &target,
        )
        .or_else(|| {
            remove_pyproject_from_tables(
                text,
                &lines,
                &tables,
                &[&["tool", "poetry", "dependencies"]],
                &target,
            )
        });
    }

    let dev_arrays: &[(&[&str], Option<&str>)] = &[
        (&["dependency-groups"], None),
        (&["tool", "uv"], Some("dev-dependencies")),
        (&["tool", "pdm", "dev-dependencies"], None),
    ];
    remove_pyproject_from_arrays(text, &lines, &tables, dev_arrays, &target)
        .or_else(|| {
            remove_pyproject_from_tables(
                text,
                &lines,
                &tables,
                &[&["tool", "poetry", "dev-dependencies"]],
                &target,
            )
        })
        .or_else(|| remove_from_poetry_group_tables(text, &lines, &tables, &target))
}

fn remove_pyproject_from_arrays(
    text: &str,
    lines: &[&str],
    tables: &[TomlTable],
    specs: &[(&[&str], Option<&str>)],
    target: &str,
) -> Option<String> {
    for &(header, key_filter) in specs {
        let Some(table) = find_table(tables, header) else {
            continue;
        };
        if let Some(updated) = remove_from_array_key(text, lines, table, key_filter, target)
            && validate_toml(text, &updated, &[header[0]])
        {
            return Some(updated);
        }
    }
    None
}

fn remove_pyproject_from_tables(
    text: &str,
    lines: &[&str],
    tables: &[TomlTable],
    headers: &[&[&str]],
    target: &str,
) -> Option<String> {
    for &header in headers {
        let Some(table) = find_table(tables, header) else {
            continue;
        };
        if let Some(updated) = remove_from_pep503_table(lines, table, target)
            && validate_toml(text, &updated, &[header[0]])
        {
            return Some(updated);
        }
    }
    None
}

fn remove_from_poetry_group_tables(
    text: &str,
    lines: &[&str],
    tables: &[TomlTable],
    target: &str,
) -> Option<String> {
    for table in tables {
        if is_poetry_group_deps(&table.header)
            && let Some(updated) = remove_from_pep503_table(lines, table, target)
            && validate_toml(text, &updated, &["tool"])
        {
            return Some(updated);
        }
    }
    None
}

pub(crate) fn move_pyproject_dev_to_runtime(text: &str, dependency: &str) -> Option<String> {
    let target = normalize_pep503(dependency);
    let lines = split_lines_with_endings(text);
    let tables = parse_toml_tables(&lines);

    for (header_match, key_filter) in [
        (&["dependency-groups"][..], None),
        (&["tool", "uv"][..], Some("dev-dependencies")),
        (&["tool", "pdm", "dev-dependencies"][..], None),
    ] {
        if let Some(table) = find_table(&tables, header_match)
            && let Some((raw_literal, without_source)) =
                extract_from_array_key(text, &lines, table, key_filter, &target)
        {
            let updated = insert_into_project_dependencies(&without_source, &raw_literal)?;
            return validate_toml(text, &updated, &[header_match[0], "project"]).then_some(updated);
        }
    }

    let target_header = vec![
        "tool".to_owned(),
        "poetry".to_owned(),
        "dependencies".to_owned(),
    ];
    for table in &tables {
        let is_poetry_dev = header_eq(&table.header, &["tool", "poetry", "dev-dependencies"])
            || is_poetry_group_deps(&table.header);
        if !is_poetry_dev {
            continue;
        }
        if let Some(updated) = move_table_entry(
            text,
            &lines,
            table,
            &target_header,
            &target,
            normalize_pep503,
        ) {
            return Some(updated);
        }
    }
    None
}

fn is_cargo_dep_table(header: &[String], is_dev: bool) -> bool {
    let target_names: &[&str] = if is_dev {
        &["dev-dependencies"]
    } else {
        &["dependencies", "build-dependencies"]
    };
    if header.len() == 1 {
        return target_names.contains(&header[0].as_str());
    }
    header.len() == 3 && header[0] == "target" && target_names.contains(&header[2].as_str())
}

fn cargo_subtable_dep_key(header: &[String], is_dev: bool) -> Option<&str> {
    let target_names: &[&str] = if is_dev {
        &["dev-dependencies"]
    } else {
        &["dependencies", "build-dependencies"]
    };
    if header.len() == 2 && target_names.contains(&header[0].as_str()) {
        return Some(header[1].as_str());
    }
    if header.len() == 4 && header[0] == "target" && target_names.contains(&header[2].as_str()) {
        return Some(header[3].as_str());
    }
    None
}

fn cargo_runtime_counterpart(dev_header: &[String]) -> Vec<String> {
    let mut target = dev_header.to_vec();
    if let Some(last) = target.last_mut()
        && last == "dev-dependencies"
    {
        *last = "dependencies".to_owned();
    }
    target
}

fn is_poetry_group_deps(header: &[String]) -> bool {
    header.len() == 5
        && header[0] == "tool"
        && header[1] == "poetry"
        && header[2] == "group"
        && header[4] == "dependencies"
}

fn find_table<'a>(tables: &'a [TomlTable], expected: &[&str]) -> Option<&'a TomlTable> {
    tables
        .iter()
        .find(|table| header_eq(&table.header, expected))
}

fn header_eq(header: &[String], expected: &[&str]) -> bool {
    header.len() == expected.len()
        && header
            .iter()
            .zip(expected.iter())
            .all(|(a, b)| a.as_str() == *b)
}

fn remove_from_pep503_table(lines: &[&str], table: &TomlTable, target: &str) -> Option<String> {
    let entries = parse_table_entries(lines, table.header_line + 1, table.end_line);
    let entry = entries
        .iter()
        .find(|entry| normalize_pep503(&entry.key) == target)?;
    Some(remove_line_range(lines, entry.start_line, entry.end_line))
}

fn remove_from_array_key(
    text: &str,
    lines: &[&str],
    table: &TomlTable,
    key_filter: Option<&str>,
    target: &str,
) -> Option<String> {
    extract_from_array_key(text, lines, table, key_filter, target).map(|(_, updated)| updated)
}

fn extract_from_array_key(
    text: &str,
    lines: &[&str],
    table: &TomlTable,
    key_filter: Option<&str>,
    target: &str,
) -> Option<(String, String)> {
    let entries = parse_table_entries(lines, table.header_line + 1, table.end_line);
    let line_offsets = compute_line_offsets(lines);
    for entry in entries {
        if let Some(expected) = key_filter
            && entry.key != expected
        {
            continue;
        }
        let span_start = line_offsets[entry.start_line];
        let span_end = if entry.end_line < line_offsets.len() {
            line_offsets[entry.end_line]
        } else {
            text.len()
        };
        let slice = &text[span_start..span_end];
        let eq_rel = slice.find('=')?;
        let after_eq = &slice[eq_rel + 1..];
        let bracket_rel = after_eq.find('[')?;
        let array_start = span_start + eq_rel + 1 + bracket_rel;
        if let Some((raw_literal, updated)) = remove_matching_array_item(text, array_start, target)
        {
            return Some((raw_literal, updated));
        }
    }
    None
}

struct TomlArrayItem {
    raw_literal: String,
    start: usize,
    end: usize,
    comma_pos: Option<usize>,
}

fn parse_toml_string_array(text: &str, open_bracket: usize) -> Option<(usize, Vec<TomlArrayItem>)> {
    let bytes = text.as_bytes();
    if bytes.get(open_bracket) != Some(&b'[') {
        return None;
    }
    let mut cursor = skip_toml_ws_and_comments(text, open_bracket + 1);
    let mut items = Vec::new();
    while cursor < bytes.len() {
        if bytes[cursor] == b']' {
            return Some((cursor, items));
        }
        let item_start = cursor;
        let item_end = skip_toml_value_in_array(text, cursor)?;
        let raw_literal = text[item_start..item_end].to_owned();
        cursor = skip_toml_ws_and_comments(text, item_end);
        let comma_pos = if bytes.get(cursor) == Some(&b',') {
            let pos = cursor;
            cursor = skip_toml_ws_and_comments(text, cursor + 1);
            Some(pos)
        } else {
            None
        };
        items.push(TomlArrayItem {
            raw_literal,
            start: item_start,
            end: item_end,
            comma_pos,
        });
    }
    None
}

fn remove_matching_array_item(
    text: &str,
    open_bracket: usize,
    target: &str,
) -> Option<(String, String)> {
    let (_, items) = parse_toml_string_array(text, open_bracket)?;
    let idx = items.iter().position(|item| {
        decode_toml_string(&item.raw_literal)
            .and_then(|s| extract_pep508_name(&s))
            .is_some_and(|name| name == target)
    })?;
    let raw_literal = items[idx].raw_literal.clone();
    let (remove_start, remove_end) = array_item_removal_span(text, &items, idx);
    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..remove_start]);
    out.push_str(&text[remove_end..]);
    Some((raw_literal, out))
}

fn array_item_removal_span(text: &str, items: &[TomlArrayItem], idx: usize) -> (usize, usize) {
    let item = &items[idx];
    let entry_end = item.comma_pos.map_or(item.end, |pos| pos + 1);
    let line_start = text[..item.start].rfind('\n').map_or(0, |i| i + 1);
    let line_end = text[entry_end..]
        .find('\n')
        .map_or(text.len(), |off| entry_end + off + 1);
    let before = &text[line_start..item.start];
    let after = text[entry_end..line_end].trim_end_matches(['\r', '\n']);
    let own_line = before.chars().all(|c| c == ' ' || c == '\t')
        && (after.trim().is_empty() || after.trim_start().starts_with('#'));
    if own_line {
        return (line_start, line_end);
    }
    inline_item_removal_span(text, items, idx, entry_end)
}

fn inline_item_removal_span(
    text: &str,
    items: &[TomlArrayItem],
    idx: usize,
    entry_end: usize,
) -> (usize, usize) {
    let item = &items[idx];
    let mut remove_start = item.start;
    let mut remove_end = entry_end;
    if item.comma_pos.is_some() {
        while remove_end < text.len() && matches!(text.as_bytes()[remove_end], b' ' | b'\t') {
            remove_end += 1;
        }
    } else if idx > 0
        && let Some(prev_comma) = items[idx - 1].comma_pos
    {
        remove_start = prev_comma;
    }
    (remove_start, remove_end)
}

fn insert_into_project_dependencies(text: &str, raw_literal: &str) -> Option<String> {
    let lines = split_lines_with_endings(text);
    let tables = parse_toml_tables(&lines);
    let newline = detect_newline(text);

    if let Some(project) = find_table(&tables, &["project"]) {
        let entries = parse_table_entries(&lines, project.header_line + 1, project.end_line);
        let line_offsets = compute_line_offsets(&lines);
        if let Some(deps_entry) = entries.iter().find(|e| e.key == "dependencies") {
            let span_start = line_offsets[deps_entry.start_line];
            let span_end = if deps_entry.end_line < line_offsets.len() {
                line_offsets[deps_entry.end_line]
            } else {
                text.len()
            };
            let slice = &text[span_start..span_end];
            let eq_rel = slice.find('=')?;
            let bracket_rel = slice[eq_rel + 1..].find('[')?;
            let open_bracket = span_start + eq_rel + 1 + bracket_rel;
            let (close_bracket, items) = parse_toml_string_array(text, open_bracket)?;
            return Some(insert_item_into_toml_array(
                text,
                open_bracket,
                close_bracket,
                &items,
                raw_literal,
            ));
        }

        let insert_line = trim_trailing_blank_lines(&lines, project.header_line, project.end_line);
        let new_block = format!("dependencies = [{newline}  {raw_literal},{newline}]{newline}");
        return Some(insert_text_at_line(&lines, insert_line, &new_block));
    }

    let mut out = text.to_owned();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push_str(newline);
    }
    if !out.is_empty() {
        out.push_str(newline);
    }
    out.push_str(&format!(
        "[project]{newline}dependencies = [{newline}  {raw_literal},{newline}]{newline}"
    ));
    Some(out)
}

fn insert_item_into_toml_array(
    text: &str,
    open_bracket: usize,
    close_bracket: usize,
    items: &[TomlArrayItem],
    raw_literal: &str,
) -> String {
    let newline = detect_newline(text);
    let is_multiline = text[open_bracket..=close_bracket].contains('\n');
    if let Some(last) = items.last() {
        if is_multiline {
            let line_start = text[..last.start].rfind('\n').map_or(0, |i| i + 1);
            let indent = leading_whitespace(&text[line_start..last.start]);
            let insert_line_end = text[last.comma_pos.unwrap_or(last.end)..]
                .find('\n')
                .map_or(close_bracket, |off| {
                    last.comma_pos.unwrap_or(last.end) + off + 1
                });
            let mut out = String::with_capacity(text.len() + raw_literal.len() + 16);
            if last.comma_pos.is_some() {
                out.push_str(&text[..insert_line_end]);
                out.push_str(indent);
                out.push_str(raw_literal);
                out.push(',');
                out.push_str(newline);
                out.push_str(&text[insert_line_end..]);
            } else {
                out.push_str(&text[..last.end]);
                out.push(',');
                out.push_str(&text[last.end..insert_line_end]);
                out.push_str(indent);
                out.push_str(raw_literal);
                out.push(',');
                out.push_str(newline);
                out.push_str(&text[insert_line_end..]);
            }
            return out;
        }
        let mut out = String::with_capacity(text.len() + raw_literal.len() + 4);
        if last.comma_pos.is_some() {
            out.push_str(&text[..close_bracket]);
            out.push(' ');
            out.push_str(raw_literal);
            out.push_str(&text[close_bracket..]);
        } else {
            out.push_str(&text[..last.end]);
            out.push_str(", ");
            out.push_str(raw_literal);
            out.push_str(&text[last.end..]);
        }
        return out;
    }

    let mut out = String::with_capacity(text.len() + raw_literal.len() + 16);
    out.push_str(&text[..open_bracket + 1]);
    if is_multiline {
        out.push_str(newline);
        out.push_str("  ");
        out.push_str(raw_literal);
        out.push(',');
        out.push_str(newline);
    } else {
        out.push_str(raw_literal);
    }
    out.push_str(&text[close_bracket..]);
    out
}

fn insert_entry_into_toml_table(
    text: &str,
    target_header: &[String],
    fallback_before_header: &[String],
    entry_text: &str,
) -> String {
    let lines = split_lines_with_endings(text);
    let tables = parse_toml_tables(&lines);
    let newline = detect_newline(text);

    if let Some(target) = tables.iter().find(|t| t.header == target_header) {
        let insert_at = trim_trailing_blank_lines(&lines, target.header_line, target.end_line);
        return insert_text_at_line(&lines, insert_at, entry_text);
    }

    let header_str = format!("[{}]", format_toml_header(target_header));
    let new_section = format!("{header_str}{newline}{entry_text}{newline}");
    if let Some(before) = tables.iter().find(|t| t.header == fallback_before_header) {
        return insert_text_at_line(&lines, before.header_line, &new_section);
    }

    let mut out = text.to_owned();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push_str(newline);
    }
    if !out.is_empty() {
        out.push_str(newline);
    }
    out.push_str(&format!("{header_str}{newline}{entry_text}"));
    out
}

fn format_toml_header(parts: &[String]) -> String {
    parts
        .iter()
        .map(|part| {
            if part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                part.clone()
            } else {
                format!("'{part}'")
            }
        })
        .collect::<Vec<_>>()
        .join(".")
}

fn parse_toml_tables(lines: &[&str]) -> Vec<TomlTable> {
    let mut tables: Vec<TomlTable> = Vec::new();
    let mut multiline_depth = 0isize;
    let mut multiline_string: Option<u8> = None;
    for (idx, line) in lines.iter().enumerate() {
        if multiline_string.is_some() {
            multiline_depth = advance_toml_depth(multiline_depth, line, &mut multiline_string);
            continue;
        }
        if multiline_depth == 0
            && let Some(header) = try_parse_table_header(line)
        {
            if let Some(prev) = tables.last_mut() {
                prev.end_line = idx;
            }
            tables.push(TomlTable {
                header,
                header_line: idx,
                end_line: lines.len(),
            });
            continue;
        }
        multiline_depth = advance_toml_depth(multiline_depth, line, &mut multiline_string);
    }
    tables
}

fn try_parse_table_header(line: &str) -> Option<Vec<String>> {
    let code = strip_toml_comment(line).trim();
    if !code.starts_with('[') || code.starts_with("[[") || !code.ends_with(']') {
        return None;
    }
    parse_header_segments(&code[1..code.len() - 1])
}

fn advance_toml_depth(depth: isize, line: &str, multiline_string: &mut Option<u8>) -> isize {
    (depth + scan_toml_line(line, multiline_string)).max(0)
}

fn parse_table_entries(lines: &[&str], start_line: usize, end_line: usize) -> Vec<TomlEntry> {
    let mut entries = Vec::new();
    let mut idx = start_line;
    let mut multiline_string: Option<u8> = None;
    while idx < end_line {
        if multiline_string.is_some() {
            scan_toml_line(lines[idx], &mut multiline_string);
            idx += 1;
            continue;
        }
        let code = strip_toml_comment(lines[idx]).trim();
        if code.is_empty() {
            idx += 1;
            continue;
        }
        let Some((raw_key, rhs)) = split_toml_key_value(code) else {
            scan_toml_line(lines[idx], &mut multiline_string);
            idx += 1;
            continue;
        };
        let key = unquote_toml_key(raw_key.trim());
        let entry_start = idx;
        let mut depth = scan_toml_line(rhs, &mut multiline_string);
        idx += 1;
        while (depth > 0 || multiline_string.is_some()) && idx < end_line {
            depth += scan_toml_line(lines[idx], &mut multiline_string);
            idx += 1;
        }
        entries.push(TomlEntry {
            key,
            start_line: entry_start,
            end_line: idx,
        });
    }
    entries
}

#[derive(Default)]
struct TomlQuoteState {
    quote: Option<u8>,
    escaped: bool,
}

impl TomlQuoteState {
    fn step(&mut self, byte: u8) -> bool {
        match self.quote {
            Some(q) => {
                if self.escaped {
                    self.escaped = false;
                } else if byte == b'\\' && q == b'"' {
                    self.escaped = true;
                } else if byte == q {
                    self.quote = None;
                }
                false
            }
            None => {
                if byte == b'"' || byte == b'\'' {
                    self.quote = Some(byte);
                    false
                } else {
                    true
                }
            }
        }
    }
}

fn parse_header_segments(raw: &str) -> Option<Vec<String>> {
    let mut segments = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for ch in raw.chars() {
        if let Some(q) = quote {
            step_quoted_header_char(q, ch, &mut quote, &mut escaped, &mut current);
        } else if matches!(ch, '"' | '\'') {
            quote = Some(ch);
        } else if ch == '.' {
            push_non_empty_segment(&mut segments, &mut current)?;
        } else {
            current.push(ch);
        }
    }
    if quote.is_some() {
        return None;
    }
    push_non_empty_segment(&mut segments, &mut current)?;
    Some(segments)
}

fn step_quoted_header_char(
    open_quote: char,
    ch: char,
    quote: &mut Option<char>,
    escaped: &mut bool,
    current: &mut String,
) {
    if *escaped {
        current.push(ch);
        *escaped = false;
    } else if ch == '\\' && open_quote == '"' {
        *escaped = true;
    } else if ch == open_quote {
        *quote = None;
    } else {
        current.push(ch);
    }
}

fn push_non_empty_segment(segments: &mut Vec<String>, current: &mut String) -> Option<()> {
    let seg = current.trim().to_owned();
    if seg.is_empty() {
        return None;
    }
    segments.push(seg);
    current.clear();
    Some(())
}

fn split_toml_key_value(code: &str) -> Option<(&str, &str)> {
    let mut state = TomlQuoteState::default();
    for (idx, &byte) in code.as_bytes().iter().enumerate() {
        if state.step(byte) && byte == b'=' {
            return Some((&code[..idx], &code[idx + 1..]));
        }
    }
    None
}

fn unquote_toml_key(raw: &str) -> String {
    if raw.len() >= 2
        && ((raw.starts_with('"') && raw.ends_with('"'))
            || (raw.starts_with('\'') && raw.ends_with('\'')))
    {
        raw[1..raw.len() - 1].to_owned()
    } else {
        raw.to_owned()
    }
}

fn strip_toml_comment(line: &str) -> &str {
    let trimmed = line.trim_end_matches(['\r', '\n']);
    let mut multiline = None;
    let (end_idx, _) = scan_toml_line_details(trimmed, &mut multiline);
    &trimmed[..end_idx]
}

fn scan_toml_line(line: &str, multiline: &mut Option<u8>) -> isize {
    let trimmed = line.trim_end_matches(['\r', '\n']);
    scan_toml_line_details(trimmed, multiline).1
}

fn scan_toml_line_details(trimmed: &str, multiline: &mut Option<u8>) -> (usize, isize) {
    let bytes = trimmed.as_bytes();
    let mut delta = 0isize;
    let mut single_quote: Option<u8> = None;
    let mut escaped = false;
    let mut idx = 0;

    while idx < bytes.len() {
        let byte = bytes[idx];
        if let Some(mq) = *multiline {
            idx = step_multiline_toml_string(bytes, idx, mq, multiline, &mut escaped);
            continue;
        }
        if let Some(sq) = single_quote {
            step_single_toml_string(byte, sq, &mut single_quote, &mut escaped);
            idx += 1;
            continue;
        }
        if byte == b'#' {
            return (idx, delta);
        }
        if matches!(byte, b'"' | b'\'') {
            idx = open_toml_string(bytes, idx, byte, multiline, &mut single_quote);
            continue;
        }
        delta += toml_delimiter_delta(byte);
        idx += 1;
    }

    (bytes.len(), delta)
}

fn step_multiline_toml_string(
    bytes: &[u8],
    idx: usize,
    quote: u8,
    multiline: &mut Option<u8>,
    escaped: &mut bool,
) -> usize {
    let byte = bytes[idx];
    if *escaped {
        *escaped = false;
        return idx + 1;
    }
    if byte == b'\\' && quote == b'"' {
        *escaped = true;
        return idx + 1;
    }
    if byte == quote {
        let run = count_consecutive_bytes(bytes, idx, quote);
        if run >= 3 {
            *multiline = None;
            return idx + run.min(5);
        }
        return idx + run;
    }
    idx + 1
}

fn step_single_toml_string(byte: u8, quote: u8, single_quote: &mut Option<u8>, escaped: &mut bool) {
    if *escaped {
        *escaped = false;
    } else if byte == b'\\' && quote == b'"' {
        *escaped = true;
    } else if byte == quote {
        *single_quote = None;
    }
}

fn open_toml_string(
    bytes: &[u8],
    idx: usize,
    byte: u8,
    multiline: &mut Option<u8>,
    single_quote: &mut Option<u8>,
) -> usize {
    if bytes.get(idx..idx + 3) == Some(&[byte, byte, byte]) {
        *multiline = Some(byte);
        idx + 3
    } else {
        *single_quote = Some(byte);
        idx + 1
    }
}

fn toml_delimiter_delta(byte: u8) -> isize {
    match byte {
        b'[' | b'{' => 1,
        b']' | b'}' => -1,
        _ => 0,
    }
}

fn count_consecutive_bytes(bytes: &[u8], start: usize, target: u8) -> usize {
    bytes[start..].iter().take_while(|&&b| b == target).count()
}

fn skip_toml_ws_and_comments(text: &str, mut cursor: usize) -> usize {
    let bytes = text.as_bytes();
    while cursor < bytes.len() {
        match bytes[cursor] {
            b' ' | b'\t' | b'\r' | b'\n' => cursor += 1,
            b'#' => {
                while cursor < bytes.len() && bytes[cursor] != b'\n' {
                    cursor += 1;
                }
            }
            _ => break,
        }
    }
    cursor
}

fn skip_toml_value_in_array(text: &str, start: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    match *bytes.get(start)? {
        b'"' | b'\'' => skip_toml_quoted_string(bytes, start),
        b'{' | b'[' => skip_toml_nested_container(bytes, start),
        _ => None,
    }
}

fn skip_toml_quoted_string(bytes: &[u8], start: usize) -> Option<usize> {
    let quote = bytes[start];
    let mut cursor = start + 1;
    let mut escaped = false;
    while cursor < bytes.len() {
        let byte = bytes[cursor];
        if escaped {
            escaped = false;
        } else if byte == b'\\' && quote == b'"' {
            escaped = true;
        } else if byte == quote {
            return Some(cursor + 1);
        }
        cursor += 1;
    }
    None
}

fn skip_toml_nested_container(bytes: &[u8], start: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut state = TomlQuoteState::default();
    for (idx, &byte) in bytes.iter().enumerate().skip(start) {
        if !state.step(byte) {
            continue;
        }
        match byte {
            b'{' | b'[' => depth += 1,
            b'}' | b']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(idx + 1);
                }
            }
            _ => {}
        }
    }
    None
}

fn decode_toml_string(raw: &str) -> Option<String> {
    if raw.starts_with('"') && raw.ends_with('"') {
        serde_json::from_str::<String>(raw).ok()
    } else if raw.starts_with('\'') && raw.ends_with('\'') && raw.len() >= 2 {
        Some(raw[1..raw.len() - 1].to_owned())
    } else {
        None
    }
}

fn normalize_crate_name(raw: &str) -> String {
    let trimmed = raw.trim();
    let stripped = trimmed.strip_prefix("r#").unwrap_or(trimmed);
    stripped.replace('-', "_")
}

fn normalize_pep503(raw: &str) -> String {
    raw.split(['-', '_', '.'])
        .filter(|part| !part.is_empty())
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>()
        .join("-")
}

fn extract_pep508_name(requirement: &str) -> Option<String> {
    let trimmed = requirement.trim();
    let prefix: String = trimmed
        .chars()
        .take_while(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
        .collect();
    prefix
        .bytes()
        .next()
        .filter(u8::is_ascii_alphanumeric)
        .map(|_| normalize_pep503(&prefix))
}

fn trim_trailing_blank_lines(lines: &[&str], header_line: usize, mut end_line: usize) -> usize {
    while end_line > header_line + 1 && lines[end_line - 1].trim().is_empty() {
        end_line -= 1;
    }
    end_line
}

fn remove_line_range(lines: &[&str], start: usize, end: usize) -> String {
    let mut out = String::new();
    for (idx, line) in lines.iter().enumerate() {
        if idx < start || idx >= end {
            out.push_str(line);
        }
    }
    out
}

fn insert_text_at_line(lines: &[&str], insert_at: usize, inserted: &str) -> String {
    let mut out = String::new();
    for (idx, line) in lines.iter().enumerate() {
        if idx == insert_at {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            out.push_str(inserted);
        }
        out.push_str(line);
    }
    if insert_at >= lines.len() {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(inserted);
    }
    out
}

fn compute_line_offsets(lines: &[&str]) -> Vec<usize> {
    let mut offsets = Vec::with_capacity(lines.len());
    let mut acc = 0;
    for line in lines {
        offsets.push(acc);
        acc += line.len();
    }
    offsets
}

fn join_lines(lines: &[&str]) -> String {
    let mut out = String::new();
    for line in lines {
        out.push_str(line);
    }
    out
}

fn leading_whitespace(slice: &str) -> &str {
    let end = slice
        .find(|ch: char| ch != ' ' && ch != '\t')
        .unwrap_or(slice.len());
    &slice[..end]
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

fn validate_toml(original: &str, updated: &str, allowed_roots: &[&str]) -> bool {
    let Ok(orig_val) = toml::from_str::<toml::Value>(original) else {
        return true;
    };
    let Ok(upd_val) = toml::from_str::<toml::Value>(updated) else {
        return false;
    };
    let (Some(orig_table), Some(upd_table)) = (orig_val.as_table(), upd_val.as_table()) else {
        return true;
    };
    for (key, orig_entry) in orig_table {
        if allowed_roots.contains(&key.as_str()) {
            continue;
        }
        if upd_table.get(key) != Some(orig_entry) {
            return false;
        }
    }
    for key in upd_table.keys() {
        if !allowed_roots.contains(&key.as_str()) && !orig_table.contains_key(key) {
            return false;
        }
    }
    true
}
