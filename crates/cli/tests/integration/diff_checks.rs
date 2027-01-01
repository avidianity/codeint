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
    let base_ratchet = r#"{
  "schema_version": 1,
  "source_sets": {
    "production": {
      "erosion": { "ceiling": 0.05, "metric_version": 4 }
    }
  }
}"#;
    let base_baseline = r#"{
  "schema_version": 2,
  "source_sets": {
    "production": {
      "erosion": {
        "metric_version": 4,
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
      "erosion": { "ceiling": 0.2, "metric_version": 4 }
    }
  }
}"#;
    let head_baseline = r#"{
  "schema_version": 2,
  "source_sets": {
    "production": {
      "erosion": {
        "metric_version": 4,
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

    let branches = report["diff_checks"]["test_only_branches"]["findings"]
        .as_array()
        .expect("test_only_branches findings");
    assert_eq!(
        branches.len(),
        1,
        "expected only real $env:PESTER_RUN branch: {branches:?}"
    );
    assert_eq!(branches[0]["path"], "modules/App/App.psm1");
    assert_eq!(branches[0]["line"], 7);
    assert_eq!(branches[0]["kind"], "test_env_branch");
}
