use std::fs;

use serde_json::Value;

use crate::common::{init_git_repo, run_codeint_json, run_codeint_text};

fn ts_straight_function_with_op(name: &str, body_lines: usize, operator: &str) -> String {
    let mut lines = vec![format!("export function {name}(x: number): number {{")];
    lines.push("  let total = x;".to_owned());
    for index in 0..body_lines {
        lines.push(format!("  total {operator} {index};"));
    }
    lines.push("  return total;".to_owned());
    lines.push("}".to_owned());
    format!("{}\n", lines.join("\n"))
}

fn ts_straight_function(name: &str, body_lines: usize) -> String {
    ts_straight_function_with_op(name, body_lines, "+=")
}

fn ts_complex_function(name: &str, branches: usize) -> String {
    let mut lines = vec![format!("export function {name}(x: number): number {{")];
    lines.push("  let total = 0;".to_owned());
    for index in 0..branches {
        lines.push(format!("  if (x === {index}) {{"));
        lines.push(format!("    if (x > 0) {{ total += {index}; }}"));
        lines.push("  }".to_owned());
    }
    lines.push("  return total;".to_owned());
    lines.push("}".to_owned());
    format!("{}\n", lines.join("\n"))
}

fn production_function_size(report: &Value) -> &Value {
    &report["source_sets"]["production"]["function_size"]
}

#[test]
fn check_without_function_size_config_omits_function_size_section() {
    let repo = init_git_repo(&[("src/app.ts", &ts_straight_function("longFn", 70))]);
    let report = run_codeint_json(repo.path(), &["check"], 0);
    assert!(production_function_size(&report).is_null());
    assert!(report["source_sets"]["test"]["function_size"].is_null());
    assert!(report["threshold_overrides"].is_null());
}

#[test]
fn check_with_budget_only_uses_default_limit_of_60_and_gates_production_only() {
    let config = "budgets:\n  production:\n    function_size: 0\n";
    let repo = init_git_repo(&[
        ("codeint.yaml", config),
        ("src/app.ts", &ts_straight_function("straightLong", 66)),
        ("tests/app.test.ts", &ts_straight_function("longTest", 90)),
    ]);

    let report = run_codeint_json(repo.path(), &["check"], 1);
    let section = production_function_size(&report);
    assert_eq!(section["max_source_lines"], 60);
    assert_eq!(section["source_lines"], 70);
    assert_eq!(section["excess_lines"], 10);
    assert_eq!(section["findings"].as_array().map(Vec::len), Some(1));
    assert_eq!(section["findings"][0]["name"], "straightLong");
    assert_eq!(section["findings"][0]["source_lines"], 70);
    assert_eq!(section["findings"][0]["excess_lines"], 10);
    assert_eq!(section["findings"][0]["max_source_lines"], 60);
    assert!(report["source_sets"]["test"]["function_size"].is_null());
}

#[test]
fn check_with_baseline_and_ratchet_gates_function_size() {
    let config =
        "function_size:\n  max_source_lines: 60\nbudgets:\n  production:\n    function_size: 0\n";
    let repo = init_git_repo(&[
        ("codeint.yaml", config),
        ("src/app.ts", &ts_straight_function("legacyLong", 66)),
    ]);

    run_codeint_text(repo.path(), &["baseline", "update"], 0);
    run_codeint_text(repo.path(), &["ratchet", "update"], 0);

    let after_baseline = run_codeint_json(repo.path(), &["check"], 0);
    assert_eq!(
        production_function_size(&after_baseline)["baselined_findings"],
        1
    );
    assert_eq!(
        production_function_size(&after_baseline)["findings"]
            .as_array()
            .map(Vec::len),
        Some(0)
    );

    fs::write(
        repo.path().join("src/extra.ts"),
        ts_straight_function("newLong", 86),
    )
    .expect("write new oversized function");
    let failed = run_codeint_json(repo.path(), &["check"], 1);
    assert!(
        failed["over_budget"]
            .as_array()
            .expect("over_budget")
            .iter()
            .any(|item| item["metric"] == "function_size")
    );
    assert!(
        failed["over_ratchet"]
            .as_array()
            .expect("over_ratchet")
            .iter()
            .any(|item| item["metric"] == "function_size")
    );
}

#[test]
fn threshold_overrides_raise_ceilings_and_show_in_reports() {
    let config = r#"
function_size:
  max_source_lines: 60
threshold_overrides:
  - path: "src/parsers/**"
    max_source_lines: 100
    max_cyclomatic_complexity: 25
    max_cognitive_complexity: 40
    reason: "Parser state machine"
  - path: "src/parsers/sql.ts"
    function: "veryLong"
    max_source_lines: 110
    reason: "Known SQL grammar entry"
"#;
    let parser_src = format!(
        "{}\n{}\n{}",
        ts_straight_function("withinRaised", 80),
        ts_straight_function("veryLong", 116),
        ts_complex_function("complexButAllowed", 10),
    );
    let repo = init_git_repo(&[
        ("codeint.yaml", config),
        ("src/parsers/sql.ts", &parser_src),
        ("src/plain.ts", &ts_complex_function("tooComplex", 10)),
    ]);

    let report = run_codeint_json(repo.path(), &["check"], 0);
    let fs_section = production_function_size(&report);
    let fs_findings = fs_section["findings"].as_array().expect("findings");
    assert_eq!(fs_findings.len(), 1);
    assert_eq!(fs_findings[0]["name"], "veryLong");
    assert_eq!(fs_findings[0]["max_source_lines"], 110);
    assert_eq!(fs_findings[0]["source_lines"], 120);
    assert_eq!(fs_findings[0]["excess_lines"], 10);

    let erosion_findings = report["source_sets"]["production"]["erosion"]["findings"]
        .as_array()
        .expect("erosion findings");
    assert_eq!(erosion_findings.len(), 1);
    assert_eq!(erosion_findings[0]["name"], "tooComplex");

    let cognitive_findings =
        report["source_sets"]["production"]["cognitive_complexity"]["findings"]
            .as_array()
            .expect("cognitive findings");
    assert_eq!(cognitive_findings.len(), 1);
    assert_eq!(cognitive_findings[0]["name"], "tooComplex");

    let overrides = report["threshold_overrides"]
        .as_array()
        .expect("threshold_overrides in report");
    assert_eq!(overrides.len(), 2);
    assert_eq!(overrides[0]["path"], "src/parsers/**");
    assert_eq!(overrides[0]["matched_functions"], 3);
    assert_eq!(overrides[0]["reason"], "Parser state machine");
    assert_eq!(overrides[1]["function"], "veryLong");
    assert_eq!(overrides[1]["matched_functions"], 1);

    let (text, _) = run_codeint_text(repo.path(), &["check", "--format", "text"], 0);
    assert!(text.contains("Threshold overrides:"));
    assert!(text.contains("Parser state machine"));
    assert!(text.contains("Function size"));

    let (markdown, _) = run_codeint_text(repo.path(), &["check", "--format", "markdown"], 0);
    assert!(markdown.contains("## Threshold overrides"));
    assert!(markdown.contains("Known SQL grammar entry"));
    assert!(markdown.contains("Function size"));

    let sarif: Value =
        serde_json::from_str(&run_codeint_text(repo.path(), &["check", "--format", "sarif"], 0).0)
            .expect("sarif json");
    let sarif_overrides = &sarif["runs"][0]["properties"]["thresholdOverrides"];
    assert_eq!(sarif_overrides.as_array().map(Vec::len), Some(2));
    assert_eq!(sarif_overrides[0]["path"], "src/parsers/**");
    assert_eq!(sarif_overrides[0]["matched_functions"], 3);
}

#[test]
fn diff_reports_function_size_regression_on_growth_and_passes_when_split() {
    let config = "function_size:\n  max_source_lines: 60\n";
    let repo = init_git_repo(&[
        ("codeint.yaml", config),
        ("src/app.ts", &ts_straight_function("growMe", 50)),
    ]);

    fs::write(
        repo.path().join("src/app.ts"),
        ts_straight_function("growMe", 70),
    )
    .expect("grow function past limit");
    let failed = run_codeint_json(repo.path(), &["diff", "HEAD"], 1);
    assert!(
        failed["regressions"]
            .as_array()
            .expect("regressions")
            .iter()
            .any(|item| item["metric"] == "function_size")
    );

    let split = format!(
        "{}\n{}",
        ts_straight_function_with_op("partOne", 35, "+="),
        ts_straight_function_with_op("partTwo", 35, "-="),
    );
    fs::write(repo.path().join("src/app.ts"), split).expect("split function");
    run_codeint_json(repo.path(), &["diff", "HEAD"], 0);
}
