use codeint_model::RepoPath;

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
    match path.extension()? {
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

fn strip_comments_and_strings(source: &str, language: ExportLanguage) -> String {
    let bytes = source.as_bytes();
    let c_comments = language != ExportLanguage::Python;
    let hash_comments = matches!(language, ExportLanguage::Python | ExportLanguage::Php);
    let mut out = String::with_capacity(source.len());
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        if c_comments && byte == b'/' && bytes.get(index + 1) == Some(&b'/') {
            index = skip_to_newline(bytes, index + 2, &mut out);
        } else if c_comments && byte == b'/' && bytes.get(index + 1) == Some(&b'*') {
            index = skip_block_comment(bytes, index + 2, &mut out);
        } else if hash_comments && byte == b'#' {
            index = skip_to_newline(bytes, index + 1, &mut out);
        } else if language == ExportLanguage::Python
            && matches!(byte, b'"' | b'\'')
            && is_triple_quote(bytes, index, byte)
        {
            index = skip_triple_string(bytes, index, byte, &mut out);
        } else if language == ExportLanguage::Rust && byte == b'\'' {
            if let Some(next) = try_skip_rust_char_literal(source, index, &mut out) {
                index = next;
            } else {
                out.push('\'');
                index += 1;
            }
        } else if is_string_quote(byte, language) {
            index = skip_string(bytes, index, byte, &mut out);
        } else {
            let ch = source[index..].chars().next().unwrap_or(' ');
            out.push(ch);
            index += ch.len_utf8();
        }
    }
    out
}

fn is_string_quote(byte: u8, language: ExportLanguage) -> bool {
    match language {
        ExportLanguage::Rust => byte == b'"',
        ExportLanguage::Python => matches!(byte, b'"' | b'\''),
        _ => matches!(byte, b'"' | b'\'' | b'`'),
    }
}

fn is_triple_quote(bytes: &[u8], index: usize, quote: u8) -> bool {
    bytes.get(index) == Some(&quote)
        && bytes.get(index + 1) == Some(&quote)
        && bytes.get(index + 2) == Some(&quote)
}

fn skip_triple_string(bytes: &[u8], start: usize, quote: u8, out: &mut String) -> usize {
    out.push_str("   ");
    let mut index = start + 3;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'\\' && index + 1 < bytes.len() {
            out.push(' ');
            out.push(if bytes[index + 1] == b'\n' { '\n' } else { ' ' });
            index += 2;
            continue;
        }
        if is_triple_quote(bytes, index, quote) {
            out.push_str("   ");
            return index + 3;
        }
        out.push(if byte == b'\n' { '\n' } else { ' ' });
        index += 1;
    }
    index
}

fn try_skip_rust_char_literal(source: &str, start: usize, out: &mut String) -> Option<usize> {
    let bytes = source.as_bytes();
    let i = start + 1;
    if i >= bytes.len() {
        return None;
    }
    if bytes[i] == b'\\' {
        let escaped = source[i + 1..].chars().next()?;
        if escaped == '\n' {
            return None;
        }
        let mut cursor = i + 1 + escaped.len_utf8();
        while cursor < bytes.len() && cursor - start <= 12 {
            if bytes[cursor] == b'\'' {
                for _ in start..=cursor {
                    out.push(' ');
                }
                return Some(cursor + 1);
            }
            if bytes[cursor] == b'\n' {
                return None;
            }
            cursor += 1;
        }
        return None;
    }
    let ch = source[i..].chars().next()?;
    if ch == '\n' || ch == '\'' {
        return None;
    }
    let after = i + ch.len_utf8();
    if bytes.get(after) == Some(&b'\'') {
        for _ in start..=after {
            out.push(' ');
        }
        return Some(after + 1);
    }
    None
}

fn skip_to_newline(bytes: &[u8], mut index: usize, out: &mut String) -> usize {
    while index < bytes.len() && bytes[index] != b'\n' {
        out.push(' ');
        index += 1;
    }
    index
}

fn skip_block_comment(bytes: &[u8], mut index: usize, out: &mut String) -> usize {
    out.push_str("  ");
    while index < bytes.len() {
        if bytes[index] == b'*' && bytes.get(index + 1) == Some(&b'/') {
            out.push_str("  ");
            return index + 2;
        }
        out.push(if bytes[index] == b'\n' { '\n' } else { ' ' });
        index += 1;
    }
    index
}

fn skip_string(bytes: &[u8], start: usize, quote: u8, out: &mut String) -> usize {
    out.push(' ');
    let mut index = start + 1;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'\\' && index + 1 < bytes.len() {
            out.push(' ');
            out.push(if bytes[index + 1] == b'\n' { '\n' } else { ' ' });
            index += 2;
            continue;
        }
        if byte == quote {
            out.push(' ');
            return index + 1;
        }
        out.push(if byte == b'\n' { '\n' } else { ' ' });
        index += 1;
    }
    index
}

fn extract_jsts_exports(cleaned: &str) -> Vec<ExportedSymbol> {
    let mut exports = Vec::new();
    let lines: Vec<&str> = cleaned.lines().collect();
    let mut index = 0;
    while index < lines.len() {
        index = extract_jsts_line_exports(&lines, index, &mut exports);
    }
    exports
}

fn extract_jsts_line_exports(
    lines: &[&str],
    index: usize,
    exports: &mut Vec<ExportedSymbol>,
) -> usize {
    let line_no = (index + 1) as u32;
    for statement in split_top_level(lines[index], b';') {
        let trimmed = statement.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = strip_word(trimmed, "export") {
            if let Some(multiline_next) =
                parse_jsts_export_statement(lines, index, rest, line_no, exports)
            {
                return multiline_next;
            }
            continue;
        }
        extract_commonjs_exports(trimmed, line_no, exports);
    }
    index + 1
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

fn parse_jsts_export_statement(
    lines: &[&str],
    start: usize,
    rest: &str,
    line_no: u32,
    exports: &mut Vec<ExportedSymbol>,
) -> Option<usize> {
    if strip_word(rest, "default").is_some() {
        exports.push(ExportedSymbol {
            name: "default".to_owned(),
            line: line_no,
        });
        return None;
    }
    if rest.starts_with('{') || rest.starts_with("type {") {
        if let Some(open) = rest.find('{')
            && let Some(close) = find_matching_delimiter(&rest[open..], b'{', b'}')
        {
            for item in rest[open + 1..open + close].split(',') {
                if let Some(name) = parse_export_specifier(item) {
                    exports.push(ExportedSymbol {
                        name,
                        line: line_no,
                    });
                }
            }
            return None;
        }
        return Some(parse_jsts_export_braces(lines, start, exports));
    }
    for name in parse_jsts_decl_export(rest) {
        exports.push(ExportedSymbol {
            name,
            line: line_no,
        });
    }
    None
}

fn parse_jsts_decl_export(mut rest: &str) -> Vec<String> {
    while let Some(next) = strip_word(rest, "declare")
        .or_else(|| strip_word(rest, "async"))
        .or_else(|| strip_word(rest, "abstract"))
    {
        rest = next;
    }
    if let Some(after_var) = strip_word(rest, "const")
        .or_else(|| strip_word(rest, "let"))
        .or_else(|| strip_word(rest, "var"))
    {
        return parse_jsts_var_declarators(after_var);
    }
    let Some(after_kw) = strip_word(rest, "function")
        .or_else(|| strip_word(rest, "class"))
        .or_else(|| strip_word(rest, "type"))
        .or_else(|| strip_word(rest, "interface"))
        .or_else(|| strip_word(rest, "enum"))
    else {
        return Vec::new();
    };
    let after_star = after_kw.trim_start_matches('*').trim_start();
    leading_ident(after_star)
        .map(|name| vec![name.to_owned()])
        .unwrap_or_default()
}

fn parse_jsts_var_declarators(text: &str) -> Vec<String> {
    let mut names = Vec::new();
    for declarator in split_top_level(text, b',') {
        parse_binding_pattern(declarator, &mut names);
    }
    names
}

fn parse_binding_pattern(text: &str, out: &mut Vec<String>) {
    let trimmed = text.trim_start();
    if trimmed.starts_with('{') {
        parse_object_binding(trimmed, out);
        return;
    }
    if trimmed.starts_with('[') {
        parse_array_binding(trimmed, out);
        return;
    }
    if let Some(ident) = leading_ident(trimmed) {
        out.push(ident.to_owned());
    }
}

fn for_each_binding_item(trimmed: &str, open: u8, close: u8, mut visit: impl FnMut(&str)) {
    let Some(end) = find_matching_delimiter(trimmed, open, close) else {
        return;
    };
    for element in split_top_level(&trimmed[1..end], b',') {
        let item = element.trim();
        if !item.is_empty() {
            visit(item);
        }
    }
}

fn parse_object_binding(trimmed: &str, out: &mut Vec<String>) {
    for_each_binding_item(trimmed, b'{', b'}', |item| {
        if let Some(rest) = item.strip_prefix("...") {
            parse_binding_pattern(rest, out);
        } else if let Some(colon_idx) = find_top_level_colon_before_eq(item) {
            parse_binding_pattern(&item[colon_idx + 1..], out);
        } else if let Some(ident) = leading_ident(item) {
            out.push(ident.to_owned());
        }
    });
}

fn parse_array_binding(trimmed: &str, out: &mut Vec<String>) {
    for_each_binding_item(trimmed, b'[', b']', |item| {
        parse_binding_pattern(item.strip_prefix("...").unwrap_or(item), out);
    });
}

#[derive(Default)]
struct DelimiterDepth {
    braces: usize,
    parens: usize,
    brackets: usize,
}

impl DelimiterDepth {
    fn update(&mut self, byte: u8) -> bool {
        match byte {
            b'{' => self.braces += 1,
            b'}' => self.braces = self.braces.saturating_sub(1),
            b'(' => self.parens += 1,
            b')' => self.parens = self.parens.saturating_sub(1),
            b'[' => self.brackets += 1,
            b']' => self.brackets = self.brackets.saturating_sub(1),
            _ => return false,
        }
        true
    }

    fn is_top_level(&self) -> bool {
        self.braces == 0 && self.parens == 0 && self.brackets == 0
    }
}

fn split_top_level(text: &str, separator: u8) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut depth = DelimiterDepth::default();
    for (idx, &byte) in text.as_bytes().iter().enumerate() {
        if !depth.update(byte) && byte == separator && depth.is_top_level() {
            parts.push(&text[start..idx]);
            start = idx + 1;
        }
    }
    parts.push(&text[start..]);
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
    let mut depth = DelimiterDepth::default();
    for (idx, &byte) in text.as_bytes().iter().enumerate() {
        if depth.update(byte) || !depth.is_top_level() {
            continue;
        }
        if byte == b':' {
            return Some(idx);
        }
        if byte == b'=' {
            return None;
        }
    }
    None
}

fn parse_jsts_export_braces(
    lines: &[&str],
    start: usize,
    exports: &mut Vec<ExportedSymbol>,
) -> usize {
    let mut index = start;
    while index < lines.len() {
        let line_no = (index + 1) as u32;
        let segment = lines[index];
        let after_open = if index == start {
            segment.split_once('{').map_or("", |(_, right)| right)
        } else {
            segment
        };
        let (inside, closed) = match after_open.split_once('}') {
            Some((left, _)) => (left, true),
            None => (after_open, false),
        };
        for item in inside.split(',') {
            if let Some(name) = parse_export_specifier(item) {
                exports.push(ExportedSymbol {
                    name,
                    line: line_no,
                });
            }
        }
        index += 1;
        if closed {
            break;
        }
    }
    index
}

fn parse_export_specifier(raw: &str) -> Option<String> {
    let trimmed = strip_word(raw.trim(), "type").unwrap_or_else(|| raw.trim());
    if trimmed.is_empty() {
        return None;
    }
    let parts: Vec<&str> = trimmed.split_whitespace().collect();
    match parts.as_slice() {
        [name] => leading_ident(name).map(str::to_owned),
        [_, "as", alias] => leading_ident(alias).map(str::to_owned),
        _ => None,
    }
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

fn extract_python_dunder_all(raw_source: &str, cleaned: &str) -> Vec<ExportedSymbol> {
    let mut exports = Vec::new();
    let raw_lines: Vec<&str> = raw_source.lines().collect();
    let cleaned_lines: Vec<&str> = cleaned.lines().collect();
    let line_count = raw_lines.len().min(cleaned_lines.len());
    let mut index = 0;
    while index < line_count {
        if let Some(rhs_offset) = dunder_all_rhs_offset(cleaned_lines[index]) {
            let start_index = index;
            let opening_rhs = &cleaned_lines[index][rhs_offset..];
            let opened_sequence = opening_rhs.contains('[') || opening_rhs.contains('(');
            while index < line_count {
                let line_no = (index + 1) as u32;
                let (raw_segment, cleaned_segment) = if index == start_index {
                    (
                        raw_lines[index].get(rhs_offset..).unwrap_or(""),
                        &cleaned_lines[index][rhs_offset..],
                    )
                } else {
                    (raw_lines[index], cleaned_lines[index])
                };
                extract_quoted_names(raw_segment, line_no, &mut exports);
                if !opened_sequence
                    || cleaned_segment.contains(']')
                    || cleaned_segment.contains(')')
                {
                    return exports;
                }
                index += 1;
            }
            return exports;
        }
        index += 1;
    }
    exports
}

fn extract_quoted_names(line: &str, line_no: u32, out: &mut Vec<ExportedSymbol>) {
    let bytes = line.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'#' {
            break;
        }
        if matches!(bytes[index], b'"' | b'\'') {
            let quote = bytes[index];
            let start = index + 1;
            index = start;
            while index < bytes.len() && bytes[index] != quote {
                if bytes[index] == b'\\' && index + 1 < bytes.len() {
                    index += 2;
                    continue;
                }
                index += 1;
            }
            if index < bytes.len() {
                let name = &line[start..index];
                if !name.is_empty() {
                    out.push(ExportedSymbol {
                        name: name.to_owned(),
                        line: line_no,
                    });
                }
                index += 1;
            }
        } else {
            index += 1;
        }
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
