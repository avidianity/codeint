use std::collections::{BTreeSet, HashMap, HashSet};

use crate::language::{
    DeclaredDep, DepKind, DependencyManifestOwner, FlaggedLine, Function, HazardLine, LowerError,
    Manifest, ManifestAnalysis, PackageDependency, ReferenceRange, Token, WorkspaceError,
};
use crate::{RepoPath, ScriptBinaryInvocation, TokenRange};

pub mod literals;
#[cfg(test)]
mod tests;

pub trait ScanToken {
    fn text(&self) -> &str;
    fn is_keyword(&self, kw: &str) -> bool;
    fn line(&self) -> u32;
}

fn delim_pair(open: &str) -> Option<(&'static str, &'static str)> {
    match open {
        "(" => Some(("(", ")")),
        "{" => Some(("{", "}")),
        "[" | "#[" => Some(("[", "]")),
        _ => None,
    }
}

pub fn find_matching_delim<T: ScanToken>(tokens: &[T], open_idx: usize) -> Option<usize> {
    let (inc, dec) = delim_pair(tokens.get(open_idx)?.text())?;
    let mut depth = 0usize;
    for (idx, token) in tokens.iter().enumerate().skip(open_idx) {
        let text = token.text();
        if text == inc || (inc == "[" && text == "#[") {
            depth += 1;
        } else if text == dec {
            depth -= 1;
            if depth == 0 {
                return Some(idx);
            }
        }
    }
    None
}

pub fn paren_then_brace<T: ScanToken>(
    tokens: &[T],
    kw_idx: usize,
) -> Option<(usize, usize, usize, usize)> {
    let paren_open = kw_idx + 1;
    if tokens.get(paren_open)?.text() != "(" {
        return None;
    }
    let paren_close = find_matching_delim(tokens, paren_open)?;
    let brace_open = paren_close + 1;
    if tokens.get(brace_open)?.text() != "{" {
        return None;
    }
    let brace_close = find_matching_delim(tokens, brace_open)?;
    Some((paren_open, paren_close, brace_open, brace_close))
}

pub fn flag_range(
    start_line: u32,
    end_line: u32,
    rule: &'static str,
    code_lines: &BTreeSet<u32>,
    out: &mut BTreeSet<(u32, &'static str)>,
) {
    for &line in code_lines.range(start_line..=end_line) {
        out.insert((line, rule));
    }
}

fn collect_line_rules<T>(
    hits: BTreeSet<(u32, &'static str)>,
    build: fn(u32, String) -> T,
) -> Vec<T> {
    hits.into_iter()
        .map(|(line, rule)| build(line, rule.to_owned()))
        .collect()
}

pub fn finalize_flagged(flagged: BTreeSet<(u32, &'static str)>) -> Vec<FlaggedLine> {
    collect_line_rules(flagged, |line, rule| FlaggedLine { line, rule })
}

pub fn emit_hazard_line(
    line: u32,
    rule: &'static str,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    if code_lines.contains(&line) {
        hits.insert((line, rule));
    }
}

pub fn finalize_hazards(hits: BTreeSet<(u32, &'static str)>) -> Vec<HazardLine> {
    collect_line_rules(hits, |line, rule| HazardLine { line, rule })
}

pub fn count_source_lines(count: usize) -> Result<u32, LowerError> {
    u32::try_from(count).map_err(|_| LowerError::TooLarge)
}

pub struct SkipIndex {
    skip_end: Vec<Option<usize>>,
}

impl SkipIndex {
    pub fn from_ranges(ranges: impl IntoIterator<Item = (usize, usize)>, len: usize) -> Self {
        let mut skip_end = vec![None; len];
        for (start, end) in ranges {
            if let Some(slot) = skip_end.get_mut(start) {
                *slot = (*slot).max(Some(end));
            }
        }
        Self { skip_end }
    }

    pub fn empty() -> Self {
        Self {
            skip_end: Vec::new(),
        }
    }

    pub fn skip_end(&self, idx: usize) -> Option<usize> {
        self.skip_end.get(idx).copied().flatten()
    }
}

pub fn top_level_line_bounds<T>(
    tokens: &[T],
    skip: &SkipIndex,
    line_span: impl Fn(&T) -> Option<(u32, u32)>,
) -> Option<(u32, u32)> {
    let mut first: Option<u32> = None;
    let mut last = 0u32;
    let mut idx = 0usize;
    while idx < tokens.len() {
        if let Some(end) = skip.skip_end(idx) {
            idx = end + 1;
            continue;
        }
        if let Some((start_line, end_line)) = line_span(&tokens[idx]) {
            first.get_or_insert(start_line);
            last = last.max(end_line);
        }
        idx += 1;
    }
    first.map(|start| (start, last.max(start)))
}

pub fn count_uncovered_lines(
    sorted_lines: &[u32],
    range_start: u32,
    range_end: u32,
    excluded: &[(u32, u32)],
) -> u32 {
    let lo = sorted_lines.partition_point(|&line| line < range_start);
    let hi = sorted_lines.partition_point(|&line| line <= range_end);
    let slice = &sorted_lines[lo..hi];
    if excluded.is_empty() {
        return slice.len() as u32;
    }
    let mut intervals = excluded.to_vec();
    intervals.sort_unstable();
    let mut count = 0u32;
    let mut excl_idx = 0usize;
    for &line in slice {
        while excl_idx < intervals.len() && intervals[excl_idx].1 < line {
            excl_idx += 1;
        }
        if excl_idx >= intervals.len() || line < intervals[excl_idx].0 {
            count += 1;
        }
    }
    count
}

pub fn project_tokens_with_spans<T>(
    raw_tokens: &[T],
    raw_spans: &[Option<(usize, usize)>],
    mut emit: impl FnMut(usize, &T, &mut Vec<Token>),
) -> (Vec<Token>, Vec<Option<TokenRange>>) {
    let mut emitted = Vec::with_capacity(raw_tokens.len());
    let mut offsets = Vec::with_capacity(raw_tokens.len() + 1);
    for (idx, raw) in raw_tokens.iter().enumerate() {
        offsets.push(emitted.len());
        emit(idx, raw, &mut emitted);
    }
    offsets.push(emitted.len());
    let spans = raw_spans
        .iter()
        .map(|entry| {
            entry.map(|(from, to)| TokenRange {
                start: offsets[from],
                end: offsets[to],
            })
        })
        .collect();
    (emitted, spans)
}

pub fn find_escaped_delimiter(
    bytes: &[u8],
    start: usize,
    delim: u8,
    escape_byte: Option<u8>,
) -> Option<usize> {
    let mut cursor = start;
    while cursor < bytes.len() {
        if escape_byte == Some(bytes[cursor]) {
            cursor = (cursor + 2).min(bytes.len());
            continue;
        }
        if bytes[cursor] == delim {
            return Some(cursor);
        }
        cursor += 1;
    }
    None
}

pub fn extract_script_binaries<L, E>(
    path: &RepoPath,
    text: &str,
    is_supported: fn(&str) -> bool,
    lex: fn(&str) -> Result<L, E>,
    collect: impl FnOnce(&L, &mut BTreeSet<String>),
) -> Vec<ScriptBinaryInvocation> {
    if !is_supported(path.as_str()) || !crate::has_folder_named_ci(path.as_str(), &["scripts"]) {
        return Vec::new();
    }
    let Ok(lexed) = lex(text) else {
        return Vec::new();
    };
    let mut found = BTreeSet::new();
    collect(&lexed, &mut found);
    build_script_binary_invocations(path, found)
}

pub fn build_script_binary_invocations(
    path: &RepoPath,
    binaries: BTreeSet<String>,
) -> Vec<ScriptBinaryInvocation> {
    binaries
        .into_iter()
        .map(|binary| ScriptBinaryInvocation {
            package_root: None,
            binary,
            source: path.clone(),
            script_name: None,
        })
        .collect()
}

pub fn build_manifest_analysis(
    workspace_packages: BTreeSet<String>,
    mut dependency_manifests: Vec<DependencyManifestOwner>,
    mut declared_dependencies: Vec<DeclaredDep>,
    invalid_manifests: Vec<WorkspaceError>,
) -> ManifestAnalysis {
    dependency_manifests.sort_by(|left, right| {
        left.package_root
            .cmp(&right.package_root)
            .then_with(|| left.path.cmp(&right.path))
    });
    dependency_manifests.dedup();
    declared_dependencies.sort_by(|left, right| {
        left.package_root
            .cmp(&right.package_root)
            .then_with(|| left.name.cmp(&right.name))
    });
    ManifestAnalysis {
        workspace_packages: workspace_packages.into_iter().collect(),
        invalid_manifests,
        dependency_manifests,
        declared_dependencies,
        manifest_used_dependencies: Vec::new(),
        root_dependency_inheritance: Vec::new(),
    }
}

pub fn check_c_style_if_else<T: ScanToken>(
    tokens: &[T],
    if_idx: usize,
    exit_keywords: &[&str],
    code_lines: &BTreeSet<u32>,
    out: &mut BTreeSet<(u32, &'static str)>,
) {
    let Some((_, _, then_open, then_close)) = paren_then_brace(tokens, if_idx) else {
        return;
    };
    let else_idx = then_close + 1;
    if tokens.get(else_idx).is_none_or(|t| !t.is_keyword("else")) {
        return;
    }
    let else_open = else_idx + 1;
    if tokens.get(else_open).is_none_or(|t| t.text() != "{") {
        return;
    }
    let Some(else_close) = find_matching_delim(tokens, else_open) else {
        return;
    };
    let then_slice = &tokens[then_open + 1..then_close];
    let else_slice = &tokens[else_open + 1..else_close];
    if let (Some(a), Some(b)) = (
        single_bool_return(then_slice),
        single_bool_return(else_slice),
    ) && a != b
    {
        flag_range(
            tokens[if_idx].line(),
            tokens[else_close].line(),
            "if-else-returns-boolean",
            code_lines,
            out,
        );
        return;
    }
    if ends_with_unconditional_exit(then_slice, exit_keywords) {
        flag_range(
            tokens[else_idx].line(),
            tokens[else_close].line(),
            "else-after-return",
            code_lines,
            out,
        );
    }
}

fn single_bool_return<T: ScanToken>(slice: &[T]) -> Option<bool> {
    if slice.len() == 3 && slice[0].is_keyword("return") && slice[2].text() == ";" {
        if slice[1].is_keyword("true") {
            Some(true)
        } else if slice[1].is_keyword("false") {
            Some(false)
        } else {
            None
        }
    } else {
        None
    }
}

fn ends_with_unconditional_exit<T: ScanToken>(slice: &[T], exit_keywords: &[&str]) -> bool {
    if slice.last().is_none_or(|t| t.text() != ";") {
        return false;
    }
    let mut depth = 0usize;
    let mut stmt_start = 0usize;
    for (idx, token) in slice.iter().enumerate() {
        match token.text() {
            "(" | "[" | "{" | "#[" => depth += 1,
            ")" | "]" | "}" => depth = depth.saturating_sub(1),
            ";" if depth == 0 && idx + 1 < slice.len() => stmt_start = idx + 1,
            _ => {}
        }
    }
    slice
        .get(stmt_start)
        .is_some_and(|t| exit_keywords.iter().any(|kw| t.is_keyword(kw)))
}

pub fn check_ternary_bool<T: ScanToken>(
    tokens: &[T],
    q_idx: usize,
    code_lines: &BTreeSet<u32>,
    out: &mut BTreeSet<(u32, &'static str)>,
) {
    if q_idx + 3 >= tokens.len() || tokens[q_idx + 2].text() != ":" {
        return;
    }
    let a_true = tokens[q_idx + 1].is_keyword("true") && tokens[q_idx + 3].is_keyword("false");
    let a_false = tokens[q_idx + 1].is_keyword("false") && tokens[q_idx + 3].is_keyword("true");
    if a_true || a_false {
        flag_range(
            tokens[q_idx].line(),
            tokens[q_idx + 3].line(),
            "ternary-yields-boolean",
            code_lines,
            out,
        );
    }
}

pub fn score_function_spans<T: ScanToken>(
    tokens: &[T],
    code_lines: &BTreeSet<u32>,
    spans: &[(usize, usize, u32, u32)],
    decision_weight: impl Fn(&[T], usize) -> u32,
) -> Vec<Function> {
    let mut result: Vec<Function> = spans
        .iter()
        .enumerate()
        .map(|(owner, &(body_start, body_end, start_line, end_line))| {
            let mut decisions = 0u32;
            let mut cursor = body_start;
            while cursor <= body_end {
                if let Some(child_end) = nested_end(spans, owner, cursor) {
                    cursor = child_end + 1;
                    continue;
                }
                decisions += decision_weight(tokens, cursor);
                cursor += 1;
            }
            Function {
                line: start_line,
                end_line,
                decision_points: decisions,
                source_lines: code_lines.range(start_line..=end_line).count() as u32,
                name: None,
                cognitive_complexity: 0,
                coverage: None,
            }
        })
        .collect();
    result.sort_by_key(|f| (f.line, f.end_line));
    result
}

fn nested_end(spans: &[(usize, usize, u32, u32)], owner: usize, cursor: usize) -> Option<usize> {
    spans
        .iter()
        .enumerate()
        .find(|&(idx, &(start, _, _, _))| idx != owner && start == cursor)
        .map(|(_, &(_, end, _, _))| end)
}

pub fn normalize_relative_path(base_dir: &str, rel: &str) -> Option<String> {
    let mut segments: Vec<&str> = if base_dir.is_empty() {
        Vec::new()
    } else {
        base_dir.split('/').collect()
    };
    for seg in rel.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                segments.pop()?;
            }
            other => segments.push(other),
        }
    }
    Some(segments.join("/"))
}

pub fn find_manifests<P: AsRef<str>>(repository_paths: &[P], filename: &str) -> Vec<String> {
    let nested = format!("/{filename}");
    repository_paths
        .iter()
        .map(AsRef::as_ref)
        .filter(|path| *path == filename || path.ends_with(&nested))
        .map(str::to_owned)
        .collect()
}

pub fn track_delim(stack: &mut Vec<(u8, u32)>, op: &str, line: u32) -> Result<(), LowerError> {
    match op {
        "#[" | "[" => stack.push((b'[', line)),
        "{" => stack.push((b'{', line)),
        "(" => stack.push((b'(', line)),
        "}" | ")" | "]" => {
            let expected = match op {
                "}" => b'{',
                ")" => b'(',
                _ => b'[',
            };
            if !matches!(stack.pop(), Some((open, _)) if open == expected) {
                return Err(LowerError::Unparsable(format!(
                    "unexpected {op:?} at line {line}"
                )));
            }
        }
        _ => {}
    }
    Ok(())
}

pub fn find_arrow_expr_end<T: ScanToken>(tokens: &[T], start: usize) -> usize {
    let mut depth = 0usize;
    for (idx, tok) in tokens.iter().enumerate().skip(start) {
        match tok.text() {
            "(" | "[" | "{" | "#[" => depth += 1,
            ")" | "]" | "}" if depth == 0 => return idx.saturating_sub(1),
            ")" | "]" | "}" => depth -= 1,
            ";" | "," if depth == 0 => return idx.saturating_sub(1),
            _ => {}
        }
    }
    tokens.len().saturating_sub(1)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RelativeFileResolution {
    Resolved(String),
    Ignored,
    Unresolved(String),
}

pub fn resolve_relative_file(
    files: &HashSet<String>,
    importer: &str,
    rel_uri: &str,
    ignore_vendor: bool,
) -> RelativeFileResolution {
    if rel_uri.starts_with('/') {
        return RelativeFileResolution::Unresolved(format!(
            "{rel_uri:?} is an absolute path, which depends on the machine"
        ));
    }
    let parent = importer.rsplit_once('/').map_or("", |(dir, _)| dir);
    let Some(joined) = normalize_relative_path(parent, rel_uri) else {
        return RelativeFileResolution::Unresolved(format!(
            "{rel_uri:?} leads outside the repository"
        ));
    };
    if ignore_vendor && joined.split('/').any(|seg| seg == "vendor") {
        return RelativeFileResolution::Ignored;
    }
    if files.contains(&joined) {
        if joined == importer {
            RelativeFileResolution::Ignored
        } else {
            RelativeFileResolution::Resolved(joined)
        }
    } else {
        RelativeFileResolution::Unresolved(format!("no file of the repository matches {rel_uri:?}"))
    }
}

pub const CALIBRATION_PROVENANCE: &str =
    "ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651";

pub fn calibrated_source(panel: &str) -> String {
    format!("codeint stratified panel of {panel}, {CALIBRATION_PROVENANCE}")
}

pub struct CoreReferenceRanges {
    pub erosion: (f64, f64),
    pub cognitive_complexity: (f64, f64),
    pub verbosity: (f64, f64),
    pub duplication: (f64, f64),
    pub import_cycles: Option<(f64, f64)>,
}

impl CoreReferenceRanges {
    pub const fn new(
        erosion: (f64, f64),
        cognitive_complexity: (f64, f64),
        verbosity: (f64, f64),
        duplication: (f64, f64),
        import_cycles: Option<(f64, f64)>,
    ) -> Self {
        Self {
            erosion,
            cognitive_complexity,
            verbosity,
            duplication,
            import_cycles,
        }
    }

    pub fn build_calibrated(self, panel: &str) -> Vec<ReferenceRange> {
        self.build(&calibrated_source(panel))
    }

    pub fn build(self, source: &str) -> Vec<ReferenceRange> {
        let mut ranges = build_reference_ranges(
            source,
            [
                ("erosion", 4, self.erosion.0, self.erosion.1),
                (
                    "cognitive_complexity",
                    4,
                    self.cognitive_complexity.0,
                    self.cognitive_complexity.1,
                ),
                ("verbosity", 5, self.verbosity.0, self.verbosity.1),
                ("duplication", 4, self.duplication.0, self.duplication.1),
            ],
        );
        if let Some((low, high)) = self.import_cycles {
            ranges.extend(build_reference_ranges(
                source,
                [("import_cycles", 5, low, high)],
            ));
        }
        ranges
    }
}

pub fn paths_with_suffix<'a, P: AsRef<str>>(
    repository_paths: &'a [P],
    suffix: &str,
) -> HashSet<&'a str> {
    repository_paths
        .iter()
        .map(AsRef::as_ref)
        .filter(|path| path.ends_with(suffix))
        .collect()
}

pub fn build_reference_ranges<const N: usize>(
    source: &str,
    entries: [(&str, u32, f64, f64); N],
) -> Vec<ReferenceRange> {
    entries
        .into_iter()
        .map(|(metric, metric_version, low, high)| ReferenceRange {
            metric: metric.to_owned(),
            metric_version,
            low,
            high,
            source: source.to_owned(),
        })
        .collect()
}

pub fn manifest_root_excluding<'a>(
    path: &'a str,
    file_name: &str,
    ignored_dirs: &[&str],
) -> Option<&'a str> {
    if path == file_name {
        return Some("");
    }
    let dir = path.strip_suffix(file_name)?.strip_suffix('/')?;
    (!dir.split('/').any(|seg| ignored_dirs.contains(&seg))).then_some(dir)
}

pub fn analyze_parsed_manifests<'a, Doc>(
    manifests: &'a [Manifest],
    root_manifest_path: &str,
    parse_one: impl Fn(&'a Manifest) -> Option<Result<(String, Doc), WorkspaceError>>,
    discover: impl FnOnce(
        &'a [Manifest],
        &[(String, String, Doc)],
    ) -> Result<Vec<String>, WorkspaceError>,
    include_owner: impl Fn(&Doc) -> bool,
    extract_declared: impl FnOnce(&[(String, String, Doc)]) -> Vec<DeclaredDep>,
) -> ManifestAnalysis {
    let mut invalid_manifests = Vec::new();
    let mut invalid_paths = HashSet::new();
    let mut parsed = Vec::new();
    for manifest in manifests {
        let Some(result) = parse_one(manifest) else {
            continue;
        };
        match result {
            Ok((root, doc)) => parsed.push((root, manifest.path.clone(), doc)),
            Err(error) => {
                invalid_paths.insert(manifest.path.as_str());
                invalid_manifests.push(error);
            }
        }
    }
    let workspace_packages = if !invalid_paths.contains(root_manifest_path)
        && parsed.iter().any(|(_, path, _)| path == root_manifest_path)
    {
        match discover(manifests, &parsed) {
            Ok(members) => members,
            Err(error) => {
                invalid_manifests.push(error);
                parsed.retain(|(_, path, _)| path != root_manifest_path);
                Vec::new()
            }
        }
    } else {
        Vec::new()
    };
    let dependency_manifests = parsed
        .iter()
        .filter(|(_, _, doc)| include_owner(doc))
        .map(|(package_root, path, _)| DependencyManifestOwner {
            package_root: package_root.clone(),
            path: path.clone(),
        })
        .collect();
    let declared_dependencies = extract_declared(&parsed);
    ManifestAnalysis {
        workspace_packages,
        invalid_manifests,
        dependency_manifests,
        declared_dependencies,
        manifest_used_dependencies: Vec::new(),
        root_dependency_inheritance: Vec::new(),
    }
}

pub fn sort_package_roots<'a>(roots: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    let mut sorted: Vec<&'a str> = roots.into_iter().collect();
    sorted.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    sorted.dedup();
    sorted
}

pub fn owning_package_root<'a>(path: &str, sorted_roots: &[&'a str]) -> Option<&'a str> {
    for &root in sorted_roots {
        if root.is_empty() {
            return Some("");
        }
        if path
            .strip_prefix(root)
            .is_some_and(|rest| rest.starts_with('/'))
        {
            return Some(root);
        }
    }
    None
}

pub fn filter_declared_used_dependencies<S: std::hash::BuildHasher>(
    declared: &[DeclaredDep],
    candidates_by_root: &HashMap<&str, HashSet<String, S>>,
) -> Vec<PackageDependency> {
    let mut used = BTreeSet::new();
    for dep in declared {
        if !matches!(dep.kind, DepKind::Runtime | DepKind::Dev) {
            continue;
        }
        if candidates_by_root
            .get(dep.package_root.as_str())
            .is_some_and(|names| names.contains(&dep.name))
        {
            used.insert((dep.package_root.clone(), dep.name.clone()));
        }
    }
    used.into_iter()
        .map(|(package_root, name)| PackageDependency { package_root, name })
        .collect()
}

const SENSITIVE_NAME_SUBSTRINGS: &[&str] = &[
    "password",
    "passwd",
    "secret",
    "token",
    "api_key",
    "apikey",
    "private_key",
    "access_key",
    "auth_key",
    "client_secret",
    "signing_key",
    "encryption_key",
];

const NON_SECRET_SUFFIXES: &[&str] = &[
    "_cmd",
    "_command",
    "_count",
    "_dir",
    "_directory",
    "_enabled",
    "_endpoint",
    "_env",
    "_file",
    "_header",
    "_hint",
    "_host",
    "_label",
    "_len",
    "_length",
    "_message",
    "_msg",
    "_name",
    "_path",
    "_pattern",
    "_policy",
    "_port",
    "_prefix",
    "_prompt",
    "_regex",
    "_required",
    "_scope",
    "_suffix",
    "_timeout",
    "_ttl",
    "_type",
    "_uri",
    "_url",
    "_var",
];

const PLACEHOLDER_LITERALS: &[&str] = &[
    "changeme",
    "dummy",
    "example",
    "fake",
    "false",
    "fixme",
    "none",
    "null",
    "placeholder",
    "replace_me",
    "test",
    "todo",
    "true",
];

const PREFIXED_SECRETS: &[(&str, usize)] = &[
    ("ghp_", 16),
    ("gho_", 16),
    ("ghu_", 16),
    ("ghs_", 16),
    ("ghr_", 16),
    ("github_pat_", 16),
    ("glpat-", 16),
    ("sk_live_", 16),
    ("sk_test_", 16),
    ("rk_live_", 16),
    ("sk-", 20),
    ("xoxb-", 10),
    ("xoxp-", 10),
    ("xoxa-", 10),
    ("xoxr-", 10),
];

const PROJECT_KEY_SHAPES: &[&str] = &["proj-", "svcacct-", "admin-", "ant-"];

const MIN_SECRET_LITERAL_LEN: usize = 6;

pub fn is_sensitive_secret_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if NON_SECRET_SUFFIXES
        .iter()
        .any(|suffix| lower.ends_with(suffix))
    {
        return false;
    }
    SENSITIVE_NAME_SUBSTRINGS
        .iter()
        .any(|sub| lower.contains(sub))
}

fn is_non_secret_shape(trimmed: &str) -> bool {
    if trimmed.starts_with('<') && trimmed.ends_with('>') {
        return true;
    }
    let has_path_marker = trimmed.starts_with('/')
        || trimmed.starts_with('\\')
        || trimmed.contains(":\\")
        || trimmed.contains("://");
    has_path_marker
        || trimmed.bytes().all(|b| b.is_ascii_digit())
        || trimmed.contains(char::is_whitespace)
}

fn is_placeholder_secret(trimmed: &str) -> bool {
    let lower = trimmed.to_ascii_lowercase();
    lower.starts_with("your_")
        || lower.starts_with("your-")
        || lower.contains("xxx")
        || PLACEHOLDER_LITERALS.contains(&lower.as_str())
}

pub fn is_secret_literal_value(value: &str) -> bool {
    let trimmed = value.trim();
    trimmed.len() >= MIN_SECRET_LITERAL_LEN
        && !is_non_secret_shape(trimmed)
        && !is_placeholder_secret(trimmed)
}

pub fn has_known_secret_token(text: &str) -> bool {
    if text.contains("-----BEGIN ") && text.contains("PRIVATE KEY-----") {
        return true;
    }
    let bytes = text.as_bytes();
    let has_aws_key = bytes.windows(20).any(|win| {
        &win[..4] == b"AKIA"
            && win[4..]
                .iter()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
    });
    has_aws_key
        || PREFIXED_SECRETS
            .iter()
            .any(|&(prefix, min_tail)| has_prefixed_secret_token(text, prefix, min_tail))
}

fn has_prefixed_secret_token(text: &str, prefix: &str, min_tail: usize) -> bool {
    let bytes = text.as_bytes();
    text.match_indices(prefix).any(|(pos, _)| {
        let boundary = pos == 0
            || !(bytes[pos - 1].is_ascii_alphanumeric() || matches!(bytes[pos - 1], b'_' | b'-'));
        if !boundary {
            return false;
        }
        let tail = &text[pos + prefix.len()..];
        let count = tail
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
            .count();
        if count < min_tail {
            return false;
        }
        if prefix != "sk-" {
            return true;
        }
        let leading_alnum = tail.bytes().take_while(u8::is_ascii_alphanumeric).count();
        leading_alnum >= min_tail
            || PROJECT_KEY_SHAPES
                .iter()
                .any(|shape| tail.starts_with(shape))
    })
}
