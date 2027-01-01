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
    let parsed = parse_json_stdout(&output);
    assert_eq!(parsed["passed"], expected_exit == 0);
    parsed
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

    let current_erosion = codeint_model::Metric::Erosion.version();
    write_file(
        dir.path(),
        ".codeint/ratchet.json",
        &sample_ratchet(0.45, current_erosion, true),
    );
    write_file(
        dir.path(),
        ".codeint/baseline.json",
        &sample_v2_baseline(
            current_erosion,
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
            ..StateCheckOptions::default()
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
            ..StateCheckOptions::default()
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

fn run_state_check_ref_json(
    dir: &Path,
    base_ref: &str,
    head_ref: Option<&str>,
    expected_exit: i32,
) -> Value {
    let mut args = vec!["state", "check", base_ref];
    if let Some(head) = head_ref {
        args.push("--head");
        args.push(head);
    }
    args.extend(["--format", "json"]);
    let output = run_codeint(dir, &args);
    assert_eq!(
        output.status.code(),
        Some(expected_exit),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let parsed = parse_json_stdout(&output);
    assert_eq!(parsed["passed"], expected_exit == 0);
    parsed
}

fn setup_ratchet_repo(
    config: Option<(&str, &str)>,
    ratchet: Option<(&str, f64)>,
    commit_message: &str,
) -> TempDir {
    let dir = init_repo();
    write_file(dir.path(), "src/app.ts", "export const ok = 1;\n");
    if let Some((path, content)) = config {
        write_file(dir.path(), path, content);
    }
    if let Some((path, ceiling)) = ratchet {
        write_file(dir.path(), path, &sample_ratchet(ceiling, 1, false));
    }
    commit_all(dir.path(), commit_message);
    dir
}

fn update_ratchet_files(
    dir: &Path,
    remove: &[&str],
    config: Option<(&str, &str)>,
    ratchet: Option<(&str, f64)>,
) {
    for path in remove {
        fs::remove_file(dir.join(path)).expect("remove file");
    }
    if let Some((path, content)) = config {
        write_file(dir, path, content);
    }
    if let Some((path, ceiling)) = ratchet {
        write_file(dir, path, &sample_ratchet(ceiling, 1, false));
    }
}

#[test]
fn state_check_compares_ratchet_across_configured_path_changes_in_working_tree_and_committed_head()
{
    let dir = setup_ratchet_repo(
        None,
        Some((".codeint/ratchet.json", 0.0)),
        "base ratchet at default path",
    );
    git(dir.path(), &["checkout", "-b", "weakened"]);
    update_ratchet_files(
        dir.path(),
        &[".codeint/ratchet.json"],
        Some((
            "codeint.json",
            r#"{ "ratchet": { "path": "custom/ratchet.json" } }"#,
        )),
        Some(("custom/ratchet.json", 1.0)),
    );

    let wt_weakened = run_state_check_ref_json(dir.path(), "main", None, 1);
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
    let head_weakened = run_state_check_ref_json(dir.path(), "main", Some("weakened"), 1);
    assert_eq!(head_weakened["passed"], false);
    assert_eq!(head_weakened["ratchet_path"], "custom/ratchet.json");
    assert_eq!(
        head_weakened["violations"][0]["kind"],
        "ratchet_ceiling_raised"
    );

    git(dir.path(), &["checkout", "weakened"]);
    update_ratchet_files(dir.path(), &["custom/ratchet.json"], None, None);
    let redirected_missing = run_state_check_ref_json(dir.path(), "main", None, 1);
    assert_eq!(
        redirected_missing["violations"][0]["kind"],
        "ratchet_file_deleted"
    );

    let tighten_repo = setup_ratchet_repo(
        Some(("codeint.yaml", "ratchet:\n  path: a/ratchet.json\n")),
        Some(("a/ratchet.json", 1.0)),
        "base yaml custom ratchet ceiling 1",
    );
    git(tighten_repo.path(), &["checkout", "-b", "tightened"]);
    update_ratchet_files(
        tighten_repo.path(),
        &["codeint.yaml", "a/ratchet.json"],
        Some((
            ".codeint/config.toml",
            "[ratchet]\npath = \"b/ratchet.json\"\n",
        )),
        Some(("b/ratchet.json", 0.0)),
    );

    let wt_tightened = run_state_check_ref_json(tighten_repo.path(), "main", None, 0);
    assert_eq!(wt_tightened["passed"], true);
    assert_eq!(wt_tightened["ratchet_path"], "b/ratchet.json");
    assert_eq!(wt_tightened["violations"], json!([]));

    commit_all(tighten_repo.path(), "move to toml path and tighten");
    let head_tightened =
        run_state_check_ref_json(tighten_repo.path(), "main", Some("tightened"), 0);
    assert_eq!(head_tightened["passed"], true);
    assert_eq!(head_tightened["ratchet_path"], "b/ratchet.json");

    update_ratchet_files(
        tighten_repo.path(),
        &[".codeint/config.toml", "b/ratchet.json"],
        None,
        Some((".codeint/ratchet.json", 1.0)),
    );
    let reverted = run_state_check_ref_json(tighten_repo.path(), "tightened", None, 1);
    assert_eq!(reverted["ratchet_path"], ".codeint/ratchet.json");
    assert_eq!(reverted["violations"][0]["kind"], "ratchet_ceiling_raised");

    let adoption_repo = setup_ratchet_repo(None, None, "base without ratchet or config");
    git(adoption_repo.path(), &["checkout", "-b", "adopt-custom"]);
    update_ratchet_files(
        adoption_repo.path(),
        &[],
        Some((
            "codeint.json",
            r#"{ "ratchet": { "path": "custom/ratchet.json" } }"#,
        )),
        Some(("custom/ratchet.json", 0.5)),
    );
    let adopted = run_state_check_ref_json(adoption_repo.path(), "main", None, 0);
    assert_eq!(adopted["passed"], true);
    assert_eq!(adopted["ratchet_path"], "custom/ratchet.json");

    let redirect_repo = setup_ratchet_repo(
        None,
        Some((".codeint/ratchet.json", 0.0)),
        "base default ratchet",
    );
    git(redirect_repo.path(), &["checkout", "-b", "redirect"]);
    update_ratchet_files(
        redirect_repo.path(),
        &[],
        Some((
            "codeint.json",
            r#"{ "ratchet": { "path": "missing/ratchet.json" } }"#,
        )),
        None,
    );
    let redirected = run_state_check_ref_json(redirect_repo.path(), "main", None, 1);
    assert_eq!(redirected["ratchet_path"], "missing/ratchet.json");
    assert_eq!(redirected["violations"][0]["kind"], "ratchet_file_deleted");
    assert_eq!(redirected["violations"][0]["path"], ".codeint/ratchet.json");

    let broken_base_repo =
        setup_ratchet_repo(Some(("codeint.json", "{ invalid")), None, "broken base");
    git(broken_base_repo.path(), &["checkout", "-b", "fixed-head"]);
    update_ratchet_files(
        broken_base_repo.path(),
        &[],
        Some((
            "codeint.json",
            r#"{ "ratchet": { "path": "custom/ratchet.json" } }"#,
        )),
        Some(("custom/ratchet.json", 1.0)),
    );
    let broken_base = run_codeint(broken_base_repo.path(), &["state", "check", "main"]);
    assert_eq!(broken_base.status.code(), Some(2));
}

#[cfg(unix)]
fn create_repo_symlinks(dir: &Path, links: &[(&str, &str)]) {
    for &(target, link_path) in links {
        let dest = dir.join(link_path);
        if let Some(parent) = dest.parent()
            && !parent.exists()
        {
            fs::create_dir_all(parent).expect("mkdir");
        }
        std::os::unix::fs::symlink(target, dest).expect("create symlink");
    }
}

#[cfg(unix)]
fn assert_exit_2_with_stderr(output: &Output, expected_stderr: Option<&str>) {
    assert_eq!(output.status.code(), Some(2));
    if let Some(needle) = expected_stderr {
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(needle), "expected {needle:?} in {stderr}");
    }
}

#[cfg(unix)]
fn assert_invalid_base_symlink(
    links: &[(&str, &str)],
    remove_path: &str,
    expected_stderr: Option<&str>,
) {
    let repo = init_repo();
    write_file(repo.path(), "src/app.ts", "export const ok = 1;\n");
    create_repo_symlinks(repo.path(), links);
    commit_all(repo.path(), "base with invalid symlink");
    git(repo.path(), &["checkout", "-b", "replace-invalid"]);
    update_ratchet_files(
        repo.path(),
        &[remove_path],
        None,
        Some((".codeint/ratchet.json", 1.0)),
    );
    let output = run_codeint(repo.path(), &["state", "check", "main"]);
    assert_exit_2_with_stderr(&output, expected_stderr);
}

#[cfg(unix)]
fn assert_invalid_head_symlink(links: &[(&str, &str)], expected_stderr: Option<&str>) {
    let repo = setup_ratchet_repo(
        None,
        Some((".codeint/ratchet.json", 0.0)),
        "valid base ratchet",
    );
    git(repo.path(), &["checkout", "-b", "bad-head"]);
    fs::remove_dir_all(repo.path().join(".codeint")).expect("clear .codeint");
    create_repo_symlinks(repo.path(), links);
    let wt_out = run_codeint(repo.path(), &["state", "check", "main"]);
    assert_exit_2_with_stderr(&wt_out, expected_stderr);
    commit_all(repo.path(), "commit invalid head symlink");
    let head_out = run_codeint(
        repo.path(),
        &["state", "check", "main", "--head", "bad-head"],
    );
    assert_exit_2_with_stderr(&head_out, expected_stderr);
}

#[cfg(unix)]
#[test]
fn state_check_reads_file_and_directory_symlinked_state_consistently_with_containment() {
    let file_repo = init_repo();
    write_file(file_repo.path(), "src/app.ts", "export const ok = 1;\n");
    write_file(
        file_repo.path(),
        ".codeint/real.json",
        &sample_ratchet(0.0, 1, false),
    );
    let one_finding = json!([{"id": "f1", "content": "0000000000000001", "line": 1}]);
    let two_findings = json!([
        {"id": "f1", "content": "0000000000000001", "line": 1},
        {"id": "f2", "content": "0000000000000002", "line": 2}
    ]);
    write_file(
        file_repo.path(),
        ".codeint/real-baseline.json",
        &sample_v2_baseline(1, one_finding),
    );
    create_repo_symlinks(
        file_repo.path(),
        &[
            ("real.json", ".codeint/ratchet.json"),
            ("real-baseline.json", ".codeint/baseline.json"),
        ],
    );
    commit_all(file_repo.path(), "base with symlinked state files");
    git(file_repo.path(), &["checkout", "-b", "weakened"]);

    write_file(
        file_repo.path(),
        ".codeint/real.json",
        &sample_ratchet(1.0, 1, false),
    );
    write_file(
        file_repo.path(),
        ".codeint/real-baseline.json",
        &sample_v2_baseline(1, two_findings),
    );
    let wt_file = run_state_check_ref_json(file_repo.path(), "main", None, 1);
    assert_eq!(wt_file["violations"][0]["kind"], "ratchet_ceiling_raised");
    assert_eq!(wt_file["violations"][1]["kind"], "baseline_findings_added");

    commit_all(file_repo.path(), "commit weakened symlink target");
    let head_file = run_state_check_ref_json(file_repo.path(), "main", Some("weakened"), 1);
    assert_eq!(head_file["violations"][0]["kind"], "ratchet_ceiling_raised");
    assert_eq!(
        head_file["violations"][1]["kind"],
        "baseline_findings_added"
    );

    let dir_repo = init_repo();
    write_file(dir_repo.path(), "src/app.ts", "export const ok = 1;\n");
    write_file(
        dir_repo.path(),
        "shared/real.json",
        &sample_ratchet(1.0, 1, false),
    );
    create_repo_symlinks(
        dir_repo.path(),
        &[
            ("../shared/real.json", "state_dir/ratchet.json"),
            ("state_dir", ".codeint"),
        ],
    );
    commit_all(dir_repo.path(), "base dir symlink ceiling 1");
    git(dir_repo.path(), &["checkout", "-b", "tighten"]);

    write_file(
        dir_repo.path(),
        "shared/real.json",
        &sample_ratchet(0.0, 1, false),
    );
    assert_eq!(
        run_state_check_ref_json(dir_repo.path(), "main", None, 0)["passed"],
        true
    );
    commit_all(dir_repo.path(), "tighten dir symlink to 0");
    assert_eq!(
        run_state_check_ref_json(dir_repo.path(), "main", Some("tighten"), 0)["passed"],
        true
    );

    git(dir_repo.path(), &["checkout", "-b", "raise-from-zero"]);
    write_file(
        dir_repo.path(),
        "shared/real.json",
        &sample_ratchet(1.0, 1, false),
    );
    assert_eq!(
        run_state_check_ref_json(dir_repo.path(), "tighten", None, 1)["violations"][0]["kind"],
        "ratchet_ceiling_raised"
    );
    commit_all(dir_repo.path(), "raise dir symlink 0->1");
    assert_eq!(
        run_state_check_ref_json(dir_repo.path(), "tighten", Some("raise-from-zero"), 1)["violations"]
            [0]["kind"],
        "ratchet_ceiling_raised"
    );

    let adopt_repo = init_repo();
    write_file(adopt_repo.path(), "src/app.ts", "export const ok = 1;\n");
    write_file(adopt_repo.path(), "state_dir/keep.txt", "keep\n");
    create_repo_symlinks(adopt_repo.path(), &[("state_dir", ".codeint")]);
    commit_all(adopt_repo.path(), "base dir symlink without ratchet");
    git(adopt_repo.path(), &["checkout", "-b", "adopt"]);
    write_file(
        adopt_repo.path(),
        "state_dir/ratchet.json",
        &sample_ratchet(0.5, 1, false),
    );
    assert_eq!(
        run_state_check_ref_json(adopt_repo.path(), "main", None, 0)["passed"],
        true
    );

    let cfg_repo = init_repo();
    write_file(cfg_repo.path(), "src/app.ts", "export const ok = 1;\n");
    write_file(
        cfg_repo.path(),
        "cfg/real.json",
        r#"{ "ratchet": { "path": "custom/ratchet.json" } }"#,
    );
    create_repo_symlinks(cfg_repo.path(), &[("cfg/real.json", "codeint.json")]);
    write_file(
        cfg_repo.path(),
        "custom/ratchet.json",
        &sample_ratchet(0.0, 1, false),
    );
    commit_all(cfg_repo.path(), "base symlinked config");
    git(cfg_repo.path(), &["checkout", "-b", "raise-cfg"]);
    write_file(
        cfg_repo.path(),
        "custom/ratchet.json",
        &sample_ratchet(1.0, 1, false),
    );
    assert_eq!(
        run_state_check_ref_json(cfg_repo.path(), "main", None, 1)["violations"][0]["kind"],
        "ratchet_ceiling_raised"
    );
    commit_all(cfg_repo.path(), "raise with symlinked config");
    assert_eq!(
        run_state_check_ref_json(cfg_repo.path(), "main", Some("raise-cfg"), 1)["violations"][0]["kind"],
        "ratchet_ceiling_raised"
    );

    assert_invalid_base_symlink(
        &[("../../outside.json", ".codeint/ratchet.json")],
        ".codeint/ratchet.json",
        Some("outside the Git repository"),
    );
    assert_invalid_base_symlink(
        &[("missing.json", ".codeint/ratchet.json")],
        ".codeint/ratchet.json",
        Some("broken symlink"),
    );
    assert_invalid_base_symlink(
        &[
            ("b.json", ".codeint/ratchet.json"),
            ("ratchet.json", ".codeint/b.json"),
        ],
        ".codeint/ratchet.json",
        Some("broken symlink"),
    );
    assert_invalid_base_symlink(
        &[("missing_dir", ".codeint")],
        ".codeint",
        Some("broken symlink"),
    );
    assert_invalid_base_symlink(
        &[("../outside_dir", ".codeint")],
        ".codeint",
        Some("outside the Git repository"),
    );
    assert_invalid_base_symlink(
        &[("src/app.ts", ".codeint")],
        ".codeint",
        Some("broken symlink"),
    );
    assert_invalid_head_symlink(
        &[("../../outside.json", ".codeint/ratchet.json")],
        Some("outside the Git repository"),
    );
    assert_invalid_head_symlink(
        &[("../outside.json", "codeint.json")],
        Some("outside the Git repository"),
    );
    assert_invalid_head_symlink(&[("src/app.ts", ".codeint")], Some("broken symlink"));
    assert_invalid_head_symlink(&[("missing_dir", ".codeint")], Some("broken symlink"));
}

#[test]
fn state_check_accepts_first_time_adoption_of_newly_enabled_metric() {
    let repo = init_repo();
    write_file(
        repo.path(),
        "src/long.ts",
        "export function longFn(x: number): number {\n\
         const a = x + 1;\n\
         const b = a + 1;\n\
         const c = b + 1;\n\
         const d = c + 1;\n\
         const e = d + 1;\n\
         const f = e + 1;\n\
         return f;\n\
         }\n",
    );
    write_file(repo.path(), "codeint.json", "{}\n");
    assert_eq!(
        run_codeint(repo.path(), &["ratchet", "update"])
            .status
            .code(),
        Some(0)
    );
    assert_eq!(
        run_codeint(repo.path(), &["baseline", "update"])
            .status
            .code(),
        Some(0)
    );
    commit_all(repo.path(), "base without function_size");

    git(repo.path(), &["checkout", "-b", "adopt-function-size"]);
    write_file(
        repo.path(),
        "codeint.json",
        r#"{ "function_size": { "max_source_lines": 5 } }"#,
    );
    assert_eq!(
        run_codeint(repo.path(), &["ratchet", "update"])
            .status
            .code(),
        Some(0)
    );
    assert_eq!(
        run_codeint(repo.path(), &["baseline", "update"])
            .status
            .code(),
        Some(0)
    );

    let adopted = run_state_check_json(repo.path(), 0);
    assert_eq!(adopted["passed"], true);
    assert_eq!(
        run_codeint(repo.path(), &["guard", "main"]).status.code(),
        Some(0)
    );

    let ratchet_path = repo.path().join(".codeint/ratchet.json");
    let mut ratchet: Value =
        serde_json::from_str(&fs::read_to_string(&ratchet_path).expect("read ratchet"))
            .expect("parse ratchet");
    ratchet["source_sets"]["production"]
        .as_object_mut()
        .expect("production ratchet map")
        .remove("function_size");
    fs::write(
        &ratchet_path,
        serde_json::to_string_pretty(&ratchet).expect("serialize ratchet"),
    )
    .expect("write ratchet");

    let unratcheted = run_state_check_json(repo.path(), 1);
    assert_eq!(
        unratcheted["violations"][0]["kind"],
        "baseline_findings_added"
    );
    assert_eq!(unratcheted["violations"][0]["metric"], "function_size");
}

fn update_production_metric_state(
    repo: &std::path::Path,
    metric: &str,
    command: &[&str],
    state_path: &str,
) -> Value {
    let output = run_codeint(repo, command);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{command:?} failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let parsed: Value =
        serde_json::from_str(&fs::read_to_string(repo.join(state_path)).expect("read state file"))
            .expect("parse state file");
    parsed["source_sets"]["production"][metric].clone()
}

#[test]
fn duplication_v3_to_v4_upgrade_accepts_periodic_interior_clones_in_baseline_ratchet_and_state_check()
 {
    let mut source =
        String::from("export function compute(seed: number): number {\n  let total = seed + 1;\n");
    for step in 0..15 {
        source.push_str(&format!("  total = total + {step};\n"));
    }
    source.push_str("  return (total * 2) / 3;\n}\n");

    let repo = crate::common::init_git_repo(&[
        ("src/alpha.ts", source.as_str()),
        ("src/beta.ts", source.as_str()),
        (
            ".codeint/baseline.json",
            &serde_json::to_string_pretty(&json!({
                "schema_version": 2,
                "source_sets": {
                    "production": {
                        "duplication": {
                            "metric_version": 3,
                            "findings": []
                        }
                    }
                }
            }))
            .expect("serialize v3 duplication baseline"),
        ),
        (
            ".codeint/ratchet.json",
            &serde_json::to_string_pretty(&json!({
                "schema_version": 1,
                "source_sets": {
                    "production": {
                        "duplication": {
                            "ceiling": 0.0,
                            "metric_version": 3
                        }
                    }
                }
            }))
            .expect("serialize v3 duplication ratchet"),
        ),
    ]);
    git(repo.path(), &["checkout", "-b", "upgrade-duplication"]);

    let dup_baseline = update_production_metric_state(
        repo.path(),
        "duplication",
        &["baseline", "update"],
        ".codeint/baseline.json",
    );
    assert_eq!(dup_baseline["metric_version"], 4);
    assert!(
        !dup_baseline["findings"]
            .as_array()
            .expect("duplication findings array")
            .is_empty(),
        "upgraded baseline must absorb periodic-interior duplication findings"
    );

    let dup_ratchet = update_production_metric_state(
        repo.path(),
        "duplication",
        &["ratchet", "update"],
        ".codeint/ratchet.json",
    );
    assert_eq!(dup_ratchet["metric_version"], 4);
    assert!(
        dup_ratchet["ceiling"].as_f64().unwrap_or(0.0) > 0.0,
        "upgraded ratchet ceiling must reflect periodic-interior duplication"
    );

    let check = run_codeint(repo.path(), &["check"]);
    assert_eq!(
        check.status.code(),
        Some(0),
        "codeint check failed:\n{}",
        String::from_utf8_lossy(&check.stderr)
    );

    let state = run_state_check_json(repo.path(), 0);
    assert_eq!(state["passed"], true);
}

struct StaleMetricState<'a> {
    metric: &'a str,
    stale_version: u32,
    stale_findings: Value,
    stale_ceiling: f64,
}

fn assert_removed_findings_upgrade(sources: &[(&str, &str)], stale: &StaleMetricState<'_>) {
    let current_version = stale.stale_version + 1;
    let baseline = json!({
        "schema_version": 2,
        "source_sets": { "production": { stale.metric: {
            "metric_version": stale.stale_version,
            "findings": stale.stale_findings,
        }}}
    })
    .to_string();
    let ratchet = json!({
        "schema_version": 1,
        "source_sets": { "production": { stale.metric: {
            "ceiling": stale.stale_ceiling,
            "metric_version": stale.stale_version,
        }}}
    })
    .to_string();
    let mut files = sources.to_vec();
    files.push((".codeint/baseline.json", baseline.as_str()));
    files.push((".codeint/ratchet.json", ratchet.as_str()));
    let repo = crate::common::init_git_repo(&files);
    git(repo.path(), &["checkout", "-b", "upgrade"]);

    let stale_check = run_codeint(repo.path(), &["check"]);
    assert_eq!(stale_check.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&stale_check.stderr).into_owned();
    assert!(
        stderr.contains(stale.metric)
            && (stderr.contains("codeint baseline update")
                || stderr.contains("codeint ratchet update")),
        "stale state must name the update command: {stderr}"
    );

    let upgraded = update_production_metric_state(
        repo.path(),
        stale.metric,
        &["baseline", "update"],
        ".codeint/baseline.json",
    );
    assert_ne!(upgraded["findings"], stale.stale_findings);
    let ceiling = update_production_metric_state(
        repo.path(),
        stale.metric,
        &["ratchet", "update"],
        ".codeint/ratchet.json",
    );
    assert_eq!(ceiling["metric_version"], current_version);
    assert_eq!(ceiling["ceiling"], 0.0);

    let check = run_codeint(repo.path(), &["check"]);
    assert_eq!(
        check.status.code(),
        Some(0),
        "codeint check failed:\n{}",
        String::from_utf8_lossy(&check.stderr)
    );
    run_state_check_json(repo.path(), 0);
}

#[test]
fn export_hygiene_v1_to_v2_upgrade_drops_next_route_exports_without_weakening() {
    assert_removed_findings_upgrade(
        &[
            (
                "package.json",
                r#"{"name":"shop","private":true,"dependencies":{"next":"16.0.0","react":"19.0.0","react-dom":"19.0.0"}}"#,
            ),
            ("next.config.mjs", "export default {};\n"),
            (
                "app/a/page.tsx",
                "export const metadata = { title: 'A' };\nexport default function Page() { return null; }\n",
            ),
            (
                "app/b/page.tsx",
                "export const metadata = { title: 'B' };\nexport default function Page() { return null; }\n",
            ),
        ],
        &StaleMetricState {
            metric: "export_hygiene",
            stale_version: 1,
            stale_findings: json!([
                {"id":"0994a9e180599870","content":"a80cbe60f45daefc","body":"8f891ff3ab4a1089","paths":["6d7413c7193e347c"]},
                {"id":"a495009ef533cdd4","content":"fd0687cf69ffd3a3","body":"8f891ff3ab4a1089","paths":["452a9c484773e633"]}
            ]),
            stale_ceiling: 0.5,
        },
    );
}

#[test]
fn unused_exports_v1_to_v2_upgrade_drops_signature_types_without_weakening() {
    assert_removed_findings_upgrade(
        &[
            (
                "package.json",
                r#"{"name":"demo","private":true,"main":"src/main.ts"}"#,
            ),
            (
                "src/setup.ts",
                "export interface Enrollment { id: string }\nexport function openSetup(): Enrollment { return { id: 'a' }; }\n",
            ),
            (
                "src/main.ts",
                "import { openSetup } from './setup';\nconsole.log(openSetup().id);\n",
            ),
        ],
        &StaleMetricState {
            metric: "unused_exports",
            stale_version: 1,
            stale_findings: json!([
                {"id":"8444b4624c335211","content":"c110c46667fd42f7","body":"1f37398e4979a391","paths":["a43c2e5aa4dae34b"]}
            ]),
            stale_ceiling: 0.5,
        },
    );
}

#[test]
fn state_check_rejects_forged_downgraded_and_non_current_metric_version_changes() {
    let current_erosion = codeint_model::Metric::Erosion.version();
    let base_findings = json!([{"id": "f1", "content": "0000000000000001", "line": 1}]);
    let expanded_findings = json!([
        {"id": "f1", "content": "0000000000000001", "line": 1},
        {"id": "f2", "content": "0000000000000002", "line": 2}
    ]);

    for (base_ver, head_ver, label) in [
        (current_erosion, 999, "forged future metric_version"),
        (
            current_erosion,
            current_erosion - 1,
            "downgraded metric_version",
        ),
        (1, 2, "non-current intermediate bump"),
        (
            current_erosion + 1,
            current_erosion,
            "downgrade to current version",
        ),
    ] {
        let dir = init_repo();
        write_file(dir.path(), "src/app.ts", "export const ok = 1;\n");
        write_file(
            dir.path(),
            ".codeint/ratchet.json",
            &sample_ratchet(0.15, base_ver, false),
        );
        write_file(
            dir.path(),
            ".codeint/baseline.json",
            &sample_v2_baseline(base_ver, base_findings.clone()),
        );
        commit_all(dir.path(), "base state");
        git(dir.path(), &["checkout", "-b", "feature"]);

        write_file(
            dir.path(),
            ".codeint/ratchet.json",
            &sample_ratchet(0.95, head_ver, false),
        );
        write_file(
            dir.path(),
            ".codeint/baseline.json",
            &sample_v2_baseline(head_ver, expanded_findings.clone()),
        );
        let result = run_state_check_json(dir.path(), 1);
        let kinds: Vec<&str> = result["violations"]
            .as_array()
            .expect("violations array")
            .iter()
            .map(|entry| entry["kind"].as_str().expect("violation kind"))
            .collect();
        assert_eq!(
            kinds,
            vec!["ratchet_ceiling_raised", "baseline_findings_added"],
            "expected violation for {label} ({base_ver} -> {head_ver})"
        );
    }

    let upgrade_dir = init_repo();
    write_file(upgrade_dir.path(), "src/app.ts", "export const ok = 1;\n");
    write_file(
        upgrade_dir.path(),
        ".codeint/ratchet.json",
        &sample_ratchet(0.15, current_erosion - 1, false),
    );
    write_file(
        upgrade_dir.path(),
        ".codeint/baseline.json",
        &sample_v2_baseline(current_erosion - 1, base_findings),
    );
    commit_all(upgrade_dir.path(), "base stale state");
    git(upgrade_dir.path(), &["checkout", "-b", "upgrade"]);

    write_file(
        upgrade_dir.path(),
        ".codeint/ratchet.json",
        &sample_ratchet(0.45, current_erosion, false),
    );
    write_file(
        upgrade_dir.path(),
        ".codeint/baseline.json",
        &sample_v2_baseline(current_erosion, expanded_findings),
    );
    let upgraded = run_state_check_json(upgrade_dir.path(), 0);
    assert_eq!(upgraded["passed"], true);
}

fn external_metric_ratchet(metric: &str, ceiling: f64, metric_version: u32) -> String {
    serde_json::to_string_pretty(&json!({
        "schema_version": 1,
        "source_sets": {
            "production": {
                metric: { "ceiling": ceiling, "metric_version": metric_version }
            }
        }
    }))
    .expect("serialize external metric ratchet")
}

fn external_metric_baseline(metric: &str, metric_version: u32, findings: Value) -> String {
    serde_json::to_string_pretty(&json!({
        "schema_version": 2,
        "source_sets": {
            "production": {
                metric: {
                    "metric_version": metric_version,
                    "findings": findings
                }
            }
        }
    }))
    .expect("serialize external metric baseline")
}

#[test]
fn state_check_accepts_external_metric_plugin_version_upgrade_and_rejects_forged_version() {
    let dir = init_repo();
    let wasm_path = crate::wasm_fixtures::wasm_fixture_path("v2_metric_plugin.wasm");
    let wasm_bytes = fs::read(&wasm_path).expect("read v2_metric_plugin.wasm");
    let sha256_hex = codeint_plugin_host::sha256_hex(&codeint_plugin_host::sha256(&wasm_bytes));
    let dest = dir.path().join("plugins/v2_metric.wasm");
    fs::create_dir_all(dest.parent().expect("plugins dir")).expect("mkdir plugins");
    fs::write(&dest, &wasm_bytes).expect("copy v2_metric_plugin.wasm");

    let config = json!({
        "plugins": [{
            "name": "v2-metric",
            "kind": "metric",
            "path": "plugins/v2_metric.wasm",
            "sha256": sha256_hex
        }]
    })
    .to_string();
    let base_findings = json!([{"id": "ext-1", "content": "0000000000000001", "line": 1}]);
    let upgraded_findings = json!([
        {"id": "ext-1", "content": "0000000000000001", "line": 1},
        {"id": "ext-2", "content": "0000000000000002", "line": 2}
    ]);
    write_file(dir.path(), "src/app.ts", "export const ok = 1;\n");
    write_file(dir.path(), "codeint.json", &config);
    write_file(
        dir.path(),
        ".codeint/ratchet.json",
        &external_metric_ratchet("v2_metric", 0.1, 1),
    );
    write_file(
        dir.path(),
        ".codeint/baseline.json",
        &external_metric_baseline("v2_metric", 1, base_findings),
    );
    commit_all(dir.path(), "base with external metric v1 state");
    git(dir.path(), &["checkout", "-b", "upgrade-external"]);

    write_file(
        dir.path(),
        ".codeint/ratchet.json",
        &external_metric_ratchet("v2_metric", 0.4, 2),
    );
    write_file(
        dir.path(),
        ".codeint/baseline.json",
        &external_metric_baseline("v2_metric", 2, upgraded_findings.clone()),
    );
    let upgraded = run_state_check_json(dir.path(), 0);
    assert_eq!(upgraded["passed"], true);

    let diff = run_codeint(dir.path(), &["diff", "main", "--format", "json"]);
    assert_eq!(
        diff.status.code(),
        Some(0),
        "diff should agree on external metric upgrade:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&diff.stdout),
        String::from_utf8_lossy(&diff.stderr)
    );

    write_file(
        dir.path(),
        ".codeint/ratchet.json",
        &external_metric_ratchet("v2_metric", 0.9, 3),
    );
    write_file(
        dir.path(),
        ".codeint/baseline.json",
        &external_metric_baseline("v2_metric", 3, upgraded_findings),
    );
    let forged = run_state_check_json(dir.path(), 1);
    let kinds: Vec<&str> = forged["violations"]
        .as_array()
        .expect("violations array")
        .iter()
        .map(|entry| entry["kind"].as_str().expect("violation kind"))
        .collect();
    assert_eq!(
        kinds,
        vec!["ratchet_ceiling_raised", "baseline_findings_added"]
    );
}
