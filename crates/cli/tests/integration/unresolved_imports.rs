use std::fs;

use serde_json::Value;

use crate::common::{init_git_repo, run_codeint_json, run_codeint_text};

fn unresolved_section<'a>(report: &'a Value, source_set: &str) -> &'a Value {
    &report["source_sets"][source_set]["unresolved_imports"]
}

fn has_metric_entry(report: &Value, list_key: &str, metric: &str) -> bool {
    report[list_key]
        .as_array()
        .is_some_and(|items| items.iter().any(|item| item["metric"] == metric))
}

#[test]
fn check_reports_unresolved_imports_metric_with_stable_id_and_keeps_import_cycles_field() {
    let repo = init_git_repo(&[
        ("src/present.ts", "export const present = 1;\n"),
        (
            "src/app.ts",
            "import { present } from './present';\nimport { missing } from './missing-a';\nexport const value = present + missing;\n",
        ),
        (
            "tests/app.test.ts",
            "import { gone } from './missing-test';\nexport const tested = gone;\n",
        ),
    ]);

    let report = run_codeint_json(repo.path(), &["check"], 0);
    let prod = unresolved_section(&report, "production");
    assert_eq!(prod["unresolved_imports"], 1);
    assert_eq!(prod["runtime_imports"], 2);
    assert_eq!(prod["ratio"], 0.5);
    let finding = &prod["findings"][0];
    let id = finding["id"].as_str().expect("finding id");
    assert!(id.len() == 16 && id.chars().all(|ch| ch.is_ascii_hexdigit()));
    assert_eq!(finding["importer"], "src/app.ts");
    assert_eq!(finding["specifier"], "./missing-a");
    assert!(!finding["reason"].as_str().unwrap_or_default().is_empty());

    let test = unresolved_section(&report, "test");
    assert_eq!(test["unresolved_imports"], 1);
    assert_eq!(test["findings"][0]["importer"], "tests/app.test.ts");
    assert_eq!(test["findings"][0]["specifier"], "./missing-test");
    assert_eq!(
        report["source_sets"]["production"]["import_cycles"]["unresolved_imports"]["count"],
        1
    );
}

#[test]
fn check_with_unresolved_imports_budget_and_ignore_globs() {
    let config = "budgets:\n  production:\n    unresolved_imports: 0\n  test:\n    unresolved_imports: 0\nunresolved_imports:\n  ignore:\n    - \"virtual:*\"\n";
    let repo = init_git_repo(&[
        ("codeint.yaml", config),
        ("src/real.ts", "export const real = 1;\n"),
        (
            "src/app.ts",
            "import { real } from './real';\nimport { pwa } from 'virtual:pwa-register';\nexport const out = real + pwa;\n",
        ),
        (
            "tests/app.test.ts",
            "import { pwa } from 'virtual:test-helper';\nexport const tested = pwa;\n",
        ),
    ]);

    let passing = run_codeint_json(repo.path(), &["check"], 0);
    assert_eq!(
        unresolved_section(&passing, "production")["unresolved_imports"],
        0
    );
    assert_eq!(
        unresolved_section(&passing, "test")["unresolved_imports"],
        0
    );

    fs::write(
        repo.path().join("src/broken.ts"),
        "import { nope } from './does-not-exist';\nexport const broken = nope;\n",
    )
    .expect("write broken importer");
    let failing = run_codeint_json(repo.path(), &["check"], 1);
    assert_eq!(
        unresolved_section(&failing, "production")["unresolved_imports"],
        1
    );
    assert!(has_metric_entry(
        &failing,
        "over_budget",
        "unresolved_imports"
    ));
}

#[test]
fn check_with_baseline_and_ratchet_gates_unresolved_imports() {
    let repo = init_git_repo(&[
        (
            "codeint.yaml",
            "budgets:\n  production:\n    unresolved_imports: 0\n",
        ),
        ("src/present.ts", "export const present = 1;\n"),
        (
            "src/app.ts",
            "import { present } from './present';\nimport { legacy } from './legacy-missing';\nexport const out = present + legacy;\n",
        ),
    ]);

    for subcommand in [["baseline", "update"], ["ratchet", "update"]] {
        run_codeint_text(repo.path(), &subcommand, 0);
    }

    let baselined = run_codeint_json(repo.path(), &["check"], 0);
    let prod_baselined = unresolved_section(&baselined, "production");
    assert_eq!(prod_baselined["baselined_findings"], 1);
    assert_eq!(prod_baselined["findings"].as_array().map(Vec::len), Some(0));

    fs::write(
        repo.path().join("src/extra.ts"),
        "import { extra } from './extra-missing';\nexport const out = extra;\n",
    )
    .expect("write extra broken importer");
    let failed = run_codeint_json(repo.path(), &["check"], 1);
    assert!(has_metric_entry(
        &failed,
        "over_budget",
        "unresolved_imports"
    ));
    assert!(has_metric_entry(
        &failed,
        "over_ratchet",
        "unresolved_imports"
    ));
}

#[test]
fn diff_fails_on_any_new_unresolved_import_by_default() {
    let repo = init_git_repo(&[
        ("src/present.ts", "export const present = 1;\n"),
        (
            "src/app.ts",
            "import { present } from './present';\nexport const value = present;\n",
        ),
    ]);

    fs::write(
        repo.path().join("src/app.ts"),
        "import { present } from './present';\nimport { broken } from './missing-now';\nexport const value = present + broken;\n",
    )
    .expect("add unresolved import");

    let diff = run_codeint_json(repo.path(), &["diff", "HEAD"], 1);
    assert!(has_metric_entry(&diff, "regressions", "unresolved_imports"));
}

#[test]
fn check_all_lists_every_unresolved_import_without_truncation() {
    let imports: String = (0..22)
        .map(|index| format!("import {{ x{index} }} from './missing-{index}';\n"))
        .collect();
    let repo = init_git_repo(&[(
        "src/app.ts",
        &format!("{imports}export const total = x0;\n"),
    )]);

    let capped = run_codeint_json(repo.path(), &["check"], 0);
    let capped_section = unresolved_section(&capped, "production");
    assert_eq!(capped_section["unresolved_imports"], 22);
    assert_eq!(
        capped_section["findings"].as_array().map(Vec::len),
        Some(20)
    );
    assert_eq!(capped_section["findings_left_out"], 2);

    let full = run_codeint_json(repo.path(), &["check", "--all"], 0);
    let full_section = unresolved_section(&full, "production");
    assert_eq!(full_section["unresolved_imports"], 22);
    assert_eq!(full_section["findings"].as_array().map(Vec::len), Some(22));
    assert!(full_section["findings_left_out"].is_null());
}

#[test]
fn check_renders_unresolved_imports_in_text_markdown_and_sarif() {
    let repo = init_git_repo(&[(
        "src/app.ts",
        "import { broken } from './missing-render';\nexport const value = broken;\n",
    )]);

    let (text_output, _) = run_codeint_text(repo.path(), &["check", "--format", "text"], 0);
    assert!(text_output.contains("Unresolved imports"));
    assert!(text_output.contains("./missing-render"));

    let (markdown_output, _) = run_codeint_text(repo.path(), &["check", "--format", "markdown"], 0);
    assert!(markdown_output.contains("Unresolved imports"));
    assert!(markdown_output.contains("./missing-render"));

    let (sarif_output, _) = run_codeint_text(repo.path(), &["check", "--format", "sarif"], 0);
    let sarif: Value = serde_json::from_str(&sarif_output).expect("parse sarif");
    let results = sarif["runs"][0]["results"]
        .as_array()
        .expect("sarif results");
    assert!(
        results
            .iter()
            .any(|entry| entry["ruleId"] == "unresolved_imports")
    );
}
