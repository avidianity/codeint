use crate::common as git_helpers;

use std::fs;
use std::path::Path;

use self::git_helpers::{commit_all, run_git as git, write_repo_file as write_file};
use codeint::{
    DiffOptions, ReportFormat, ReportRenderFormat, StateCheckOptions, StateCheckViolation, diff,
    state_check,
};
use serde_json::{Value, json};
use tempfile::TempDir;

fn init_repo() -> TempDir {
    let dir = TempDir::new().expect("tempdir");
    crate::common::init_main(dir.path());
    write_file(
        dir.path(),
        "src/base.ts",
        "export function ok(x: number): number {\n  return x + 1;\n}\n",
    );
    commit_all(dir.path(), "initial");
    dir
}

fn new_verbosity_findings(dir: &Path, options: &DiffOptions) -> Vec<Value> {
    let outcome = diff(dir, "HEAD", options).expect("diff");
    let rendered = outcome
        .report
        .render(ReportFormat::Json)
        .expect("render json");
    let parsed: Value = serde_json::from_str(&rendered).expect("parse json");
    parsed["source_sets"]["production"]["verbosity"]["new"]
        .as_array()
        .expect("new array")
        .clone()
}

#[test]
fn rust_sdk_diff_renders_all_formats_and_omits_when_none() {
    let dir = init_repo();
    write_file(
        dir.path(),
        "src/verbose.ts",
        "export function checkFlag(v: boolean): boolean {\n  return v ? true : false;\n}\n",
    );

    let unformatted = diff(dir.path(), "HEAD", &DiffOptions::default()).expect("diff default");
    assert!(unformatted.rendered.is_none());

    for format in [
        ReportRenderFormat::Toon,
        ReportRenderFormat::Text,
        ReportRenderFormat::Json,
        ReportRenderFormat::Sarif,
        ReportRenderFormat::Markdown,
    ] {
        let outcome = diff(
            dir.path(),
            "HEAD",
            &DiffOptions {
                format: Some(format),
                ..DiffOptions::default()
            },
        )
        .expect("diff with format");
        let expected = outcome
            .report
            .render(format.as_report_format())
            .expect("direct render");
        let rendered = outcome.rendered.as_deref().expect("rendered output");
        assert!(!rendered.is_empty());
        assert_eq!(rendered, expected);
    }
}

#[test]
fn rust_sdk_diff_respects_rename_threshold_and_validates_bounds() {
    let dir = init_repo();
    let verbose_source =
        "export function checkFlag(v: boolean): boolean {\n  return v ? true : false;\n}\n";
    write_file(dir.path(), "src/original.ts", verbose_source);
    git(dir.path(), &["add", "-A"]);
    git(dir.path(), &["commit", "-m", "add verbose file"]);

    fs::remove_file(dir.path().join("src/original.ts")).expect("remove original");
    write_file(dir.path(), "src/renamed.ts", verbose_source);

    let with_renames_new = new_verbosity_findings(dir.path(), &DiffOptions::default());
    assert!(with_renames_new.is_empty());

    let without_renames_new = new_verbosity_findings(
        dir.path(),
        &DiffOptions {
            rename_threshold: 0,
            ..DiffOptions::default()
        },
    );
    assert_eq!(without_renames_new.len(), 1);
    assert_eq!(without_renames_new[0]["path"], "src/renamed.ts");

    let out_of_range = diff(
        dir.path(),
        "HEAD",
        &DiffOptions {
            rename_threshold: 101,
            ..DiffOptions::default()
        },
    )
    .err()
    .expect("rejects rename_threshold > 100");
    assert!(!out_of_range.message().is_empty());
    assert!(!out_of_range.remedy().is_empty());
}

#[test]
fn rust_sdk_state_check_covers_pass_violation_options_and_error() {
    let dir = init_repo();
    write_file(
        dir.path(),
        ".codeint/ratchet.json",
        &serde_json::to_string_pretty(&json!({
            "schema_version": 1,
            "source_sets": {
                "production": {
                    "erosion": { "ceiling": 0.2, "metric_version": 1 }
                }
            }
        }))
        .expect("ratchet json"),
    );
    write_file(
        dir.path(),
        ".codeint/baseline.json",
        &serde_json::to_string_pretty(&json!({
            "schema_version": 2,
            "source_sets": {
                "production": {
                    "erosion": {
                        "metric_version": 1,
                        "findings": [
                            { "id": "f1", "content": "0000000000000001", "line": 1 }
                        ]
                    }
                }
            }
        }))
        .expect("baseline json"),
    );
    git(dir.path(), &["add", "-A"]);
    git(dir.path(), &["commit", "-m", "add state files"]);

    let passing =
        state_check(dir.path(), "HEAD", &StateCheckOptions::default()).expect("state check passes");
    assert!(passing.passed);
    assert!(passing.failures.is_empty());
    assert!(passing.rendered.is_none());
    assert!(passing.report.passed);
    assert!(passing.report.violations.is_empty());

    write_file(
        dir.path(),
        ".codeint/ratchet.json",
        &serde_json::to_string_pretty(&json!({
            "schema_version": 1,
            "source_sets": {
                "production": {
                    "erosion": { "ceiling": 0.35, "metric_version": 1 }
                }
            }
        }))
        .expect("raised ratchet json"),
    );
    write_file(
        dir.path(),
        ".codeint/baseline.json",
        &serde_json::to_string_pretty(&json!({
            "schema_version": 2,
            "source_sets": {
                "production": {
                    "erosion": {
                        "metric_version": 1,
                        "findings": [
                            { "id": "f1", "content": "0000000000000001", "line": 1 },
                            { "id": "f2", "content": "0000000000000002", "line": 2 }
                        ]
                    }
                }
            }
        }))
        .expect("expanded baseline json"),
    );

    let failing = state_check(dir.path(), "HEAD", &StateCheckOptions::default())
        .expect("state check returns violation outcome");
    assert!(!failing.passed);
    assert!(!failing.failures.is_empty());
    assert!(failing.rendered.is_none());
    assert!(!failing.report.passed);
    assert!(
        failing
            .report
            .violations
            .iter()
            .any(|violation| matches!(violation, StateCheckViolation::RatchetCeilingRaised { .. }))
    );
    assert!(
        failing.report.violations.iter().any(|violation| matches!(
            violation,
            StateCheckViolation::BaselineFindingsAdded { .. }
        ))
    );

    git(dir.path(), &["add", "-A"]);
    git(dir.path(), &["commit", "-m", "commit state violation"]);
    let head_checked = state_check(
        dir.path(),
        "HEAD~1",
        &StateCheckOptions {
            head_ref: Some("HEAD".to_owned()),
            rename_threshold: 0,
            ..StateCheckOptions::default()
        },
    )
    .expect("state check with head_ref and rename_threshold");
    assert!(!head_checked.passed);

    let missing_ref = state_check(
        dir.path(),
        "refs/heads/does-not-exist",
        &StateCheckOptions::default(),
    )
    .err()
    .expect("rejects unknown ref");
    assert!(!missing_ref.message().is_empty());
    assert!(!missing_ref.remedy().is_empty());

    let invalid_threshold = state_check(
        dir.path(),
        "HEAD",
        &StateCheckOptions {
            head_ref: None,
            rename_threshold: 101,
            ..StateCheckOptions::default()
        },
    )
    .err()
    .expect("rejects rename_threshold > 100");
    assert!(!invalid_threshold.message().is_empty());
    assert!(!invalid_threshold.remedy().is_empty());
}
