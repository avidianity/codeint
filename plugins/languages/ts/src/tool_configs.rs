pub(crate) mod parsers;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};

use codeint_model::language::{DeclaredDep, Manifest, PackageDependency};
use codeint_model::scan::{
    filter_declared_used_dependencies, owning_package_root, sort_package_roots,
};
use serde_json::Value;

use parsers::{
    advance_quoted, extract_css_specifiers, extract_js_strings_and_plugin_keys,
    normalize_package_specifier, parse_jsonc, parse_yaml_or_jsonc,
};

const IGNORED_CONFIG_DIRS: [&str; 7] = [
    "node_modules",
    "vendor",
    "dist",
    "build",
    ".next",
    "out",
    "coverage",
];

const JS_TS_EXTS: [&str; 6] = ["js", "cjs", "mjs", "ts", "cts", "mts"];
const RC_DATA_EXTS: [&str; 3] = ["json", "yml", "yaml"];
const STYLESHEET_EXTS: [&str; 4] = [".css", ".scss", ".sass", ".less"];
const SFC_EXTS: [&str; 3] = [".vue", ".svelte", ".astro"];

#[derive(Clone, Copy)]
enum ConfigKind {
    Tsconfig,
    Postcss,
    Tailwind,
    Css,
    SfcStyle,
    ComponentsJson,
    Playwright,
    Vitest,
    Vite,
    Commitlint,
    Eslint,
}

const PREFIX_CONFIGS: [(&str, ConfigKind); 4] = [
    ("tailwind.config.", ConfigKind::Tailwind),
    ("playwright.config.", ConfigKind::Playwright),
    ("vitest.config.", ConfigKind::Vitest),
    ("vite.config.", ConfigKind::Vite),
];

pub(crate) fn is_tool_config_path(path: &str) -> bool {
    !has_ignored_dir(path) && classify_config(file_name(path)).is_some()
}

pub(crate) fn extract_manifest_used_dependencies(
    manifests: &[Manifest],
    active_roots: &[&str],
    workspace_members: &[String],
    declared: &[DeclaredDep],
) -> Vec<PackageDependency> {
    if active_roots.is_empty() || declared.is_empty() {
        return Vec::new();
    }
    let sorted_roots = sort_package_roots(active_roots.iter().copied());
    let mut candidates_by_root: HashMap<&str, HashSet<String>> = HashMap::new();
    for manifest in manifests {
        if has_ignored_dir(&manifest.path) {
            continue;
        }
        let Some(kind) = classify_config(file_name(&manifest.path)) else {
            continue;
        };
        let Some(owner) = owning_package_root(&manifest.path, &sorted_roots) else {
            continue;
        };
        let entry = candidates_by_root.entry(owner).or_default();
        collect_config_candidates(kind, &manifest.path, &manifest.text, entry);
    }

    propagate_to_workspace_root(&mut candidates_by_root, active_roots, workspace_members);
    filter_declared_used_dependencies(declared, &candidates_by_root)
}

fn propagate_to_workspace_root<'a>(
    candidates_by_root: &mut HashMap<&'a str, HashSet<String>>,
    active_roots: &[&'a str],
    workspace_members: &[String],
) {
    if !active_roots.contains(&"") {
        return;
    }
    let mut inherited = Vec::new();
    for member in workspace_members {
        if let Some(names) = candidates_by_root.get(member.as_str()) {
            inherited.extend(names.iter().cloned());
        }
    }
    if !inherited.is_empty() {
        candidates_by_root.entry("").or_default().extend(inherited);
    }
}

fn has_ignored_dir(path: &str) -> bool {
    path.split('/')
        .any(|segment| IGNORED_CONFIG_DIRS.contains(&segment))
}

fn file_name(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, name)| name)
}

fn classify_config(name: &str) -> Option<ConfigKind> {
    if name.starts_with("tsconfig") && name.ends_with(".json") {
        return Some(ConfigKind::Tsconfig);
    }
    if name == "components.json" {
        return Some(ConfigKind::ComponentsJson);
    }
    if has_file_ext(name, &STYLESHEET_EXTS) {
        return Some(ConfigKind::Css);
    }
    if has_file_ext(name, &SFC_EXTS) {
        return Some(ConfigKind::SfcStyle);
    }
    for (prefix, kind) in PREFIX_CONFIGS {
        if has_config_ext(name, prefix, &JS_TS_EXTS) {
            return Some(kind);
        }
    }
    classify_rc_config(name)
}

fn classify_rc_config(name: &str) -> Option<ConfigKind> {
    if is_postcss_config(name) {
        Some(ConfigKind::Postcss)
    } else if is_commitlint_config(name) {
        Some(ConfigKind::Commitlint)
    } else if is_eslint_config(name) {
        Some(ConfigKind::Eslint)
    } else {
        None
    }
}

fn has_config_ext(name: &str, prefix: &str, exts: &[&str]) -> bool {
    name.strip_prefix(prefix)
        .is_some_and(|ext| exts.contains(&ext))
}

fn has_file_ext(name: &str, exts: &[&str]) -> bool {
    exts.iter()
        .any(|ext| name.len() > ext.len() && name.ends_with(ext))
}

fn is_postcss_config(name: &str) -> bool {
    name == ".postcssrc"
        || name == "postcss.config.json"
        || has_config_ext(name, "postcss.config.", &JS_TS_EXTS)
        || has_config_ext(name, ".postcssrc.", &JS_TS_EXTS)
        || has_config_ext(name, ".postcssrc.", &RC_DATA_EXTS)
}

fn is_commitlint_config(name: &str) -> bool {
    name == ".commitlintrc"
        || has_config_ext(name, "commitlint.config.", &JS_TS_EXTS)
        || has_config_ext(name, ".commitlintrc.", &JS_TS_EXTS)
        || has_config_ext(name, ".commitlintrc.", &RC_DATA_EXTS)
}

fn is_eslint_config(name: &str) -> bool {
    name == ".eslintrc"
        || has_config_ext(name, "eslint.config.", &JS_TS_EXTS)
        || has_config_ext(name, ".eslintrc.", &["js", "cjs", "mjs"])
        || has_config_ext(name, ".eslintrc.", &RC_DATA_EXTS)
}

fn is_data_config_path(path: &str) -> bool {
    let name = file_name(path);
    matches!(name, ".postcssrc" | ".commitlintrc" | ".eslintrc")
        || name.ends_with(".json")
        || name.ends_with(".yml")
        || name.ends_with(".yaml")
}

fn collect_config_candidates(kind: ConfigKind, path: &str, text: &str, out: &mut HashSet<String>) {
    match kind {
        ConfigKind::Tsconfig => collect_tsconfig(text, out),
        ConfigKind::Postcss => collect_postcss(path, text, out),
        ConfigKind::Tailwind => collect_tailwind(text, out),
        ConfigKind::Css => collect_stylesheet(text, !path.ends_with(".css"), out),
        ConfigKind::SfcStyle => collect_sfc_styles(path, text, out),
        ConfigKind::ComponentsJson => collect_components_json(text, out),
        other => collect_tooling_candidates(other, path, text, out),
    }
}

fn collect_tooling_candidates(kind: ConfigKind, path: &str, text: &str, out: &mut HashSet<String>) {
    match kind {
        ConfigKind::Playwright => collect_playwright(text, out),
        ConfigKind::Vitest => collect_vitest_or_vite("vitest", text, out),
        ConfigKind::Vite => collect_vitest_or_vite("vite", text, out),
        ConfigKind::Commitlint => collect_commitlint(path, text, out),
        ConfigKind::Eslint => collect_eslint(path, text, out),
        _ => {}
    }
}

fn push_normalized(raw: &str, out: &mut HashSet<String>) {
    if let Some(pkg) = normalize_package_specifier(raw) {
        out.insert(pkg);
    }
}

fn collect_tsconfig(text: &str, out: &mut HashSet<String>) {
    out.insert("typescript".to_owned());
    let Some(doc) = parse_jsonc(text) else {
        return;
    };
    collect_string_or_array(doc.get("extends"), |value| push_normalized(value, out));
    let Some(compiler_options) = doc.get("compilerOptions").and_then(Value::as_object) else {
        return;
    };
    if let Some(types) = compiler_options.get("types").and_then(Value::as_array) {
        for entry in types.iter().filter_map(Value::as_str) {
            push_normalized(entry, out);
            let trimmed = entry.trim();
            if !trimmed.is_empty() && !trimmed.starts_with('@') {
                push_normalized(&format!("@types/{trimmed}"), out);
            }
        }
    }
    if let Some(plugins) = compiler_options.get("plugins").and_then(Value::as_array) {
        for name in plugins
            .iter()
            .filter_map(|item| item.get("name").and_then(Value::as_str))
        {
            push_normalized(name, out);
        }
    }
}

fn collect_postcss(path: &str, text: &str, out: &mut HashSet<String>) {
    out.insert("postcss".to_owned());
    if is_data_config_path(path) {
        if let Some(doc) = parse_yaml_or_jsonc(text) {
            collect_postcss_plugins_value(doc.get("plugins"), out);
        }
        return;
    }
    let (strings, plugin_keys) = extract_js_strings_and_plugin_keys(text);
    for candidate in strings.into_iter().chain(plugin_keys) {
        push_normalized(&candidate, out);
    }
}

fn collect_postcss_plugins_value(plugins: Option<&Value>, out: &mut HashSet<String>) {
    match plugins {
        Some(Value::Object(map)) => {
            for key in map.keys() {
                push_normalized(key, out);
            }
        }
        Some(Value::Array(items)) => {
            for item in items {
                if let Some(name) = item.as_str() {
                    push_normalized(name, out);
                } else if let Some(name) = item
                    .as_array()
                    .and_then(|pair| pair.first())
                    .and_then(Value::as_str)
                {
                    push_normalized(name, out);
                }
            }
        }
        _ => {}
    }
}

fn collect_tailwind(text: &str, out: &mut HashSet<String>) {
    out.insert("tailwindcss".to_owned());
    let (strings, _) = extract_js_strings_and_plugin_keys(text);
    for literal in strings {
        push_normalized(&literal, out);
    }
}

fn collect_sfc_styles(path: &str, text: &str, out: &mut HashSet<String>) {
    let Ok(extracted) = crate::sfc::extract(path, text) else {
        return;
    };
    for style in extracted.styles {
        collect_stylesheet(style, true, out);
    }
}

fn collect_stylesheet(text: &str, allow_line_comments: bool, out: &mut HashSet<String>) {
    let cleaned = strip_style_comments(text, allow_line_comments);
    for spec in extract_css_specifiers(&cleaned) {
        push_style_specifier(&spec, out);
    }
    for spec in extract_preprocessor_specifiers(&cleaned) {
        push_style_specifier(&spec, out);
    }
}

fn push_style_specifier(raw: &str, out: &mut HashSet<String>) {
    let trimmed = raw.trim();
    let stripped = trimmed.strip_prefix('~').unwrap_or(trimmed);
    push_normalized(stripped, out);
}

fn is_line_comment_start(bytes: &[u8], index: usize, allow_line_comments: bool) -> bool {
    allow_line_comments
        && bytes[index..].starts_with(b"//")
        && (index == 0 || bytes[index - 1] != b':')
}

fn strip_style_comments(text: &str, allow_line_comments: bool) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut chunk_start = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        if matches!(bytes[i], b'"' | b'\'') {
            i = advance_quoted(bytes, i, bytes[i]);
            continue;
        }
        if is_line_comment_start(bytes, i, allow_line_comments) {
            out.push_str(&text[chunk_start..i]);
            i = text[i + 2..]
                .find('\n')
                .map_or(bytes.len(), |off| i + 2 + off);
            chunk_start = i;
            continue;
        }
        if bytes[i..].starts_with(b"/*") {
            out.push_str(&text[chunk_start..i]);
            out.push(' ');
            i = text[i + 2..]
                .find("*/")
                .map_or(bytes.len(), |off| i + 2 + off + 2);
            chunk_start = i;
            continue;
        }
        i += 1;
    }
    out.push_str(&text[chunk_start..]);
    out
}

fn extract_preprocessor_specifiers(cleaned: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = cleaned.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if matches!(bytes[i], b'"' | b'\'') {
            i = advance_quoted(bytes, i, bytes[i]);
            continue;
        }
        if bytes[i] == b'@'
            && let Some((after, allow_less_opts)) = match_preprocessor_at_rule(&cleaned[i..])
        {
            if let Some(spec) = extract_style_target(&cleaned[i + after..], allow_less_opts) {
                out.push(spec);
            }
            i += after;
            continue;
        }
        i += 1;
    }
    out
}

fn match_preprocessor_at_rule(slice: &str) -> Option<(usize, bool)> {
    let bytes = slice.as_bytes();
    for (keyword, allow_less_opts) in [("@use", false), ("@forward", false), ("@import", true)] {
        if bytes.len() > keyword.len()
            && bytes[..keyword.len()].eq_ignore_ascii_case(keyword.as_bytes())
            && bytes[keyword.len()].is_ascii_whitespace()
        {
            return Some((keyword.len(), allow_less_opts));
        }
    }
    None
}

fn extract_style_target(rest: &str, allow_less_opts: bool) -> Option<String> {
    let mut trimmed = rest.trim_start();
    if allow_less_opts && trimmed.starts_with('(') {
        let close = trimmed.find(')')?;
        trimmed = trimmed[close + 1..].trim_start();
    }
    let quote = trimmed.as_bytes().first().copied()?;
    if matches!(quote, b'"' | b'\'') {
        let end = advance_quoted(trimmed.as_bytes(), 0, quote);
        return (end >= 2 && trimmed.as_bytes().get(end - 1) == Some(&quote))
            .then(|| trimmed[1..end - 1].to_owned());
    }
    let end = trimmed
        .find(|c: char| c == ';' || c == ')' || c.is_whitespace())
        .unwrap_or(trimmed.len());
    (end > 0).then(|| trimmed[..end].to_owned())
}

fn collect_components_json(text: &str, out: &mut HashSet<String>) {
    if parse_jsonc(text).is_some_and(|doc| doc.is_object()) {
        out.insert("shadcn".to_owned());
    }
}

fn collect_playwright(text: &str, out: &mut HashSet<String>) {
    out.insert("playwright".to_owned());
    out.insert("@playwright/test".to_owned());
    let (strings, _) = extract_js_strings_and_plugin_keys(text);
    for literal in strings {
        push_normalized(&literal, out);
    }
}

fn collect_vitest_or_vite(runner: &str, text: &str, out: &mut HashSet<String>) {
    out.insert(runner.to_owned());
    let has_coverage = text.contains("coverage") || text.contains("provider");
    let (strings, _) = extract_js_strings_and_plugin_keys(text);
    for literal in strings {
        match literal.as_str() {
            "jsdom" => {
                out.insert("jsdom".to_owned());
            }
            "happy-dom" => {
                out.insert("happy-dom".to_owned());
            }
            "edge-runtime" => {
                out.insert("@edge-runtime/vm".to_owned());
            }
            "v8" if has_coverage => {
                out.insert("@vitest/coverage-v8".to_owned());
            }
            "istanbul" if has_coverage => {
                out.insert("@vitest/coverage-istanbul".to_owned());
            }
            _ => push_normalized(&literal, out),
        }
    }
}

fn collect_commitlint(path: &str, text: &str, out: &mut HashSet<String>) {
    out.insert("@commitlint/cli".to_owned());
    if is_data_config_path(path) {
        if let Some(doc) = parse_yaml_or_jsonc(text) {
            collect_string_or_array(doc.get("extends"), |raw| {
                expand_commitlint_extends(raw, out);
            });
            collect_string_or_array(doc.get("plugins"), |raw| push_normalized(raw, out));
            collect_string_or_array(doc.get("formatter"), |raw| push_normalized(raw, out));
            collect_string_or_array(doc.get("parserPreset"), |raw| push_normalized(raw, out));
        }
        return;
    }
    let (strings, _) = extract_js_strings_and_plugin_keys(text);
    for literal in strings {
        expand_commitlint_extends(&literal, out);
    }
}

fn expand_commitlint_extends(raw: &str, out: &mut HashSet<String>) {
    let trimmed = raw.trim();
    push_normalized(trimmed, out);
    if trimmed.is_empty() || trimmed.starts_with('.') || trimmed.starts_with('/') {
        return;
    }
    if let Some(rest) = trimmed.strip_prefix('@') {
        match rest.split_once('/') {
            None => push_normalized(&format!("@{rest}/commitlint-config"), out),
            Some((scope, tail)) if !tail.starts_with("commitlint-config-") => {
                let first = tail.split('/').next().unwrap_or(tail);
                push_normalized(&format!("@{scope}/commitlint-config-{first}"), out);
            }
            _ => {}
        }
        return;
    }
    let first = trimmed.split('/').next().unwrap_or(trimmed);
    if !first.starts_with("commitlint-config-") {
        push_normalized(&format!("commitlint-config-{first}"), out);
        push_normalized(&format!("@commitlint/config-{first}"), out);
    }
}

fn collect_eslint(path: &str, text: &str, out: &mut HashSet<String>) {
    out.insert("eslint".to_owned());
    if is_data_config_path(path) {
        if let Some(doc) = parse_yaml_or_jsonc(text) {
            collect_eslint_object(&doc, out);
        }
        return;
    }
    let (strings, _) = extract_js_strings_and_plugin_keys(text);
    for literal in strings {
        expand_eslint_extends(&literal, out);
        expand_eslint_plugin(&literal, out);
    }
}

fn collect_eslint_object(doc: &Value, out: &mut HashSet<String>) {
    collect_string_or_array(doc.get("extends"), |raw| expand_eslint_extends(raw, out));
    collect_string_or_array(doc.get("plugins"), |raw| expand_eslint_plugin(raw, out));
    if let Some(parser) = doc.get("parser").and_then(Value::as_str) {
        push_normalized(parser, out);
    }
    if let Some(overrides) = doc.get("overrides").and_then(Value::as_array) {
        for item in overrides {
            collect_eslint_object(item, out);
        }
    }
}

fn expand_eslint_extends(raw: &str, out: &mut HashSet<String>) {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("plugin:") {
        expand_eslint_plugin(strip_eslint_plugin_config_suffix(rest), out);
        return;
    }
    expand_eslint_named(trimmed, "eslint-config", true, out);
}

fn expand_eslint_plugin(raw: &str, out: &mut HashSet<String>) {
    expand_eslint_named(raw.trim(), "eslint-plugin", false, out);
}

fn expand_eslint_named(
    trimmed: &str,
    prefix: &str,
    include_bare_scope_with_tail: bool,
    out: &mut HashSet<String>,
) {
    if trimmed.is_empty() || trimmed.starts_with('.') || trimmed.starts_with('/') {
        return;
    }
    push_normalized(trimmed, out);
    if let Some(rest) = trimmed.strip_prefix('@') {
        match rest.split_once('/') {
            None => push_normalized(&format!("@{rest}/{prefix}"), out),
            Some((scope, tail)) => {
                if include_bare_scope_with_tail {
                    push_normalized(&format!("@{scope}/{prefix}"), out);
                }
                let first = tail.split('/').next().unwrap_or(tail);
                if !first.starts_with(prefix) {
                    push_normalized(&format!("@{scope}/{prefix}-{first}"), out);
                }
            }
        }
        return;
    }
    let first = trimmed.split('/').next().unwrap_or(trimmed);
    if !first.starts_with(&format!("{prefix}-")) {
        push_normalized(&format!("{prefix}-{first}"), out);
    }
}

fn strip_eslint_plugin_config_suffix(rest: &str) -> &str {
    if let Some(scoped) = rest.strip_prefix('@') {
        let mut parts = scoped.split('/');
        let Some(scope) = parts.next() else {
            return rest;
        };
        let Some(second) = parts.next() else {
            return rest;
        };
        if parts.next().is_some() {
            return &rest[..1 + scope.len() + 1 + second.len()];
        }
        return &rest[..1 + scope.len()];
    }
    rest.split('/').next().unwrap_or(rest)
}

fn collect_string_or_array(value: Option<&Value>, mut visit: impl FnMut(&str)) {
    match value {
        Some(Value::String(text)) => visit(text),
        Some(Value::Array(items)) => {
            for item in items.iter().filter_map(Value::as_str) {
                visit(item);
            }
        }
        _ => {}
    }
}
