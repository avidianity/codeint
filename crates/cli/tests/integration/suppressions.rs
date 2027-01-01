use serde_json::{Value, json};

use crate::common::{init_git_repo, run_codeint_text, write_repo_files};

fn run_json(root: &std::path::Path, args: &[&str], expected_exit: i32) -> Value {
    let (stdout, _) = run_codeint_text(root, args, expected_exit);
    serde_json::from_str(&stdout).expect("valid json report")
}

fn check_json(root: &std::path::Path, expected_exit: i32) -> Value {
    run_json(root, &["check", "--format", "json", "--all"], expected_exit)
}

fn diff_head_json(root: &std::path::Path, expected_exit: i32) -> Value {
    run_json(
        root,
        &["diff", "HEAD", "--format", "json", "--all"],
        expected_exit,
    )
}

fn mutation_report(entries: &[(&str, &str, &str, &str, u32, u32, u32)]) -> String {
    let mut files = serde_json::Map::new();
    for &(path, id, mutator, status, line, start_col, end_col) in entries {
        files.insert(
            path.to_owned(),
            json!({
                "language": "typescript",
                "mutants": [{
                    "id": id,
                    "mutatorName": mutator,
                    "status": status,
                    "location": {
                        "start": { "line": line, "column": start_col },
                        "end": { "line": line, "column": end_col }
                    }
                }]
            }),
        );
    }
    json!({ "schemaVersion": "1", "files": files }).to_string()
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
    let bat = "REM codeint-ignore-file missing-setlocal -- caller environment script\n@echo off\nset APP_ENV=prod\n";
    let cmd = ":: codeint-ignore-file redundant-echo-off -- legacy wrapper\n@echo off\nsetlocal\n@echo off\n";
    let ps1 =
        "# codeint-ignore-file invoke-expression -- controlled launcher\nInvoke-Expression $cmd\n";
    let psm1 = "<# codeint-ignore-file null-comparison-on-right -- legacy helper #>\nfunction Test-Legacy($v) {\n    if ($v -eq $null) { return 0 }\n    return 1\n}\n";

    let repo = init_git_repo(&[
        ("app/sign.py", py),
        ("db/audit.sql", sql),
        ("src/sign.ts", ts_block),
        ("src/Sign.vue", vue),
        ("scripts/env.bat", bat),
        ("scripts/wrap.cmd", cmd),
        ("scripts/launch.ps1", ps1),
        ("scripts/Legacy.psm1", psm1),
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
    assert_eq!(entries.len(), 8);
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

#[test]
fn new_file_suppressions_apply_to_test_gap_crap_and_mutation_gap() {
    let config = json!({
        "coverage_reports": ["coverage/lcov.info"],
        "mutation_reports": ["reports/mutation.json"],
        "diff_checks": {
            "added_suppressions": false
        },
        "budgets": {
            "production": {
                "test_gap": 0,
                "crap": 0,
                "mutation_gap": 0
            }
        },
        "new_file_budgets": {
            "production": {
                "test_gap": 0,
                "crap": 0,
                "mutation_gap": 0
            }
        }
    })
    .to_string();
    let base_ts = "export function base(x: number): number {\n  return x + 1;\n}\n";
    let base_lcov = "SF:src/base.ts\nDA:1,1\nDA:2,1\nend_of_record\n";
    let base_mutation = mutation_report(&[(
        "src/base.ts",
        "1",
        "ArithmeticOperator",
        "Killed",
        2,
        10,
        15,
    )]);

    let repo = init_git_repo(&[
        ("codeint.json", &config),
        ("src/base.ts", base_ts),
        ("coverage/lcov.info", base_lcov),
        ("reports/mutation.json", &base_mutation),
    ]);

    let new_ts = concat!(
        "// codeint-ignore-file test_gap -- generated adapter\n",
        "// codeint-ignore-file crap -- generated adapter\n",
        "// codeint-ignore-file mutation_gap -- generated adapter\n",
        "export function risky(a: number, b: number, c: number, d: number, e: number): number {\n",
        "  if (a > 0 && b > 0 && c > 0) {\n",
        "    return a + b + c;\n",
        "  }\n",
        "  if (d < 0 || e < 0) {\n",
        "    return -1;\n",
        "  }\n",
        "  return 0;\n",
        "}\n",
    );
    let updated_lcov = concat!(
        "SF:src/base.ts\nDA:1,1\nDA:2,1\nend_of_record\n",
        "SF:src/new_file.ts\nDA:4,0\nDA:5,0\nDA:6,0\nDA:8,0\nDA:9,0\nDA:11,0\nend_of_record\n",
    );
    let updated_mutation = mutation_report(&[
        (
            "src/base.ts",
            "1",
            "ArithmeticOperator",
            "Killed",
            2,
            10,
            15,
        ),
        (
            "src/new_file.ts",
            "2",
            "ConditionalExpression",
            "Survived",
            5,
            7,
            20,
        ),
    ]);
    write_repo_files(
        repo.path(),
        &[
            ("src/new_file.ts", new_ts),
            ("coverage/lcov.info", updated_lcov),
            ("reports/mutation.json", &updated_mutation),
        ],
    );

    let checked = check_json(repo.path(), 0);
    let prod = &checked["source_sets"]["production"];
    assert_eq!(prod["test_gap"]["ratio"].as_f64(), Some(0.0));
    assert_eq!(prod["crap"]["ratio"].as_f64(), Some(0.0));
    assert_eq!(prod["mutation_gap"]["ratio"].as_f64(), Some(0.0));

    let diff_report = diff_head_json(repo.path(), 0);
    assert!(diff_report.get("over_new_file_budget").is_none());
}

#[test]
fn per_file_diff_ignores_growth_of_suppressed_function() {
    let config = json!({
        "function_size": {
            "max_source_lines": 5
        },
        "regression_limits": {
            "per_file": true,
            "function_size": {
                "ratio_rise": 0
            }
        }
    })
    .to_string();
    let initial = concat!(
        "// codeint-ignore-next-line function_size -- legacy parser\n",
        "export function parse(x: number): number {\n",
        "  const a = x + 1;\n",
        "  const b = a + 1;\n",
        "  const c = b + 1;\n",
        "  const d = c + 1;\n",
        "  return d;\n",
        "}\n",
    );
    let grown = concat!(
        "// codeint-ignore-next-line function_size -- legacy parser\n",
        "export function parse(x: number): number {\n",
        "  const a = x + 1;\n",
        "  const b = a + 1;\n",
        "  const c = b + 1;\n",
        "  const d = c + 1;\n",
        "  const e = d + 1;\n",
        "  const f = e + 1;\n",
        "  const g = f + 1;\n",
        "  const h = g + 1;\n",
        "  return h;\n",
        "}\n",
    );
    let repo = init_git_repo(&[("codeint.json", &config), ("src/legacy.ts", initial)]);
    write_repo_files(repo.path(), &[("src/legacy.ts", grown)]);

    let diff_report = diff_head_json(repo.path(), 0);
    assert!(diff_report.get("regressions").is_none());
}

#[test]
fn shared_line_v011_baseline_survives_check_and_migrates_on_baseline_update() {
    let shared_js = concat!(
        "export function legacy(n) {\n",
        "  if (n === 1) return 1;\n",
        "  if (n === 2) return 2;\n",
        "  if (n === 3) return 3;\n",
        "  if (n === 4) return 4;\n",
        "  if (n === 5) return 5;\n",
        "  if (n === 6) return 6;\n",
        "  if (n === 7) return 7;\n",
        "  if (n === 8) return 8;\n",
        "  if (n === 9) return 9;\n",
        "  if (n === 10) return 10;\n",
        "  if (n === 11) return 11;\n",
        "  return 0;\n",
        "} export function clean() { return 1; }\n",
    );
    let ts = codeint_plugin_host::built_in_language_plugin("typescript-javascript")
        .expect("typescript-javascript plugin");
    let path = codeint_model::RepoPath::new("src/shared.js").expect("valid path");
    let file_model = ts.plugin.lower(&path, shared_js, None).expect("lower");
    let mut legacy_model = codeint_model::CodeModel::default();
    legacy_model.files.push(codeint_model::SourceFile {
        path,
        model: file_model,
    });
    let sets = legacy_model.into_source_sets();
    let legacy_erosion =
        codeint_metrics::Erosion::measure(sets.get(codeint_model::SourceSet::Production));
    let legacy_finding = &legacy_erosion.eroded_functions()[0];
    let legacy_id = legacy_finding.id.to_string();
    let legacy_anchor = codeint_config::FindingAnchor::from_hashes(
        legacy_id.clone(),
        legacy_finding.context.content_hash,
        legacy_finding.context.before,
        legacy_finding.context.after,
        legacy_finding.context.line,
    )
    .with_body_and_paths(
        Some(legacy_finding.context.body_hash),
        vec!["src/shared.js".to_owned()],
    );
    let baseline_json = json!({
        "schema_version": 2,
        "source_sets": {
            "production": {
                "erosion": {
                    "metric_version": codeint_model::Metric::Erosion.version(),
                    "findings": [legacy_anchor]
                }
            }
        }
    })
    .to_string();
    let config = json!({
        "budgets": {
            "production": {
                "erosion": 0
            }
        }
    })
    .to_string();

    let repo = init_git_repo(&[
        ("codeint.json", &config),
        ("src/shared.js", shared_js),
        (".codeint/baseline.json", &baseline_json),
    ]);

    let checked = check_json(repo.path(), 0);
    let erosion = &checked["source_sets"]["production"]["erosion"];
    assert_eq!(erosion["findings"].as_array().map(Vec::len), Some(0));
    assert_eq!(erosion["baselined_findings"].as_u64(), Some(1));

    let (update_stdout, _) =
        run_codeint_text(repo.path(), &["baseline", "update", "--format", "json"], 0);
    let update: Value = serde_json::from_str(&update_stdout).expect("valid update json");
    assert_eq!(update["removed"].as_u64(), Some(0));
    assert_eq!(update["skipped_new"].as_u64(), Some(0));

    let migrated_text =
        std::fs::read_to_string(repo.path().join(".codeint/baseline.json")).expect("read baseline");
    let migrated: Value = serde_json::from_str(&migrated_text).expect("valid migrated baseline");
    let migrated_findings = migrated["source_sets"]["production"]["erosion"]["findings"]
        .as_array()
        .expect("erosion findings");
    assert_eq!(migrated_findings.len(), 1);
    let migrated_id = migrated_findings[0]["id"].as_str().expect("migrated id");
    assert_ne!(migrated_id, legacy_id);

    let rechecked = check_json(repo.path(), 0);
    assert_eq!(
        rechecked["source_sets"]["production"]["erosion"]["baselined_findings"].as_u64(),
        Some(1)
    );
}

#[test]
fn path_aware_suppressions_work_after_rust_js_css_and_go_tokens() {
    let rust_attr = concat!(
        "#[cfg(not(test))] // codeint-ignore-file else-after-return -- attribute on line\n",
        "pub fn sign(v: i32) -> &'static str {\n",
        "    if v < 0 {\n",
        "        return \"neg\";\n",
        "    } else {\n",
        "        return \"pos\";\n",
        "    }\n",
        "}\n",
    );
    let rust_lifetime = concat!(
        "pub fn pick<'a>(v: i32, a: &'a str, b: &'a str) -> &'a str { // codeint-ignore-file else-after-return -- don't split\n",
        "    if v < 0 {\n",
        "        return a;\n",
        "    } else {\n",
        "        return b;\n",
        "    }\n",
        "}\n",
    );
    let ts_private = concat!(
        "export class Counter {\n",
        "  #count = 0; // codeint-ignore-file else-after-return -- private field\n",
        "  step(v: number): number {\n",
        "    if (v < 0) {\n",
        "      return this.#count;\n",
        "    } else {\n",
        "      return v;\n",
        "    }\n",
        "  }\n",
        "}\n",
    );
    let ts_decrement = concat!(
        "export function step(v: number): number {\n",
        "  let i = v;\n",
        "  i--; // codeint-ignore-file else-after-return -- decrement\n",
        "  if (i < 0) {\n",
        "    return 0;\n",
        "  } else {\n",
        "    return i;\n",
        "  }\n",
        "}\n",
    );
    let css = concat!(
        ".a {\n",
        "  color: #fff; /* codeint-ignore-next-line important-override -- hex color */\n",
        "  background: #000 !important;\n",
        "}\n",
        ":root {\n",
        "  --gap: 4px; /* codeint-ignore-next-line important-override -- custom property */\n",
        "  margin: 0 !important;\n",
        "}\n",
    );
    let go = concat!(
        "package sample\n",
        "func Pick(v int) string {\n",
        "\troot := `C:\\`\n",
        "\t// codeint-ignore-file else-after-return -- after backslash raw string\n",
        "\tif v < 0 {\n",
        "\t\treturn root\n",
        "\t} else {\n",
        "\t\treturn \"ok\"\n",
        "\t}\n",
        "}\n",
    );

    let repo = init_git_repo(&[
        ("src/attr.rs", rust_attr),
        ("src/lifetime.rs", rust_lifetime),
        ("src/private.ts", ts_private),
        ("src/decrement.ts", ts_decrement),
        ("styles/app.css", css),
        ("pkg/pick.go", go),
    ]);
    let report = check_json(repo.path(), 0);
    let verbosity = &report["source_sets"]["production"]["verbosity"];
    assert_eq!(
        verbosity["findings"].as_array().map(Vec::len),
        Some(0),
        "expected path-aware suppressions to silence all verbosity findings: {report}"
    );
    assert!(
        report["suppressions"].get("stale").is_none(),
        "expected zero stale suppressions, got: {}",
        report["suppressions"]
    );
    let entries = report["suppressions"]["entries"]
        .as_array()
        .expect("suppression entries");
    assert_eq!(
        entries.len(),
        7,
        "expected 7 active suppressions: {entries:?}"
    );
    for expected_path in [
        "src/attr.rs",
        "src/lifetime.rs",
        "src/private.ts",
        "src/decrement.ts",
        "styles/app.css",
        "pkg/pick.go",
    ] {
        assert!(
            entries
                .iter()
                .any(|entry| entry["path"].as_str() == Some(expected_path)),
            "expected suppression entry for {expected_path}, got: {entries:?}"
        );
    }

    write_repo_files(
        repo.path(),
        &[(
            "pkg/pick.go",
            concat!(
                "package sample\n",
                "func Pick(v int) string {\n",
                "\troot := `C:\\`\n",
                "\t// codeint-ignore-file else-after-return -- after backslash raw string\n",
                "\t// codeint-ignore-file erosion -- newly added suppression\n",
                "\tif v < 0 {\n",
                "\t\treturn root\n",
                "\t} else {\n",
                "\t\treturn \"ok\"\n",
                "\t}\n",
                "}\n",
            ),
        )],
    );
    let diff = diff_head_json(repo.path(), 1);
    let added = diff["diff_checks"]["added_suppressions"]["findings"]
        .as_array()
        .expect("added_suppressions findings");
    assert!(
        added.iter().any(|finding| {
            finding["path"].as_str() == Some("pkg/pick.go")
                && finding["line"].as_u64() == Some(5)
                && finding["kind"].as_str() == Some("codeint_ignore")
        }),
        "expected diff_checks to detect added suppression after Go backslash raw string: {added:?}"
    );
}
