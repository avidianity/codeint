use std::path::Path;

use codeint_cli::{CheckOptions, DiffOptions, ReportFormat, check, diff};
use codeint_report::{ReportSchemaKind, validate_report_json};
use serde_json::Value;
use tempfile::TempDir;

use crate::common::{init_git_repo, run_codeint_output, run_codeint_text, run_git};
use crate::file_size::{init_workspace_repo, ts_source_lines};

const GROWING_PATH: &str = "src/query/growing.ts";
const GROWING_BASE_LINES: usize = 720;
const GROWING_HEAD_LINES: usize = 1_248;
const LIMIT_800: &str = r#"{"file_size": {"max_source_lines": 800}}"#;

fn repo_with_growing_file(config: &str) -> TempDir {
    init_git_repo(&[
        ("codeint.json", config),
        (
            GROWING_PATH,
            &ts_source_lines("growing", GROWING_BASE_LINES),
        ),
        ("src/other.ts", &ts_source_lines("other", 300)),
    ])
}

fn commit_all(root: &Path, message: &str) {
    run_git(root, &["checkout", "-q", "-B", "feature"]);
    run_git(root, &["add", "-A"]);
    run_git(root, &["commit", "-q", "-m", message]);
}

fn write(root: &Path, relative: &str, text: &str) {
    let path = root.join(relative);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("create folders");
    std::fs::write(path, text).expect("write file");
}

fn diff_json(root: &Path, expected_code: i32) -> Value {
    let output = run_codeint_output(root, &["diff", "main", "--format", "json"]);
    let stdout = String::from_utf8(output.stdout).expect("utf8 stdout");
    assert_eq!(
        output.status.code(),
        Some(expected_code),
        "stdout: {stdout}\nstderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout).expect("diff JSON")
}

fn file_size_regressions(report: &Value) -> Vec<&Value> {
    report["regressions"]
        .as_array()
        .map(|regressions| {
            regressions
                .iter()
                .filter(|regression| regression["metric"] == "file_size")
                .collect()
        })
        .unwrap_or_default()
}

fn split_growing_file_across_new_files(root: &Path) {
    write(root, GROWING_PATH, &ts_source_lines("growing", 400));
    for (index, lines) in [(1, 300), (2, 300), (3, 248)] {
        write(
            root,
            &format!("src/query/growing_part{index}.ts"),
            &ts_source_lines(&format!("part{index}_"), lines),
        );
    }
}

#[test]
fn a_file_growing_from_720_to_1248_source_lines_fails_diff_under_a_limit_of_800() {
    let repo = repo_with_growing_file(LIMIT_800);
    write(
        repo.path(),
        GROWING_PATH,
        &ts_source_lines("growing", GROWING_HEAD_LINES),
    );
    commit_all(repo.path(), "grow file");

    let report = diff_json(repo.path(), 1);

    let regressions = file_size_regressions(&report);
    let numerator_rise = regressions
        .iter()
        .find(|regression| regression["rule"] == "numerator_rise")
        .expect("a numerator_rise Regression on file_size");
    assert_eq!(numerator_rise["source_set"], "production");
    assert_eq!(numerator_rise["base"], 0.0);
    assert_eq!(numerator_rise["head"], 448.0);
    let changes = &report["source_sets"]["production"]["file_size"];
    assert_eq!(changes["base_ratio"], 0.0);
    assert_eq!(changes["new"][0]["path"], GROWING_PATH);
    assert_eq!(changes["new"][0]["excess_lines"], 448);
}

#[test]
fn splitting_the_same_lines_into_new_files_within_the_limit_passes_diff() {
    let repo = repo_with_growing_file(
        r#"{"file_size": {"max_source_lines": 800}, "new_file_budgets": {"production": {"file_size": 0}}}"#,
    );
    split_growing_file_across_new_files(repo.path());
    commit_all(repo.path(), "split file");

    let report = diff_json(repo.path(), 0);

    assert!(file_size_regressions(&report).is_empty(), "{report:#}");
    assert!(report["over_new_file_budget"].is_null(), "{report:#}");
}

fn diff_after_moving_ten_excess_lines(config: &str, expected_code: i32) -> Value {
    let repo = init_git_repo(&[
        ("codeint.json", config),
        ("src/grows.ts", &ts_source_lines("grows", 150)),
        ("src/shrinks.ts", &ts_source_lines("shrinks", 160)),
    ]);
    write(repo.path(), "src/grows.ts", &ts_source_lines("grows", 160));
    write(
        repo.path(),
        "src/shrinks.ts",
        &ts_source_lines("shrinks", 150),
    );
    commit_all(repo.path(), "move lines");
    diff_json(repo.path(), expected_code)
}

#[test]
fn per_file_regression_names_the_grown_file_even_when_another_file_shrinks() {
    let report = diff_after_moving_ten_excess_lines(
        r#"{"file_size": {"max_source_lines": 100}, "regression_limits": {"per_file": true}}"#,
        1,
    );

    let regressions: Vec<String> = file_size_regressions(&report)
        .iter()
        .map(|regression| {
            format!(
                "{} {} {} {}",
                regression["rule"], regression["file"], regression["base"], regression["head"]
            )
        })
        .collect();
    assert_eq!(
        regressions,
        vec![r#""per_file_numerator_rise" "src/grows.ts" 50.0 60.0"#],
        "{report:#}"
    );
}

#[test]
fn equal_growth_and_shrinkage_passes_without_per_file_regression() {
    let report =
        diff_after_moving_ten_excess_lines(r#"{"file_size": {"max_source_lines": 100}}"#, 0);

    assert!(file_size_regressions(&report).is_empty(), "{report:#}");
}

#[test]
fn a_file_size_regression_limit_of_never_lets_growth_pass() {
    let repo = repo_with_growing_file(
        r#"{"file_size": {"max_source_lines": 800}, "regression_limits": {"file_size": {"new_findings": "never", "ratio_rise": 1}}}"#,
    );
    write(
        repo.path(),
        GROWING_PATH,
        &ts_source_lines("growing", GROWING_HEAD_LINES),
    );
    commit_all(repo.path(), "grow file");

    let report = diff_json(repo.path(), 0);

    assert!(file_size_regressions(&report).is_empty(), "{report:#}");
}

#[test]
fn a_file_size_regression_limit_outside_production_stops_the_run() {
    let repo = repo_with_growing_file(
        r#"{"file_size": {"max_source_lines": 800}, "regression_limits": {"test": {"file_size": {"ratio_rise": 0}}}}"#,
    );

    let (_, stderr) = run_codeint_text(repo.path(), &["diff", "main"], 2);

    assert!(
        stderr.contains("regression_limits.test.file_size"),
        "{stderr}"
    );
}

#[test]
fn diff_reports_in_every_format_show_the_file_size_change() {
    let repo = repo_with_growing_file(LIMIT_800);
    write(
        repo.path(),
        GROWING_PATH,
        &ts_source_lines("growing", GROWING_HEAD_LINES),
    );
    commit_all(repo.path(), "grow file");

    let (text, _) = run_codeint_text(repo.path(), &["diff", "main", "--format", "text"], 1);
    assert!(text.contains("File size"), "{text}");
    assert!(text.contains(GROWING_PATH), "{text}");

    let (markdown, _) = run_codeint_text(repo.path(), &["diff", "main", "--format", "markdown"], 1);
    assert!(markdown.contains("File size"), "{markdown}");
    assert!(markdown.contains(GROWING_PATH), "{markdown}");

    let (sarif, _) = run_codeint_text(repo.path(), &["diff", "main", "--format", "sarif"], 1);
    let sarif: Value = serde_json::from_str(&sarif).expect("SARIF JSON");
    let results = sarif["runs"][0]["results"].as_array().expect("results");
    assert!(
        results.iter().any(|result| result["ruleId"] == "file_size"
            && result["locations"][0]["physicalLocation"]["artifactLocation"]["uri"]
                == GROWING_PATH),
        "{sarif:#}"
    );

    let (toon, _) = run_codeint_text(repo.path(), &["diff", "main", "--format", "toon"], 1);
    assert!(toon.contains("file_size"), "{toon}");
}

#[test]
fn trend_reports_the_file_size_ratio_when_the_limit_is_set() {
    let repo = repo_with_growing_file(LIMIT_800);
    write(
        repo.path(),
        GROWING_PATH,
        &ts_source_lines("growing", GROWING_HEAD_LINES),
    );
    run_git(repo.path(), &["add", "-A"]);
    run_git(repo.path(), &["commit", "-q", "-m", "grow file"]);

    let (stdout, _) = run_codeint_text(
        repo.path(),
        &["trend", "--commits", "2", "--format", "json"],
        0,
    );

    let trend: Value = serde_json::from_str(&stdout).expect("trend JSON");
    let rows = trend["source_sets"]["production"]
        .as_array()
        .expect("production trend rows");
    assert_eq!(rows.len(), 2, "{trend:#}");
    assert_eq!(rows[0]["file_size"], 0.0);
    assert!(rows[1]["file_size"].as_f64().expect("head ratio") > 0.0);
    assert_eq!(trend["metric_versions"]["file_size"], 1);
}

#[test]
fn a_new_production_file_beyond_the_limit_fails_the_new_file_budget() {
    let repo = init_git_repo(&[
        (
            "codeint.json",
            r#"{"file_size": {"max_source_lines": 800}, "new_file_budgets": {"production": {"file_size": 0}}, "regression_limits": {"file_size": {"new_findings": "never", "ratio_rise": 1}}}"#,
        ),
        ("src/other.ts", &ts_source_lines("other", 300)),
    ]);
    write(repo.path(), "src/huge.ts", &ts_source_lines("huge", 900));
    commit_all(repo.path(), "add huge file");

    let report = diff_json(repo.path(), 1);

    let failures = report["over_new_file_budget"]
        .as_array()
        .expect("over_new_file_budget");
    assert_eq!(failures.len(), 1, "{report:#}");
    assert_eq!(failures[0]["metric"], "file_size");
    assert_eq!(failures[0]["source_set"], "production");
}

#[test]
fn a_file_size_new_file_budget_outside_production_stops_the_run() {
    let repo = repo_with_growing_file(
        r#"{"file_size": {"max_source_lines": 800}, "new_file_budgets": {"test": {"file_size": 0}}}"#,
    );

    let (_, stderr) = run_codeint_text(repo.path(), &["diff", "main"], 2);

    assert!(
        stderr.contains("new_file_budgets.test.file_size"),
        "{stderr}"
    );
}

#[test]
fn baseline_update_records_oversized_files_and_check_hides_them_after_growth() {
    let config =
        r#"{"file_size": {"max_source_lines": 800}, "budgets": {"production": {"file_size": 0}}}"#;
    let repo = repo_with_growing_file(config);
    write(repo.path(), GROWING_PATH, &ts_source_lines("growing", 900));
    run_codeint_text(repo.path(), &["check"], 1);

    run_codeint_text(repo.path(), &["baseline", "update"], 0);

    let baseline: Value = serde_json::from_str(
        &std::fs::read_to_string(repo.path().join(".codeint/baseline.json"))
            .expect("baseline file"),
    )
    .expect("baseline JSON");
    assert!(baseline.to_string().contains("file_size"), "{baseline:#}");
    run_codeint_text(repo.path(), &["check"], 0);
    write(
        repo.path(),
        GROWING_PATH,
        &ts_source_lines("growing", GROWING_HEAD_LINES),
    );
    run_codeint_text(repo.path(), &["check"], 0);
}

#[test]
fn ratchet_records_file_size_and_fails_check_when_it_rises() {
    let repo = repo_with_growing_file(LIMIT_800);
    write(repo.path(), GROWING_PATH, &ts_source_lines("growing", 900));

    run_codeint_text(repo.path(), &["ratchet", "update"], 0);

    let ratchet: Value = serde_json::from_str(
        &std::fs::read_to_string(repo.path().join(".codeint/ratchet.json")).expect("ratchet file"),
    )
    .expect("ratchet JSON");
    let entry = &ratchet["source_sets"]["production"]["file_size"];
    assert_eq!(entry["metric_version"], 1, "{ratchet:#}");
    write(
        repo.path(),
        GROWING_PATH,
        &ts_source_lines("growing", GROWING_HEAD_LINES),
    );
    let output = run_codeint_output(repo.path(), &["check", "--format", "json"]);
    assert_eq!(output.status.code(), Some(1));
    let report: Value = serde_json::from_slice(&output.stdout).expect("check JSON");
    let over = report["over_ratchet"].as_array().expect("over_ratchet");
    assert!(
        over.iter().any(|entry| entry["metric"] == "file_size"),
        "{report:#}"
    );
}

#[test]
fn a_ratchet_written_before_file_size_existed_still_passes() {
    let repo = repo_with_growing_file("{}");
    run_codeint_text(repo.path(), &["ratchet", "update"], 0);
    std::fs::write(repo.path().join("codeint.json"), LIMIT_800).expect("enable File size");
    write(
        repo.path(),
        GROWING_PATH,
        &ts_source_lines("growing", GROWING_HEAD_LINES),
    );

    let (stdout, _) = run_codeint_text(repo.path(), &["check", "--format", "json"], 0);

    let report: Value = serde_json::from_str(&stdout).expect("check JSON");
    assert_eq!(
        report["source_sets"]["production"]["file_size"]["excess_lines"],
        448
    );
}

#[test]
fn diff_trend_and_package_reports_with_file_size_match_their_published_schemas() {
    let repo = init_workspace_repo(
        &[("api", r#"{"name": "api"}"#)],
        &[
            ("codeint.json", r#"{"file_size": {"max_source_lines": 10}}"#),
            ("packages/api/src/big.ts", &ts_source_lines("api", 12)),
        ],
    );
    write(
        repo.path(),
        "packages/api/src/big.ts",
        &ts_source_lines("api", 20),
    );
    commit_all(repo.path(), "grow");

    let diff = diff_json(repo.path(), 1);
    assert!(diff["source_sets"]["production"]["file_size"].is_object());
    validate_report_json(ReportSchemaKind::Diff, &diff).expect("diff schema");

    let (trend, _) = run_codeint_text(
        repo.path(),
        &["trend", "--commits", "2", "--format", "json"],
        0,
    );
    let trend: Value = serde_json::from_str(&trend).expect("trend JSON");
    validate_report_json(ReportSchemaKind::Trend, &trend).expect("trend schema");

    let (check, _) = run_codeint_text(repo.path(), &["check", "--format", "json"], 0);
    let check: Value = serde_json::from_str(&check).expect("check JSON");
    assert!(check["source_sets"]["production"]["packages"][0]["file_size"].is_object());
    validate_report_json(ReportSchemaKind::Check, &check).expect("check schema");
}

fn library_diff_file_size(root: &Path, options: &DiffOptions) -> (bool, Value) {
    let outcome = diff(root, "main", options).expect("library diff");
    let rendered = outcome
        .report
        .render(ReportFormat::Json)
        .expect("render diff");
    let report: Value = serde_json::from_str(&rendered).expect("diff JSON");
    (
        outcome.passed,
        report["source_sets"]["production"]["file_size"].clone(),
    )
}

#[test]
fn rust_sdk_gates_file_size_and_the_result_cache_follows_the_limit() {
    let repo = repo_with_growing_file("{}");
    write(
        repo.path(),
        GROWING_PATH,
        &ts_source_lines("growing", GROWING_HEAD_LINES),
    );
    commit_all(repo.path(), "grow file");
    let cache_dir = TempDir::new().expect("cache dir");
    let options = DiffOptions {
        result_cache: Some(cache_dir.path().to_path_buf()),
        ..DiffOptions::default()
    };

    let (passed_without_limit, without_limit) = library_diff_file_size(repo.path(), &options);
    assert!(passed_without_limit);
    assert!(without_limit.is_null(), "{without_limit:#}");

    std::fs::write(repo.path().join("codeint.json"), LIMIT_800).expect("set limit");
    let (passed_with_limit, with_limit) = library_diff_file_size(repo.path(), &options);
    assert!(!passed_with_limit);
    assert_eq!(with_limit["base_ratio"], 0.0, "{with_limit:#}");
    assert_eq!(with_limit["new"][0]["excess_lines"], 448);

    let checked = check(repo.path(), &CheckOptions::default()).expect("library check");
    assert!(checked.passed);
    let rendered = checked
        .report
        .render(ReportFormat::Json)
        .expect("render check");
    let report: Value = serde_json::from_str(&rendered).expect("check JSON");
    assert_eq!(
        report["source_sets"]["production"]["file_size"]["excess_lines"],
        448
    );
}

#[test]
fn per_file_regression_names_the_growing_file_in_the_720_to_1248_case() {
    let repo = repo_with_growing_file(
        r#"{"file_size": {"max_source_lines": 800}, "regression_limits": {"per_file": true}}"#,
    );
    write(
        repo.path(),
        GROWING_PATH,
        &ts_source_lines("growing", GROWING_HEAD_LINES),
    );
    commit_all(repo.path(), "grow file");

    let report = diff_json(repo.path(), 1);

    let per_file = file_size_regressions(&report)
        .into_iter()
        .find(|regression| regression["rule"] == "per_file_numerator_rise")
        .expect("a per_file_numerator_rise Regression on file_size");
    assert_eq!(per_file["file"], GROWING_PATH);
    assert_eq!(per_file["base"], 0.0);
    assert_eq!(per_file["head"], 448.0);
}

#[test]
fn shrinking_an_oversized_file_to_the_limit_lists_it_as_resolved_and_passes() {
    let repo = repo_with_growing_file(LIMIT_800);
    write(repo.path(), GROWING_PATH, &ts_source_lines("growing", 900));
    run_git(repo.path(), &["add", "-A"]);
    run_git(repo.path(), &["commit", "-q", "-m", "oversized on main"]);
    write(repo.path(), GROWING_PATH, &ts_source_lines("growing", 800));
    commit_all(repo.path(), "shrink file");

    let report = diff_json(repo.path(), 0);

    let changes = &report["source_sets"]["production"]["file_size"];
    assert_eq!(changes["resolved"][0]["path"], GROWING_PATH, "{report:#}");
    assert_eq!(changes["resolved"][0]["excess_lines"], 100);
    assert_eq!(changes["new"].as_array().map(Vec::len), Some(0));
}

fn file_size_classification(root: &Path, args: &[&str], expected_code: i32) -> String {
    let output = run_codeint_output(root, args);
    let stdout = String::from_utf8(output.stdout).expect("utf8 stdout");
    assert_eq!(
        output.status.code(),
        Some(expected_code),
        "stdout: {stdout}\nstderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_str(&stdout).expect("diff JSON");
    let changes = &report["source_sets"]["production"]["file_size"];
    let paths = |key: &str| -> Vec<String> {
        changes[key]
            .as_array()
            .expect("changes list")
            .iter()
            .map(|finding| finding["path"].as_str().expect("path").to_owned())
            .collect()
    };
    format!(
        "new {:?} resolved {:?} unchanged {}",
        paths("new"),
        paths("resolved"),
        changes["unchanged"]
    )
}

#[test]
fn moving_an_oversized_file_keeps_its_finding_unchanged_unless_rename_detection_is_off() {
    let repo = repo_with_growing_file(
        r#"{"file_size": {"max_source_lines": 600}, "new_file_budgets": {"production": {"file_size": 0}}}"#,
    );
    write(
        repo.path(),
        "src/moved/growing.ts",
        &ts_source_lines("growing", GROWING_BASE_LINES),
    );
    std::fs::remove_file(repo.path().join(GROWING_PATH)).expect("remove moved file");
    commit_all(repo.path(), "move file");

    let detected = file_size_classification(repo.path(), &["diff", "main", "--format", "json"], 0);
    let disabled = file_size_classification(
        repo.path(),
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

    assert_eq!(detected, "new [] resolved [] unchanged 1");
    assert_eq!(
        disabled,
        r#"new ["src/moved/growing.ts"] resolved ["src/query/growing.ts"] unchanged 0"#
    );
}
