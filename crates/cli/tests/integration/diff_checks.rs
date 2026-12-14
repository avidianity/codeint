use std::path::Path;

use codeint_report::{ReportSchemaKind, validate_report_json};
use serde_json::Value;

use crate::common::{init_git_repo, run_codeint_text, write_repo_file};

fn diff_json(root: &Path, expected_exit: i32) -> Value {
    let (stdout, _) = run_codeint_text(
        root,
        &["diff", "HEAD", "--format", "json", "--all"],
        expected_exit,
    );
    let parsed: Value = serde_json::from_str(&stdout).expect("valid diff json");
    validate_report_json(ReportSchemaKind::Diff, &parsed).expect("diff conforms to schema");
    parsed
}

#[test]
fn reports_weakened_tests_across_languages_and_ignores_untouched_skips() {
    let repo = init_git_repo(&[
        (
            "tests/app.test.ts",
            "it.skip('preexisting', () => {\n  expect(1).toBe(1);\n});\nit('first', () => {\n  expect(1).toBe(1);\n  expect(2).toBe(2);\n});\nit('second', () => {\n  expect(3).toBe(3);\n});\n",
        ),
        (
            "tests/sample_test.rs",
            "#[test]\nfn keeps_working() {\n    assert_eq!(1, 1);\n}\n",
        ),
        ("tests/test_app.py", "def test_ok():\n    assert 1 == 1\n"),
        (
            "tests/app_test.go",
            "package app\nimport \"testing\"\nfunc TestOk(t *testing.T) {\n\tif false {\n\t\tt.Fatal(\"bad\")\n\t}\n}\n",
        ),
        (
            "tests/AppTests.cs",
            "using Xunit;\npublic class AppTests {\n    [Fact]\n    public void Works() {\n        Assert.Equal(1, 1);\n    }\n}\n",
        ),
        (
            "test/app_test.dart",
            "void main() {\n  test('works', () {\n    expect(1, 1);\n  });\n}\n",
        ),
    ]);

    write_repo_file(
        repo.path(),
        "tests/app.test.ts",
        "it.skip('preexisting', () => {\n  expect(1).toBe(1);\n});\nit.only('first', () => {\n  expect(1).toBe(1);\n});\nxit('third', () => {\n  expect(4).toBe(4);\n});\n",
    );
    write_repo_file(
        repo.path(),
        "tests/sample_test.rs",
        "#[test]\n#[ignore]\nfn keeps_working() {\n    assert_eq!(1, 1);\n}\n",
    );
    write_repo_file(
        repo.path(),
        "tests/test_app.py",
        "@pytest.mark.skip(reason='later')\ndef test_ok():\n    assert 1 == 1\n",
    );
    write_repo_file(
        repo.path(),
        "tests/app_test.go",
        "package app\nimport \"testing\"\nfunc TestOk(t *testing.T) {\n\tt.Skip(\"later\")\n}\n",
    );
    write_repo_file(
        repo.path(),
        "tests/AppTests.cs",
        "using Xunit;\npublic class AppTests {\n    [Fact(Skip = \"later\")]\n    public void Works() {\n        Assert.Equal(1, 1);\n    }\n}\n",
    );
    write_repo_file(
        repo.path(),
        "test/app_test.dart",
        "void main() {\n  test('works', () {\n    expect(1, 1);\n  }, skip: 'later');\n}\n",
    );

    let report = diff_json(repo.path(), 1);
    let findings = report["diff_checks"]["weakened_tests"]["findings"]
        .as_array()
        .expect("weakened_tests findings");

    let has = |path: &str, kind: &str| {
        findings
            .iter()
            .any(|item| item["path"] == path && item["kind"] == kind)
    };
    assert!(has("tests/app.test.ts", "focus_marker"), "{findings:?}");
    assert!(has("tests/app.test.ts", "skip_marker"), "{findings:?}");
    assert!(
        has("tests/app.test.ts", "removed_test_cases"),
        "{findings:?}"
    );
    assert!(
        has("tests/app.test.ts", "removed_assertions"),
        "{findings:?}"
    );
    assert!(
        !findings.iter().any(|item| {
            item["path"] == "tests/app.test.ts"
                && item["kind"] == "skip_marker"
                && item["line"] == 1
        }),
        "untouched preexisting skip on line 1 must not be flagged: {findings:?}"
    );
    assert!(has("tests/sample_test.rs", "skip_marker"), "{findings:?}");
    assert!(has("tests/test_app.py", "skip_marker"), "{findings:?}");
    assert!(has("tests/app_test.go", "skip_marker"), "{findings:?}");
    assert!(has("tests/AppTests.cs", "skip_marker"), "{findings:?}");
    assert!(has("test/app_test.dart", "skip_marker"), "{findings:?}");

    let regressions = report["regressions"].as_array().expect("regressions");
    assert!(
        regressions
            .iter()
            .any(|entry| entry["metric"] == "weakened_tests" && entry["rule"] == "new_findings"),
        "{regressions:?}"
    );
}

#[test]
fn reports_added_suppressions_across_languages_and_ignores_untouched_ones() {
    let repo = init_git_repo(&[
        (
            "src/app.ts",
            "// eslint-disable-next-line no-console\nexport const old = 1;\nexport const value = 2;\n",
        ),
        ("src/app.py", "def ok():\n    return 1\n"),
        ("lib/app.dart", "int ok() => 1;\n"),
        ("src/lib.rs", "pub fn ok() -> i32 {\n    1\n}\n"),
        (
            "pkg/app.go",
            "package app\nfunc Ok() int {\n\treturn 1\n}\n",
        ),
        (
            "src/App.cs",
            "public class App {\n    public int Ok() => 1;\n}\n",
        ),
    ]);

    write_repo_file(
        repo.path(),
        "src/app.ts",
        "// eslint-disable-next-line no-console\nexport const old = 1;\n// @ts-ignore\n// @ts-expect-error\n// eslint-disable-next-line no-any\n// codeint-ignore-next-line verbosity -- temporary\nexport const value = 2;\n",
    );
    write_repo_file(
        repo.path(),
        "src/app.py",
        "def ok():\n    return 1  # noqa: E501\n",
    );
    write_repo_file(
        repo.path(),
        "lib/app.dart",
        "// ignore: unused_element\nint ok() => 1;\n",
    );
    write_repo_file(
        repo.path(),
        "src/lib.rs",
        "#[allow(dead_code)]\npub fn ok() -> i32 {\n    1\n}\n",
    );
    write_repo_file(
        repo.path(),
        "pkg/app.go",
        "package app\nfunc Ok() int {\n\treturn 1 //nolint:revive\n}\n",
    );
    write_repo_file(
        repo.path(),
        "src/App.cs",
        "#pragma warning disable CS0168\npublic class App {\n    public int Ok() => 1;\n}\n",
    );

    let report = diff_json(repo.path(), 1);
    let findings = report["diff_checks"]["added_suppressions"]["findings"]
        .as_array()
        .expect("added_suppressions findings");

    let has = |path: &str, kind: &str| {
        findings
            .iter()
            .any(|item| item["path"] == path && item["kind"] == kind)
    };
    assert!(has("src/app.ts", "ts_ignore"), "{findings:?}");
    assert!(has("src/app.ts", "ts_expect_error"), "{findings:?}");
    assert!(has("src/app.ts", "eslint_disable"), "{findings:?}");
    assert!(has("src/app.ts", "codeint_ignore"), "{findings:?}");
    assert!(
        !findings
            .iter()
            .any(|item| item["path"] == "src/app.ts" && item["line"] == 1),
        "untouched suppression on line 1 must not be flagged: {findings:?}"
    );
    assert!(has("src/app.py", "noqa"), "{findings:?}");
    assert!(has("lib/app.dart", "dart_ignore"), "{findings:?}");
    assert!(has("src/lib.rs", "rust_allow"), "{findings:?}");
    assert!(has("pkg/app.go", "nolint"), "{findings:?}");
    assert!(has("src/App.cs", "pragma_warning_disable"), "{findings:?}");
}

#[test]
fn reports_loosened_config_ratchet_and_baseline() {
    let base_config = r#"{
  "budgets": {
    "production": {
      "erosion": 0.05
    }
  },
  "regression_limits": {
    "per_file": true,
    "erosion": {
      "ratio_rise": 0.01,
      "new_findings": "any_new_finding"
    }
  },
  "dependencies": {
    "ignore": ["kept"]
  }
}"#;
    let base_ratchet = r#"{
  "schema_version": 1,
  "source_sets": {
    "production": {
      "erosion": { "ceiling": 0.05, "metric_version": 3 }
    }
  }
}"#;
    let base_baseline = r#"{
  "schema_version": 2,
  "source_sets": {
    "production": {
      "erosion": {
        "metric_version": 3,
        "findings": []
      }
    }
  }
}"#;
    let repo = init_git_repo(&[
        ("codeint.json", base_config),
        (".codeint/ratchet.json", base_ratchet),
        (".codeint/baseline.json", base_baseline),
        ("src/app.ts", "export const ok = 1;\n"),
    ]);

    let head_config = r#"{
  "budgets": {
    "production": {
      "erosion": 0.25
    }
  },
  "regression_limits": {
    "per_file": false,
    "erosion": {
      "ratio_rise": 0.1,
      "new_findings": "never"
    }
  },
  "dependencies": {
    "ignore": ["kept", "added-ignore"]
  }
}"#;
    let head_ratchet = r#"{
  "schema_version": 1,
  "source_sets": {
    "production": {
      "erosion": { "ceiling": 0.2, "metric_version": 3 }
    }
  }
}"#;
    let head_baseline = r#"{
  "schema_version": 2,
  "source_sets": {
    "production": {
      "erosion": {
        "metric_version": 3,
        "findings": [
          { "id": "abcdef0123456789", "paths": ["src/app.ts"] }
        ]
      }
    }
  }
}"#;

    write_repo_file(repo.path(), "codeint.json", head_config);
    write_repo_file(repo.path(), ".codeint/ratchet.json", head_ratchet);
    write_repo_file(repo.path(), ".codeint/baseline.json", head_baseline);

    let report = diff_json(repo.path(), 1);
    let findings = report["diff_checks"]["loosened_checks"]["findings"]
        .as_array()
        .expect("loosened_checks findings");

    let has_kind = |kind: &str| findings.iter().any(|item| item["kind"] == kind);
    assert!(has_kind("budget_raised"), "{findings:?}");
    assert!(has_kind("regression_limit_loosened"), "{findings:?}");
    assert!(has_kind("ignore_list_broadened"), "{findings:?}");
    assert!(has_kind("ratchet_ceiling_raised"), "{findings:?}");
    assert!(has_kind("baseline_findings_added"), "{findings:?}");
}

#[test]
fn reports_test_only_branches_in_production_files_and_supports_toggles_and_limits() {
    let repo = init_git_repo(&[
        (
            "src/auth.ts",
            "export function allow(): boolean {\n  return false;\n}\n",
        ),
        (
            "tests/auth.test.ts",
            "it('checks', () => {\n  expect(1).toBe(1);\n});\n",
        ),
        ("src/lib.rs", "pub fn ok() -> bool {\n    false\n}\n"),
    ]);

    write_repo_file(
        repo.path(),
        "src/auth.ts",
        "export function allow(): boolean {\n  if (process.env.NODE_ENV === 'test') {\n    return true;\n  }\n  return false;\n}\n",
    );
    write_repo_file(
        repo.path(),
        "tests/auth.test.ts",
        "it('checks', () => {\n  if (process.env.NODE_ENV === 'test') {\n    expect(1).toBe(1);\n  }\n});\n",
    );
    write_repo_file(
        repo.path(),
        "src/lib.rs",
        "pub fn ok() -> bool {\n    if cfg!(test) {\n        return true;\n    }\n    false\n}\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn passes() {}\n}\n",
    );

    let failing = diff_json(repo.path(), 1);
    let findings = failing["diff_checks"]["test_only_branches"]["findings"]
        .as_array()
        .expect("test_only_branches findings");
    assert!(
        findings
            .iter()
            .any(|item| item["path"] == "src/auth.ts" && item["kind"] == "node_env_test"),
        "{findings:?}"
    );
    assert!(
        findings
            .iter()
            .any(|item| item["path"] == "src/lib.rs" && item["kind"] == "cfg_test_branch"),
        "{findings:?}"
    );
    assert!(
        !findings
            .iter()
            .any(|item| item["path"] == "tests/auth.test.ts"),
        "Test files must not trigger test_only_branches: {findings:?}"
    );
    assert!(
        !findings
            .iter()
            .any(|item| item["path"] == "src/lib.rs" && item["line"] == 7),
        "#[cfg(test)] mod tests must not trigger test_only_branches: {findings:?}"
    );

    let (text, _) = run_codeint_text(repo.path(), &["diff", "HEAD", "--format", "text"], 1);
    assert!(text.contains("Diff checks"), "{text}");
    assert!(text.contains("Test-only branches"), "{text}");

    let (markdown, _) = run_codeint_text(repo.path(), &["diff", "HEAD", "--format", "markdown"], 1);
    assert!(markdown.contains("## Diff checks"), "{markdown}");
    assert!(markdown.contains("Test-only branches"), "{markdown}");

    let (sarif_text, _) = run_codeint_text(repo.path(), &["diff", "HEAD", "--format", "sarif"], 1);
    let sarif: Value = serde_json::from_str(&sarif_text).expect("valid sarif");
    let sarif_results = sarif["runs"][0]["results"]
        .as_array()
        .expect("sarif results");
    assert!(
        sarif_results
            .iter()
            .any(|item| item["ruleId"] == "test_only_branches"),
        "{sarif_results:?}"
    );

    write_repo_file(
        repo.path(),
        "codeint.json",
        r#"{ "regression_limits": { "test_only_branches": { "new_findings": "never" } } }"#,
    );
    let report_only = diff_json(repo.path(), 0);
    assert!(
        report_only["diff_checks"]["test_only_branches"]["findings"]
            .as_array()
            .is_some_and(|items| items.len() == 2),
        "{report_only:?}"
    );

    write_repo_file(
        repo.path(),
        "codeint.json",
        r#"{ "diff_checks": { "test_only_branches": false } }"#,
    );
    let disabled = diff_json(repo.path(), 0);
    assert!(disabled.get("diff_checks").is_none(), "{disabled:?}");
}
