use serde_json::json;

use super::{init_git_repo, trace_json};

#[test]
fn trace_selects_package_exports_by_runtime_import_kind() {
    let repo = init_git_repo(&[
        (
            "package.json",
            r#"{"private":true,"workspaces":["packages/*"]}"#,
        ),
        (
            "packages/dual/package.json",
            r#"{"name":"dual","exports":{
                ".":{"require":"./c.cjs","import":"./e.mjs"},
                "./reverse":{"import":"./e.mjs","require":"./c.cjs"}
            }}"#,
        ),
        ("packages/dual/e.mjs", "export default 'esm';"),
        ("packages/dual/c.cjs", "module.exports = 'cjs';"),
        ("main.mjs", "import 'dual';"),
        ("main.cjs", "require('dual/reverse');"),
        (
            "mixed.mjs",
            "import { createRequire } from 'node:module';\n\
             const require = createRequire(import.meta.url);\n\
             import('dual');\n\
             require('dual');",
        ),
    ]);

    for (source, target, connected) in [
        ("main.mjs", "packages/dual/e.mjs", true),
        ("main.mjs", "packages/dual/c.cjs", false),
        ("main.cjs", "packages/dual/c.cjs", true),
        ("main.cjs", "packages/dual/e.mjs", false),
        ("mixed.mjs", "packages/dual/e.mjs", true),
        ("mixed.mjs", "packages/dual/c.cjs", true),
    ] {
        let trace = trace_json(repo.path(), &[source, target]);
        assert_eq!(trace["connected"], connected, "{source} to {target}");
        if connected {
            assert_eq!(trace["paths"], json!([[source, target]]));
        }
    }
}
