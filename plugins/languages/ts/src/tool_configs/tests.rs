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

#[test]
fn scss_sass_and_less_credit_use_forward_import_and_tilde_specifiers() {
    let scss = r#"
        // @use "commented-scss";
        @use "pkg-scss/mixins" as *;
        @forward "pkg-fwd";
        @import "~pkg-tilde/reset.scss";
    "#;
    let less = r#"
        @import "pkg-less/theme.less";
        @import (reference) "~@scope/pkg-less-opt/vars.less";
    "#;
    let sass = "@import pkg-sass/base";
    assert_root_credits(
        &[
            ("src/styles/main.scss", scss),
            ("src/styles/theme.less", less),
            ("src/styles/base.sass", sass),
        ],
        &[
            "commented-scss",
            "pkg-scss",
            "pkg-fwd",
            "pkg-tilde",
            "pkg-less",
            "@scope/pkg-less-opt",
            "pkg-sass",
            "unused",
        ],
        &[
            "@scope/pkg-less-opt",
            "pkg-fwd",
            "pkg-less",
            "pkg-sass",
            "pkg-scss",
            "pkg-tilde",
        ],
    );
}

#[test]
fn embedded_sfc_style_blocks_credit_style_dependencies() {
    let vue = concat!(
        "<template><div /></template>\n",
        "<style lang=\"scss\">\n",
        "  @use \"pkg-vue-style/base\";\n",
        "</style>\n",
    );
    let svelte = concat!(
        "<div>hello</div>\n",
        "<style>\n",
        "  @import \"pkg-svelte-style/reset.css\";\n",
        "</style>\n",
    );
    let astro = concat!(
        "---\nconst x = 1;\n---\n",
        "<style lang=\"scss\">\n",
        "  @forward \"pkg-astro-style/tokens\";\n",
        "</style>\n",
    );
    assert_root_credits(
        &[
            ("src/App.vue", vue),
            ("src/Button.svelte", svelte),
            ("src/Layout.astro", astro),
        ],
        &[
            "pkg-vue-style",
            "pkg-svelte-style",
            "pkg-astro-style",
            "unused",
        ],
        &["pkg-astro-style", "pkg-svelte-style", "pkg-vue-style"],
    );
}

#[test]
fn stylesheets_handle_non_ascii_at_rules_and_quoted_directives_without_panic() {
    let scss = concat!(
        "/* user@abé.com */\n",
        "@mixin 日本語 {}\n",
        ".icon::before { content: \"@abé\"; }\n",
        ".note::before { content: \"@use fake-pkg\"; }\n",
        "@use \"real-pkg/base\";\n",
    );
    assert_root_credits(
        &[("src/styles/unicode.scss", scss)],
        &["fake-pkg", "real-pkg", "unused"],
        &["real-pkg"],
    );
}

#[test]
fn minified_css_and_scss_urls_do_not_swallow_following_imports() {
    let css = "body{background:url(https://example.com/a.png)}@import \"pkg-after-url/base.css\";";
    let scss = "body{background:url(https://example.com/a.png)}@use \"pkg-after-scss-url/base\";";
    assert_root_credits(
        &[("src/styles/min.css", css), ("src/styles/min.scss", scss)],
        &["pkg-after-url", "pkg-after-scss-url", "unused"],
        &["pkg-after-scss-url", "pkg-after-url"],
    );
}

#[test]
fn css_import_with_multibyte_utf8_at_url_prefix_boundary_does_not_panic() {
    let css = "@import ab\u{2014}c;\n@import \"real-pkg/base.css\";\n";
    assert_root_credits(
        &[("src/styles/utf8-import.css", css)],
        &["real-pkg", "unused"],
        &["real-pkg"],
    );
}
