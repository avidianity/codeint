use codeint_model::RepoPath;

mod strip;

use strip::strip_comments_and_strings;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ExportedSymbol {
    pub(super) name: String,
    pub(super) line: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ExportLanguage {
    JsTs,
    Rust,
    Python,
    Go,
    Php,
    Dart,
    CSharp,
}

fn language_for_path(path: &RepoPath) -> Option<ExportLanguage> {
    match path.extension()?.to_ascii_lowercase().as_str() {
        "ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs" | "vue" | "svelte" => {
            Some(ExportLanguage::JsTs)
        }
        "rs" => Some(ExportLanguage::Rust),
        "py" | "pyi" => Some(ExportLanguage::Python),
        "go" => Some(ExportLanguage::Go),
        "php" => Some(ExportLanguage::Php),
        "dart" => Some(ExportLanguage::Dart),
        "cs" => Some(ExportLanguage::CSharp),
        _ => None,
    }
}

pub(super) fn extract_exports(path: &RepoPath, source: &str) -> Vec<ExportedSymbol> {
    let Some(language) = language_for_path(path) else {
        return Vec::new();
    };
    let cleaned = strip_comments_and_strings(source, language);
    match language {
        ExportLanguage::JsTs => extract_jsts_exports(&cleaned),
        ExportLanguage::Rust => extract_rust_exports(&cleaned),
        ExportLanguage::Python => extract_python_exports(source, &cleaned),
        ExportLanguage::Go => extract_go_exports(&cleaned),
        ExportLanguage::Php => extract_php_exports(&cleaned),
        ExportLanguage::Dart => extract_dart_exports(&cleaned),
        ExportLanguage::CSharp => extract_csharp_exports(&cleaned),
    }
}

struct LineIndex {
    line_starts: Vec<usize>,
}

impl LineIndex {
    fn new(text: &str) -> Self {
        let mut line_starts = vec![0];
        for (idx, &byte) in text.as_bytes().iter().enumerate() {
            if byte == b'\n' {
                line_starts.push(idx + 1);
            }
        }
        Self { line_starts }
    }

    fn line_of(&self, offset: usize) -> u32 {
        self.line_starts.partition_point(|&start| start <= offset) as u32
    }
}

fn extract_jsts_exports(cleaned: &str) -> Vec<ExportedSymbol> {
    let mut exports = Vec::new();
    let lines = LineIndex::new(cleaned);
    let bytes = cleaned.as_bytes();
    let mut pos = 0;
    while pos < bytes.len() {
        pos = skip_ws_and_semis(bytes, pos);
        if pos >= bytes.len() {
            break;
        }
        if let Some(after_offset) = strip_word_offset(cleaned, pos, "export") {
            pos = parse_jsts_export_at(cleaned, after_offset, &lines, &mut exports);
            continue;
        }
        let stmt_end = find_statement_line_end(cleaned, pos);
        extract_commonjs_exports(
            cleaned[pos..stmt_end].trim(),
            lines.line_of(pos),
            &mut exports,
        );
        pos = advance_past_terminator(bytes, stmt_end);
    }
    exports
}

fn skip_ws_and_semis(bytes: &[u8], mut pos: usize) -> usize {
    while pos < bytes.len() && (bytes[pos].is_ascii_whitespace() || bytes[pos] == b';') {
        pos += 1;
    }
    pos
}

fn advance_past_terminator(bytes: &[u8], end: usize) -> usize {
    if bytes.get(end).is_some_and(|&b| b == b';' || b == b'\n') {
        end + 1
    } else {
        end
    }
}

fn find_statement_line_end(cleaned: &str, start: usize) -> usize {
    let bytes = cleaned.as_bytes();
    let mut depth = DelimiterDepth::default();
    let mut idx = start;
    while idx < bytes.len() {
        let byte = bytes[idx];
        if byte == b'\n' {
            return idx;
        }
        if byte == b';' && depth.outer_delimiters_closed() {
            return idx;
        }
        update_outer_delimiters(&mut depth, byte);
        idx += 1;
    }
    bytes.len()
}

fn extract_commonjs_exports(trimmed: &str, line_no: u32, exports: &mut Vec<ExportedSymbol>) {
    if let Some(rest) = trimmed.strip_prefix("module.exports") {
        parse_commonjs_module_exports(rest, line_no, exports);
    } else if let Some(rest) = trimmed.strip_prefix("exports.")
        && let Some(ident) = leading_ident(rest)
    {
        exports.push(ExportedSymbol {
            name: ident.to_owned(),
            line: line_no,
        });
    }
}

fn parse_jsts_export_at(
    cleaned: &str,
    offset: usize,
    lines: &LineIndex,
    exports: &mut Vec<ExportedSymbol>,
) -> usize {
    let bytes = cleaned.as_bytes();
    if strip_word_offset(cleaned, offset, "default").is_some() {
        exports.push(ExportedSymbol {
            name: "default".to_owned(),
            line: lines.line_of(offset),
        });
        return advance_past_terminator(bytes, find_statement_line_end(cleaned, offset));
    }
    if let Some(after_star) = jsts_star_reexport_offset(cleaned, offset) {
        if let Some(after_as) = strip_word_offset(cleaned, after_star, "as")
            && let Some(ident) = leading_ident(&cleaned[after_as..])
        {
            exports.push(ExportedSymbol {
                name: ident.to_owned(),
                line: lines.line_of(after_as),
            });
        }
        return advance_past_terminator(bytes, find_statement_line_end(cleaned, after_star));
    }
    if let Some(open_offset) = jsts_export_brace_open(cleaned, offset) {
        return parse_jsts_export_braces_at(cleaned, open_offset, lines, exports);
    }
    parse_jsts_decl_export_at(cleaned, offset, lines, exports)
}

fn jsts_star_reexport_offset(cleaned: &str, offset: usize) -> Option<usize> {
    let after_type = strip_word_offset(cleaned, offset, "type").unwrap_or(offset);
    let after_star = cleaned[after_type..].strip_prefix('*')?.trim_start();
    Some(cleaned.len() - after_star.len())
}

fn jsts_export_brace_open(cleaned: &str, offset: usize) -> Option<usize> {
    if cleaned[offset..].starts_with('{') {
        return Some(offset);
    }
    let after_type = strip_word_offset(cleaned, offset, "type")?;
    cleaned[after_type..].starts_with('{').then_some(after_type)
}

fn parse_jsts_export_braces_at(
    cleaned: &str,
    open_offset: usize,
    lines: &LineIndex,
    exports: &mut Vec<ExportedSymbol>,
) -> usize {
    let close_offset = find_matching_delimiter(&cleaned[open_offset..], b'{', b'}')
        .map_or(cleaned.len(), |rel| open_offset + rel);
    let body_start = open_offset + 1;
    let body = &cleaned[body_start..close_offset];
    for (rel_start, item) in split_top_level_spans(body, b',') {
        if let Some((name, name_offset)) = parse_export_specifier_at(item, body_start + rel_start) {
            exports.push(ExportedSymbol {
                name,
                line: lines.line_of(name_offset),
            });
        }
    }
    let after_close = (close_offset + 1).min(cleaned.len());
    advance_past_terminator(
        cleaned.as_bytes(),
        find_statement_line_end(cleaned, after_close),
    )
}

fn parse_jsts_decl_export_at(
    cleaned: &str,
    mut offset: usize,
    lines: &LineIndex,
    exports: &mut Vec<ExportedSymbol>,
) -> usize {
    let bytes = cleaned.as_bytes();
    while let Some(next) = strip_word_offset(cleaned, offset, "declare")
        .or_else(|| strip_word_offset(cleaned, offset, "async"))
        .or_else(|| strip_word_offset(cleaned, offset, "abstract"))
    {
        offset = next;
    }
    if let Some(after_const) = strip_word_offset(cleaned, offset, "const") {
        if let Some(after_enum) = strip_word_offset(cleaned, after_const, "enum") {
            return emit_leading_decl_ident(cleaned, after_enum, lines, exports);
        }
        return parse_jsts_var_decl_at(cleaned, after_const, lines, exports);
    }
    if let Some(after_var) = strip_word_offset(cleaned, offset, "let")
        .or_else(|| strip_word_offset(cleaned, offset, "var"))
    {
        return parse_jsts_var_decl_at(cleaned, after_var, lines, exports);
    }
    if let Some(after_fn) = strip_word_offset(cleaned, offset, "function") {
        let after_star = cleaned[after_fn..].trim_start_matches('*').trim_start();
        let ident_offset = cleaned.len() - after_star.len();
        return emit_leading_decl_ident(cleaned, ident_offset, lines, exports);
    }
    let Some(after_kw) = strip_word_offset(cleaned, offset, "class")
        .or_else(|| strip_word_offset(cleaned, offset, "type"))
        .or_else(|| strip_word_offset(cleaned, offset, "interface"))
        .or_else(|| strip_word_offset(cleaned, offset, "enum"))
    else {
        return advance_past_terminator(bytes, find_statement_line_end(cleaned, offset));
    };
    emit_leading_decl_ident(cleaned, after_kw, lines, exports)
}

fn emit_leading_decl_ident(
    cleaned: &str,
    ident_offset: usize,
    lines: &LineIndex,
    exports: &mut Vec<ExportedSymbol>,
) -> usize {
    if let Some(name) = leading_ident(&cleaned[ident_offset..]) {
        exports.push(ExportedSymbol {
            name: name.to_owned(),
            line: lines.line_of(ident_offset),
        });
    }
    advance_past_terminator(
        cleaned.as_bytes(),
        find_statement_line_end(cleaned, ident_offset),
    )
}

fn parse_jsts_var_decl_at(
    cleaned: &str,
    decl_start: usize,
    lines: &LineIndex,
    exports: &mut Vec<ExportedSymbol>,
) -> usize {
    let decl_end = find_jsts_var_decl_end(cleaned, decl_start);
    parse_jsts_var_declarators_at(&cleaned[decl_start..decl_end], decl_start, lines, exports);
    advance_past_terminator(cleaned.as_bytes(), decl_end)
}

fn find_jsts_var_decl_end(cleaned: &str, start: usize) -> usize {
    let bytes = cleaned.as_bytes();
    let mut depth = DelimiterDepth::default();
    let mut idx = start;
    while idx < bytes.len() {
        let byte = bytes[idx];
        if byte == b'\n' && starts_top_level_export(bytes, idx + 1) {
            return idx;
        }
        if depth.update_at(bytes, idx) {
            idx += 1;
            continue;
        }
        if depth.outer_delimiters_closed() && byte == b';' {
            return idx;
        }
        if depth.is_top_level()
            && byte == b'\n'
            && !var_decl_continues_across_newline(bytes, start, idx)
        {
            return idx;
        }
        idx += 1;
    }
    bytes.len()
}

fn starts_top_level_export(bytes: &[u8], pos: usize) -> bool {
    bytes.get(pos..pos + 6) == Some(b"export")
        && bytes
            .get(pos + 6)
            .is_some_and(|&byte| byte.is_ascii_whitespace() || byte == b'{' || byte == b'*')
}

fn var_decl_continues_across_newline(bytes: &[u8], decl_start: usize, nl_idx: usize) -> bool {
    let line_start = bytes[decl_start..nl_idx]
        .iter()
        .rposition(|&b| b == b'\n')
        .map_or(decl_start, |rel| decl_start + rel + 1);
    let Some(last_rel) = bytes[line_start..nl_idx]
        .iter()
        .rposition(|b| !b.is_ascii_whitespace())
    else {
        return true;
    };
    if is_line_continuation_byte(bytes, line_start + last_rel) {
        return true;
    }
    bytes[nl_idx + 1..]
        .iter()
        .find(|b| !b.is_ascii_whitespace())
        .copied()
        == Some(b',')
}

fn is_line_continuation_byte(bytes: &[u8], idx: usize) -> bool {
    let byte = bytes[idx];
    if matches!(byte, b',' | b'=' | b':' | b'?' | b'*' | b'/' | b'|' | b'&') {
        return true;
    }
    if matches!(byte, b'+' | b'-') {
        return idx == 0 || bytes[idx - 1] != byte;
    }
    byte == b'>' && idx > 0 && bytes[idx - 1] == b'='
}

fn parse_jsts_var_declarators_at(
    text: &str,
    base_offset: usize,
    lines: &LineIndex,
    out: &mut Vec<ExportedSymbol>,
) {
    for (rel_start, declarator) in split_top_level_spans(text, b',') {
        parse_binding_pattern_at(declarator, base_offset + rel_start, lines, out);
    }
}

fn parse_binding_pattern_at(
    text: &str,
    base_offset: usize,
    lines: &LineIndex,
    out: &mut Vec<ExportedSymbol>,
) {
    let trimmed = text.trim_start();
    let offset = base_offset + (text.len() - trimmed.len());
    if trimmed.starts_with('{') {
        parse_object_binding_at(trimmed, offset, lines, out);
        return;
    }
    if trimmed.starts_with('[') {
        parse_array_binding_at(trimmed, offset, lines, out);
        return;
    }
    if let Some(ident) = leading_ident(trimmed) {
        out.push(ExportedSymbol {
            name: ident.to_owned(),
            line: lines.line_of(offset),
        });
    }
}

fn for_each_binding_item_at(
    trimmed: &str,
    base_offset: usize,
    open: u8,
    close: u8,
    mut visit: impl FnMut(&str, usize),
) {
    let Some(end) = find_matching_delimiter(trimmed, open, close) else {
        return;
    };
    for (rel_start, element) in split_top_level_spans(&trimmed[1..end], b',') {
        let item = element.trim();
        if !item.is_empty() {
            let leading_ws = element.len() - element.trim_start().len();
            visit(item, base_offset + 1 + rel_start + leading_ws);
        }
    }
}

fn parse_object_binding_at(
    trimmed: &str,
    base_offset: usize,
    lines: &LineIndex,
    out: &mut Vec<ExportedSymbol>,
) {
    for_each_binding_item_at(trimmed, base_offset, b'{', b'}', |item, item_offset| {
        if let Some(rest) = item.strip_prefix("...") {
            parse_binding_pattern_at(rest, item_offset + 3, lines, out);
        } else if let Some(colon_idx) = find_top_level_colon_before_eq(item) {
            parse_binding_pattern_at(
                &item[colon_idx + 1..],
                item_offset + colon_idx + 1,
                lines,
                out,
            );
        } else if let Some(ident) = leading_ident(item) {
            out.push(ExportedSymbol {
                name: ident.to_owned(),
                line: lines.line_of(item_offset),
            });
        }
    });
}

fn parse_array_binding_at(
    trimmed: &str,
    base_offset: usize,
    lines: &LineIndex,
    out: &mut Vec<ExportedSymbol>,
) {
    for_each_binding_item_at(trimmed, base_offset, b'[', b']', |item, item_offset| {
        if let Some(rest) = item.strip_prefix("...") {
            parse_binding_pattern_at(rest, item_offset + 3, lines, out);
        } else {
            parse_binding_pattern_at(item, item_offset, lines, out);
        }
    });
}

#[derive(Default)]
struct DelimiterDepth {
    braces: usize,
    parens: usize,
    brackets: usize,
    angles: usize,
    no_gt_until: usize,
}

impl DelimiterDepth {
    fn update_at(&mut self, bytes: &[u8], idx: usize) -> bool {
        match bytes[idx] {
            b'{' => self.braces += 1,
            b'}' => self.braces = self.braces.saturating_sub(1),
            b'(' => self.parens += 1,
            b')' => self.parens = self.parens.saturating_sub(1),
            b'[' => self.brackets += 1,
            b']' => self.brackets = self.brackets.saturating_sub(1),
            b'<' | b'>' => return self.update_angle(bytes, idx),
            _ => return false,
        }
        true
    }

    fn update_angle(&mut self, bytes: &[u8], idx: usize) -> bool {
        if !self.outer_delimiters_closed() {
            return false;
        }
        if bytes[idx] == b'<'
            && !is_angle_lt_operator(bytes, idx)
            && self.has_matching_angle_close(bytes, idx)
        {
            self.angles += 1;
            return true;
        }
        if bytes[idx] == b'>' && self.angles > 0 && !is_angle_gt_operator(bytes, idx) {
            self.angles -= 1;
            return true;
        }
        false
    }

    fn has_matching_angle_close(&mut self, bytes: &[u8], start: usize) -> bool {
        if start < self.no_gt_until {
            return false;
        }
        let mut inner = DelimiterDepth::default();
        let mut angles = 1usize;
        let mut saw_gt = false;
        for idx in (start + 1)..bytes.len() {
            match step_angle_probe(bytes, idx, &mut inner, &mut angles, &mut saw_gt) {
                AngleProbeStep::Matched => return true,
                AngleProbeStep::Stopped => {
                    self.record_no_gt(saw_gt, idx);
                    return false;
                }
                AngleProbeStep::Continue => {}
            }
        }
        self.record_no_gt(saw_gt, bytes.len());
        false
    }

    fn record_no_gt(&mut self, saw_gt: bool, limit: usize) {
        if !saw_gt {
            self.no_gt_until = limit;
        }
    }

    fn outer_delimiters_closed(&self) -> bool {
        self.braces == 0 && self.parens == 0 && self.brackets == 0
    }

    fn is_top_level(&self) -> bool {
        self.outer_delimiters_closed() && self.angles == 0
    }
}

enum AngleProbeStep {
    Matched,
    Stopped,
    Continue,
}

fn step_angle_probe(
    bytes: &[u8],
    idx: usize,
    inner: &mut DelimiterDepth,
    angles: &mut usize,
    saw_gt: &mut bool,
) -> AngleProbeStep {
    let byte = bytes[idx];
    if !inner.outer_delimiters_closed() {
        update_outer_delimiters(inner, byte);
        return AngleProbeStep::Continue;
    }
    if is_angle_stop_token(bytes, idx) {
        return AngleProbeStep::Stopped;
    }
    if byte == b'<' && !is_angle_lt_operator(bytes, idx) {
        *angles += 1;
        return AngleProbeStep::Continue;
    }
    if byte == b'>' && !is_angle_gt_operator(bytes, idx) {
        *saw_gt = true;
        *angles -= 1;
        return if *angles == 0 {
            AngleProbeStep::Matched
        } else {
            AngleProbeStep::Continue
        };
    }
    update_outer_delimiters(inner, byte);
    AngleProbeStep::Continue
}

fn update_outer_delimiters(depth: &mut DelimiterDepth, byte: u8) {
    match byte {
        b'{' => depth.braces += 1,
        b'}' => depth.braces = depth.braces.saturating_sub(1),
        b'(' => depth.parens += 1,
        b')' => depth.parens = depth.parens.saturating_sub(1),
        b'[' => depth.brackets += 1,
        b']' => depth.brackets = depth.brackets.saturating_sub(1),
        _ => {}
    }
}

fn is_angle_stop_token(bytes: &[u8], idx: usize) -> bool {
    match bytes[idx] {
        b';' => true,
        b'\n' => starts_top_level_export(bytes, idx + 1),
        b'&' => bytes.get(idx + 1) == Some(&b'&'),
        b'|' => bytes.get(idx + 1) == Some(&b'|'),
        _ => false,
    }
}

fn is_angle_lt_operator(bytes: &[u8], idx: usize) -> bool {
    let next = bytes.get(idx + 1).copied();
    let prev = idx.checked_sub(1).map(|i| bytes[i]);
    if matches!(next, Some(b'=' | b'<')) || prev == Some(b'<') {
        return true;
    }
    prev.is_some_and(|b| b.is_ascii_whitespace()) && next.is_some_and(|b| b == b' ' || b == b'\t')
}

fn is_angle_gt_operator(bytes: &[u8], idx: usize) -> bool {
    let prev = idx.checked_sub(1).map(|i| bytes[i]);
    let next = bytes.get(idx + 1).copied();
    prev == Some(b'=') || next == Some(b'=')
}

fn split_top_level_spans(text: &str, separator: u8) -> Vec<(usize, &str)> {
    let bytes = text.as_bytes();
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut depth = DelimiterDepth::default();
    for idx in 0..bytes.len() {
        if !depth.update_at(bytes, idx) && bytes[idx] == separator && depth.is_top_level() {
            parts.push((start, &text[start..idx]));
            start = idx + 1;
        }
    }
    parts.push((start, &text[start..]));
    parts
}

fn find_matching_delimiter(text: &str, open: u8, close: u8) -> Option<usize> {
    let mut depth = 0usize;
    for (idx, &byte) in text.as_bytes().iter().enumerate() {
        if byte == open {
            depth += 1;
        } else if byte == close {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(idx);
            }
        }
    }
    None
}

fn find_top_level_colon_before_eq(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = DelimiterDepth::default();
    for idx in 0..bytes.len() {
        if depth.update_at(bytes, idx) || !depth.is_top_level() {
            continue;
        }
        if bytes[idx] == b':' {
            return Some(idx);
        }
        if bytes[idx] == b'=' {
            return None;
        }
    }
    None
}

fn parse_export_specifier_at(raw: &str, raw_offset: usize) -> Option<(String, usize)> {
    let trimmed = raw.trim_start();
    let trimmed_offset = raw_offset + (raw.len() - trimmed.len());
    let (body, body_offset) = match strip_word(trimmed, "type") {
        Some(rest) => (rest, trimmed_offset + (trimmed.len() - rest.len())),
        None => (trimmed, trimmed_offset),
    };
    let body = body.trim_end();
    if body.is_empty() {
        return None;
    }
    let parts: Vec<&str> = body.split_whitespace().collect();
    match parts.as_slice() {
        [name] => leading_ident(name).map(|ident| (ident.to_owned(), body_offset)),
        [_, "as", alias] => {
            let alias_rel = body.rfind(alias).unwrap_or(0);
            leading_ident(alias).map(|ident| (ident.to_owned(), body_offset + alias_rel))
        }
        _ => None,
    }
}

fn strip_word_offset(text: &str, offset: usize, word: &str) -> Option<usize> {
    let rest = strip_word(&text[offset..], word)?;
    Some(text.len() - rest.len())
}

fn parse_commonjs_module_exports(rest: &str, line_no: u32, exports: &mut Vec<ExportedSymbol>) {
    let trimmed = rest.trim_start();
    if let Some(after_dot) = trimmed.strip_prefix('.') {
        if let Some(ident) = leading_ident(after_dot) {
            exports.push(ExportedSymbol {
                name: ident.to_owned(),
                line: line_no,
            });
        }
    } else if trimmed.starts_with('=') {
        exports.push(ExportedSymbol {
            name: "default".to_owned(),
            line: line_no,
        });
    }
}

struct KeywordExportSpec {
    require_unindented: bool,
    required_prefix: Option<&'static str>,
    reject_paren_after_prefix: bool,
    modifiers: &'static [&'static str],
    keywords: &'static [&'static str],
    accept_ident: fn(&str) -> bool,
}

fn accept_any_ident(_: &str) -> bool {
    true
}

fn accept_uppercase_ident(ident: &str) -> bool {
    ident.starts_with(|c: char| c.is_ascii_uppercase())
}

fn accept_public_dart_ident(ident: &str) -> bool {
    !ident.starts_with('_')
}

fn strip_any_word<'a>(text: &'a str, words: &[&str]) -> Option<&'a str> {
    words.iter().find_map(|word| strip_word(text, word))
}

fn strip_required_prefix<'a>(trimmed: &'a str, spec: &KeywordExportSpec) -> Option<&'a str> {
    let Some(prefix) = spec.required_prefix else {
        return Some(trimmed);
    };
    let after = strip_word(trimmed, prefix)?;
    if spec.reject_paren_after_prefix && after.starts_with('(') {
        return None;
    }
    Some(after)
}

fn extract_keyword_exports(cleaned: &str, spec: &KeywordExportSpec) -> Vec<ExportedSymbol> {
    let mut exports = Vec::new();
    for (index, line) in cleaned.lines().enumerate() {
        if spec.require_unindented && line.starts_with([' ', '\t']) {
            continue;
        }
        let Some(mut rest) = strip_required_prefix(line.trim(), spec) else {
            continue;
        };
        while let Some(next) = strip_any_word(rest, spec.modifiers) {
            rest = next;
        }
        if let Some(after_kw) = strip_any_word(rest, spec.keywords)
            && let Some(ident) = leading_ident(after_kw)
            && (spec.accept_ident)(ident)
        {
            exports.push(ExportedSymbol {
                name: ident.to_owned(),
                line: (index + 1) as u32,
            });
        }
    }
    exports
}

const RUST_EXPORTS: KeywordExportSpec = KeywordExportSpec {
    require_unindented: false,
    required_prefix: Some("pub"),
    reject_paren_after_prefix: true,
    modifiers: &["async", "unsafe", "const"],
    keywords: &["fn", "struct", "enum", "trait", "type", "static", "mod"],
    accept_ident: accept_any_ident,
};

const PYTHON_EXPORTS: KeywordExportSpec = KeywordExportSpec {
    require_unindented: true,
    required_prefix: None,
    reject_paren_after_prefix: false,
    modifiers: &["async"],
    keywords: &["def", "class"],
    accept_ident: accept_any_ident,
};

const GO_EXPORTS: KeywordExportSpec = KeywordExportSpec {
    require_unindented: true,
    required_prefix: None,
    reject_paren_after_prefix: false,
    modifiers: &[],
    keywords: &["func", "type", "var", "const"],
    accept_ident: accept_uppercase_ident,
};

const PHP_EXPORTS: KeywordExportSpec = KeywordExportSpec {
    require_unindented: false,
    required_prefix: None,
    reject_paren_after_prefix: false,
    modifiers: &["public", "final", "abstract", "readonly", "static"],
    keywords: &["function", "class", "interface", "trait", "enum"],
    accept_ident: accept_any_ident,
};

const DART_EXPORTS: KeywordExportSpec = KeywordExportSpec {
    require_unindented: true,
    required_prefix: None,
    reject_paren_after_prefix: false,
    modifiers: &["abstract", "sealed", "base", "final", "interface"],
    keywords: &["class", "mixin", "enum", "extension", "typedef"],
    accept_ident: accept_public_dart_ident,
};

const CSHARP_EXPORTS: KeywordExportSpec = KeywordExportSpec {
    require_unindented: false,
    required_prefix: Some("public"),
    reject_paren_after_prefix: false,
    modifiers: &[
        "static", "abstract", "sealed", "partial", "readonly", "async",
    ],
    keywords: &["class", "struct", "interface", "enum", "record"],
    accept_ident: accept_any_ident,
};

fn extract_rust_exports(cleaned: &str) -> Vec<ExportedSymbol> {
    extract_keyword_exports(cleaned, &RUST_EXPORTS)
}

fn extract_python_exports(raw_source: &str, cleaned: &str) -> Vec<ExportedSymbol> {
    let dunder_all = extract_python_dunder_all(raw_source, cleaned);
    if !dunder_all.is_empty() {
        return dunder_all;
    }
    extract_keyword_exports(cleaned, &PYTHON_EXPORTS)
}

fn dunder_all_rhs_offset(cleaned_line: &str) -> Option<usize> {
    if cleaned_line.starts_with([' ', '\t']) {
        return None;
    }
    let rest = strip_word(cleaned_line, "__all__")?;
    let rest_offset = cleaned_line.len() - rest.len();
    if let Some(after_eq) = rest.strip_prefix('=') {
        return (!after_eq.starts_with('=')).then_some(rest_offset + 1);
    }
    if let Some(after_colon) = rest.strip_prefix(':')
        && let Some(eq_index) = after_colon.find('=')
        && !after_colon[eq_index + 1..].starts_with('=')
    {
        return Some(rest_offset + 1 + eq_index + 1);
    }
    None
}

fn collect_dunder_all_entries(
    raw_lines: &[&str],
    cleaned_lines: &[&str],
    start_index: usize,
    rhs_offset: usize,
) -> Vec<ExportedSymbol> {
    let mut exports = Vec::new();
    let opening_rhs = &cleaned_lines[start_index][rhs_offset..];
    let opened_sequence = opening_rhs.contains('[') || opening_rhs.contains('(');
    let line_count = raw_lines.len().min(cleaned_lines.len());
    for index in start_index..line_count {
        let (raw_segment, cleaned_segment) = if index == start_index {
            (
                raw_lines[index].get(rhs_offset..).unwrap_or(""),
                &cleaned_lines[index][rhs_offset..],
            )
        } else {
            (raw_lines[index], cleaned_lines[index])
        };
        extract_quoted_names(raw_segment, (index + 1) as u32, &mut exports);
        if !opened_sequence || cleaned_segment.contains(']') || cleaned_segment.contains(')') {
            break;
        }
    }
    exports
}

fn extract_python_dunder_all(raw_source: &str, cleaned: &str) -> Vec<ExportedSymbol> {
    let raw_lines: Vec<&str> = raw_source.lines().collect();
    let cleaned_lines: Vec<&str> = cleaned.lines().collect();
    let line_count = raw_lines.len().min(cleaned_lines.len());
    for index in 0..line_count {
        if let Some(rhs_offset) = dunder_all_rhs_offset(cleaned_lines[index]) {
            return collect_dunder_all_entries(&raw_lines, &cleaned_lines, index, rhs_offset);
        }
    }
    Vec::new()
}

fn scan_quoted_string_end(bytes: &[u8], start: usize, quote: u8) -> Option<usize> {
    let mut index = start;
    while index < bytes.len() {
        if bytes[index] == quote {
            return Some(index);
        }
        index += if bytes[index] == b'\\' && index + 1 < bytes.len() {
            2
        } else {
            1
        };
    }
    None
}

fn extract_quoted_names(line: &str, line_no: u32, out: &mut Vec<ExportedSymbol>) {
    let bytes = line.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'#' {
            break;
        }
        if !matches!(byte, b'"' | b'\'') {
            index += 1;
            continue;
        }
        let start = index + 1;
        let Some(end) = scan_quoted_string_end(bytes, start, byte) else {
            break;
        };
        let name = &line[start..end];
        if !name.is_empty() {
            out.push(ExportedSymbol {
                name: name.to_owned(),
                line: line_no,
            });
        }
        index = end + 1;
    }
}

fn extract_go_exports(cleaned: &str) -> Vec<ExportedSymbol> {
    extract_keyword_exports(cleaned, &GO_EXPORTS)
}

fn extract_php_exports(cleaned: &str) -> Vec<ExportedSymbol> {
    extract_keyword_exports(cleaned, &PHP_EXPORTS)
}

fn extract_dart_exports(cleaned: &str) -> Vec<ExportedSymbol> {
    extract_keyword_exports(cleaned, &DART_EXPORTS)
}

fn extract_csharp_exports(cleaned: &str) -> Vec<ExportedSymbol> {
    extract_keyword_exports(cleaned, &CSHARP_EXPORTS)
}

fn strip_word<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let rest = text.strip_prefix(word)?;
    if rest.starts_with(|c: char| is_ident_char(c)) {
        return None;
    }
    Some(rest.trim_start())
}

fn leading_ident(text: &str) -> Option<&str> {
    let trimmed = text.trim_start();
    let first = trimmed.chars().next()?;
    if !(first.is_ascii_alphabetic() || first == '_' || first == '$') {
        return None;
    }
    let end = trimmed
        .char_indices()
        .find(|&(_, ch)| !is_ident_char(ch))
        .map_or(trimmed.len(), |(idx, _)| idx);
    Some(&trimmed[..end])
}

fn is_ident_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_' || ch == '$'
}
