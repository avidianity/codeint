use serde_json::json;

use super::{assert_all_dep_metrics_empty, expect_json, init_git_repo};

#[test]
fn invalid_pnpm_manifest_preserves_package_json_workspace_links() {
    let repo = init_git_repo(&[
        (
            "package.json",
            r#"{"workspaces":["packages/*"],"dependencies":{"@app/lib":"1.0.0","lodash":"1"}}"#,
        ),
        ("pnpm-workspace.yaml", "packages: [broken\n"),
        (
            "packages/lib/package.json",
            r#"{"name":"@app/lib","main":"index.ts"}"#,
        ),
        ("packages/lib/index.ts", "export default 1;"),
        (
            "src/index.ts",
            "import lodash from 'lodash'; import local from '@app/lib'; export default [lodash, local];",
        ),
    ]);
    let trace = expect_json(
        repo.path(),
        None,
        &[
            "trace",
            "src/index.ts",
            "packages/lib/index.ts",
            "--format",
            "json",
        ],
        0,
    );
    assert_eq!(
        trace["paths"],
        json!([["src/index.ts", "packages/lib/index.ts"]])
    );
    let report = expect_json(repo.path(), None, &["check", "--format", "json"], 0);
    assert_all_dep_metrics_empty(&report["dependencies"]);
}
