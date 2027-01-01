use std::fs;
use std::path::Path;
use std::process::Command;

use toml::{Table, Value};

use super::Violations;
use super::pinning::is_exact_version;
use crate::git;

pub(crate) const PLATFORM_PACKAGES: [&str; 6] = [
    "darwin-arm64",
    "darwin-x64",
    "linux-arm64",
    "linux-x64",
    "win32-arm64",
    "win32-x64",
];

const WRAPPER_MANIFEST: &str = "npm/codeint/package.json";
const WORKSPACE_MANIFEST: &str = "Cargo.toml";
const DART_PUBSPEC_MANIFEST: &str = "sdks/dart/pubspec.yaml";
const DART_OPTIONS_SOURCE: &str = "sdks/dart/lib/src/options.dart";
const DART_VERSION_PREFIX: &str = "const String codeintVersion = ";
const DART_README: &str = "sdks/dart/README.md";
const DART_README_PREFIX: &str = "codeint: ^";
const REFERENCE_DOC: &str = "docs/reference.md";
const FIXTURE_PLUGIN_DIRS: [&str; 2] = [
    "crates/plugin-host/tests/fixtures/sample-plugin",
    "crates/plugin-host/tests/fixtures/sample-metric-plugin",
];
const FIXTURE_SDK_PACKAGE: &str = "codeint-plugin-sdk";
const REFERENCE_SCHEMA_PREFIX: &str =
    "\"$schema\": \"https://raw.githubusercontent.com/avidianity/codeint/v";
const REFERENCE_SCHEMA_SUFFIX: &str = "/schema/codeint.schema.json\",";
const REFERENCE_UPDATE_PREFIX: &str = "Update available: v";
const REFERENCE_UPDATE_ARROW: &str = " -> ";
const REFERENCE_SARIF_NAME: &str = "\"name\": \"codeint\",";
const PUBLISH_CRATES_SCRIPT: &str = "scripts/publish-crates.sh";
const MAX_CRATES_IO_KEYWORDS: usize = 5;
const WIT_CRATE_DIRS: [&str; 3] = ["crates/model", "crates/plugin-sdk", "crates/plugin-host"];
const WIT_FILES: [&str; 2] = ["language.wit", "metric.wit"];

fn platform_manifest_path(platform: &str) -> String {
    format!("npm/platforms/{platform}/package.json")
}

fn platform_package_name(platform: &str) -> String {
    format!("@avidian/codeint-{platform}")
}

fn replace_first_line(
    text: &str,
    missing_error: impl FnOnce() -> String,
    mut rewrite: impl FnMut(&str) -> Option<String>,
) -> Result<String, String> {
    let mut replaced = false;
    let mut lines = Vec::new();
    for line in text.lines() {
        if !replaced && let Some(next) = rewrite(line) {
            lines.push(next);
            replaced = true;
            continue;
        }
        lines.push(line.to_string());
    }
    if !replaced {
        return Err(missing_error());
    }
    let mut updated = lines.join("\n");
    if text.ends_with('\n') {
        updated.push('\n');
    }
    Ok(updated)
}

fn discover_pubspec_manifests(root: &Path) -> Result<Vec<String>, String> {
    let mut manifests = Vec::new();
    let sdks_dir = root.join("sdks");
    if sdks_dir.is_dir() {
        let entries = fs::read_dir(&sdks_dir)
            .map_err(|error| format!("cannot read sdks directory: {error}"))?;
        for entry in entries {
            let entry = entry.map_err(|error| format!("cannot read sdks entry: {error}"))?;
            if !entry.path().is_dir() {
                continue;
            }
            let Some(name) = entry.file_name().to_str().map(str::to_string) else {
                continue;
            };
            let relative = format!("sdks/{name}/pubspec.yaml");
            if root.join(&relative).is_file() {
                manifests.push(relative);
            }
        }
    }
    if !manifests.iter().any(|path| path == DART_PUBSPEC_MANIFEST) {
        manifests.push(DART_PUBSPEC_MANIFEST.to_string());
    }
    manifests.sort();
    Ok(manifests)
}

fn sibling_changelog_path(pubspec_relative: &str) -> String {
    let parent = Path::new(pubspec_relative)
        .parent()
        .and_then(Path::to_str)
        .unwrap_or("");
    format!("{parent}/CHANGELOG.md")
}

fn parse_quoted_pubspec_version(rest: &str, quote: char) -> Option<(&str, Option<char>, &str)> {
    let (inner, after) = rest[1..].split_once(quote)?;
    let trailing = after.trim_start();
    if !trailing.is_empty() && !trailing.starts_with('#') {
        return None;
    }
    (!inner.is_empty()).then_some((inner, Some(quote), after))
}

fn parse_unquoted_pubspec_version(rest: &str) -> Option<(&str, Option<char>, &str)> {
    let (value, after) = match rest.find('#') {
        Some(index) => {
            let value = rest[..index].trim_end();
            (value, &rest[value.len()..])
        }
        None => (rest.trim_end(), ""),
    };
    if value.is_empty() || value.contains(['\'', '"']) {
        return None;
    }
    Some((value, None, after))
}

fn parse_pubspec_version_line(line: &str) -> Option<(&str, Option<char>, &str)> {
    let rest = line.strip_prefix("version:")?.trim_start();
    match rest.chars().next() {
        Some(quote @ ('\'' | '"')) => parse_quoted_pubspec_version(rest, quote),
        _ => parse_unquoted_pubspec_version(rest),
    }
}

pub(crate) fn pubspec_version(text: &str) -> Option<&str> {
    text.lines()
        .find_map(|line| parse_pubspec_version_line(line).map(|(value, _, _)| value))
}

pub(crate) fn replace_pubspec_version(text: &str, new_version: &str) -> Result<String, String> {
    replace_first_line(
        text,
        || "pubspec.yaml lacks a top-level \"version:\" line".to_string(),
        |line| {
            let (_, quote, after) = parse_pubspec_version_line(line)?;
            match quote {
                Some(quote) => Some(format!("version: {quote}{new_version}{quote}{after}")),
                None => Some(format!("version: {new_version}{after}")),
            }
        },
    )
}

pub(crate) fn changelog_has_version(text: &str, version: &str) -> bool {
    let heading = format!("## {version}");
    text.lines().any(|line| {
        let trimmed = line.trim();
        trimmed == heading
            || trimmed
                .strip_prefix(&heading)
                .is_some_and(|rest| rest.starts_with(char::is_whitespace))
    })
}

pub(crate) fn prepend_changelog_version(text: &str, new_version: &str) -> String {
    if changelog_has_version(text, new_version) {
        return text.to_string();
    }
    let entry = format!("## {new_version}\n\n- Release {new_version}.");
    let lines: Vec<&str> = text.lines().collect();
    if let Some(first) = lines.first()
        && first.trim_start().starts_with("# ")
    {
        let mut rest_start = 1;
        while rest_start < lines.len() && lines[rest_start].trim().is_empty() {
            rest_start += 1;
        }
        let mut out = format!("{first}\n\n{entry}\n");
        if rest_start < lines.len() {
            out.push('\n');
            out.push_str(&lines[rest_start..].join("\n"));
            out.push('\n');
        }
        return out;
    }
    let trimmed = text.trim_start();
    if trimmed.is_empty() {
        return format!("{entry}\n");
    }
    let mut out = format!("{entry}\n\n{trimmed}");
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

pub(crate) fn dart_codeint_version(text: &str) -> Option<&str> {
    text.lines().find_map(|line| {
        let rest = line.trim().strip_prefix(DART_VERSION_PREFIX)?.trim_start();
        let quote = rest.chars().next().filter(|&ch| ch == '\'' || ch == '"')?;
        let (value, after_quote) = rest[1..].split_once(quote)?;
        let after_semi = after_quote.trim_start().strip_prefix(';')?.trim();
        if !after_semi.is_empty() && !after_semi.starts_with("//") {
            return None;
        }
        (!value.is_empty()).then_some(value)
    })
}

pub(crate) fn replace_dart_codeint_version(
    text: &str,
    new_version: &str,
) -> Result<String, String> {
    replace_first_line(
        text,
        || format!("{DART_OPTIONS_SOURCE} lacks a const String codeintVersion declaration"),
        |line| {
            line.trim_start().starts_with(DART_VERSION_PREFIX).then(|| {
                let indent: String = line
                    .chars()
                    .take_while(|character| character.is_whitespace())
                    .collect();
                format!("{indent}{DART_VERSION_PREFIX}'{new_version}';")
            })
        },
    )
}

pub(crate) fn dart_readme_version(text: &str) -> Option<&str> {
    text.lines().find_map(|line| {
        let rest = line.trim().strip_prefix(DART_README_PREFIX)?;
        let value = rest.split_whitespace().next()?;
        is_exact_version(value).then_some(value)
    })
}

pub(crate) fn replace_dart_readme_version(text: &str, new_version: &str) -> Result<String, String> {
    replace_first_line(
        text,
        || format!("{DART_README} lacks a \"codeint: ^X.Y.Z\" dependency snippet"),
        |line| {
            let trimmed = line.trim_start();
            let rest = trimmed.strip_prefix(DART_README_PREFIX)?;
            let value = rest.split_whitespace().next()?;
            is_exact_version(value).then(|| {
                let indent_len = line.len() - trimmed.len();
                let suffix = &rest[value.len()..];
                format!(
                    "{}{DART_README_PREFIX}{new_version}{suffix}",
                    &line[..indent_len]
                )
            })
        },
    )
}

#[derive(Clone, Copy)]
enum ReferenceVersionSlot {
    CliVersion,
    InitSchema,
    AdoptWorkflow,
    UpdateCheck,
    SarifDriver,
}

impl ReferenceVersionSlot {
    const ALL: [ReferenceVersionSlot; 5] = [
        ReferenceVersionSlot::CliVersion,
        ReferenceVersionSlot::InitSchema,
        ReferenceVersionSlot::AdoptWorkflow,
        ReferenceVersionSlot::UpdateCheck,
        ReferenceVersionSlot::SarifDriver,
    ];

    fn label(self) -> &'static str {
        match self {
            ReferenceVersionSlot::CliVersion => "codeint --version output",
            ReferenceVersionSlot::InitSchema => "codeint init $schema URL",
            ReferenceVersionSlot::AdoptWorkflow => "codeint init --adopt workflow version",
            ReferenceVersionSlot::UpdateCheck => "codeint update --check output",
            ReferenceVersionSlot::SarifDriver => "SARIF driver version",
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

fn version_span_between(line: &str, prefix: &str, suffix: &str) -> Option<(usize, usize)> {
    let prefix_pos = line.find(prefix)?;
    let start = prefix_pos + prefix.len();
    let tail = &line[start..];
    let len = if suffix.is_empty() {
        tail.len()
    } else {
        tail.find(suffix)?
    };
    let version = &tail[..len];
    is_exact_version(version).then_some((start, start + len))
}

fn match_reference_version_line(
    line: &str,
    after_sarif_name: bool,
) -> Option<(ReferenceVersionSlot, usize, usize)> {
    if after_sarif_name {
        return version_span_between(line, "\"version\": \"", "\",")
            .map(|(start, end)| (ReferenceVersionSlot::SarifDriver, start, end));
    }
    let trimmed = line.trim_start();
    let patterns: [(ReferenceVersionSlot, &str, &str); 4] = [
        (ReferenceVersionSlot::CliVersion, "codeint ", ""),
        (
            ReferenceVersionSlot::InitSchema,
            REFERENCE_SCHEMA_PREFIX,
            REFERENCE_SCHEMA_SUFFIX,
        ),
        (ReferenceVersionSlot::AdoptWorkflow, "version: v", ""),
        (
            ReferenceVersionSlot::UpdateCheck,
            REFERENCE_UPDATE_PREFIX,
            REFERENCE_UPDATE_ARROW,
        ),
    ];
    for (slot, prefix, suffix) in patterns {
        if trimmed.starts_with(prefix)
            && let Some((start, end)) = version_span_between(line, prefix, suffix)
        {
            return Some((slot, start, end));
        }
    }
    None
}

pub(crate) fn replace_reference_doc_versions(
    text: &str,
    new_version: &str,
) -> Result<String, String> {
    let mut seen = [false; 5];
    let mut after_sarif_name = false;
    let mut lines = Vec::new();
    for line in text.lines() {
        if let Some((slot, start, end)) = match_reference_version_line(line, after_sarif_name)
            && !seen[slot.index()]
        {
            seen[slot.index()] = true;
            lines.push(format!("{}{new_version}{}", &line[..start], &line[end..]));
        } else {
            lines.push(line.to_string());
        }
        after_sarif_name = line.trim() == REFERENCE_SARIF_NAME;
    }
    for slot in ReferenceVersionSlot::ALL {
        if !seen[slot.index()] {
            return Err(format!("{REFERENCE_DOC} lacks {}", slot.label()));
        }
    }
    let mut updated = lines.join("\n");
    if text.ends_with('\n') {
        updated.push('\n');
    }
    Ok(updated)
}

pub(crate) fn workspace_version(root: &Path) -> Result<String, String> {
    let text = fs::read_to_string(root.join(WORKSPACE_MANIFEST))
        .map_err(|error| format!("cannot read {WORKSPACE_MANIFEST}: {error}"))?;
    let table: Table = text
        .parse()
        .map_err(|error| format!("{WORKSPACE_MANIFEST} is not valid TOML: {error}"))?;
    let version = table
        .get("workspace")
        .and_then(|workspace| workspace.get("package"))
        .and_then(|package| package.get("version"))
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{WORKSPACE_MANIFEST} lacks [workspace.package].version"))?;
    if !is_exact_version(version) {
        return Err(format!(
            "{WORKSPACE_MANIFEST} [workspace.package].version \"{version}\" is not an exact SemVer version"
        ));
    }
    Ok(version.to_string())
}

fn check_release_tag(tag: Option<&str>, expected: &str, violations: &mut Violations) {
    if let Some(tag) = tag {
        let expected_tag = format!("v{expected}");
        if tag != expected_tag {
            violations.push(format!(
                "Release tag \"{tag}\" disagrees with manifest version \"{expected}\" (expected \"{expected_tag}\")."
            ));
        }
    }
}

fn check_wrapper_optional_deps(
    wrapper: &serde_json::Value,
    expected: &str,
    violations: &mut Violations,
) {
    let Some(deps) = wrapper
        .get("optionalDependencies")
        .and_then(serde_json::Value::as_object)
    else {
        violations.push(format!(
            "{WRAPPER_MANIFEST} lacks an \"optionalDependencies\" object."
        ));
        return;
    };

    for platform in PLATFORM_PACKAGES {
        let package_name = platform_package_name(platform);
        match deps.get(&package_name).and_then(serde_json::Value::as_str) {
            Some(actual) if actual == expected => {}
            Some(actual) => violations.push(format!(
                "{WRAPPER_MANIFEST} optionalDependencies.{package_name} is \"{actual}\", expected \"{expected}\"."
            )),
            None => violations.push(format!(
                "{WRAPPER_MANIFEST} optionalDependencies lacks \"{package_name}\"."
            )),
        }
    }

    for (name, value) in deps {
        let is_known = PLATFORM_PACKAGES
            .iter()
            .any(|platform| platform_package_name(platform) == *name);
        if !is_known {
            violations.push(format!(
                "{WRAPPER_MANIFEST} optionalDependencies has unexpected package \"{name}\"."
            ));
        } else if value.as_str().is_none() {
            violations.push(format!(
                "{WRAPPER_MANIFEST} optionalDependencies.{name} must be a version string."
            ));
        }
    }
}

fn rewrite_file(
    root: &Path,
    relative: &str,
    transform: impl FnOnce(&str) -> Result<String, String>,
) -> Result<(), String> {
    let path = root.join(relative);
    let text =
        fs::read_to_string(&path).map_err(|error| format!("cannot read {relative}: {error}"))?;
    let updated = transform(&text)?;
    fs::write(&path, updated).map_err(|error| format!("cannot write {relative}: {error}"))
}

fn check_version_field(
    path: &str,
    field: &str,
    missing_message: &str,
    actual: Option<&str>,
    expected: &str,
    violations: &mut Violations,
) {
    match actual {
        Some(value) if value == expected => {}
        Some(value) => violations.push(format!(
            "{path} {field} is \"{value}\", expected \"{expected}\" from {WORKSPACE_MANIFEST}."
        )),
        None => violations.push(format!("{path} {missing_message}")),
    }
}

fn check_wrapper_manifest(
    root: &Path,
    expected: &str,
    violations: &mut Violations,
) -> Result<(), String> {
    let wrapper_text = fs::read_to_string(root.join(WRAPPER_MANIFEST))
        .map_err(|error| format!("cannot read {WRAPPER_MANIFEST}: {error}"))?;
    let wrapper: serde_json::Value = serde_json::from_str(&wrapper_text)
        .map_err(|error| format!("{WRAPPER_MANIFEST} is not valid JSON: {error}"))?;
    check_version_field(
        WRAPPER_MANIFEST,
        "version",
        "lacks a string \"version\" field.",
        wrapper.get("version").and_then(serde_json::Value::as_str),
        expected,
        violations,
    );
    check_wrapper_optional_deps(&wrapper, expected, violations);
    Ok(())
}

fn check_platform_manifests(
    root: &Path,
    expected: &str,
    violations: &mut Violations,
) -> Result<(), String> {
    for platform in PLATFORM_PACKAGES {
        let path = platform_manifest_path(platform);
        let text = fs::read_to_string(root.join(&path))
            .map_err(|error| format!("cannot read {path}: {error}"))?;
        let manifest: serde_json::Value = serde_json::from_str(&text)
            .map_err(|error| format!("{path} is not valid JSON: {error}"))?;
        check_version_field(
            &path,
            "version",
            "lacks a string \"version\" field.",
            manifest.get("version").and_then(serde_json::Value::as_str),
            expected,
            violations,
        );
    }
    Ok(())
}

fn check_pubspec_manifests(
    root: &Path,
    expected: &str,
    violations: &mut Violations,
) -> Result<(), String> {
    for path in discover_pubspec_manifests(root)? {
        let text = fs::read_to_string(root.join(&path))
            .map_err(|error| format!("cannot read {path}: {error}"))?;
        check_version_field(
            &path,
            "version",
            "lacks a top-level \"version\" field.",
            pubspec_version(&text),
            expected,
            violations,
        );
        let changelog_path = sibling_changelog_path(&path);
        if root.join(&changelog_path).is_file() {
            let changelog = fs::read_to_string(root.join(&changelog_path))
                .map_err(|error| format!("cannot read {changelog_path}: {error}"))?;
            if !changelog_has_version(&changelog, expected) {
                violations.push(format!(
                    "{changelog_path} lacks a \"## {expected}\" heading for {WORKSPACE_MANIFEST} version \"{expected}\"."
                ));
            }
        }
    }
    Ok(())
}

fn check_dart_options_version(
    root: &Path,
    expected: &str,
    violations: &mut Violations,
) -> Result<(), String> {
    let options_text = fs::read_to_string(root.join(DART_OPTIONS_SOURCE))
        .map_err(|error| format!("cannot read {DART_OPTIONS_SOURCE}: {error}"))?;
    check_version_field(
        DART_OPTIONS_SOURCE,
        "codeintVersion",
        "lacks a const String codeintVersion declaration.",
        dart_codeint_version(&options_text),
        expected,
        violations,
    );
    Ok(())
}

fn check_dart_readme_version(
    root: &Path,
    expected: &str,
    violations: &mut Violations,
) -> Result<(), String> {
    let readme_text = fs::read_to_string(root.join(DART_README))
        .map_err(|error| format!("cannot read {DART_README}: {error}"))?;
    check_version_field(
        DART_README,
        "codeint dependency snippet",
        "lacks a \"codeint: ^X.Y.Z\" dependency snippet.",
        dart_readme_version(&readme_text),
        expected,
        violations,
    );
    Ok(())
}

fn lockfile_package_version(table: &Table, package_name: &str) -> Option<String> {
    table
        .get("package")
        .and_then(Value::as_array)?
        .iter()
        .find_map(|entry| {
            let pkg = entry.as_table()?;
            (pkg.get("name").and_then(Value::as_str) == Some(package_name))
                .then(|| {
                    pkg.get("version")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                })
                .flatten()
        })
}

fn check_fixture_plugin_lockfiles(
    root: &Path,
    expected: &str,
    violations: &mut Violations,
) -> Result<(), String> {
    for dir in FIXTURE_PLUGIN_DIRS {
        let manifest_rel = format!("{dir}/Cargo.toml");
        if !root.join(&manifest_rel).is_file() {
            continue;
        }
        let lock_rel = format!("{dir}/Cargo.lock");
        if !root.join(&lock_rel).is_file() {
            violations.push(format!("{lock_rel} is missing for {manifest_rel}."));
            continue;
        }
        let table = read_toml_table(root, &lock_rel)?;
        let actual = lockfile_package_version(&table, FIXTURE_SDK_PACKAGE);
        check_version_field(
            &lock_rel,
            &format!("{FIXTURE_SDK_PACKAGE} version"),
            &format!("lacks a {FIXTURE_SDK_PACKAGE} package entry."),
            actual.as_deref(),
            expected,
            violations,
        );
    }
    Ok(())
}

fn check_reference_doc_versions(
    root: &Path,
    expected: &str,
    violations: &mut Violations,
) -> Result<(), String> {
    if !root.join(REFERENCE_DOC).is_file() {
        return Ok(());
    }
    let text = fs::read_to_string(root.join(REFERENCE_DOC))
        .map_err(|error| format!("cannot read {REFERENCE_DOC}: {error}"))?;
    let mut found: [Option<String>; 5] = Default::default();
    let mut after_sarif_name = false;
    for line in text.lines() {
        if let Some((slot, start, end)) = match_reference_version_line(line, after_sarif_name)
            && found[slot.index()].is_none()
        {
            found[slot.index()] = Some(line[start..end].to_string());
        }
        after_sarif_name = line.trim() == REFERENCE_SARIF_NAME;
    }
    for slot in ReferenceVersionSlot::ALL {
        check_version_field(
            REFERENCE_DOC,
            slot.label(),
            &format!("lacks {}.", slot.label()),
            found[slot.index()].as_deref(),
            expected,
            violations,
        );
    }
    Ok(())
}

fn read_toml_table(root: &Path, relative: &str) -> Result<Table, String> {
    let text = fs::read_to_string(root.join(relative))
        .map_err(|error| format!("cannot read {relative}: {error}"))?;
    text.parse()
        .map_err(|error| format!("{relative} is not valid TOML: {error}"))
}

fn expand_glob_member_dir(root: &Path, prefix: &str) -> Result<Vec<String>, String> {
    let parent = root.join(prefix);
    if !parent.is_dir() {
        return Ok(Vec::new());
    }
    let entries =
        fs::read_dir(&parent).map_err(|error| format!("cannot read {prefix}: {error}"))?;
    let mut children = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("cannot read {prefix} entry: {error}"))?;
        if entry.path().is_dir()
            && entry.path().join("Cargo.toml").is_file()
            && let Some(name) = entry.file_name().to_str()
        {
            children.push(format!("{prefix}/{name}"));
        }
    }
    children.sort();
    Ok(children)
}

fn expand_workspace_members(root: &Path, table: &Table) -> Result<Vec<String>, String> {
    let Some(members) = table
        .get("workspace")
        .and_then(|workspace| workspace.get("members"))
        .and_then(Value::as_array)
    else {
        return Ok(Vec::new());
    };
    let mut dirs = Vec::new();
    for pattern in members.iter().filter_map(Value::as_str) {
        if let Some(prefix) = pattern.strip_suffix("/*") {
            dirs.extend(expand_glob_member_dir(root, prefix)?);
        } else if root.join(pattern).join("Cargo.toml").is_file() {
            dirs.push(pattern.to_string());
        }
    }
    Ok(dirs)
}

fn package_is_publishable(package: &Table, workspace_publish_default: bool) -> bool {
    match package.get("publish") {
        Some(Value::Boolean(flag)) => *flag,
        Some(Value::Array(registries)) => !registries.is_empty(),
        Some(Value::Table(table))
            if table.get("workspace").and_then(Value::as_bool) == Some(true) =>
        {
            workspace_publish_default
        }
        None => true,
        _ => false,
    }
}

fn package_keywords_count(package: &Table, workspace_keywords_count: usize) -> usize {
    match package.get("keywords") {
        Some(Value::Array(keywords)) => keywords.len(),
        Some(Value::Table(table))
            if table.get("workspace").and_then(Value::as_bool) == Some(true) =>
        {
            workspace_keywords_count
        }
        _ => 0,
    }
}

struct WorkspaceMemberInfo {
    name: String,
    path: String,
    publishable: bool,
    keywords_count: usize,
    dependencies: Vec<String>,
}

fn load_workspace_members(root: &Path, table: &Table) -> Result<Vec<WorkspaceMemberInfo>, String> {
    let workspace_package = table
        .get("workspace")
        .and_then(|workspace| workspace.get("package"));
    let workspace_publish_default = workspace_package
        .and_then(|package| package.get("publish"))
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let workspace_keywords_count = workspace_package
        .and_then(|package| package.get("keywords"))
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    let mut members = Vec::new();
    for dir in expand_workspace_members(root, table)? {
        let manifest = read_toml_table(root, &format!("{dir}/Cargo.toml"))?;
        let Some(package) = manifest.get("package").and_then(Value::as_table) else {
            continue;
        };
        let Some(name) = package.get("name").and_then(Value::as_str) else {
            continue;
        };
        let dependencies = manifest
            .get("dependencies")
            .and_then(Value::as_table)
            .map(|deps| deps.keys().cloned().collect())
            .unwrap_or_default();
        members.push(WorkspaceMemberInfo {
            name: name.to_string(),
            path: dir,
            publishable: package_is_publishable(package, workspace_publish_default),
            keywords_count: package_keywords_count(package, workspace_keywords_count),
            dependencies,
        });
    }
    Ok(members)
}

fn parse_publish_script_crates(text: &str) -> Vec<String> {
    let mut in_array = false;
    let mut crates = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if !in_array {
            if trimmed.starts_with("CRATES=(") {
                in_array = true;
                let rest = trimmed.trim_start_matches("CRATES=(").trim();
                if let Some(inline) = rest.strip_suffix(')') {
                    crates.extend(inline.split_whitespace().map(str::to_string));
                    in_array = false;
                } else {
                    crates.extend(rest.split_whitespace().map(str::to_string));
                }
            }
            continue;
        }
        if let Some(before_close) = trimmed.strip_suffix(')') {
            crates.extend(before_close.split_whitespace().map(str::to_string));
            break;
        }
        crates.extend(trimmed.split_whitespace().map(str::to_string));
    }
    crates
}

fn check_listed_crate_order(
    index: usize,
    name: &str,
    listed: &[String],
    publishable: &[&WorkspaceMemberInfo],
    violations: &mut Violations,
) {
    if listed[..index].iter().any(|earlier| earlier == name) {
        violations.push(format!(
            "{PUBLISH_CRATES_SCRIPT} lists crate \"{name}\" more than once."
        ));
        return;
    }
    let Some(member) = publishable.iter().find(|member| member.name == name) else {
        violations.push(format!(
            "{PUBLISH_CRATES_SCRIPT} lists \"{name}\", which is not a publishable workspace crate."
        ));
        return;
    };
    for dep in &member.dependencies {
        let is_publishable_dep = publishable.iter().any(|other| other.name == *dep);
        let listed_earlier = listed[..index].iter().any(|earlier| earlier == dep);
        if is_publishable_dep && !listed_earlier {
            violations.push(format!(
                "{PUBLISH_CRATES_SCRIPT} lists \"{name}\" before its workspace dependency \"{dep}\"."
            ));
        }
    }
}

fn check_publish_crates_script(
    root: &Path,
    members: &[WorkspaceMemberInfo],
    violations: &mut Violations,
) -> Result<(), String> {
    let publishable: Vec<&WorkspaceMemberInfo> =
        members.iter().filter(|member| member.publishable).collect();
    if publishable.is_empty() {
        return Ok(());
    }
    let script_path = root.join(PUBLISH_CRATES_SCRIPT);
    if !script_path.is_file() {
        violations.push(format!(
            "{PUBLISH_CRATES_SCRIPT} is missing while workspace has {} publishable crate(s).",
            publishable.len()
        ));
        return Ok(());
    }
    let text = fs::read_to_string(&script_path)
        .map_err(|error| format!("cannot read {PUBLISH_CRATES_SCRIPT}: {error}"))?;
    let listed = parse_publish_script_crates(&text);
    for member in &publishable {
        if !listed.iter().any(|name| name == &member.name) {
            violations.push(format!(
                "{PUBLISH_CRATES_SCRIPT} is missing publishable crate \"{}\".",
                member.name
            ));
        }
    }
    for (index, name) in listed.iter().enumerate() {
        check_listed_crate_order(index, name, &listed, &publishable, violations);
    }
    Ok(())
}

fn check_workspace_dependency_entry(
    name: &str,
    spec: &Value,
    members: &[WorkspaceMemberInfo],
    expected_pin: &str,
    violations: &mut Violations,
) {
    let Some(dep_table) = spec.as_table() else {
        return;
    };
    let Some(dep_path) = dep_table.get("path").and_then(Value::as_str) else {
        return;
    };
    let is_publishable = members
        .iter()
        .find(|member| member.path == dep_path)
        .is_some_and(|member| member.publishable);
    match dep_table.get("version").and_then(Value::as_str) {
        Some(actual) if actual == expected_pin => {}
        Some(actual) => violations.push(format!(
            "{WORKSPACE_MANIFEST} [workspace.dependencies].{name} version is \"{actual}\", expected \"{expected_pin}\"."
        )),
        None if is_publishable => violations.push(format!(
            "{WORKSPACE_MANIFEST} [workspace.dependencies].{name} lacks version = \"{expected_pin}\" for publishable path \"{dep_path}\"."
        )),
        None => {}
    }
}

fn check_publishable_crate_keywords(members: &[WorkspaceMemberInfo], violations: &mut Violations) {
    for member in members {
        if member.publishable && member.keywords_count > MAX_CRATES_IO_KEYWORDS {
            violations.push(format!(
                "{}/Cargo.toml package \"{}\" has {} keywords, which exceeds the crates.io limit of {MAX_CRATES_IO_KEYWORDS}.",
                member.path, member.name, member.keywords_count
            ));
        }
    }
}

fn check_workspace_dependencies(
    root: &Path,
    expected: &str,
    violations: &mut Violations,
) -> Result<(), String> {
    let table = read_toml_table(root, WORKSPACE_MANIFEST)?;
    let members = load_workspace_members(root, &table)?;
    let expected_pin = format!("={expected}");
    if let Some(deps) = table
        .get("workspace")
        .and_then(|workspace| workspace.get("dependencies"))
        .and_then(Value::as_table)
    {
        for (name, spec) in deps {
            check_workspace_dependency_entry(name, spec, &members, &expected_pin, violations);
        }
    }
    check_publishable_crate_keywords(&members, violations);
    check_publish_crates_script(root, &members, violations)
}

fn check_wit_copies(root: &Path, violations: &mut Violations) -> Result<(), String> {
    if !root.join("wit").is_dir() {
        return Ok(());
    }
    for file in WIT_FILES {
        let canonical_rel = format!("wit/{file}");
        let canonical = fs::read(root.join(&canonical_rel))
            .map_err(|error| format!("cannot read {canonical_rel}: {error}"))?;
        for crate_dir in WIT_CRATE_DIRS {
            let copy_rel = format!("{crate_dir}/wit/{file}");
            let copy_path = root.join(&copy_rel);
            match fs::read(&copy_path) {
                Ok(bytes) if bytes == canonical => {}
                Ok(_) => violations.push(format!(
                    "{copy_rel} disagrees with canonical {canonical_rel}. Copy {canonical_rel} to {copy_rel}."
                )),
                Err(_) => violations.push(format!(
                    "{copy_rel} is missing for canonical {canonical_rel}. Copy {canonical_rel} to {copy_rel}."
                )),
            }
        }
    }
    Ok(())
}

fn check_sdk_and_doc_versions(
    root: &Path,
    expected: &str,
    violations: &mut Violations,
) -> Result<(), String> {
    check_pubspec_manifests(root, expected, violations)?;
    check_dart_options_version(root, expected, violations)?;
    check_dart_readme_version(root, expected, violations)?;
    check_reference_doc_versions(root, expected, violations)
}

pub(crate) fn version_sync(root: &Path, tag: Option<&str>) -> Result<Violations, String> {
    let expected = workspace_version(root)?;
    let mut violations = Violations::new();
    check_release_tag(tag, &expected, &mut violations);
    check_workspace_dependencies(root, &expected, &mut violations)?;
    check_fixture_plugin_lockfiles(root, &expected, &mut violations)?;
    check_wit_copies(root, &mut violations)?;
    check_wrapper_manifest(root, &expected, &mut violations)?;
    check_platform_manifests(root, &expected, &mut violations)?;
    check_sdk_and_doc_versions(root, &expected, &mut violations)?;
    Ok(violations)
}

#[derive(Debug, PartialEq, Eq)]
struct ParsedSubject {
    kind: String,
    scope: Option<String>,
    breaking: bool,
    summary: String,
}

fn parse_conventional_subject(subject: &str) -> Option<ParsedSubject> {
    let (header, summary) = subject.split_once(": ")?;
    let summary = summary.trim();
    if summary.is_empty() {
        return None;
    }
    let (header, breaking) = match header.strip_suffix('!') {
        Some(stripped) => (stripped, true),
        None => (header, false),
    };
    let (kind, scope) = match header.split_once('(') {
        Some((kind, rest)) => (kind, Some(rest.strip_suffix(')')?.to_string())),
        None => (header, None),
    };
    if kind.is_empty() || !kind.chars().all(|character| character.is_ascii_lowercase()) {
        return None;
    }
    Some(ParsedSubject {
        kind: kind.to_string(),
        scope,
        breaking,
        summary: summary.to_string(),
    })
}

fn format_entry(scope: Option<&str>, summary: &str) -> String {
    match scope {
        Some(scope) if !scope.is_empty() => format!("- **{scope}:** {summary}"),
        _ => format!("- {summary}"),
    }
}

pub(crate) fn format_release_notes(subjects: &[String], since: Option<&str>) -> String {
    let mut breaking = Vec::new();
    let mut features = Vec::new();
    let mut fixes = Vec::new();
    let mut performance = Vec::new();
    let mut documentation = Vec::new();
    let mut other = Vec::new();

    for raw in subjects {
        let subject = raw.trim();
        if subject.is_empty() {
            continue;
        }
        match parse_conventional_subject(subject) {
            Some(parsed) => {
                let line = format_entry(parsed.scope.as_deref(), &parsed.summary);
                if parsed.breaking {
                    breaking.push(line);
                } else {
                    match parsed.kind.as_str() {
                        "feat" => features.push(line),
                        "fix" => fixes.push(line),
                        "perf" => performance.push(line),
                        "docs" => documentation.push(line),
                        _ => other.push(line),
                    }
                }
            }
            None => other.push(format!("- {subject}")),
        }
    }

    let sections: [(&str, &[String]); 6] = [
        ("Breaking Changes", &breaking),
        ("Features", &features),
        ("Fixes", &fixes),
        ("Performance", &performance),
        ("Documentation", &documentation),
        ("Other Changes", &other),
    ];

    let mut rendered = Vec::new();
    for (title, items) in sections {
        if !items.is_empty() {
            let mut block = format!("### {title}\n\n");
            block.push_str(&items.join("\n"));
            rendered.push(block);
        }
    }

    if rendered.is_empty() {
        return match since {
            Some(reference) => format!("No changes since {reference}.\n"),
            None => "No changes.\n".to_string(),
        };
    }

    let mut output = rendered.join("\n\n");
    output.push('\n');
    output
}

pub(crate) fn previous_release_tag(root: &Path) -> Option<String> {
    let output = git::run(
        root,
        &["describe", "--tags", "--abbrev=0", "--match", "v*", "HEAD^"],
    )
    .ok()?;
    let tag = output.trim();
    if tag.is_empty() {
        None
    } else {
        Some(tag.to_string())
    }
}

pub(crate) fn draft_release_notes(
    root: &Path,
    since: Option<&str>,
) -> Result<(Option<String>, String), String> {
    let resolved_since = match since {
        Some(reference) => Some(reference.to_string()),
        None => previous_release_tag(root),
    };
    let range = match &resolved_since {
        Some(reference) => format!("{reference}..HEAD"),
        None => "HEAD".to_string(),
    };
    let log = git::run(root, &["log", "--no-merges", "--format=%s", &range])?;
    let subjects: Vec<String> = log.lines().map(str::to_string).collect();
    let notes = format_release_notes(&subjects, resolved_since.as_deref());
    Ok((resolved_since, notes))
}

pub(crate) fn replace_workspace_package_version(
    text: &str,
    new_version: &str,
) -> Result<String, String> {
    let mut in_workspace_package = false;
    replace_first_line(
        text,
        || format!("{WORKSPACE_MANIFEST} lacks a version line under [workspace.package]"),
        |line| {
            let trimmed = line.trim();
            if trimmed.starts_with('[') && trimmed.ends_with(']') {
                in_workspace_package = trimmed == "[workspace.package]";
                return None;
            }
            if in_workspace_package
                && trimmed.starts_with("version")
                && let Some((key, _)) = trimmed.split_once('=')
                && key.trim() == "version"
            {
                let indent: String = line
                    .chars()
                    .take_while(|character| character.is_whitespace())
                    .collect();
                return Some(format!("{indent}version = \"{new_version}\""));
            }
            None
        },
    )
}

pub(crate) fn replace_json_string_field(
    text: &str,
    key: &str,
    new_value: &str,
) -> Result<String, String> {
    let needle = format!("\"{key}\": \"");
    replace_first_line(
        text,
        || format!("JSON manifest lacks string field \"{key}\""),
        |line| {
            let prefix_end = line.find(&needle)?;
            let value_start = prefix_end + needle.len();
            let value_len = line[value_start..].find('"')?;
            Some(format!(
                "{}{new_value}{}",
                &line[..value_start],
                &line[value_start + value_len..]
            ))
        },
    )
}

fn update_wrapper_manifest(root: &Path, new_version: &str) -> Result<(), String> {
    rewrite_file(root, WRAPPER_MANIFEST, |text| {
        let mut updated = replace_json_string_field(text, "version", new_version)?;
        for platform in PLATFORM_PACKAGES {
            let package_name = platform_package_name(platform);
            updated = replace_json_string_field(&updated, &package_name, new_version)?;
        }
        serde_json::from_str::<serde_json::Value>(&updated)
            .map_err(|error| format!("updated {WRAPPER_MANIFEST} is not valid JSON: {error}"))?;
        Ok(updated)
    })
}

fn update_platform_manifests(root: &Path, new_version: &str) -> Result<(), String> {
    for platform in PLATFORM_PACKAGES {
        let relative = platform_manifest_path(platform);
        rewrite_file(root, &relative, |text| {
            let updated = replace_json_string_field(text, "version", new_version)?;
            serde_json::from_str::<serde_json::Value>(&updated)
                .map_err(|error| format!("updated {relative} is not valid JSON: {error}"))?;
            Ok(updated)
        })?;
    }
    Ok(())
}

fn update_sdk_versions(root: &Path, new_version: &str) -> Result<(), String> {
    for relative in discover_pubspec_manifests(root)? {
        rewrite_file(root, &relative, |text| {
            replace_pubspec_version(text, new_version)
        })?;
        let changelog = sibling_changelog_path(&relative);
        if root.join(&changelog).is_file() {
            rewrite_file(root, &changelog, |text| {
                Ok(prepend_changelog_version(text, new_version))
            })?;
        }
    }
    rewrite_file(root, DART_OPTIONS_SOURCE, |text| {
        replace_dart_codeint_version(text, new_version)
    })?;
    rewrite_file(root, DART_README, |text| {
        replace_dart_readme_version(text, new_version)
    })
}

pub(crate) fn replace_workspace_dependency_versions(
    text: &str,
    new_version: &str,
) -> Result<String, String> {
    let mut in_workspace_deps = false;
    let mut lines = Vec::new();
    let needle = "version = \"=";
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_workspace_deps = trimmed == "[workspace.dependencies]";
            lines.push(line.to_string());
            continue;
        }
        if in_workspace_deps
            && line.contains("path = \"")
            && let Some(start) = line.find(needle)
        {
            let value_start = start + needle.len();
            let Some(value_len) = line[value_start..].find('"') else {
                return Err(format!(
                    "{WORKSPACE_MANIFEST} has an unterminated workspace dependency version: {trimmed}"
                ));
            };
            lines.push(format!(
                "{}{new_version}{}",
                &line[..value_start],
                &line[value_start + value_len..]
            ));
            continue;
        }
        lines.push(line.to_string());
    }
    let mut updated = lines.join("\n");
    if text.ends_with('\n') {
        updated.push('\n');
    }
    Ok(updated)
}

fn apply_release_updates(root: &Path, new_version: &str) -> Result<(), String> {
    rewrite_file(root, WORKSPACE_MANIFEST, |text| {
        let updated = replace_workspace_package_version(text, new_version)?;
        replace_workspace_dependency_versions(&updated, new_version)
    })?;
    update_wrapper_manifest(root, new_version)?;
    update_platform_manifests(root, new_version)?;
    update_sdk_versions(root, new_version)?;
    if root.join(REFERENCE_DOC).is_file() {
        rewrite_file(root, REFERENCE_DOC, |text| {
            replace_reference_doc_versions(text, new_version)
        })?;
    }
    refresh_cargo_lock(root)
}

fn run_cargo_update(root: &Path, args: &[&str]) -> Result<(), String> {
    let mut command = Command::new("cargo");
    command.args(args);
    command.current_dir(root);
    let output = match command.output() {
        Ok(output) => output,
        Err(error) => return Err(format!("cannot start cargo ({}): {error}", args.join(" "))),
    };
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    Err(format!(
        "cargo {} failed: {}",
        args.join(" "),
        stderr.trim()
    ))
}

fn refresh_cargo_lock(root: &Path) -> Result<(), String> {
    if root.join("Cargo.lock").exists() {
        run_cargo_update(root, &["update", "--workspace", "--offline"])?;
    }
    for dir in FIXTURE_PLUGIN_DIRS {
        let manifest = format!("{dir}/Cargo.toml");
        if root.join(&manifest).is_file() && root.join(format!("{dir}/Cargo.lock")).is_file() {
            run_cargo_update(
                root,
                &[
                    "update",
                    "--offline",
                    "-p",
                    FIXTURE_SDK_PACKAGE,
                    "--manifest-path",
                    &manifest,
                ],
            )?;
        }
    }
    Ok(())
}

fn print_release_notes(resolved_since: Option<&str>, notes: &str) {
    if let Some(reference) = resolved_since {
        println!("Release notes since {reference}:\n");
    } else {
        println!("Release notes:\n");
    }
    print!("{notes}");
}

pub(crate) fn prepare_release(
    root: &Path,
    new_version: &str,
    since: Option<&str>,
    dry_run: bool,
) -> Result<Violations, String> {
    if !is_exact_version(new_version) {
        return Err(format!(
            "release version \"{new_version}\" is not an exact SemVer version (expected X.Y.Z)"
        ));
    }
    let current = workspace_version(root)?;
    let (resolved_since, notes) = draft_release_notes(root, since)?;

    if !dry_run {
        apply_release_updates(root, new_version)?;
    }

    let violations = version_sync(root, None)?;
    if !violations.is_empty() {
        return Ok(violations);
    }

    if dry_run {
        println!("Dry run: would update version {current} -> {new_version} (no files modified).");
    } else {
        println!("Updated manifests from {current} to {new_version}.");
    }
    print_release_notes(resolved_since.as_deref(), &notes);
    Ok(Vec::new())
}

#[cfg(test)]
mod tests;
