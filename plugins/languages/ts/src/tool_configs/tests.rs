use codeint_model::language::{DeclaredDep, DepKind, Manifest};

use super::extract_manifest_used_dependencies;

fn assert_root_credits(files: &[(&str, &str)], declared: &[&str], expected: &[&str]) {
    let manifests: Vec<Manifest> = files
        .iter()
        .map(|(path, text)| Manifest {
            path: (*path).to_owned(),
            text: (*text).to_owned(),
        })
        .collect();
    let deps: Vec<DeclaredDep> = declared
        .iter()
        .map(|name| DeclaredDep {
            package_root: String::new(),
            name: (*name).to_owned(),
            kind: DepKind::Dev,
        })
        .collect();
    let actual: Vec<String> = extract_manifest_used_dependencies(&manifests, &[""], &[], &deps)
        .into_iter()
        .map(|dep| dep.name)
        .collect();
    assert_eq!(actual, expected);
}

#[test]
fn parses_jsonc_tsconfig_with_comments_and_trailing_commas() {
    let tsconfig = r#"{
        // base config
        "extends": ["@tsconfig/strictest/tsconfig.json",],
        "compilerOptions": {
            /* global types */
            "types": ["bun-types", "vitest/globals",],
        },
    }"#;
    assert_root_credits(
        &[("tsconfig.json", tsconfig)],
        &[
            "typescript",
            "@tsconfig/strictest",
            "bun-types",
            "vitest",
            "unused",
        ],
        &["@tsconfig/strictest", "bun-types", "typescript", "vitest"],
    );
}

#[test]
fn css_ignores_comments_and_relative_imports_and_credits_bare_packages() {
    let css = r#"
        /* @import "commented-out"; */
        @import "./local.css";
        @import "https://example.com/font.css";
        @import url("tailwindcss");
        @import 'shadcn/tailwind.css';
        @plugin "@tailwindcss/forms";
    "#;
    assert_root_credits(
        &[("src/app.css", css)],
        &[
            "commented-out",
            "tailwindcss",
            "shadcn",
            "@tailwindcss/forms",
            "unused",
        ],
        &["@tailwindcss/forms", "shadcn", "tailwindcss"],
    );
}

#[test]
fn tailwind_vite_eslint_flat_and_commitlint_yaml_expand_shorthands() {
    assert_root_credits(
        &[
            (
                "tailwind.config.ts",
                "export default { plugins: ['tailwindcss-animate'] };",
            ),
            (
                "vite.config.ts",
                "export default { plugins: ['@vitejs/plugin-react'] };",
            ),
            (
                "eslint.config.mjs",
                "export default [...compat.extends('next/core-web-vitals')];",
            ),
            (".commitlintrc.yaml", "extends:\n  - conventional\n"),
        ],
        &[
            "tailwindcss",
            "tailwindcss-animate",
            "vite",
            "@vitejs/plugin-react",
            "eslint",
            "eslint-config-next",
            "@commitlint/cli",
            "@commitlint/config-conventional",
            "unused",
        ],
        &[
            "@commitlint/cli",
            "@commitlint/config-conventional",
            "@vitejs/plugin-react",
            "eslint",
            "eslint-config-next",
            "tailwindcss",
            "tailwindcss-animate",
            "vite",
        ],
    );
}

#[test]
fn workspace_member_config_credits_hoisted_root_dev_dependency() {
    let declared = vec![
        DeclaredDep {
            package_root: String::new(),
            name: "typescript".to_owned(),
            kind: DepKind::Dev,
        },
        DeclaredDep {
            package_root: String::new(),
            name: "unused-root".to_owned(),
            kind: DepKind::Dev,
        },
    ];
    let used = extract_manifest_used_dependencies(
        &[Manifest {
            path: "apps/web/tsconfig.json".to_owned(),
            text: "{}".to_owned(),
        }],
        &["", "apps/web"],
        &["apps/web".to_owned()],
        &declared,
    );
    assert_eq!(used.len(), 1);
    assert_eq!(used[0].package_root, "");
    assert_eq!(used[0].name, "typescript");
}
