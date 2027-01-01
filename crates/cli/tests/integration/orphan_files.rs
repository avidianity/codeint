use std::path::Path;

use codeint_plugin_host::{sha256, sha256_hex};
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::common::{init_git_repo, mcp_payload, mcp_tool_call, send_mcp_requests};
use crate::doctor::sandbox_probe_bytes;

fn run_codeint(dir: &Path, cache_dir: Option<&Path>, args: &[&str], expected_code: i32) -> String {
    let mut command = crate::common::codeint_command();
    command.args(args).current_dir(dir);
    if let Some(cache) = cache_dir {
        command.env("CODEINT_CACHE_DIR", cache);
    }
    let output = command.output().expect("run codeint");
    assert_eq!(
        output.status.code(),
        Some(expected_code),
        "codeint {args:?} exited {:?}; stderr: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("stdout utf8")
}

fn run_json(dir: &Path, cache_dir: Option<&Path>, args: &[&str], expected_code: i32) -> Value {
    let stdout = run_codeint(dir, cache_dir, args, expected_code);
    serde_json::from_str(&stdout).expect("valid JSON output")
}

fn write_file(dir: &Path, rel: &str, body: &str) {
    let path = dir.join(rel);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create parent dirs");
    }
    std::fs::write(path, body).expect("write fixture file");
}

fn orphan_finding_paths(section: &Value) -> Vec<&str> {
    section["findings"]
        .as_array()
        .expect("orphan findings array")
        .iter()
        .map(|entry| entry["path"].as_str().expect("finding path"))
        .collect()
}

fn check_json(dir: &Path, expected_code: i32) -> Value {
    run_json(dir, None, &["check", "--format", "json"], expected_code)
}

fn production_orphans(report: &Value) -> &Value {
    &report["source_sets"]["production"]["orphan_files"]
}

fn assert_production_orphans(dir: &Path, expected_evaluated: usize, expected_paths: &[&str]) {
    let report = check_json(dir, 0);
    let orphan = production_orphans(&report);
    assert_eq!(orphan["evaluated_files"], expected_evaluated);
    assert_eq!(orphan["orphan_files"], expected_paths.len());
    assert_eq!(orphan_finding_paths(orphan), expected_paths);
}

fn diff_main_json(dir: &Path, cache: &Path, expected_code: i32) -> Value {
    run_json(
        dir,
        Some(cache),
        &["diff", "main", "--format", "json"],
        expected_code,
    )
}

#[test]
fn python_from_namespace_imports_reach_local_children_without_external_findings() {
    let repo = init_git_repo(&[
        ("codeint.yaml", "entry_points:\n  - main.py\n"),
        ("pyproject.toml", "[project]\nname = 'demo-app'\n"),
        (
            "main.py",
            "from demo import (worker as job, extra)\nfrom demo.ns import child\nfrom service.ns import task\nfrom service.__init__ import service_value\nfrom __init__ import root_value\nfrom cgi import local\nfrom requests import Session\nprint(job.value + extra.value + child.value + task.value + local.value + service_value + root_value)\n",
        ),
        ("demo/worker.py", "value = 42\n"),
        ("demo.worker.py", "value = -1\n"),
        ("demo.ns.py", "value = -1\n"),
        ("demo/ns/child.py", "value = 0\n"),
        ("requests.Session.py", "value = -1\n"),
        ("src/demo/extra.py", "value = 0\n"),
        ("demo/unused.py", "value = 1\n"),
        ("service/ns/task.py", "value = -1\n"),
        ("service/ns.py", "value = -1\n"),
        ("__init__.py", "root_value = 0\n"),
        ("src/service/__init__.py", "service_value = 0\n"),
        ("src/service/ns/task.py", "value = 0\n"),
        ("cgi/local.py", "value = 0\n"),
    ]);

    for target in [
        "demo/worker.py",
        "src/demo/extra.py",
        "demo/ns/child.py",
        "src/service/ns/task.py",
        "src/service/__init__.py",
        "__init__.py",
        "cgi/local.py",
    ] {
        let trace = run_json(
            repo.path(),
            None,
            &["trace", "main.py", target, "--format", "json"],
            0,
        );
        assert_eq!(trace["paths"], json!([["main.py", target]]), "{target}");
    }

    let report = run_json(
        repo.path(),
        None,
        &["check", "--all", "--format", "json"],
        0,
    );
    let orphans = orphan_finding_paths(production_orphans(&report));
    assert!(orphans.contains(&"demo/unused.py"));
    assert!(orphans.contains(&"demo.worker.py"));
    assert!(orphans.contains(&"demo.ns.py"));
    assert!(orphans.contains(&"requests.Session.py"));
    assert!(orphans.contains(&"service/ns/task.py"));
    assert!(orphans.contains(&"service/ns.py"));
    assert!(!orphans.contains(&"src/service/ns/task.py"));
    let unlisted = &report["dependencies"]["unlisted_dependencies"]["findings"];
    assert_eq!(unlisted.as_array().unwrap().len(), 1);
    assert_eq!(unlisted[0]["dependency"], "requests");
}

#[test]
fn ts_check_reports_orphan_files_across_toon_json_sarif_and_markdown_excluding_generated_and_vendored()
 {
    let repo = init_git_repo(&[
        (
            "package.json",
            r#"{"name": "demo", "main": "./src/index.ts"}"#,
        ),
        (
            "src/index.ts",
            "import { live } from './live';\nexport const run = () => live();\n",
        ),
        ("src/live.ts", "export const live = () => 1;\n"),
        ("src/dead.ts", "export const dead = () => 2;\n"),
        ("src/helper.ts", "export const helper = () => 3;\n"),
        (
            "src/helper.test.ts",
            "import { helper } from './helper';\nexport const check = () => helper();\n",
        ),
        (
            "src/gen.ts",
            "// @generated\nexport const generated = () => 4;\n",
        ),
        ("vendor/third.ts", "export const vendored = () => 5;\n"),
    ]);

    let report = run_json(repo.path(), None, &["check", "--format", "json"], 0);
    assert!(report.get("score").is_none());
    let prod = &report["source_sets"]["production"];
    let orphan = &prod["orphan_files"];
    assert_eq!(orphan["orphan_files"], 2);
    assert_eq!(orphan["evaluated_files"], 4);
    assert_eq!(orphan["entry_points"], 1);
    assert_eq!(orphan["unreferenced"], 1);
    assert_eq!(orphan["test_only"], 1);
    assert_eq!(orphan["ratio"], 0.5);

    let findings = orphan["findings"].as_array().expect("orphan findings");
    assert_eq!(findings.len(), 2);
    assert_eq!(findings[0]["path"], "src/dead.ts");
    assert_eq!(findings[0]["kind"], "unreferenced");
    assert!(findings[0].get("test_importers").is_none());
    assert_eq!(findings[1]["path"], "src/helper.ts");
    assert_eq!(findings[1]["kind"], "test-only");
    assert_eq!(findings[1]["test_importers"], json!(["src/helper.test.ts"]));
    assert!(
        findings[1]["message"]
            .as_str()
            .unwrap()
            .contains("only imported by tests")
    );

    assert!(report["source_sets"]["test"].get("orphan_files").is_none());
    assert!(
        report["source_sets"]["generated"]
            .get("orphan_files")
            .is_none()
    );
    assert!(
        report["source_sets"]["vendored"]
            .get("orphan_files")
            .is_none()
    );

    let toon = run_codeint(repo.path(), None, &["check"], 0);
    assert!(toon.contains("orphan_files:"));
    assert!(toon.contains("src/dead.ts"));
    assert!(toon.contains("src/helper.ts"));
    assert!(toon.contains("test-only"));
    assert!(toon.contains("unreferenced"));

    let sarif = run_json(repo.path(), None, &["check", "--format", "sarif"], 0);
    let results: Vec<&Value> = sarif["runs"][0]["results"]
        .as_array()
        .expect("sarif results")
        .iter()
        .filter(|item| item["ruleId"] == "orphan_files")
        .collect();
    assert_eq!(results.len(), 2);
    assert_eq!(
        results[1]["relatedLocations"][0]["physicalLocation"]["artifactLocation"]["uri"],
        "src/helper.test.ts"
    );
    assert_eq!(
        results[0]["partialFingerprints"]["codeintFindingId"],
        findings[0]["id"]
    );

    let markdown = run_codeint(repo.path(), None, &["check", "--format", "markdown"], 0);
    assert!(markdown.contains("| Production | Orphan files | 0.5 |"));
    assert!(markdown.contains("### Orphan files"));
    assert!(markdown.contains("`src/dead.ts`"));
    assert!(markdown.contains("`src/helper.ts`"));
    assert!(markdown.contains("test-only"));
}

#[test]
fn silent_no_op_when_no_entry_points_and_activates_via_config_entry_points_globs() {
    let repo = init_git_repo(&[
        (
            "src/routes/home.ts",
            "import { shared } from '../shared';\nexport const home = () => shared();\n",
        ),
        ("src/shared.ts", "export const shared = () => 1;\n"),
        ("src/abandoned.ts", "export const abandoned = () => 2;\n"),
    ]);

    let silent = run_json(repo.path(), None, &["check", "--format", "json"], 0);
    assert!(
        silent["source_sets"]["production"]
            .get("orphan_files")
            .is_none()
    );

    write_file(
        repo.path(),
        "codeint.json",
        r#"{"entry_points": ["src/routes/**/*.ts"]}"#,
    );

    let active = run_json(repo.path(), None, &["check", "--format", "json"], 0);
    let orphan = &active["source_sets"]["production"]["orphan_files"];
    assert_eq!(orphan["evaluated_files"], 3);
    assert_eq!(orphan["entry_points"], 1);
    assert_eq!(orphan["orphan_files"], 1);
    assert_eq!(orphan["findings"][0]["path"], "src/abandoned.ts");
    assert_eq!(orphan["findings"][0]["kind"], "unreferenced");
}

#[test]
fn monorepo_cross_package_reachability_and_isolated_package_safety() {
    let repo = init_git_repo(&[
        (
            "package.json",
            r#"{"name": "mono", "private": true, "workspaces": ["packages/*"]}"#,
        ),
        (
            "packages/app/package.json",
            r#"{"name": "@mono/app", "main": "./src/index.ts"}"#,
        ),
        (
            "packages/app/src/index.ts",
            "import { used } from '@mono/lib';\nexport const start = () => used();\n",
        ),
        (
            "packages/lib/package.json",
            r#"{"name": "@mono/lib", "exports": {".": "./src/used.ts"}}"#,
        ),
        ("packages/lib/src/used.ts", "export const used = () => 1;\n"),
        (
            "packages/lib/src/unused.ts",
            "export const unused = () => 2;\n",
        ),
        ("packages/docs/package.json", r#"{"name": "@mono/docs"}"#),
        (
            "packages/docs/src/page.ts",
            "export const page = () => 3;\n",
        ),
    ]);

    assert_production_orphans(repo.path(), 3, &["packages/lib/src/unused.ts"]);
}

fn init_single_entry_repo(name: &str, extra: &[(&str, &str)]) -> (TempDir, TempDir) {
    let manifest = format!(r#"{{"name": "{name}", "main": "./src/index.ts"}}"#);
    let mut files: Vec<(&str, &str)> = vec![
        ("package.json", manifest.as_str()),
        ("src/index.ts", "export const main = () => 1;\n"),
    ];
    files.extend_from_slice(extra);
    (TempDir::new().expect("cache dir"), init_git_repo(&files))
}

#[test]
fn budget_and_diff_regression_gating_with_stable_finding_ids() {
    let (cache, repo) = init_single_entry_repo(
        "gate",
        &[("src/legacy_dead.ts", "export const legacy = () => 2;\n")],
    );

    write_file(
        repo.path(),
        "codeint.json",
        r#"{"budgets": {"production": {"orphan_files": 0}}}"#,
    );
    let over_budget = run_json(repo.path(), None, &["check", "--format", "json"], 1);
    assert_eq!(over_budget["over_budget"][0]["metric"], "orphan_files");

    write_file(repo.path(), "codeint.json", "{}");
    let unchanged_diff = diff_main_json(repo.path(), cache.path(), 0);
    let diff_orphans = &unchanged_diff["source_sets"]["production"]["orphan_files"];
    assert_eq!(diff_orphans["new"].as_array().unwrap().len(), 0);
    assert_eq!(diff_orphans["resolved"].as_array().unwrap().len(), 0);
    assert_eq!(diff_orphans["unchanged"], 1);

    write_file(
        repo.path(),
        "src/new_dead.ts",
        "export const added = () => 3;\n",
    );
    let regressed_diff = diff_main_json(repo.path(), cache.path(), 1);
    let regressed_orphans = &regressed_diff["source_sets"]["production"]["orphan_files"];
    assert_eq!(regressed_orphans["new"].as_array().unwrap().len(), 1);
    assert_eq!(regressed_orphans["new"][0]["path"], "src/new_dead.ts");
    assert_eq!(regressed_orphans["unchanged"], 1);
    assert_eq!(regressed_diff["regressions"][0]["metric"], "orphan_files");

    std::fs::remove_file(repo.path().join("src/new_dead.ts")).expect("remove new_dead.ts");
    write_file(
        repo.path(),
        "src/index.ts",
        "import { legacy } from './legacy_dead';\nexport const main = () => legacy();\n",
    );
    let resolved_diff = diff_main_json(repo.path(), cache.path(), 0);
    let resolved_orphans = &resolved_diff["source_sets"]["production"]["orphan_files"];
    assert_eq!(resolved_orphans["new"].as_array().unwrap().len(), 0);
    assert_eq!(resolved_orphans["resolved"].as_array().unwrap().len(), 1);
    assert_eq!(
        resolved_orphans["resolved"][0]["path"],
        "src/legacy_dead.ts"
    );
    assert_eq!(resolved_orphans["unchanged"], 0);
}

#[test]
fn multi_language_rust_and_python_check_and_mcp_expose_orphan_files() {
    let repo = init_git_repo(&[
        (
            "Cargo.toml",
            "[package]\nname = \"svc\"\nversion = \"0.1.0\"\n",
        ),
        (
            "src/lib.rs",
            "mod live;\nuse crate::live::value;\npub fn entry() -> i32 { value() }\n",
        ),
        ("src/live.rs", "pub fn value() -> i32 { 1 }\n"),
        ("src/dead.rs", "pub fn unused() -> i32 { 2 }\n"),
        (
            "pyproject.toml",
            "[project]\nname = \"pyapp\"\nversion = \"0.1.0\"\n[project.scripts]\npyapp = \"app.cli:main\"\n",
        ),
        ("app/__init__.py", ""),
        (
            "app/cli.py",
            "from app.used import run\ndef main():\n    return run()\n",
        ),
        ("app/used.py", "def run():\n    return 1\n"),
        ("app/unused.py", "def stale():\n    return 2\n"),
        ("app/helper_for_tests.py", "def helper():\n    return 3\n"),
        (
            "tests/test_helper.py",
            "from app.helper_for_tests import helper\ndef test_it():\n    assert helper() == 3\n",
        ),
    ]);

    let report = check_json(repo.path(), 0);
    let total_orphans = production_orphans(&report);
    let paths = orphan_finding_paths(total_orphans);
    assert!(paths.contains(&"src/dead.rs"), "got {paths:?}");
    assert!(paths.contains(&"app/unused.py"), "got {paths:?}");
    assert!(paths.contains(&"app/helper_for_tests.py"), "got {paths:?}");
    assert!(!paths.contains(&"src/live.rs"), "got {paths:?}");
    assert!(!paths.contains(&"app/used.py"), "got {paths:?}");

    let test_only_finding = total_orphans["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == "app/helper_for_tests.py")
        .expect("python test-only finding");
    assert_eq!(test_only_finding["kind"], "test-only");

    let rust_orphans = &report["languages"]["rust"]["source_sets"]["production"]["orphan_files"];
    assert!(orphan_finding_paths(rust_orphans).contains(&"src/dead.rs"));
    let py_orphans = &report["languages"]["python"]["source_sets"]["production"]["orphan_files"];
    assert!(orphan_finding_paths(py_orphans).contains(&"app/unused.py"));

    write_file(
        repo.path(),
        "app/extra_orphan.py",
        "def extra():\n    return 4\n",
    );
    let mcp_calls = [
        mcp_tool_call(1, "check", json!({})),
        mcp_tool_call(2, "diff", json!({"base_ref": "main"})),
    ];
    let responses = send_mcp_requests(repo.path(), &mcp_calls);
    let check_payload = mcp_payload(&responses[0]);
    let mcp_orphans = &check_payload["report"]["source_sets"]["production"]["orphan_files"];
    assert!(orphan_finding_paths(mcp_orphans).contains(&"app/extra_orphan.py"));
    let diff_payload = mcp_payload(&responses[1]);
    assert_eq!(diff_payload["passed"], false);
    assert_eq!(
        diff_payload["report"]["source_sets"]["production"]["orphan_files"]["new"][0]["path"],
        "app/extra_orphan.py"
    );
}

#[test]
fn orphan_files_attach_codeowners_and_filter_with_owner_in_check_and_diff() {
    let (cache, repo) = init_single_entry_repo(
        "owned",
        &[
            ("src/backend_dead.ts", "export const backend = () => 2;\n"),
            (
                ".github/CODEOWNERS",
                "src/backend_dead.ts @org/backend\nsrc/frontend_dead.ts @org/frontend\n",
            ),
        ],
    );

    let check_all = check_json(repo.path(), 0);
    let check_findings = production_orphans(&check_all)["findings"]
        .as_array()
        .expect("check orphan findings");
    assert_eq!(check_findings.len(), 1);
    assert_eq!(check_findings[0]["owners"], json!(["@org/backend"]));

    let check_md = run_codeint(repo.path(), None, &["check", "--format", "markdown"], 0);
    assert!(check_md.contains("| File | Kind | Details | Owners |"));
    assert!(check_md.contains("`@org/backend`"));

    write_file(
        repo.path(),
        "src/frontend_dead.ts",
        "export const frontend = () => 3;\n",
    );
    let check_filtered = run_json(
        repo.path(),
        None,
        &["check", "--format", "json", "--owner", "@org/frontend"],
        0,
    );
    assert_eq!(
        orphan_finding_paths(production_orphans(&check_filtered)),
        vec!["src/frontend_dead.ts"]
    );

    let diff_filtered = run_json(
        repo.path(),
        Some(cache.path()),
        &[
            "diff",
            "main",
            "--format",
            "json",
            "--owner",
            "@org/frontend",
        ],
        1,
    );
    let diff_new = diff_filtered["source_sets"]["production"]["orphan_files"]["new"]
        .as_array()
        .expect("diff new orphan findings");
    assert_eq!(diff_new.len(), 1);
    assert_eq!(diff_new[0]["path"], "src/frontend_dead.ts");
    assert_eq!(diff_new[0]["owners"], json!(["@org/frontend"]));
}

#[test]
fn non_runtime_tooling_config_script_and_example_files_are_not_flagged_as_orphans() {
    let (_cache, repo) = init_single_entry_repo(
        "tooling-orphans",
        &[
            ("src/dead.ts", "export const dead = () => 2;\n"),
            ("vite.config.ts", "export default { base: '/' };\n"),
            ("scripts/release.ts", "export const release = () => 3;\n"),
            ("examples/demo.ts", "export const demo = () => 4;\n"),
            (
                ".github/scripts/check.mjs",
                "export const guard = () => 5;\n",
            ),
        ],
    );

    assert_production_orphans(repo.path(), 2, &["src/dead.ts"]);
}

fn assert_orphan_report(
    report: &Value,
    expected_entries: u64,
    expected_evaluated: u64,
    expected_paths: &[&str],
) {
    let orphan = production_orphans(report);
    assert_eq!(orphan["entry_points"], expected_entries);
    assert_eq!(orphan["evaluated_files"], expected_evaluated);
    let actual: Vec<&str> = orphan["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["path"].as_str().unwrap())
        .collect();
    assert_eq!(actual, expected_paths);
}

fn assert_production_counts_and_orphans(
    report: &Value,
    expected_files: u64,
    expected_flagged: u64,
    expected_entries: u64,
    expected_evaluated: u64,
    expected_paths: &[&str],
) {
    let production = &report["source_sets"]["production"];
    assert_eq!(production["files"], expected_files);
    assert_eq!(production["verbosity"]["flagged_lines"], expected_flagged);
    assert_orphan_report(report, expected_entries, expected_evaluated, expected_paths);
}

fn write_wasm_fixture(repo_root: &Path, relative_path: &str, bytes: &[u8]) {
    let target = repo_root.join(relative_path);
    std::fs::create_dir_all(target.parent().expect("plugin parent")).expect("create plugins dir");
    std::fs::write(&target, bytes).expect("write wasm plugin");
}

fn v05_plugin_config(entry_points: &[&str], digest: &str) -> String {
    json!({
        "entry_points": entry_points,
        "plugins": [{
            "name": "v05-lang",
            "kind": "language",
            "path": "plugins/v0_5_0_features_language_plugin.wasm",
            "sha256": digest
        }]
    })
    .to_string()
}

#[test]
fn explicit_entry_points_override_tooling_exclusion_while_preserving_production_metrics() {
    let repo = init_git_repo(&[
        (
            "package.json",
            r#"{"name": "tooling-override", "main": "./src/index.ts"}"#,
        ),
        ("src/index.ts", "export const start = () => 1;\n"),
        ("src/dead.ts", "export const dead = () => 2;\n"),
        (
            "src/script_helper.ts",
            "export const scriptHelper = () => 3;\n",
        ),
        (
            "src/config_helper.ts",
            "export const configHelper = () => 4;\n",
        ),
        (
            "scripts/cli.ts",
            "import { scriptHelper } from '../src/script_helper';\nexport const run = () => scriptHelper();\n",
        ),
        (
            "vite.config.ts",
            "import { configHelper } from './src/config_helper';\nexport function pick(flag: boolean) {\n  if (flag) {\n    return configHelper();\n  } else {\n    return 0;\n  }\n}\n",
        ),
    ]);

    let baseline = check_json(repo.path(), 0);
    assert_production_counts_and_orphans(
        &baseline,
        6,
        1,
        1,
        4,
        &[
            "src/config_helper.ts",
            "src/dead.ts",
            "src/script_helper.ts",
        ],
    );

    write_file(
        repo.path(),
        "codeint.json",
        r#"{ "entry_points": ["scripts/cli.ts", "vite.config.ts"] }"#,
    );
    let overridden = check_json(repo.path(), 0);
    assert_orphan_report(&overridden, 3, 6, &["src/dead.ts"]);
}

#[test]
fn compiled_v05_wasm_plugin_tooling_files_match_builtin_and_respect_entry_points_override() {
    let wasm_bytes = sandbox_probe_bytes("v0_5_0_features_language_plugin.wasm");
    let digest = sha256_hex(&sha256(&wasm_bytes));
    let base_config = v05_plugin_config(&["src/main.v05"], &digest);
    let repo = init_git_repo(&[
        ("codeint.json", base_config.as_str()),
        ("src/main.v05", "main\n"),
        ("src/dead.v05", "dead\n"),
        ("build.config.v05", "NOOP_FLAG\n"),
        ("scripts/helper.v05", "helper\n"),
    ]);
    write_wasm_fixture(
        repo.path(),
        "plugins/v0_5_0_features_language_plugin.wasm",
        &wasm_bytes,
    );

    let report = check_json(repo.path(), 0);
    assert_production_counts_and_orphans(&report, 4, 1, 1, 2, &["src/dead.v05"]);

    let override_config = v05_plugin_config(
        &["src/main.v05", "build.config.v05", "scripts/helper.v05"],
        &digest,
    );
    write_file(repo.path(), "codeint.json", &override_config);

    let overridden = check_json(repo.path(), 0);
    assert_orphan_report(&overridden, 3, 4, &["src/dead.v05"]);
}

#[test]
fn non_workspace_subdirectory_package_excludes_package_tooling_from_orphans() {
    let repo = init_git_repo(&[
        (
            "frontend/package.json",
            r#"{"name": "frontend", "main": "./src/index.ts"}"#,
        ),
        ("frontend/src/index.ts", "export const start = () => 1;\n"),
        ("frontend/src/dead.ts", "export const dead = () => 2;\n"),
        ("frontend/vite.config.ts", "export default { base: '/' };\n"),
        (
            "frontend/scripts/release.ts",
            "export const release = () => 3;\n",
        ),
    ]);

    assert_production_orphans(repo.path(), 2, &["frontend/src/dead.ts"]);
}

#[test]
fn folder_import_language_plugin_marks_all_imported_folder_files_reachable_and_flags_orphans() {
    let wasm_bytes = sandbox_probe_bytes("folder_import_language_plugin.wasm");
    let digest = sha256_hex(&sha256(&wasm_bytes));
    let config = json!({
        "plugins": [{
            "name": "folder-import-lang",
            "kind": "language",
            "path": "plugins/folder_import_language_plugin.wasm",
            "sha256": digest
        }]
    })
    .to_string();
    let repo = init_git_repo(&[
        ("codeint.json", config.as_str()),
        ("fld.workspace", "entry: app/main.fld\n"),
        ("app/main.fld", "use core\nuse solo\nfn main()\n"),
        ("core/alpha.fld", "fn alpha()\n"),
        ("core/beta.fld", "use nested\nfn beta()\n"),
        ("core/alpha_test.fld", "use helpers\nfn test_alpha()\n"),
        ("nested/first.fld", "fn first()\n"),
        ("nested/second.fld", "fn second()\n"),
        ("solo/only.fld", "fn only()\n"),
        ("unused/orphan_a.fld", "fn orphan_a()\n"),
        ("unused/orphan_b.fld", "fn orphan_b()\n"),
        ("helpers/mock_a.fld", "fn mock_a()\n"),
        ("helpers/mock_b.fld", "use helpers_deep\nfn mock_b()\n"),
        ("helpers_deep/deep_a.fld", "fn deep_a()\n"),
        ("helpers_deep/deep_b.fld", "fn deep_b()\n"),
        ("tests/suite_test.fld", "use helpers\nfn test_helpers()\n"),
    ]);
    let plugin_path = repo
        .path()
        .join("plugins/folder_import_language_plugin.wasm");
    std::fs::create_dir_all(plugin_path.parent().expect("plugin parent"))
        .expect("create plugins dir");
    std::fs::write(&plugin_path, &wasm_bytes).expect("write folder import wasm plugin");

    let report = check_json(repo.path(), 0);
    let orphan = production_orphans(&report);
    assert_eq!(orphan["evaluated_files"], 12);
    assert_eq!(orphan["entry_points"], 1);
    assert_eq!(orphan["orphan_files"], 6);
    assert_eq!(orphan["unreferenced"], 2);
    assert_eq!(orphan["test_only"], 4);

    let findings = orphan["findings"].as_array().expect("orphan findings");
    let expected_importers: &[&str] = &["core/alpha_test.fld", "tests/suite_test.fld"];
    let observed: Vec<(&str, &str, Vec<&str>)> = findings
        .iter()
        .map(|entry| {
            let importers = entry
                .get("test_importers")
                .and_then(Value::as_array)
                .map(|list| {
                    list.iter()
                        .map(|item| item.as_str().expect("test importer path"))
                        .collect()
                })
                .unwrap_or_default();
            (
                entry["path"].as_str().expect("finding path"),
                entry["kind"].as_str().expect("finding kind"),
                importers,
            )
        })
        .collect();
    let expected: Vec<(&str, &str, &[&str])> = vec![
        ("helpers/mock_a.fld", "test-only", expected_importers),
        ("helpers/mock_b.fld", "test-only", expected_importers),
        ("helpers_deep/deep_a.fld", "test-only", expected_importers),
        ("helpers_deep/deep_b.fld", "test-only", expected_importers),
        ("unused/orphan_a.fld", "unreferenced", &[]),
        ("unused/orphan_b.fld", "unreferenced", &[]),
    ];
    assert_eq!(
        observed
            .iter()
            .map(|(path, kind, importers)| (*path, *kind, importers.as_slice()))
            .collect::<Vec<_>>(),
        expected
    );
}

fn assert_exit_2_stderr(dir: &Path, args: &[&str], expected_fragments: &[&str]) {
    let output = crate::common::codeint_command()
        .args(args)
        .current_dir(dir)
        .output()
        .expect("run codeint");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(2),
        "expected exit 2 for {args:?}, got {:?}; stderr: {stderr}",
        output.status.code()
    );
    for fragment in expected_fragments {
        assert!(
            stderr.contains(fragment),
            "expected {fragment:?} in stderr for {args:?}: {stderr}"
        );
    }
}

#[test]
fn rejects_non_production_orphan_files_budgets_and_regression_limits_while_allowing_production() {
    let (cache, repo) = init_single_entry_repo(
        "prod-only-orphans",
        &[("src/live.ts", "export const live = () => 2;\n")],
    );

    write_file(
        repo.path(),
        "codeint.json",
        r#"{
  "diff_checks": { "loosened_checks": false },
  "budgets": { "production": { "orphan_files": 1 } },
  "regression_limits": {
    "orphan_files": { "ratio_rise": 0.05 },
    "production": { "orphan_files": { "new_findings": "any_new_finding" } }
  }
}"#,
    );
    let _ = check_json(repo.path(), 0);
    let _ = diff_main_json(repo.path(), cache.path(), 0);
    let _ = run_codeint(
        repo.path(),
        None,
        &[
            "config",
            "--resolved",
            "--budget",
            "production.orphan_files=0.5",
        ],
        0,
    );

    for source_set in ["test", "generated", "vendored"] {
        write_file(
            repo.path(),
            "codeint.json",
            &format!(r#"{{ "budgets": {{ "{source_set}": {{ "orphan_files": 0.2 }} }} }}"#),
        );
        let budget_key = format!("budgets.{source_set}.orphan_files");
        assert_exit_2_stderr(
            repo.path(),
            &["check"],
            &[&budget_key, "Orphan files", "Production"],
        );

        write_file(
            repo.path(),
            "codeint.json",
            &format!(
                r#"{{ "regression_limits": {{ "{source_set}": {{ "orphan_files": {{ "ratio_rise": 0.05 }} }} }} }}"#
            ),
        );
        let limit_key = format!("regression_limits.{source_set}.orphan_files");
        assert_exit_2_stderr(
            repo.path(),
            &["diff", "main"],
            &[&limit_key, "Orphan files", "Production"],
        );
    }

    write_file(repo.path(), "codeint.json", "{}");
    assert_exit_2_stderr(
        repo.path(),
        &["config", "--resolved", "--budget", "test.orphan_files=0.2"],
        &["test.orphan_files", "Orphan files", "Production"],
    );
}

fn assert_type_only_orphan_and_cycle_result(
    files: &[(&str, &str)],
    expected_evaluated: usize,
    expected_orphans: &[&str],
) {
    let repo = init_git_repo(files);
    let report = check_json(repo.path(), 0);
    let prod = &report["source_sets"]["production"];
    let orphan = &prod["orphan_files"];
    assert_eq!(orphan["evaluated_files"], expected_evaluated);
    assert_eq!(orphan_finding_paths(orphan), expected_orphans);
    assert_eq!(orphan["orphan_files"], expected_orphans.len());
    assert_eq!(orphan["metric_version"], 4);
    assert_eq!(prod["import_cycles"]["modules_in_import_cycles"], 0);
    assert_eq!(
        prod["import_cycles"]["findings"]
            .as_array()
            .expect("cycle findings")
            .len(),
        0
    );
}

#[test]
fn type_only_imports_make_modules_reachable_without_forming_import_cycles() {
    let ts_files: &[(&str, &str)] = &[
        (
            "package.json",
            r#"{ "name": "type-only-orphans", "main": "src/index.ts" }"#,
        ),
        (
            "src/index.ts",
            "import type { User } from './types';\nexport type { Config } from './config-types';\nimport { type Token } from './inline-types';\nexport type * from './star-types';\nimport { helper } from './cycle-a';\nexport function run(u: User, t: Token): string { return helper() + u.id + t.raw; }\n",
        ),
        (
            "src/types.ts",
            "import type { BaseId } from './base-types';\nexport interface User { id: BaseId; }\n",
        ),
        ("src/base-types.ts", "export type BaseId = string;\n"),
        (
            "src/config-types.ts",
            "export interface Config { enabled: boolean; }\n",
        ),
        (
            "src/inline-types.ts",
            "export interface Token { raw: string; }\n",
        ),
        (
            "src/star-types.ts",
            "export interface StarMeta { tag: string; }\n",
        ),
        (
            "src/cycle-a.ts",
            "import type { CycleB } from './cycle-b';\nexport interface CycleA { next?: CycleB; }\nexport function helper(): string { return 'ok'; }\n",
        ),
        (
            "src/cycle-b.ts",
            "import type { CycleA } from './cycle-a';\nexport interface CycleB { prev?: CycleA; }\n",
        ),
        ("src/dead.ts", "export interface Unused { x: number; }\n"),
    ];
    let py_files: &[(&str, &str)] = &[
        ("codeint.yaml", "entry_points:\n  - app/main.py\n"),
        ("pyproject.toml", "[project]\nname = 'type-checking-demo'\n"),
        (
            "app/main.py",
            "from typing import TYPE_CHECKING\nif TYPE_CHECKING:\n    from app.schemas import UserSchema\n\ndef run() -> int:\n    return 1\n",
        ),
        (
            "app/schemas.py",
            "from typing import TYPE_CHECKING\nif TYPE_CHECKING:\n    from app.main import run\n\nclass UserSchema:\n    pass\n",
        ),
        ("app/dead.py", "class Unused:\n    pass\n"),
    ];

    for (files, expected_evaluated, expected_orphans) in [
        (ts_files, 9, ["src/dead.ts"].as_slice()),
        (py_files, 3, ["app/dead.py"].as_slice()),
    ] {
        assert_type_only_orphan_and_cycle_result(files, expected_evaluated, expected_orphans);
    }
}
