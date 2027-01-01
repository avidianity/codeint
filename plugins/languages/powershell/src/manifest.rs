#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use codeint_model::language::{DeclaredDep, DepKind, DependencyManifestOwner, WorkspaceError};
use codeint_model::scan::build_manifest_analysis;
use codeint_model::{
    Manifest, ManifestAnalysis, RepoPath, has_extension_ci, has_folder_named_ci, path_file_name,
};

use crate::lexer::{self, PsToken, PsTokenKind};

const IGNORED_DIRS: &[&str] = &["vendor", "third_party", "node_modules", ".git"];

const MODULE_MANIFEST_KEYS: &[&str] = &[
    "rootmodule",
    "moduletoprocess",
    "moduleversion",
    "guid",
    "nestedmodules",
    "requiredmodules",
    "scriptstoprocess",
    "functionstoexport",
    "cmdletstoexport",
    "aliasestoexport",
    "variablestoexport",
    "dscresourcestoexport",
    "powershellversion",
    "compatiblepseditions",
    "modulelist",
    "requiredassemblies",
    "formatstoprocess",
    "typestoprocess",
    "privatedata",
];

const BUILTIN_MODULES: &[&str] = &[
    "CimCmdlets",
    "ISE",
    "Microsoft.PowerShell.Archive",
    "Microsoft.PowerShell.Core",
    "Microsoft.PowerShell.Diagnostics",
    "Microsoft.PowerShell.Host",
    "Microsoft.PowerShell.LocalAccounts",
    "Microsoft.PowerShell.Management",
    "Microsoft.PowerShell.ODataUtils",
    "Microsoft.PowerShell.Operation.Validation",
    "Microsoft.PowerShell.PSResourceGet",
    "Microsoft.PowerShell.Security",
    "Microsoft.PowerShell.Utility",
    "Microsoft.WSMan.Management",
    "PackageManagement",
    "PowerShellGet",
    "PSDesiredStateConfiguration",
    "PSDiagnostics",
    "PSReadLine",
    "PSScheduledJob",
    "PSWorkflow",
    "PSWorkflowUtility",
    "ThreadJob",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ExportSpec {
    Unspecified,
    Wildcard,
    Explicit(Vec<String>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ModuleSpec {
    pub(crate) name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Psd1Manifest {
    pub(crate) manifest_path: String,
    pub(crate) package_root: String,
    pub(crate) module_name: String,
    pub(crate) root_module: Option<String>,
    pub(crate) nested_modules: Vec<ModuleSpec>,
    pub(crate) scripts_to_process: Vec<String>,
    pub(crate) required_modules: Vec<ModuleSpec>,
    pub(crate) functions_to_export: ExportSpec,
    pub(crate) cmdlets_to_export: ExportSpec,
    pub(crate) aliases_to_export: ExportSpec,
}

pub(crate) struct WorkspaceManifests {
    pub(crate) modules: Vec<Psd1Manifest>,
    pub(crate) invalid_manifests: Vec<WorkspaceError>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Psd1Value {
    String(String),
    Array(Vec<Psd1Value>),
    Table(BTreeMap<String, Psd1Value>),
    Other,
}

pub(crate) fn manifest_paths(repository_paths: &[RepoPath]) -> Vec<String> {
    let unique: BTreeSet<String> = repository_paths
        .iter()
        .map(RepoPath::as_str)
        .filter(|path| !has_ignored_folder(path) && is_psd1_path(path))
        .map(str::to_owned)
        .collect();
    unique.into_iter().collect()
}

pub(crate) fn analyze_manifests(manifests: &[Manifest]) -> ManifestAnalysis {
    let parsed = parse_workspace(manifests);
    let local_module_names: BTreeSet<String> = parsed
        .modules
        .iter()
        .map(|module| module.module_name.to_ascii_lowercase())
        .collect();

    let mut workspace_packages = BTreeSet::new();
    let mut dependency_manifests = Vec::new();
    let mut deps_by_key: BTreeMap<(String, String), String> = BTreeMap::new();

    for module in &parsed.modules {
        if !module.package_root.is_empty() {
            workspace_packages.insert(module.package_root.clone());
        }
        dependency_manifests.push(DependencyManifestOwner {
            package_root: module.package_root.clone(),
            path: module.manifest_path.clone(),
        });
        collect_external_required_modules(module, &local_module_names, &mut deps_by_key);
    }

    let declared_dependencies: Vec<DeclaredDep> = deps_by_key
        .into_iter()
        .map(|((package_root, _), name)| DeclaredDep {
            package_root,
            name,
            kind: DepKind::Runtime,
        })
        .collect();

    build_manifest_analysis(
        workspace_packages,
        dependency_manifests,
        declared_dependencies,
        parsed.invalid_manifests,
    )
}

fn collect_external_required_modules(
    module: &Psd1Manifest,
    local_module_names: &BTreeSet<String>,
    deps_by_key: &mut BTreeMap<(String, String), String>,
) {
    for req in &module.required_modules {
        let trimmed = req.name.trim();
        if trimmed.is_empty()
            || looks_like_file_path(trimmed)
            || is_builtin_module(trimmed)
            || local_module_names.contains(&trimmed.to_ascii_lowercase())
        {
            continue;
        }
        let key = (module.package_root.clone(), trimmed.to_ascii_lowercase());
        deps_by_key.entry(key).or_insert_with(|| trimmed.to_owned());
    }
}

pub(crate) fn parse_workspace(manifests: &[Manifest]) -> WorkspaceManifests {
    let mut modules = Vec::new();
    let mut invalid_manifests = Vec::new();
    let mut seen_invalid = BTreeSet::new();
    for manifest in manifests {
        if has_ignored_folder(&manifest.path) || !is_psd1_path(&manifest.path) {
            continue;
        }
        match parse_psd1_manifest(&manifest.path, &manifest.text) {
            Ok(Some(module)) => modules.push(module),
            Ok(None) => {}
            Err(error) => {
                if seen_invalid.insert(error.path.clone()) {
                    invalid_manifests.push(error);
                }
            }
        }
    }
    modules.sort_by(|left, right| left.manifest_path.cmp(&right.manifest_path));
    WorkspaceManifests {
        modules,
        invalid_manifests,
    }
}

pub(crate) fn parse_psd1_manifest(
    path: &str,
    text: &str,
) -> Result<Option<Psd1Manifest>, WorkspaceError> {
    let lexed = lexer::scan(text).map_err(|err| WorkspaceError {
        path: path.to_owned(),
        message: format!("{err:?}"),
    })?;
    let tokens = &lexed.tokens;
    let mut pos = skip_newlines(tokens, 0);
    if pos >= tokens.len() {
        return Err(WorkspaceError {
            path: path.to_owned(),
            message: "manifest file is empty".to_owned(),
        });
    }
    if tokens[pos].is_word_ci("convertfrom-stringdata") {
        return Ok(None);
    }
    let table = parse_hashtable(tokens, &mut pos).map_err(|message| WorkspaceError {
        path: path.to_owned(),
        message,
    })?;
    pos = skip_newlines(tokens, pos);
    if pos < tokens.len() {
        return Err(WorkspaceError {
            path: path.to_owned(),
            message: format!(
                "unexpected trailing token {:?} at line {}",
                tokens[pos].text, tokens[pos].line
            ),
        });
    }
    if !is_module_manifest_table(&table) {
        return Ok(None);
    }
    let root_module = first_non_empty_string(table.get("rootmodule"))
        .or_else(|| first_non_empty_string(table.get("moduletoprocess")));
    let nested_modules = table
        .get("nestedmodules")
        .map(extract_module_specs)
        .unwrap_or_default();
    let scripts_to_process = table
        .get("scriptstoprocess")
        .map(extract_string_list)
        .unwrap_or_default();
    let required_modules = table
        .get("requiredmodules")
        .map(extract_module_specs)
        .unwrap_or_default();
    let functions_to_export = extract_export_spec(table.get("functionstoexport"));
    let cmdlets_to_export = extract_export_spec(table.get("cmdletstoexport"));
    let aliases_to_export = extract_export_spec(table.get("aliasestoexport"));
    let file_name = path_file_name(path);
    let module_name = file_name
        .rsplit_once('.')
        .map_or(file_name, |(stem, _)| stem)
        .to_owned();
    Ok(Some(Psd1Manifest {
        manifest_path: path.to_owned(),
        package_root: parent_dir(path).to_owned(),
        module_name,
        root_module,
        nested_modules,
        scripts_to_process,
        required_modules,
        functions_to_export,
        cmdlets_to_export,
        aliases_to_export,
    }))
}

pub(crate) fn is_builtin_module(name: &str) -> bool {
    BUILTIN_MODULES
        .iter()
        .any(|builtin| name.eq_ignore_ascii_case(builtin))
}

pub(crate) fn is_psd1_path(path: &str) -> bool {
    has_extension_ci(path, &["psd1"])
}

pub(crate) fn parent_dir(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

pub(crate) fn has_ignored_folder(path: &str) -> bool {
    has_folder_named_ci(path, IGNORED_DIRS)
}

pub(crate) fn looks_like_file_path(value: &str) -> bool {
    value.contains('/')
        || value.contains('\\')
        || value.rsplit_once('.').is_some_and(|(stem, ext)| {
            !stem.is_empty()
                && (ext.eq_ignore_ascii_case("ps1")
                    || ext.eq_ignore_ascii_case("psm1")
                    || ext.eq_ignore_ascii_case("psd1"))
        })
}

pub(crate) fn parse_value_from_tokens(
    tokens: &[PsToken],
    pos: &mut usize,
) -> Result<Psd1Value, String> {
    let first = parse_single_value(tokens, pos)?;
    let mut items = Vec::new();
    while *pos < tokens.len() && tokens[*pos].is_op(",") {
        if items.is_empty() {
            items.push(first.clone());
        }
        *pos = skip_newlines(tokens, *pos + 1);
        let next = parse_single_value(tokens, pos)?;
        items.push(next);
    }
    if items.is_empty() {
        Ok(first)
    } else {
        Ok(Psd1Value::Array(items))
    }
}

pub(crate) fn extract_module_specs(value: &Psd1Value) -> Vec<ModuleSpec> {
    let mut specs = Vec::new();
    collect_module_specs(value, &mut specs);
    specs
}

pub(crate) fn unquote_ps_string(raw: &str) -> String {
    if let Some(rest) = raw.strip_prefix('@') {
        return unquote_here_string(rest);
    }
    let Some(first) = raw.chars().next() else {
        return String::new();
    };
    let Some(last) = raw.chars().next_back() else {
        return String::new();
    };
    if raw.len() < first.len_utf8() + last.len_utf8() {
        return String::new();
    }
    let inner = &raw[first.len_utf8()..raw.len() - last.len_utf8()];
    if is_single_quote(first) {
        unescape_single_quoted(inner)
    } else if is_double_quote(first) {
        unescape_double_quoted(inner)
    } else {
        raw.to_owned()
    }
}

fn is_module_manifest_table(table: &BTreeMap<String, Psd1Value>) -> bool {
    MODULE_MANIFEST_KEYS
        .iter()
        .any(|key| table.contains_key(*key))
}

fn parse_delimited_collection<F>(
    tokens: &[PsToken],
    pos: &mut usize,
    close_op: &str,
    unclosed_msg: &str,
    skip_sep: fn(&[PsToken], usize) -> usize,
    mut on_item: F,
) -> Result<(), String>
where
    F: FnMut(&[PsToken], &mut usize) -> Result<(), String>,
{
    loop {
        *pos = skip_sep(tokens, *pos);
        let Some(tok) = tokens.get(*pos) else {
            return Err(unclosed_msg.to_owned());
        };
        if tok.is_op(close_op) {
            *pos += 1;
            return Ok(());
        }
        on_item(tokens, pos)?;
    }
}

fn parse_hashtable(
    tokens: &[PsToken],
    pos: &mut usize,
) -> Result<BTreeMap<String, Psd1Value>, String> {
    if !tokens.get(*pos).is_some_and(|tok| tok.is_op("@{")) {
        return Err("expected PowerShell hashtable '@{'".to_owned());
    }
    *pos += 1;
    let mut map = BTreeMap::new();
    parse_delimited_collection(
        tokens,
        pos,
        "}",
        "unclosed hashtable '@{'",
        skip_separators,
        |toks, cursor| parse_hashtable_entry(toks, cursor, &mut map),
    )?;
    Ok(map)
}

fn parse_hashtable_entry(
    tokens: &[PsToken],
    pos: &mut usize,
    map: &mut BTreeMap<String, Psd1Value>,
) -> Result<(), String> {
    let key = parse_table_key(tokens, pos)?;
    *pos = skip_newlines(tokens, *pos);
    if !tokens.get(*pos).is_some_and(|tok| tok.is_op("=")) {
        return Err(format!("expected '=' after manifest key {key:?}"));
    }
    *pos = skip_newlines(tokens, *pos + 1);
    if is_missing_entry_value(tokens.get(*pos)) {
        return Err(format!("missing value for manifest key {key:?}"));
    }
    let value = parse_value_from_tokens(tokens, pos)?;
    map.insert(key.to_ascii_lowercase(), value);
    if let Some(trailing) = tokens.get(*pos)
        && !is_entry_terminator(trailing)
    {
        return Err(format!(
            "expected separator or '}}' after value for {key:?}, found {:?}",
            trailing.text
        ));
    }
    Ok(())
}

fn is_missing_entry_value(tok: Option<&PsToken>) -> bool {
    tok.is_none_or(|t| t.is_op("}") || t.is_op(";"))
}

fn is_entry_terminator(tok: &PsToken) -> bool {
    tok.is_newline() || tok.is_op(";") || tok.is_op("}")
}

fn parse_table_key(tokens: &[PsToken], pos: &mut usize) -> Result<String, String> {
    let tok = tokens
        .get(*pos)
        .ok_or_else(|| "unexpected end of manifest while reading key".to_owned())?;
    match tok.kind {
        PsTokenKind::Word | PsTokenKind::Number => {
            *pos += 1;
            Ok(tok.text.clone())
        }
        PsTokenKind::String => {
            *pos += 1;
            Ok(unquote_ps_string(&tok.text))
        }
        _ => Err(format!(
            "expected manifest key at line {}, found {:?}",
            tok.line, tok.text
        )),
    }
}

fn parse_single_value(tokens: &[PsToken], pos: &mut usize) -> Result<Psd1Value, String> {
    let tok = tokens
        .get(*pos)
        .ok_or_else(|| "unexpected end of manifest value".to_owned())?;
    if tok.kind == PsTokenKind::Operator {
        return parse_operator_value(tokens, pos, tok);
    }
    if tok.is_newline() {
        return Err(format!(
            "expected value at line {}, found {:?}",
            tok.line, tok.text
        ));
    }
    if is_simple_scalar_followed_by_boundary(tokens, *pos) {
        *pos += 1;
        return Ok(scalar_token_to_value(tok));
    }
    skip_complex_value_expr(tokens, pos);
    Ok(Psd1Value::Other)
}

fn parse_operator_value(
    tokens: &[PsToken],
    pos: &mut usize,
    tok: &PsToken,
) -> Result<Psd1Value, String> {
    match tok.text.as_str() {
        "@{" => parse_hashtable(tokens, pos).map(Psd1Value::Table),
        "@(" => parse_array(tokens, pos).map(Psd1Value::Array),
        "(" => parse_parenthesized_value(tokens, pos),
        "}" | ")" | ";" => Err(format!(
            "expected value at line {}, found {:?}",
            tok.line, tok.text
        )),
        _ => {
            skip_complex_value_expr(tokens, pos);
            Ok(Psd1Value::Other)
        }
    }
}

fn scalar_token_to_value(tok: &PsToken) -> Psd1Value {
    match tok.kind {
        PsTokenKind::String => Psd1Value::String(unquote_ps_string(&tok.text)),
        PsTokenKind::Word => Psd1Value::String(tok.text.clone()),
        _ => Psd1Value::Other,
    }
}

fn parse_array(tokens: &[PsToken], pos: &mut usize) -> Result<Vec<Psd1Value>, String> {
    *pos += 1;
    let mut items = Vec::new();
    parse_delimited_collection(
        tokens,
        pos,
        ")",
        "unclosed array '@('",
        skip_array_separators,
        |toks, cursor| {
            items.push(parse_single_value(toks, cursor)?);
            Ok(())
        },
    )?;
    Ok(items)
}

fn parse_parenthesized_value(tokens: &[PsToken], pos: &mut usize) -> Result<Psd1Value, String> {
    *pos += 1;
    *pos = skip_newlines(tokens, *pos);
    if *pos < tokens.len() && tokens[*pos].is_op(")") {
        *pos += 1;
        return Ok(Psd1Value::Array(Vec::new()));
    }
    let inner = parse_value_from_tokens(tokens, pos)?;
    *pos = skip_newlines(tokens, *pos);
    if *pos < tokens.len() && tokens[*pos].is_op(")") {
        *pos += 1;
        return Ok(inner);
    }
    let mut depth = 1usize;
    while *pos < tokens.len() && depth > 0 {
        match tokens[*pos].text.as_str() {
            "(" | "$(" | "@(" => depth += 1,
            ")" => depth -= 1,
            _ => {}
        }
        *pos += 1;
    }
    Ok(Psd1Value::Other)
}

fn is_simple_scalar_followed_by_boundary(tokens: &[PsToken], idx: usize) -> bool {
    let tok = &tokens[idx];
    if !matches!(
        tok.kind,
        PsTokenKind::String | PsTokenKind::Word | PsTokenKind::Number | PsTokenKind::Variable
    ) {
        return false;
    }
    match tokens.get(idx + 1) {
        None => true,
        Some(next) => {
            next.is_newline()
                || next.is_op(",")
                || next.is_op(";")
                || next.is_op("}")
                || next.is_op(")")
        }
    }
}

fn is_complex_value_boundary(tok: &PsToken) -> bool {
    tok.is_newline() || tok.is_op(",") || tok.is_op(";") || tok.is_op("}") || tok.is_op(")")
}

fn step_delim_depth(depth: usize, tok: &PsToken) -> usize {
    if tok.kind != PsTokenKind::Operator {
        return depth;
    }
    match tok.text.as_str() {
        "(" | "$(" | "@(" | "{" | "@{" | "[" => depth + 1,
        ")" | "}" | "]" => depth.saturating_sub(1),
        _ => depth,
    }
}

fn skip_complex_value_expr(tokens: &[PsToken], pos: &mut usize) {
    if tokens.get(*pos).is_some_and(|tok| tok.is_word_ci("if")) {
        skip_conditional_value_expr(tokens, pos);
    }
    let mut depth = 0usize;
    while *pos < tokens.len() {
        let tok = &tokens[*pos];
        if depth == 0 && is_complex_value_boundary(tok) {
            break;
        }
        depth = step_delim_depth(depth, tok);
        *pos += 1;
    }
}

fn skip_conditional_value_expr(tokens: &[PsToken], pos: &mut usize) {
    loop {
        if !advance_conditional_branch(tokens, pos) {
            break;
        }
        let next = skip_newlines(tokens, *pos);
        if !tokens
            .get(next)
            .is_some_and(|t| t.is_word_ci("elseif") || t.is_word_ci("else"))
        {
            break;
        }
        *pos = next;
    }
}

fn advance_conditional_branch(tokens: &[PsToken], pos: &mut usize) -> bool {
    if tokens
        .get(*pos)
        .is_some_and(|t| t.is_word_ci("if") || t.is_word_ci("elseif"))
    {
        *pos = skip_newlines(tokens, *pos + 1);
        skip_balanced_group(tokens, pos, "(");
        *pos = skip_newlines(tokens, *pos);
        skip_balanced_group(tokens, pos, "{");
        return true;
    }
    if tokens.get(*pos).is_some_and(|t| t.is_word_ci("else")) {
        *pos = skip_newlines(tokens, *pos + 1);
        skip_balanced_group(tokens, pos, "{");
    }
    false
}

fn skip_balanced_group(tokens: &[PsToken], pos: &mut usize, open: &str) {
    if !tokens.get(*pos).is_some_and(|tok| tok.is_op(open)) {
        return;
    }
    let mut depth = 0usize;
    while *pos < tokens.len() {
        depth = step_delim_depth(depth, &tokens[*pos]);
        *pos += 1;
        if depth == 0 {
            break;
        }
    }
}

fn skip_newlines(tokens: &[PsToken], mut pos: usize) -> usize {
    while pos < tokens.len() && tokens[pos].is_newline() {
        pos += 1;
    }
    pos
}

fn skip_separators(tokens: &[PsToken], mut pos: usize) -> usize {
    while pos < tokens.len() && (tokens[pos].is_newline() || tokens[pos].is_op(";")) {
        pos += 1;
    }
    pos
}

fn skip_array_separators(tokens: &[PsToken], mut pos: usize) -> usize {
    while pos < tokens.len()
        && (tokens[pos].is_newline() || tokens[pos].is_op(";") || tokens[pos].is_op(","))
    {
        pos += 1;
    }
    pos
}

fn first_non_empty_string(value: Option<&Psd1Value>) -> Option<String> {
    match value? {
        Psd1Value::String(s) => {
            let trimmed = s.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_owned())
        }
        Psd1Value::Array(items) => items
            .iter()
            .find_map(|item| first_non_empty_string(Some(item))),
        _ => None,
    }
}

fn extract_string_list(value: &Psd1Value) -> Vec<String> {
    let mut out = Vec::new();
    collect_strings(value, &mut out);
    out
}

fn collect_strings(value: &Psd1Value, out: &mut Vec<String>) {
    match value {
        Psd1Value::String(s) => {
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                out.push(trimmed.to_owned());
            }
        }
        Psd1Value::Array(items) => {
            for item in items {
                collect_strings(item, out);
            }
        }
        Psd1Value::Table(_) | Psd1Value::Other => {}
    }
}

fn collect_module_specs(value: &Psd1Value, out: &mut Vec<ModuleSpec>) {
    match value {
        Psd1Value::String(s) => {
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                out.push(ModuleSpec {
                    name: trimmed.to_owned(),
                });
            }
        }
        Psd1Value::Table(map) => {
            if let Some(name) = first_non_empty_string(map.get("modulename")) {
                out.push(ModuleSpec { name });
            }
        }
        Psd1Value::Array(items) => {
            for item in items {
                collect_module_specs(item, out);
            }
        }
        Psd1Value::Other => {}
    }
}

fn extract_export_spec(value: Option<&Psd1Value>) -> ExportSpec {
    let Some(val) = value else {
        return ExportSpec::Unspecified;
    };
    let names = extract_string_list(val);
    if names.iter().any(|name| name == "*") {
        ExportSpec::Wildcard
    } else {
        ExportSpec::Explicit(names)
    }
}

fn unquote_here_string(after_at: &str) -> String {
    let Some(first) = after_at.chars().next() else {
        return String::new();
    };
    let Some(nl_pos) = after_at.find('\n') else {
        return String::new();
    };
    let body_with_closer = &after_at[nl_pos + 1..];
    let body = body_with_closer
        .strip_suffix('@')
        .and_then(|s| s.chars().next_back().map(|q| &s[..s.len() - q.len_utf8()]))
        .map(|s| s.strip_suffix('\n').unwrap_or(s))
        .map(|s| s.strip_suffix('\r').unwrap_or(s))
        .unwrap_or("");
    if is_double_quote(first) {
        unescape_double_quoted(body)
    } else {
        body.to_owned()
    }
}

fn unescape_single_quoted(inner: &str) -> String {
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars().peekable();
    while let Some(ch) = chars.next() {
        if is_single_quote(ch) && chars.peek().copied().is_some_and(is_single_quote) {
            chars.next();
            out.push('\'');
        } else {
            out.push(ch);
        }
    }
    out
}

fn unescape_double_quoted(inner: &str) -> String {
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '`' {
            if let Some(escaped) = chars.next() {
                match escaped {
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    '0' => out.push('\0'),
                    other => out.push(other),
                }
            }
        } else if is_double_quote(ch) && chars.peek().copied().is_some_and(is_double_quote) {
            chars.next();
            out.push('"');
        } else {
            out.push(ch);
        }
    }
    out
}

fn is_single_quote(ch: char) -> bool {
    matches!(ch, '\'' | '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{201b}')
}

fn is_double_quote(ch: char) -> bool {
    matches!(ch, '"' | '\u{201c}' | '\u{201d}' | '\u{201e}')
}
