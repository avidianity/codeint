use std::path::Path;

use serde_json::Value;

use crate::common::{init_git_repo, run_codeint_text};

fn check_unused_exports(dir: &Path) -> Vec<(String, String, String)> {
    let (stdout, _) = run_codeint_text(dir, &["check", "--format", "json", "--all"], 0);
    let report: Value = serde_json::from_str(&stdout).expect("valid JSON output");
    let section = &report["source_sets"]["production"]["unused_exports"];
    assert!(
        !section.is_null(),
        "expected unused_exports section in report"
    );
    section["findings"]
        .as_array()
        .expect("findings array")
        .iter()
        .map(|item| {
            (
                item["path"].as_str().expect("path").to_owned(),
                item["name"].as_str().expect("name").to_owned(),
                item["kind"].as_str().expect("kind").to_owned(),
            )
        })
        .collect()
}

fn owned_triples(items: &[(&str, &str, &str)]) -> Vec<(String, String, String)> {
    items
        .iter()
        .map(|(p, n, k)| ((*p).to_owned(), (*n).to_owned(), (*k).to_owned()))
        .collect()
}

#[test]
fn reports_unused_value_and_type_exports_in_reachable_files() {
    let repo = init_git_repo(&[
        (
            "package.json",
            r#"{"name": "demo", "version": "1.0.0", "main": "src/index.ts"}"#,
        ),
        (
            "src/index.ts",
            "import { usedFn } from \"./utils\";\nimport type { UsedType } from \"./utils\";\nexport const entryExport: UsedType = usedFn();\n",
        ),
        (
            "src/utils.ts",
            "export type UsedType = string;\nexport type UnusedType = number;\nexport function usedFn(): UsedType { return \"ok\"; }\nexport function unusedFn(): number { return 42; }\n",
        ),
        (
            "src/orphan.ts",
            "export function unreachableExport(): number { return 1; }\n",
        ),
    ]);

    assert_eq!(
        check_unused_exports(repo.path()),
        owned_triples(&[
            ("src/utils.ts", "UnusedType", "type"),
            ("src/utils.ts", "unusedFn", "value"),
        ])
    );
}

#[test]
fn follows_barrels_namespace_imports_and_dynamic_imports() {
    let files = [
        (
            "package.json",
            r#"{"name": "demo", "version": "1.0.0", "main": "src/index.ts"}"#,
        ),
        (
            "src/index.ts",
            concat!(
                "import { fromNamedBarrel, fromStarBarrel, nsReexport } from \"./barrel\";\n",
                "import * as partialNs from \"./ns_partial\";\n",
                "import * as escapingNs from \"./ns_escape\";\n",
                "export async function run() {\n",
                "  const dyn = await import(\"./dynamic_mod\");\n",
                "  return [fromNamedBarrel(), fromStarBarrel(), nsReexport.nsUsed(), partialNs.picked(), escapingNs, dyn];\n",
                "}\n",
            ),
        ),
        (
            "src/barrel.ts",
            "export { fromNamedBarrel } from \"./named_target\";\nexport * from \"./star_target\";\nexport * as nsReexport from \"./ns_reexport_target\";\n",
        ),
        (
            "src/named_target.ts",
            "export function fromNamedBarrel() { return 1; }\nexport function notReexported() { return 2; }\n",
        ),
        (
            "src/star_target.ts",
            "export function fromStarBarrel() { return 1; }\nexport function unusedStar() { return 2; }\n",
        ),
        (
            "src/ns_reexport_target.ts",
            "export function nsUsed() { return 1; }\n",
        ),
        (
            "src/ns_partial.ts",
            "export function picked() { return 1; }\nexport function notPicked() { return 2; }\n",
        ),
        (
            "src/ns_escape.ts",
            "export function escapedA() { return 1; }\nexport function escapedB() { return 2; }\n",
        ),
        (
            "src/dynamic_mod.ts",
            "export function loadedDynamically() { return 1; }\n",
        ),
    ];
    let repo = init_git_repo(&files);

    assert_eq!(
        check_unused_exports(repo.path()),
        owned_triples(&[
            ("src/named_target.ts", "notReexported", "value"),
            ("src/ns_partial.ts", "notPicked", "value"),
            ("src/star_target.ts", "unusedStar", "value"),
        ])
    );
}

#[test]
fn respects_jsdoc_tags_ignore_used_in_file_and_public_packages() {
    let yaml = "unused_exports:\n  keep_export_tags:\n    - \"@public\"\n    - \"@api\"\n  ignore:\n    - \"packages/app/src/helpers.ts:ignoredByConfig\"\n  ignore_exports_used_in_file: true\n  public_packages:\n    - \"packages/sdk\"\n";
    let helpers = concat!(
        "export function entryCall() { return localOnly(); }\n",
        "export function localOnly() { return 1; }\n",
        "/** @public */\nexport function keptPublic() { return 2; }\n",
        "/** @api */\nexport function keptCustomTag() { return 3; }\n",
        "export function ignoredByConfig() { return 4; }\n",
        "export function trulyUnused() { return 5; }\n",
    );
    let repo = init_git_repo(&[
        (
            "package.json",
            r#"{"name": "root", "private": true, "workspaces": ["packages/*"]}"#,
        ),
        ("codeint.yaml", yaml),
        (
            "packages/app/package.json",
            r#"{"name": "app", "version": "1.0.0", "main": "src/index.ts"}"#,
        ),
        (
            "packages/app/src/index.ts",
            "import { entryCall } from \"./helpers\";\nexport const value = entryCall();\n",
        ),
        ("packages/app/src/helpers.ts", helpers),
        (
            "packages/sdk/package.json",
            r#"{"name": "sdk", "version": "1.0.0", "main": "src/index.ts"}"#,
        ),
        (
            "packages/sdk/src/index.ts",
            "import { sdkHelper } from \"./internal\";\nexport const sdkValue = sdkHelper();\n",
        ),
        (
            "packages/sdk/src/internal.ts",
            "export function sdkHelper() { return 1; }\nexport function sdkExtraExport() { return 2; }\n",
        ),
    ]);

    assert_eq!(
        check_unused_exports(repo.path()),
        owned_triples(&[("packages/app/src/helpers.ts", "trulyUnused", "value")])
    );
}

fn demo_utils_repo(extra: &[(&str, &str)], utils_body: &str) -> tempfile::TempDir {
    let mut files = vec![
        (
            "package.json",
            r#"{"name": "demo", "version": "1.0.0", "main": "src/index.ts"}"#,
        ),
        (
            "src/index.ts",
            "import { usedFn } from \"./utils\";\nexport const out = usedFn();\n",
        ),
        ("src/utils.ts", utils_body),
    ];
    files.extend_from_slice(extra);
    init_git_repo(&files)
}

#[test]
fn trace_explains_why_an_export_is_used_or_unused() {
    let repo = demo_utils_repo(
        &[],
        "export function usedFn() { return 1; }\nexport function unusedFn() { return 2; }\n",
    );

    let (used_stdout, _) = run_codeint_text(
        repo.path(),
        &["trace", "src/utils.ts:usedFn", "--format", "json"],
        0,
    );
    let used_json: Value = serde_json::from_str(&used_stdout).expect("valid trace json");
    assert_eq!(used_json["status"], "used");
    assert_eq!(used_json["export"], "usedFn");

    let (unused_stdout, _) = run_codeint_text(
        repo.path(),
        &[
            "trace",
            "src/utils.ts",
            "--export",
            "unusedFn",
            "--format",
            "json",
        ],
        0,
    );
    let unused_json: Value = serde_json::from_str(&unused_stdout).expect("valid trace json");
    assert_eq!(unused_json["status"], "unused");
    assert_eq!(unused_json["export"], "unusedFn");
}

#[test]
fn supports_budgets_baseline_diff_regressions_and_all_output_formats() {
    let config = "budgets:\n  production:\n    unused_exports: 0\nnew_file_budgets:\n  production:\n    unused_exports: 0\n";
    let repo = demo_utils_repo(
        &[("codeint.yaml", config)],
        "export function usedFn() { return 1; }\nexport function existingUnused() { return 2; }\n",
    );

    for (fmt, needle) in [
        ("text", "existingUnused"),
        ("markdown", "Unused exports"),
        ("sarif", "unused_exports"),
        ("toon", "unused_exports"),
        ("json", "existingUnused"),
    ] {
        let (out, _) = run_codeint_text(repo.path(), &["check", "--format", fmt], 1);
        assert!(out.contains(needle), "format {fmt} missing {needle}");
    }

    let _ = run_codeint_text(repo.path(), &["baseline", "update"], 0);
    let _ = run_codeint_text(repo.path(), &["check", "--format", "json"], 0);

    std::fs::write(
        repo.path().join("src/utils.ts"),
        "export function usedFn() { return 1; }\nexport function existingUnused() { return 2; }\nexport function newlyUnused() { return 3; }\n",
    )
    .expect("update utils.ts");
    let (diff_out, _) = run_codeint_text(repo.path(), &["diff", "HEAD", "--format", "json"], 1);
    let diff_json: Value = serde_json::from_str(&diff_out).expect("valid diff json");
    let added = &diff_json["source_sets"]["production"]["unused_exports"]["new"];
    assert_eq!(added.as_array().map(Vec::len), Some(1));
    assert_eq!(added[0]["name"], "newlyUnused");
}
