use std::path::Path;

use codeint_report::{ReportSchemaKind, validate_report_json};
use serde_json::{Value, json};

use crate::common::{
    MockGitHubServer, init_git_repo, run_codeint_text, run_comment_script, run_git, write_repo_file,
};

const MODULE: (&str, &str) = (
    "src/m.ts",
    "export const a = () => 1;\nexport const b = () => 2;\n",
);
const IMPORTS: &str = "import { a, b } from '../src/m';\n";
const KEPT_CASE: &str = "it('a', () => {\n  expect(a()).toBe(1);\n});\n";
const REMOVED_CASE: &str = "it('b', () => {\n  expect(b()).toBe(2);\n});\n";
const TEST_FILE: &str = "tests/m.test.ts";
pub(crate) const REASON: &str = "b had no caller; deleted with its tests";

fn repo_with_test(test: &str) -> tempfile::TempDir {
    init_git_repo(&[MODULE, (TEST_FILE, test)])
}

fn repo_with_two_cases() -> tempfile::TempDir {
    repo_with_test(&format!("{IMPORTS}{KEPT_CASE}{REMOVED_CASE}"))
}

fn remove_second_case(root: &Path) {
    write_repo_file(root, TEST_FILE, &format!("{IMPORTS}{KEPT_CASE}"));
}

pub(crate) fn entry(path: &str, test_cases: u32, assertions: u32, reason: &str) -> Value {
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

pub(crate) fn diff(root: &Path, expected_exit: i32) -> Value {
    diff_with(root, &[], expected_exit)
}

pub(crate) fn removals(report: &Value) -> Vec<(String, String)> {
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

pub(crate) fn removal(path: &str, detail: &str) -> (String, String) {
    (path.to_owned(), detail.to_owned())
}

fn assert_reported(root: &Path, path: &str, detail: &str, case: &str) {
    assert_eq!(removals(&diff(root, 1)), [removal(path, detail)], "{case}");
}

pub(crate) fn diff_with_entry(root: &Path, accepted: &Value, expected_exit: i32) -> Value {
    write_entries(root, std::slice::from_ref(accepted));
    diff(root, expected_exit)
}

fn assert_stays_old(report: &Value) {
    assert_eq!(removals(report), both_removals());
    assert!(report.get("accepted_test_removals").is_none());
    assert!(report.get("unmatched_test_removals").is_none());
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
    assert_stays_old(&report);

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
fn identical_unmatched_entries_get_different_code_climate_fingerprints() {
    let repo = repo_with_two_cases();
    let entries = vec![entry(TEST_FILE, 1, 1, REASON); 3];
    write_entries(repo.path(), &entries);
    let args = ["diff", "HEAD", "--format", "codeclimate"];
    let (output, _) = run_codeint_text(repo.path(), &args, 0);
    let issues: Vec<Value> = serde_json::from_str(&output).expect("valid Code Climate JSON");
    let fingerprints: std::collections::BTreeSet<&str> = issues
        .iter()
        .filter_map(|issue| issue["fingerprint"].as_str())
        .collect();
    assert_eq!((issues.len(), fingerprints.len()), (3, 3), "{output}");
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
        assert_reported(
            repo.path(),
            TEST_FILE,
            "Removed 1 test case and 1 assertion by deleting Test file",
            case,
        );
        diff_with_entry(repo.path(), &entry(TEST_FILE, 1, 0, REASON), 1);
        diff_with_entry(repo.path(), &entry(TEST_FILE, 1, 1, REASON), 0);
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

fn assert_names_the_empty_reason(stderr: &str) {
    let error = "diff_checks.accepted_test_removals[0].reason must not be empty";
    assert!(stderr.contains(error), "{stderr}");
}

#[test]
fn an_entry_without_a_reason_is_a_configuration_error() {
    let repo = repo_with_two_cases();
    write_entries(repo.path(), &[entry(TEST_FILE, 1, 1, "  ")]);
    let (_, stderr) = run_codeint_text(repo.path(), &["diff", "HEAD"], 2);
    assert_names_the_empty_reason(&stderr);
    let remedy = "Copy the path and the counts from the weakened_tests Finding";
    assert!(stderr.contains(remedy), "{stderr}");
}

#[test]
fn an_invalid_entry_in_the_head_commit_is_named_and_accepts_nothing() {
    let repo = repo_with_two_cases();
    let root = repo.path();
    remove_second_case(root);
    write_entries(root, &[entry(TEST_FILE, 1, 1, "...")]);
    commit_all(root);
    run_git(root, &["branch", "head"]);
    run_git(root, &["checkout", "--detach", "HEAD~1"]);
    write_repo_file(
        root,
        "codeint.json",
        r#"{ "diff_checks": { "loosened_checks": false } }"#,
    );
    let args = ["diff", "HEAD", "--head", "head", "--format", "json"];
    let (stdout, stderr) = run_codeint_text(root, &args, 1);
    let report: Value = serde_json::from_str(&stdout).expect("valid diff json");
    assert_eq!(removals(&report), both_removals());
    assert_names_the_empty_reason(&stderr);
}

#[test]
fn an_unreadable_base_configuration_accepts_nothing() {
    let repo = repo_with_two_cases();
    write_repo_file(repo.path(), "codeint.json", r#"{ "not_a_key": 1 }"#);
    commit_all(repo.path());
    remove_second_case(repo.path());
    let added = entry(TEST_FILE, 1, 1, REASON);
    let config = json!({
        "diff_checks": {
            "loosened_checks": false,
            "accepted_test_removals": [added],
        }
    });
    write_repo_file(repo.path(), "codeint.json", &config.to_string());
    let report = diff(repo.path(), 1);
    assert_eq!(removals(&report), both_removals());
    assert_eq!(report["unmatched_test_removals"], json!([added]));
    let (_, stderr) = run_codeint_text(repo.path(), &["diff", "HEAD"], 1);
    assert!(
        stderr.contains("the configuration of the merge base is invalid: "),
        "{stderr}"
    );
    assert!(stderr.contains("not_a_key"), "{stderr}");
}

#[test]
fn every_added_focus_form_is_reported_once() {
    for focused in [
        "it.only('b',",
        "it.only.each([1])('b',",
        "it.only.each`n\n${1}`('b',",
        "it.only<object>('b',",
        "test.only.for([1])('b',",
        "it.only.concurrent('b',",
        "it.only\n  ('b',",
        "it\n  .only\n  .each([1])('b',",
        "it['only']('b',",
        "(it.only)('b',",
        "it.only!('b',",
    ] {
        let repo = repo_with_two_cases();
        let focused_case = REMOVED_CASE.replace("it('b',", focused);
        write_repo_file(
            repo.path(),
            TEST_FILE,
            &format!("{IMPORTS}{KEPT_CASE}{focused_case}"),
        );
        assert_reported(
            repo.path(),
            TEST_FILE,
            "Added focus marker `.only`",
            focused,
        );
    }
}

#[test]
fn a_focused_suite_is_reported_and_an_old_focus_is_not() {
    let suite = |call: &str| format!("{IMPORTS}{call}('g', () => {{\n{KEPT_CASE}}});\n");
    for call in [
        "describe.only.each([1])",
        "describe['only']",
        "(describe.only)",
        "describe.only!",
    ] {
        let repo = repo_with_test(&suite("describe"));
        let focused = suite(call);
        write_repo_file(repo.path(), TEST_FILE, &focused);
        assert_reported(repo.path(), TEST_FILE, "Added focus marker `.only`", call);
        commit_all(repo.path());
        write_repo_file(repo.path(), TEST_FILE, &format!("{focused}{REMOVED_CASE}"));
        assert_eq!(removals(&diff(repo.path(), 0)), [], "{call}");
    }
}

#[test]
fn a_property_or_method_named_only_that_focuses_no_test_is_not_a_focus_marker() {
    for statement in [
        "schema.only<string>('x');",
        "for (const test of specs) { if (test.only && test.only.includes(name)) run(test); }",
        "log(options.context.only.join(', '));",
        "const names = suite.only.map((file) => file.name);",
    ] {
        let repo = repo_with_two_cases();
        let text = format!("{IMPORTS}{KEPT_CASE}{REMOVED_CASE}{statement}\n");
        write_repo_file(repo.path(), TEST_FILE, &text);
        assert_eq!(removals(&diff(repo.path(), 0)), [], "{statement}");
    }
}

fn assert_lists(output: &str, lines: &[String]) {
    for line in lines {
        assert!(output.contains(line), "{line} is missing");
    }
}

fn saved_check_run(root: &Path, expected_exit: i32) -> (String, String) {
    write_repo_file(root, "report.json", &diff(root, expected_exit).to_string());
    let (stdout, _) = run_codeint_text(root, &["report", "report.json", "--check-run"], 0);
    let requests: Value = serde_json::from_str(&stdout).expect("valid check-run JSON");
    let output = &requests[0]["body"]["output"];
    let text = |key: &str| output[key].as_str().expect("check-run text").to_owned();
    (text("title"), text("summary"))
}

#[test]
fn a_check_run_lists_accepted_and_unmatched_entries() {
    let repo = repo_with_two_cases();
    remove_second_case(repo.path());
    write_entries(
        repo.path(),
        &[
            entry(TEST_FILE, 1, 1, REASON),
            entry("tests/other.test.ts", 1, 0, REASON),
        ],
    );
    let (title, summary) = saved_check_run(repo.path(), 0);
    assert_eq!(title, "No Findings, 1 accepted test removal");
    assert_lists(
        &summary,
        &[
            format!(
                "Accepted test removals:\n\n- `{TEST_FILE}`  1 test case, 1 assertion: `{REASON}`"
            ),
            format!("- `tests/other.test.ts`  1 test case, 0 assertions: `{REASON}`"),
        ],
    );
}

const DELETED_FILE: &str = "tests/k.test.ts";

fn pull_request_comment(root: &Path) -> String {
    let args = ["report", "report.json", "--format", "markdown"];
    let (markdown, _) = run_codeint_text(root, &args, 0);
    write_repo_file(root, "report.md", &markdown);
    let server = MockGitHubServer::spawn(vec![(200, json!([])), (201, json!({}))]);
    let output = run_comment_script(&server, &root.join("report.md"), "0");
    assert!(output.status.success(), "{output:?}");
    let requests = server.finish();
    let body = &requests[1].body["body"];
    body.as_str().expect("comment body").to_owned()
}

fn assert_reviewers_see_both_removals(files: &[(&str, &str)], reason: &str, config: &Value) {
    assert_reviewers_see_every_entry(files, reason, config, 0);
}

fn assert_reviewers_see_every_entry(
    files: &[(&str, &str)],
    reason: &str,
    config: &Value,
    expected_exit: i32,
) {
    let five_cases = format!("{IMPORTS}{}", KEPT_CASE.repeat(5));
    let two_cases = format!("{IMPORTS}{KEPT_CASE}{REMOVED_CASE}");
    let repo = init_git_repo(&[MODULE, (TEST_FILE, &two_cases), (DELETED_FILE, &five_cases)]);
    remove_second_case(repo.path());
    std::fs::remove_file(repo.path().join(DELETED_FILE)).expect("delete Test file");
    for (path, text) in files {
        write_repo_file(repo.path(), path, text);
    }
    let mut config = config.clone();
    config["diff_checks"]["accepted_test_removals"] = json!([
        entry(TEST_FILE, 1, 1, reason),
        entry(DELETED_FILE, 5, 5, REASON),
        entry("tests/other.test.ts", 1, 0, reason),
    ]);
    write_repo_file(repo.path(), "codeint.json", &config.to_string());
    let (title, summary) = saved_check_run(repo.path(), expected_exit);
    assert!(title.contains(", 2 accepted test removals"), "{title}");
    assert_lists(
        &summary,
        &[
            format!("- `{TEST_FILE}`  1 test case, 1 assertion: "),
            format!("- `{DELETED_FILE}`  5 test cases, 5 assertions: `{REASON}`"),
            "- `tests/other.test.ts`  1 test case, 0 assertions: ".to_owned(),
        ],
    );

    let comment = pull_request_comment(repo.path());
    assert_lists(
        &comment,
        &[
            format!("| `{TEST_FILE}` | 1 | 1 |"),
            format!("| `{DELETED_FILE}` | 5 | 5 |"),
            "| `tests/other.test.ts` | 1 | 0 |".to_owned(),
        ],
    );
}

#[test]
fn a_long_reason_hides_no_entry_from_reviewers() {
    assert_reviewers_see_both_removals(&[], &"long ".repeat(13_200), &json!({}));
}

#[test]
fn a_long_path_hides_no_entry_from_reviewers() {
    let repo = init_git_repo(&[MODULE, (TEST_FILE, &format!("{IMPORTS}{KEPT_CASE}"))]);
    let root = repo.path();
    let long_path = format!("src/{}/end.test.ts", "x".repeat(65_400));
    let short_path = "src/second.test.ts";
    write_entries(
        root,
        &[
            entry(&long_path, 1, 0, REASON),
            entry(short_path, 9, 9, REASON),
        ],
    );
    let (_, summary) = saved_check_run(root, 0);
    let comment = pull_request_comment(root);
    for output in [&summary, &comment] {
        assert!(output.contains("xx/end.test.ts`"), "{output}");
        assert!(output.contains(&format!("`{short_path}`")), "{output}");
    }
}

#[test]
fn many_findings_hide_no_entry_from_reviewers() {
    let suppressions: String = (0..900)
        .map(|n| format!("// eslint-disable-next-line no-console\nexport const v{n} = {n};\n"))
        .collect();
    let config = json!({
        "diff_checks": { "loosened_checks": false },
        "regression_limits": { "added_suppressions": { "new_findings": "never" } }
    });
    let path = "src/a_folder_with_a_long_name/another_folder_with_a_long_name/many.ts";
    assert_reviewers_see_both_removals(&[(path, &suppressions)], REASON, &config);
}

#[test]
fn a_manifest_warning_hides_no_entry_from_reviewers() {
    let long_line = "x".repeat(70_000);
    for path in ["fixtures/Cargo.toml", "fixtures/pyproject.toml"] {
        assert_reviewers_see_both_removals(&[(path, &long_line)], REASON, &json!({}));
    }
    let paths: Vec<String> = (0..400)
        .map(|n| format!("fixtures/broken_package_number_{n}/package.json"))
        .collect();
    let broken: Vec<(&str, &str)> = paths.iter().map(|path| (path.as_str(), "{")).collect();
    assert_reviewers_see_both_removals(&broken, REASON, &json!({}));
}

#[test]
fn many_gate_failures_hide_no_entry_from_reviewers() {
    let folder = "a_folder_with_a_long_name/".repeat(6);
    let paths: Vec<String> = (0..400)
        .map(|n| format!("db/{folder}query_{n}.sql"))
        .collect();
    let queries: Vec<(&str, &str)> = paths
        .iter()
        .map(|path| (path.as_str(), "SELECT * FROM orders;\n"))
        .collect();
    let config = json!({ "regression_limits": { "per_file": true } });
    assert_reviewers_see_every_entry(&queries, REASON, &config, 1);
}

const HTML_REASON: &str = "ok </li></ul><details><summary>more";

fn assert_starts_no_element(summary: &str) {
    let outside_code: String = summary.split('`').step_by(2).collect();
    assert!(!outside_code.replace("\\<", "").contains('<'), "{summary}");
}

#[test]
fn html_in_an_entry_stays_text_in_the_check_run_summary() {
    let two_cases = format!("{IMPORTS}{KEPT_CASE}{REMOVED_CASE}");
    let one_case = format!("{IMPORTS}{KEPT_CASE}");
    let unaccepted = "tests/z.test.ts";
    let repo = init_git_repo(&[
        MODULE,
        (TEST_FILE, &two_cases),
        (DELETED_FILE, &one_case),
        (unaccepted, &one_case),
    ]);
    let root = repo.path();
    remove_second_case(root);
    std::fs::remove_file(root.join(DELETED_FILE)).expect("delete Test file");
    write_entries(
        root,
        &[
            entry(TEST_FILE, 1, 1, HTML_REASON),
            entry(DELETED_FILE, 1, 1, REASON),
            entry("# <details>.test.ts", 1, 0, HTML_REASON),
        ],
    );
    let accepted = format!(
        "- `{TEST_FILE}`  1 test case, 1 assertion: `{HTML_REASON}`\n- `{DELETED_FILE}`  1 test case, 1 assertion: `{REASON}`"
    );
    let unmatched = format!("- `# <details>.test.ts`  1 test case, 0 assertions: `{HTML_REASON}`");
    let (_, passing) = saved_check_run(root, 0);
    assert_starts_no_element(&passing);
    assert_lists(&passing, &[accepted.clone(), unmatched.clone()]);

    std::fs::remove_file(root.join(unaccepted)).expect("delete Test file");
    let (_, failing) = saved_check_run(root, 1);
    assert_starts_no_element(&failing);
    let finding = format!("- `weakened_tests` `{unaccepted}`:1: ");
    let lines = [
        accepted,
        "Gate failures:\n\n- ".to_owned(),
        unmatched,
        finding,
    ];
    assert_lists(&failing, &lines);
}

#[test]
fn a_formula_in_a_reason_stays_text_for_reviewers() {
    let repo = repo_with_two_cases();
    remove_second_case(repo.path());
    let formula = r"$\phantom{the tests failed}$ @someone";
    write_entries(repo.path(), &[entry(TEST_FILE, 1, 1, formula)]);
    let (_, summary) = saved_check_run(repo.path(), 0);
    let line = format!("- `{TEST_FILE}`  1 test case, 1 assertion: `{formula}`");
    assert_lists(&summary, &[line]);
    let comment = pull_request_comment(repo.path());
    let row = format!("| `{TEST_FILE}` | 1 | 1 | `{formula}` |");
    assert_lists(&comment, &[row]);
}

#[test]
fn a_long_run_of_backticks_ends_no_code_span_for_reviewers() {
    let repo = repo_with_two_cases();
    remove_second_case(repo.path());
    let html = "</li></ul></table><details>";
    let [longest_run, too_long_run] = [79, 80].map(|length| "`".repeat(length));
    let entries = [
        entry(TEST_FILE, 1, 1, &format!("a {too_long_run} {html}")),
        entry("tests/other.test.ts", 1, 0, &format!("a {longest_run} b")),
    ];
    write_entries(repo.path(), &entries);
    let (_, summary) = saved_check_run(repo.path(), 0);
    let comment = pull_request_comment(repo.path());
    let escaped_run = r"\u{60}".repeat(80);
    let longest_fence = "`".repeat(80);
    for output in [summary, comment] {
        let reasons = [
            format!("`a {escaped_run} {html}`"),
            format!("{longest_fence}a {longest_run} b{longest_fence}"),
        ];
        assert_lists(&output, &reasons);
        assert!(!output.contains(&"`".repeat(81)), "{output}");
    }
}

#[cfg(unix)]
#[test]
fn html_in_a_finding_path_stays_text_in_the_check_run_summary() {
    let html_test = "tests/<details>.test.ts";
    let test = format!("{IMPORTS}{KEPT_CASE}");
    let repo = init_git_repo(&[MODULE, (html_test, &test)]);
    std::fs::remove_file(repo.path().join(html_test)).expect("delete Test file");
    let (_, summary) = saved_check_run(repo.path(), 1);
    assert_starts_no_element(&summary);
    assert_lists(&summary, &[format!("- `weakened_tests` `{html_test}`:1: ")]);
}

#[test]
fn an_old_entry_with_a_new_reason_stays_old() {
    let repo = repo_with_two_cases();
    write_entries(repo.path(), &[entry(TEST_FILE, 1, 1, REASON)]);
    commit_all(repo.path());
    remove_second_case(repo.path());
    let report = diff_with_entry(repo.path(), &entry(TEST_FILE, 1, 1, "another reason"), 1);
    assert_stays_old(&report);

    let added = entry(TEST_FILE, 1, 1, "a second removal");
    write_entries(
        repo.path(),
        &[added.clone(), entry(TEST_FILE, 1, 1, REASON)],
    );
    assert_eq!(
        diff(repo.path(), 0)["accepted_test_removals"],
        json!([added])
    );
}

#[test]
fn removing_an_assertion_that_is_passed_as_a_value_is_reported() {
    let case = "it('a', () => {\n  [b()].forEach(assert.ok);\n  expect(a()).toBe(1);\n});\n";
    let repo = repo_with_test(&format!("{IMPORTS}{case}"));
    write_repo_file(repo.path(), TEST_FILE, &format!("{IMPORTS}{KEPT_CASE}"));
    assert_reported(
        repo.path(),
        TEST_FILE,
        "Removed 1 assertion (2 to 1)",
        "no entry",
    );
}

#[test]
fn text_and_markdown_output_escape_control_and_direction_characters() {
    let repo = repo_with_two_cases();
    let hostile = entry(
        "tests/\u{1b}[2J.test.ts",
        1,
        0,
        "gone \u{1b}[31mred \u{202e}txet \u{200b}\u{7f}end",
    );
    write_entries(repo.path(), &[hostile]);
    let (text, _) = run_codeint_text(repo.path(), &["diff", "HEAD", "--format", "text"], 0);
    assert!(
        text.contains(
            "tests/\\u{1b}[2J.test.ts  1 test case, 0 assertions: gone \\u{1b}[31mred \\u{202e}txet \\u{200b}\\u{7f}end"
        ),
        "{text:?}"
    );
    let (markdown, _) = run_codeint_text(repo.path(), &["diff", "HEAD", "--format", "markdown"], 0);
    assert!(
        markdown.contains(
            "| `tests/\\u{1b}[2J.test.ts` | 1 | 0 | `gone \\u{1b}[31mred \\u{202e}txet \\u{200b}\\u{7f}end` |"
        ),
        "{markdown:?}"
    );
}
