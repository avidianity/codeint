use std::collections::{BTreeMap, BTreeSet};

use codeint_config::{
    BASELINE_PATH, Configuration, DiffCheckRule, StateCheckViolation,
    compare_configuration_loosening, compare_state,
};
use codeint_git::{CommitId, LineRange, Repository, Snapshot, changed_line_ranges};
use codeint_model::{RepoPath, SourceSet, StableHasher, scan_suppressions, settle_source_set};
use codeint_report::DiffCheckFinding;

use crate::check::SelectedPackage;
use crate::state::load_states_for_diff;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LanguageKind {
    Ts,
    Rust,
    Python,
    Go,
    Dart,
    CSharp,
    Php,
    Shell,
    Sql,
}

impl LanguageKind {
    fn from_path(path: &str) -> Option<LanguageKind> {
        let (_, extension) = path.rsplit_once('.')?;
        match extension.to_ascii_lowercase().as_str() {
            "ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs" | "vue" | "svelte"
            | "astro" => Some(LanguageKind::Ts),
            "rs" => Some(LanguageKind::Rust),
            "py" => Some(LanguageKind::Python),
            "go" => Some(LanguageKind::Go),
            "dart" => Some(LanguageKind::Dart),
            "cs" => Some(LanguageKind::CSharp),
            "php" => Some(LanguageKind::Php),
            "sh" | "bash" | "zsh" | "bats" => Some(LanguageKind::Shell),
            "sql" => Some(LanguageKind::Sql),
            _ => None,
        }
    }
}

pub(crate) struct DiffChecksContext<'a> {
    pub(crate) repository: &'a Repository,
    pub(crate) configuration: &'a Configuration,
    pub(crate) base_snapshot: &'a Snapshot,
    pub(crate) head_snapshot: &'a Snapshot,
    pub(crate) head_commit: Option<CommitId>,
    pub(crate) renames: &'a BTreeMap<String, String>,
    pub(crate) selected_package: Option<&'a SelectedPackage>,
}

pub(crate) fn collect_diff_checks(
    ctx: &DiffChecksContext<'_>,
) -> BTreeMap<DiffCheckRule, Vec<DiffCheckFinding>> {
    let config = ctx.configuration.diff_checks;
    if !config.any_enabled() {
        return BTreeMap::new();
    }
    let mut results: BTreeMap<DiffCheckRule, Vec<DiffCheckFinding>> = BTreeMap::new();
    if config.weakened_tests || config.added_suppressions || config.test_only_branches {
        scan_source_files(ctx, &mut results);
    }
    if config.loosened_checks {
        let findings = scan_loosened_checks(ctx);
        if !findings.is_empty() {
            results.insert(DiffCheckRule::LoosenedChecks, findings);
        }
    }
    results
}

fn scan_source_files(
    ctx: &DiffChecksContext<'_>,
    results: &mut BTreeMap<DiffCheckRule, Vec<DiffCheckFinding>>,
) {
    let config = ctx.configuration.diff_checks;
    let Ok(changed_files) = ctx.head_snapshot.changed_files_from(ctx.base_snapshot) else {
        return;
    };
    let mut renamed_sources: BTreeSet<&str> = BTreeSet::new();
    for old_path in ctx.renames.values() {
        renamed_sources.insert(old_path.as_str());
    }

    for head_path in changed_files {
        if !matches_package(head_path.as_str(), ctx.selected_package) {
            continue;
        }
        let Some(language) = LanguageKind::from_path(head_path.as_str()) else {
            continue;
        };
        let Ok(head_bytes) = ctx.head_snapshot.read(&head_path) else {
            continue;
        };
        let Ok(head_text) = std::str::from_utf8(&head_bytes) else {
            continue;
        };
        let source_set = classify_source_set(&head_path, head_text, language, ctx.configuration);
        if matches!(source_set, SourceSet::Generated | SourceSet::Vendored) {
            continue;
        }
        let base_repo_path = ctx
            .renames
            .get(head_path.as_str())
            .and_then(|old| RepoPath::new(old).ok())
            .unwrap_or_else(|| head_path.clone());
        let base_bytes = if ctx.base_snapshot.contains_file(&base_repo_path) {
            ctx.base_snapshot.read(&base_repo_path).ok()
        } else {
            None
        };
        let base_text = base_bytes
            .as_deref()
            .and_then(|bytes| std::str::from_utf8(bytes).ok());
        let added_ranges = match base_bytes.as_deref() {
            Some(old) => changed_line_ranges(old, &head_bytes),
            None => whole_file_ranges(head_text),
        };

        if config.weakened_tests && source_set == SourceSet::Test {
            let findings = results.entry(DiffCheckRule::WeakenedTests).or_default();
            scan_weakened_test_file(
                head_path.as_str(),
                language,
                base_text,
                head_text,
                &added_ranges,
                findings,
            );
        }
        if config.added_suppressions {
            let findings = results.entry(DiffCheckRule::AddedSuppressions).or_default();
            scan_added_suppressions_in_file(
                head_path.as_str(),
                language,
                head_text,
                &added_ranges,
                findings,
            );
        }
        if config.test_only_branches && source_set == SourceSet::Production {
            let findings = results.entry(DiffCheckRule::TestOnlyBranches).or_default();
            scan_test_only_branches_in_file(
                head_path.as_str(),
                language,
                head_text,
                &added_ranges,
                findings,
            );
        }
    }

    if config.weakened_tests {
        let findings = results.entry(DiffCheckRule::WeakenedTests).or_default();
        scan_deleted_test_files(ctx, &renamed_sources, findings);
    }
}

fn scan_deleted_test_files(
    ctx: &DiffChecksContext<'_>,
    renamed_sources: &BTreeSet<&str>,
    findings: &mut Vec<DiffCheckFinding>,
) {
    for base_path in ctx.base_snapshot.files() {
        if ctx.head_snapshot.contains_file(base_path)
            || renamed_sources.contains(base_path.as_str())
            || !matches_package(base_path.as_str(), ctx.selected_package)
        {
            continue;
        }
        let Some(language) = LanguageKind::from_path(base_path.as_str()) else {
            continue;
        };
        let Ok(base_bytes) = ctx.base_snapshot.read(base_path) else {
            continue;
        };
        let Ok(base_text) = std::str::from_utf8(&base_bytes) else {
            continue;
        };
        let source_set = classify_source_set(base_path, base_text, language, ctx.configuration);
        if source_set != SourceSet::Test {
            continue;
        }
        let removed_tests = count_test_cases(base_text, language);
        if removed_tests > 0 {
            let detail = format!(
                "Removed {removed_tests} {} by deleting Test file",
                plural(removed_tests, "test case", "test cases")
            );
            findings.push(make_finding(
                DiffCheckRule::WeakenedTests,
                base_path.as_str(),
                1,
                "removed_test_cases",
                detail,
            ));
        }
    }
}

fn matches_package(path: &str, selected: Option<&SelectedPackage>) -> bool {
    let Some(package) = selected else {
        return true;
    };
    let root = package.as_str();
    if root == "." || root.is_empty() {
        return true;
    }
    path == root || path.starts_with(&format!("{root}/"))
}

fn classify_source_set(
    path: &RepoPath,
    text: &str,
    language: LanguageKind,
    configuration: &Configuration,
) -> SourceSet {
    let default_set = if path_looks_like_test(path.as_str(), language) {
        SourceSet::Test
    } else {
        SourceSet::Production
    };
    let settled = settle_source_set(path, text, default_set);
    configuration.source_set_overrides.source_set(path, settled)
}

fn path_looks_like_test(path: &str, language: LanguageKind) -> bool {
    let segments: Vec<&str> = path.split('/').collect();
    if segments
        .iter()
        .take(segments.len().saturating_sub(1))
        .any(|segment| {
            matches!(
                segment.to_ascii_lowercase().as_str(),
                "test" | "tests" | "__tests__" | "spec" | "specs" | "e2e" | "integration_tests"
            )
        })
    {
        return true;
    }
    let file_name = segments.last().copied().unwrap_or(path);
    let stem = file_name
        .rsplit_once('.')
        .map_or(file_name, |(stem, _)| stem);
    let lower_stem = stem.to_ascii_lowercase();
    match language {
        LanguageKind::Ts => {
            lower_stem.ends_with(".test")
                || lower_stem.ends_with(".spec")
                || lower_stem.ends_with("_test")
                || lower_stem.ends_with("_spec")
        }
        LanguageKind::Rust => lower_stem.ends_with("_test") || lower_stem.ends_with("_tests"),
        LanguageKind::Python => lower_stem.starts_with("test_") || lower_stem.ends_with("_test"),
        LanguageKind::Go => lower_stem.ends_with("_test"),
        LanguageKind::Dart => lower_stem.ends_with("_test"),
        LanguageKind::CSharp => {
            lower_stem.ends_with("test")
                || lower_stem.ends_with("tests")
                || lower_stem.ends_with("spec")
                || lower_stem.ends_with("specs")
        }
        LanguageKind::Php => lower_stem.ends_with("test") || lower_stem.ends_with("spec"),
        LanguageKind::Shell => file_name.ends_with(".bats") || lower_stem.ends_with("_test"),
        LanguageKind::Sql => false,
    }
}

fn whole_file_ranges(text: &str) -> Vec<LineRange> {
    let count = text.lines().count();
    match u32::try_from(count) {
        Ok(end) if end > 0 => vec![LineRange { start: 1, end }],
        _ => Vec::new(),
    }
}

fn line_in_ranges(line: u32, ranges: &[LineRange]) -> bool {
    ranges
        .iter()
        .any(|range| line >= range.start && line <= range.end)
}

fn scan_weakened_test_file(
    path: &str,
    language: LanguageKind,
    base_text: Option<&str>,
    head_text: &str,
    added_ranges: &[LineRange],
    findings: &mut Vec<DiffCheckFinding>,
) {
    for (index, raw_line) in head_text.lines().enumerate() {
        let Some(line_no) = u32::try_from(index + 1).ok() else {
            break;
        };
        if !line_in_ranges(line_no, added_ranges) {
            continue;
        }
        let code = strip_line_comment(raw_line, language);
        if let Some((kind, marker)) = detect_skip_or_focus_marker(code, language) {
            let label = if kind == "focus_marker" {
                "focus"
            } else {
                "skip"
            };
            findings.push(make_finding(
                DiffCheckRule::WeakenedTests,
                path,
                line_no,
                kind,
                format!("Added {label} marker `{marker}`"),
            ));
        }
    }

    let Some(base) = base_text else {
        return;
    };
    let base_tests = count_test_cases(base, language);
    let head_tests = count_test_cases(head_text, language);
    if head_tests < base_tests {
        let removed = base_tests - head_tests;
        findings.push(make_finding(
            DiffCheckRule::WeakenedTests,
            path,
            1,
            "removed_test_cases",
            format!(
                "Removed {removed} {} ({base_tests} to {head_tests})",
                plural(removed, "test case", "test cases")
            ),
        ));
    }
    let base_assertions = count_assertions(base, language);
    let head_assertions = count_assertions(head_text, language);
    if head_assertions < base_assertions {
        let removed = base_assertions - head_assertions;
        findings.push(make_finding(
            DiffCheckRule::WeakenedTests,
            path,
            1,
            "removed_assertions",
            format!(
                "Removed {removed} {} ({base_assertions} to {head_assertions})",
                plural(removed, "assertion", "assertions")
            ),
        ));
    }
}

fn detect_skip_or_focus_marker(
    code: &str,
    language: LanguageKind,
) -> Option<(&'static str, &'static str)> {
    let trimmed = code.trim();
    if trimmed.is_empty() {
        return None;
    }
    match language {
        LanguageKind::Ts => {
            for marker in [
                ".only(",
                "fit(",
                "ftest(",
                "fdescribe(",
                "fcontext(",
                "fspecify(",
            ] {
                if contains_token(trimmed, marker) {
                    return Some(("focus_marker", marker.trim_end_matches('(')));
                }
            }
            for marker in [
                ".skip(",
                "xit(",
                "xtest(",
                "xdescribe(",
                "xcontext(",
                "xspecify(",
                "test.fixme(",
            ] {
                if contains_token(trimmed, marker) {
                    return Some(("skip_marker", marker.trim_end_matches('(')));
                }
            }
            None
        }
        LanguageKind::Rust => {
            if trimmed.contains("#[ignore]")
                || trimmed.contains("#[ignore =")
                || trimmed.contains("#[ignore(")
            {
                Some(("skip_marker", "#[ignore]"))
            } else {
                None
            }
        }
        LanguageKind::Python => {
            if trimmed.contains("@pytest.mark.only") {
                return Some(("focus_marker", "@pytest.mark.only"));
            }
            for marker in [
                "@pytest.mark.skipif",
                "@pytest.mark.skip",
                "@pytest.mark.xfail",
                "pytest.skip(",
                "self.skipTest(",
                "@unittest.skipIf",
                "@unittest.skipUnless",
                "@unittest.skip",
            ] {
                if trimmed.contains(marker) {
                    return Some(("skip_marker", marker.trim_end_matches('(')));
                }
            }
            None
        }
        LanguageKind::Go => {
            for marker in [".Skip(", ".Skipf(", ".SkipNow("] {
                if trimmed.contains(marker) {
                    return Some(("skip_marker", marker.trim_end_matches('(')));
                }
            }
            None
        }
        LanguageKind::Dart => {
            if contains_named_arg(trimmed, "solo:") {
                Some(("focus_marker", "solo:"))
            } else if contains_named_arg(trimmed, "skip:") {
                Some(("skip_marker", "skip:"))
            } else {
                None
            }
        }
        LanguageKind::CSharp => {
            if trimmed.contains("[Fact(Skip") || trimmed.contains("[Theory(Skip") {
                Some(("skip_marker", "[Fact(Skip=...)]"))
            } else if trimmed.contains("[Ignore]") || trimmed.contains("[Ignore(") {
                Some(("skip_marker", "[Ignore]"))
            } else {
                None
            }
        }
        LanguageKind::Php => {
            if trimmed.contains("->only(") {
                return Some(("focus_marker", "->only"));
            }
            for marker in ["markTestSkipped(", "markTestIncomplete(", "->skip("] {
                if trimmed.contains(marker) {
                    return Some(("skip_marker", marker.trim_end_matches('(')));
                }
            }
            None
        }
        LanguageKind::Shell => {
            if trimmed == "skip" || trimmed.starts_with("skip ") {
                Some(("skip_marker", "skip"))
            } else {
                None
            }
        }
        LanguageKind::Sql => None,
    }
}

fn count_test_cases(text: &str, language: LanguageKind) -> usize {
    let mut count = 0usize;
    for raw_line in text.lines() {
        let code = strip_line_comment(raw_line, language).trim();
        if code.is_empty() {
            continue;
        }
        count += match language {
            LanguageKind::Ts => {
                count_token_occurrences(code, "it(")
                    + count_token_occurrences(code, "test(")
                    + count_token_occurrences(code, "specify(")
            }
            LanguageKind::Rust => usize::from(
                code.contains("#[test]")
                    || code.contains("#[tokio::test")
                    || code.contains("#[async_std::test")
                    || code.contains("#[actix_rt::test")
                    || code.contains("#[rstest"),
            ),
            LanguageKind::Python => {
                usize::from(code.starts_with("def test_") || code.starts_with("async def test_"))
            }
            LanguageKind::Go => {
                usize::from(code.starts_with("func Test")) + count_substring(code, ".Run(")
            }
            LanguageKind::Dart => {
                count_token_occurrences(code, "test(")
                    + count_token_occurrences(code, "testWidgets(")
            }
            LanguageKind::CSharp => usize::from(
                code.contains("[Fact")
                    || code.contains("[Theory")
                    || code.contains("[Test]")
                    || code.contains("[TestCase")
                    || code.contains("[TestMethod]"),
            ),
            LanguageKind::Php => {
                usize::from(code.contains("function test") || code.contains("#[Test]"))
                    + count_token_occurrences(code, "it(")
                    + count_token_occurrences(code, "test(")
            }
            LanguageKind::Shell => usize::from(code.starts_with("@test ")),
            LanguageKind::Sql => 0,
        };
    }
    count
}

fn count_assertions(text: &str, language: LanguageKind) -> usize {
    let mut count = 0usize;
    for raw_line in text.lines() {
        let code = strip_line_comment(raw_line, language).trim();
        if code.is_empty() {
            continue;
        }
        count += match language {
            LanguageKind::Ts => {
                count_token_occurrences(code, "expect(")
                    + count_token_occurrences(code, "assert(")
                    + count_token_occurrences(code, "assert.")
            }
            LanguageKind::Rust => {
                count_token_occurrences(code, "assert!(")
                    + count_token_occurrences(code, "assert_eq!(")
                    + count_token_occurrences(code, "assert_ne!(")
                    + count_token_occurrences(code, "debug_assert!(")
                    + count_token_occurrences(code, "debug_assert_eq!(")
                    + count_token_occurrences(code, "debug_assert_ne!(")
                    + count_token_occurrences(code, "assert_matches!(")
            }
            LanguageKind::Python => {
                usize::from(code.starts_with("assert "))
                    + count_substring(code, "self.assert")
                    + count_substring(code, "pytest.raises(")
            }
            LanguageKind::Go => {
                count_substring(code, ".Error(")
                    + count_substring(code, ".Errorf(")
                    + count_substring(code, ".Fatal(")
                    + count_substring(code, ".Fatalf(")
                    + count_substring(code, ".Fail(")
                    + count_substring(code, ".FailNow(")
                    + count_token_occurrences(code, "assert.")
                    + count_token_occurrences(code, "require.")
            }
            LanguageKind::Dart => {
                count_token_occurrences(code, "expect(")
                    + count_token_occurrences(code, "expectLater(")
                    + count_token_occurrences(code, "verify(")
            }
            LanguageKind::CSharp => {
                count_token_occurrences(code, "Assert.") + count_substring(code, ".Should(")
            }
            LanguageKind::Php => {
                count_substring(code, "$this->assert")
                    + count_substring(code, "self::assert")
                    + count_substring(code, "static::assert")
                    + count_substring(code, "Assert::assert")
                    + count_token_occurrences(code, "expect(")
            }
            LanguageKind::Shell => count_substring(code, "assert_"),
            LanguageKind::Sql => 0,
        };
    }
    count
}

fn scan_added_suppressions_in_file(
    path: &str,
    language: LanguageKind,
    head_text: &str,
    added_ranges: &[LineRange],
    findings: &mut Vec<DiffCheckFinding>,
) {
    let mut codeint_ignore_lines = BTreeSet::new();
    for entry in scan_suppressions(head_text) {
        if line_in_ranges(entry.line, added_ranges) {
            codeint_ignore_lines.insert(entry.line);
            let directive = match entry.kind {
                codeint_model::SuppressionKind::NextLine => "codeint-ignore-next-line",
                codeint_model::SuppressionKind::File => "codeint-ignore-file",
            };
            findings.push(make_finding(
                DiffCheckRule::AddedSuppressions,
                path,
                entry.line,
                "codeint_ignore",
                format!("Added suppression comment `{directive} {}`", entry.target),
            ));
        }
    }

    for (index, raw_line) in head_text.lines().enumerate() {
        let Some(line_no) = u32::try_from(index + 1).ok() else {
            break;
        };
        if !line_in_ranges(line_no, added_ranges) {
            continue;
        }
        let code_part = strip_line_comment(raw_line, language);
        if language == LanguageKind::Rust
            && (code_part.contains("#[allow(") || code_part.contains("#![allow("))
        {
            findings.push(make_finding(
                DiffCheckRule::AddedSuppressions,
                path,
                line_no,
                "rust_allow",
                "Added suppression attribute `#[allow(...)]`".to_owned(),
            ));
        }
        if language == LanguageKind::CSharp
            && code_part
                .trim_start()
                .starts_with("#pragma warning disable")
        {
            findings.push(make_finding(
                DiffCheckRule::AddedSuppressions,
                path,
                line_no,
                "pragma_warning_disable",
                "Added suppression directive `#pragma warning disable`".to_owned(),
            ));
        }

        let Some(comment) = extract_comment_text(raw_line, language) else {
            continue;
        };
        for (kind, label) in detect_comment_suppressions(comment, language) {
            if kind == "codeint_ignore" && codeint_ignore_lines.contains(&line_no) {
                continue;
            }
            findings.push(make_finding(
                DiffCheckRule::AddedSuppressions,
                path,
                line_no,
                kind,
                format!("Added suppression comment `{label}`"),
            ));
        }
    }
}

fn detect_comment_suppressions(
    comment: &str,
    language: LanguageKind,
) -> Vec<(&'static str, &'static str)> {
    let mut found = Vec::new();
    let trimmed = comment.trim();
    if trimmed.contains("eslint-disable") {
        found.push(("eslint_disable", "eslint-disable"));
    }
    if trimmed.contains("@ts-ignore") {
        found.push(("ts_ignore", "@ts-ignore"));
    }
    if trimmed.contains("@ts-expect-error") {
        found.push(("ts_expect_error", "@ts-expect-error"));
    }
    if trimmed.contains("@ts-nocheck") {
        found.push(("ts_nocheck", "@ts-nocheck"));
    }
    if language == LanguageKind::Python {
        let lower = trimmed.to_ascii_lowercase();
        if lower == "noqa"
            || lower.starts_with("noqa:")
            || lower.starts_with("noqa ")
            || lower.contains(" noqa")
        {
            found.push(("noqa", "# noqa"));
        }
        if lower.contains("type: ignore") || lower.contains("type:ignore") {
            found.push(("type_ignore", "# type: ignore"));
        }
        if lower.contains("pylint: disable") {
            found.push(("pylint_disable", "# pylint: disable"));
        }
    }
    if language == LanguageKind::Dart
        && (trimmed.starts_with("ignore:") || trimmed.starts_with("ignore_for_file:"))
    {
        found.push(("dart_ignore", "// ignore:"));
    }
    if language == LanguageKind::Go
        && (trimmed == "nolint" || trimmed.starts_with("nolint:") || trimmed.starts_with("nolint "))
    {
        found.push(("nolint", "// nolint"));
    }
    if language == LanguageKind::Php
        && (trimmed.contains("@phpstan-ignore")
            || trimmed.contains("@psalm-suppress")
            || trimmed.contains("phpcs:ignore"))
    {
        found.push(("php_ignore", "@phpstan-ignore"));
    }
    if language == LanguageKind::Shell && trimmed.contains("shellcheck disable=") {
        found.push(("shellcheck_disable", "# shellcheck disable="));
    }
    found
}

fn scan_test_only_branches_in_file(
    path: &str,
    language: LanguageKind,
    head_text: &str,
    added_ranges: &[LineRange],
    findings: &mut Vec<DiffCheckFinding>,
) {
    for (index, raw_line) in head_text.lines().enumerate() {
        let Some(line_no) = u32::try_from(index + 1).ok() else {
            break;
        };
        if !line_in_ranges(line_no, added_ranges) {
            continue;
        }
        let code = strip_line_comment(raw_line, language).trim();
        if code.is_empty() {
            continue;
        }
        if let Some((kind, snippet)) = detect_test_only_branch(code, language) {
            findings.push(make_finding(
                DiffCheckRule::TestOnlyBranches,
                path,
                line_no,
                kind,
                format!("Added test-environment branch `{snippet}` in Production file"),
            ));
        }
    }
}

fn detect_test_only_branch(
    code: &str,
    language: LanguageKind,
) -> Option<(&'static str, &'static str)> {
    match language {
        LanguageKind::Ts => {
            if code.contains("NODE_ENV")
                && (code.contains("'test'") || code.contains("\"test\"") || code.contains("`test`"))
            {
                return Some(("node_env_test", "NODE_ENV === 'test'"));
            }
            for marker in [
                "JEST_WORKER_ID",
                "VITEST_WORKER_ID",
                "import.meta.env.VITEST",
                "process.env.VITEST",
                "PLAYWRIGHT_TEST",
                "__VITEST__",
            ] {
                if code.contains(marker) {
                    return Some(("test_env_branch", marker));
                }
            }
            if code.contains("import.meta.env.MODE")
                && (code.contains("'test'") || code.contains("\"test\""))
            {
                return Some(("test_env_branch", "import.meta.env.MODE === 'test'"));
            }
            None
        }
        LanguageKind::Rust => {
            if code.contains("cfg!(test)") {
                Some(("cfg_test_branch", "cfg!(test)"))
            } else if code.contains("CARGO_CFG_TEST") {
                Some(("test_env_branch", "CARGO_CFG_TEST"))
            } else {
                None
            }
        }
        LanguageKind::Python => {
            for marker in ["PYTEST_CURRENT_TEST", "PYTEST_VERSION"] {
                if code.contains(marker) {
                    return Some(("test_env_branch", marker));
                }
            }
            if (code.contains("\"pytest\"") || code.contains("'pytest'"))
                && code.contains("sys.modules")
            {
                return Some(("test_env_branch", "'pytest' in sys.modules"));
            }
            if (code.contains("FLASK_ENV") || code.contains("DJANGO_ENV"))
                && (code.contains("'test'") || code.contains("\"test\""))
            {
                return Some(("test_env_branch", "ENV == 'test'"));
            }
            None
        }
        LanguageKind::Go => {
            if code.contains("testing.Testing()") {
                Some(("test_env_branch", "testing.Testing()"))
            } else if code.contains("flag.Lookup(\"test.v\")") {
                Some(("test_env_branch", "flag.Lookup(\"test.v\")"))
            } else {
                None
            }
        }
        LanguageKind::Dart => {
            if code.contains("FLUTTER_TEST") {
                Some(("test_env_branch", "FLUTTER_TEST"))
            } else {
                None
            }
        }
        LanguageKind::CSharp => {
            if code.contains("IsEnvironment(\"Testing\")")
                || code.contains("IsEnvironment(\"Test\")")
            {
                Some(("test_env_branch", "IsEnvironment(\"Testing\")"))
            } else if (code.contains("ASPNETCORE_ENVIRONMENT")
                || code.contains("DOTNET_ENVIRONMENT"))
                && (code.contains("\"Testing\"") || code.contains("\"Test\""))
            {
                Some(("test_env_branch", "DOTNET_ENVIRONMENT == \"Testing\""))
            } else {
                None
            }
        }
        LanguageKind::Php => {
            if code.contains("runningUnitTests()") {
                Some(("test_env_branch", "runningUnitTests()"))
            } else if code.contains("PHPUNIT_COMPOSER_INSTALL") {
                Some(("test_env_branch", "PHPUNIT_COMPOSER_INSTALL"))
            } else if code.contains("APP_ENV")
                && (code.contains("'testing'")
                    || code.contains("\"testing\"")
                    || code.contains("'test'")
                    || code.contains("\"test\""))
            {
                Some(("test_env_branch", "APP_ENV === 'testing'"))
            } else {
                None
            }
        }
        LanguageKind::Shell => {
            if code.contains("BATS_TEST_FILENAME") || code.contains("BATS_TMPDIR") {
                Some(("test_env_branch", "BATS_TEST_FILENAME"))
            } else if code.contains("NODE_ENV")
                && (code.contains("\"test\"") || code.contains("'test'"))
            {
                Some(("node_env_test", "NODE_ENV == test"))
            } else {
                None
            }
        }
        LanguageKind::Sql => None,
    }
}

fn scan_loosened_checks(ctx: &DiffChecksContext<'_>) -> Vec<DiffCheckFinding> {
    let Ok((base_state, head_state)) = load_states_for_diff(
        ctx.repository,
        ctx.base_snapshot,
        Some(ctx.head_snapshot),
        ctx.head_commit,
    ) else {
        return Vec::new();
    };
    let mut findings = Vec::new();

    if base_state.has_config {
        let config_path = head_state
            .config_path
            .as_deref()
            .or(base_state.config_path.as_deref())
            .unwrap_or("codeint.json");
        for item in compare_configuration_loosening(
            config_path,
            &base_state.configuration,
            &head_state.configuration,
        ) {
            findings.push(make_finding(
                DiffCheckRule::LoosenedChecks,
                &item.path,
                1,
                item.kind,
                item.detail,
            ));
        }
    }

    let state_comparison = compare_state(
        &base_state.ratchet_path,
        base_state.ratchet.as_ref(),
        head_state.ratchet.as_ref(),
        base_state.baseline.as_ref(),
        head_state.baseline.as_ref(),
        ctx.renames,
    );
    for violation in state_comparison.violations {
        let (path, kind) = match &violation {
            StateCheckViolation::RatchetFileDeleted { path } => {
                (path.as_str(), "ratchet_file_deleted")
            }
            StateCheckViolation::RatchetEntryRemoved { .. } => {
                (head_state.ratchet_path.as_str(), "ratchet_entry_removed")
            }
            StateCheckViolation::RatchetCeilingRaised { .. } => {
                (head_state.ratchet_path.as_str(), "ratchet_ceiling_raised")
            }
            StateCheckViolation::BaselineFindingsAdded { .. } => {
                (BASELINE_PATH, "baseline_findings_added")
            }
        };
        findings.push(make_finding(
            DiffCheckRule::LoosenedChecks,
            path,
            1,
            kind,
            violation.to_string(),
        ));
    }

    findings
}

fn strip_line_comment(line: &str, language: LanguageKind) -> &str {
    match find_comment_start(line, language) {
        Some((start, _)) => &line[..start],
        None => line,
    }
}

fn extract_comment_text(line: &str, language: LanguageKind) -> Option<&str> {
    let (_, body_start) = find_comment_start(line, language)?;
    let rest = &line[body_start..];
    let body = rest
        .strip_suffix("*/")
        .or_else(|| rest.strip_suffix("-->"))
        .unwrap_or(rest);
    Some(body.trim())
}

fn find_comment_start(line: &str, language: LanguageKind) -> Option<(usize, usize)> {
    let bytes = line.as_bytes();
    let mut index = 0usize;
    let mut quote: Option<u8> = None;
    let mut escaped = false;
    let uses_hash = matches!(
        language,
        LanguageKind::Python | LanguageKind::Shell | LanguageKind::Php
    );
    let uses_slash = !matches!(
        language,
        LanguageKind::Python | LanguageKind::Shell | LanguageKind::Sql
    );
    let uses_double_dash = language == LanguageKind::Sql;

    while index < bytes.len() {
        let byte = bytes[index];
        if let Some(delim) = quote {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == delim {
                quote = None;
            }
            index += 1;
            continue;
        }
        if matches!(byte, b'"' | b'\'' | b'`') {
            quote = Some(byte);
            index += 1;
            continue;
        }
        if uses_slash && byte == b'/' && index + 1 < bytes.len() {
            if bytes[index + 1] == b'/' {
                return Some((index, index + 2));
            }
            if bytes[index + 1] == b'*' {
                return Some((index, index + 2));
            }
        }
        if uses_hash && byte == b'#' {
            if language == LanguageKind::Php && bytes.get(index + 1) == Some(&b'[') {
                index += 1;
                continue;
            }
            return Some((index, index + 1));
        }
        if uses_double_dash && byte == b'-' && bytes.get(index + 1) == Some(&b'-') {
            return Some((index, index + 2));
        }
        if language == LanguageKind::Ts
            && byte == b'<'
            && bytes.get(index..index + 4) == Some(b"<!--")
        {
            return Some((index, index + 4));
        }
        index += 1;
    }
    None
}

fn contains_token(haystack: &str, needle: &str) -> bool {
    count_token_occurrences(haystack, needle) > 0
}

fn count_token_occurrences(haystack: &str, needle: &str) -> usize {
    let bytes = haystack.as_bytes();
    let needle_bytes = needle.as_bytes();
    if needle_bytes.is_empty() || needle_bytes.len() > bytes.len() {
        return 0;
    }
    let starts_ident = is_ident_byte(needle_bytes[0]);
    let mut count = 0usize;
    let mut offset = 0usize;
    while let Some(pos) = haystack[offset..].find(needle) {
        let absolute = offset + pos;
        let boundary_ok = !starts_ident
            || absolute == 0
            || !is_ident_byte(bytes[absolute - 1]) && bytes[absolute - 1] != b'.';
        if boundary_ok {
            count += 1;
        }
        offset = absolute + needle.len();
    }
    count
}

fn count_substring(haystack: &str, needle: &str) -> usize {
    haystack.matches(needle).count()
}

fn contains_named_arg(haystack: &str, needle: &str) -> bool {
    let bytes = haystack.as_bytes();
    let mut offset = 0usize;
    while let Some(pos) = haystack[offset..].find(needle) {
        let absolute = offset + pos;
        let before_ok = absolute == 0 || !is_ident_byte(bytes[absolute - 1]);
        if before_ok {
            return true;
        }
        offset = absolute + needle.len();
    }
    false
}

fn is_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$'
}

fn plural<'a>(count: usize, singular: &'a str, plural: &'a str) -> &'a str {
    if count == 1 { singular } else { plural }
}

fn make_finding(
    rule: DiffCheckRule,
    path: &str,
    line: u32,
    kind: &str,
    detail: String,
) -> DiffCheckFinding {
    let hash = StableHasher::new()
        .write_bytes(b"diff-check")
        .write_bytes(&[0])
        .write_bytes(rule.key().as_bytes())
        .write_bytes(&[0])
        .write_bytes(path.as_bytes())
        .write_bytes(&[0])
        .write_bytes(kind.as_bytes())
        .write_bytes(&[0])
        .write_bytes(detail.as_bytes())
        .write_u64(u64::from(line))
        .finish();
    let id = format!("{hash:016x}");
    DiffCheckFinding {
        id,
        path: path.to_owned(),
        line: line.max(1),
        kind: kind.to_owned(),
        detail,
        owners: Vec::new(),
    }
}
