use std::fs;

use serde_json::Value;

use crate::common::{init_git_repo, run_codeint_json, run_codeint_text};

fn production_csb(report: &Value) -> &Value {
    &report["source_sets"]["production"]["client_server_boundaries"]
}

#[test]
fn non_framework_repo_omits_client_server_boundaries() {
    let repo = init_git_repo(&[
        ("package.json", r#"{"name": "plain-lib"}"#),
        (
            "src/widget.ts",
            "'use client';\nexport const secret = process.env.DATABASE_URL;\n",
        ),
    ]);
    let report = run_codeint_json(repo.path(), &["check"], 0);
    assert!(production_csb(&report).is_null());
}

#[test]
fn nextjs_profile_reports_transitive_server_env_leak_and_mixed_barrel() {
    let repo = init_git_repo(&[
        (
            "package.json",
            r#"{"name": "web", "dependencies": {"next": "^15.0.0", "react": "^19.0.0"}}"#,
        ),
        ("next.config.mjs", "export default {};\n"),
        (
            "src/app/page.tsx",
            "import { Widget } from '../components/Widget';\nexport default function Page() { return <Widget />; }\n",
        ),
        (
            "src/components/Widget.tsx",
            "'use client';\nimport { loadData } from '../lib/api';\nimport { saveAction } from '../lib/actions';\nexport function Widget() { return <div>{loadData()}{String(saveAction)}</div>; }\n",
        ),
        (
            "src/lib/api.ts",
            "import { dbUrl } from './env';\nexport function loadData() { return dbUrl; }\n",
        ),
        (
            "src/lib/env.ts",
            "export const pub = process.env.NEXT_PUBLIC_SITE;\nexport const mode = process.env.NODE_ENV;\nexport const dbUrl = process.env.DATABASE_URL;\n",
        ),
        (
            "src/lib/actions.ts",
            "'use server';\nexport async function saveAction() { return process.env.ADMIN_SECRET; }\n",
        ),
        (
            "src/shared/index.ts",
            "export { Widget } from '../components/Widget';\nexport { saveAction } from '../lib/actions';\n",
        ),
    ]);

    let report = run_codeint_json(repo.path(), &["check"], 0);
    let section = production_csb(&report);
    assert!(
        !section.is_null(),
        "nextjs with use client must emit metric"
    );
    assert_eq!(section["violating_files"], 2);
    let findings = section["findings"].as_array().expect("findings array");
    assert_eq!(findings.len(), 2);

    let leak = findings
        .iter()
        .find(|item| item["kind"] == "server-env-leak")
        .expect("server-env-leak finding");
    assert_eq!(leak["path"], "src/components/Widget.tsx");
    assert_eq!(leak["reading_file"], "src/lib/env.ts");
    assert_eq!(leak["line"], 3);
    assert_eq!(leak["env_vars"], serde_json::json!(["DATABASE_URL"]));
    assert_eq!(
        leak["import_path"],
        serde_json::json!([
            "src/components/Widget.tsx",
            "src/lib/api.ts",
            "src/lib/env.ts"
        ])
    );

    let barrel = findings
        .iter()
        .find(|item| item["kind"] == "mixed-client-server-barrel")
        .expect("mixed-client-server-barrel finding");
    assert_eq!(barrel["path"], "src/shared/index.ts");
    assert_eq!(
        barrel["client_exports"],
        serde_json::json!(["src/components/Widget.tsx"])
    );
    assert_eq!(
        barrel["server_exports"],
        serde_json::json!(["src/lib/actions.ts"])
    );

    let sarif: Value =
        serde_json::from_str(&run_codeint_text(repo.path(), &["check", "--format", "sarif"], 0).0)
            .expect("valid sarif");
    let sarif_rule_ids: Vec<&str> = sarif["runs"][0]["results"]
        .as_array()
        .expect("sarif results")
        .iter()
        .filter_map(|entry| entry["ruleId"].as_str())
        .collect();
    assert!(sarif_rule_ids.contains(&"client_server_boundaries"));
}

#[test]
fn vite_profile_checks_import_meta_env_and_honors_custom_prefixes() {
    let repo = init_git_repo(&[
        (
            "package.json",
            r#"{"name": "vite-app", "dependencies": {"react": "^19.0.0"}, "devDependencies": {"vite": "^6.0.0"}}"#,
        ),
        ("vite.config.ts", "export default {};\n"),
        (
            "src/App.tsx",
            "'use client';\nexport const a = import.meta.env.VITE_API;\nexport const b = import.meta.env.PUBLIC_KEY;\nexport const c = import.meta.env.PRIVATE_TOKEN;\n",
        ),
    ]);

    let report = run_codeint_json(repo.path(), &["check"], 0);
    let findings = production_csb(&report)["findings"]
        .as_array()
        .expect("findings array");
    assert_eq!(findings.len(), 1);
    assert_eq!(
        findings[0]["env_vars"],
        serde_json::json!(["PRIVATE_TOKEN", "PUBLIC_KEY"])
    );

    fs::write(
        repo.path().join("codeint.yaml"),
        "client_server_boundaries:\n  public_env_prefixes:\n    - VITE_\n    - PUBLIC_\n",
    )
    .expect("write config");
    let report_custom = run_codeint_json(repo.path(), &["check"], 0);
    let custom_findings = production_csb(&report_custom)["findings"]
        .as_array()
        .expect("findings array");
    assert_eq!(custom_findings.len(), 1);
    assert_eq!(
        custom_findings[0]["env_vars"],
        serde_json::json!(["PRIVATE_TOKEN"])
    );
}

#[test]
fn diff_flags_new_client_server_boundary_finding_by_default() {
    let repo = init_git_repo(&[
        (
            "package.json",
            r#"{"name": "web", "dependencies": {"next": "^15.0.0", "react": "^19.0.0"}}"#,
        ),
        ("next.config.mjs", "export default {};\n"),
        (
            "src/Widget.tsx",
            "'use client';\nexport function Widget() { return <div>{process.env.NEXT_PUBLIC_OK}</div>; }\n",
        ),
    ]);

    fs::write(
        repo.path().join("src/Widget.tsx"),
        "'use client';\nexport function Widget() { return <div>{process.env.SECRET_KEY}</div>; }\n",
    )
    .expect("write widget");
    let diff_report = run_codeint_json(repo.path(), &["diff", "HEAD"], 1);
    let regressions = diff_report["regressions"]
        .as_array()
        .expect("regressions array");
    assert!(
        regressions
            .iter()
            .any(|item| item["metric"] == "client_server_boundaries")
    );
}
