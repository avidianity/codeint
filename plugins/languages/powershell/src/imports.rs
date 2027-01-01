#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use codeint_model::language::{ImportEdge, ImportKind, ImportScope};

use crate::functions::{StmtState, build_matching_delims};
use crate::lexer::{self, PsToken, PsTokenKind};
use crate::manifest::{extract_module_specs, parse_value_from_tokens, unquote_ps_string};

const COMMON_VALUE_FLAGS: &[&str] = &[
    "-erroraction",
    "-ea",
    "-warningaction",
    "-wa",
    "-informationaction",
    "-infa",
    "-errorvariable",
    "-ev",
    "-warningvariable",
    "-wv",
    "-outvariable",
    "-ov",
    "-outbuffer",
    "-ob",
    "-pipelinevariable",
    "-pv",
];

const IMPORT_MODULE_VALUE_FLAGS: &[&str] = &[
    "-minimumversion",
    "-maximumversion",
    "-requiredversion",
    "-version",
    "-prefix",
    "-function",
    "-cmdlet",
    "-variable",
    "-alias",
    "-argumentlist",
    "-scope",
    "-pssession",
    "-cimsession",
    "-cimresourceuri",
    "-cimnamespace",
    "-assembly",
    "-moduleinfo",
];

const GCI_VALUE_FLAGS: &[&str] = &["-exclude", "-depth", "-attributes"];

pub(crate) struct ScannedImports {
    pub(crate) runtime: Vec<ImportEdge>,
    pub(crate) marked_indices: BTreeSet<usize>,
}

pub(crate) fn scan(tokens: &[PsToken], requires_directives: &[(u32, String)]) -> ScannedImports {
    let mut found: BTreeMap<String, ImportKind> = BTreeMap::new();
    let mut marked_indices = BTreeSet::new();
    let mut gci_globs = BTreeSet::new();
    let mut has_dynamic_dot_source = false;

    for (_, directive) in requires_directives {
        scan_requires_directive(directive, &mut found);
    }

    let match_close = build_matching_delims(tokens);
    let mut stmt_state = StmtState::new();
    let mut idx = 0usize;
    while idx < tokens.len() {
        if stmt_state.at_stmt_start {
            if let Some(next) = try_scan_stmt_import(
                tokens,
                &match_close,
                idx,
                &mut found,
                &mut marked_indices,
                &mut has_dynamic_dot_source,
            ) {
                idx = next;
                stmt_state = StmtState::new();
                continue;
            }
            if let Some(glob) = try_scan_get_child_item_glob(tokens, &match_close, idx) {
                gci_globs.insert(glob);
            }
        }
        stmt_state.advance(tokens, idx);
        idx += 1;
    }

    if has_dynamic_dot_source {
        for glob in gci_globs {
            record_import(&mut found, glob, ImportKind::Import);
        }
    }

    ScannedImports {
        runtime: found
            .into_iter()
            .map(|(specifier, kind)| ImportEdge {
                specifier,
                kind,
                scope: ImportScope::File,
            })
            .collect(),
        marked_indices,
    }
}

fn try_scan_stmt_import(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    idx: usize,
    found: &mut BTreeMap<String, ImportKind>,
    marked_indices: &mut BTreeSet<usize>,
    has_dynamic_dot_source: &mut bool,
) -> Option<usize> {
    try_scan_using_stmt(tokens, match_close, idx, found, marked_indices)
        .or_else(|| try_scan_export_module_member(tokens, match_close, idx, marked_indices))
        .or_else(|| try_scan_import_module(tokens, match_close, idx, found, marked_indices))
        .or_else(|| try_scan_dot_or_call(tokens, match_close, idx, found, has_dynamic_dot_source))
}

fn record_import(found: &mut BTreeMap<String, ImportKind>, specifier: String, kind: ImportKind) {
    let trimmed = specifier.trim();
    if trimmed.is_empty() {
        return;
    }
    found
        .entry(trimmed.to_owned())
        .and_modify(|existing| {
            if kind == ImportKind::Import {
                *existing = ImportKind::Import;
            }
        })
        .or_insert(kind);
}

fn scan_requires_directive(directive: &str, found: &mut BTreeMap<String, ImportKind>) {
    let Some(after) = directive
        .strip_prefix('#')
        .and_then(|rest| rest.get("requires".len()..))
    else {
        return;
    };
    let Ok(lexed) = lexer::scan(after) else {
        return;
    };
    let tokens = &lexed.tokens;
    let mut pos = 0usize;
    while pos < tokens.len() {
        if tokens[pos].is_dash_ci("-modules") || tokens[pos].is_dash_ci("-module") {
            pos = consume_requires_module_arg(tokens, pos, found);
        } else {
            pos += 1;
        }
    }
}

fn consume_requires_module_arg(
    tokens: &[PsToken],
    flag_idx: usize,
    found: &mut BTreeMap<String, ImportKind>,
) -> usize {
    let mut pos = flag_idx + 1;
    if pos < tokens.len() && tokens[pos].is_op(":") {
        pos += 1;
    }
    if let Ok(value) = parse_value_from_tokens(tokens, &mut pos) {
        record_module_specs(&value, ImportKind::Require, found);
    }
    pos
}

fn record_module_specs(
    value: &crate::manifest::Psd1Value,
    kind: ImportKind,
    found: &mut BTreeMap<String, ImportKind>,
) {
    for spec in extract_module_specs(value) {
        if let Some(normalized) = normalize_module_specifier(&spec.name) {
            record_import(found, normalized, kind);
        }
    }
}

fn try_scan_using_stmt(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    idx: usize,
    found: &mut BTreeMap<String, ImportKind>,
    marked_indices: &mut BTreeSet<usize>,
) -> Option<usize> {
    if !tokens[idx].is_word_ci("using") {
        return None;
    }
    let kind_tok = tokens.get(idx + 1)?;
    let is_module = kind_tok.is_word_ci("module");
    if !(is_module || kind_tok.is_word_ci("namespace") || kind_tok.is_word_ci("assembly")) {
        return None;
    }
    let stmt_end = find_statement_end(tokens, match_close, idx + 2);
    marked_indices.extend(idx..stmt_end);
    if is_module && idx + 2 < stmt_end {
        record_using_module_target(&tokens[idx + 2..stmt_end], found);
    }
    Some(stmt_end)
}

fn record_using_module_target(slice: &[PsToken], found: &mut BTreeMap<String, ImportKind>) {
    if slice[0].is_op("@{") {
        record_hashtable_module_specs(slice, found);
    } else if let Some(target) = extract_module_or_path_expr(slice) {
        record_import(found, target, ImportKind::Import);
    }
}

fn record_hashtable_module_specs(slice: &[PsToken], found: &mut BTreeMap<String, ImportKind>) {
    let mut cursor = 0usize;
    let Ok(value) = parse_value_from_tokens(slice, &mut cursor) else {
        return;
    };
    for spec in extract_module_specs(&value) {
        if let Some(norm) = normalize_module_specifier(&spec.name) {
            record_import(found, norm, ImportKind::Import);
        }
    }
}

fn try_scan_export_module_member(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    idx: usize,
    marked_indices: &mut BTreeSet<usize>,
) -> Option<usize> {
    if !tokens[idx].is_word_ci("export-modulemember") {
        return None;
    }
    let cmd_end = find_command_end(tokens, match_close, idx + 1);
    marked_indices.extend(idx..cmd_end);
    Some(cmd_end)
}

fn try_scan_import_module(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    idx: usize,
    found: &mut BTreeMap<String, ImportKind>,
    marked_indices: &mut BTreeSet<usize>,
) -> Option<usize> {
    if !(tokens[idx].is_word_ci("import-module") || tokens[idx].is_word_ci("ipmo")) {
        return None;
    }
    let cmd_end = find_command_end(tokens, match_close, idx + 1);
    marked_indices.extend(idx..cmd_end);

    let mut pos = idx + 1;
    let mut consumed_positional = false;
    while pos < cmd_end {
        if tokens[pos].kind == PsTokenKind::DashWord {
            pos = consume_import_module_flag(tokens, match_close, pos, cmd_end, found);
            continue;
        }
        let arg_end = find_arg_end(tokens, match_close, pos, cmd_end);
        if !consumed_positional {
            consumed_positional = true;
            extract_import_targets(&tokens[pos..arg_end], found);
        }
        pos = arg_end;
    }
    Some(cmd_end)
}

fn consume_import_module_flag(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    flag_idx: usize,
    cmd_end: usize,
    found: &mut BTreeMap<String, ImportKind>,
) -> usize {
    let lower = tokens[flag_idx].text.to_ascii_lowercase();
    let is_name_flag = lower == "-name" || lower == "-fullyqualifiedname";
    let mut pos = flag_idx + 1;
    if pos < cmd_end && tokens[pos].is_op(":") {
        pos += 1;
        if is_name_flag {
            let arg_end = find_arg_end(tokens, match_close, pos, cmd_end);
            extract_import_targets(&tokens[pos..arg_end], found);
            return arg_end;
        }
        return advance_single_arg_token(match_close, pos, cmd_end);
    }
    if is_name_flag {
        let arg_end = find_arg_end(tokens, match_close, pos, cmd_end);
        extract_import_targets(&tokens[pos..arg_end], found);
        return arg_end;
    }
    if IMPORT_MODULE_VALUE_FLAGS.contains(&lower.as_str())
        || COMMON_VALUE_FLAGS.contains(&lower.as_str())
    {
        return find_arg_end(tokens, match_close, pos, cmd_end);
    }
    pos
}

fn try_scan_dot_or_call(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    idx: usize,
    found: &mut BTreeMap<String, ImportKind>,
    has_dynamic_dot_source: &mut bool,
) -> Option<usize> {
    let is_dot = tokens[idx].is_op(".");
    let is_call = tokens[idx].is_op("&");
    if !(is_dot || is_call) {
        return None;
    }
    let next = idx + 1;
    let cmd_end = find_command_end(tokens, match_close, next);
    if next >= cmd_end {
        return None;
    }
    let target_end = find_first_invocation_target_end(tokens, match_close, next, cmd_end);
    let target_slice = &tokens[next..target_end];
    if let Some(path) = extract_static_path_expr(target_slice) {
        if is_dot {
            if is_relative_or_ps_file(&path) {
                record_import(found, ensure_relative_prefix(&path), ImportKind::Import);
            }
        } else if is_relative_ps_script(&path) {
            record_import(found, ensure_relative_prefix(&path), ImportKind::Import);
        }
    } else if is_dot && starts_with_dynamic_target(target_slice) {
        *has_dynamic_dot_source = true;
    }
    Some(cmd_end)
}

const GCI_COMMANDS: &[&str] = &["get-childitem", "gci", "dir", "ls"];

#[derive(Default)]
struct GciArgs {
    path: Option<String>,
    filter: Option<String>,
    recurse: bool,
}

impl GciArgs {
    fn consume_flag(
        &mut self,
        tokens: &[PsToken],
        match_close: &[Option<usize>],
        flag_idx: usize,
        cmd_end: usize,
    ) -> usize {
        let lower = tokens[flag_idx].text.to_ascii_lowercase();
        let mut pos = flag_idx + 1;
        if pos < cmd_end && tokens[pos].is_op(":") {
            pos += 1;
        }
        if lower == "-recurse" {
            self.recurse = true;
            return pos;
        }
        self.consume_flag_value(&lower, tokens, match_close, pos, cmd_end)
    }

    fn consume_flag_value(
        &mut self,
        lower: &str,
        tokens: &[PsToken],
        match_close: &[Option<usize>],
        pos: usize,
        cmd_end: usize,
    ) -> usize {
        if matches!(lower, "-path" | "-literalpath") {
            let end = find_arg_end(tokens, match_close, pos, cmd_end);
            if let Some(extracted) = extract_glob_or_dir_expr(&tokens[pos..end]) {
                self.path = Some(extracted);
            }
            return end;
        }
        if matches!(lower, "-filter" | "-include") {
            let end = find_arg_end(tokens, match_close, pos, cmd_end);
            if let Some(extracted) = extract_simple_string_or_word(&tokens[pos..end]) {
                self.filter = Some(extracted);
            }
            return end;
        }
        if GCI_VALUE_FLAGS.contains(&lower) || COMMON_VALUE_FLAGS.contains(&lower) {
            return find_arg_end(tokens, match_close, pos, cmd_end);
        }
        pos
    }
}

fn try_scan_get_child_item_glob(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    idx: usize,
) -> Option<String> {
    if !GCI_COMMANDS.iter().any(|cmd| tokens[idx].is_word_ci(cmd)) {
        return None;
    }
    let cmd_end = find_command_end(tokens, match_close, idx + 1);
    let mut args = GciArgs::default();
    let mut pos = idx + 1;
    while pos < cmd_end {
        if tokens[pos].kind == PsTokenKind::DashWord {
            pos = args.consume_flag(tokens, match_close, pos, cmd_end);
            continue;
        }
        let end = find_arg_end(tokens, match_close, pos, cmd_end);
        if args.path.is_none()
            && let Some(extracted) = extract_glob_or_dir_expr(&tokens[pos..end])
        {
            args.path = Some(extracted);
        }
        pos = end;
    }
    let raw_path = args.path?;
    build_glob_specifier(&raw_path, args.filter.as_deref(), args.recurse)
}

fn build_glob_specifier(raw_path: &str, filter: Option<&str>, recurse: bool) -> Option<String> {
    let normalized = normalize_slashes(raw_path);
    if !is_relative_dir_root(&normalized) {
        return None;
    }
    let (dir, pattern) = split_glob_dir_and_pattern(&normalized, filter)?;
    let ext = canonical_ps_glob_ext(&pattern)?;
    let clean_dir = if dir.is_empty() { "." } else { dir.as_str() };
    let depth = if recurse { "**/" } else { "" };
    Some(format!("glob:{clean_dir}/{depth}{ext}"))
}

fn is_relative_dir_root(path: &str) -> bool {
    path.starts_with("./") || path.starts_with("../") || path == "."
}

fn split_glob_dir_and_pattern(normalized: &str, filter: Option<&str>) -> Option<(String, String)> {
    if let Some((prefix, file_pat)) = normalized.rsplit_once('/')
        && file_pat.contains('*')
    {
        return Some((prefix.to_owned(), file_pat.to_owned()));
    }
    let pat = filter?;
    Some((normalized.trim_end_matches('/').to_owned(), pat.to_owned()))
}

fn canonical_ps_glob_ext(pattern: &str) -> Option<&'static str> {
    if pattern.eq_ignore_ascii_case("*.ps1") {
        Some("*.ps1")
    } else if pattern.eq_ignore_ascii_case("*.psm1") {
        Some("*.psm1")
    } else {
        None
    }
}

fn extract_import_targets(slice: &[PsToken], found: &mut BTreeMap<String, ImportKind>) {
    if slice.is_empty() {
        return;
    }
    if let Some(target) = extract_module_or_path_expr(slice) {
        record_import(found, target, ImportKind::Import);
        return;
    }
    for part in split_import_target_parts(slice) {
        let trimmed = trim_newlines(part);
        if trimmed.is_empty() {
            continue;
        }
        record_using_module_target(trimmed, found);
    }
}

fn split_import_target_parts(slice: &[PsToken]) -> Vec<&[PsToken]> {
    let parts = split_top_level_commas(slice);
    if parts.len() == 1 && slice[0].is_op("@(") && slice.last().is_some_and(|t| t.is_op(")")) {
        return split_array_items(&slice[1..slice.len() - 1]);
    }
    parts
}

fn extract_module_or_path_expr(slice: &[PsToken]) -> Option<String> {
    let slice = trim_newlines(slice);
    if slice.is_empty() {
        return None;
    }
    if let Some(path) = extract_static_path_expr(slice) {
        return normalize_module_specifier(&path);
    }
    if slice.len() == 1 {
        let tok = &slice[0];
        if tok.kind == PsTokenKind::Word {
            return normalize_module_specifier(&tok.text);
        }
        if tok.kind == PsTokenKind::String && !tok.has_interpolation {
            let unquoted = unquote_ps_string(&tok.text);
            return normalize_module_specifier(&unquoted);
        }
    }
    None
}

fn extract_static_path_expr(slice: &[PsToken]) -> Option<String> {
    extract_path_expr_inner(slice, false)
}

fn extract_glob_or_dir_expr(slice: &[PsToken]) -> Option<String> {
    extract_path_expr_inner(slice, true)
}

fn extract_path_expr_inner(slice: &[PsToken], allow_wildcard: bool) -> Option<String> {
    let slice = unwrap_outer_parens(trim_newlines(slice));
    if slice.is_empty() {
        return None;
    }
    if slice.len() == 1 {
        return extract_single_path_token(&slice[0], allow_wildcard);
    }
    if let Some(path) = extract_unquoted_psscriptroot_path(slice, allow_wildcard) {
        return Some(path);
    }
    if slice[0].is_word_ci("join-path") {
        return extract_join_path(slice, allow_wildcard);
    }
    if slice[0].is_word_ci("split-path") {
        return extract_split_path(slice);
    }
    if let Some(plus_idx) = find_top_level_op(slice, "+") {
        let left = extract_path_expr_inner(&slice[..plus_idx], allow_wildcard)?;
        let right = extract_path_expr_inner(&slice[plus_idx + 1..], allow_wildcard)?;
        return Some(concat_path_parts(&left, &right));
    }
    None
}

fn is_psscriptroot_var(tok: &PsToken) -> bool {
    tok.kind == PsTokenKind::Variable
        && (tok.text.eq_ignore_ascii_case("$psscriptroot")
            || tok.text.eq_ignore_ascii_case("${psscriptroot}"))
}

fn starts_path_separator(tok: &PsToken) -> bool {
    tok.is_op("/") || (tok.kind == PsTokenKind::Word && tok.text.starts_with('\\'))
}

fn is_static_unquoted_path_part(tok: &PsToken) -> bool {
    matches!(
        tok.kind,
        PsTokenKind::Word | PsTokenKind::Number | PsTokenKind::DashWord
    ) || (tok.kind == PsTokenKind::Operator
        && matches!(tok.text.as_str(), "/" | "." | ".." | "-" | "*"))
}

fn is_unquoted_path_stop(tok: &PsToken) -> bool {
    tok.is_newline()
        || (tok.kind == PsTokenKind::Operator
            && (tok.text.contains('>')
                || matches!(
                    tok.text.as_str(),
                    ";" | "|" | "&&" | "||" | "," | ")" | "}" | "(" | "{" | "@{" | "@("
                )))
}

fn extract_unquoted_psscriptroot_path(slice: &[PsToken], allow_wildcard: bool) -> Option<String> {
    if slice.len() < 2 || !is_psscriptroot_var(&slice[0]) || !starts_path_separator(&slice[1]) {
        return None;
    }
    let mut combined = String::from(".");
    for pair in slice.windows(2) {
        if !pair[0].is_adjacent(&pair[1]) || !is_static_unquoted_path_part(&pair[1]) {
            return None;
        }
        combined.push_str(&pair[1].text);
    }
    if !allow_wildcard && combined.contains('*') {
        return None;
    }
    Some(normalize_slashes(&combined))
}

fn advance_unquoted_var_path(tokens: &[PsToken], start: usize, limit: usize) -> Option<usize> {
    if start + 1 >= limit
        || !is_psscriptroot_var(&tokens[start])
        || !tokens[start].is_adjacent(&tokens[start + 1])
        || !starts_path_separator(&tokens[start + 1])
    {
        return None;
    }
    let mut pos = start + 2;
    while pos < limit
        && tokens[pos - 1].is_adjacent(&tokens[pos])
        && !is_unquoted_path_stop(&tokens[pos])
    {
        pos += 1;
    }
    Some(pos)
}

fn extract_single_path_token(tok: &PsToken, allow_wildcard: bool) -> Option<String> {
    match tok.kind {
        PsTokenKind::Variable => is_psscriptroot_var(tok).then(|| ".".to_owned()),
        PsTokenKind::Word => {
            if !allow_wildcard && tok.text.contains('*') {
                return None;
            }
            if is_relative_or_ps_file(&tok.text) || tok.text == "." || tok.text == ".." {
                Some(normalize_slashes(&tok.text))
            } else {
                None
            }
        }
        PsTokenKind::String => extract_string_path(tok, allow_wildcard),
        _ => None,
    }
}

fn extract_string_path(tok: &PsToken, allow_wildcard: bool) -> Option<String> {
    let raw = tok.text.as_str();
    let unquoted = unquote_ps_string(raw);
    if unquoted.is_empty() {
        return None;
    }
    let candidate = if is_double_quoted_ps_string(raw) {
        resolve_double_quoted_path(tok, &unquoted)?
    } else {
        unquoted
    };
    if !allow_wildcard && candidate.contains('*') {
        return None;
    }
    Some(normalize_slashes(&candidate))
}

fn is_double_quoted_ps_string(raw: &str) -> bool {
    raw.starts_with("@\"")
        || raw
            .chars()
            .next()
            .is_some_and(|ch| matches!(ch, '"' | '\u{201c}' | '\u{201d}' | '\u{201e}'))
}

fn resolve_double_quoted_path(tok: &PsToken, unquoted: &str) -> Option<String> {
    let replaced = replace_psscriptroot_prefix(unquoted);
    if (tok.has_interpolation && replaced == unquoted) || contains_unescaped_variable(&replaced) {
        return None;
    }
    Some(replaced)
}

const JOIN_PATH_VALUE_FLAGS: &[&str] = &["-path", "-childpath", "-additionalchildpath"];

fn extract_join_path(slice: &[PsToken], allow_wildcard: bool) -> Option<String> {
    let match_close = build_matching_delims(slice);
    let mut parts: Vec<String> = Vec::new();
    let mut pos = 1usize;
    while pos < slice.len() {
        if slice[pos].is_newline() {
            pos += 1;
            continue;
        }
        pos = consume_join_path_item(slice, &match_close, pos, allow_wildcard, &mut parts)?;
    }
    join_collected_segments(&parts)
}

fn consume_join_path_item(
    slice: &[PsToken],
    match_close: &[Option<usize>],
    pos: usize,
    allow_wildcard: bool,
    parts: &mut Vec<String>,
) -> Option<usize> {
    let arg_start = if slice[pos].kind == PsTokenKind::DashWord {
        let lower = slice[pos].text.to_ascii_lowercase();
        let mut next = pos + 1;
        if next < slice.len() && slice[next].is_op(":") {
            next += 1;
        }
        if lower == "-resolve" {
            return Some(next);
        }
        if !JOIN_PATH_VALUE_FLAGS.contains(&lower.as_str()) {
            return None;
        }
        next
    } else {
        pos
    };
    let end = find_join_arg_end(slice, match_close, arg_start);
    let arg = extract_join_segment(&slice[arg_start..end], allow_wildcard)?;
    parts.push(arg);
    Some(end)
}

fn join_collected_segments(parts: &[String]) -> Option<String> {
    let (first, rest) = parts.split_first()?;
    let mut joined = first.clone();
    for segment in rest {
        joined = join_path_segments(&joined, segment);
    }
    Some(joined)
}

fn extract_split_path(slice: &[PsToken]) -> Option<String> {
    let mut saw_parent = false;
    let mut target: Option<String> = None;
    let mut pos = 1usize;
    while pos < slice.len() {
        let tok = &slice[pos];
        if tok.is_dash_ci("-parent") {
            saw_parent = true;
            pos += 1;
            continue;
        }
        if tok.is_dash_ci("-path") {
            pos += 1;
            if pos < slice.len() {
                target = extract_single_path_token(&slice[pos], false);
                pos += 1;
            }
            continue;
        }
        if tok.kind == PsTokenKind::DashWord {
            return None;
        }
        if target.is_none() {
            target = extract_single_path_token(tok, false);
        }
        pos += 1;
    }
    if saw_parent && target.as_deref() == Some(".") {
        Some("..".to_owned())
    } else {
        None
    }
}

fn extract_join_segment(slice: &[PsToken], allow_wildcard: bool) -> Option<String> {
    let slice = unwrap_outer_parens(trim_newlines(slice));
    if slice.is_empty() {
        return None;
    }
    if let Some(path) = extract_path_expr_inner(slice, allow_wildcard) {
        return Some(path);
    }
    if slice.len() == 1 && slice[0].kind == PsTokenKind::Word {
        if !allow_wildcard && slice[0].text.contains('*') {
            return None;
        }
        return Some(normalize_slashes(&slice[0].text));
    }
    None
}

fn extract_simple_string_or_word(slice: &[PsToken]) -> Option<String> {
    let slice = trim_newlines(slice);
    if slice.len() != 1 {
        return None;
    }
    match slice[0].kind {
        PsTokenKind::String if !slice[0].has_interpolation => {
            Some(unquote_ps_string(&slice[0].text))
        }
        PsTokenKind::Word => Some(slice[0].text.clone()),
        _ => None,
    }
}

fn replace_psscriptroot_prefix(text: &str) -> String {
    for prefix in ["$($psscriptroot)", "${psscriptroot}", "$psscriptroot"] {
        if let Some(head) = text.get(..prefix.len())
            && head.eq_ignore_ascii_case(prefix)
        {
            let rest = &text[prefix.len()..];
            if rest.is_empty() || rest.starts_with('/') || rest.starts_with('\\') {
                return format!(".{rest}");
            }
        }
    }
    text.to_owned()
}

fn contains_unescaped_variable(text: &str) -> bool {
    let bytes = text.as_bytes();
    for (idx, &b) in bytes.iter().enumerate() {
        if b == b'$'
            && let Some(&next) = bytes.get(idx + 1)
            && (next.is_ascii_alphabetic() || matches!(next, b'_' | b'{' | b'(' | b'?'))
        {
            return true;
        }
    }
    false
}

fn concat_path_parts(left: &str, right: &str) -> String {
    let l = left.trim_end_matches('/');
    let r = right.trim_start_matches('/');
    if l.is_empty() {
        right.to_owned()
    } else if r.is_empty() {
        l.to_owned()
    } else {
        format!("{l}/{r}")
    }
}

fn join_path_segments(base: &str, child: &str) -> String {
    let clean_base = base.trim_end_matches('/');
    let clean_child = child
        .trim_start_matches("./")
        .trim_start_matches('/')
        .trim_end_matches('/');
    if clean_base.is_empty() {
        clean_child.to_owned()
    } else if clean_child.is_empty() {
        clean_base.to_owned()
    } else {
        format!("{clean_base}/{clean_child}")
    }
}

fn normalize_slashes(raw: &str) -> String {
    let replaced = raw.trim().replace('\\', "/");
    if replaced == "." || replaced == ".." {
        return replaced;
    }
    if replaced.starts_with("./") || replaced.starts_with("../") {
        let mut out = String::with_capacity(replaced.len());
        let mut prev_slash = false;
        for ch in replaced.chars() {
            if ch == '/' && prev_slash {
                continue;
            }
            prev_slash = ch == '/';
            out.push(ch);
        }
        return out;
    }
    replaced
}

fn normalize_module_specifier(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.starts_with('$') {
        return None;
    }
    let normalized = normalize_slashes(trimmed);
    if normalized.starts_with("./")
        || normalized.starts_with("../")
        || normalized.starts_with('/')
        || normalized.contains('/')
        || has_ps_extension(&normalized)
    {
        Some(ensure_relative_prefix(&normalized))
    } else {
        Some(normalized)
    }
}

fn ensure_relative_prefix(path: &str) -> String {
    if path.starts_with("./")
        || path.starts_with("../")
        || path.starts_with('/')
        || is_windows_drive_path(path)
    {
        path.to_owned()
    } else {
        format!("./{path}")
    }
}

fn is_windows_drive_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'/' || bytes[2] == b'\\')
}

fn is_relative_or_ps_file(path: &str) -> bool {
    let norm = normalize_slashes(path);
    norm.starts_with("./")
        || norm.starts_with("../")
        || norm.contains('/')
        || has_ps_extension(&norm)
}

fn is_relative_ps_script(path: &str) -> bool {
    let norm = normalize_slashes(path);
    (norm.starts_with("./") || norm.starts_with("../") || norm.contains('/'))
        && has_ps_script_extension(&norm)
}

fn has_ps_extension(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(stem, ext)| {
        !stem.is_empty()
            && (ext.eq_ignore_ascii_case("ps1")
                || ext.eq_ignore_ascii_case("psm1")
                || ext.eq_ignore_ascii_case("psd1"))
    })
}

fn has_ps_script_extension(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(stem, ext)| {
        !stem.is_empty() && (ext.eq_ignore_ascii_case("ps1") || ext.eq_ignore_ascii_case("psm1"))
    })
}

fn starts_with_dynamic_target(slice: &[PsToken]) -> bool {
    let slice = unwrap_outer_parens(trim_newlines(slice));
    let Some(first) = slice.first() else {
        return false;
    };
    matches!(first.kind, PsTokenKind::Variable)
        || (first.kind == PsTokenKind::String && first.has_interpolation)
        || first.is_op("$(")
}

fn unwrap_outer_parens(mut slice: &[PsToken]) -> &[PsToken] {
    while slice.len() >= 2 && slice[0].is_op("(") && slice[slice.len() - 1].is_op(")") {
        let matches = build_matching_delims(slice);
        if matches[0] == Some(slice.len() - 1) {
            slice = trim_newlines(&slice[1..slice.len() - 1]);
        } else {
            break;
        }
    }
    slice
}

fn trim_newlines(slice: &[PsToken]) -> &[PsToken] {
    let start = slice
        .iter()
        .position(|t| !t.is_newline())
        .unwrap_or(slice.len());
    let end = slice
        .iter()
        .rposition(|t| !t.is_newline())
        .map_or(start, |i| i + 1);
    &slice[start..end]
}

fn find_statement_end(tokens: &[PsToken], match_close: &[Option<usize>], start: usize) -> usize {
    let mut pos = start;
    while pos < tokens.len() {
        let tok = &tokens[pos];
        if tok.is_newline() || tok.is_op(";") || tok.is_op("}") || tok.is_op(")") {
            return pos;
        }
        if let Some(close) = match_close[pos] {
            pos = close + 1;
            continue;
        }
        pos += 1;
    }
    tokens.len()
}

pub(crate) fn find_command_end(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
) -> usize {
    let mut pos = start;
    while pos < tokens.len() {
        let tok = &tokens[pos];
        if tok.is_newline()
            || tok.is_op(";")
            || tok.is_op("|")
            || tok.is_op("&&")
            || tok.is_op("||")
            || tok.is_op("}")
            || tok.is_op(")")
        {
            return pos;
        }
        if let Some(close) = match_close[pos] {
            pos = close + 1;
            continue;
        }
        pos += 1;
    }
    tokens.len()
}

fn find_arg_end(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    limit: usize,
) -> usize {
    let mut pos = start;
    while pos < limit {
        if pos > start && tokens[pos].kind == PsTokenKind::DashWord {
            break;
        }
        let (next_pos, continues) = step_arg_token(tokens, match_close, pos, limit);
        pos = next_pos;
        if !continues {
            break;
        }
    }
    pos
}

fn step_arg_token(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    pos: usize,
    limit: usize,
) -> (usize, bool) {
    if let Some(close) = match_close[pos].filter(|&c| c < limit) {
        return advance_after_delim_arg(tokens, close + 1, limit);
    }
    let next = advance_unquoted_var_path(tokens, pos, limit).unwrap_or(pos + 1);
    advance_after_plain_arg(tokens, next, limit)
}

fn advance_after_delim_arg(tokens: &[PsToken], after: usize, limit: usize) -> (usize, bool) {
    if after < limit && tokens[after].is_op(",") {
        return (skip_arg_newlines(tokens, after + 1, limit), true);
    }
    if after < limit && tokens[after].is_op("+") {
        return (after + 1, true);
    }
    (after, false)
}

fn advance_after_plain_arg(tokens: &[PsToken], after: usize, limit: usize) -> (usize, bool) {
    if after < limit && (tokens[after].is_op(",") || tokens[after].is_op("+")) {
        return (skip_arg_newlines(tokens, after + 1, limit), true);
    }
    if after < limit && (tokens[after].is_op(".") || tokens[after].is_op("::")) {
        return (after + 1, true);
    }
    (after, false)
}

fn skip_arg_newlines(tokens: &[PsToken], mut pos: usize, limit: usize) -> usize {
    while pos < limit && tokens[pos].is_newline() {
        pos += 1;
    }
    pos
}

fn find_first_invocation_target_end(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    limit: usize,
) -> usize {
    if start >= limit {
        return start;
    }
    let mut pos = start;
    if let Some(close) = match_close[pos]
        && close < limit
    {
        return close + 1;
    }
    pos = advance_unquoted_var_path(tokens, pos, limit).unwrap_or(pos + 1);
    while pos < limit && (tokens[pos].is_op(".") || tokens[pos].is_op("+")) {
        pos += 1;
        if pos < limit {
            if let Some(close) = match_close[pos]
                && close < limit
            {
                pos = close + 1;
            } else {
                pos += 1;
            }
        }
    }
    pos
}

fn find_join_arg_end(slice: &[PsToken], match_close: &[Option<usize>], start: usize) -> usize {
    if start >= slice.len() {
        return start;
    }
    if let Some(close) = match_close[start] {
        return close + 1;
    }
    advance_unquoted_var_path(slice, start, slice.len()).unwrap_or(start + 1)
}

fn advance_single_arg_token(match_close: &[Option<usize>], pos: usize, limit: usize) -> usize {
    if let Some(close) = match_close[pos]
        && close < limit
    {
        close + 1
    } else {
        (pos + 1).min(limit)
    }
}

fn find_top_level_op(slice: &[PsToken], op: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (idx, tok) in slice.iter().enumerate() {
        if depth == 0 && tok.is_op(op) {
            return Some(idx);
        }
        match tok.text.as_str() {
            "(" | "$(" | "@(" | "{" | "@{" | "[" => depth += 1,
            ")" | "}" | "]" => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    None
}

fn split_top_level_commas(slice: &[PsToken]) -> Vec<&[PsToken]> {
    split_top_level_by(slice, true, |tok| tok.is_op(","))
}

fn split_array_items(slice: &[PsToken]) -> Vec<&[PsToken]> {
    split_top_level_by(slice, false, |tok| {
        tok.is_op(",") || tok.is_op(";") || tok.is_newline()
    })
}

fn split_top_level_by(
    slice: &[PsToken],
    keep_empty: bool,
    is_sep: impl Fn(&PsToken) -> bool,
) -> Vec<&[PsToken]> {
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    for (idx, tok) in slice.iter().enumerate() {
        if depth == 0 && is_sep(tok) {
            if keep_empty || idx > start {
                parts.push(&slice[start..idx]);
            }
            start = idx + 1;
            continue;
        }
        depth = update_delim_depth(depth, &tok.text);
    }
    if keep_empty || start < slice.len() {
        parts.push(&slice[start..]);
    }
    parts
}

fn update_delim_depth(depth: usize, text: &str) -> usize {
    match text {
        "(" | "$(" | "@(" | "{" | "@{" | "[" => depth + 1,
        ")" | "}" | "]" => depth.saturating_sub(1),
        _ => depth,
    }
}
