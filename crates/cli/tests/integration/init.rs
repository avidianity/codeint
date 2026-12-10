use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

use tempfile::TempDir;

struct Repository {
    folder: TempDir,
}

impl Repository {
    fn new() -> Repository {
        let folder = tempfile::tempdir().expect("create a temporary folder");
        crate::common::run_git(folder.path(), &["init", "--quiet"]);
        Repository { folder }
    }

    fn root(&self) -> PathBuf {
        fs::canonicalize(self.folder.path()).expect("resolve the temporary folder")
    }

    fn add(&self, relative: &str, text: &str) {
        let full = self.folder.path().join(relative);
        fs::create_dir_all(full.parent().expect("a file has a parent folder"))
            .expect("create the parent folder");
        fs::write(full, text).expect("write the file");
    }

    fn configuration(&self) -> String {
        fs::read_to_string(self.folder.path().join("codeint.jsonc")).expect("read codeint.jsonc")
    }
}

fn codeint(folder: &Path, args: &[&str]) -> Output {
    crate::common::codeint_command()
        .args(args)
        .current_dir(folder)
        .output()
        .expect("run codeint")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn assert_exit_code(output: &Output, code: i32) {
    assert_eq!(
        output.status.code(),
        Some(code),
        "standard output: {}\nstandard error: {}",
        text(&output.stdout),
        text(&output.stderr)
    );
}

fn schema_line() -> String {
    format!(
        "  \"$schema\": \"https://raw.githubusercontent.com/avidianity/codeint/v{}/schema/codeint.schema.json\",\n",
        env!("CARGO_PKG_VERSION")
    )
}

const DEFAULT_SOURCE_SETS_BUDGETS_AND_REGRESSION_LIMITS: &str = r#"  "source_sets": {
    "production": [],
    "test": [],
    "generated": [],
    "vendored": []
  },
  "budgets": {
    "production": {
      // "test_gap": 0.2
    },
    "test": {},
    "generated": {},
    "vendored": {}
  },
  "regression_limits": {}"#;

#[test]
fn init_from_a_subfolder_writes_codeint_jsonc_at_the_root_with_the_schema_link_defaults_and_each_folder_a_language_plugin_claims()
 {
    let repository = Repository::new();
    repository.add("index.js", "export const index = 1;\n");
    repository.add("src/main.ts", "export const main = 1;\n");
    repository.add("packages/web/src/app.tsx", "export const app = 1;\n");
    repository.add("docs/guide.md", "# Guide\n");
    repository.add("README.md", "# Readme\n");

    let output = codeint(&repository.root().join("packages/web"), &["init"]);

    assert_exit_code(&output, 0);
    assert_eq!(
        text(&output.stdout),
        format!(
            "Wrote {}\n",
            repository.root().join("codeint.jsonc").display()
        )
    );
    assert!(!repository.root().join("codeint.json").exists());
    assert_eq!(
        repository.configuration(),
        format!(
            "{{\n{}{DEFAULT_SOURCE_SETS_BUDGETS_AND_REGRESSION_LIMITS},\n{}",
            schema_line(),
            r#"  "languages": [
    {
      "plugin": "typescript-javascript",
      "include": [
        "index.js",
        "packages",
        "src"
      ],
      "exclude": []
    }
  ],
  "coverage_reports": []
}
"#
        )
    );
}

#[test]
fn check_accepts_the_codeint_jsonc_that_init_writes_and_measures_every_detected_file() {
    let repository = Repository::new();
    repository.add("index.js", "export const index = 1;\n");
    repository.add("src/main.ts", "export const main = 1;\n");
    repository.add("packages/web/src/app.tsx", "export const app = 1;\n");
    assert_exit_code(&codeint(&repository.root(), &["init"]), 0);

    let output = codeint(&repository.root(), &["check"]);

    assert_exit_code(&output, 0);
    assert!(
        text(&output.stdout).starts_with("files: 3\nsource_lines: 3\n"),
        "{}",
        text(&output.stdout)
    );
}

#[test]
fn init_escapes_glob_characters_in_a_folder_name_so_that_check_measures_that_folder() {
    let repository = Repository::new();
    repository.add("[draft]/notes.ts", "export const notes = 1;\n");
    repository.add("{a,b}/c.ts", "export const c = 1;\n");
    repository.add("a/hidden.ts", "export const hidden = 1;\n");
    assert_exit_code(&codeint(&repository.root(), &["init"]), 0);

    let configuration = repository.configuration();
    let output = codeint(&repository.root(), &["check"]);

    assert!(
        configuration.contains(
            "      \"include\": [\n        \"[[]draft[]]\",\n        \"a\",\n        \"[{]a,b[}]\"\n      ],\n"
        ),
        "{configuration}"
    );
    assert_exit_code(&output, 0);
    assert!(
        text(&output.stdout).starts_with("files: 3\nsource_lines: 3\n"),
        "{}",
        text(&output.stdout)
    );
}

#[test]
fn init_in_a_repository_without_files_a_language_plugin_claims_leaves_languages_out_so_that_every_plugin_measures_everything()
 {
    let repository = Repository::new();
    repository.add("README.md", "# Readme\n");

    let output = codeint(&repository.root(), &["init"]);

    assert_exit_code(&output, 0);
    assert_eq!(
        repository.configuration(),
        format!(
            "{{\n{}{DEFAULT_SOURCE_SETS_BUDGETS_AND_REGRESSION_LIMITS},\n  \"coverage_reports\": []\n}}\n",
            schema_line()
        )
    );
    assert_exit_code(&codeint(&repository.root(), &["check"]), 0);
}

fn assert_init_refuses_existing_config(file_name: &str, body: &str) {
    let repository = Repository::new();
    repository.add("src/main.ts", "export const main = 1;\n");
    repository.add(file_name, body);

    let output = codeint(&repository.root().join("src"), &["init"]);

    assert_exit_code(&output, 2);
    assert_eq!(text(&output.stdout), "");
    assert_eq!(
        text(&output.stderr),
        format!(
            "codeint: {} already exists, and codeint init never replaces it\n\
             Edit the existing {file_name}, or delete it and run codeint init again.\n",
            repository.root().join(file_name).display()
        )
    );
    assert_eq!(
        fs::read_to_string(repository.root().join(file_name)).expect("read existing config"),
        body
    );
    let other_file = if file_name == "codeint.json" {
        "codeint.jsonc"
    } else {
        "codeint.json"
    };
    assert!(!repository.root().join(other_file).exists());
}

#[test]
fn init_refuses_to_replace_an_existing_codeint_json_exits_2_and_keeps_the_file() {
    assert_init_refuses_existing_config("codeint.json", "{ \"budgets\": {} }\n");
}

#[test]
fn init_refuses_when_codeint_jsonc_already_exists_exits_2_and_keeps_the_file() {
    assert_init_refuses_existing_config("codeint.jsonc", "// keep me\n{ \"budgets\": {}, }\n");
}

#[test]
fn init_outside_a_git_repository_names_the_folder_and_exits_2_without_writing() {
    let folder = tempfile::tempdir().expect("create a temporary folder");
    let canonical = fs::canonicalize(folder.path()).expect("resolve the temporary folder");

    let output = codeint(&canonical, &["init"]);

    assert_exit_code(&output, 2);
    assert_eq!(
        text(&output.stderr),
        format!(
            "codeint: {} is not inside a Git repository\n\
             Run codeint init inside a Git repository; it writes codeint.jsonc at the root of the repository.\n",
            canonical.display()
        )
    );
    assert!(!canonical.join("codeint.jsonc").exists());
    assert!(!canonical.join("codeint.json").exists());
}

fn assert_init_starter_boundaries(files: &[(&str, &str)], expected: &[&str], forbidden: &[&str]) {
    let repository = Repository::new();
    for (relative, body) in files {
        repository.add(relative, body);
    }
    assert_exit_code(&codeint(&repository.root(), &["init"]), 0);
    let configuration = repository.configuration();
    for snippet in expected {
        assert!(configuration.contains(snippet), "{configuration}");
    }
    for snippet in forbidden {
        assert!(!configuration.contains(snippet), "{configuration}");
    }
    assert_exit_code(&codeint(&repository.root(), &["check"]), 0);
    assert_exit_code(&codeint(&repository.root(), &["config", "--resolved"]), 0);
}

#[test]
fn init_suggests_commented_out_workspace_package_zones_for_multi_package_repository_and_check_passes()
 {
    assert_init_starter_boundaries(
        &[
            (
                "package.json",
                "{\"name\": \"mono\", \"private\": true, \"workspaces\": [\"packages/*\"]}\n",
            ),
            ("packages/core/package.json", "{\"name\": \"@mono/core\"}\n"),
            ("packages/core/src/model.ts", "export const answer = 42;\n"),
            ("packages/web/package.json", "{\"name\": \"@mono/web\"}\n"),
            (
                "packages/web/src/app.ts",
                "import { answer } from '../../core/src/model';\nexport const shown = answer;\n",
            ),
        ],
        &[
            "// \"boundaries\": {\n",
            "//     \"core\": { \"patterns\": [\"packages/core/**\"] }",
            "//     \"web\": { \"patterns\": [\"packages/web/**\"] }",
            "//   \"rules\": []\n",
        ],
        &[],
    );
}

#[test]
fn init_disambiguates_colliding_workspace_package_basenames_in_starter_zones() {
    assert_init_starter_boundaries(
        &[
            (
                "Cargo.toml",
                "[workspace]\nmembers = [\"apps/web\", \"packages/web\"]\nresolver = \"2\"\n",
            ),
            (
                "apps/web/Cargo.toml",
                "[package]\nname = \"apps-web\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
            ),
            ("apps/web/src/lib.rs", "pub fn app() -> i32 { 1 }\n"),
            (
                "packages/web/Cargo.toml",
                "[package]\nname = \"packages-web\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
            ),
            ("packages/web/src/lib.rs", "pub fn pkg() -> i32 { 2 }\n"),
        ],
        &[
            "//     \"apps/web\": { \"patterns\": [\"apps/web/**\"] }",
            "//     \"packages/web\": { \"patterns\": [\"packages/web/**\"] }",
        ],
        &[],
    );
}

#[test]
fn init_suggests_commented_out_layered_preset_for_single_package_layered_repository() {
    assert_init_starter_boundaries(
        &[
            ("package.json", "{\"name\": \"shop\"}\n"),
            (
                "src/presentation/http.ts",
                "export const route = '/orders';\n",
            ),
            (
                "src/domain/order.ts",
                "import { pool } from '../infrastructure/db';\nexport const order = pool;\n",
            ),
            ("src/infrastructure/db.ts", "export const pool = 1;\n"),
        ],
        &["// \"boundaries\": { \"preset\": \"layered\" }\n"],
        &[],
    );
}

#[test]
fn init_suggests_commented_out_hexagonal_preset_for_single_package_hexagonal_repository() {
    assert_init_starter_boundaries(
        &[
            ("package.json", "{\"name\": \"billing\"}\n"),
            ("src/domain/invoice.ts", "export const invoice = 1;\n"),
            ("src/ports/ledger.ts", "export const ledger = 2;\n"),
            ("src/adapters/postgres.ts", "export const pg = 3;\n"),
        ],
        &["// \"boundaries\": { \"preset\": \"hexagonal\" }\n"],
        &[],
    );
}

#[test]
fn init_emits_no_boundary_zones_for_flat_or_single_matching_folder_repository() {
    assert_init_starter_boundaries(
        &[
            ("package.json", "{\"name\": \"flat\"}\n"),
            ("src/domain/order.ts", "export const order = 1;\n"),
            ("src/helpers/format.ts", "export const format = 2;\n"),
            ("src/main.ts", "export const main = 3;\n"),
            ("docs/api/spec.md", "# API\n"),
            ("docs/models/erd.md", "# ERD\n"),
        ],
        &[],
        &["\"boundaries\""],
    );
}

#[test]
fn init_detects_csharp_solution_with_csproj_and_sln_and_emits_valid_starter_configuration() {
    assert_init_starter_boundaries(
        &[
            (
                "Shop.sln",
                "Microsoft Visual Studio Solution File, Format Version 12.00\n",
            ),
            (
                "src/Shop.Api/Shop.Api.csproj",
                concat!(
                    "<Project Sdk=\"Microsoft.NET.Sdk.Web\">\n",
                    "  <PropertyGroup><RootNamespace>Shop.Api</RootNamespace></PropertyGroup>\n",
                    "  <ItemGroup><ProjectReference Include=\"..\\Shop.Core\\Shop.Core.csproj\" /></ItemGroup>\n",
                    "</Project>\n",
                ),
            ),
            (
                "src/Shop.Api/Program.cs",
                "using Shop.Core;\nnamespace Shop.Api;\npublic class Program { public static int Main() { return Order.Count(); } }\n",
            ),
            (
                "src/Shop.Core/Shop.Core.csproj",
                "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><RootNamespace>Shop.Core</RootNamespace></PropertyGroup></Project>\n",
            ),
            (
                "src/Shop.Core/Order.cs",
                "namespace Shop.Core;\npublic static class Order { public static int Count() { return 1; } }\n",
            ),
            (
                "tests/Shop.Tests/Shop.Tests.csproj",
                "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><IsTestProject>true</IsTestProject></PropertyGroup></Project>\n",
            ),
            (
                "tests/Shop.Tests/OrderTests.cs",
                "namespace Shop.Tests;\npublic class OrderTests { public void Smoke() {} }\n",
            ),
        ],
        &[
            "\"plugin\": \"csharp\"",
            "\"src\"",
            "\"tests\"",
            "// \"boundaries\": {\n",
            "//     \"Shop.Api\": { \"patterns\": [\"src/Shop.Api/**\"] }",
            "//     \"Shop.Core\": { \"patterns\": [\"src/Shop.Core/**\"] }",
            "//     \"Shop.Tests\": { \"patterns\": [\"tests/Shop.Tests/**\"] }",
        ],
        &[],
    );
}

#[test]
fn init_detects_single_project_csharp_slnx_repository_and_check_measures_every_cs_file() {
    let repository = Repository::new();
    repository.add(
        "Billing.slnx",
        "<Solution><Project Path=\"Billing.csproj\" /></Solution>\n",
    );
    repository.add(
        "Billing.csproj",
        "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><RootNamespace>Billing</RootNamespace></PropertyGroup></Project>\n",
    );
    repository.add(
        "Program.cs",
        "using Billing.Services;\nnamespace Billing;\npublic class Program { public static int Main() { return InvoiceService.Total(); } }\n",
    );
    repository.add(
        "Services/InvoiceService.cs",
        "namespace Billing.Services;\npublic static class InvoiceService { public static int Total() { return 42; } }\n",
    );

    assert_exit_code(&codeint(&repository.root(), &["init"]), 0);
    let configuration = repository.configuration();
    assert!(
        configuration.contains("\"plugin\": \"csharp\"")
            && configuration.contains("\"Program.cs\"")
            && configuration.contains("\"Services\""),
        "{configuration}"
    );
    assert!(!configuration.contains("\"boundaries\""), "{configuration}");

    let check = codeint(&repository.root(), &["check", "--format", "json"]);
    assert_exit_code(&check, 0);
    let parsed: serde_json::Value =
        serde_json::from_slice(&check.stdout).expect("check JSON output");
    assert_eq!(parsed["files"], 2);
}

#[test]
fn init_on_sql_repository_lists_mssql_in_dialects_sql_starter_hint_across_commented_formats() {
    let expected_hint = "dialects.sql (postgresql, mysql, sqlite, duckdb, mssql)";

    let jsonc_repo = Repository::new();
    jsonc_repo.add(
        "db/schema.sql",
        "CREATE TABLE [dbo].[Orders] ([Id] INT PRIMARY KEY)\n",
    );
    assert_exit_code(&codeint(&jsonc_repo.root(), &["init"]), 0);
    let jsonc = jsonc_repo.configuration();
    assert!(jsonc.contains(expected_hint), "{jsonc}");
    assert!(
        jsonc.contains("// \"dialects\": { \"sql\": [] }"),
        "{jsonc}"
    );
    assert_exit_code(&codeint(&jsonc_repo.root(), &["check"]), 0);

    for (format, file_name) in [("toml", "codeint.toml"), ("yaml", "codeint.yaml")] {
        let repo = Repository::new();
        repo.add(
            "db/schema.sql",
            "CREATE TABLE [dbo].[Orders] ([Id] INT PRIMARY KEY)\n",
        );
        assert_exit_code(&codeint(&repo.root(), &["init", "--format", format]), 0);
        let text = fs::read_to_string(repo.root().join(file_name)).expect("read starter config");
        assert!(text.contains(expected_hint), "{format}: {text}");
        assert_exit_code(&codeint(&repo.root(), &["check"]), 0);
    }
}
