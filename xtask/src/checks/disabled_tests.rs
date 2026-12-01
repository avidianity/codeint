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

fn read_toml(path: &Path) -> Result<Table, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    toml::from_str(&text).map_err(|error| format!("cannot parse {}: {error}", path.display()))
}

fn read_dir_paths(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let entries =
        fs::read_dir(dir).map_err(|error| format!("cannot read {}: {error}", dir.display()))?;
    entries
        .map(|entry| {
            entry
                .map(|item| item.path())
                .map_err(|error| format!("cannot read entry in {}: {error}", dir.display()))
        })
        .collect()
}

fn workspace_member_dirs(root: &Path) -> Result<Vec<PathBuf>, String> {
    let parsed = read_toml(&root.join("Cargo.toml"))?;
    let patterns = parsed
        .get("workspace")
        .and_then(|table| table.get("members"))
        .and_then(Value::as_array)
        .ok_or_else(|| "root Cargo.toml lacks [workspace].members".to_string())?;
    let mut dirs = BTreeSet::new();
    for pattern in patterns.iter().filter_map(Value::as_str) {
        expand_member_pattern(root, pattern, &mut dirs)?;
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
        if parent.is_dir() {
            for path in read_dir_paths(&parent)? {
                if path.is_dir() && path.join("Cargo.toml").is_file() {
                    out.insert(path);
                }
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
    let parsed = read_toml(&manifest_path)?;
    let bin_paths = bin_target_paths(member_dir, &parsed);
    check_lib_target(
        root,
        member_dir,
        &manifest_rel,
        &parsed,
        &bin_paths,
        violations,
    )?;
    check_bin_targets(root, member_dir, &manifest_rel, &parsed, violations)
}

fn check_lib_target(
    root: &Path,
    member_dir: &Path,
    manifest_rel: &str,
    parsed: &Table,
    bin_paths: &BTreeSet<PathBuf>,
    violations: &mut Violations,
) -> Result<(), String> {
    let Some(lib) = parsed.get("lib").and_then(Value::as_table) else {
        return Ok(());
    };
    let doctest_off = lib.get("doctest").and_then(Value::as_bool) == Some(false);
    let test_off = lib.get("test").and_then(Value::as_bool) == Some(false);
    if !doctest_off && !test_off {
        return Ok(());
    }
    for file in collect_rust_files(&member_dir.join("src"))? {
        if bin_paths.contains(&file) {
            continue;
        }
        let content = fs::read_to_string(&file)
            .map_err(|error| format!("cannot read {}: {error}", file.display()))?;
        let file_rel = relative_display(root, &file);
        if doctest_off {
            push_doctest_violations(&file_rel, manifest_rel, &content, violations);
        }
        if test_off {
            push_unit_test_violations(&file_rel, manifest_rel, "[lib]", &content, violations);
        }
    }
    Ok(())
}

fn check_bin_targets(
    root: &Path,
    member_dir: &Path,
    manifest_rel: &str,
    parsed: &Table,
    violations: &mut Violations,
) -> Result<(), String> {
    let Some(bins) = parsed.get("bin").and_then(Value::as_array) else {
        return Ok(());
    };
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
        push_unit_test_violations(&file_rel, manifest_rel, "[[bin]]", &content, violations);
    }
    Ok(())
}

fn push_doctest_violations(
    file_rel: &str,
    manifest_rel: &str,
    content: &str,
    violations: &mut Violations,
) {
    for line in doctest_lines_in(content) {
        violations.push(format!(
            "{file_rel}:{line} has a doc example or doc-test generator while {manifest_rel} sets [lib] doctest = false. Remove doctest = false so cargo test --doc runs it."
        ));
    }
}

fn push_unit_test_violations(
    file_rel: &str,
    manifest_rel: &str,
    section: &str,
    content: &str,
    violations: &mut Violations,
) {
    for line in unit_test_lines_in(content) {
        violations.push(format!(
            "{file_rel}:{line} declares a unit test while {manifest_rel} sets {section} test = false. Remove test = false so cargo test runs it."
        ));
    }
}

fn bin_target_paths(member_dir: &Path, manifest: &Table) -> BTreeSet<PathBuf> {
    manifest
        .get("bin")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|bin| {
            let rel = bin
                .get("path")
                .and_then(Value::as_str)
                .unwrap_or("src/main.rs");
            member_dir.join(rel)
        })
        .collect()
}

fn collect_rust_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut files = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        for path in read_dir_paths(&current)? {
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
    let mut lines = Vec::new();
    let mut in_fence = false;
    for (index, raw) in text.lines().enumerate() {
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
