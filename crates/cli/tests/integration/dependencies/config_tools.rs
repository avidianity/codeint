use serde_json::json;

use super::{assert_language_hygiene, dep_names, expect_json};
use crate::common::init_git_repo;

const MINIMAL_TS: &str = "export const value = 1;\n";
const MINIMAL_DART: &str = "int answer() => 42;\n";

fn assert_config_credit_toggle(
    manifest_file: (&str, &str),
    source_file: (&str, &str),
    config_files: &[(&str, &str)],
    unused_with_configs: &[&str],
    unused_without_configs: &[&str],
) {
    let mut with_configs = vec![manifest_file, source_file];
    with_configs.extend_from_slice(config_files);
    assert_language_hygiene(&with_configs, unused_with_configs, &[], &[]);
    assert_language_hygiene(
        &[manifest_file, source_file],
        unused_without_configs,
        &[],
        &[],
    );
}

#[test]
fn ts_tsconfig_credits_typescript_extends_and_types_only_when_referenced() {
    let pkg = json!({
        "name": "tsconfig-app",
        "devDependencies": {
            "typescript": "^5.8.0",
            "@tsconfig/node20": "^20.1.0",
            "bun-types": "^1.2.0",
            "unused-dep": "^1.0.0"
        }
    })
    .to_string();
    let tsconfig = r#"{"extends":"@tsconfig/node20/tsconfig.json","compilerOptions":{"strict":true,"types":["bun-types"]}}"#;

    assert_config_credit_toggle(
        ("package.json", &pkg),
        ("src/index.ts", MINIMAL_TS),
        &[("tsconfig.json", tsconfig)],
        &["unused-dep"],
        &["@tsconfig/node20", "bun-types", "typescript", "unused-dep"],
    );
}

#[test]
fn ts_postcss_tailwind_css_and_components_json_credit_only_referenced_packages() {
    let pkg = json!({
        "name": "styles-app",
        "dependencies": { "tw-animate-css": "^1.0.0" },
        "devDependencies": {
            "postcss": "^8.5.0",
            "@tailwindcss/postcss": "^4.0.0",
            "tailwindcss": "^4.0.0",
            "@tailwindcss/typography": "^0.5.0",
            "shadcn": "^2.0.0",
            "unused-css-pkg": "^1.0.0"
        }
    })
    .to_string();
    let postcss = "export default { plugins: { \"@tailwindcss/postcss\": {} } };\n";
    let globals_css = "@import \"tailwindcss\";\n@import \"tw-animate-css\";\n@plugin \"@tailwindcss/typography\";\n";
    let components = r#"{"style":"new-york","tailwind":{"css":"src/globals.css"}}"#;

    assert_config_credit_toggle(
        ("package.json", &pkg),
        ("src/index.ts", MINIMAL_TS),
        &[
            ("postcss.config.mjs", postcss),
            ("src/globals.css", globals_css),
            ("components.json", components),
        ],
        &["unused-css-pkg"],
        &[
            "@tailwindcss/postcss",
            "@tailwindcss/typography",
            "postcss",
            "shadcn",
            "tailwindcss",
            "tw-animate-css",
            "unused-css-pkg",
        ],
    );
}

#[test]
fn ts_playwright_and_vitest_configs_credit_runners_and_environments_only_when_present() {
    let pkg = json!({
        "name": "test-tools-app",
        "devDependencies": {
            "playwright": "^1.50.0",
            "@playwright/test": "^1.50.0",
            "vitest": "^3.0.0",
            "jsdom": "^26.0.0",
            "@vitest/coverage-v8": "^3.0.0",
            "happy-dom": "^17.0.0",
            "unused-test-dep": "^1.0.0"
        }
    })
    .to_string();
    let playwright_cfg = "export default { testDir: './e2e' };\n";
    let vitest_cfg =
        "export default { test: { environment: 'jsdom', coverage: { provider: 'v8' } } };\n";

    assert_config_credit_toggle(
        ("package.json", &pkg),
        ("src/index.ts", MINIMAL_TS),
        &[
            ("playwright.config.ts", playwright_cfg),
            ("vitest.config.ts", vitest_cfg),
        ],
        &["happy-dom", "unused-test-dep"],
        &[
            "@playwright/test",
            "@vitest/coverage-v8",
            "happy-dom",
            "jsdom",
            "playwright",
            "unused-test-dep",
            "vitest",
        ],
    );
}

#[test]
fn ts_commitlint_and_eslint_configs_credit_cli_extends_and_plugins_only_when_referenced() {
    let pkg = json!({
        "name": "lint-tools-app",
        "devDependencies": {
            "@commitlint/cli": "^19.0.0",
            "@commitlint/config-conventional": "^19.0.0",
            "eslint": "^9.0.0",
            "eslint-config-next": "^15.0.0",
            "eslint-plugin-react": "^7.37.0",
            "@typescript-eslint/eslint-plugin": "^8.0.0",
            "@typescript-eslint/parser": "^8.0.0",
            "eslint-config-prettier": "^10.0.0"
        }
    })
    .to_string();
    let commitlint_cfg = "export default { extends: ['@commitlint/config-conventional'] };\n";
    let eslint_cfg = json!({
        "extends": ["next/core-web-vitals", "plugin:react/recommended"],
        "plugins": ["@typescript-eslint"],
        "parser": "@typescript-eslint/parser"
    })
    .to_string();

    assert_config_credit_toggle(
        ("package.json", &pkg),
        ("src/index.ts", MINIMAL_TS),
        &[
            ("commitlint.config.mjs", commitlint_cfg),
            (".eslintrc.json", &eslint_cfg),
        ],
        &["eslint-config-prettier"],
        &[
            "@commitlint/cli",
            "@commitlint/config-conventional",
            "@typescript-eslint/eslint-plugin",
            "@typescript-eslint/parser",
            "eslint",
            "eslint-config-next",
            "eslint-config-prettier",
            "eslint-plugin-react",
        ],
    );
}

#[test]
fn ts_nextjs_app_profile_credits_next_and_react_dom_only_when_active() {
    let pkg = json!({
        "name": "next-app",
        "dependencies": {
            "next": "^15.0.0",
            "react": "^19.0.0",
            "react-dom": "^19.0.0",
            "unused-runtime": "^1.0.0"
        }
    })
    .to_string();
    let page = "import React from 'react';\nexport default function Page() { return React.createElement('div'); }\n";

    let active_repo = init_git_repo(&[("package.json", &pkg), ("app/page.tsx", page)]);
    let active_report = expect_json(active_repo.path(), None, &["check", "--format", "json"], 0);
    assert_eq!(
        dep_names(&active_report["dependencies"], "unused_dependencies"),
        ["unused-runtime"]
    );

    let inactive_repo = init_git_repo(&[("package.json", &pkg), ("src/index.tsx", page)]);
    let inactive_report = expect_json(
        inactive_repo.path(),
        None,
        &["check", "--format", "json"],
        0,
    );
    assert_eq!(
        dep_names(&inactive_report["dependencies"], "unused_dependencies"),
        ["next", "react-dom", "unused-runtime"]
    );
}

#[test]
fn dart_analysis_options_and_build_yaml_credit_only_referenced_packages() {
    let pubspec = "name: sample_app\ndev_dependencies:\n  flutter_lints: ^5.0.0\n  very_good_analysis: ^7.0.0\n  build_runner: ^2.4.0\n  json_serializable: ^6.9.0\n  riverpod_generator: ^2.6.0\n  freezed: ^2.5.0\n";
    let analysis_options = "include: package:flutter_lints/flutter.yaml\n";
    let build_yaml = "targets:\n  $default:\n    builders:\n      json_serializable:\n        enabled: true\n      riverpod_generator:riverpod_generator:\n        enabled: true\n";

    assert_config_credit_toggle(
        ("pubspec.yaml", pubspec),
        ("lib/main.dart", MINIMAL_DART),
        &[
            ("analysis_options.yaml", analysis_options),
            ("build.yaml", build_yaml),
        ],
        &["freezed", "very_good_analysis"],
        &[
            "build_runner",
            "flutter_lints",
            "freezed",
            "json_serializable",
            "riverpod_generator",
            "very_good_analysis",
        ],
    );
}

#[test]
fn dart_part_generated_files_credit_build_runner_and_generators_only_when_present() {
    let pubspec = "name: sample_app\ndev_dependencies:\n  build_runner: ^2.4.0\n  json_serializable: ^6.9.0\n  source_helper: ^1.3.0\n  freezed: ^2.5.0\n  unused_dev_pkg: ^1.0.0\n";
    let model_with_parts = "part 'model.g.dart';\npart 'model.freezed.dart';\n\nclass Model {\n  final int id;\n  Model(this.id);\n}\n";

    assert_language_hygiene(
        &[
            ("pubspec.yaml", pubspec),
            ("lib/model.dart", model_with_parts),
        ],
        &["unused_dev_pkg"],
        &[],
        &[],
    );
    assert_language_hygiene(
        &[("pubspec.yaml", pubspec), ("lib/model.dart", MINIMAL_DART)],
        &[
            "build_runner",
            "freezed",
            "json_serializable",
            "source_helper",
            "unused_dev_pkg",
        ],
        &[],
        &[],
    );
}
