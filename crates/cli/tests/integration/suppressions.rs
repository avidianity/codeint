use serde_json::Value;

use crate::common::{init_git_repo, run_codeint_text};

fn check_json(root: &std::path::Path, expected_exit: i32) -> Value {
    let (stdout, _) =
        run_codeint_text(root, &["check", "--format", "json", "--all"], expected_exit);
    serde_json::from_str(&stdout).expect("valid json report")
}

#[test]
fn next_line_suppression_excludes_finding_from_ratio_and_budget() {
    let unsuppressed = r#"export function sign(value: number): string {
  if (value < 0) {
    return "negative";
  } else {
    return "positive";
  }
}
"#;
    let suppressed = r#"export function sign(value: number): string {
  if (value < 0) {
    return "negative";
  // codeint-ignore-next-line else-after-return -- clearer symmetry
  } else {
    return "positive";
  }
}
"#;
    let config = "budgets:\n  production:\n    verbosity: 0\n";

    let failing_repo = init_git_repo(&[("codeint.yaml", config), ("src/sign.ts", unsuppressed)]);
    let failing = check_json(failing_repo.path(), 1);
    assert_eq!(failing["over_budget"].as_array().map(Vec::len), Some(1));
    assert!(failing.get("suppressions").is_none());

    let passing_repo = init_git_repo(&[("codeint.yaml", config), ("src/sign.ts", suppressed)]);
    let passing = check_json(passing_repo.path(), 0);
    assert_eq!(passing["over_budget"].as_array().map(Vec::len), None);
    let verbosity = &passing["source_sets"]["production"]["verbosity"];
    assert_eq!(verbosity["ratio"].as_f64(), Some(0.0));
    assert_eq!(verbosity["findings"].as_array().map(Vec::len), Some(0));
    assert_eq!(verbosity["suppressed_findings"].as_u64(), Some(1));

    let suppressions = &passing["suppressions"];
    assert_eq!(suppressions["suppressed_findings"].as_u64(), Some(1));
    let entries = suppressions["entries"].as_array().expect("entries array");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["path"].as_str(), Some("src/sign.ts"));
    assert_eq!(entries[0]["line"].as_u64(), Some(4));
    assert_eq!(entries[0]["kind"].as_str(), Some("next_line"));
    assert_eq!(entries[0]["target"].as_str(), Some("else-after-return"));
    assert_eq!(entries[0]["reason"].as_str(), Some("clearer symmetry"));
    assert_eq!(entries[0]["matched_findings"].as_u64(), Some(1));
    assert!(suppressions.get("stale").is_none());
}

#[test]
fn file_suppression_works_across_comment_syntaxes() {
    let py = "# codeint-ignore-file verbosity -- legacy helper\ndef sign(v):\n    if v < 0:\n        return 'neg'\n    else:\n        return 'pos'\n";
    let sql = "-- codeint-ignore-file select-star -- audit view\nSELECT * FROM orders AS o WHERE o.id = 1;\n";
    let ts_block = "/* codeint-ignore-file else-after-return -- generated style */\nexport function sign(v: number): string {\n  if (v < 0) {\n    return 'neg';\n  } else {\n    return 'pos';\n  }\n}\n";
    let vue = "<!-- codeint-ignore-file else-after-return -- vue template -->\n<script lang=\"ts\">\nexport function check(v: number): string {\n  if (v < 0) {\n    return 'neg';\n  } else {\n    return 'pos';\n  }\n}\n</script>\n";

    let repo = init_git_repo(&[
        ("app/sign.py", py),
        ("db/audit.sql", sql),
        ("src/sign.ts", ts_block),
        ("src/Sign.vue", vue),
    ]);
    let report = check_json(repo.path(), 0);
    let prod = &report["source_sets"]["production"];
    assert_eq!(
        prod["verbosity"]["findings"].as_array().map(Vec::len),
        Some(0)
    );
    assert_eq!(
        prod["hazards"]["findings"].as_array().map(Vec::len),
        Some(0)
    );
    let entries = report["suppressions"]["entries"]
        .as_array()
        .expect("suppression entries");
    assert_eq!(entries.len(), 4);
    assert!(report["suppressions"].get("stale").is_none());
}

#[test]
fn require_reason_rejects_reasonless_suppression_and_reports_stale() {
    let code = r#"export function sign(value: number): string {
  if (value < 0) {
    return "negative";
  // codeint-ignore-next-line else-after-return
  } else {
    return "positive";
  }
}
"#;
    let config = "suppressions:\n  require_reason: true\n";
    let repo = init_git_repo(&[("codeint.yaml", config), ("src/sign.ts", code)]);
    let report = check_json(repo.path(), 0);

    let verbosity = &report["source_sets"]["production"]["verbosity"];
    assert_eq!(verbosity["findings"].as_array().map(Vec::len), Some(1));
    assert!(verbosity.get("suppressed_findings").is_none());

    let stale = report["suppressions"]["stale"]
        .as_array()
        .expect("stale findings");
    assert_eq!(stale.len(), 1);
    assert_eq!(stale[0]["path"].as_str(), Some("src/sign.ts"));
    assert_eq!(stale[0]["line"].as_u64(), Some(4));
    assert_eq!(stale[0]["status"].as_str(), Some("missing_reason"));
    assert_eq!(stale[0]["target"].as_str(), Some("else-after-return"));
    assert!(stale[0]["id"].as_str().is_some_and(|id| !id.is_empty()));
}

#[test]
fn unused_suppression_is_reported_as_stale_finding() {
    let code = r#"// codeint-ignore-next-line else-after-return -- no longer needed
export function clean(value: number): string {
  if (value < 0) {
    return "negative";
  }
  return "positive";
}
"#;
    let repo = init_git_repo(&[("src/clean.ts", code)]);
    let report = check_json(repo.path(), 0);
    let stale = report["suppressions"]["stale"]
        .as_array()
        .expect("stale findings");
    assert_eq!(stale.len(), 1);
    assert_eq!(stale[0]["path"].as_str(), Some("src/clean.ts"));
    assert_eq!(stale[0]["line"].as_u64(), Some(1));
    assert_eq!(stale[0]["status"].as_str(), Some("unused"));
    assert_eq!(stale[0]["reason"].as_str(), Some("no longer needed"));
}

#[test]
fn suppressed_hazard_never_leaks_source_text_and_validates_all_formats() {
    let secret = "SUPER_SECRET_TOKEN_987654321";
    let sql = format!(
        "-- codeint-ignore-next-line plain-text-secret -- test fixture credential\nINSERT INTO accounts (id, password) VALUES (1, '{secret}');\n"
    );
    let repo = init_git_repo(&[("db/seed.sql", &sql)]);

    for format in ["json", "toon", "text", "markdown", "sarif"] {
        let (stdout, _) = run_codeint_text(repo.path(), &["check", "--format", format, "--all"], 0);
        assert!(
            !stdout.contains(secret),
            "format {format} leaked hazard source text"
        );
        if format != "sarif" {
            assert!(
                stdout.contains("test fixture credential"),
                "format {format} should show suppression reason"
            );
        }
        if format == "json" {
            let saved = codeint::SavedReport::from_json(&stdout).expect("round-trip SavedReport");
            let re_rendered = saved
                .render(codeint::ReportRenderFormat::Json)
                .expect("re-render json");
            assert!(re_rendered.contains("test fixture credential"));
            assert!(!re_rendered.contains(secret));
            let parsed: Value = serde_json::from_str(&stdout).expect("valid json");
            codeint_report::validate_report_json(codeint_report::ReportSchemaKind::Check, &parsed)
                .expect("json matches check schema");
        }
    }
}

#[test]
fn stacked_next_line_suppressions_silence_erosion_and_cognitive_complexity() {
    let code = r#"// codeint-ignore-next-line erosion -- legacy state machine
// codeint-ignore-next-line cognitive_complexity -- legacy state machine
export function classify(a: number, b: number, c: number, d: number, e: number): number {
  let score = 0;
  if (a > 0) {
    if (b > 0) {
      if (c > 0) {
        score += 1;
      } else if (d > 0) {
        score += 2;
      } else if (e > 0) {
        score += 3;
      }
    } else if (c > 1) {
      score += 4;
    } else if (d > 1) {
      score += 5;
    }
  } else if (b > 2) {
    if (c > 2) {
      if (d > 2) {
        score += 6;
      } else if (e > 2) {
        score += 7;
      }
    } else if (e > 3) {
      score += 8;
    }
  } else if (c > 3) {
    score += 9;
  } else if (d > 3) {
    score += 10;
  } else if (e > 3) {
    score += 11;
  }
  return score;
}
"#;
    let config = "budgets:\n  production:\n    erosion: 0\n    cognitive_complexity: 0\n";
    let repo = init_git_repo(&[("codeint.yaml", config), ("src/classify.ts", code)]);
    let report = check_json(repo.path(), 0);
    let prod = &report["source_sets"]["production"];
    assert_eq!(prod["erosion"]["ratio"].as_f64(), Some(0.0));
    assert_eq!(prod["erosion"]["suppressed_findings"].as_u64(), Some(1));
    assert_eq!(prod["cognitive_complexity"]["ratio"].as_f64(), Some(0.0));
    assert_eq!(
        prod["cognitive_complexity"]["suppressed_findings"].as_u64(),
        Some(1)
    );
    assert_eq!(
        report["suppressions"]["suppressed_findings"].as_u64(),
        Some(2)
    );
    assert!(report["suppressions"].get("stale").is_none());
}

#[test]
fn stale_suppression_emits_sarif_warning_result() {
    let code = "// codeint-ignore-next-line erosion -- stale\nexport const ok = 1;\n";
    let repo = init_git_repo(&[("src/ok.ts", code)]);
    let (stdout, _) = run_codeint_text(repo.path(), &["check", "--format", "sarif"], 0);
    let sarif: Value = serde_json::from_str(&stdout).expect("valid sarif");
    let results = sarif["runs"][0]["results"]
        .as_array()
        .expect("sarif results");
    let stale = results
        .iter()
        .find(|result| result["ruleId"].as_str() == Some("stale_suppression"))
        .expect("stale_suppression SARIF result");
    assert_eq!(stale["level"].as_str(), Some("warning"));
    assert_eq!(
        stale["locations"][0]["physicalLocation"]["artifactLocation"]["uri"].as_str(),
        Some("src/ok.ts")
    );
    assert_eq!(
        stale["locations"][0]["physicalLocation"]["region"]["startLine"].as_u64(),
        Some(1)
    );
    assert!(
        stale["partialFingerprints"]["codeintFindingId"]
            .as_str()
            .is_some_and(|id| id.len() == 16)
    );
}
