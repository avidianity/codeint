use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use toml::{Table, Value};

use super::Violations;
use crate::lexer::{self, Language};

pub(crate) fn disabled_test_targets(root: &Path) -> Result<Violations, String> {
    let members = workspace_member_dirs(root)?;
    let mut violations = Violations::new();
    for member_dir in members {
        check_member(root, &member_dir, &mut violations)?;
    }
    Ok(violations)
}

fn workspace_member_dirs(root: &Path) -> Result<Vec<PathBuf>, String> {
    let manifest_path = root.join("Cargo.toml");
    let text = fs::read_to_string(&manifest_path)
        .map_err(|error| format!("cannot read {}: {error}", manifest_path.display()))?;
    let parsed: Table = toml::from_str(&text)
        .map_err(|error| format!("cannot parse {}: {error}", manifest_path.display()))?;
    let patterns = parsed
        .get("workspace")
        .and_then(|table| table.get("members"))
        .and_then(Value::as_array)
        .ok_or_else(|| "root Cargo.toml lacks [workspace].members".to_string())?;
    let mut dirs = BTreeSet::new();
    for pattern in patterns {
        let Some(pattern_str) = pattern.as_str() else {
            continue;
        };
        expand_member_pattern(root, pattern_str, &mut dirs)?;
    }
    Ok(dirs.into_iter().collect())
}

fn expand_member_pattern(
    root: &Path,
    pattern: &str,
    out: &mut BTreeSet<PathBuf>,
) -> Result<(), String> {
    if let Some(prefix) = pattern.strip_suffix("/*") {
        let parent = root.join(prefix);
        if !parent.is_dir() {
            return Ok(());
        }
        let entries = fs::read_dir(&parent)
            .map_err(|error| format!("cannot read {}: {error}", parent.display()))?;
        for entry in entries {
            let entry = entry
                .map_err(|error| format!("cannot read entry in {}: {error}", parent.display()))?;
            let path = entry.path();
            if path.is_dir() && path.join("Cargo.toml").is_file() {
                out.insert(path);
            }
        }
        return Ok(());
    }
    let path = root.join(pattern);
    if path.is_dir() && path.join("Cargo.toml").is_file() {
        out.insert(path);
    }
    Ok(())
}

fn check_member(root: &Path, member_dir: &Path, violations: &mut Violations) -> Result<(), String> {
    let manifest_path = member_dir.join("Cargo.toml");
    let manifest_rel = relative_display(root, &manifest_path);
    let text = fs::read_to_string(&manifest_path)
        .map_err(|error| format!("cannot read {}: {error}", manifest_path.display()))?;
    let parsed: Table = toml::from_str(&text)
        .map_err(|error| format!("cannot parse {}: {error}", manifest_path.display()))?;

    let bin_paths = bin_target_paths(member_dir, &parsed);
    if let Some(lib) = parsed.get("lib").and_then(Value::as_table) {
        let lib_doctest_disabled = lib.get("doctest").and_then(Value::as_bool) == Some(false);
        let lib_test_disabled = lib.get("test").and_then(Value::as_bool) == Some(false);
        if lib_doctest_disabled || lib_test_disabled {
            let src_files = collect_rust_files(&member_dir.join("src"))?;
            for file in src_files {
                if bin_paths.contains(&file) {
                    continue;
                }
                let content = fs::read_to_string(&file)
                    .map_err(|error| format!("cannot read {}: {error}", file.display()))?;
                let file_rel = relative_display(root, &file);
                if lib_doctest_disabled {
                    for line in doctest_lines_in(&content) {
                        violations.push(format!(
                            "{file_rel}:{line} has a doc example or doc-test generator while {manifest_rel} sets [lib] doctest = false. Remove doctest = false so cargo test --doc runs it."
                        ));
                    }
                }
                if lib_test_disabled {
                    for line in unit_test_lines_in(&content) {
                        violations.push(format!(
                            "{file_rel}:{line} declares a unit test while {manifest_rel} sets [lib] test = false. Remove test = false so cargo test runs it."
                        ));
                    }
                }
            }
        }
    }

    if let Some(bins) = parsed.get("bin").and_then(Value::as_array) {
        for bin in bins {
            if bin.get("test").and_then(Value::as_bool) != Some(false) {
                continue;
            }
            let rel_path = bin
                .get("path")
                .and_then(Value::as_str)
                .unwrap_or("src/main.rs");
            let file = member_dir.join(rel_path);
            if !file.is_file() {
                continue;
            }
            let content = fs::read_to_string(&file)
                .map_err(|error| format!("cannot read {}: {error}", file.display()))?;
            let file_rel = relative_display(root, &file);
            for line in unit_test_lines_in(&content) {
                violations.push(format!(
                    "{file_rel}:{line} declares a unit test while {manifest_rel} sets [[bin]] test = false. Remove test = false so cargo test runs it."
                ));
            }
        }
    }

    Ok(())
}

fn bin_target_paths(member_dir: &Path, manifest: &Table) -> BTreeSet<PathBuf> {
    let mut paths = BTreeSet::new();
    if let Some(bins) = manifest.get("bin").and_then(Value::as_array) {
        for bin in bins {
            let rel = bin
                .get("path")
                .and_then(Value::as_str)
                .unwrap_or("src/main.rs");
            paths.insert(member_dir.join(rel));
        }
    }
    paths
}

fn collect_rust_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut files = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let entries = fs::read_dir(&current)
            .map_err(|error| format!("cannot read {}: {error}", current.display()))?;
        for entry in entries {
            let entry = entry
                .map_err(|error| format!("cannot read entry in {}: {error}", current.display()))?;
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

fn doctest_lines_in(text: &str) -> Vec<usize> {
    let scan = lexer::scan(Language::Rust, text);
    let raw_lines: Vec<&str> = text.lines().collect();
    let mut lines = Vec::new();
    let mut in_fence = false;
    for (index, raw) in raw_lines.iter().enumerate() {
        let line_number = index + 1;
        if scan.is_doc_comment(line_number) && raw.contains("```") {
            if !in_fence {
                lines.push(line_number);
            }
            in_fence = !in_fence;
            continue;
        }
        let code = scan.code_lines.get(index).map(String::as_str).unwrap_or("");
        if code.contains("#[doc =")
            || code.contains("#![doc =")
            || code.contains("wit_bindgen::generate!")
        {
            lines.push(line_number);
        }
    }
    lines
}

fn unit_test_lines_in(text: &str) -> Vec<usize> {
    let scan = lexer::scan(Language::Rust, text);
    scan.code_lines
        .iter()
        .enumerate()
        .filter(|(_, code)| code.contains("#[test]") || code.contains("#[cfg(test)]"))
        .map(|(index, _)| index + 1)
        .collect()
}

fn relative_display(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

#[cfg(test)]
mod tests;
