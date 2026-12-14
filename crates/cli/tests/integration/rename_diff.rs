use crate::common as git_helpers;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

static NEXT_DIR_ID: AtomicU64 = AtomicU64::new(0);

struct TestRepo {
    path: PathBuf,
    cache: PathBuf,
}

impl TestRepo {
    fn new() -> TestRepo {
        let unique = NEXT_DIR_ID.fetch_add(1, Ordering::Relaxed);
        let base = std::env::temp_dir().join(format!(
            "codeint-cli-rename-diff-{}-{unique}",
            std::process::id()
        ));
        let path = base.join("repo");
        let cache = base.join("cache");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&path).expect("mkdir repo");
        fs::create_dir_all(&cache).expect("mkdir cache");
        let repo = TestRepo { path, cache };
        git_helpers::init_main(&repo.path);
        repo
    }

    fn write(&self, relative: &str, content: &str) {
        git_helpers::write_repo_file(&self.path, relative, content);
    }

    fn remove(&self, relative: &str) {
        fs::remove_file(self.path.join(relative)).expect("remove file");
    }

    fn commit(&self, message: &str) {
        git_helpers::commit_all(&self.path, message);
    }

    fn git(&self, args: &[&str]) {
        git_helpers::run_git(&self.path, args);
    }

    fn run(&self, args: &[&str], expected_code: i32) -> (String, String) {
        let output = crate::common::codeint_command()
            .args(args)
            .current_dir(&self.path)
            .env("CODEINT_CACHE_DIR", &self.cache)
            .output()
            .expect("run codeint");
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        assert_eq!(
            output.status.code(),
            Some(expected_code),
            "codeint {args:?} exited {:?}\nstdout:\n{stdout}\nstderr:\n{stderr}",
            output.status.code()
        );
        (stdout, stderr)
    }

    fn run_json(&self, args: &[&str], expected_code: i32) -> (Value, String) {
        let (stdout, stderr) = self.run(args, expected_code);
        let value = serde_json::from_str(&stdout)
            .unwrap_or_else(|err| panic!("invalid JSON ({err}):\n{stdout}"));
        (value, stderr)
    }
}

impl Drop for TestRepo {
    fn drop(&mut self) {
        if let Some(parent) = self.path.parent() {
            let _ = fs::remove_dir_all(parent);
        }
    }
}

fn eroded_ts(name: &str, branches: usize) -> String {
    let mut out = format!("export function {name}(x: number): number {{\n  let total = 0;\n");
    for i in 1..=branches {
        out.push_str(&format!("  if (x === {i}) {{ total += {i}; }}\n"));
    }
    out.push_str("  return total;\n}\n");
    out
}

fn tidy_lines(prefix: &str, count: usize) -> String {
    (1..=count)
        .map(|i| format!("export const {prefix}_{i} = {i};\n"))
        .collect()
}

fn diff_erosion(json: &Value) -> &Value {
    &json["source_sets"]["production"]["erosion"]
}

fn read_baseline(root: &Path) -> Value {
    let text = fs::read_to_string(root.join(".codeint/baseline.json")).expect("read baseline");
    serde_json::from_str(&text).expect("parse baseline")
}

#[test]
fn diff_detects_exact_and_modified_renames_for_findings_new_file_budgets_and_per_file() {
    let repo = TestRepo::new();
    repo.write(
        "codeint.json",
        r#"{
  "new_file_budgets": { "production": { "erosion": 0.0 } },
  "regression_limits": { "per_file": true }
}"#,
    );
    let legacy = format!("{}\n{}", eroded_ts("legacy", 12), tidy_lines("stable", 20));
    repo.write("src/legacy.ts", &legacy);
    repo.write("src/clean.ts", "export const ok = 1;\n");
    repo.commit("base");

    repo.remove("src/legacy.ts");
    let renamed_modified = format!(
        "{}\n{}\nexport const extraNote = 1;\n",
        eroded_ts("legacy", 12),
        tidy_lines("stable", 16)
    );
    repo.write("src/moved/renamed.ts", &renamed_modified);

    let (with_default, _) = repo.run_json(&["diff", "main", "--format", "json"], 0);
    assert_eq!(diff_erosion(&with_default)["unchanged"], 1);
    assert_eq!(
        diff_erosion(&with_default)["new"]
            .as_array()
            .expect("new")
            .len(),
        0
    );
    assert_eq!(
        diff_erosion(&with_default)["resolved"]
            .as_array()
            .expect("resolved")
            .len(),
        0
    );

    let (disabled, disabled_err) = repo.run_json(
        &[
            "diff",
            "main",
            "--rename-threshold",
            "0",
            "--format",
            "json",
        ],
        1,
    );
    assert_eq!(diff_erosion(&disabled)["unchanged"], 0);
    assert_eq!(
        diff_erosion(&disabled)["new"]
            .as_array()
            .expect("new")
            .len(),
        1
    );
    assert!(
        disabled_err.contains("new-file production erosion"),
        "expected new-file budget failure when threshold=0, got: {disabled_err}"
    );

    let (_, strict_err) = repo.run_json(
        &[
            "diff",
            "main",
            "--rename-threshold",
            "98",
            "--format",
            "json",
        ],
        1,
    );
    assert!(
        strict_err.contains("new-file production erosion"),
        "expected new-file budget failure when similarity < threshold, got: {strict_err}"
    );

    repo.commit("rename on branch");
    let (commit_diff, _) =
        repo.run_json(&["diff", "main", "--head", "HEAD", "--format", "json"], 0);
    assert_eq!(diff_erosion(&commit_diff)["unchanged"], 1);
    assert_eq!(
        diff_erosion(&commit_diff)["new"]
            .as_array()
            .expect("new")
            .len(),
        0
    );

    let worsened = format!("{renamed_modified}\n{}", eroded_ts("addedBad", 12));
    repo.write("src/moved/renamed.ts", &worsened);
    let (worsened_json, worsened_err) = repo.run_json(&["diff", "main", "--format", "json"], 1);
    assert_eq!(diff_erosion(&worsened_json)["unchanged"], 1);
    assert_eq!(
        diff_erosion(&worsened_json)["new"]
            .as_array()
            .expect("new")
            .len(),
        1
    );
    assert!(
        worsened_err.contains("src/moved/renamed.ts"),
        "expected per-file regression on renamed file, got: {worsened_err}"
    );
}

#[test]
fn diff_keeps_baselined_findings_hidden_across_rename_for_v2_and_v1_baselines() {
    let repo = TestRepo::new();
    repo.write(
        "codeint.json",
        r#"{ "budgets": { "production": { "erosion": 0.0 } } }"#,
    );
    let legacy = eroded_ts("legacy", 12);
    repo.write("src/legacy.ts", &legacy);
    repo.write("src/clean.ts", "export const ok = 1;\n");
    repo.run(&["baseline", "update"], 0);
    repo.commit("base with v2 baseline");

    repo.remove("src/legacy.ts");
    repo.write("src/relocated.ts", &legacy);

    repo.run(&["diff", "main", "--format", "json"], 0);
    let (_, disabled_err) = repo.run(
        &[
            "diff",
            "main",
            "--rename-threshold",
            "0",
            "--format",
            "json",
        ],
        1,
    );
    assert!(
        disabled_err.contains("erosion"),
        "expected budget failure when rename detection is disabled, got: {disabled_err}"
    );

    let v2 = read_baseline(&repo.path);
    let old_id = v2["source_sets"]["production"]["erosion"]["findings"][0]["id"]
        .as_str()
        .expect("old finding id")
        .to_owned();
    let v1_json = format!(
        r#"{{"schema_version": 1, "source_sets": {{"production": {{"erosion": {{"metric_version": 3, "findings": ["{old_id}"]}}}}}}}}"#
    );
    let v1_repo = TestRepo::new();
    v1_repo.write(
        "codeint.json",
        r#"{ "budgets": { "production": { "erosion": 0.0 } } }"#,
    );
    v1_repo.write("src/legacy.ts", &legacy);
    v1_repo.write("src/clean.ts", "export const ok = 1;\n");
    v1_repo.write(".codeint/baseline.json", &v1_json);
    v1_repo.commit("base with v1 baseline");
    v1_repo.remove("src/legacy.ts");
    v1_repo.write("src/relocated.ts", &legacy);
    v1_repo.run(&["diff", "main", "--format", "json"], 0);
}

#[test]
fn diff_rejects_rename_threshold_above_100_with_exit_code_2() {
    let repo = TestRepo::new();
    repo.write("src/a.ts", "export const a = 1;\n");
    repo.commit("base");

    let (_, stderr) = repo.run(&["diff", "main", "--rename-threshold", "101"], 2);
    assert!(
        stderr.contains("101") || stderr.contains("0..=100"),
        "expected range error for 101, got: {stderr}"
    );
}

#[test]
fn diff_and_state_check_preserve_unused_dependency_finding_across_package_dir_move() {
    let repo = TestRepo::new();
    repo.write(
        "codeint.json",
        r#"{ "budgets": { "unused_dependencies": 0 } }"#,
    );
    repo.write(
        "packages/old-pkg/package.json",
        r#"{
  "name": "pkg-a",
  "dependencies": {
    "lodash": "^4.17.21",
    "moment": "^2.30.1"
  }
}"#,
    );
    repo.write(
        "packages/old-pkg/src/index.ts",
        "import { chunk } from 'lodash';\nexport const parts = chunk([1, 2], 1);\n",
    );
    repo.run(&["baseline", "update"], 0);
    repo.commit("base with unused dependency baseline");

    repo.git(&["mv", "packages/old-pkg", "packages/new-pkg"]);

    let (with_renames, _) = repo.run_json(&["diff", "main", "--format", "json"], 0);
    let unused = &with_renames["dependencies"]["unused_dependencies"];
    assert_eq!(unused["unchanged"], 1);
    assert_eq!(unused["new"].as_array().expect("new").len(), 0);
    assert_eq!(unused["resolved"].as_array().expect("resolved").len(), 0);

    let (without_renames, _) = repo.run_json(
        &[
            "diff",
            "main",
            "--rename-threshold",
            "0",
            "--format",
            "json",
        ],
        1,
    );
    let unused_disabled = &without_renames["dependencies"]["unused_dependencies"];
    assert_eq!(unused_disabled["unchanged"], 0);
    assert_eq!(unused_disabled["new"].as_array().expect("new").len(), 1);

    repo.run(&["baseline", "update", "--reset"], 0);
    let (state_pass, _) = repo.run_json(&["state", "check", "main", "--format", "json"], 0);
    assert_eq!(state_pass["passed"], true);
    assert_eq!(state_pass["violations"].as_array().expect("v").len(), 0);

    let (state_disabled, _) = repo.run_json(
        &[
            "state",
            "check",
            "main",
            "--rename-threshold",
            "0",
            "--format",
            "json",
        ],
        1,
    );
    assert_eq!(state_disabled["passed"], false);
}
