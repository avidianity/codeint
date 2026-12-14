use std::fs;

use serde_json::Value;

use crate::common::{codeint_command, init_git_repo};

#[test]
fn fix_dry_run_previews_unified_diff_and_fix_applies_package_json_edits() {
    let package_json = concat!(
        "{\n",
        "  \"name\": \"sample-app\",\n",
        "  \"version\": \"1.0.0\",\n",
        "  \"dependencies\": {\n",
        "    \"lodash\": \"^4.17.21\",\n",
        "    \"left-pad\": \"^1.3.0\"\n",
        "  },\n",
        "  \"devDependencies\": {\n",
        "    \"chalk\": \"^5.3.0\",\n",
        "    \"vitest\": \"^2.0.0\"\n",
        "  }\n",
        "}\n",
    );
    let repo = init_git_repo(&[
        ("package.json", package_json),
        (
            "src/index.ts",
            "import _ from 'lodash';\nimport chalk from 'chalk';\nexport const out = chalk.green(_.trim(' hi '));\n",
        ),
        (
            "src/index.test.ts",
            "import { describe } from 'vitest';\ndescribe('ok', () => {});\n",
        ),
    ]);

    let check_json_out = codeint_command()
        .args(["check", "--format", "json"])
        .current_dir(repo.path())
        .output()
        .expect("run codeint check --format json");
    let check_json: Value =
        serde_json::from_slice(&check_json_out.stdout).expect("parse check JSON");
    assert_eq!(
        check_json["dependencies"]["unused_dependencies"]["findings"][0]["auto_fixable"],
        true
    );
    assert_eq!(
        check_json["dependencies"]["dev_in_production_dependencies"]["findings"][0]["auto_fixable"],
        true
    );

    let check_toon_out = codeint_command()
        .args(["check", "--format", "toon"])
        .current_dir(repo.path())
        .output()
        .expect("run codeint check --format toon");
    let check_toon = String::from_utf8(check_toon_out.stdout).expect("valid UTF-8 TOON");
    assert!(check_toon.contains("auto_fixable: true"));

    let dry_run = codeint_command()
        .args(["fix", "--dry-run"])
        .current_dir(repo.path())
        .output()
        .expect("run codeint fix --dry-run");
    assert_eq!(
        dry_run.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&dry_run.stderr)
    );
    let diff = String::from_utf8(dry_run.stdout).expect("valid UTF-8 diff");
    assert!(diff.contains("--- a/package.json"), "diff:\n{diff}");
    assert!(diff.contains("+++ b/package.json"), "diff:\n{diff}");
    assert!(diff.contains("@@ "), "diff:\n{diff}");
    assert!(
        diff.contains("-\"left-pad\"") || diff.contains("-    \"left-pad\""),
        "diff:\n{diff}"
    );
    assert!(
        diff.contains("-\"chalk\"") || diff.contains("-    \"chalk\""),
        "diff:\n{diff}"
    );
    assert!(
        diff.contains("+\"chalk\"") || diff.contains("+    \"chalk\""),
        "diff:\n{diff}"
    );

    let after_dry_run =
        fs::read_to_string(repo.path().join("package.json")).expect("read package.json");
    assert_eq!(after_dry_run, package_json);

    run_fix_ok(repo.path(), &["fix", "--only", "unused_dependencies"]);
    let after_unused =
        fs::read_to_string(repo.path().join("package.json")).expect("read package.json");
    assert!(!after_unused.contains("left-pad"), "got:\n{after_unused}");
    assert!(after_unused.contains("\"chalk\""), "got:\n{after_unused}");
    let parsed_mid: Value = serde_json::from_str(&after_unused).expect("valid JSON");
    assert!(parsed_mid["devDependencies"]["chalk"].is_string());

    run_fix_ok(
        repo.path(),
        &["fix", "--only", "dev_in_production_dependencies"],
    );
    let after_all =
        fs::read_to_string(repo.path().join("package.json")).expect("read package.json");
    let parsed_final: Value = serde_json::from_str(&after_all).expect("valid JSON");
    assert!(parsed_final["dependencies"]["lodash"].is_string());
    assert!(parsed_final["dependencies"]["chalk"].is_string());
    assert!(parsed_final["dependencies"].get("left-pad").is_none());
    assert!(parsed_final["devDependencies"].get("chalk").is_none());
    assert!(parsed_final["devDependencies"]["vitest"].is_string());

    assert_zero_dependency_findings(repo.path());
}

#[test]
fn fix_preserves_comments_across_pubspec_cargo_pyproject_composer_gomod_and_csproj() {
    let pubspec = concat!(
        "name: demo_dart\n",
        "# Runtime deps comment\n",
        "dependencies:\n",
        "  http: ^1.2.0\n",
        "  unused_pkg: ^0.1.0\n",
        "# Dev deps comment\n",
        "dev_dependencies:\n",
        "  path: ^1.9.0\n",
        "  test: ^1.25.0\n",
    );
    let cargo_toml = concat!(
        "[package]\n",
        "name = \"demo_rust\"\n",
        "version = \"0.1.0\"\n",
        "edition = \"2024\"\n",
        "\n",
        "# Rust runtime deps\n",
        "[dependencies]\n",
        "serde = \"1.0\"\n",
        "unused-crate = \"0.2\"\n",
        "\n",
        "# Rust dev deps\n",
        "[dev-dependencies]\n",
        "thiserror = \"2.0\"\n",
    );
    let pyproject = concat!(
        "[project]\n",
        "name = \"demo-py\"\n",
        "version = \"0.1.0\"\n",
        "# Python runtime deps\n",
        "dependencies = [\n",
        "  \"requests>=2.31\",\n",
        "  \"unused-py>=1.0\",\n",
        "]\n",
        "\n",
        "[dependency-groups]\n",
        "# Python dev deps\n",
        "dev = [\n",
        "  \"httpx>=0.27\",\n",
        "  \"pytest>=8.0\",\n",
        "]\n",
    );
    let composer = concat!(
        "{\n",
        "    \"name\": \"demo/php\",\n",
        "    \"require\": {\n",
        "        \"monolog/monolog\": \"^3.0\",\n",
        "        \"acme/unused\": \"^1.0\"\n",
        "    },\n",
        "    \"require-dev\": {\n",
        "        \"psr/log\": \"^3.0\",\n",
        "        \"phpunit/phpunit\": \"^11.0\"\n",
        "    }\n",
        "}\n",
    );
    let go_mod = concat!(
        "module example.com/demo\n",
        "\n",
        "go 1.22\n",
        "\n",
        "// Keep this go comment\n",
        "require (\n",
        "\tgithub.com/google/uuid v1.6.0\n",
        "\tgithub.com/pkg/errors v0.9.1\n",
        ")\n",
    );
    let csproj = concat!(
        "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
        "  <PropertyGroup>\n",
        "    <TargetFramework>net8.0</TargetFramework>\n",
        "  </PropertyGroup>\n",
        "  <!-- Keep this XML comment -->\n",
        "  <ItemGroup>\n",
        "    <PackageReference Include=\"Newtonsoft.Json\" Version=\"13.0.3\" />\n",
        "    <PackageReference Include=\"Unused.Package\" Version=\"1.0.0\" />\n",
        "  </ItemGroup>\n",
        "</Project>\n",
    );

    let repo = init_git_repo(&[
        ("dart_pkg/pubspec.yaml", pubspec),
        (
            "dart_pkg/lib/app.dart",
            "import 'package:http/http.dart';\nimport 'package:path/path.dart';\nint run() => 1;\n",
        ),
        (
            "dart_pkg/test/app_test.dart",
            "import 'package:test/test.dart';\nvoid main() {}\n",
        ),
        ("rust_pkg/Cargo.toml", cargo_toml),
        (
            "rust_pkg/src/lib.rs",
            "use serde::Serialize;\nuse thiserror::Error;\npub fn run() {}\n",
        ),
        ("py_pkg/pyproject.toml", pyproject),
        (
            "py_pkg/src/app.py",
            "import requests\nimport httpx\ndef run():\n    return 1\n",
        ),
        (
            "py_pkg/tests/test_app.py",
            "import pytest\ndef test_ok():\n    assert True\n",
        ),
        ("php_pkg/composer.json", composer),
        (
            "php_pkg/src/App.php",
            "<?php\nuse Monolog\\Logger;\nuse Psr\\Log\\LoggerInterface;\nclass App {}\n",
        ),
        (
            "php_pkg/tests/AppTest.php",
            "<?php\nuse PHPUnit\\Framework\\TestCase;\nclass AppTest extends TestCase {}\n",
        ),
        ("go_pkg/go.mod", go_mod),
        (
            "go_pkg/main.go",
            "package main\nimport \"github.com/google/uuid\"\nfunc main() { _ = uuid.New() }\n",
        ),
        ("cs_pkg/App.csproj", csproj),
        (
            "cs_pkg/Program.cs",
            "using Newtonsoft.Json;\npublic class Program { public static void Main() {} }\n",
        ),
    ]);

    let dry_run = codeint_command()
        .args([
            "fix",
            "--dry-run",
            "--only",
            "unused_dependencies,dev_in_production_dependencies",
        ])
        .current_dir(repo.path())
        .output()
        .expect("run codeint fix --dry-run");
    assert_eq!(
        dry_run.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&dry_run.stderr)
    );
    let diff = String::from_utf8(dry_run.stdout).expect("valid UTF-8 diff");
    assert!(
        diff.contains("--- a/dart_pkg/pubspec.yaml"),
        "diff:\n{diff}"
    );
    assert!(diff.contains("--- a/rust_pkg/Cargo.toml"), "diff:\n{diff}");
    assert!(
        diff.contains("--- a/py_pkg/pyproject.toml"),
        "diff:\n{diff}"
    );
    assert!(
        diff.contains("--- a/php_pkg/composer.json"),
        "diff:\n{diff}"
    );
    assert!(diff.contains("--- a/go_pkg/go.mod"), "diff:\n{diff}");
    assert!(diff.contains("--- a/cs_pkg/App.csproj"), "diff:\n{diff}");

    let apply = codeint_command()
        .args([
            "fix",
            "--only",
            "unused_dependencies",
            "--only",
            "dev_in_production_dependencies",
        ])
        .current_dir(repo.path())
        .output()
        .expect("run codeint fix");
    assert_eq!(
        apply.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&apply.stderr)
    );

    let updated_pubspec =
        fs::read_to_string(repo.path().join("dart_pkg/pubspec.yaml")).expect("read pubspec");
    assert!(updated_pubspec.contains("# Runtime deps comment"));
    assert!(updated_pubspec.contains("# Dev deps comment"));
    assert!(!updated_pubspec.contains("unused_pkg"));
    assert!(updated_pubspec.contains("  path: ^1.9.0"));

    let updated_cargo =
        fs::read_to_string(repo.path().join("rust_pkg/Cargo.toml")).expect("read Cargo.toml");
    assert!(updated_cargo.contains("# Rust runtime deps"));
    assert!(updated_cargo.contains("# Rust dev deps"));
    assert!(!updated_cargo.contains("unused-crate"));
    assert!(updated_cargo.contains("thiserror = \"2.0\""));

    let updated_pyproject =
        fs::read_to_string(repo.path().join("py_pkg/pyproject.toml")).expect("read pyproject");
    assert!(updated_pyproject.contains("# Python runtime deps"));
    assert!(updated_pyproject.contains("# Python dev deps"));
    assert!(!updated_pyproject.contains("unused-py"));
    assert!(updated_pyproject.contains("\"httpx>=0.27\""));

    let updated_composer =
        fs::read_to_string(repo.path().join("php_pkg/composer.json")).expect("read composer");
    let composer_val: Value = serde_json::from_str(&updated_composer).expect("valid composer JSON");
    assert!(composer_val["require"].get("acme/unused").is_none());
    assert!(composer_val["require"].get("psr/log").is_some());
    assert!(composer_val["require-dev"].get("psr/log").is_none());

    let updated_gomod = fs::read_to_string(repo.path().join("go_pkg/go.mod")).expect("read go.mod");
    assert!(updated_gomod.contains("// Keep this go comment"));
    assert!(!updated_gomod.contains("github.com/pkg/errors"));
    assert!(updated_gomod.contains("github.com/google/uuid"));

    let updated_csproj =
        fs::read_to_string(repo.path().join("cs_pkg/App.csproj")).expect("read App.csproj");
    assert!(updated_csproj.contains("<!-- Keep this XML comment -->"));
    assert!(!updated_csproj.contains("Unused.Package"));
    assert!(updated_csproj.contains("Newtonsoft.Json"));

    assert_zero_dependency_findings(repo.path());
}

fn run_fix_ok(dir: &std::path::Path, args: &[&str]) {
    let output = codeint_command()
        .args(args)
        .current_dir(dir)
        .output()
        .expect("run codeint fix");
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn assert_zero_dependency_findings(dir: &std::path::Path) {
    let recheck = codeint_command()
        .args(["check", "--format", "json"])
        .current_dir(dir)
        .output()
        .expect("recheck after fix");
    let recheck_json: Value = serde_json::from_slice(&recheck.stdout).expect("parse recheck JSON");
    for metric in ["unused_dependencies", "dev_in_production_dependencies"] {
        assert_eq!(
            recheck_json["dependencies"][metric]["findings"]
                .as_array()
                .map(Vec::len),
            Some(0),
            "remaining {metric}: {}",
            recheck_json["dependencies"][metric]
        );
    }
}

#[test]
fn fix_reports_no_fixes_when_nothing_is_fixable() {
    let repo = init_git_repo(&[
        (
            "package.json",
            "{\n  \"name\": \"clean-app\",\n  \"dependencies\": {\n    \"lodash\": \"^4.17.21\"\n  }\n}\n",
        ),
        (
            "src/index.ts",
            "import _ from 'lodash';\nexport const x = _.trim('a');\n",
        ),
    ]);

    let dry_run = codeint_command()
        .args(["fix", "--dry-run"])
        .current_dir(repo.path())
        .output()
        .expect("run codeint fix --dry-run");
    assert_eq!(dry_run.status.code(), Some(0));
    let stdout = String::from_utf8(dry_run.stdout).expect("UTF-8");
    assert!(stdout.contains("No fixes to apply."), "stdout:\n{stdout}");
}
