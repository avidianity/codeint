use std::fs;
use std::path::Path;

use codeint_report::{ReportSchemaKind, validate_report_json};
use serde_json::Value;

use crate::common::{init_git_repo, run_codeint_output_with_cache};

fn run_json(
    root: &Path,
    cache: Option<&Path>,
    args: &[&str],
    expected_code: i32,
) -> (Value, String) {
    let out = run_codeint_output_with_cache(root, args, cache);
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    assert_eq!(
        out.status.code(),
        Some(expected_code),
        "codeint {args:?} stderr: {stderr}"
    );
    (
        serde_json::from_slice(&out.stdout).expect("valid JSON"),
        stderr,
    )
}

fn check_with_config(root: &Path, config: &str, expected_code: i32) -> (Value, String) {
    fs::write(root.join("codeint.json"), config).expect("write config");
    let (report, stderr) = run_json(root, None, &["check", "--format", "json"], expected_code);
    validate_report_json(ReportSchemaKind::Check, &report).expect("conforms to check schema");
    (report, stderr)
}

fn polyglot_ts_and_dart_repo() -> tempfile::TempDir {
    init_git_repo(&[
        (
            "package.json",
            r#"{"name":"web","dependencies":{"used-npm":"^1.0.0","unused-npm":"^1.0.0"}}"#,
        ),
        (
            "src/app.ts",
            concat!(
                "import { run } from 'used-npm';\n",
                "export function cleanA(x: number): number { return run(x) + 1; }\n",
                "export function cleanB(x: number): number { return x + 2; }\n",
                "export function cleanC(x: number): number { return x + 3; }\n",
                "export function cleanD(x: number): number { return x + 4; }\n",
            ),
        ),
        (
            "pubspec.yaml",
            concat!(
                "name: mobile\n",
                "dependencies:\n",
                "  http: ^1.0.0\n",
                "  unused_dart_pkg: ^1.0.0\n",
            ),
        ),
        (
            "lib/main.dart",
            concat!(
                "import 'package:http/http.dart' as http;\n",
                "int complexDart(int n) {\n",
                "  var total = 0;\n",
                "  if (n > 1) { total += 1; }\n",
                "  if (n > 2) { total += 2; }\n",
                "  if (n > 3) { total += 3; }\n",
                "  if (n > 4) { total += 4; }\n",
                "  if (n > 5) { total += 5; }\n",
                "  if (n > 6) { total += 6; }\n",
                "  if (n > 7) { total += 7; }\n",
                "  if (n > 8) { total += 8; }\n",
                "  if (n > 9) { total += 9; }\n",
                "  if (n > 10) { total += 10; }\n",
                "  if (n > 11) { total += 11; }\n",
                "  return total + http.hashCode;\n",
                "}\n",
            ),
        ),
    ])
}

#[test]
fn check_enforces_language_scoped_budgets_and_dependency_hygiene_controls() {
    let dir = polyglot_ts_and_dart_repo();
    let (report, stderr) = check_with_config(
        dir.path(),
        r#"{
  "dependencies": {
    "languages": {
      "typescript-javascript": { "enabled": false }
    }
  },
  "budgets": {
    "production": { "erosion": 0.99 },
    "languages": {
      "dart": {
        "production": { "erosion": 0.1 },
        "unused_dependencies": 0
      },
      "typescript-javascript": {
        "unused_dependencies": 0
      }
    }
  }
}"#,
        1,
    );

    assert!(
        report["languages"]["dart"]["source_sets"]["production"]["erosion"]["ratio"]
            .as_f64()
            .unwrap()
            > 0.1
    );
    assert!(report["languages"]["typescript-javascript"]["dependencies"].is_null());
    let unused_findings = report["dependencies"]["unused_dependencies"]["findings"]
        .as_array()
        .expect("unused findings");
    assert_eq!(unused_findings.len(), 1);
    assert_eq!(unused_findings[0]["dependency"], "unused_dart_pkg");

    let keys: Vec<(&str, Option<&str>, &str)> = report["over_budget"]
        .as_array()
        .expect("over_budget")
        .iter()
        .map(|entry| {
            (
                entry["language"].as_str().unwrap_or(""),
                entry.get("source_set").and_then(Value::as_str),
                entry["metric"].as_str().unwrap_or(""),
            )
        })
        .collect();
    assert_eq!(
        keys,
        vec![
            ("dart", Some("production"), "erosion"),
            ("dart", None, "unused_dependencies"),
        ]
    );
    assert!(
        stderr.contains("dart production erosion ratio"),
        "stderr: {stderr}"
    );
    assert!(
        stderr.contains("dart unused_dependencies ratio"),
        "stderr: {stderr}"
    );
}

#[test]
fn dependencies_languages_ignore_scopes_allowlist_to_one_plugin() {
    let dir = polyglot_ts_and_dart_repo();
    let (report, stderr) = check_with_config(
        dir.path(),
        r#"{
  "dependencies": {
    "languages": {
      "dart": { "ignore": ["unused_dart_pkg"] }
    }
  },
  "budgets": {
    "languages": {
      "dart": { "unused_dependencies": 0 },
      "typescript-javascript": { "unused_dependencies": 0 }
    }
  }
}"#,
        1,
    );
    let failures = report["over_budget"].as_array().expect("over_budget");
    assert_eq!(failures.len(), 1, "failures: {failures:?}");
    assert_eq!(failures[0]["language"], "typescript-javascript");
    assert_eq!(failures[0]["metric"], "unused_dependencies");
    assert!(
        stderr.contains("typescript-javascript unused_dependencies ratio"),
        "stderr: {stderr}"
    );
}

#[test]
fn diff_enforces_language_scoped_new_file_budgets_and_regression_limits() {
    let dir = polyglot_ts_and_dart_repo();
    let cache = tempfile::TempDir::new().expect("cache");
    fs::write(
        dir.path().join("codeint.json"),
        r#"{
  "new_file_budgets": {
    "languages": {
      "dart": {
        "production": { "erosion": 0 }
      }
    }
  },
  "regression_limits": {
    "production": {
      "erosion": { "ratio_rise": 1, "new_findings": "never" }
    },
    "languages": {
      "dart": {
        "production": {
          "erosion": { "ratio_rise": 0, "new_findings": "any_new_finding" }
        }
      }
    }
  }
}"#,
    )
    .expect("write config");
    fs::write(
        dir.path().join("lib/extra.dart"),
        concat!(
            "int extraComplex(int n) {\n",
            "  var x = 0;\n",
            "  if (n > 1) { x += 1; }\n",
            "  if (n > 2) { x += 2; }\n",
            "  if (n > 3) { x += 3; }\n",
            "  if (n > 4) { x += 4; }\n",
            "  if (n > 5) { x += 5; }\n",
            "  if (n > 6) { x += 6; }\n",
            "  if (n > 7) { x += 7; }\n",
            "  if (n > 8) { x += 8; }\n",
            "  if (n > 9) { x += 9; }\n",
            "  if (n > 10) { x += 10; }\n",
            "  if (n > 11) { x += 11; }\n",
            "  return x;\n",
            "}\n",
        ),
    )
    .expect("write extra.dart");

    let (report, stderr) = run_json(
        dir.path(),
        Some(cache.path()),
        &["diff", "main", "--format", "json"],
        1,
    );
    validate_report_json(ReportSchemaKind::Diff, &report).expect("conforms to diff schema");
    let new_file_failures = report["over_new_file_budget"]
        .as_array()
        .expect("over_new_file_budget");
    assert_eq!(new_file_failures.len(), 1);
    assert_eq!(new_file_failures[0]["language"], "dart");
    assert_eq!(new_file_failures[0]["source_set"], "production");
    assert_eq!(new_file_failures[0]["metric"], "erosion");

    let regressions = report["regressions"].as_array().expect("regressions");
    assert!(
        regressions
            .iter()
            .any(|item| item["language"] == "dart" && item["metric"] == "erosion"),
        "regressions: {regressions:?}"
    );
    assert!(
        stderr.contains("new-file dart production erosion ratio"),
        "stderr: {stderr}"
    );
}

#[test]
fn rejects_unknown_language_plugin_in_scoped_budgets_and_dependencies() {
    let dir = polyglot_ts_and_dart_repo();
    for (config, expected_key) in [
        (
            r#"{ "budgets": { "languages": { "bogus-lang": { "production": { "erosion": 0.1 } } } } }"#,
            "budgets.languages.bogus-lang",
        ),
        (
            r#"{ "dependencies": { "languages": { "bogus-lang": { "enabled": false } } } }"#,
            "dependencies.languages.bogus-lang",
        ),
    ] {
        fs::write(dir.path().join("codeint.json"), config).expect("write config");
        let out = run_codeint_output_with_cache(dir.path(), &["check"], None);
        assert_eq!(out.status.code(), Some(2));
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains(expected_key), "stderr: {stderr}");
    }
}
