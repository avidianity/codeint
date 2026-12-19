use std::fs;

use serde_json::Value;

use crate::common::{commit_all, init_git_repo, run_codeint_json, run_codeint_text};

fn production_policies(report: &Value) -> &Value {
    &report["source_sets"]["production"]["policies"]
}

fn production_policy_findings(files: &[(&str, &str)], expected_exit: i32) -> Vec<Value> {
    let repo = init_git_repo(files);
    let report = run_codeint_json(repo.path(), &["check", "--all"], expected_exit);
    production_policies(&report)["findings"]
        .as_array()
        .expect("findings array")
        .clone()
}

#[test]
fn check_without_policies_config_omits_policies_section() {
    let repo = init_git_repo(&[(
        "src/app.ts",
        "export default function run(x: string): void {\n  console.log(x);\n}\n",
    )]);
    let report = run_codeint_json(repo.path(), &["check"], 0);
    assert!(production_policies(&report).is_null());
    assert!(report["source_sets"]["test"]["policies"].is_null());
}

#[test]
fn banned_calls_respect_files_exclude_source_sets_and_ignore_comments_and_strings() {
    let repo = init_git_repo(&[
        (
            "codeint.yaml",
            r#"
policies:
  banned_calls:
    - callee: "eval"
      reason: "Dynamic evaluation is unsafe."
      replacement: "JSON.parse"
    - callee: "console.log"
      files: ["src/**"]
      exclude: ["src/cli/**"]
      reason: "Use structured logging in production."
      replacement: "logger.info"
    - callee: "child_process.exec"
      reason: "Avoid shell injection."
      replacement: "child_process.execFile"
budgets:
  production:
    policies: 0
"#,
        ),
        (
            "src/app.ts",
            r#"import * as child_process from "child_process";

export function safe(): string {
  const note = "eval('1') console.log('x')";
  return note;
}

export function unsafe(input: string): unknown {
  console.log(input);
  child_process.exec(input);
  return eval(input);
}
"#,
        ),
        (
            "src/cli/help.ts",
            "export function printHelp(): void {\n  console.log('help');\n}\n",
        ),
        (
            "tests/app.test.ts",
            "export function testHelper(): void {\n  console.log('debug');\n}\n",
        ),
    ]);

    let report = run_codeint_json(repo.path(), &["check", "--all"], 1);
    let section = production_policies(&report);
    assert_eq!(section["policy_violations"], 3);
    let findings = section["findings"].as_array().expect("findings array");
    assert_eq!(findings.len(), 3);
    let targets: Vec<&str> = findings
        .iter()
        .map(|item| item["target"].as_str().unwrap_or_default())
        .collect();
    assert!(targets.contains(&"console.log"), "targets={targets:?}");
    assert!(
        targets.contains(&"child_process.exec"),
        "targets={targets:?}"
    );
    assert!(targets.contains(&"eval"), "targets={targets:?}");
    for finding in findings {
        assert_eq!(finding["kind"], "banned-call");
        assert_eq!(finding["path"], "src/app.ts");
        assert!(finding["line"].as_u64().is_some());
        assert!(!finding["id"].as_str().unwrap_or_default().is_empty());
        assert!(!finding["reason"].as_str().unwrap_or_default().is_empty());
        assert!(finding["replacement"].as_str().is_some());
    }
    assert!(report["source_sets"]["test"]["policies"].is_null());
}

#[test]
fn banned_dependencies_flag_manifest_and_imports_and_honor_ignore_type_only() {
    let config = r#"
policies:
  banned_dependencies:
    - package: "moment"
      reason: "moment is deprecated."
      replacement: "date-fns"
    - package: "lodash*"
      ignore_type_only: true
      reason: "Use native utilities."
"#;
    let package_json = r#"{
  "name": "demo",
  "version": "1.0.0",
  "dependencies": {
    "moment": "2.30.1"
  }
}
"#;
    let app_ts = r#"import moment from "moment";
import type { Dictionary } from "lodash";

export function formatNow(): string {
  const map: Dictionary<string> = {};
  return moment().toISOString() + Object.keys(map).length;
}
"#;
    let findings = production_policy_findings(
        &[
            ("codeint.yaml", config),
            ("package.json", package_json),
            ("src/app.ts", app_ts),
        ],
        0,
    );
    assert_eq!(findings.len(), 2, "findings={findings:?}");
    assert!(findings.iter().any(|item| {
        item["kind"] == "banned-dependency"
            && item["path"] == "package.json"
            && item["line"].is_null()
            && item["target"] == "moment"
            && item["replacement"] == "date-fns"
    }));
    assert!(findings.iter().any(|item| {
        item["kind"] == "banned-dependency"
            && item["path"] == "src/app.ts"
            && item["target"] == "moment"
    }));
    assert!(
        !findings.iter().any(|item| item["target"] == "lodash"),
        "type-only lodash import should be ignored when ignore_type_only is true"
    );
}

#[test]
fn banned_exports_flag_default_and_glob_patterns_across_languages() {
    let config = r#"
policies:
  banned_exports:
    - pattern: "default"
      exclude: ["src/pages/**"]
      reason: "Use named exports."
      replacement: "export function"
    - pattern: "legacy*"
      reason: "Do not add legacy exports."
    - pattern: "*_internal"
      reason: "Keep internal symbols private."
"#;
    let app_ts = r#"export default function main(): number {
  return 1;
}

export function legacyCompute(): number {
  return 2;
}

export const helper_internal = 3;
export const cleanExport = 4;
"#;
    let page_ts = "export default function Page(): string {\n  return 'ok';\n}\n";
    let findings = production_policy_findings(
        &[
            ("codeint.yaml", config),
            ("src/app.ts", app_ts),
            ("src/pages/home.ts", page_ts),
        ],
        0,
    );
    let targets: Vec<&str> = findings
        .iter()
        .map(|item| item["target"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(targets, vec!["default", "legacyCompute", "helper_internal"]);
    for finding in findings {
        assert_eq!(finding["kind"], "banned-export");
        assert_eq!(finding["path"], "src/app.ts");
        assert!(finding["line"].as_u64().is_some());
    }
}

#[test]
fn policies_work_with_baseline_ratchet_diff_new_file_budgets_and_report_formats() {
    let config = r#"
policies:
  banned_calls:
    - callee: "eval"
      reason: "Dynamic evaluation is forbidden."
budgets:
  production:
    policies: 0
new_file_budgets:
  production:
    policies: 0
"#;
    let repo = init_git_repo(&[
        ("codeint.yaml", config),
        (
            "src/existing.ts",
            "export function legacy(code: string): unknown {\n  return eval(code);\n}\n",
        ),
    ]);

    run_codeint_text(repo.path(), &["baseline", "update"], 0);
    run_codeint_text(repo.path(), &["ratchet", "update"], 0);
    commit_all(repo.path(), "baseline and ratchet");

    let clean = run_codeint_json(repo.path(), &["check"], 0);
    assert_eq!(production_policies(&clean)["baselined_findings"], 1);

    fs::write(
        repo.path().join("src/added.ts"),
        "export function bad(code: string): unknown {\n  return eval(code);\n}\n",
    )
    .expect("write new file");

    let diff_report = run_codeint_json(repo.path(), &["diff", "HEAD"], 1);
    assert!(
        diff_report["regressions"]
            .as_array()
            .expect("regressions")
            .iter()
            .any(|item| item["metric"] == "policies")
    );
    assert!(
        diff_report["over_new_file_budget"]
            .as_array()
            .expect("over_new_file_budget")
            .iter()
            .any(|item| item["metric"] == "policies")
    );

    for format in ["text", "markdown"] {
        let (rendered, _) = run_codeint_text(repo.path(), &["check", "--format", format], 1);
        assert!(rendered.contains("Policies"), "{format}={rendered}");
    }
    let (sarif_out, _) = run_codeint_text(repo.path(), &["check", "--format", "sarif"], 1);
    let sarif: Value = serde_json::from_str(&sarif_out).expect("valid sarif");
    assert!(
        sarif["runs"][0]["results"]
            .as_array()
            .expect("sarif results")
            .iter()
            .any(|result| result["ruleId"] == "policies")
    );
    let (cc_out, _) = run_codeint_text(repo.path(), &["check", "--format", "codeclimate"], 1);
    let cc: Value = serde_json::from_str(&cc_out).expect("valid codeclimate");
    assert!(
        cc.as_array()
            .expect("codeclimate array")
            .iter()
            .any(|issue| issue["check_name"] == "codeint/policies")
    );
}

const STRUCTURAL: &str = "
policies:
  structural: [multiple-top-level-types, type-filename-mismatch, namespace-folder-mismatch]
budgets:
  production:
    policies: 0
  test:
    policies: 0
";

#[test]
fn structural_policies_use_project_namespaces_and_linked_folders() {
    let project = r#"<Project Sdk="Microsoft.NET.Sdk">
<PropertyGroup><RootNamespace>Store</RootNamespace></PropertyGroup>
<ItemGroup>
<Compile Include="../routes/**/*.cs" Link="Routes/%(RecursiveDir)%(Filename)%(Extension)" />
<Compile Include="../config/**/*.cs"><Link>Config/%(RecursiveDir)%(Filename)%(Extension)</Link></Compile>
</ItemGroup></Project>"#;
    let files = [
        ("codeint.yaml", STRUCTURAL),
        ("App/Web.csproj", project),
        (
            "App/Domain/Order.cs",
            "namespace Store.Domain { internal class Order { private class Detail {} } }",
        ),
        (
            "App/Application.Services.cs",
            "namespace Store; partial class Application {}",
        ),
        ("App/Auto.g.cs", "namespace Bad; class A {} class B {}"),
        ("App/Program.cs", "System.Console.WriteLine(1);"),
        (
            "routes/Admin/List.cs",
            "namespace Store.Routes.Admin; record List<T>(T Data);",
        ),
        ("config/Cache.cs", "namespace Store.Config; struct Cache {}"),
        ("Lib/Core.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\" />"),
        ("Lib/IFile.cs", "namespace Core; interface IFile {}"),
    ];
    assert!(production_policy_findings(&files, 0).is_empty());
    let mut broken = files.to_vec();
    broken.extend([
        (
            "App/Domain/item.cs",
            "namespace Store.domain;\nfile class Item {}\ninternal enum Status { Open }",
        ),
        (
            "routes/ListAll.cs",
            "namespace Store.routes; delegate void ListAll();",
        ),
        ("config/Setup.cs", "namespace Store; record struct Setup;"),
    ]);
    let findings = production_policy_findings(&broken, 1);
    let hits: Vec<_> = findings
        .iter()
        .map(|f| {
            (
                f["path"].as_str().unwrap(),
                f["line"].as_u64().unwrap(),
                f["kind"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(hits.len(), 6, "{findings:?}");
    for hit in [
        ("App/Domain/item.cs", 1, "namespace-folder-mismatch"),
        ("App/Domain/item.cs", 2, "type-filename-mismatch"),
        ("App/Domain/item.cs", 3, "multiple-top-level-types"),
        ("App/Domain/item.cs", 3, "type-filename-mismatch"),
        ("routes/ListAll.cs", 1, "namespace-folder-mismatch"),
        ("config/Setup.cs", 1, "namespace-folder-mismatch"),
    ] {
        assert!(hits.contains(&hit), "{hits:?}");
    }
}

#[test]
fn structural_policies_are_independent_and_cover_test_files_without_a_project() {
    let source = "class First { private class Nested {} }\npartial record class Shared;\ninterface Second {}\nrecord struct Third;\nreadonly ref struct Fourth {}\nenum Fifth {}\ndelegate (int, int) Sixth<T>(T value);";
    let repo = init_git_repo(&[("tests/Many.cs", source)]);
    let report = run_codeint_json(repo.path(), &["check", "--all"], 0);
    assert!(report["source_sets"]["test"]["policies"].is_null());
    for (rule, expected) in [
        ("multiple-top-level-types", 5),
        ("type-filename-mismatch", 6),
    ] {
        fs::write(
            repo.path().join("codeint.yaml"),
            format!("policies:\n  structural: [{rule}]\nbudgets:\n  test:\n    policies: 0\n"),
        )
        .unwrap();
        let report = run_codeint_json(repo.path(), &["check", "--all"], 1);
        let test = &report["source_sets"]["test"];
        let findings = test["policies"]["findings"].as_array().unwrap();
        assert_eq!(findings.len(), expected, "{findings:?}");
        assert!(
            findings
                .iter()
                .all(|hit| hit["kind"] == rule && hit["line"] != 2)
        );
        assert!(test.get("hazards").is_none());
    }
}

#[test]
fn linked_csharp_files_resolve_imports_without_enabling_structural_policies() {
    let repo = init_git_repo(&[
        (
            "app/X.csproj",
            r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><OutputType>Exe</OutputType></PropertyGroup><ItemGroup><Compile Include="../routes/**/*.cs" Link="Routes/%(RecursiveDir)%(Filename)%(Extension)" /></ItemGroup></Project>"#,
        ),
        ("app/Program.cs", "using X.Routes;\nApiRoutes.Map();"),
        (
            "routes/ApiRoutes.cs",
            "namespace X.Routes;\npublic static class ApiRoutes { public static void Map() {} }",
        ),
    ]);
    let report = run_codeint_json(repo.path(), &["check", "--all"], 0);
    let production = &report["source_sets"]["production"];
    assert_eq!(production["unresolved_imports"]["unresolved_imports"], 0);
    assert_eq!(production["orphan_files"]["orphan_files"], 0);
    assert!(production["policies"].is_null());
}
