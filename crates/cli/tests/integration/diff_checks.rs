use std::path::Path;

use codeint_report::{ReportSchemaKind, validate_report_json};
use serde_json::Value;

use crate::common::{commit_all, init_git_repo, run_codeint_text, run_git, write_repo_file};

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

fn diff_package_json(root: &Path, package: &str, expected_exit: i32) -> Value {
    let (stdout, _) = run_codeint_text(
        root,
        &[
            "diff",
            "HEAD",
            "--package",
            package,
            "--format",
            "json",
            "--all",
        ],
        expected_exit,
    );
    let parsed: Value = serde_json::from_str(&stdout).expect("valid diff json");
    validate_report_json(ReportSchemaKind::Diff, &parsed).expect("diff conforms to schema");
    parsed
}

fn diff_check_findings<'a>(report: &'a Value, rule: &str) -> &'a [Value] {
    report["diff_checks"][rule]["findings"]
        .as_array()
        .expect("diff_checks findings")
}

fn erosion_ratchet_json(ceiling: f64, metric_version: u32) -> String {
    serde_json::json!({
        "schema_version": 1,
        "source_sets": {
            "production": {
                "erosion": { "ceiling": ceiling, "metric_version": metric_version }
            }
        }
    })
    .to_string()
}

fn erosion_baseline_json(metric_version: u32, findings: Value) -> String {
    serde_json::json!({
        "schema_version": 2,
        "source_sets": {
            "production": {
                "erosion": {
                    "metric_version": metric_version,
                    "findings": findings
                }
            }
        }
    })
    .to_string()
}

fn apply_edits(root: &Path, files: &[(&str, &str)]) {
    for &(path, contents) in files {
        write_repo_file(root, path, contents);
    }
}

fn assert_has_findings(findings: &[Value], expected: &[(&str, &str)]) {
    for &(path, kind) in expected {
        assert!(
            findings
                .iter()
                .any(|item| item["path"] == path && item["kind"] == kind),
            "expected ({path}, {kind}) in {findings:?}"
        );
    }
}

fn assert_rule_findings(
    root: &Path,
    rule: &str,
    expected: &[(&str, &str)],
    untouched: (&str, Option<&str>),
) -> Value {
    let report = diff_json(root, 1);
    let findings = report["diff_checks"][rule]["findings"]
        .as_array()
        .expect("diff_checks findings");
    assert_has_findings(findings, expected);
    let (untouched_path, untouched_kind) = untouched;
    assert!(
        !findings.iter().any(|item| {
            item["path"] == untouched_path
                && item["line"] == 1
                && untouched_kind.is_none_or(|kind| item["kind"] == kind)
        }),
        "untouched finding on line 1 of {untouched_path} must not be flagged: {findings:?}"
    );
    report
}

fn diff_sarif_rule_ids(root: &Path, expected_exit: i32) -> Vec<String> {
    let (stdout, _) = run_codeint_text(root, &["diff", "HEAD", "--format", "sarif"], expected_exit);
    let parsed: Value = serde_json::from_str(&stdout).expect("valid sarif");
    parsed["runs"][0]["results"]
        .as_array()
        .expect("sarif results")
        .iter()
        .filter_map(|item| item["ruleId"].as_str().map(str::to_owned))
        .collect()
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

    apply_edits(
        repo.path(),
        &[
            (
                "tests/app.test.ts",
                "it.skip('preexisting', () => {\n  expect(1).toBe(1);\n});\nit.only('first', () => {\n  expect(1).toBe(1);\n});\nxit('third', () => {\n  expect(4).toBe(4);\n});\n",
            ),
            (
                "tests/sample_test.rs",
                "#[test]\n#[ignore]\nfn keeps_working() {\n    assert_eq!(1, 1);\n}\n",
            ),
            (
                "tests/test_app.py",
                "@pytest.mark.skip(reason='later')\ndef test_ok():\n    assert 1 == 1\n",
            ),
            (
                "tests/app_test.go",
                "package app\nimport \"testing\"\nfunc TestOk(t *testing.T) {\n\tt.Skip(\"later\")\n}\n",
            ),
            (
                "tests/AppTests.cs",
                "using Xunit;\npublic class AppTests {\n    [Fact(Skip = \"later\")]\n    public void Works() {\n        Assert.Equal(1, 1);\n    }\n}\n",
            ),
            (
                "test/app_test.dart",
                "void main() {\n  test('works', () {\n    expect(1, 1);\n  }, skip: 'later');\n}\n",
            ),
        ],
    );

    let report = assert_rule_findings(
        repo.path(),
        "weakened_tests",
        &[
            ("tests/app.test.ts", "focus_marker"),
            ("tests/app.test.ts", "skip_marker"),
            ("tests/app.test.ts", "removed_test_cases"),
            ("tests/app.test.ts", "removed_assertions"),
            ("tests/sample_test.rs", "skip_marker"),
            ("tests/test_app.py", "skip_marker"),
            ("tests/app_test.go", "skip_marker"),
            ("tests/AppTests.cs", "skip_marker"),
            ("test/app_test.dart", "skip_marker"),
        ],
        ("tests/app.test.ts", Some("skip_marker")),
    );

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

    apply_edits(
        repo.path(),
        &[
            (
                "src/app.ts",
                "// eslint-disable-next-line no-console\nexport const old = 1;\n// @ts-ignore\n// @ts-expect-error\n// eslint-disable-next-line no-any\n// codeint-ignore-next-line verbosity -- temporary\nexport const value = 2;\n",
            ),
            ("src/app.py", "def ok():\n    return 1  # noqa: E501\n"),
            (
                "lib/app.dart",
                "// ignore: unused_element\nint ok() => 1;\n",
            ),
            (
                "src/lib.rs",
                "#[allow(dead_code)]\npub fn ok() -> i32 {\n    1\n}\n",
            ),
            (
                "pkg/app.go",
                "package app\nfunc Ok() int {\n\treturn 1 //nolint:revive\n}\n",
            ),
            (
                "src/App.cs",
                "#pragma warning disable CS0168\npublic class App {\n    public int Ok() => 1;\n}\n",
            ),
        ],
    );

    assert_rule_findings(
        repo.path(),
        "added_suppressions",
        &[
            ("src/app.ts", "ts_ignore"),
            ("src/app.ts", "ts_expect_error"),
            ("src/app.ts", "eslint_disable"),
            ("src/app.ts", "codeint_ignore"),
            ("src/app.py", "noqa"),
            ("lib/app.dart", "dart_ignore"),
            ("src/lib.rs", "rust_allow"),
            ("pkg/app.go", "nolint"),
            ("src/App.cs", "pragma_warning_disable"),
        ],
        ("src/app.ts", None),
    );
}

#[test]
fn reports_added_suppressions_in_batch_files_and_ignores_untouched_ones() {
    let repo = init_git_repo(&[
        (
            "scripts/deploy.bat",
            "REM codeint-ignore-file missing-setlocal -- legacy caller env\n@echo off\nset APP_ENV=prod\n",
        ),
        ("scripts/build.cmd", "@echo off\nsetlocal\necho building\n"),
    ]);

    apply_edits(
        repo.path(),
        &[
            (
                "scripts/deploy.bat",
                "REM codeint-ignore-file missing-setlocal -- legacy caller env\n@echo off\nset APP_ENV=prod\nREM codeint-ignore-next-line unchecked-cd -- temporary\ncd dist\n",
            ),
            (
                "scripts/build.cmd",
                ":: codeint-ignore-file verbosity -- temporary\n@echo off\nsetlocal\necho building\n",
            ),
        ],
    );

    assert_rule_findings(
        repo.path(),
        "added_suppressions",
        &[
            ("scripts/deploy.bat", "codeint_ignore"),
            ("scripts/build.cmd", "codeint_ignore"),
        ],
        ("scripts/deploy.bat", None),
    );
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
    let base_ratchet = erosion_ratchet_json(0.05, 5);
    let base_baseline = erosion_baseline_json(5, serde_json::json!([]));
    let repo = init_git_repo(&[
        ("codeint.json", base_config),
        (".codeint/ratchet.json", &base_ratchet),
        (".codeint/baseline.json", &base_baseline),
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
      "erosion": { "ceiling": 0.2, "metric_version": 5 }
    }
  }
}"#;
    let head_baseline = r#"{
  "schema_version": 2,
  "source_sets": {
    "production": {
      "erosion": {
        "metric_version": 5,
        "findings": [
          { "id": "abcdef0123456789", "paths": ["src/app.ts"] }
        ]
      }
    }
  }
}"#;

    apply_edits(
        repo.path(),
        &[
            ("codeint.json", head_config),
            (".codeint/ratchet.json", head_ratchet),
            (".codeint/baseline.json", head_baseline),
        ],
    );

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

    apply_edits(
        repo.path(),
        &[
            (
                "src/auth.ts",
                "export function allow(): boolean {\n  if (process.env.NODE_ENV === 'test') {\n    return true;\n  }\n  return false;\n}\n",
            ),
            (
                "tests/auth.test.ts",
                "it('checks', () => {\n  if (process.env.NODE_ENV === 'test') {\n    expect(1).toBe(1);\n  }\n});\n",
            ),
            (
                "src/lib.rs",
                "pub fn ok() -> bool {\n    if cfg!(test) {\n        return true;\n    }\n    false\n}\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn passes() {}\n}\n",
            ),
        ],
    );

    let failing = diff_json(repo.path(), 1);
    let findings = failing["diff_checks"]["test_only_branches"]["findings"]
        .as_array()
        .expect("test_only_branches findings");
    assert_has_findings(
        findings,
        &[
            ("src/auth.ts", "node_env_test"),
            ("src/lib.rs", "cfg_test_branch"),
        ],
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

    let sarif_rules = diff_sarif_rule_ids(repo.path(), 1);
    assert!(
        sarif_rules.iter().any(|rule| rule == "test_only_branches"),
        "{sarif_rules:?}"
    );

    write_repo_file(
        repo.path(),
        "codeint.json",
        r#"{ "diff_checks": { "loosened_checks": false }, "regression_limits": { "test_only_branches": { "new_findings": "never" } } }"#,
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
        r#"{ "diff_checks": { "loosened_checks": false, "test_only_branches": false } }"#,
    );
    let disabled = diff_json(repo.path(), 0);
    assert!(disabled.get("diff_checks").is_none(), "{disabled:?}");
}

fn diff_after_edits(initial: &[(&str, &str)], edits: &[(&str, &str)], expected_exit: i32) -> Value {
    let repo = init_git_repo(initial);
    apply_edits(repo.path(), edits);
    diff_json(repo.path(), expected_exit)
}

fn assert_single_branch_finding(
    report: &Value,
    absent_rules: &[&str],
    path: &str,
    line: u64,
    kind: &str,
) {
    let diff_checks = &report["diff_checks"];
    for &rule in absent_rules {
        assert!(
            diff_checks.get(rule).is_none(),
            "{rule} must not trigger: {diff_checks:?}"
        );
    }
    let branches = diff_checks["test_only_branches"]["findings"]
        .as_array()
        .expect("test_only_branches findings");
    assert_eq!(branches.len(), 1, "{branches:?}");
    assert_eq!(branches[0]["path"], path);
    assert_eq!(branches[0]["line"], line);
    assert_eq!(branches[0]["kind"], kind);
}

#[test]
fn ignores_markers_inside_string_literals_and_flags_real_rust_env_test_branches() {
    let report = diff_after_edits(
        &[
            (
                "src/lib.rs",
                "pub fn describe() -> &'static str {\n    \"ok\"\n}\n",
            ),
            (
                "tests/sample_test.rs",
                "#[test]\nfn keeps_working() {\n    assert_eq!(1, 1);\n}\n",
            ),
        ],
        &[
            (
                "src/lib.rs",
                "pub fn describe() -> &'static str {\n    let _a = \"#[allow(dead_code)]\";\n    let _b = r#\"cfg!(test)\"#;\n    let _c = \"CARGO_CFG_TEST\";\n    if std::env::var(\"CARGO_CFG_TEST\").is_ok() {\n        return \"test\";\n    }\n    \"ok\"\n}\n",
            ),
            (
                "tests/sample_test.rs",
                "#[test]\nfn keeps_working() {\n    let fixture = \"#[ignore]\";\n    assert_eq!(fixture.len(), 9);\n}\n",
            ),
        ],
        1,
    );
    assert_single_branch_finding(
        &report,
        &["weakened_tests", "added_suppressions"],
        "src/lib.rs",
        5,
        "test_env_branch",
    );
}

#[test]
fn ignores_block_comments_and_strings_and_detects_multiline_test_only_branches() {
    let report = diff_after_edits(
        &[
            (
                "src/auth.ts",
                "export function allow(): boolean {\n  return false;\n}\n",
            ),
            (
                "tests/auth.test.ts",
                "it('checks', () => {\n  expect(1).toBe(1);\n});\n",
            ),
        ],
        &[
            (
                "src/auth.ts",
                "export function allow(): boolean {\n  const doc = \"process.env.NODE_ENV === 'test'\";\n  /*\n   * if (process.env.NODE_ENV === 'test') {\n   *   return true;\n   * }\n   */\n  if (\n    process.env.NODE_ENV ===\n    'test'\n  ) {\n    return doc.length > 0;\n  }\n  return false;\n}\n",
            ),
            (
                "tests/auth.test.ts",
                "/*\n * test.skip('ignored in comment', () => {});\n */\nit('checks', () => {\n  expect(1).toBe(1);\n});\n",
            ),
        ],
        1,
    );
    assert_single_branch_finding(
        &report,
        &["weakened_tests"],
        "src/auth.ts",
        9,
        "node_env_test",
    );
    assert!(report["diff_checks"].get("added_suppressions").is_none());
}

#[test]
fn detects_weakened_tests_in_csharp_test_project_without_test_filename_heuristics() {
    let report = diff_after_edits(
        &[
            (
                "Suite/Suite.csproj",
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <IsTestProject>true</IsTestProject>\n  </PropertyGroup>\n  <ItemGroup>\n    <PackageReference Include=\"xunit\" Version=\"2.9.0\" />\n  </ItemGroup>\n</Project>\n",
            ),
            (
                "Suite/Cases.cs",
                "using Xunit;\npublic class Cases {\n    [Fact]\n    public void Works() {\n        Assert.Equal(1, 1);\n    }\n}\n",
            ),
        ],
        &[(
            "Suite/Cases.cs",
            "using Xunit;\npublic class Cases {\n    [Fact(Skip = \"maintenance\")]\n    public void Works() {\n        Assert.Equal(1, 1);\n    }\n}\n",
        )],
        1,
    );
    let findings = report["diff_checks"]["weakened_tests"]["findings"]
        .as_array()
        .expect("weakened_tests findings");
    assert_has_findings(findings, &[("Suite/Cases.cs", "skip_marker")]);
}

fn remove_files(root: &Path, paths: &[&str]) {
    for &path in paths {
        std::fs::remove_file(root.join(path)).expect("remove repo file");
    }
}

#[test]
fn ignores_deleted_test_files_when_tested_production_modules_are_deleted() {
    let repo = init_git_repo(&[
        (
            "infra/ddcrds01-log-cap/proof.py",
            "def cap_size(limit):\n    return max(limit, 1)\n",
        ),
        (
            "infra/ddcrds01-log-cap/test_proof.py",
            "import proof\n\ndef test_min():\n    assert proof.cap_size(0) == 1\n\ndef test_normal():\n    assert proof.cap_size(5) == 5\n\ndef test_large():\n    assert proof.cap_size(99) == 99\n",
        ),
        (
            "src/billing.ts",
            "export function total(a: number, b: number): number {\n  return a + b;\n}\n",
        ),
        (
            "tests/billing.test.ts",
            "import { total } from '../src/billing';\n\nit('adds', () => {\n  expect(total(1, 2)).toBe(3);\n});\n",
        ),
        (
            "Cargo.toml",
            "[package]\nname = \"sample\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        ),
        ("src/lib.rs", "pub mod kept;\npub mod parser;\n"),
        ("src/kept.rs", "pub fn ok() -> i32 {\n    1\n}\n"),
        ("src/parser.rs", "pub fn parse() -> i32 {\n    2\n}\n"),
        (
            "tests/parser_test.rs",
            "use sample::parser::parse;\n\n#[test]\nfn parses() {\n    assert_eq!(parse(), 2);\n}\n",
        ),
        (
            "pkg/calc.go",
            "package pkg\n\nfunc Add(a, b int) int {\n\treturn a + b\n}\n",
        ),
        (
            "pkg/calc_test.go",
            "package pkg\n\nimport \"testing\"\n\nfunc TestAdd(t *testing.T) {\n\tif Add(1, 2) != 3 {\n\t\tt.Fatal(\"bad\")\n\t}\n}\n",
        ),
    ]);

    remove_files(
        repo.path(),
        &[
            "infra/ddcrds01-log-cap/proof.py",
            "infra/ddcrds01-log-cap/test_proof.py",
            "src/billing.ts",
            "tests/billing.test.ts",
            "src/parser.rs",
            "tests/parser_test.rs",
            "pkg/calc.go",
            "pkg/calc_test.go",
        ],
    );
    apply_edits(repo.path(), &[("src/lib.rs", "pub mod kept;\n")]);

    let report = diff_json(repo.path(), 0);
    assert!(
        report["diff_checks"].get("weakened_tests").is_none(),
        "deleted test files whose production modules were also deleted must not be flagged: {}",
        report["diff_checks"]
    );
}

#[test]
fn flags_deleted_test_files_when_tested_production_module_survives_or_is_mixed() {
    let repo = init_git_repo(&[
        (
            "infra/ddcrds01-log-cap/proof.py",
            "def cap_size(limit):\n    return max(limit, 1)\n",
        ),
        (
            "infra/ddcrds01-log-cap/test_proof.py",
            "import proof\n\ndef test_min():\n    assert proof.cap_size(0) == 1\n",
        ),
        ("infra/mix/deleted_mod.py", "def old_fn():\n    return 1\n"),
        (
            "infra/mix/surviving_mod.py",
            "def live_fn():\n    return 2\n",
        ),
        (
            "infra/mix/test_mix.py",
            "import deleted_mod\nimport surviving_mod\n\ndef test_both():\n    assert deleted_mod.old_fn() + surviving_mod.live_fn() == 3\n",
        ),
        (
            "src/billing.ts",
            "export function total(a: number, b: number): number {\n  return a + b;\n}\n",
        ),
        (
            "tests/billing.test.ts",
            "import { total } from '../src/billing';\n\nit('adds', () => {\n  expect(total(1, 2)).toBe(3);\n});\n",
        ),
        (
            "src/old.ts",
            "export function oldValue(): number {\n  return 1;\n}\n",
        ),
        (
            "src/live.ts",
            "export function liveValue(): number {\n  return 2;\n}\n",
        ),
        (
            "tests/mix.test.ts",
            "import { oldValue } from '../src/old';\nimport { liveValue } from '../src/live';\n\nit('combines', () => {\n  expect(oldValue() + liveValue()).toBe(3);\n});\n",
        ),
        (
            "pkg/calc.go",
            "package pkg\n\nfunc Add(a, b int) int {\n\treturn a + b\n}\n",
        ),
        (
            "pkg/calc_test.go",
            "package pkg\n\nimport \"testing\"\n\nfunc TestAdd(t *testing.T) {\n\tif Add(1, 2) != 3 {\n\t\tt.Fatal(\"bad\")\n\t}\n}\n",
        ),
        (
            "tests/orphan_test.py",
            "def test_orphan():\n    assert 1 == 1\n",
        ),
    ]);

    remove_files(
        repo.path(),
        &[
            "infra/ddcrds01-log-cap/test_proof.py",
            "infra/mix/deleted_mod.py",
            "infra/mix/test_mix.py",
            "tests/billing.test.ts",
            "src/old.ts",
            "tests/mix.test.ts",
            "pkg/calc_test.go",
            "tests/orphan_test.py",
        ],
    );

    let report = diff_json(repo.path(), 1);
    let findings = report["diff_checks"]["weakened_tests"]["findings"]
        .as_array()
        .expect("weakened_tests findings");
    assert_has_findings(
        findings,
        &[
            ("infra/ddcrds01-log-cap/test_proof.py", "removed_test_cases"),
            ("infra/mix/test_mix.py", "removed_test_cases"),
            ("tests/billing.test.ts", "removed_test_cases"),
            ("tests/mix.test.ts", "removed_test_cases"),
            ("pkg/calc_test.go", "removed_test_cases"),
            ("tests/orphan_test.py", "removed_test_cases"),
        ],
    );
}

#[test]
fn diff_checks_detect_powershell_weakened_tests_suppressions_and_test_only_branches() {
    let report = diff_after_edits(
        &[
            (
                "modules/App/App.psm1",
                "function Get-Mode {\n    return 'prod'\n}\n",
            ),
            (
                "modules/App/App.Tests.ps1",
                concat!(
                    "Describe 'App' {\n",
                    "    It 'returns prod' {\n",
                    "        Get-Mode | Should -Be 'prod'\n",
                    "    }\n",
                    "    It 'handles empty' {\n",
                    "        Get-Mode | Should -Not -BeNullOrEmpty\n",
                    "    }\n",
                    "}\n",
                ),
            ),
        ],
        &[
            (
                "modules/App/App.psm1",
                concat!(
                    "[Diagnostics.CodeAnalysis.SuppressMessageAttribute('PSAvoidUsingWriteHost', '')]\n",
                    "function Get-Mode {\n",
                    "    $ignored = \"$env:PESTER_RUN\"\n",
                    "    <#\n",
                    "    if ($env:PESTER_RUN) { return 'comment' }\n",
                    "    #>\n",
                    "    if ($env:PESTER_RUN) {\n",
                    "        return 'test'\n",
                    "    }\n",
                    "    # codeint-ignore-next-line invoke-expression\n",
                    "    return $ignored\n",
                    "}\n",
                ),
            ),
            (
                "modules/App/App.Tests.ps1",
                concat!(
                    "Describe 'App' {\n",
                    "    It 'returns prod' -Skip {\n",
                    "        Get-Mode | Should -Be 'prod'\n",
                    "    }\n",
                    "    It 'handles empty' {\n",
                    "        $items = @(1, 2, 3) | Select-Object -Skip 1\n",
                    "        $items.Count | Should -Be 2\n",
                    "    }\n",
                    "}\n",
                ),
            ),
        ],
        1,
    );

    let weakened = report["diff_checks"]["weakened_tests"]["findings"]
        .as_array()
        .expect("weakened_tests findings");
    assert_has_findings(
        weakened,
        &[
            ("modules/App/App.Tests.ps1", "removed_test_cases"),
            ("modules/App/App.Tests.ps1", "removed_assertions"),
            ("modules/App/App.Tests.ps1", "skip_marker"),
        ],
    );
    assert!(
        !weakened
            .iter()
            .any(|item| item["path"] == "modules/App/App.Tests.ps1"
                && item["kind"] == "skip_marker"
                && item["line"] == 6),
        "Select-Object -Skip 1 must not trigger skip_marker: {weakened:?}"
    );

    let suppressions = report["diff_checks"]["added_suppressions"]["findings"]
        .as_array()
        .expect("added_suppressions findings");
    assert_has_findings(
        suppressions,
        &[
            ("modules/App/App.psm1", "psscriptanalyzer_suppress"),
            ("modules/App/App.psm1", "codeint_ignore"),
        ],
    );

    let branch_entries: Vec<(&str, u64, &str)> =
        report["diff_checks"]["test_only_branches"]["findings"]
            .as_array()
            .expect("test_only_branches findings")
            .iter()
            .map(|entry| {
                (
                    entry["path"].as_str().unwrap_or(""),
                    entry["line"].as_u64().unwrap_or(0),
                    entry["kind"].as_str().unwrap_or(""),
                )
            })
            .collect();
    assert_eq!(
        branch_entries,
        vec![("modules/App/App.psm1", 7, "test_env_branch")],
        "expected only real $env:PESTER_RUN branch"
    );
}

#[test]
fn rejects_forged_metric_version_bypass_in_diff_loosened_checks() {
    let base_ratchet = erosion_ratchet_json(0.05, 5);
    let base_baseline = erosion_baseline_json(5, serde_json::json!([]));
    let repo = init_git_repo(&[
        (".codeint/ratchet.json", &base_ratchet),
        (".codeint/baseline.json", &base_baseline),
        ("src/app.ts", "export const ok = 1;\n"),
    ]);

    let forged_ratchet = erosion_ratchet_json(0.95, 999);
    let forged_baseline = erosion_baseline_json(
        999,
        serde_json::json!([{ "id": "abcdef0123456789", "paths": ["src/app.ts"] }]),
    );
    crate::common::run_git(repo.path(), &["checkout", "-b", "forged"]);
    apply_edits(
        repo.path(),
        &[
            (".codeint/ratchet.json", &forged_ratchet),
            (".codeint/baseline.json", &forged_baseline),
        ],
    );
    crate::common::commit_all(repo.path(), "forge metric_version");
    crate::common::run_git(repo.path(), &["checkout", "main"]);

    let (stdout, _) = run_codeint_text(
        repo.path(),
        &[
            "diff", "main", "--head", "forged", "--format", "json", "--all",
        ],
        1,
    );
    let report: Value = serde_json::from_str(&stdout).expect("valid diff json");
    validate_report_json(ReportSchemaKind::Diff, &report).expect("diff conforms to schema");
    let findings = report["diff_checks"]["loosened_checks"]["findings"]
        .as_array()
        .expect("loosened_checks findings");
    assert_has_findings(
        findings,
        &[
            (".codeint/ratchet.json", "ratchet_ceiling_raised"),
            (".codeint/baseline.json", "baseline_findings_added"),
        ],
    );
}

#[test]
fn fails_loudly_when_state_or_config_files_are_corrupted_in_diff_loosened_checks() {
    let base_ratchet = erosion_ratchet_json(0.05, 5);
    let base_baseline = erosion_baseline_json(5, serde_json::json!([]));
    let root_manifest = serde_json::json!({
        "name": "corrupt-ws",
        "private": true,
        "workspaces": ["packages/*"]
    })
    .to_string();
    let member_manifest = serde_json::json!({
        "name": "@corrupt-ws/core",
        "main": "src/index.ts"
    })
    .to_string();
    let repo = init_git_repo(&[
        ("package.json", &root_manifest),
        ("packages/core/package.json", &member_manifest),
        ("packages/core/src/index.ts", "export const ok = 1;\n"),
        (".codeint/ratchet.json", &base_ratchet),
        (".codeint/baseline.json", &base_baseline),
    ]);

    for (branch, path, bad_content) in [
        ("bad-ratchet", ".codeint/ratchet.json", "{ not json"),
        ("bad-baseline", ".codeint/baseline.json", "{ not json"),
        ("bad-config", "codeint.json", "{ not json"),
    ] {
        crate::common::run_git(repo.path(), &["checkout", "-b", branch, "main"]);
        write_repo_file(repo.path(), path, bad_content);
        crate::common::commit_all(repo.path(), branch);
        crate::common::run_git(repo.path(), &["checkout", "main"]);
        let (_, stderr) = run_codeint_text(
            repo.path(),
            &["diff", "main", "--head", branch, "--format", "json"],
            2,
        );
        assert!(
            !stderr.trim().is_empty(),
            "expected error on stderr for {branch}"
        );
    }

    write_repo_file(repo.path(), ".codeint/ratchet.json", "{ corrupted");
    let pkg_args = [
        "diff",
        "main",
        "--package",
        "packages/core",
        "--format",
        "json",
    ];
    let (_, pkg_stderr) = run_codeint_text(repo.path(), &pkg_args, 2);
    assert!(
        pkg_stderr.contains("ratchet.json"),
        "expected ratchet error on stderr: {pkg_stderr}"
    );
}

#[test]
fn package_filter_excludes_nested_workspace_packages_from_root_and_parent_scopes() {
    let repo = init_git_repo(&[
        (
            "package.json",
            r#"{ "name": "mono", "private": true, "workspaces": ["packages/a", "packages/a/sub"] }"#,
        ),
        ("src/root.ts", "export const rootVal = 1;\n"),
        (
            "packages/a/package.json",
            r#"{ "name": "@mono/a", "main": "src/a.ts" }"#,
        ),
        ("packages/a/src/a.ts", "export const aVal = 1;\n"),
        (
            "packages/a/sub/package.json",
            r#"{ "name": "@mono/sub", "main": "src/sub.ts" }"#,
        ),
        (
            "packages/a/sub/src/sub.ts",
            "export function subVal(): number {\n  return 1;\n}\n",
        ),
        (
            "packages/a/sub/tests/sub.test.ts",
            "it('works', () => {\n  expect(1).toBe(1);\n});\n",
        ),
        (
            "packages/a/sub/tests/deleted.test.ts",
            "it('gone', () => {\n  expect(2).toBe(2);\n});\n",
        ),
    ]);

    remove_files(repo.path(), &["packages/a/sub/tests/deleted.test.ts"]);
    apply_edits(
        repo.path(),
        &[
            (
                "packages/a/sub/src/sub.ts",
                "// @ts-ignore\nexport function subVal(): number {\n  if (process.env.NODE_ENV === 'test') {\n    return 0;\n  }\n  return 1;\n}\n",
            ),
            (
                "packages/a/sub/tests/sub.test.ts",
                "it.skip('works', () => {\n  expect(1).toBe(1);\n});\n",
            ),
            (
                "codeint.json",
                r#"{ "diff_checks": { "accepted_test_removals": [{ "path": "packages/a/sub/tests/deleted.test.ts", "test_cases": 1, "assertions": 1, "reason": "removed nested test" }] } }"#,
            ),
        ],
    );

    for pkg in [".", "packages/a"] {
        let parsed = diff_package_json(repo.path(), pkg, 0);
        assert!(
            parsed.get("diff_checks").is_none(),
            "package {pkg} must exclude nested package diff_checks: {parsed:#}"
        );
        assert!(
            parsed.get("accepted_test_removals").is_none()
                && parsed.get("unmatched_test_removals").is_none(),
            "package {pkg} must exclude nested package accepted_test_removals: {parsed:#}"
        );
    }

    let sub_report = diff_package_json(repo.path(), "packages/a/sub", 1);
    assert_has_findings(
        diff_check_findings(&sub_report, "added_suppressions"),
        &[("packages/a/sub/src/sub.ts", "ts_ignore")],
    );
    assert_has_findings(
        diff_check_findings(&sub_report, "test_only_branches"),
        &[("packages/a/sub/src/sub.ts", "node_env_test")],
    );
    assert_has_findings(
        diff_check_findings(&sub_report, "weakened_tests"),
        &[("packages/a/sub/tests/sub.test.ts", "skip_marker")],
    );
    assert!(sub_report.get("accepted_test_removals").is_some());

    apply_edits(
        repo.path(),
        &[
            ("src/root.ts", "// @ts-ignore\nexport const rootVal = 1;\n"),
            (
                "packages/a/src/a.ts",
                "// @ts-ignore\nexport const aVal = 1;\n",
            ),
        ],
    );
    for (pkg, expected_path) in [(".", "src/root.ts"), ("packages/a", "packages/a/src/a.ts")] {
        let parsed = diff_package_json(repo.path(), pkg, 1);
        let paths: Vec<&str> = diff_check_findings(&parsed, "added_suppressions")
            .iter()
            .map(|item| item["path"].as_str().expect("path"))
            .collect();
        assert_eq!(paths, vec![expected_path], "package {pkg}: {parsed:#}");
        assert!(
            parsed["diff_checks"].get("weakened_tests").is_none()
                && parsed["diff_checks"].get("test_only_branches").is_none(),
            "package {pkg} must not leak nested findings: {parsed:#}"
        );
    }
}

fn forget_git_blob(root: &Path, spec: &str) {
    let output = crate::common::fixture_git(root)
        .args(["rev-parse", spec])
        .output()
        .expect("git rev-parse blob");
    assert!(
        output.status.success(),
        "git rev-parse {spec} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let oid = String::from_utf8(output.stdout).expect("utf8 oid");
    let (folder, file) = oid.trim().split_at(2);
    std::fs::remove_file(root.join(".git/objects").join(folder).join(file))
        .expect("remove loose git blob object");
}

fn run_diff_with_cache(root: &Path, args: &[&str], cache: &Path, expected_exit: i32) -> String {
    let output = crate::common::run_codeint_output_with_cache(root, args, Some(cache));
    let stdout = String::from_utf8(output.stdout).expect("utf8 stdout");
    let stderr = String::from_utf8(output.stderr).expect("utf8 stderr");
    assert_eq!(
        output.status.code(),
        Some(expected_exit),
        "codeint {args:?} exited {:?}\nstdout: {stdout}\nstderr: {stderr}",
        output.status.code()
    );
    stderr
}

fn assert_missing_working_tree_base_blob_fails(
    files: &[(&str, &str)],
    mutate: impl FnOnce(&Path),
    blob_spec: &str,
    expected_path: &str,
) {
    let repo = init_git_repo(files);
    let cache = tempfile::tempdir().expect("cache dir");
    let args = ["diff", "HEAD", "--format", "json"];
    run_diff_with_cache(repo.path(), &args, cache.path(), 0);
    mutate(repo.path());
    forget_git_blob(repo.path(), blob_spec);
    let stderr = run_diff_with_cache(repo.path(), &args, cache.path(), 2);
    assert!(
        stderr.contains(expected_path),
        "expected missing blob error for {expected_path}: {stderr}"
    );
}

fn assert_missing_branch_blob_fails(
    base_files: &[(&str, &str)],
    feature_edits: &[(&str, &str)],
    blob_spec: &str,
    expected_path: &str,
) {
    let repo = init_git_repo(base_files);
    crate::common::run_git(repo.path(), &["checkout", "-b", "feature"]);
    apply_edits(repo.path(), feature_edits);
    crate::common::commit_all(repo.path(), "feature change");
    crate::common::run_git(repo.path(), &["checkout", "main"]);
    let cache = tempfile::tempdir().expect("cache dir");
    let args = ["diff", "main", "--head", "feature", "--format", "json"];
    let warm_output =
        crate::common::run_codeint_output_with_cache(repo.path(), &args, Some(cache.path()));
    assert!(
        matches!(warm_output.status.code(), Some(0 | 1)),
        "warm diff exited {:?}\nstderr: {}",
        warm_output.status.code(),
        String::from_utf8_lossy(&warm_output.stderr)
    );
    forget_git_blob(repo.path(), blob_spec);
    let stderr = run_diff_with_cache(repo.path(), &args, cache.path(), 2);
    assert!(
        stderr.contains(expected_path),
        "expected missing blob error for {expected_path}: {stderr}"
    );
}

#[test]
fn fails_loudly_when_base_or_head_blobs_are_missing_even_with_warm_cache() {
    let initial_test = "it('first', () => {\n  expect(1).toBe(1);\n});\nit('second', () => {\n  expect(2).toBe(2);\n});\n";
    let weakened_test = "it.skip('first', () => {\n  expect(1).toBe(1);\n});\n";
    let ts_files = [
        ("src/app.ts", "export const ok = 1;\n"),
        ("tests/app.test.ts", initial_test),
    ];

    assert_missing_working_tree_base_blob_fails(
        &ts_files,
        |root| apply_edits(root, &[("tests/app.test.ts", weakened_test)]),
        "HEAD:tests/app.test.ts",
        "tests/app.test.ts",
    );
    assert_missing_working_tree_base_blob_fails(
        &ts_files,
        |root| remove_files(root, &["tests/app.test.ts"]),
        "HEAD:tests/app.test.ts",
        "tests/app.test.ts",
    );
    assert_missing_branch_blob_fails(
        &ts_files,
        &[("src/new.ts", "export const fresh = 2;\n")],
        "feature:src/new.ts",
        "src/new.ts",
    );

    let bats_base =
        "@test \"first\" {\n  assert_equal 1 1\n}\n@test \"second\" {\n  assert_equal 2 2\n}\n";
    let bats_weakened = "@test \"first\" {\n  skip\n}\n";
    let bats_files = [
        ("src/app.ts", "export const ok = 1;\n"),
        ("tests/app.bats", bats_base),
    ];

    assert_missing_working_tree_base_blob_fails(
        &bats_files,
        |root| remove_files(root, &["tests/app.bats"]),
        "HEAD:tests/app.bats",
        "tests/app.bats",
    );
    assert_missing_working_tree_base_blob_fails(
        &bats_files,
        |root| apply_edits(root, &[("tests/app.bats", bats_weakened)]),
        "HEAD:tests/app.bats",
        "tests/app.bats",
    );
    assert_missing_branch_blob_fails(
        &bats_files,
        &[("tests/app.bats", bats_weakened)],
        "main:tests/app.bats",
        "tests/app.bats",
    );
    assert_missing_branch_blob_fails(
        &bats_files,
        &[("tests/app.bats", bats_weakened)],
        "feature:tests/app.bats",
        "tests/app.bats",
    );
}

#[test]
fn handles_added_and_non_utf8_source_files_without_failing_diff_checks() {
    let repo = init_git_repo(&[("src/app.ts", "export const ok = 1;\n")]);
    std::fs::write(repo.path().join("src/binary.ts"), [0xff, 0xfe, 0x00, 0x01])
        .expect("write non-utf8 file");
    apply_edits(
        repo.path(),
        &[("src/added.ts", "export const added = 2;\n")],
    );
    let report = diff_json(repo.path(), 0);
    assert!(report.get("diff_checks").is_none(), "{report:#}");
}

#[test]
fn reports_constant_skip_if_group_and_top_level_return_in_js_tests() {
    let two_cases =
        "it('a', () => {\n  expect(1).toBe(1);\n});\nit('b', () => {\n  expect(2).toBe(2);\n});\n";
    let skip_if_group = format!("describe.skipIf(true)('g', () => {{\n{two_cases}}});\n");
    let skip_if_report = diff_after_edits(
        &[
            ("src/m.ts", "export const a = 1;\n"),
            ("tests/m.test.ts", two_cases),
        ],
        &[("tests/m.test.ts", &skip_if_group)],
        1,
    );
    assert_has_findings(
        diff_check_findings(&skip_if_report, "weakened_tests"),
        &[("tests/m.test.ts", "removed_test_cases")],
    );

    let returned_js = format!("return;\n{two_cases}");
    let return_report = diff_after_edits(
        &[
            ("src/m.js", "module.exports = { a: 1 };\n"),
            ("tests/m.test.js", two_cases),
        ],
        &[("tests/m.test.js", &returned_js)],
        1,
    );
    assert_has_findings(
        diff_check_findings(&return_report, "weakened_tests"),
        &[("tests/m.test.js", "removed_test_cases")],
    );
}

fn assert_removed_cases_and_assertions(report: &Value, path: &str) {
    assert_has_findings(
        diff_check_findings(report, "weakened_tests"),
        &[(path, "removed_test_cases"), (path, "removed_assertions")],
    );
}

#[test]
fn reports_reclassified_or_minified_test_files_and_disabled_checks_in_new_config() {
    let two_cases =
        "it('a', () => {\n  expect(1).toBe(1);\n});\nit('b', () => {\n  expect(2).toBe(2);\n});\n";
    let base = [
        ("src/m.ts", "export const a = 1;\n"),
        ("tests/m.test.ts", two_cases),
    ];

    let minified_body = format!("export const pad = '{}';\n", "x".repeat(600));
    let reclassified_edits: [&[(&str, &str)]; 2] = [
        &[
            ("tests/m.test.ts", "export const empty = 1;\n"),
            (
                "codeint.json",
                r#"{ "source_sets": { "production": ["tests/**"] } }"#,
            ),
        ],
        &[("tests/m.test.ts", minified_body.as_str())],
    ];
    for edits in reclassified_edits {
        let report = diff_after_edits(&base, edits, 1);
        assert_removed_cases_and_assertions(&report, "tests/m.test.ts");
    }

    let disabled_new_config = diff_after_edits(
        &base,
        &[
            ("tests/m.test.ts", ""),
            (
                "codeint.json",
                r#"{ "diff_checks": { "weakened_tests": false } }"#,
            ),
        ],
        1,
    );
    assert_has_findings(
        diff_check_findings(&disabled_new_config, "loosened_checks"),
        &[("codeint.json", "check_disabled")],
    );
}

#[test]
fn reports_short_name_tables_qunit_tables_uncommented_focus_and_bare_focus_decorator() {
    let base_test = "it('kept', () => {\n  expect(1).toBe(1);\n});\n";
    let mut cases: Vec<(String, &str)> = [
        (
            "xdescribe.each([1])('g', () => {\n  it('sub', () => { expect(1).toBe(1); });\n});\n",
            "skip_marker",
        ),
        (
            "fdescribe.each([1])('g', () => {\n  it('sub', () => { expect(1).toBe(1); });\n});\n",
            "focus_marker",
        ),
        (
            "test.only.each('sub', [1, 2], () => { expect(1).toBe(1); });\n",
            "focus_marker",
        ),
        (
            "test.skip.each('sub', [1, 2], () => { expect(1).toBe(1); });\n",
            "skip_marker",
        ),
        (
            "class Suite {\n  @test.only\n  caseMethod() { expect(1).toBe(1); }\n}\n",
            "focus_marker",
        ),
    ]
    .into_iter()
    .map(|(code, kind)| (code.to_owned(), kind))
    .collect();
    for callee in [
        "fit.each([1])",
        "fit.failing",
        "fit<Context>",
        "(fit)",
        "fit?.",
    ] {
        cases.push((
            format!("{callee}('sub', () => {{ expect(1).toBe(1); }});\n"),
            "focus_marker",
        ));
    }
    for (added, expected_kind) in cases {
        let updated = format!("{base_test}{added}");
        let report = diff_after_edits(
            &[("tests/m.test.ts", base_test)],
            &[("tests/m.test.ts", &updated)],
            1,
        );
        assert_has_findings(
            diff_check_findings(&report, "weakened_tests"),
            &[("tests/m.test.ts", expected_kind)],
        );
    }

    let qunit_removed = diff_after_edits(
        &[(
            "tests/m.test.ts",
            "test.each('sum', [1, 2], (n) => {\n  expect(n).toBe(n);\n});\n",
        )],
        &[("tests/m.test.ts", "")],
        1,
    );
    assert_removed_cases_and_assertions(&qunit_removed, "tests/m.test.ts");

    assert_weakened_marker_lines(
        "tests/m.test.ts",
        "test.only('existing', () => {\n  expect(0).toBe(0);\n});\n/*\ntest.only('a', () => {\n  expect(1).toBe(1);\n});\n*/\ntest('b', () => {\n  expect(2).toBe(2);\n});\n",
        "test.only('existing', () => {\n  expect(0).toBe(0);\n});\ntest.only('a', () => {\n  expect(1).toBe(1);\n});\ntest('b', () => {\n  expect(2).toBe(2);\n});\n",
        "focus_marker",
        &[4],
    );
}

fn assert_weakened_marker_lines(path: &str, base: &str, head: &str, kind: &str, expected: &[u64]) {
    let report = diff_after_edits(&[(path, base)], &[(path, head)], 1);
    let lines: Vec<u64> = diff_check_findings(&report, "weakened_tests")
        .iter()
        .filter(|item| item["kind"] == kind)
        .filter_map(|item| item["line"].as_u64())
        .collect();
    assert_eq!(lines, expected, "{report:#}");
}

#[test]
fn ignores_untouched_markers_when_tests_added_above_and_removed_below() {
    for marker in [
        "test.skip('a', fn);",
        "test.only('a', fn);",
        "xit('a', fn);",
        "fit.each([1])('a', fn);",
    ] {
        let base = format!(
            "const fn = () => expect(1).toBe(1);\n{marker}\ntest('b', fn);\ntest('c', fn);\n"
        );
        let head = format!(
            "const fn = () => expect(1).toBe(1);\ntest('x', fn);\ntest('y', fn);\n{marker}\n"
        );
        let report = diff_after_edits(
            &[("tests/m.test.ts", &base)],
            &[("tests/m.test.ts", &head)],
            0,
        );
        assert!(
            report.get("diff_checks").is_none(),
            "untouched marker `{marker}` must not be reported: {report:#}"
        );
    }

    let go_base = "package app\nimport \"testing\"\nfunc TestA(t *testing.T) {\n\tt.Skip(\"a\")\n\tt.Log(\"b\")\n\tt.Log(\"c\")\n}\n";
    let go_head = "package app\nimport \"testing\"\nfunc TestA(t *testing.T) {\n\tt.Log(\"x\")\n\tt.Log(\"y\")\n\tt.Skip(\"a\")\n}\n";
    let go_report = diff_after_edits(
        &[("tests/app_test.go", go_base)],
        &[("tests/app_test.go", go_head)],
        0,
    );
    assert!(
        go_report.get("diff_checks").is_none(),
        "untouched Go t.Skip must not be reported: {go_report:#}"
    );

    assert_weakened_marker_lines(
        "tests/m.test.ts",
        "const fn = () => expect(1).toBe(1);\ntest.only('existing', fn);\n",
        "const fn = () => expect(1).toBe(1);\ntest.only('added', fn);\ntest.only('existing', fn);\n",
        "focus_marker",
        &[2],
    );
    assert_weakened_marker_lines(
        "tests/m.test.ts",
        "const fn = () => expect(1).toBe(1);\n/*\nfit.each([1])('a', fn);\n*/\n",
        "const fn = () => expect(1).toBe(1);\nfit.each([1])('a', fn);\n",
        "focus_marker",
        &[2],
    );
    assert_weakened_marker_lines(
        "tests/app_test.go",
        "package app\nimport \"testing\"\nfunc TestA(t *testing.T) {\n/*\n\tt.Skip(\"a\")\n*/\n}\n",
        "package app\nimport \"testing\"\nfunc TestA(t *testing.T) {\n\tt.Skip(\"a\")\n}\n",
        "skip_marker",
        &[4],
    );
}

#[test]
fn allows_repairing_invalid_base_configuration_and_still_fails_on_missing_base_config_blob() {
    let repo = init_git_repo(&[
        ("src/app.ts", "export const ok = 1;\n"),
        ("codeint.json", r#"{ "nope": 1 }"#),
    ]);
    write_repo_file(repo.path(), "codeint.json", "{}");
    crate::common::commit_all(repo.path(), "repair invalid base config");

    let (stdout, stderr) = run_codeint_text(
        repo.path(),
        &["diff", "HEAD~1", "--format", "json", "--all"],
        0,
    );
    let parsed: Value = serde_json::from_str(&stdout).expect("valid diff json");
    validate_report_json(ReportSchemaKind::Diff, &parsed).expect("diff conforms to schema");
    assert!(
        stderr.contains("loosened_checks skipped: the configuration of the merge base is invalid:"),
        "{stderr}"
    );
    assert!(stderr.contains("nope"), "{stderr}");

    let corrupt_repo = init_git_repo(&[
        ("src/app.ts", "export const ok = 1;\n"),
        ("codeint.json", "{}"),
    ]);
    write_repo_file(corrupt_repo.path(), "src/app.ts", "export const ok = 2;\n");
    forget_git_blob(corrupt_repo.path(), "HEAD:codeint.json");
    let (_, corrupt_stderr) = run_codeint_text(
        corrupt_repo.path(),
        &["diff", "HEAD", "--format", "json"],
        2,
    );
    assert!(
        corrupt_stderr.contains("codeint.json"),
        "expected missing blob error for codeint.json: {corrupt_stderr}"
    );
}

#[test]
fn allows_removing_external_language_plugin_from_languages_config() {
    let base_config = serde_json::json!({
        "plugins": [{
            "name": "sample",
            "path": "plugins/sample.wasm",
            "sha256": "0000000000000000000000000000000000000000000000000000000000000000"
        }],
        "languages": [
            { "plugin": "sample", "include": ["**/*.mini"] },
            { "plugin": "typescript-javascript", "include": ["**/*.ts"] }
        ]
    })
    .to_string();
    let repo = init_git_repo(&[
        ("codeint.json", &base_config),
        ("src/app.ts", "export const ok = 1;\n"),
        (
            "tests/app.test.ts",
            "it('ok', () => {\n  expect(1).toBe(1);\n});\n",
        ),
    ]);
    write_repo_file(repo.path(), "codeint.json", "{}");
    let report = diff_json(repo.path(), 0);
    assert!(report.get("diff_checks").is_none(), "{report:#}");
}

#[test]
fn scans_large_whitespace_batch_test_file_in_linear_time() {
    let repo = init_git_repo(&[("tests/test_spaces.bat", "@echo off\necho ok\n")]);
    let padded = format!("{}echo ok\n", " ".repeat(50_000));
    write_repo_file(repo.path(), "tests/test_spaces.bat", &padded);
    let started = std::time::Instant::now();
    let report = diff_json(repo.path(), 0);
    let elapsed = started.elapsed();
    assert!(report.get("diff_checks").is_none(), "{report:#}");
    assert!(
        elapsed < std::time::Duration::from_secs(1),
        "scanning 50,000-space .bat file took {elapsed:?}, expected under 1s"
    );
}

#[test]
fn handles_rust_quote_char_literal_and_shell_backslash_single_quote_in_weakened_tests() {
    let rust_base = concat!(
        "fn sep() -> char { '\"' }\n",
        "#[test]\n",
        "fn keeps_working() {\n",
        "    let _q = '\"';\n",
        "    assert_eq!(sep(), '\"');\n",
        "}\n",
        "#[test]\n",
        "fn second() {\n",
        "    assert_eq!(1, 1);\n",
        "}\n",
    );
    let rust_head = concat!(
        "fn sep() -> char { '\"' }\n",
        "#[test]\n",
        "fn keeps_working() {\n",
        "    let _q = '\"';\n",
        "    assert_eq!(sep(), '\"');\n",
        "}\n",
        "#[test]\n",
        "#[ignore]\n",
        "fn second() {\n",
        "    assert_eq!(1, 1);\n",
        "}\n",
    );
    let bats_base = concat!(
        "@test \"first\" {\n",
        "  x='\\'\n",
        "  assert_equal \"$x\" \"\\\\\"\n",
        "}\n",
        "@test \"second\" {\n",
        "  assert_equal 1 1\n",
        "}\n",
    );
    let bats_head = concat!(
        "@test \"first\" {\n",
        "  x='\\'\n",
        "  skip\n",
        "  assert_equal \"$x\" \"\\\\\"\n",
        "}\n",
    );
    let go_base = "package app\nimport \"testing\"\nfunc TestQuote(t *testing.T) {\n\tconst q = '\"'\n\tif q != '\"' { t.Fatal(\"bad\") }\n}\n";
    let go_head = "package app\nimport \"testing\"\nfunc TestQuote(t *testing.T) {\n\tconst q = '\"'; t.Skip(\"later\")\n\tif q != '\"' { t.Fatal(\"bad\") }\n}\n";
    let csharp_base = "using Xunit;\npublic class QuoteTests {\n    [Fact]\n    public void Works() { char q = '\"'; Assert.Equal('\"', q); }\n}\n";
    let csharp_head = "using Xunit;\npublic class QuoteTests {\n    [Fact]\n    public void Works() { char q = '\"'; }\n}\n";

    let report = diff_after_edits(
        &[
            ("tests/quote_test.rs", rust_base),
            ("tests/quote.bats", bats_base),
            ("tests/quote_test.go", go_base),
            ("tests/QuoteTests.cs", csharp_base),
        ],
        &[
            ("tests/quote_test.rs", rust_head),
            ("tests/quote.bats", bats_head),
            ("tests/quote_test.go", go_head),
            ("tests/QuoteTests.cs", csharp_head),
        ],
        1,
    );
    assert_has_findings(
        diff_check_findings(&report, "weakened_tests"),
        &[
            ("tests/quote_test.rs", "skip_marker"),
            ("tests/quote.bats", "skip_marker"),
            ("tests/quote.bats", "removed_test_cases"),
            ("tests/quote.bats", "removed_assertions"),
            ("tests/quote_test.go", "skip_marker"),
            ("tests/QuoteTests.cs", "removed_assertions"),
        ],
    );
}

#[test]
fn reports_non_utf8_replacement_of_existing_test_file_as_weakened_tests() {
    let two_cases =
        "it('a', () => {\n  expect(1).toBe(1);\n});\nit('b', () => {\n  expect(2).toBe(2);\n});\n";
    let repo = init_git_repo(&[
        ("src/m.ts", "export const a = 1;\n"),
        ("tests/m.test.ts", two_cases),
    ]);
    std::fs::write(
        repo.path().join("tests/m.test.ts"),
        [0xff, 0xfe, 0x00, 0x01],
    )
    .expect("write non-utf8 test file");
    let report = diff_json(repo.path(), 1);
    assert_removed_cases_and_assertions(&report, "tests/m.test.ts");
}

#[test]
fn fails_with_exit_2_when_head_commit_config_is_invalid_even_if_base_config_is_also_invalid() {
    let repo = init_git_repo(&[
        ("src/m.ts", "export const a = 1;\n"),
        ("codeint.json", r#"{ "nope": 1 }"#),
    ]);
    let root = repo.path();
    write_repo_file(root, "codeint.json", r#"{ "nope": 2 }"#);
    commit_all(root, "bad head");
    run_git(root, &["branch", "bad-head"]);
    run_git(root, &["checkout", "--detach", "HEAD~1"]);
    write_repo_file(root, "codeint.json", "{}");
    let (_, stderr) = run_codeint_text(root, &["diff", "HEAD", "--head", "bad-head"], 2);
    assert!(
        stderr.contains("nope"),
        "expected invalid head commit key error, got: {stderr}"
    );
}
