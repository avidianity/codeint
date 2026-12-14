use std::path::Path;

use serde_json::{Value, json};
use tempfile::TempDir;

use crate::common::{commit_all, init_git_repo, run_codeint_text};

const DEMO_PACKAGE_JSON: &str = r#"{"name": "demo", "version": "1.0.0", "main": "src/index.ts"}"#;

fn ts_project(extra_files: &[(&str, &str)]) -> TempDir {
    let mut files = vec![("package.json", DEMO_PACKAGE_JSON)];
    files.extend_from_slice(extra_files);
    init_git_repo(&files)
}

fn hygiene_findings(dir: &Path, expected_exit: i32) -> Vec<Value> {
    let (stdout, _) = run_codeint_text(dir, &["check", "--format", "json", "--all"], expected_exit);
    let parsed: Value = serde_json::from_str(&stdout).expect("valid JSON output");
    parsed["source_sets"]["production"]["export_hygiene"]["findings"]
        .as_array()
        .expect("export_hygiene findings")
        .clone()
}

fn finding_summaries(findings: &[Value]) -> Vec<String> {
    findings
        .iter()
        .map(|row| {
            format!(
                "{}:{}:{}",
                row["path"].as_str().unwrap_or_default(),
                row["name"].as_str().unwrap_or_default(),
                row["kind"].as_str().unwrap_or_default()
            )
        })
        .collect()
}

fn write_hygiene_config(dir: &Path, raw: &str) {
    std::fs::write(dir.join("codeint.json"), raw).expect("write config");
}

#[test]
fn reports_duplicate_exports_excluding_default_and_reexports_and_respects_switch() {
    let repo = ts_project(&[
        (
            "src/index.ts",
            "export { formatDate } from \"./a\";\nexport { otherFn } from \"./b\";\n",
        ),
        (
            "src/a.ts",
            "export function formatDate(): string { return \"a\"; }\nexport default function aDefault() { return 1; }\n",
        ),
        (
            "src/b.ts",
            "export function formatDate(): string { return \"b\"; }\nexport function otherFn(): number { return 2; }\nexport default function bDefault() { return 2; }\n",
        ),
    ]);

    let findings = hygiene_findings(repo.path(), 0);
    assert_eq!(
        finding_summaries(&findings),
        vec![
            "src/a.ts:formatDate:duplicate_exports",
            "src/b.ts:formatDate:duplicate_exports",
        ]
    );
    assert_eq!(findings[0]["related_paths"], json!(["src/b.ts"]));
    assert_eq!(findings[1]["related_paths"], json!(["src/a.ts"]));

    write_hygiene_config(
        repo.path(),
        r#"{"export_hygiene":{"duplicate_exports":false}}"#,
    );
    assert!(hygiene_findings(repo.path(), 0).is_empty());
}

#[test]
fn reports_duplicate_export_aliases_and_respects_switch() {
    let repo = ts_project(&[
        (
            "src/index.ts",
            "export { alpha, beta, one, two, reA, reB } from \"./mod\";\n",
        ),
        ("src/other.ts", "export function shared() { return 1; }\n"),
        (
            "src/mod.ts",
            concat!(
                "export function alpha() { return 1; }\n",
                "export { alpha as beta };\n",
                "const local = 2;\n",
                "export { local as one, local as two };\n",
                "export { shared as reA, shared as reB } from \"./other\";\n",
            ),
        ),
    ]);

    assert_eq!(
        finding_summaries(&hygiene_findings(repo.path(), 0)),
        vec![
            "src/mod.ts:alpha:duplicate_export_aliases",
            "src/mod.ts:local:duplicate_export_aliases",
            "src/mod.ts:shared:duplicate_export_aliases",
        ]
    );

    write_hygiene_config(
        repo.path(),
        r#"{"export_hygiene":{"duplicate_export_aliases":false}}"#,
    );
    assert!(hygiene_findings(repo.path(), 0).is_empty());
}

#[test]
fn reports_private_type_leaks_when_enabled_and_ignores_shadowed_or_exported_types() {
    let repo = ts_project(&[(
        "src/index.ts",
        concat!(
            "type SecretConfig = { token: string };\n",
            "interface HiddenState { count: number }\n",
            "type PublicLater = { ok: boolean };\n",
            "type T = number;\n",
            "export function build(cfg: SecretConfig): HiddenState { return { count: cfg.token.length }; }\n",
            "export function identity<T>(value: T): T { return value; }\n",
            "export function safe(p: PublicLater): boolean { return p.ok; }\n",
            "export type { PublicLater };\n",
            "export class Service {\n",
            "  private hidden: HiddenState = { count: 0 };\n",
            "  public load(): SecretConfig { return { token: String(this.hidden.count) }; }\n",
            "}\n",
        ),
    )]);

    assert!(hygiene_findings(repo.path(), 0).is_empty());

    write_hygiene_config(
        repo.path(),
        r#"{"export_hygiene":{"private_type_leaks":true}}"#,
    );
    let leaks: Vec<String> = hygiene_findings(repo.path(), 0)
        .iter()
        .map(|row| {
            format!(
                "{}->{}",
                row["name"].as_str().unwrap_or_default(),
                row["leaked_type"].as_str().unwrap_or_default()
            )
        })
        .collect();
    assert_eq!(
        leaks,
        vec![
            "Service->SecretConfig",
            "build->HiddenState",
            "build->SecretConfig",
        ]
    );
}

#[test]
fn reports_test_only_exports_using_test_source_set_when_enabled() {
    let repo = ts_project(&[
        (
            "src/index.ts",
            "import { prodFn } from \"./utils\";\nexport function run() { return prodFn(); }\n",
        ),
        (
            "src/utils.ts",
            concat!(
                "export function prodFn() { return 1; }\n",
                "export function testOnlyFn() { return 2; }\n",
                "export function deadEverywhere() { return 3; }\n",
            ),
        ),
        (
            "src/barrel.ts",
            "export { barrelTestOnly } from \"./deep\";\n",
        ),
        (
            "src/deep.ts",
            "export function barrelTestOnly() { return 4; }\n",
        ),
        (
            "src/utils.test.ts",
            concat!(
                "import { run } from \"./index\";\n",
                "import { prodFn, testOnlyFn } from \"./utils\";\n",
                "import { barrelTestOnly } from \"./barrel\";\n",
                "export const tested = [run(), prodFn(), testOnlyFn(), barrelTestOnly()];\n",
            ),
        ),
    ]);

    assert!(hygiene_findings(repo.path(), 0).is_empty());

    write_hygiene_config(
        repo.path(),
        r#"{"export_hygiene":{"test_only_exports":true}}"#,
    );
    let findings = hygiene_findings(repo.path(), 0);
    assert_eq!(
        finding_summaries(&findings),
        vec![
            "src/deep.ts:barrelTestOnly:test_only_exports",
            "src/utils.ts:testOnlyFn:test_only_exports",
        ]
    );
    assert_eq!(findings[0]["test_importers"], json!(["src/utils.test.ts"]));
    assert_eq!(findings[1]["test_importers"], json!(["src/utils.test.ts"]));
}

#[test]
fn export_hygiene_works_with_budgets_baseline_diff_sarif_codeclimate_and_markdown() {
    let repo = ts_project(&[
        (
            "codeint.json",
            r#"{"budgets":{"production":{"export_hygiene":0}}}"#,
        ),
        ("src/index.ts", "export { alpha } from \"./a\";\n"),
        ("src/a.ts", "export function alpha() { return 1; }\n"),
    ]);

    assert!(hygiene_findings(repo.path(), 0).is_empty());

    std::fs::write(
        repo.path().join("src/b.ts"),
        "export function alpha() { return 2; }\n",
    )
    .expect("write src/b.ts");
    commit_all(repo.path(), "introduce duplicate export");

    assert_eq!(hygiene_findings(repo.path(), 1).len(), 2);

    let (sarif_out, _) = run_codeint_text(repo.path(), &["check", "--format", "sarif"], 1);
    assert!(sarif_out.contains("\"ruleId\": \"export_hygiene\""));

    let (cc_out, _) = run_codeint_text(repo.path(), &["check", "--format", "codeclimate"], 1);
    assert!(cc_out.contains("\"check_name\": \"codeint/export_hygiene\""));

    let (md_out, _) = run_codeint_text(repo.path(), &["check", "--format", "markdown"], 1);
    assert!(md_out.contains("Export hygiene"));

    let (diff_out, _) = run_codeint_text(repo.path(), &["diff", "HEAD~1", "--format", "json"], 1);
    let diff: Value = serde_json::from_str(&diff_out).expect("valid diff JSON");
    assert_eq!(
        diff["source_sets"]["production"]["export_hygiene"]["new"]
            .as_array()
            .expect("new findings")
            .len(),
        2
    );

    run_codeint_text(repo.path(), &["baseline", "update"], 0);
    run_codeint_text(repo.path(), &["check", "--format", "json"], 0);
}
