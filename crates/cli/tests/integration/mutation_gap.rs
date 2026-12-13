use std::path::Path;

use serde_json::{Value, json};
use tempfile::TempDir;

use crate::common::{
    init_git_repo, run_codeint_output_with_cache, run_codeint_text, write_repo_files,
};

fn parse_json_output(dir: &Path, args: &[&str], expected_code: i32) -> Value {
    let (stdout, _) = run_codeint_text(dir, args, expected_code);
    serde_json::from_str(&stdout).expect("valid JSON report")
}

fn assert_mutation_report_error(dir: &Path, report_path: &str, expected_stderr: &str) {
    let output =
        run_codeint_output_with_cache(dir, &["check", "--mutation-report", report_path], None);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains(expected_stderr),
        "unexpected stderr: {stderr}"
    );
}

fn assert_mutation_gap_breach(report: &Value, field: &str) {
    let breaches = report[field].as_array().expect("breach array");
    assert!(
        breaches
            .iter()
            .any(|breach| breach["metric"] == json!("mutation_gap")),
        "expected mutation_gap breach in {field}: {breaches:?}"
    );
}

const SAMPLE_TS: &str = r#"export function strong(value: number): number {
  return value + 1;
}

export function weak(value: number): number {
  if (value > 0) {
    return value * 2;
  }
  return 0;
}
"#;

fn sample_mutation_report() -> String {
    json!({
        "schemaVersion": "1",
        "files": {
            "src/calc.ts": {
                "language": "typescript",
                "mutants": [
                    {
                        "id": "1",
                        "mutatorName": "ArithmeticOperator",
                        "status": "Killed",
                        "location": {
                            "start": { "line": 2, "column": 16 },
                            "end": { "line": 2, "column": 17 }
                        }
                    },
                    {
                        "id": "2",
                        "mutatorName": "ConditionalExpression",
                        "status": "Survived",
                        "location": {
                            "start": { "line": 6, "column": 7 },
                            "end": { "line": 6, "column": 16 }
                        }
                    },
                    {
                        "id": "3",
                        "mutatorName": "ArithmeticOperator",
                        "status": "Timeout",
                        "location": {
                            "start": { "line": 7, "column": 18 },
                            "end": { "line": 7, "column": 19 }
                        }
                    },
                    {
                        "id": "4",
                        "mutatorName": "BlockStatement",
                        "status": "CompileError",
                        "location": {
                            "start": { "line": 7, "column": 5 },
                            "end": { "line": 8, "column": 4 }
                        }
                    },
                    {
                        "id": "5",
                        "mutatorName": "BooleanLiteral",
                        "status": "NoCoverage",
                        "location": {
                            "start": { "line": 9, "column": 10 },
                            "end": { "line": 9, "column": 11 }
                        }
                    }
                ]
            }
        }
    })
    .to_string()
}

fn sample_repo() -> TempDir {
    init_git_repo(&[("src/calc.ts", SAMPLE_TS)])
}

#[test]
fn check_without_mutation_report_omits_mutation_gap_with_note() {
    let repo = sample_repo();
    let report = parse_json_output(repo.path(), &["check", "--format", "json"], 0);
    assert!(
        report["source_sets"]["production"]
            .get("mutation_gap")
            .is_none()
    );
    let note = report["mutation_gap_note"]
        .as_str()
        .expect("mutation_gap_note present when no mutation report is named");
    assert!(note.contains("Mutation"), "unexpected note: {note}");
}

#[test]
fn check_with_cli_mutation_report_measures_surviving_mutants_and_findings() {
    let repo = sample_repo();
    write_repo_files(
        repo.path(),
        &[("reports/mutation.json", &sample_mutation_report())],
    );
    let report = parse_json_output(
        repo.path(),
        &[
            "check",
            "--format",
            "json",
            "--mutation-report",
            "reports/mutation.json",
        ],
        0,
    );
    assert!(report.get("mutation_gap_note").is_none());
    let section = &report["source_sets"]["production"]["mutation_gap"];
    assert_eq!(section["ratio"], json!(0.5));
    assert_eq!(section["surviving_mutants"], json!(2));
    assert_eq!(section["killed_mutants"], json!(2));
    assert_eq!(section["total_mutants"], json!(4));
    assert_eq!(section["measured_functions"], json!(2));
    let findings = section["findings"].as_array().expect("findings array");
    assert_eq!(findings.len(), 1);
    let finding = &findings[0];
    assert_eq!(finding["path"], json!("src/calc.ts"));
    assert_eq!(finding["name"], json!("weak"));
    assert_eq!(finding["line"], json!(5));
    assert_eq!(finding["end_line"], json!(10));
    assert_eq!(finding["surviving_mutants"], json!(2));
    assert_eq!(finding["killed_mutants"], json!(1));
    assert_eq!(finding["total_mutants"], json!(3));
    assert!(finding["id"].as_str().is_some_and(|id| !id.is_empty()));
}

#[test]
fn check_with_config_mutation_reports_and_budget_enforces_limit() {
    let repo = sample_repo();
    let config = json!({
        "mutation_reports": ["reports/mutation.json"],
        "budgets": { "production": { "mutation_gap": 0.25 } }
    })
    .to_string();
    write_repo_files(
        repo.path(),
        &[
            ("reports/mutation.json", &sample_mutation_report()),
            ("codeint.json", &config),
        ],
    );
    let report = parse_json_output(repo.path(), &["check", "--format", "json"], 1);
    assert_eq!(
        report["source_sets"]["production"]["mutation_gap"]["ratio"],
        json!(0.5)
    );
    assert_mutation_gap_breach(&report, "over_budget");
}

#[test]
fn check_with_mutation_gap_budget_without_report_exits_with_code_2() {
    let repo = sample_repo();
    let config = json!({
        "budgets": { "production": { "mutation_gap": 0.2 } }
    })
    .to_string();
    write_repo_files(repo.path(), &[("codeint.json", &config)]);
    let output = run_codeint_output_with_cache(repo.path(), &["check", "--format", "json"], None);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("budgets.production.mutation_gap"),
        "unexpected stderr: {stderr}"
    );
}

#[test]
fn check_with_missing_or_invalid_mutation_report_exits_with_code_2() {
    let repo = sample_repo();
    assert_mutation_report_error(repo.path(), "reports/missing.json", "does not exist");
    write_repo_files(repo.path(), &[("reports/bad.json", "{ not json")]);
    assert_mutation_report_error(
        repo.path(),
        "reports/bad.json",
        "cannot parse Mutation report",
    );
}

#[test]
fn check_renders_mutation_gap_in_text_markdown_and_sarif() {
    let repo = sample_repo();
    write_repo_files(
        repo.path(),
        &[("reports/mutation.json", &sample_mutation_report())],
    );
    for (format, needle) in [
        ("text", "Mutation gap"),
        ("markdown", "Mutation gap"),
        ("sarif", "\"mutation_gap\""),
    ] {
        let (stdout, _) = run_codeint_text(
            repo.path(),
            &[
                "check",
                "--format",
                format,
                "--mutation-report",
                "reports/mutation.json",
            ],
            0,
        );
        assert!(
            stdout.contains(needle),
            "{format} output missing {needle}:\n{stdout}"
        );
    }
}

#[test]
fn diff_enforces_new_file_mutation_gap_budget_and_reports_note() {
    let repo = init_git_repo(&[(
        "src/base.ts",
        "export function base(): number { return 1; }\n",
    )]);
    let config = json!({
        "mutation_reports": ["reports/mutation.json"],
        "new_file_budgets": { "production": { "mutation_gap": 0.25 } }
    })
    .to_string();
    write_repo_files(
        repo.path(),
        &[
            ("src/calc.ts", SAMPLE_TS),
            ("reports/mutation.json", &sample_mutation_report()),
            ("codeint.json", &config),
        ],
    );
    let (stdout, _) = run_codeint_text(repo.path(), &["diff", "HEAD", "--format", "json"], 1);
    let report: Value = serde_json::from_str(&stdout).expect("valid JSON diff report");
    assert!(
        report["mutation_gap_note"]
            .as_str()
            .is_some_and(|note| note.contains("Mutation gap")),
        "missing mutation_gap_note in diff report: {report}"
    );
    assert_mutation_gap_breach(&report, "over_new_file_budget");
}
