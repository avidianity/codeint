use std::collections::BTreeSet;
use std::fs;

use serde_json::Value;

use crate::common::{init_git_repo, run_codeint_text};

const VALID_SEVERITIES: [&str; 5] = ["info", "minor", "major", "critical", "blocker"];

fn eroded_ts(name: &str) -> String {
    let conditions: Vec<String> = (1..=11).map(|n| format!("value > {n}")).collect();
    format!(
        "export function {name}(value: number): boolean {{\n  return {};\n}}\n",
        conditions.join(" && ")
    )
}

fn assert_valid_codeclimate_issue(issue: &Value) {
    let description = issue["description"]
        .as_str()
        .expect("description must be a string");
    assert!(!description.is_empty(), "description must be non-empty");
    let check_name = issue["check_name"]
        .as_str()
        .expect("check_name must be a string");
    assert!(
        check_name.starts_with("codeint/"),
        "unexpected check_name: {check_name}"
    );
    let fingerprint = issue["fingerprint"]
        .as_str()
        .expect("fingerprint must be a string");
    assert!(!fingerprint.is_empty(), "fingerprint must be non-empty");
    let severity = issue["severity"]
        .as_str()
        .expect("severity must be a string");
    assert!(
        VALID_SEVERITIES.contains(&severity),
        "unexpected severity: {severity}"
    );
    let path = issue["location"]["path"]
        .as_str()
        .expect("location.path must be a string");
    assert!(!path.is_empty() && !path.starts_with('/'));
    let begin = issue["location"]["lines"]["begin"]
        .as_u64()
        .expect("location.lines.begin must be a positive integer");
    assert!(begin >= 1);
}

#[test]
fn check_format_codeclimate_emits_valid_gitlab_code_quality_array_with_stable_fingerprints() {
    let repo = init_git_repo(&[
        ("src/eroded.ts", &eroded_ts("eroded")),
        ("src/clean.ts", "export const ok = 1;\n"),
    ]);

    let (first, _) = run_codeint_text(repo.path(), &["check", "--format", "codeclimate"], 0);
    let (second, _) = run_codeint_text(repo.path(), &["check", "--format", "codeclimate"], 0);
    assert_eq!(first, second, "codeclimate output must be deterministic");

    let issues: Vec<Value> = serde_json::from_str(&first).expect("valid JSON array");
    assert!(!issues.is_empty(), "expected at least one finding");
    for issue in &issues {
        assert_valid_codeclimate_issue(issue);
    }

    let (json_text, _) = run_codeint_text(repo.path(), &["check", "--format", "json"], 0);
    let report: Value = serde_json::from_str(&json_text).expect("valid check json");
    let expected_id = report["source_sets"]["production"]["erosion"]["findings"][0]["id"]
        .as_str()
        .expect("erosion finding id");

    let erosion_issue = issues
        .iter()
        .find(|issue| issue["check_name"] == "codeint/erosion")
        .expect("erosion issue");
    assert_eq!(erosion_issue["fingerprint"], expected_id);
    assert_eq!(erosion_issue["location"]["path"], "src/eroded.ts");
    assert_eq!(erosion_issue["location"]["lines"]["begin"], 1);

    let saved_path = repo.path().join("saved-check.json");
    fs::write(&saved_path, &json_text).expect("write saved report");
    let (rerendered, _) = run_codeint_text(
        repo.path(),
        &[
            "report",
            saved_path.to_str().expect("utf8 path"),
            "--format",
            "codeclimate",
        ],
        0,
    );
    assert_eq!(rerendered, first);
}

#[test]
fn check_format_codeclimate_on_clean_repo_emits_empty_array() {
    let repo = init_git_repo(&[("src/clean.ts", "export const answer = 42;\n")]);

    let (stdout, _) = run_codeint_text(repo.path(), &["check", "--format", "codeclimate"], 0);
    let issues: Vec<Value> = serde_json::from_str(&stdout).expect("valid JSON array");
    assert!(issues.is_empty(), "expected empty array, got {issues:?}");
}

#[test]
fn diff_format_codeclimate_emits_only_newly_introduced_findings() {
    let repo = init_git_repo(&[
        ("src/kept.ts", &eroded_ts("kept")),
        ("src/removed.ts", &eroded_ts("removed")),
    ]);
    fs::remove_file(repo.path().join("src/removed.ts")).expect("remove file");
    fs::write(repo.path().join("src/added.ts"), eroded_ts("added")).expect("write added");

    let (stdout, _) =
        run_codeint_text(repo.path(), &["diff", "HEAD", "--format", "codeclimate"], 0);
    let issues: Vec<Value> = serde_json::from_str(&stdout).expect("valid JSON array");
    assert_eq!(issues.len(), 1, "expected only the new finding: {issues:?}");
    assert_valid_codeclimate_issue(&issues[0]);
    assert_eq!(issues[0]["check_name"], "codeint/erosion");
    assert_eq!(issues[0]["location"]["path"], "src/added.ts");
    assert_eq!(issues[0]["location"]["lines"]["begin"], 1);
}

#[test]
fn codeclimate_hazards_never_leak_matched_source_text() {
    let secret = "SUPER_SECRET_TOKEN_987654321";
    let sql = format!("SELECT * FROM users WHERE api_key = '{secret}';\n");
    let repo = init_git_repo(&[("queries/users.sql", &sql)]);

    let (stdout, _) = run_codeint_text(repo.path(), &["check", "--format", "codeclimate"], 0);
    assert!(
        !stdout.contains(secret),
        "codeclimate output leaked secret source text: {stdout}"
    );
    assert!(
        !stdout.contains("SELECT *"),
        "codeclimate output leaked SQL source text: {stdout}"
    );

    let issues: Vec<Value> = serde_json::from_str(&stdout).expect("valid JSON array");
    let check_names: BTreeSet<&str> = issues
        .iter()
        .filter_map(|issue| issue["check_name"].as_str())
        .collect();
    assert!(
        check_names.contains("codeint/hazards/select-star"),
        "expected select-star hazard, got {check_names:?}"
    );
    let hazard = issues
        .iter()
        .find(|issue| issue["check_name"] == "codeint/hazards/select-star")
        .expect("select-star hazard");
    assert_valid_codeclimate_issue(hazard);
    assert_eq!(hazard["severity"], "critical");
    assert_eq!(hazard["location"]["path"], "queries/users.sql");
    assert_eq!(hazard["location"]["lines"]["begin"], 1);
}
