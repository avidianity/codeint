use std::path::Path;

use codeint_report::{ReportSchemaKind, validate_report_json};
use serde_json::{Value, json};

use crate::common::{init_git_repo, run_codeint_text, run_git, write_repo_file};

const MODULE: (&str, &str) = (
    "src/m.ts",
    "export const a = () => 1;\nexport const b = () => 2;\n",
);
const IMPORTS: &str = "import { a, b } from '../src/m';\n";
const KEPT_CASE: &str = "it('a', () => {\n  expect(a()).toBe(1);\n});\n";
const REMOVED_CASE: &str = "it('b', () => {\n  expect(b()).toBe(2);\n});\n";
const TEST_FILE: &str = "tests/m.test.ts";
const REASON: &str = "b had no caller; deleted with its tests";

fn repo_with_test(test: &str) -> tempfile::TempDir {
    init_git_repo(&[MODULE, (TEST_FILE, test)])
}

fn repo_with_two_cases() -> tempfile::TempDir {
    repo_with_test(&format!("{IMPORTS}{KEPT_CASE}{REMOVED_CASE}"))
}

fn remove_second_case(root: &Path) {
    write_repo_file(root, TEST_FILE, &format!("{IMPORTS}{KEPT_CASE}"));
}

fn entry(path: &str, test_cases: u32, assertions: u32, reason: &str) -> Value {
    json!({ "path": path, "test_cases": test_cases, "assertions": assertions, "reason": reason })
}

fn write_entries(root: &Path, entries: &[Value]) {
    let config = json!({ "diff_checks": { "accepted_test_removals": entries } });
    write_repo_file(root, "codeint.json", &config.to_string());
}

fn commit_all(root: &Path) {
    run_git(root, &["add", "-A"]);
    run_git(root, &["commit", "-m", "next"]);
}

fn diff_with(root: &Path, extra: &[&str], expected_exit: i32) -> Value {
    let args = [&["diff", "HEAD", "--format", "json", "--all"], extra].concat();
    let (stdout, _) = run_codeint_text(root, &args, expected_exit);
    let parsed: Value = serde_json::from_str(&stdout).expect("valid diff json");
    validate_report_json(ReportSchemaKind::Diff, &parsed).expect("diff conforms to schema");
    parsed
}

fn diff(root: &Path, expected_exit: i32) -> Value {
    diff_with(root, &[], expected_exit)
}

fn removals(report: &Value) -> Vec<(String, String)> {
    report["diff_checks"]["weakened_tests"]["findings"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|finding| {
            let text = |key: &str| finding[key].as_str().unwrap_or_default().to_owned();
            (text("path"), text("detail"))
        })
        .collect()
}

fn removal(path: &str, detail: &str) -> (String, String) {
    (path.to_owned(), detail.to_owned())
}

fn both_removals() -> Vec<(String, String)> {
    vec![
        removal(TEST_FILE, "Removed 1 assertion (2 to 1)"),
        removal(TEST_FILE, "Removed 1 test case (2 to 1)"),
    ]
}

#[test]
fn an_exact_new_entry_accepts_the_removal_and_every_format_lists_it() {
    let repo = repo_with_two_cases();
    remove_second_case(repo.path());
    assert_eq!(removals(&diff(repo.path(), 1)), both_removals());

    let accepted = entry(TEST_FILE, 1, 1, REASON);
    write_entries(repo.path(), std::slice::from_ref(&accepted));
    let report = diff(repo.path(), 0);
    assert_eq!(removals(&report), []);
    assert_eq!(report["accepted_test_removals"], json!([accepted]));
    assert!(report.get("diff_checks").is_none(), "{report:#}");
    assert!(report.get("unmatched_test_removals").is_none());

    for format in ["toon", "text", "json", "sarif", "markdown", "codeclimate"] {
        let (output, _) = run_codeint_text(repo.path(), &["diff", "HEAD", "--format", format], 0);
        for part in [TEST_FILE, "b had no caller", "deleted with its tests"] {
            assert!(output.contains(part), "{format}: {output}");
        }
    }
    let (text, _) = run_codeint_text(repo.path(), &["diff", "HEAD", "--format", "text"], 0);
    assert!(
        text.contains(&format!(
            "  - {TEST_FILE}  1 test case, 1 assertion: {REASON}"
        )),
        "{text}"
    );
}

#[test]
fn an_entry_with_other_counts_accepts_nothing_and_is_reported() {
    let repo = repo_with_two_cases();
    remove_second_case(repo.path());
    for (test_cases, assertions) in [(1, 0), (0, 1), (2, 1), (1, 2)] {
        let unmatched = entry(TEST_FILE, test_cases, assertions, REASON);
        write_entries(repo.path(), std::slice::from_ref(&unmatched));
        let report = diff(repo.path(), 1);
        assert_eq!(removals(&report), both_removals());
        assert_eq!(report["unmatched_test_removals"], json!([unmatched]));
        assert!(report.get("accepted_test_removals").is_none());
    }
}

#[test]
fn an_entry_that_matches_no_removal_is_reported_without_failing() {
    let repo = repo_with_two_cases();
    let unmatched = entry("tests/other.test.ts", 1, 0, REASON);
    write_entries(repo.path(), std::slice::from_ref(&unmatched));
    assert_eq!(
        diff(repo.path(), 0)["unmatched_test_removals"],
        json!([unmatched])
    );
    for format in ["toon", "text", "sarif", "markdown", "codeclimate"] {
        let (output, _) = run_codeint_text(repo.path(), &["diff", "HEAD", "--format", format], 0);
        assert!(output.contains("tests/other.test.ts"), "{format}: {output}");
    }
}

#[test]
fn an_entry_works_only_in_the_change_that_adds_it() {
    let repo = repo_with_two_cases();
    let old = entry(TEST_FILE, 1, 1, REASON);
    write_entries(repo.path(), std::slice::from_ref(&old));
    commit_all(repo.path());

    remove_second_case(repo.path());
    let report = diff(repo.path(), 1);
    assert_eq!(removals(&report), both_removals());
    assert!(report.get("accepted_test_removals").is_none());
    assert!(report.get("unmatched_test_removals").is_none());

    write_entries(repo.path(), &[old.clone(), old.clone()]);
    assert_eq!(diff(repo.path(), 0)["accepted_test_removals"], json!([old]));
}

#[test]
fn one_removal_uses_one_entry() {
    let repo = repo_with_two_cases();
    remove_second_case(repo.path());
    let first = entry(TEST_FILE, 1, 1, "first");
    let second = entry(TEST_FILE, 1, 1, "second");
    write_entries(repo.path(), &[first.clone(), second.clone()]);
    let report = diff(repo.path(), 0);
    assert_eq!(report["accepted_test_removals"], json!([first]));
    assert_eq!(report["unmatched_test_removals"], json!([second]));
}

#[test]
fn removing_old_entries_raises_no_finding() {
    let repo = repo_with_two_cases();
    write_entries(
        repo.path(),
        &[
            entry(TEST_FILE, 1, 1, REASON),
            entry("tests/other.test.ts", 4, 0, REASON),
        ],
    );
    commit_all(repo.path());

    write_entries(repo.path(), &[]);
    assert!(diff(repo.path(), 0).get("diff_checks").is_none());
    std::fs::remove_file(repo.path().join("codeint.json")).expect("remove config");
    let report = diff(repo.path(), 0);
    assert!(report.get("diff_checks").is_none(), "{report:#}");
    assert!(report.get("unmatched_test_removals").is_none());
}

#[test]
fn an_entry_never_accepts_a_skip_marker() {
    let repo = repo_with_two_cases();
    write_repo_file(
        repo.path(),
        TEST_FILE,
        &format!("{IMPORTS}{}", KEPT_CASE.replace("it(", "it.skip(")),
    );
    write_entries(repo.path(), &[entry(TEST_FILE, 2, 1, REASON)]);
    let report = diff(repo.path(), 1);
    assert_eq!(
        removals(&report),
        [removal(TEST_FILE, "Added skip marker `.skip`")]
    );
    assert_eq!(
        report["accepted_test_removals"].as_array().map(Vec::len),
        Some(1)
    );
}

#[test]
fn a_package_run_ignores_entries_of_other_packages() {
    let repo = init_git_repo(&[
        ("package.json", r#"{ "workspaces": ["packages/*"] }"#),
        ("packages/one/package.json", r#"{ "name": "one" }"#),
        ("packages/one/src/m.ts", MODULE.1),
        ("packages/one/tests/m.test.ts", REMOVED_CASE),
        ("packages/two/package.json", r#"{ "name": "two" }"#),
        ("packages/two/src/m.ts", MODULE.1),
    ]);
    write_repo_file(repo.path(), "packages/one/tests/m.test.ts", "");
    write_entries(
        repo.path(),
        &[entry("packages/one/tests/m.test.ts", 1, 1, REASON)],
    );
    let other = diff_with(repo.path(), &["--package", "packages/two"], 0);
    assert!(other.get("unmatched_test_removals").is_none(), "{other:#}");
    let own = diff_with(repo.path(), &["--package", "packages/one"], 0);
    assert!(own.get("accepted_test_removals").is_some(), "{own:#}");
}

#[test]
fn deleting_a_test_file_that_holds_one_parameterized_or_concurrent_case_is_reported() {
    for case in [
        "it.each([1, 2])('a %i', (n) => {\n  expect(a()).toBe(n);\n});\n",
        "test.each`n\n${1}`('a $n', ({ n }) => {\n  expect(a()).toBe(n);\n});\n",
        "test.concurrent('a', async () => {\n  expect(a()).toBe(1);\n});\n",
    ] {
        let repo = repo_with_test(&format!("{IMPORTS}{case}"));
        std::fs::remove_file(repo.path().join(TEST_FILE)).expect("delete Test file");
        assert_eq!(
            removals(&diff(repo.path(), 1)),
            [removal(
                TEST_FILE,
                "Removed 1 test case by deleting Test file"
            )],
            "{case}"
        );
        write_entries(repo.path(), &[entry(TEST_FILE, 1, 0, REASON)]);
        diff(repo.path(), 0);
    }
}

#[test]
fn removing_a_parameterized_case_beside_a_plain_case_is_reported() {
    let each = "it.each([1, 2])('b %i', () => {\n  expect(b()).toBe(2);\n});\n";
    let repo = repo_with_test(&format!("{IMPORTS}{KEPT_CASE}{each}"));
    remove_second_case(repo.path());
    assert_eq!(removals(&diff(repo.path(), 1)), both_removals());
}

#[test]
fn a_file_that_does_not_parse_keeps_text_counts_on_both_sides() {
    let repo = repo_with_two_cases();
    write_repo_file(
        repo.path(),
        TEST_FILE,
        &format!("{IMPORTS}{KEPT_CASE}const = ;\n"),
    );
    assert_eq!(removals(&diff(repo.path(), 1)), both_removals());
}

#[test]
fn an_entry_without_a_reason_is_a_configuration_error() {
    let repo = repo_with_two_cases();
    write_entries(repo.path(), &[entry(TEST_FILE, 1, 1, "  ")]);
    let (_, stderr) = run_codeint_text(repo.path(), &["diff", "HEAD"], 2);
    assert!(
        stderr.contains("diff_checks.accepted_test_removals[0].reason must not be empty"),
        "{stderr}"
    );
}

#[test]
fn an_unreadable_base_configuration_accepts_nothing() {
    let repo = repo_with_two_cases();
    write_repo_file(repo.path(), "codeint.json", r#"{ "not_a_key": 1 }"#);
    commit_all(repo.path());
    remove_second_case(repo.path());
    let added = entry(TEST_FILE, 1, 1, REASON);
    write_entries(repo.path(), std::slice::from_ref(&added));
    let report = diff(repo.path(), 1);
    assert_eq!(removals(&report), both_removals());
    assert_eq!(report["unmatched_test_removals"], json!([added]));
}
