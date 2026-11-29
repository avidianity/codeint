use serde_json::Value;

use crate::common::{init_git_repo, run_codeint_json, run_codeint_text};

pub(crate) fn ts_source_lines(prefix: &str, count: usize) -> String {
    (0..count)
        .map(|index| format!("export const {prefix}{index} = {index};\n"))
        .collect()
}

pub(crate) fn init_workspace_repo(
    packages: &[(&str, &str)],
    files: &[(&str, &str)],
) -> tempfile::TempDir {
    let manifests: Vec<(String, &str)> = packages
        .iter()
        .map(|(name, manifest)| (format!("packages/{name}/package.json"), *manifest))
        .collect();
    let mut all: Vec<(&str, &str)> = vec![(
        "package.json",
        r#"{"name": "root", "private": true, "workspaces": ["packages/*"]}"#,
    )];
    all.extend(manifests.iter().map(|(path, text)| (path.as_str(), *text)));
    all.extend_from_slice(files);
    init_git_repo(&all)
}

fn production_file_size(report: &Value) -> &Value {
    &report["source_sets"]["production"]["file_size"]
}

fn finding_summaries(section: &Value) -> Vec<String> {
    let findings = section["findings"].as_array().cloned().unwrap_or_default();
    findings
        .iter()
        .map(|finding| {
            format!(
                "{} {} {}",
                finding["path"], finding["source_lines"], finding["excess_lines"]
            )
        })
        .collect()
}

const LIMIT_10: &str = r#"{"file_size": {"max_source_lines": 10}}"#;

fn sized_check_output(format: &str) -> String {
    let repo = sized_repo(LIMIT_10);
    run_codeint_text(repo.path(), &["check", "--format", format], 0).0
}

fn sized_repo(config: &str) -> tempfile::TempDir {
    init_git_repo(&[
        ("codeint.json", config),
        ("src/large.ts", &ts_source_lines("large", 14)),
        ("src/over.ts", &ts_source_lines("over", 11)),
        ("src/at_limit.ts", &ts_source_lines("at", 10)),
        ("src/small.ts", &ts_source_lines("small", 5)),
        ("tests/long.test.ts", &ts_source_lines("test", 40)),
    ])
}

#[test]
fn check_without_a_file_size_limit_reports_no_file_size_section() {
    let repo = sized_repo("{}");

    let report = run_codeint_json(repo.path(), &["check"], 0);

    assert!(production_file_size(&report).is_null());
    assert!(report["source_sets"]["test"]["file_size"].is_null());
}

#[test]
fn check_reports_excess_lines_beyond_the_file_size_limit_largest_first() {
    let repo = sized_repo(LIMIT_10);

    let report = run_codeint_json(repo.path(), &["check"], 0);

    let section = production_file_size(&report);
    assert_eq!(section["metric_version"], 1);
    assert_eq!(section["excess_lines"], 5);
    assert_eq!(section["source_lines"], 40);
    assert_eq!(section["ratio"], 0.125);
    assert_eq!(
        finding_summaries(section),
        vec![r#""src/large.ts" 14 4"#, r#""src/over.ts" 11 1"#]
    );
    let id = section["findings"][0]["id"].as_str().expect("finding id");
    assert_eq!(id.len(), 16);
    assert!(report["source_sets"]["test"]["file_size"].is_null());
}

#[test]
fn oversized_file_id_stays_the_same_when_the_file_grows() {
    let repo = sized_repo(LIMIT_10);
    let before = run_codeint_json(repo.path(), &["check"], 0);
    std::fs::write(
        repo.path().join("src/large.ts"),
        ts_source_lines("grown", 30),
    )
    .expect("grow file");

    let after = run_codeint_json(repo.path(), &["check"], 0);

    assert_eq!(
        production_file_size(&before)["findings"][0]["id"],
        production_file_size(&after)["findings"][0]["id"]
    );
    assert_eq!(production_file_size(&after)["excess_lines"], 21);
    assert_eq!(
        production_file_size(&after)["findings"][0]["path"],
        "src/large.ts"
    );
}

#[test]
fn check_fails_when_file_size_is_over_its_production_budget() {
    let repo = sized_repo(
        r#"{"file_size": {"max_source_lines": 10}, "budgets": {"production": {"file_size": 0.1}}}"#,
    );

    let report = run_codeint_json(repo.path(), &["check"], 1);

    let failures = report["over_budget"].as_array().expect("over_budget");
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0]["metric"], "file_size");
    assert_eq!(failures[0]["source_set"], "production");
    assert_eq!(failures[0]["ratio"], 0.125);
}

#[test]
fn check_passes_when_file_size_is_within_its_production_budget() {
    let repo = sized_repo(
        r#"{"file_size": {"max_source_lines": 14}, "budgets": {"production": {"file_size": 0}}}"#,
    );

    let report = run_codeint_json(repo.path(), &["check"], 0);

    assert_eq!(production_file_size(&report)["excess_lines"], 0);
    assert!(report["over_budget"].is_null());
}

#[test]
fn a_file_size_budget_outside_production_stops_the_run() {
    let repo = sized_repo(
        r#"{"file_size": {"max_source_lines": 10}, "budgets": {"test": {"file_size": 0}}}"#,
    );

    let (_, stderr) = run_codeint_text(repo.path(), &["check"], 2);

    assert!(stderr.contains("budgets.test.file_size"), "{stderr}");
}

#[test]
fn an_invalid_file_size_limit_stops_the_run_and_names_the_key() {
    for value in ["0", "-3", "1.5", "\"800\"", "1000001"] {
        let repo = sized_repo(&format!(
            r#"{{"file_size": {{"max_source_lines": {value}}}}}"#
        ));

        let (_, stderr) = run_codeint_text(repo.path(), &["check"], 2);

        assert!(
            stderr.contains("file_size.max_source_lines"),
            "{value}: {stderr}"
        );
    }
}

#[test]
fn a_file_size_gate_without_a_limit_stops_the_run_and_names_both_keys() {
    let cases = [
        (
            r#"{"budgets": {"production": {"file_size": 0}}}"#,
            "budgets.production.file_size",
        ),
        (
            r#"{"new_file_budgets": {"production": {"file_size": 0}}}"#,
            "new_file_budgets.production.file_size",
        ),
        (
            r#"{"regression_limits": {"file_size": {"ratio_rise": 0}}}"#,
            "regression_limits.file_size",
        ),
        (
            r#"{"regression_limits": {"production": {"file_size": {"new_findings": "never"}}}}"#,
            "regression_limits.production.file_size",
        ),
    ];
    for (config, key) in cases {
        let repo = sized_repo(config);

        let (_, stderr) = run_codeint_text(repo.path(), &["check"], 2);

        assert!(stderr.contains(key), "{config}: {stderr}");
        assert!(
            stderr.contains("file_size.max_source_lines"),
            "{config}: {stderr}"
        );
    }
}

#[test]
fn a_file_size_budget_flag_without_a_limit_stops_the_run() {
    let repo = sized_repo("{}");

    let (_, stderr) = run_codeint_text(
        repo.path(),
        &["config", "--resolved", "--budget", "production.file_size=0"],
        2,
    );

    assert!(stderr.contains("--budget production.file_size"), "{stderr}");
    assert!(stderr.contains("file_size.max_source_lines"), "{stderr}");
}

#[test]
fn an_unknown_key_under_file_size_stops_the_run() {
    let repo = sized_repo(r#"{"file_size": {"max_lines": 10}}"#);

    let (_, stderr) = run_codeint_text(repo.path(), &["check"], 2);

    assert!(stderr.contains("file_size.max_lines"), "{stderr}");
}

#[test]
fn config_shows_the_file_size_limit() {
    let repo = sized_repo(LIMIT_10);

    let config = run_codeint_json(repo.path(), &["config", "--resolved"], 0);

    let setting = config["settings"]
        .as_array()
        .expect("settings")
        .iter()
        .find(|setting| setting["key"] == "file_size.max_source_lines")
        .expect("file_size.max_source_lines setting");
    assert_eq!(setting["value"], 10);
    assert_eq!(setting["source"], "file");
}

#[test]
fn text_report_lists_oversized_files_with_their_excess_lines() {
    let stdout = sized_check_output("text");

    let metric_line = stdout
        .lines()
        .find(|line| line.trim_start().starts_with("File size"))
        .expect("File size metric line");
    assert!(metric_line.contains("0.125"), "{stdout}");
    assert!(
        stdout.contains("Production File size findings (2):"),
        "{stdout}"
    );
    assert!(
        stdout.contains("src/large.ts  source_lines=14  excess=4"),
        "{stdout}"
    );
    assert!(
        stdout.contains("src/over.ts  source_lines=11  excess=1"),
        "{stdout}"
    );
}

#[test]
fn markdown_report_explains_file_size_and_lists_oversized_files() {
    let stdout = sized_check_output("markdown");

    assert!(
        stdout.contains(
            "| Production | File size | 0.125 | 5 excess lines of 40 source lines over 10 per file |"
        ),
        "{stdout}"
    );
    assert!(stdout.contains("| `src/large.ts` | 14 | 4 |"), "{stdout}");
}

#[test]
fn sarif_report_holds_one_result_per_oversized_file() {
    let stdout = sized_check_output("sarif");
    let sarif: Value = serde_json::from_str(&stdout).expect("SARIF JSON");

    let run = &sarif["runs"][0];
    let rules = run["tool"]["driver"]["rules"].as_array().expect("rules");
    assert!(rules.iter().any(|rule| rule["id"] == "file_size"));
    let all_results = run["results"].as_array().cloned().unwrap_or_default();
    let results: Vec<&Value> = all_results
        .iter()
        .filter(|result| result["ruleId"] == "file_size")
        .collect();
    assert_eq!(results.len(), 2);
    let location = &results[0]["locations"][0]["physicalLocation"];
    assert_eq!(location["artifactLocation"]["uri"], "src/large.ts");
    assert_eq!(location["region"]["startLine"], 1);
    let message = results[0]["message"]["text"].as_str().expect("message");
    assert!(message.contains("14 source lines"), "{message}");
    assert!(
        message.contains("4 over the File size limit of 10"),
        "{message}"
    );
    assert_eq!(results[0]["properties"]["sourceSet"], "production");
}

#[test]
fn text_markdown_and_sarif_do_not_mention_file_size_without_a_limit() {
    let repo = sized_repo("{}");

    for format in ["text", "markdown", "sarif"] {
        let (stdout, _) = run_codeint_text(repo.path(), &["check", "--format", format], 0);

        assert!(!stdout.contains("File size"), "{format}: {stdout}");
        assert!(!stdout.contains("file_size"), "{format}: {stdout}");
    }
}

#[test]
fn each_workspace_package_shows_its_own_file_size_and_the_packages_add_up() {
    let repo = init_workspace_repo(
        &[("api", r#"{"name": "api"}"#), ("web", r#"{"name": "web"}"#)],
        &[
            ("codeint.json", LIMIT_10),
            ("packages/api/src/big.ts", &ts_source_lines("api", 16)),
            ("packages/web/src/big.ts", &ts_source_lines("web", 13)),
            ("packages/web/src/small.ts", &ts_source_lines("small", 4)),
        ],
    );

    let report = run_codeint_json(repo.path(), &["check"], 0);

    let production = &report["source_sets"]["production"];
    let packages = production["packages"].as_array().expect("packages");
    let package = |path: &str| {
        packages
            .iter()
            .find(|package| package["path"] == path)
            .unwrap_or_else(|| panic!("package {path} in {packages:#?}"))
    };
    assert_eq!(package("packages/api")["file_size"]["excess_lines"], 6);
    assert_eq!(package("packages/api")["file_size"]["source_lines"], 16);
    assert_eq!(package("packages/web")["file_size"]["excess_lines"], 3);
    assert_eq!(package("packages/web")["file_size"]["source_lines"], 17);
    let summed: u64 = packages
        .iter()
        .map(|package| package["file_size"]["excess_lines"].as_u64().unwrap_or(0))
        .sum();
    assert_eq!(production["file_size"]["excess_lines"], summed);
}

#[test]
fn packages_hold_no_file_size_without_a_limit() {
    let repo = init_workspace_repo(
        &[("api", r#"{"name": "api"}"#)],
        &[("packages/api/src/big.ts", &ts_source_lines("api", 16))],
    );

    let report = run_codeint_json(repo.path(), &["check"], 0);

    for package in report["source_sets"]["production"]["packages"]
        .as_array()
        .expect("packages")
    {
        assert!(package["file_size"].is_null(), "{package:#}");
    }
}
