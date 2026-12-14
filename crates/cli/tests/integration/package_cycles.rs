use std::fs;

use serde_json::{Value, json};

use crate::common::{init_git_repo, run_codeint_json, run_codeint_text};

const ROOT_PACKAGE_JSON: &str = r#"{"name":"mono","private":true,"workspaces":["packages/*"]}"#;
const PKG_A_JSON: &str = r#"{"name":"@mono/a","main":"src/x.ts"}"#;
const PKG_B_JSON: &str = r#"{"name":"@mono/b","main":"src/y.ts"}"#;
const CYCLIC_Z_TS: &str = "import { w } from '../../a/src/w';\nexport const z = w + 1;\n";

fn production_package_cycles(report: &Value) -> &Value {
    &report["source_sets"]["production"]["package_cycles"]
}

fn two_package_workspace(
    z_body: &'static str,
    extra: Option<(&'static str, &'static str)>,
) -> Vec<(&'static str, &'static str)> {
    let mut files = vec![
        ("package.json", ROOT_PACKAGE_JSON),
        ("packages/a/package.json", PKG_A_JSON),
        ("packages/b/package.json", PKG_B_JSON),
        (
            "packages/a/src/x.ts",
            "import { y } from '../../b/src/y';\nexport const x = y + 1;\n",
        ),
        ("packages/a/src/w.ts", "export const w = 1;\n"),
        ("packages/b/src/y.ts", "export const y = 2;\n"),
        ("packages/b/src/z.ts", z_body),
    ];
    if let Some(entry) = extra {
        files.push(entry);
    }
    files
}

#[test]
fn single_package_repo_omits_package_cycles_section() {
    let repo = init_git_repo(&[("src/app.ts", "export const ok = 1;\n")]);
    let report = run_codeint_json(repo.path(), &["check"], 0);
    assert!(production_package_cycles(&report).is_null());
    assert!(report["source_sets"]["test"]["package_cycles"].is_null());
}

#[test]
fn detects_two_package_cycle_with_zero_module_import_cycles_and_enforces_budget_and_baseline() {
    let files = two_package_workspace(
        CYCLIC_Z_TS,
        Some((
            "codeint.yaml",
            "budgets:\n  production:\n    package_cycles: 0\n",
        )),
    );
    let repo = init_git_repo(&files);

    let report = run_codeint_json(repo.path(), &["check"], 1);
    assert_eq!(
        report["source_sets"]["production"]["import_cycles"]["ratio"],
        0.0
    );
    let section = production_package_cycles(&report);
    assert_eq!(
        (
            section["ratio"].as_f64(),
            section["packages_in_package_cycles"].as_u64(),
            section["packages"].as_u64()
        ),
        (Some(1.0), Some(2), Some(2))
    );
    let finding = &section["findings"].as_array().expect("findings array")[0];
    assert_eq!(finding["packages"], json!(["packages/a", "packages/b"]));
    assert_eq!(
        finding["edges"],
        json!([
            {
                "from_package": "packages/a",
                "to_package": "packages/b",
                "from_file": "packages/a/src/x.ts",
                "to_file": "packages/b/src/y.ts"
            },
            {
                "from_package": "packages/b",
                "to_package": "packages/a",
                "from_file": "packages/b/src/z.ts",
                "to_file": "packages/a/src/w.ts"
            }
        ])
    );
    assert!(
        report["over_budget"]
            .as_array()
            .expect("over_budget")
            .iter()
            .any(|item| item["metric"] == "package_cycles")
    );

    run_codeint_text(repo.path(), &["baseline", "update"], 0);
    let baselined_report = run_codeint_json(repo.path(), &["check"], 0);
    let baselined_section = production_package_cycles(&baselined_report);
    assert_eq!(baselined_section["baselined_findings"], 1);
    assert!(baselined_section["findings"].as_array().unwrap().is_empty());
}

#[test]
fn diff_detects_new_package_cycle_regression() {
    let files = two_package_workspace("export const z = 3;\n", None);
    let repo = init_git_repo(&files);

    fs::write(repo.path().join("packages/b/src/z.ts"), CYCLIC_Z_TS)
        .expect("introduce reverse package edge");

    let diff = run_codeint_json(repo.path(), &["diff", "HEAD"], 1);
    let cycle_diff = &diff["source_sets"]["production"]["package_cycles"];
    assert_eq!(
        (
            cycle_diff["base_ratio"].as_f64(),
            cycle_diff["head_ratio"].as_f64()
        ),
        (Some(0.0), Some(1.0))
    );
    assert_eq!(cycle_diff["new"].as_array().unwrap().len(), 1);
    let has_regression = diff["regressions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| entry["metric"] == "package_cycles");
    assert!(has_regression);
}
