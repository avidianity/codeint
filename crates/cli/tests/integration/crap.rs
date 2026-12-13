use std::path::Path;

use serde_json::{Value, json};

use crate::common::{commit_all, init_git_repo, run_codeint_output, write_repo_files};

const RISKY_AND_SAFE_TS: &str = concat!(
    "export function safe(x: number): number {\n",
    "  return x + 1;\n",
    "}\n",
    "\n",
    "export function risky(a: number, b: number, c: number, d: number, e: number): number {\n",
    "  if (a > 0) {\n",
    "    if (b > 0) {\n",
    "      if (c > 0) {\n",
    "        if (d > 0) {\n",
    "          if (e > 0) {\n",
    "            return a + b + c + d + e;\n",
    "          }\n",
    "        }\n",
    "      }\n",
    "    }\n",
    "  }\n",
    "  return 0;\n",
    "}\n",
);

const LCOV_RISKY_UNCOVERED: &str = concat!(
    "TN:unit\n",
    "SF:src/main.ts\n",
    "DA:2,1\n",
    "DA:6,0\n",
    "DA:7,0\n",
    "DA:8,0\n",
    "DA:9,0\n",
    "DA:10,0\n",
    "DA:11,0\n",
    "DA:17,0\n",
    "end_of_record\n",
);

fn crap_json(dir: &Path, args: &[&str], expected_code: i32) -> Value {
    let out = run_codeint_output(dir, args);
    assert_eq!(out.status.code(), Some(expected_code));
    serde_json::from_slice(&out.stdout).expect("valid JSON")
}

#[test]
fn crap_is_absent_without_coverage_and_measured_with_lcov_findings_budget_baseline_and_diff() {
    let repo = init_git_repo(&[("src/main.ts", RISKY_AND_SAFE_TS)]);

    let without_cov = crap_json(repo.path(), &["check", "--format", "json"], 0);
    assert!(
        without_cov["source_sets"]["production"]
            .get("crap")
            .is_none()
    );
    assert!(without_cov["crap_note"].is_string());

    write_repo_files(
        repo.path(),
        &[
            ("coverage/lcov.info", LCOV_RISKY_UNCOVERED),
            (
                "codeint.json",
                &json!({
                    "coverage_reports": ["coverage/lcov.info"],
                    "budgets": { "production": { "crap": 0.1 } }
                })
                .to_string(),
            ),
        ],
    );

    let over_budget = crap_json(repo.path(), &["check", "--format", "json"], 1);
    assert!(over_budget.get("crap_note").is_none());
    let crap = &over_budget["source_sets"]["production"]["crap"];
    assert_eq!(crap["max_crap"], 30.0);
    assert_eq!(crap["measured_functions"], 2);
    let findings = crap["findings"].as_array().expect("crap findings");
    assert_eq!(findings.len(), 1);
    let finding = &findings[0];
    assert!(finding["id"].as_str().is_some_and(|id| !id.is_empty()));
    assert_eq!(finding["path"], "src/main.ts");
    assert_eq!(finding["line"], 5);
    assert_eq!(finding["end_line"], 18);
    assert_eq!(finding["name"], "risky");
    assert_eq!(finding["cyclomatic_complexity"], 6);
    assert_eq!(finding["coverage"], 0.0);
    assert_eq!(finding["crap"], 42.0);
    assert!(finding["function_mass"].as_f64().unwrap() > 0.0);

    let baseline_out = run_codeint_output(repo.path(), &["baseline", "update"]);
    assert_eq!(baseline_out.status.code(), Some(0));
    let baselined = crap_json(repo.path(), &["check", "--format", "json"], 0);
    assert_eq!(baselined["over_budget"].as_array().map(Vec::len), None);

    commit_all(repo.path(), "add coverage and baseline");
    write_repo_files(
        repo.path(),
        &[
            ("src/added.ts", RISKY_AND_SAFE_TS),
            (
                "coverage/lcov.info",
                &format!(
                    "{LCOV_RISKY_UNCOVERED}SF:src/added.ts\nDA:2,1\nDA:6,0\nDA:17,0\nend_of_record\n"
                ),
            ),
            (
                "codeint.json",
                &json!({
                    "coverage_reports": ["coverage/lcov.info"],
                    "new_file_budgets": { "production": { "crap": 0.1 } }
                })
                .to_string(),
            ),
        ],
    );

    let diff_report = crap_json(repo.path(), &["diff", "HEAD", "--format", "json"], 1);
    let failures = diff_report["over_new_file_budget"]
        .as_array()
        .expect("new file budget failures");
    assert!(failures.iter().any(|entry| entry["metric"] == "crap"));
}

#[test]
fn crap_supports_custom_threshold_overrides_ratchet_and_all_report_formats() {
    let repo = init_git_repo(&[
        ("src/main.ts", RISKY_AND_SAFE_TS),
        ("coverage/lcov.info", LCOV_RISKY_UNCOVERED),
        (
            "codeint.json",
            &json!({
                "coverage_reports": ["coverage/lcov.info"],
                "crap": { "max_crap": 20.0 },
                "threshold_overrides": [
                    { "path": "src/main.ts", "function": "risky", "max_crap": 50.0, "reason": "legacy" }
                ]
            })
            .to_string(),
        ),
    ]);

    let report = crap_json(repo.path(), &["check", "--format", "json"], 0);
    let crap = &report["source_sets"]["production"]["crap"];
    assert_eq!(crap["max_crap"], 20.0);
    assert_eq!(crap["ratio"], 0.0);
    assert_eq!(crap["findings"].as_array().unwrap().len(), 0);
    assert_eq!(report["threshold_overrides"][0]["max_crap"], 50.0);

    write_repo_files(
        repo.path(),
        &[(
            "codeint.json",
            &json!({ "coverage_reports": ["coverage/lcov.info"] }).to_string(),
        )],
    );
    let ratchet = run_codeint_output(repo.path(), &["ratchet", "update"]);
    assert_eq!(ratchet.status.code(), Some(0));

    let text_out = run_codeint_output(repo.path(), &["check", "--format", "text"]);
    assert_eq!(text_out.status.code(), Some(0));
    let text = String::from_utf8(text_out.stdout).expect("utf8");
    assert!(text.contains("CRAP"), "{text}");

    let md_out = run_codeint_output(repo.path(), &["check", "--format", "markdown"]);
    assert_eq!(md_out.status.code(), Some(0));
    let md = String::from_utf8(md_out.stdout).expect("utf8");
    assert!(md.contains("| Production | CRAP |"), "{md}");

    let sarif_out = run_codeint_output(repo.path(), &["check", "--format", "sarif"]);
    assert_eq!(sarif_out.status.code(), Some(0));
    let sarif: Value = serde_json::from_slice(&sarif_out.stdout).expect("sarif json");
    assert!(
        sarif["runs"][0]["results"]
            .as_array()
            .unwrap()
            .iter()
            .any(|result| result["ruleId"] == "crap")
    );

    let toon_out = run_codeint_output(repo.path(), &["check", "--format", "toon"]);
    assert_eq!(toon_out.status.code(), Some(0));
    let toon = String::from_utf8(toon_out.stdout).expect("utf8");
    assert!(toon.contains("crap:"), "{toon}");
}
