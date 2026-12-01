use crate::common as git_helpers;

use std::fs;
use std::path::Path;
use std::process::Output;

use self::git_helpers::{commit_all, run_git as git, write_repo_file as write_file};
use codeint::{StateCheckFormat, StateCheckOptions, state_check};
use codeint_report::{ReportSchemaKind, validate_report_json};
use serde_json::{Value, json};
use tempfile::TempDir;

fn init_repo() -> TempDir {
    let dir = TempDir::new().expect("tempdir");
    git_helpers::init_main(dir.path());
    dir
}

fn run_state_check_json(dir: &Path, expected_exit: i32) -> Value {
    let output = run_codeint(dir, &["state", "check", "main", "--format", "json"]);
    assert_eq!(output.status.code(), Some(expected_exit));
    parse_json_stdout(&output)
}

fn run_codeint(dir: &Path, args: &[&str]) -> Output {
    crate::common::codeint_command()
        .args(args)
        .current_dir(dir)
        .output()
        .expect("run codeint")
}

fn parse_json_stdout(output: &Output) -> Value {
    let stdout = String::from_utf8(output.stdout.clone()).expect("utf8 stdout");
    let value: Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|err| panic!("invalid JSON stdout: {err}\n{stdout}"));
    validate_report_json(ReportSchemaKind::StateCheck, &value)
        .unwrap_or_else(|err| panic!("schema violation: {err}\n{value:#}"));
    value
}

fn sample_ratchet(erosion_ceiling: f64, erosion_version: u32, include_duplication: bool) -> String {
    let mut prod = serde_json::Map::new();
    prod.insert(
        "erosion".to_owned(),
        json!({"ceiling": erosion_ceiling, "metric_version": erosion_version}),
    );
    if include_duplication {
        prod.insert(
            "duplication".to_owned(),
            json!({"ceiling": 0.1, "metric_version": 2}),
        );
    }
    serde_json::to_string_pretty(&json!({
        "schema_version": 1,
        "source_sets": { "production": prod },
    }))
    .expect("serialize ratchet")
}

fn sample_v2_baseline(metric_version: u32, findings: Value) -> String {
    serde_json::to_string_pretty(&json!({
        "schema_version": 2,
        "source_sets": {
            "production": {
                "erosion": {
                    "metric_version": metric_version,
                    "findings": findings
                }
            }
        }
    }))
    .expect("serialize baseline")
}

#[test]
fn state_check_passes_for_adoption_tightening_baseline_removal_and_version_upgrades() {
    let dir = init_repo();
    write_file(dir.path(), "src/app.ts", "export const ok = 1;\n");
    commit_all(dir.path(), "base without state");

    write_file(
        dir.path(),
        ".codeint/ratchet.json",
        &sample_ratchet(0.2, 1, true),
    );
    write_file(
        dir.path(),
        ".codeint/baseline.json",
        &sample_v2_baseline(
            1,
            json!([
                {"id": "f1", "content": "0000000000000001", "line": 1},
                {"id": "f2", "content": "0000000000000002", "line": 2}
            ]),
        ),
    );
    let adoption_json = run_state_check_json(dir.path(), 0);
    assert_eq!(adoption_json["passed"], true);
    assert_eq!(adoption_json["violations"], json!([]));
    assert_eq!(adoption_json["head"]["kind"], "working_tree");

    commit_all(dir.path(), "adopt state");
    git(dir.path(), &["checkout", "-b", "feature"]);

    write_file(
        dir.path(),
        ".codeint/ratchet.json",
        &sample_ratchet(0.15, 1, true),
    );
    write_file(
        dir.path(),
        ".codeint/baseline.json",
        &sample_v2_baseline(
            1,
            json!([{"id": "f1", "content": "0000000000000001", "line": 1}]),
        ),
    );
    let tightened = run_codeint(dir.path(), &["state", "check", "main"]);
    assert_eq!(tightened.status.code(), Some(0));
    let decoded: Value =
        toon_format::decode_default(&String::from_utf8(tightened.stdout).expect("utf8 toon"))
            .expect("decode toon");
    validate_report_json(ReportSchemaKind::StateCheck, &decoded).expect("toon schema");
    assert_eq!(decoded["passed"], true);

    fs::remove_file(dir.path().join(".codeint/baseline.json")).expect("remove baseline");
    let removed_baseline = run_codeint(dir.path(), &["state", "check", "main", "--format", "text"]);
    assert_eq!(removed_baseline.status.code(), Some(0));
    let text = String::from_utf8(removed_baseline.stdout).expect("utf8 text");
    assert!(text.contains("state check: PASS"));

    write_file(
        dir.path(),
        ".codeint/ratchet.json",
        &sample_ratchet(0.45, 2, true),
    );
    write_file(
        dir.path(),
        ".codeint/baseline.json",
        &sample_v2_baseline(
            2,
            json!([
                {"id": "new-1", "content": "0000000000000099", "line": 5},
                {"id": "new-2", "content": "0000000000000098", "line": 6},
                {"id": "new-3", "content": "0000000000000097", "line": 7}
            ]),
        ),
    );
    let upgraded_json = run_state_check_json(dir.path(), 0);
    assert_eq!(upgraded_json["passed"], true);
}

#[test]
fn state_check_fails_on_ratchet_weakening_and_baseline_additions() {
    let dir = init_repo();
    write_file(
        dir.path(),
        ".codeint/ratchet.json",
        &sample_ratchet(0.15, 1, true),
    );
    write_file(
        dir.path(),
        ".codeint/baseline.json",
        &sample_v2_baseline(
            1,
            json!([{"id": "f1", "content": "0000000000000001", "line": 1}]),
        ),
    );
    commit_all(dir.path(), "base");
    git(dir.path(), &["checkout", "-b", "feature"]);

    write_file(
        dir.path(),
        ".codeint/ratchet.json",
        &sample_ratchet(0.25, 1, false),
    );
    write_file(
        dir.path(),
        ".codeint/baseline.json",
        &sample_v2_baseline(
            1,
            json!([{"id": "f-swapped", "content": "0000000000000002", "line": 1}]),
        ),
    );
    let weakened_json = run_state_check_json(dir.path(), 1);
    assert_eq!(weakened_json["passed"], false);
    let kinds: Vec<&str> = weakened_json["violations"]
        .as_array()
        .expect("violations array")
        .iter()
        .map(|entry| entry["kind"].as_str().expect("violation kind"))
        .collect();
    assert_eq!(
        kinds,
        vec![
            "ratchet_entry_removed",
            "ratchet_ceiling_raised",
            "baseline_findings_added",
        ]
    );
    assert_eq!(
        weakened_json["violations"][2]["added_ids"],
        json!(["f-swapped"])
    );

    fs::remove_file(dir.path().join(".codeint/ratchet.json")).expect("delete ratchet");
    let deleted = run_codeint(dir.path(), &["state", "check", "main", "--format", "json"]);
    assert_eq!(deleted.status.code(), Some(1));
    let deleted_json = parse_json_stdout(&deleted);
    assert_eq!(
        deleted_json["violations"][0]["kind"],
        "ratchet_file_deleted"
    );
}

#[test]
fn state_check_handles_renames_head_ref_output_file_and_unparsable_sources() {
    let dir = init_repo();
    write_file(
        dir.path(),
        "src/old.ts",
        "export function alpha(a: number) {\n  if (a > 0) {\n    return a + 1;\n  }\n  return 0;\n}\n",
    );
    write_file(
        dir.path(),
        "src/corrupt.ts",
        "export function {{{{ broken syntax !@#$\n",
    );
    write_file(
        dir.path(),
        ".codeint/ratchet.json",
        &sample_ratchet(0.2, 1, false),
    );
    write_file(
        dir.path(),
        ".codeint/baseline.json",
        &sample_v2_baseline(
            1,
            json!([
                {"id": "src/old.ts:1:alpha", "content": "0000000000001111", "line": 1}
            ]),
        ),
    );
    commit_all(dir.path(), "base");
    git(dir.path(), &["checkout", "-b", "feature"]);

    fs::remove_file(dir.path().join("src/old.ts")).expect("remove old.ts");
    write_file(
        dir.path(),
        "src/new.ts",
        "export function alpha(a: number) {\n  if (a > 0) {\n    return a + 1;\n  }\n  return 0;\n}\n",
    );
    write_file(
        dir.path(),
        ".codeint/baseline.json",
        &sample_v2_baseline(
            1,
            json!([
                {"id": "src/new.ts:1:alpha", "content": "0000000000002222", "line": 1}
            ]),
        ),
    );
    commit_all(dir.path(), "rename file and update baseline");

    let with_renames = run_codeint(
        dir.path(),
        &[
            "state",
            "check",
            "main",
            "--rename-threshold",
            "50",
            "--format",
            "json",
        ],
    );
    assert_eq!(
        with_renames.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&with_renames.stderr)
    );
    assert_eq!(parse_json_stdout(&with_renames)["passed"], true);

    let without_renames = run_codeint(
        dir.path(),
        &[
            "state",
            "check",
            "main",
            "--rename-threshold",
            "0",
            "--format",
            "json",
        ],
    );
    assert_eq!(without_renames.status.code(), Some(1));
    assert_eq!(parse_json_stdout(&without_renames)["passed"], false);

    write_file(
        dir.path(),
        ".codeint/ratchet.json",
        &sample_ratchet(0.99, 1, false),
    );
    let output_file = dir.path().join("state-report.json");
    let head_commit_check = run_codeint(
        dir.path(),
        &[
            "state",
            "check",
            "main",
            "--head",
            "feature",
            "--format",
            "json",
            "--output",
            output_file.to_str().expect("utf8 path"),
        ],
    );
    assert_eq!(head_commit_check.status.code(), Some(0));
    assert!(head_commit_check.stdout.is_empty());
    let written: Value =
        serde_json::from_str(&fs::read_to_string(&output_file).expect("read output"))
            .expect("valid json");
    validate_report_json(ReportSchemaKind::StateCheck, &written).expect("schema");
    assert_eq!(written["passed"], true);
    assert_eq!(written["head"]["kind"], "commit");
    assert_eq!(written["head"]["ref"], "feature");

    let lib_pass = state_check(
        dir.path(),
        "main",
        &StateCheckOptions {
            head_ref: Some("feature".to_owned()),
            rename_threshold: 50,
        },
    )
    .expect("library state_check pass");
    assert!(lib_pass.passed);
    assert!(lib_pass.failures.is_empty());
    assert!(
        lib_pass
            .report
            .render(StateCheckFormat::Text)
            .expect("text")
            .contains("state check: PASS")
    );

    let lib_fail = state_check(dir.path(), "main", &StateCheckOptions::default())
        .expect("library state_check fail on dirty working tree");
    assert!(!lib_fail.passed);
    assert_eq!(lib_fail.failures.len(), 1);

    let lib_invalid = state_check(
        dir.path(),
        "main",
        &StateCheckOptions {
            head_ref: None,
            rename_threshold: 101,
        },
    );
    assert!(lib_invalid.is_err());
}

#[test]
fn state_check_exits_2_on_operational_errors() {
    let non_git = TempDir::new().expect("tempdir");
    let out = run_codeint(non_git.path(), &["state", "check", "main"]);
    assert_eq!(out.status.code(), Some(2));

    let dir = init_repo();
    write_file(dir.path(), "src/app.ts", "export const ok = 1;\n");
    commit_all(dir.path(), "initial");

    let bad_ref = run_codeint(dir.path(), &["state", "check", "no-such-ref"]);
    assert_eq!(bad_ref.status.code(), Some(2));

    let bad_threshold = run_codeint(
        dir.path(),
        &["state", "check", "main", "--rename-threshold", "101"],
    );
    assert_eq!(bad_threshold.status.code(), Some(2));

    write_file(dir.path(), ".codeint/ratchet.json", "{ not valid json");
    let bad_ratchet = run_codeint(dir.path(), &["state", "check", "main"]);
    assert_eq!(bad_ratchet.status.code(), Some(2));
    fs::remove_file(dir.path().join(".codeint/ratchet.json")).expect("cleanup");

    write_file(dir.path(), "codeint.json", "{ broken");
    let bad_config = run_codeint(dir.path(), &["state", "check", "main"]);
    assert_eq!(bad_config.status.code(), Some(2));
}

fn eroded_ts_function(name: &str, branches: usize) -> String {
    let mut source = format!("export function {name}(code: number): number {{\n  let acc = 0;\n");
    for branch in 1..=branches {
        source.push_str(&format!(
            "  if (code === {branch}) {{ acc += {branch}; }}\n"
        ));
    }
    source.push_str("  return acc;\n}\n");
    source
}

#[test]
fn state_check_matches_real_baseline_anchors_across_git_mv_and_rejects_new_findings() {
    let dir = init_repo();
    write_file(
        dir.path(),
        "src/legacy.ts",
        &eroded_ts_function("legacy", 14),
    );
    commit_all(dir.path(), "add eroded legacy file");

    let initial_baseline = run_codeint(dir.path(), &["baseline", "update"]);
    assert_eq!(
        initial_baseline.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&initial_baseline.stderr)
    );
    let raw_baseline =
        fs::read_to_string(dir.path().join(".codeint/baseline.json")).expect("read baseline");
    assert!(!raw_baseline.contains("src/legacy.ts"));
    let baseline_json: Value = serde_json::from_str(&raw_baseline).expect("parse baseline");
    assert_eq!(baseline_json["schema_version"], 2);
    let erosion_findings = baseline_json["source_sets"]["production"]["erosion"]["findings"]
        .as_array()
        .expect("erosion findings array");
    assert_eq!(erosion_findings.len(), 1);
    assert!(erosion_findings[0]["body"].as_str().is_some());
    let anchor_paths = erosion_findings[0]["paths"]
        .as_array()
        .expect("anchor paths array");
    assert_eq!(anchor_paths.len(), 1);
    assert_eq!(
        anchor_paths[0].as_str().map(str::len),
        Some(16),
        "expected 16-hex hashed path"
    );

    commit_all(dir.path(), "commit real baseline");
    git(dir.path(), &["checkout", "-b", "feature"]);

    git(dir.path(), &["mv", "src/legacy.ts", "src/moved.ts"]);
    let reset_after_move = run_codeint(dir.path(), &["baseline", "update", "--reset"]);
    assert_eq!(
        reset_after_move.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&reset_after_move.stderr)
    );

    let rename_pass = run_codeint(dir.path(), &["state", "check", "main", "--format", "json"]);
    assert_eq!(
        rename_pass.status.code(),
        Some(0),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&rename_pass.stdout),
        String::from_utf8_lossy(&rename_pass.stderr)
    );
    let rename_pass_json = parse_json_stdout(&rename_pass);
    assert_eq!(rename_pass_json["passed"], true);
    assert_eq!(rename_pass_json["violations"], json!([]));

    let rename_disabled = run_codeint(
        dir.path(),
        &[
            "state",
            "check",
            "main",
            "--rename-threshold",
            "0",
            "--format",
            "json",
        ],
    );
    assert_eq!(rename_disabled.status.code(), Some(1));
    let rename_disabled_json = parse_json_stdout(&rename_disabled);
    assert_eq!(rename_disabled_json["passed"], false);

    let mut expanded = eroded_ts_function("legacy", 14);
    expanded.push('\n');
    expanded.push_str(&eroded_ts_function("extraEroded", 14));
    write_file(dir.path(), "src/moved.ts", &expanded);
    let reset_after_add = run_codeint(dir.path(), &["baseline", "update", "--reset"]);
    assert_eq!(reset_after_add.status.code(), Some(0));

    let added_fail = run_codeint(dir.path(), &["state", "check", "main", "--format", "json"]);
    assert_eq!(added_fail.status.code(), Some(1));
    let added_fail_json = parse_json_stdout(&added_fail);
    assert_eq!(added_fail_json["passed"], false);
    assert!(
        added_fail_json["violations"]
            .as_array()
            .expect("violations array")
            .iter()
            .any(|entry| entry["kind"] == "baseline_findings_added" && entry["metric"] == "erosion")
    );
}

#[test]
fn state_check_canonicalizes_non_canonical_relative_ratchet_path() {
    let dir = init_repo();
    write_file(
        dir.path(),
        "codeint.json",
        r#"{ "ratchet": { "path": ".codeint/./ratchet.json" } }"#,
    );
    write_file(
        dir.path(),
        ".codeint/ratchet.json",
        &sample_ratchet(0.2, 1, false),
    );
    write_file(dir.path(), "src/app.ts", "export const ok = 1;\n");
    commit_all(dir.path(), "base with non-canonical ratchet path");
    git(dir.path(), &["checkout", "-b", "feature"]);

    let unchanged_json = run_state_check_json(dir.path(), 0);
    assert_eq!(unchanged_json["passed"], true);
    assert_eq!(unchanged_json["violations"], json!([]));

    fs::remove_file(dir.path().join(".codeint/ratchet.json")).expect("delete ratchet");
    let deleted_json = run_state_check_json(dir.path(), 1);
    assert_eq!(deleted_json["passed"], false);
    assert_eq!(
        deleted_json["violations"][0]["kind"],
        "ratchet_file_deleted"
    );
}

#[test]
fn state_check_compares_ratchet_across_configured_path_changes_in_working_tree_and_committed_head()
{
    let dir = init_repo();
    write_file(dir.path(), "src/app.ts", "export const ok = 1;\n");
    write_file(
        dir.path(),
        ".codeint/ratchet.json",
        &sample_ratchet(0.0, 1, false),
    );
    commit_all(dir.path(), "base ratchet at default path");
    git(dir.path(), &["checkout", "-b", "weakened"]);

    fs::remove_file(dir.path().join(".codeint/ratchet.json")).expect("remove default ratchet");
    write_file(
        dir.path(),
        "codeint.json",
        r#"{ "ratchet": { "path": "custom/ratchet.json" } }"#,
    );
    write_file(
        dir.path(),
        "custom/ratchet.json",
        &sample_ratchet(1.0, 1, false),
    );

    let wt_weakened = run_state_check_json(dir.path(), 1);
    assert_eq!(wt_weakened["passed"], false);
    assert_eq!(wt_weakened["ratchet_path"], "custom/ratchet.json");
    assert_eq!(
        wt_weakened["violations"][0]["kind"],
        "ratchet_ceiling_raised"
    );
    assert_eq!(wt_weakened["violations"][0]["base_ceiling"], 0.0);
    assert_eq!(wt_weakened["violations"][0]["head_ceiling"], 1.0);

    commit_all(dir.path(), "move ratchet path and raise ceiling");
    git(dir.path(), &["checkout", "main"]);
    let head_weakened = run_codeint(
        dir.path(),
        &[
            "state", "check", "main", "--head", "weakened", "--format", "json",
        ],
    );
    assert_eq!(
        head_weakened.status.code(),
        Some(1),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&head_weakened.stdout),
        String::from_utf8_lossy(&head_weakened.stderr)
    );
    let head_weakened_json = parse_json_stdout(&head_weakened);
    assert_eq!(head_weakened_json["passed"], false);
    assert_eq!(head_weakened_json["ratchet_path"], "custom/ratchet.json");
    assert_eq!(
        head_weakened_json["violations"][0]["kind"],
        "ratchet_ceiling_raised"
    );

    git(dir.path(), &["checkout", "weakened"]);
    fs::remove_file(dir.path().join("custom/ratchet.json")).expect("remove moved ratchet");
    let redirected_missing = run_state_check_json(dir.path(), 1);
    assert_eq!(redirected_missing["passed"], false);
    assert_eq!(
        redirected_missing["violations"][0]["kind"],
        "ratchet_file_deleted"
    );

    let tighten_repo = init_repo();
    write_file(tighten_repo.path(), "src/app.ts", "export const ok = 1;\n");
    write_file(
        tighten_repo.path(),
        "codeint.yaml",
        "ratchet:\n  path: a/ratchet.json\n",
    );
    write_file(
        tighten_repo.path(),
        "a/ratchet.json",
        &sample_ratchet(1.0, 1, false),
    );
    commit_all(tighten_repo.path(), "base yaml custom ratchet ceiling 1");
    git(tighten_repo.path(), &["checkout", "-b", "tightened"]);

    fs::remove_file(tighten_repo.path().join("codeint.yaml")).expect("remove yaml config");
    fs::remove_file(tighten_repo.path().join("a/ratchet.json")).expect("remove old ratchet");
    write_file(
        tighten_repo.path(),
        ".codeint/config.toml",
        "[ratchet]\npath = \"b/ratchet.json\"\n",
    );
    write_file(
        tighten_repo.path(),
        "b/ratchet.json",
        &sample_ratchet(0.0, 1, false),
    );

    let wt_tightened = run_state_check_json(tighten_repo.path(), 0);
    assert_eq!(wt_tightened["passed"], true);
    assert_eq!(wt_tightened["ratchet_path"], "b/ratchet.json");
    assert_eq!(wt_tightened["violations"], json!([]));

    commit_all(tighten_repo.path(), "move to toml path and tighten");
    let head_tightened = run_codeint(
        tighten_repo.path(),
        &[
            "state",
            "check",
            "main",
            "--head",
            "tightened",
            "--format",
            "json",
        ],
    );
    assert_eq!(head_tightened.status.code(), Some(0));
    let head_tightened_json = parse_json_stdout(&head_tightened);
    assert_eq!(head_tightened_json["passed"], true);
    assert_eq!(head_tightened_json["ratchet_path"], "b/ratchet.json");

    fs::remove_file(tighten_repo.path().join(".codeint/config.toml")).expect("remove toml config");
    fs::remove_file(tighten_repo.path().join("b/ratchet.json")).expect("remove b ratchet");
    write_file(
        tighten_repo.path(),
        ".codeint/ratchet.json",
        &sample_ratchet(1.0, 1, false),
    );
    let reverted_and_raised = run_codeint(
        tighten_repo.path(),
        &["state", "check", "tightened", "--format", "json"],
    );
    assert_eq!(reverted_and_raised.status.code(), Some(1));
    let reverted_json = parse_json_stdout(&reverted_and_raised);
    assert_eq!(reverted_json["passed"], false);
    assert_eq!(reverted_json["ratchet_path"], ".codeint/ratchet.json");
    assert_eq!(
        reverted_json["violations"][0]["kind"],
        "ratchet_ceiling_raised"
    );

    let adoption_repo = init_repo();
    write_file(adoption_repo.path(), "src/app.ts", "export const ok = 1;\n");
    commit_all(adoption_repo.path(), "base without ratchet or config");
    git(adoption_repo.path(), &["checkout", "-b", "adopt-custom"]);
    write_file(
        adoption_repo.path(),
        "codeint.json",
        r#"{ "ratchet": { "path": "custom/ratchet.json" } }"#,
    );
    write_file(
        adoption_repo.path(),
        "custom/ratchet.json",
        &sample_ratchet(0.5, 1, false),
    );
    let adopted = run_state_check_json(adoption_repo.path(), 0);
    assert_eq!(adopted["passed"], true);
    assert_eq!(adopted["ratchet_path"], "custom/ratchet.json");

    let redirect_repo = init_repo();
    write_file(redirect_repo.path(), "src/app.ts", "export const ok = 1;\n");
    write_file(
        redirect_repo.path(),
        ".codeint/ratchet.json",
        &sample_ratchet(0.0, 1, false),
    );
    commit_all(redirect_repo.path(), "base default ratchet");
    git(redirect_repo.path(), &["checkout", "-b", "redirect"]);
    write_file(
        redirect_repo.path(),
        "codeint.json",
        r#"{ "ratchet": { "path": "missing/ratchet.json" } }"#,
    );
    let redirected = run_state_check_json(redirect_repo.path(), 1);
    assert_eq!(redirected["passed"], false);
    assert_eq!(redirected["ratchet_path"], "missing/ratchet.json");
    assert_eq!(redirected["violations"][0]["kind"], "ratchet_file_deleted");
    assert_eq!(redirected["violations"][0]["path"], ".codeint/ratchet.json");

    let broken_base_repo = init_repo();
    write_file(
        broken_base_repo.path(),
        "src/app.ts",
        "export const ok = 1;\n",
    );
    write_file(broken_base_repo.path(), "codeint.json", "{ invalid");
    commit_all(broken_base_repo.path(), "broken base config");
    git(broken_base_repo.path(), &["checkout", "-b", "fixed-head"]);
    write_file(
        broken_base_repo.path(),
        "codeint.json",
        r#"{ "ratchet": { "path": "custom/ratchet.json" } }"#,
    );
    write_file(
        broken_base_repo.path(),
        "custom/ratchet.json",
        &sample_ratchet(1.0, 1, false),
    );
    let broken_base = run_codeint(broken_base_repo.path(), &["state", "check", "main"]);
    assert_eq!(broken_base.status.code(), Some(2));
}
