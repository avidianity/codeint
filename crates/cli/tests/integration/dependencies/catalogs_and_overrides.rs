use serde_json::Value;

use crate::common::init_git_repo;
use crate::dependencies::expect_json;

fn assert_catalog_override_findings(files: &[(&str, &str)], expected: &[(&str, &str, &str)]) {
    let repo = init_git_repo(files);
    let report = expect_json(repo.path(), None, &["check", "--format", "json"], 0);
    let actual: Vec<(String, String, String)> =
        report["dependencies"]["dependency_catalogs_and_overrides"]["findings"]
            .as_array()
            .expect("dependency_catalogs_and_overrides findings list")
            .iter()
            .map(|entry: &Value| {
                (
                    entry["kind"].as_str().expect("kind").to_owned(),
                    entry["manifest"].as_str().expect("manifest").to_owned(),
                    entry["dependency"].as_str().expect("dependency").to_owned(),
                )
            })
            .collect();
    let expected: Vec<(String, String, String)> = expected
        .iter()
        .map(|(kind, manifest, dep)| {
            (
                (*kind).to_owned(),
                (*manifest).to_owned(),
                (*dep).to_owned(),
            )
        })
        .collect();
    assert_eq!(actual, expected);
}

#[test]
fn pnpm_workspace_catalogs_report_unused_and_missing_entries() {
    assert_catalog_override_findings(
        &[
            (
                "pnpm-workspace.yaml",
                "packages:\n  - 'packages/*'\ncatalog:\n  zod: '^3.23.0'\n  unused-default: '^1.0.0'\ncatalogs:\n  react18:\n    react: '^18.3.0'\n    unused-named: '^2.0.0'\n",
            ),
            ("package.json", r#"{"name": "pnpm-root", "private": true}"#),
            (
                "packages/app/package.json",
                r#"{
                    "name": "@acme/app",
                    "dependencies": {
                        "zod": "catalog:",
                        "react": "catalog:react18",
                        "missing-default": "catalog:",
                        "missing-named": "catalog:react18",
                        "missing-catalog": "catalog:nonexistent"
                    }
                }"#,
            ),
            (
                "packages/app/src/index.ts",
                "import { z } from 'zod';\nimport React from 'react';\nimport a from 'missing-default';\nimport b from 'missing-named';\nimport c from 'missing-catalog';\nexport const out = [z, React, a, b, c];\n",
            ),
        ],
        &[
            (
                "unused_catalog_entry",
                "pnpm-workspace.yaml",
                "unused-default",
            ),
            (
                "unused_catalog_entry",
                "pnpm-workspace.yaml",
                "unused-named",
            ),
            (
                "missing_catalog_entry",
                "packages/app/package.json",
                "missing-catalog",
            ),
            (
                "missing_catalog_entry",
                "packages/app/package.json",
                "missing-default",
            ),
            (
                "missing_catalog_entry",
                "packages/app/package.json",
                "missing-named",
            ),
        ],
    );
}

#[test]
fn bun_package_json_catalogs_and_resolutions_report_findings() {
    assert_catalog_override_findings(
        &[
            (
                "package.json",
                r#"{
                    "name": "bun-root",
                    "private": true,
                    "workspaces": ["packages/*"],
                    "catalog": {
                        "zod": "^3.23.0",
                        "stale-cat": "^1.0.0"
                    },
                    "catalogs": {
                        "ui": {
                            "clsx": "^2.0.0"
                        }
                    },
                    "overrides": {
                        "zod": "3.23.8",
                        "unused-override-pkg": "1.0.0",
                        "bad>>key": "1.0.0"
                    },
                    "resolutions": {
                        "clsx": "2.1.0",
                        "stale-resolution": "1.0.0"
                    }
                }"#,
            ),
            (
                "packages/web/package.json",
                r#"{
                    "name": "@acme/web",
                    "dependencies": {
                        "zod": "catalog:",
                        "clsx": "catalog:ui",
                        "ghost": "catalog:ui"
                    }
                }"#,
            ),
            (
                "packages/web/src/index.ts",
                "import { z } from 'zod';\nimport clsx from 'clsx';\nimport ghost from 'ghost';\nexport const out = [z, clsx, ghost];\n",
            ),
        ],
        &[
            ("misconfigured_override", "package.json", "bad>>key"),
            ("unused_catalog_entry", "package.json", "stale-cat"),
            ("unused_override", "package.json", "stale-resolution"),
            ("unused_override", "package.json", "unused-override-pkg"),
            (
                "missing_catalog_entry",
                "packages/web/package.json",
                "ghost",
            ),
        ],
    );
}

#[test]
fn npm_and_pnpm_overrides_credit_lockfile_and_flag_unused_and_broken_keys() {
    assert_catalog_override_findings(
        &[
            (
                "pnpm-workspace.yaml",
                "packages:\n  - 'packages/*'\noverrides:\n  'zod>sub-pkg': '1.2.3'\n  'orphan-pnpm-override': '1.0.0'\n  'broken@': '1.0.0'\n",
            ),
            (
                "package.json",
                r#"{
                    "name": "root",
                    "private": true,
                    "overrides": {
                        "transitive-locked": "2.0.0",
                        "stale-npm-override": "1.0.0"
                    },
                    "pnpm": {
                        "overrides": {
                            "stale-pnpm-pkg-override": "1.0.0"
                        }
                    }
                }"#,
            ),
            (
                "package-lock.json",
                r#"{
                    "lockfileVersion": 3,
                    "packages": {
                        "": { "name": "root" },
                        "node_modules/transitive-locked": { "version": "2.0.0" }
                    }
                }"#,
            ),
            (
                "packages/app/package.json",
                r#"{"name": "@acme/app", "dependencies": {"zod": "^3.23.0"}}"#,
            ),
            (
                "packages/app/src/index.ts",
                "import { z } from 'zod';\nexport const schema = z.string();\n",
            ),
        ],
        &[
            ("unused_override", "package.json", "stale-npm-override"),
            ("unused_override", "package.json", "stale-pnpm-pkg-override"),
            ("misconfigured_override", "pnpm-workspace.yaml", "broken@"),
            (
                "unused_override",
                "pnpm-workspace.yaml",
                "orphan-pnpm-override",
            ),
        ],
    );
}

#[test]
fn cargo_workspace_dependencies_report_unused_entries_only() {
    assert_catalog_override_findings(
        &[
            (
                "Cargo.toml",
                "[workspace]\nmembers = [\"crates/app\"]\n\n[workspace.dependencies]\nserde = \"1.0\"\nunused-ws-crate = \"0.5\"\n",
            ),
            (
                "crates/app/Cargo.toml",
                "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nserde = { workspace = true }\n",
            ),
            (
                "crates/app/src/lib.rs",
                "pub fn ok() -> usize { serde::de::value::Error::custom(\"x\").to_string().len() }\n",
            ),
        ],
        &[("unused_override", "Cargo.toml", "unused-ws-crate")],
    );
}

#[test]
fn go_replace_and_csharp_central_packages_report_unused_entries() {
    assert_catalog_override_findings(
        &[
            (
                "go.mod",
                "module example.com/app\n\ngo 1.22\n\nrequire example.com/used v1.0.0\n\nreplace (\n\texample.com/used => example.com/used-fork v1.0.1\n\texample.com/stale => example.com/stale-fork v1.0.0\n)\n",
            ),
            (
                "main.go",
                "package main\n\nimport \"example.com/used\"\n\nfunc main() { _ = used.Value }\n",
            ),
        ],
        &[("unused_override", "go.mod", "example.com/stale")],
    );

    assert_catalog_override_findings(
        &[
            (
                "Directory.Packages.props",
                "<Project>\n  <PropertyGroup>\n    <ManagePackageVersionsCentrally>true</ManagePackageVersionsCentrally>\n  </PropertyGroup>\n  <ItemGroup>\n    <PackageVersion Include=\"Newtonsoft.Json\" Version=\"13.0.3\" />\n    <PackageVersion Include=\"Stale.Package\" Version=\"1.0.0\" />\n  </ItemGroup>\n</Project>\n",
            ),
            (
                "App/App.csproj",
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <ItemGroup>\n    <PackageReference Include=\"Newtonsoft.Json\" />\n  </ItemGroup>\n</Project>\n",
            ),
            (
                "App/Program.cs",
                "using Newtonsoft.Json;\npublic class Program { public static string Run() => JsonConvert.SerializeObject(1); }\n",
            ),
        ],
        &[(
            "unused_override",
            "Directory.Packages.props",
            "Stale.Package",
        )],
    );
}
