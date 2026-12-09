use codeint_model::{RepoPath, SourceSet, contains_ascii_ignore_case, has_folder_named};

use crate::SqlDialect;

const DUMP_HEADER_LINES: usize = 20;

const DUMP_HEADER_PREFIXES: &[&str] = &[
    "-- PostgreSQL database dump",
    "-- Dumped by pg_dump",
    "-- MySQL dump ",
    "-- MariaDB database dump",
    "-- MariaDB dump ",
];

const MIGRATION_MARKER_PREFIXES: &[&str] = &[
    "--> statement-breakpoint",
    "-- atlas:txmode",
    "-- atlas:nolint",
];

const TEST_FOLDER_NAMES: &[&str] = &["test", "tests", "fixtures", "testdata"];

pub(crate) fn classify(path: &RepoPath, source: &str) -> SourceSet {
    if has_dump_header(source)
        || has_generated_header(source)
        || has_ssms_script_date_header(source)
        || has_migration_marker(source)
        || has_ef_migrations_header(source)
        || is_generated_migration_folder(path)
    {
        return SourceSet::Generated;
    }
    if is_test_path(path) {
        return SourceSet::Test;
    }
    SourceSet::Production
}

fn has_dump_header(source: &str) -> bool {
    let text = source.strip_prefix('\u{feff}').unwrap_or(source);
    text.lines().take(DUMP_HEADER_LINES).any(|line| {
        let trimmed = line.trim_start();
        DUMP_HEADER_PREFIXES
            .iter()
            .any(|prefix| trimmed.starts_with(prefix))
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HeaderScanState {
    Normal,
    Quoted(u8),
    BlockComment(usize),
}

enum NormalChunkEnd {
    LineComment(usize),
    BlockComment(usize),
    Quote { after_open: usize, close: u8 },
    LineEnd,
}

fn closing_quote_for(byte: u8) -> Option<u8> {
    match byte {
        b'\'' => Some(b'\''),
        b'"' => Some(b'"'),
        b'[' => Some(b']'),
        _ => None,
    }
}

fn scan_normal_header_chunk(bytes: &[u8], mut pos: usize) -> NormalChunkEnd {
    while pos < bytes.len() {
        if bytes[pos..].starts_with(b"--") {
            return NormalChunkEnd::LineComment(pos);
        }
        if bytes[pos..].starts_with(b"/*") {
            return NormalChunkEnd::BlockComment(pos);
        }
        if let Some(close) = closing_quote_for(bytes[pos]) {
            return NormalChunkEnd::Quote {
                after_open: pos + 1,
                close,
            };
        }
        pos += 1;
    }
    NormalChunkEnd::LineEnd
}

fn has_ssms_script_date_header(source: &str) -> bool {
    let text = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut state = HeaderScanState::Normal;
    for line in text.lines().take(DUMP_HEADER_LINES) {
        if line_has_comment_script_date(line, &mut state) {
            return true;
        }
    }
    false
}

fn line_has_comment_script_date(line: &str, state: &mut HeaderScanState) -> bool {
    let bytes = line.as_bytes();
    let mut pos = 0usize;
    while pos < bytes.len() {
        match *state {
            HeaderScanState::Normal => match step_normal_script_date(line, pos, state) {
                Ok(next_pos) => pos = next_pos,
                Err(found) => return found,
            },
            HeaderScanState::Quoted(close) => {
                pos = scan_header_quote_to_end(bytes, pos, close, state);
            }
            HeaderScanState::BlockComment(depth) => {
                if block_comment_segment_has_script_date(line, &mut pos, depth, state) {
                    return true;
                }
            }
        }
    }
    false
}

fn step_normal_script_date(
    line: &str,
    pos: usize,
    state: &mut HeaderScanState,
) -> Result<usize, bool> {
    match scan_normal_header_chunk(line.as_bytes(), pos) {
        NormalChunkEnd::LineComment(idx) => {
            Err(contains_ascii_ignore_case(&line[idx + 2..], "script date:"))
        }
        NormalChunkEnd::BlockComment(idx) => {
            *state = HeaderScanState::BlockComment(1);
            Ok(idx + 2)
        }
        NormalChunkEnd::Quote { after_open, close } => {
            *state = HeaderScanState::Quoted(close);
            Ok(after_open)
        }
        NormalChunkEnd::LineEnd => Err(false),
    }
}

fn block_comment_segment_has_script_date(
    line: &str,
    pos: &mut usize,
    depth: usize,
    state: &mut HeaderScanState,
) -> bool {
    let start = *pos;
    let (next_pos, next_state) = scan_block_comment_segment(line.as_bytes(), start, depth);
    let comment_end = if next_state == HeaderScanState::Normal {
        next_pos.saturating_sub(2)
    } else {
        next_pos
    };
    *state = next_state;
    *pos = next_pos;
    contains_ascii_ignore_case(&line[start..comment_end], "script date:")
}

fn step_header_quote(bytes: &[u8], pos: usize, quote: u8, state: &mut HeaderScanState) -> usize {
    if bytes[pos] == quote {
        if bytes.get(pos + 1) == Some(&quote) {
            return pos + 2;
        }
        *state = HeaderScanState::Normal;
    }
    pos + 1
}

fn scan_block_comment_segment(
    bytes: &[u8],
    mut pos: usize,
    mut depth: usize,
) -> (usize, HeaderScanState) {
    while pos < bytes.len() {
        if bytes[pos..].starts_with(b"/*") {
            depth += 1;
            pos += 2;
        } else if bytes[pos..].starts_with(b"*/") {
            pos += 2;
            if depth <= 1 {
                return (pos, HeaderScanState::Normal);
            }
            depth -= 1;
        } else {
            pos += 1;
        }
    }
    (bytes.len(), HeaderScanState::BlockComment(depth))
}

fn has_ef_migrations_header(source: &str) -> bool {
    let text = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut state = HeaderScanState::Normal;
    let mut saw_if_not_exists = false;
    for line in text.lines() {
        let code = extract_non_comment_segment(line, &mut state);
        let trimmed = code.trim();
        if !trimmed.is_empty() && line_matches_ef_migrations_header(trimmed, &mut saw_if_not_exists)
        {
            return true;
        }
    }
    false
}

fn line_matches_ef_migrations_header(trimmed: &str, saw_if_not_exists: &mut bool) -> bool {
    if line_has_ef_object_id_check(trimmed) || line_has_ef_create_table(trimmed) {
        return true;
    }
    if contains_ascii_ignore_case(trimmed, "if not exists") {
        *saw_if_not_exists = true;
    }
    if *saw_if_not_exists && contains_ascii_ignore_case(trimmed, "[__efmigrationshistory]") {
        return true;
    }
    if resets_ef_if_not_exists_guard(trimmed) {
        *saw_if_not_exists = false;
    }
    false
}

fn resets_ef_if_not_exists_guard(trimmed: &str) -> bool {
    trimmed.contains(';')
        || trimmed.eq_ignore_ascii_case("go")
        || trimmed.eq_ignore_ascii_case("begin")
}

fn line_has_ef_object_id_check(line: &str) -> bool {
    contains_ascii_ignore_case(line, "__efmigrationshistory") && has_object_id_call(line)
}

fn has_object_id_call(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    let mut offset = 0usize;
    while let Some(pos) = lower[offset..].find("object_id") {
        let start = offset + pos;
        let boundary_ok = start == 0 || !is_ident_byte(lower.as_bytes()[start - 1]);
        let after = start + "object_id".len();
        if boundary_ok && lower[after..].trim_start().starts_with('(') {
            return true;
        }
        offset = after;
    }
    false
}

fn line_has_ef_create_table(line: &str) -> bool {
    contains_ascii_ignore_case(line, "create table")
        && contains_ascii_ignore_case(line, "[__efmigrationshistory]")
}

fn extract_non_comment_segment(line: &str, state: &mut HeaderScanState) -> String {
    let bytes = line.as_bytes();
    let mut out = String::with_capacity(line.len());
    let mut pos = 0usize;
    while pos < bytes.len() {
        match *state {
            HeaderScanState::Normal => {
                let Some(next) = step_normal_non_comment(line, pos, state, &mut out) else {
                    break;
                };
                pos = next;
            }
            HeaderScanState::Quoted(close) => {
                let next = scan_header_quote_to_end(bytes, pos, close, state);
                out.push_str(&line[pos..next]);
                pos = next;
            }
            HeaderScanState::BlockComment(depth) => {
                let (next_pos, next_state) = scan_block_comment_segment(bytes, pos, depth);
                *state = next_state;
                pos = next_pos;
            }
        }
    }
    out
}

fn step_normal_non_comment(
    line: &str,
    pos: usize,
    state: &mut HeaderScanState,
    out: &mut String,
) -> Option<usize> {
    match scan_normal_header_chunk(line.as_bytes(), pos) {
        NormalChunkEnd::LineComment(idx) => {
            out.push_str(&line[pos..idx]);
            None
        }
        NormalChunkEnd::BlockComment(idx) => {
            out.push_str(&line[pos..idx]);
            *state = HeaderScanState::BlockComment(1);
            Some(idx + 2)
        }
        NormalChunkEnd::Quote { after_open, close } => {
            out.push_str(&line[pos..after_open]);
            *state = HeaderScanState::Quoted(close);
            Some(after_open)
        }
        NormalChunkEnd::LineEnd => {
            out.push_str(&line[pos..]);
            None
        }
    }
}

fn scan_header_quote_to_end(
    bytes: &[u8],
    mut pos: usize,
    quote: u8,
    state: &mut HeaderScanState,
) -> usize {
    while pos < bytes.len() {
        pos = step_header_quote(bytes, pos, quote, state);
        if *state == HeaderScanState::Normal {
            return pos;
        }
    }
    bytes.len()
}

fn has_generated_header(source: &str) -> bool {
    let text = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut saw_code_generated = false;
    let mut saw_do_not_edit = false;
    for line in text.lines().take(DUMP_HEADER_LINES) {
        let trimmed = line.trim_start();
        if !trimmed.starts_with("--") {
            continue;
        }
        if contains_ascii_ignore_case(trimmed, "code generated") {
            saw_code_generated = true;
        }
        if contains_ascii_ignore_case(trimmed, "do not edit") {
            saw_do_not_edit = true;
        }
        if saw_code_generated && saw_do_not_edit {
            return true;
        }
    }
    false
}

fn has_migration_marker(source: &str) -> bool {
    let text = source.strip_prefix('\u{feff}').unwrap_or(source);
    text.lines().any(|line| {
        let trimmed = line.trim_start();
        MIGRATION_MARKER_PREFIXES
            .iter()
            .any(|prefix| trimmed.starts_with(prefix))
    })
}

fn is_generated_migration_folder(path: &RepoPath) -> bool {
    if has_folder_named(path.as_str(), &["drizzle"]) {
        return true;
    }
    let Some((parent, _)) = path.as_str().rsplit_once('/') else {
        return false;
    };
    let segments: Vec<&str> = parent.split('/').collect();
    segments
        .windows(2)
        .any(|pair| pair == ["prisma", "migrations"])
}

fn is_test_path(path: &RepoPath) -> bool {
    is_test_file_name(path.file_name()) || has_folder_named(path.as_str(), TEST_FOLDER_NAMES)
}

fn is_test_file_name(file_name: &str) -> bool {
    file_name.ends_with(".test.sql")
        || (file_name.starts_with("test_") && file_name.ends_with(".sql"))
}

#[derive(Clone, Copy)]
struct TemplateScanMode {
    nested_comments: bool,
    mysql: bool,
    mssql: bool,
}

impl TemplateScanMode {
    fn for_dialect(dialect: SqlDialect) -> Self {
        Self {
            nested_comments: matches!(
                dialect,
                SqlDialect::Generic
                    | SqlDialect::Postgresql
                    | SqlDialect::Duckdb
                    | SqlDialect::Mssql
            ),
            mysql: dialect == SqlDialect::Mysql,
            mssql: dialect == SqlDialect::Mssql,
        }
    }
}

pub(crate) fn has_template_markers(source: &str, dialect: SqlDialect) -> bool {
    let bytes = source.as_bytes();
    let mode = TemplateScanMode::for_dialect(dialect);
    let mut pos = 0usize;

    while pos < bytes.len() {
        if let Some(next) = skip_comment_or_string(bytes, pos, mode) {
            pos = next;
            continue;
        }
        if is_template_marker_at(bytes, pos) {
            return true;
        }
        pos += 1;
    }
    false
}

fn is_template_marker_at(bytes: &[u8], pos: usize) -> bool {
    if pos + 1 >= bytes.len() {
        return false;
    }
    matches!(&bytes[pos..pos + 2], b"{{" | b"{%" | b"%}" | b"<%" | b"%>")
}

fn skip_comment_or_string(bytes: &[u8], pos: usize, mode: TemplateScanMode) -> Option<usize> {
    skip_comment(bytes, pos, mode).or_else(|| skip_quoted_or_dollar(bytes, pos, mode))
}

fn skip_comment(bytes: &[u8], pos: usize, mode: TemplateScanMode) -> Option<usize> {
    let ch = bytes[pos];
    if ch == b'-' && bytes.get(pos + 1) == Some(&b'-') {
        return Some(skip_to_line_end(bytes, pos + 2));
    }
    if mode.mysql && ch == b'#' {
        return Some(skip_to_line_end(bytes, pos + 1));
    }
    if ch == b'/' && bytes.get(pos + 1) == Some(&b'*') {
        return Some(skip_block_comment(bytes, pos + 2, mode.nested_comments));
    }
    None
}

fn skip_quoted_or_dollar(bytes: &[u8], pos: usize, mode: TemplateScanMode) -> Option<usize> {
    match bytes[pos] {
        b'\'' => Some(skip_single_quoted(bytes, pos, mode)),
        b'"' => Some(skip_quoted(bytes, pos + 1, b'"', mode.mysql)),
        b'[' if mode.mssql => Some(skip_quoted(bytes, pos + 1, b']', false)),
        b'`' | b'$' if !mode.mssql => skip_backtick_or_dollar(bytes, pos),
        _ => None,
    }
}

fn skip_single_quoted(bytes: &[u8], pos: usize, mode: TemplateScanMode) -> usize {
    let backslash = mode.mysql || (!mode.mssql && is_pg_escaped_prefix(bytes, pos));
    skip_quoted(bytes, pos + 1, b'\'', backslash)
}

fn skip_backtick_or_dollar(bytes: &[u8], pos: usize) -> Option<usize> {
    if bytes[pos] == b'`' {
        Some(skip_quoted(bytes, pos + 1, b'`', false))
    } else {
        skip_dollar_quoted(bytes, pos)
    }
}

pub(crate) fn is_pg_escaped_prefix(bytes: &[u8], quote_pos: usize) -> bool {
    if quote_pos == 0 || !matches!(bytes[quote_pos - 1], b'e' | b'E') {
        return false;
    }
    quote_pos == 1 || !is_ident_byte(bytes[quote_pos - 2])
}

fn is_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn skip_to_line_end(bytes: &[u8], mut pos: usize) -> usize {
    while pos < bytes.len() && bytes[pos] != b'\n' {
        pos += 1;
    }
    pos
}

fn skip_block_comment(bytes: &[u8], mut pos: usize, nested: bool) -> usize {
    let mut depth = 1usize;
    while pos + 1 < bytes.len() {
        if nested && bytes[pos] == b'/' && bytes[pos + 1] == b'*' {
            depth += 1;
            pos += 2;
        } else if bytes[pos] == b'*' && bytes[pos + 1] == b'/' {
            depth -= 1;
            pos += 2;
            if depth == 0 {
                return pos;
            }
        } else {
            pos += 1;
        }
    }
    bytes.len()
}

fn skip_quoted(bytes: &[u8], mut pos: usize, quote: u8, backslash_escape: bool) -> usize {
    while pos < bytes.len() {
        let ch = bytes[pos];
        if backslash_escape && ch == b'\\' && pos + 1 < bytes.len() {
            pos += 2;
        } else if ch == quote {
            if bytes.get(pos + 1) == Some(&quote) {
                pos += 2;
            } else {
                return pos + 1;
            }
        } else {
            pos += 1;
        }
    }
    bytes.len()
}

pub(crate) fn parse_dollar_tag(bytes: &[u8], start: usize) -> Option<&[u8]> {
    if bytes.get(start) != Some(&b'$') {
        return None;
    }
    if bytes.get(start + 1) == Some(&b'$') {
        return Some(&bytes[start..start + 2]);
    }
    let first = *bytes.get(start + 1)?;
    if !(first.is_ascii_alphabetic() || first == b'_') {
        return None;
    }
    let mut pos = start + 2;
    while pos < bytes.len() && is_ident_byte(bytes[pos]) {
        pos += 1;
    }
    (bytes.get(pos) == Some(&b'$')).then(|| &bytes[start..=pos])
}

fn skip_dollar_quoted(bytes: &[u8], start: usize) -> Option<usize> {
    let tag = parse_dollar_tag(bytes, start)?;
    let mut pos = start + tag.len();
    while pos + tag.len() <= bytes.len() {
        if &bytes[pos..pos + tag.len()] == tag {
            return Some(pos + tag.len());
        }
        pos += 1;
    }
    Some(bytes.len())
}
