use std::collections::BTreeSet;

use serde_json::{Value, json};

use crate::common::{check_json_with_config, init_git_repo, run_check_json, run_codeint_json};

fn assert_dependency_findings(report: &Value, key: &str, expected: &[(&str, &str)]) {
    let mut actual = Vec::new();
    for entry in report["dependencies"][key]["findings"]
        .as_array()
        .expect("dependency findings")
    {
        let manifest = entry["manifest"].as_str().expect("manifest path");
        let dependency = entry["dependency"].as_str().expect("dependency name");
        actual.push((manifest, dependency));
    }
    assert_eq!(actual, expected, "dependency findings mismatch for {key}");
}

fn assert_orphan_findings(report: &Value, expected: &[(&str, &str)], label: &str) {
    let findings = report
        .pointer("/source_sets/production/orphan_files/findings")
        .and_then(Value::as_array)
        .expect("orphan findings");
    assert_eq!(findings.len(), expected.len(), "{label}: {findings:?}");
    for (row, &(path, kind)) in findings.iter().zip(expected) {
        assert_eq!(row["path"], json!(path), "{label}: {findings:?}");
        assert_eq!(row["kind"], json!(kind), "{label}: {findings:?}");
    }
}

fn production_package_paths(report: &Value) -> BTreeSet<&str> {
    report["source_sets"]["production"]["packages"]
        .as_array()
        .expect("workspace packages")
        .iter()
        .filter_map(|entry| entry["path"].as_str())
        .collect()
}

#[test]
fn csharp_sln_slnx_multi_project_discovery_cross_project_imports_and_malformed_manifests() {
    let repo = init_git_repo(&[
        (
            "Shop.sln",
            concat!(
                "Microsoft Visual Studio Solution File, Format Version 12.00\n",
                "Project(\"{FAE04EC0-301F-11D3-BF4B-00C04F79EFBC}\") = \"Web\", \"src\\Web\\Web.csproj\", \"{11111111-1111-1111-1111-111111111111}\"\n",
                "EndProject\n",
                "Project(\"{FAE04EC0-301F-11D3-BF4B-00C04F79EFBC}\") = \"Domain\", \"src\\Domain\\Domain.csproj\", \"{22222222-2222-2222-2222-222222222222}\"\n",
                "EndProject\n",
                "Global\n",
                "EndGlobal\n",
            ),
        ),
        (
            "Shop.slnx",
            concat!(
                "<Solution>\n",
                "  <Folder Name=\"/src/\">\n",
                "    <Project Path=\"src/Web/Web.csproj\" />\n",
                "    <Project Path=\"src/Domain/Domain.csproj\" />\n",
                "  </Folder>\n",
                "</Solution>\n",
            ),
        ),
        (
            "Directory.Build.props",
            "<Project><PropertyGroup><RootNamespace>Shop.$(MSBuildProjectName)</RootNamespace></PropertyGroup></Project>\n",
        ),
        (
            "src/Web/Web.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk.Web\">\n",
                "  <ItemGroup>\n",
                "    <ProjectReference Include=\"..\\Domain\\Domain.csproj\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "src/Web/GlobalUsings.cs",
            "global using Shop.Domain.Orders;\n",
        ),
        (
            "src/Web/Program.cs",
            concat!(
                "using Microsoft.AspNetCore.Builder;\n",
                "using Shop.Domain.Missing;\n\n",
                "namespace Shop.Web;\n\n",
                "public class Program\n",
                "{\n",
                "    public static int Main() { return 0; }\n",
                "}\n",
            ),
        ),
        (
            "src/Domain/Domain.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Library</OutputType></PropertyGroup></Project>\n",
        ),
        (
            "src/Domain/Orders/Order.cs",
            "namespace Shop.Domain.Orders;\n\npublic class Order { public int Id() { return 1; } }\n",
        ),
        (
            "src/Domain/Orders/OrderPricing.cs",
            "namespace Shop.Domain.Orders;\n\npublic class OrderPricing { public int Price() { return 10; } }\n",
        ),
        (
            "src/Broken/Broken.csproj",
            "<Project><PropertyGroup><RootNamespace>Broken</Project>\n",
        ),
        (
            "src/Broken/Stub.cs",
            "namespace Broken;\n\npublic class Stub { public int Ok() { return 1; } }\n",
        ),
    ]);

    let report = run_check_json(repo.path());
    let warnings = report["manifest_warnings"]
        .as_array()
        .expect("manifest warnings");
    assert_eq!(warnings.len(), 1, "warnings: {warnings:?}");
    assert!(
        warnings[0]
            .as_str()
            .unwrap_or_default()
            .contains("src/Broken/Broken.csproj"),
        "expected malformed csproj path in warnings: {warnings:?}"
    );

    let pkg_paths = production_package_paths(&report);
    assert!(pkg_paths.contains("src/Web"), "packages: {pkg_paths:?}");
    assert!(pkg_paths.contains("src/Domain"), "packages: {pkg_paths:?}");
    assert!(
        !pkg_paths.contains("src/Broken"),
        "broken csproj must not become workspace package: {pkg_paths:?}"
    );

    let unresolved = &report["source_sets"]["production"]["import_cycles"]["unresolved_imports"];
    assert_eq!(unresolved["count"], 1, "report: {report}");
    assert_eq!(
        unresolved["imports"][0]["specifier"],
        json!("Shop.Domain.Missing")
    );

    let scoped = run_codeint_json(repo.path(), &["check", "--package", "src/Domain"], 0);
    assert_eq!(scoped["source_sets"]["production"]["files"], 2);
}

#[test]
fn csharp_import_cycles_and_boundaries_enforce_folder_project_and_nuget_rules() {
    let config = r#"{
  "boundaries": {
    "zones": {
      "domain": { "patterns": ["src/Domain/**"] },
      "infra": { "patterns": ["src/Infra/**"] }
    },
    "rules": [
      {
        "from": "domain",
        "deny": ["infra"],
        "deny_external": ["Dapper"],
        "reason": "Domain must stay isolated from infra and Dapper"
      }
    ]
  }
}"#;

    let repo = init_git_repo(&[
        ("codeint.json", config),
        (
            "src/Domain/Domain.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup><RootNamespace>Acme.Domain</RootNamespace></PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <ProjectReference Include=\"..\\Infra\\Infra.csproj\" />\n",
                "    <PackageReference Include=\"Dapper\" Version=\"2.1.35\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "src/Infra/Infra.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup><RootNamespace>Acme.Infra</RootNamespace></PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <ProjectReference Include=\"..\\Domain\\Domain.csproj\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "src/Domain/Orders/OrderService.cs",
            concat!(
                "using System;\n",
                "using Dapper;\n",
                "using Acme.Infra.Db;\n\n",
                "namespace Acme.Domain.Orders;\n\n",
                "public class OrderService { public int Count() { return 1; } }\n",
            ),
        ),
        (
            "src/Infra/Db/OrderStore.cs",
            concat!(
                "using Acme.Domain.Orders;\n\n",
                "namespace Acme.Infra.Db;\n\n",
                "public class OrderStore { public int Save() { return 1; } }\n",
            ),
        ),
        (
            "src/Infra/Db/ConnectionPool.cs",
            concat!(
                "namespace Acme.Infra.Db;\n\n",
                "public class ConnectionPool { public int Open() { return 1; } }\n",
            ),
        ),
    ]);

    let report = run_check_json(repo.path());
    let cycles = &report["source_sets"]["production"]["import_cycles"];
    assert_eq!(cycles["modules_in_import_cycles"], 2, "cycles: {cycles}");
    assert_eq!(
        cycles["findings"][0]["modules"],
        json!([
            "src/Domain/Orders/OrderService.cs",
            "src/Infra/Db/OrderStore.cs"
        ])
    );

    let boundary_findings = report["source_sets"]["production"]["boundaries"]["findings"]
        .as_array()
        .expect("boundary findings");
    assert_eq!(
        boundary_findings.len(),
        3,
        "expected 2 zone edges + 1 external Dapper finding: {boundary_findings:?}"
    );
    assert!(
        boundary_findings
            .iter()
            .any(|finding| finding["kind"] == "external_package"
                && finding["external_package"] == "Dapper"),
        "expected external_package finding for Dapper: {boundary_findings:?}"
    );
    assert!(
        boundary_findings
            .iter()
            .any(|finding| finding["kind"] == "zone_rule"
                && finding["target"] == "src/Infra/Db/OrderStore.cs"),
        "expected zone_rule finding for OrderStore.cs: {boundary_findings:?}"
    );
    assert!(
        boundary_findings
            .iter()
            .any(|finding| finding["kind"] == "zone_rule"
                && finding["target"] == "src/Infra/Db/ConnectionPool.cs"),
        "expected zone_rule finding for ConnectionPool.cs: {boundary_findings:?}"
    );
}

#[test]
fn csharp_orphan_files_covers_exe_startup_object_and_library_internal_and_test_only() {
    let repo = init_git_repo(&[
        (
            "src/App/App.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup>\n",
                "    <OutputType>Exe</OutputType>\n",
                "    <RootNamespace>Acme.App</RootNamespace>\n",
                "    <StartupObject>Acme.App.Boot.Launcher</StartupObject>\n",
                "  </PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <ProjectReference Include=\"..\\Core\\Core.csproj\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "src/App/Boot/Launcher.cs",
            concat!(
                "using Acme.App.Active;\n\n",
                "namespace Acme.App.Boot;\n\n",
                "public class Launcher { public static int Main() { return 0; } }\n",
            ),
        ),
        (
            "src/App/Active/Worker.cs",
            "namespace Acme.App.Active;\n\npublic class Worker { public int Run() { return 1; } }\n",
        ),
        (
            "src/App/Dead/StaleWorker.cs",
            "namespace Acme.App.Dead;\n\npublic class StaleWorker { public int Run() { return 0; } }\n",
        ),
        (
            "src/Core/Core.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup>\n",
                "    <OutputType>Library</OutputType>\n",
                "    <RootNamespace>Acme.Core</RootNamespace>\n",
                "  </PropertyGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "src/Core/PublicApi.cs",
            concat!(
                "using Acme.Core.Internal.Engine;\n\n",
                "namespace Acme.Core;\n\n",
                "public class PublicApi { public int Run() { return 1; } }\n",
            ),
        ),
        (
            "src/Core/Internal/Engine/Kernel.cs",
            "namespace Acme.Core.Internal.Engine;\n\npublic class Kernel { public int Step() { return 1; } }\n",
        ),
        (
            "src/Core/Internal/Unused/DeadInternal.cs",
            "namespace Acme.Core.Internal.Unused;\n\npublic class DeadInternal { public int Nope() { return 0; } }\n",
        ),
        (
            "src/Core/Internal/Diagnostics/ProbeStub.cs",
            "namespace Acme.Core.Internal.Diagnostics;\n\npublic class ProbeStub { public int Fake() { return 1; } }\n",
        ),
        (
            "tests/Core.Tests/Core.Tests.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup><IsTestProject>true</IsTestProject></PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <ProjectReference Include=\"..\\..\\src\\Core\\Core.csproj\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "tests/Core.Tests/KernelTests.cs",
            concat!(
                "using Acme.Core.Internal.Diagnostics;\n\n",
                "namespace Core.Tests;\n\n",
                "public class KernelTests { public int Verify() { return 1; } }\n",
            ),
        ),
    ]);

    let report = run_check_json(repo.path());
    assert_orphan_findings(
        &report,
        &[
            ("src/App/Dead/StaleWorker.cs", "unreferenced"),
            ("src/Core/Internal/Diagnostics/ProbeStub.cs", "test-only"),
            ("src/Core/Internal/Unused/DeadInternal.cs", "unreferenced"),
        ],
        "csharp orphan files",
    );
    assert_eq!(
        report["source_sets"]["production"]["orphan_files"]["findings"][1]["test_importers"],
        json!(["tests/Core.Tests/KernelTests.cs"])
    );
}

#[test]
fn csharp_nuget_dependency_hygiene_tracks_unused_unlisted_dev_in_prod_cpm_optional_and_ignore() {
    let repo = init_git_repo(&[
        (
            "Directory.Packages.props",
            concat!(
                "<Project>\n",
                "  <PropertyGroup><ManagePackageVersionsCentrally>true</ManagePackageVersionsCentrally></PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <PackageVersion Include=\"Newtonsoft.Json\" Version=\"13.0.3\" />\n",
                "    <PackageVersion Include=\"UnusedRuntimePkg\" Version=\"1.0.0\" />\n",
                "    <PackageVersion Include=\"Microsoft.Extensions.Logging\" Version=\"8.0.0\" />\n",
                "    <PackageVersion Include=\"UnreferencedCentralPkg\" Version=\"2.0.0\" />\n",
                "    <PackageVersion Include=\"xunit\" Version=\"2.9.0\" />\n",
                "    <PackageVersion Include=\"UnusedDevPkg\" Version=\"1.0.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "src/Web/Web.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk.Web\">\n",
                "  <ItemGroup>\n",
                "    <PackageReference Include=\"Newtonsoft.Json\" />\n",
                "    <PackageReference Include=\"UnusedRuntimePkg\" />\n",
                "    <PackageReference Include=\"Microsoft.Extensions.Logging\" />\n",
                "    <PackageReference Include=\"StyleCop.Analyzers\" Version=\"1.2.0\" PrivateAssets=\"all\" />\n",
                "    <PackageReference Include=\"Roslynator.Analyzers\" Version=\"4.12.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "src/Web/Program.cs",
            concat!(
                "using System;\n",
                "using Microsoft.AspNetCore.Builder;\n",
                "using Microsoft.Extensions.Logging;\n",
                "using Newtonsoft.Json.Linq;\n",
                "using Polly.Retry;\n\n",
                "namespace Web;\n\n",
                "public class Program { public static int Main() { return 0; } }\n",
            ),
        ),
        (
            "src/Leaky/Leaky.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup><IsTestProject>false</IsTestProject></PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <PackageReference Include=\"Microsoft.NET.Test.Sdk\" Version=\"17.10.0\" />\n",
                "    <PackageReference Include=\"xunit\" />\n",
                "    <PackageReference Include=\"xunit.runner.visualstudio\" Version=\"2.8.0\" />\n",
                "    <PackageReference Include=\"coverlet.collector\" Version=\"6.0.2\" />\n",
                "    <PackageReference Include=\"UnusedDevPkg\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "src/Leaky/ProdLeak.cs",
            concat!(
                "using Xunit;\n\n",
                "namespace Leaky;\n\n",
                "public class ProdLeak { public int Run() { return 1; } }\n",
            ),
        ),
        (
            "src/Leaky/ProdLeakTests.cs",
            concat!(
                "using Xunit;\n\n",
                "namespace Leaky;\n\n",
                "public class ProdLeakTests { public int Test() { return 1; } }\n",
            ),
        ),
    ]);

    let report = run_check_json(repo.path());
    assert_dependency_findings(
        &report,
        "unused_dependencies",
        &[
            ("src/Leaky/Leaky.csproj", "UnusedDevPkg"),
            ("src/Web/Web.csproj", "UnusedRuntimePkg"),
        ],
    );
    assert_dependency_findings(
        &report,
        "unlisted_dependencies",
        &[("src/Web/Web.csproj", "Polly")],
    );
    assert_dependency_findings(
        &report,
        "dev_in_production_dependencies",
        &[("src/Leaky/Leaky.csproj", "xunit")],
    );

    let ignored = check_json_with_config(
        repo.path(),
        r#"{"dependencies": {"ignore": ["UnusedRuntimePkg", "UnusedDevPkg", "Polly", "xunit"]}}"#,
    );
    assert_dependency_findings(&ignored, "unused_dependencies", &[]);
    assert_dependency_findings(&ignored, "unlisted_dependencies", &[]);
    assert_dependency_findings(&ignored, "dev_in_production_dependencies", &[]);
}

#[test]
fn csharp_builtin_sub_packages_stay_unused_and_test_project_helpers_are_not_orphans() {
    let repo = init_git_repo(&[
        (
            "src/App/App.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup>\n",
                "    <OutputType>Exe</OutputType>\n",
                "    <RootNamespace>Acme</RootNamespace>\n",
                "  </PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <PackageReference Include=\"System.Text.Json\" Version=\"8.0.0\" />\n",
                "    <PackageReference Include=\"System.IO.Pipelines\" Version=\"8.0.0\" />\n",
                "    <PackageReference Include=\"System.Threading.Channels\" Version=\"8.0.0\" />\n",
                "    <PackageReference Include=\"Acme.Extras\" Version=\"1.0.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "src/App/Sub/Runner.cs",
            concat!(
                "using System.Text;\n",
                "using System.IO;\n",
                "using System.Threading;\n",
                "using Acme;\n\n",
                "namespace Acme.Sub;\n\n",
                "public class Runner { public static int Main() { return 0; } }\n",
            ),
        ),
        (
            "qa/Suite/Suite.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><IsTestProject>true</IsTestProject></PropertyGroup></Project>\n",
        ),
        (
            "qa/Suite/FakeClock.cs",
            "namespace Suite;\npublic class FakeClock { public int Now() { return 1; } }\n",
        ),
    ]);

    let report = run_check_json(repo.path());
    assert_dependency_findings(
        &report,
        "unused_dependencies",
        &[
            ("src/App/App.csproj", "Acme.Extras"),
            ("src/App/App.csproj", "System.IO.Pipelines"),
            ("src/App/App.csproj", "System.Text.Json"),
            ("src/App/App.csproj", "System.Threading.Channels"),
        ],
    );
    let orphans: Vec<&str> = report["source_sets"]["production"]["orphan_files"]["findings"]
        .as_array()
        .expect("orphan findings")
        .iter()
        .filter_map(|row| row["path"].as_str())
        .collect();
    assert!(
        !orphans.contains(&"qa/Suite/FakeClock.cs"),
        "expected IsTestProject helper not to be flagged as orphan: {orphans:?}"
    );
    assert_eq!(report["source_sets"]["production"]["files"], 1);
    assert_eq!(report["source_sets"]["test"]["files"], 1);
}

#[test]
fn csharp_conditional_items_test_project_helpers_and_extern_alias_avoid_dependency_false_positives()
{
    let cond_csproj = r#"<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup><OutputType>Library</OutputType></PropertyGroup>
  <ItemGroup Condition="'$(Configuration)' == 'Test'">
    <PackageReference Include="xunit" Version="2.9.0" />
  </ItemGroup>
  <ItemGroup>
    <PackageReference Include="Dapper" Version="2.1.0" />
  </ItemGroup>
</Project>
"#;
    let suite_csproj = r#"<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup><IsTestProject>true</IsTestProject></PropertyGroup>
  <ItemGroup>
    <PackageReference Include="FluentAssertions" Version="6.12.0" />
  </ItemGroup>
</Project>
"#;
    let extern_csproj = r#"<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup><OutputType>Library</OutputType></PropertyGroup>
  <ItemGroup>
    <PackageReference Include="SomeNs.Sub" Version="1.0.0" />
  </ItemGroup>
</Project>
"#;
    let repo = init_git_repo(&[
        ("src/CondItem/CondItem.csproj", cond_csproj),
        (
            "src/CondItem/Repo.cs",
            "using Dapper;\nnamespace CondItem;\npublic class Repo { public int Query() => 1; }\n",
        ),
        ("qa/Suite/Suite.csproj", suite_csproj),
        (
            "qa/Suite/FakeClock.cs",
            "using FluentAssertions;\nnamespace Suite;\npublic class FakeClock { public int Now() => 1; }\n",
        ),
        ("src/ExternAlias/ExternAlias.csproj", extern_csproj),
        (
            "src/ExternAlias/Client.cs",
            "extern alias MyAlias;\nusing MyAlias::SomeNs.Sub;\nnamespace ExternAlias;\npublic class Client { public int Call() => 1; }\n",
        ),
    ]);

    let report = run_check_json(repo.path());
    for key in [
        "dev_in_production_dependencies",
        "unused_dependencies",
        "unlisted_dependencies",
    ] {
        assert_dependency_findings(&report, key, &[]);
    }
    assert_eq!(report["source_sets"]["production"]["files"], 2);
    assert_eq!(report["source_sets"]["test"]["files"], 1);
}

#[test]
fn csharp_aspnet_core_framework_reference_activates_profile_with_zero_unlisted_dependencies() {
    let csproj = r#"<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup><OutputType>Library</OutputType></PropertyGroup>
  <ItemGroup>
    <FrameworkReference Include="Microsoft.AspNetCore.App" />
  </ItemGroup>
</Project>
"#;
    let middleware = concat!(
        "using Microsoft.AspNetCore.Http;\n",
        "using Microsoft.Extensions.DependencyInjection;\n\n",
        "namespace WebLib;\n\n",
        "public class AuthMiddleware { public int Invoke() => 1; }\n",
    );
    let data_csproj = r#"<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup><OutputType>Library</OutputType></PropertyGroup>
  <ItemGroup>
    <PackageReference Include="Dapper" Version="2.1.35" />
  </ItemGroup>
</Project>
"#;
    let data_repo = concat!(
        "using Dapper;\n\n",
        "namespace DataLib;\n\n",
        "public class Store { public int Count() => 1; }\n",
    );
    let repo = init_git_repo(&[
        ("src/WebLib/WebLib.csproj", csproj),
        ("src/WebLib/AuthMiddleware.cs", middleware),
        ("src/DataLib/DataLib.csproj", data_csproj),
        ("src/DataLib/Store.cs", data_repo),
    ]);

    let report = run_check_json(repo.path());
    assert_eq!(report["framework_profiles"], json!(["aspnet-core"]));
    assert_dependency_findings(&report, "unlisted_dependencies", &[]);
    assert_dependency_findings(&report, "unused_dependencies", &[]);
    assert_dependency_findings(&report, "dev_in_production_dependencies", &[]);
}

#[test]
fn csharp_dead_file_with_top_level_tuple_delegate_is_flagged_as_orphan() {
    let repo = init_git_repo(&[
        (
            "src/App/App.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Exe</OutputType><RootNamespace>App</RootNamespace></PropertyGroup></Project>\n",
        ),
        (
            "src/App/Program.cs",
            "namespace App;\npublic class Program { public static int Main() => 0; }\n",
        ),
        (
            "src/App/Dead/DeadDelegates.cs",
            "public delegate (int, int) PairFactory(int x);\npublic delegate (int A, string B)? MaybePair(int x);\n",
        ),
    ]);

    let report = run_check_json(repo.path());
    let orphans: Vec<&str> = report["source_sets"]["production"]["orphan_files"]["findings"]
        .as_array()
        .expect("orphan findings")
        .iter()
        .filter_map(|row| row["path"].as_str())
        .collect();
    assert!(
        orphans.contains(&"src/App/Dead/DeadDelegates.cs"),
        "expected DeadDelegates.cs to be flagged as orphan: {orphans:?}"
    );
}

fn package_file_counts<'a>(report: &'a Value, source_set: &str) -> Vec<(&'a str, u64)> {
    report["source_sets"][source_set]["packages"]
        .as_array()
        .expect("source set packages")
        .iter()
        .filter_map(|entry| {
            let files = entry["files"].as_u64()?;
            (files > 0).then(|| (entry["path"].as_str().expect("package path"), files))
        })
        .collect()
}

#[test]
fn csharp_test_csproj_files_classify_in_test_source_set_even_without_tests_suffix() {
    let repo = init_git_repo(&[
        (
            "qa/Suite/Suite.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup><IsTestProject>true</IsTestProject></PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <PackageReference Include=\"FluentAssertions\" Version=\"6.12.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "qa/Suite/FakeClock.cs",
            concat!(
                "using FluentAssertions;\n\n",
                "namespace Suite;\n\n",
                "public class FakeClock { public int Now() => 1; }\n",
            ),
        ),
        (
            "qa/Suite/Auto.g.cs",
            "namespace Suite;\npublic class Auto { public int Id() => 1; }\n",
        ),
        (
            "qa/Checks/Checks.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <ItemGroup>\n",
                "    <PackageReference Include=\"xunit\" Version=\"2.9.0\" />\n",
                "    <PackageReference Include=\"FluentAssertions\" Version=\"6.12.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "qa/Checks/SomeChecks.cs",
            concat!(
                "using Xunit;\n\n",
                "namespace Checks;\n\n",
                "public class SomeChecks { [Fact] public void Works() { } }\n",
            ),
        ),
        (
            "qa/Checks/TestHelper.cs",
            concat!(
                "using FluentAssertions;\n\n",
                "namespace Checks;\n\n",
                "public class TestHelper { public int Value() => 42; }\n",
            ),
        ),
        (
            "src/App/App.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Exe</OutputType></PropertyGroup></Project>\n",
        ),
        (
            "src/App/Program.cs",
            "namespace App;\npublic class Program { public static int Main() => 0; }\n",
        ),
    ]);

    let report = run_check_json(repo.path());
    assert_eq!(report["source_sets"]["production"]["files"], 1);
    assert_eq!(report["source_sets"]["test"]["files"], 3);
    assert_eq!(report["source_sets"]["generated"]["files"], 1);

    assert_eq!(
        package_file_counts(&report, "production"),
        vec![("src/App", 1)]
    );
    assert_eq!(
        package_file_counts(&report, "test"),
        vec![("qa/Checks", 2), ("qa/Suite", 1)]
    );

    for key in [
        "dev_in_production_dependencies",
        "unused_dependencies",
        "unlisted_dependencies",
    ] {
        assert_dependency_findings(&report, key, &[]);
    }

    let orphans = report["source_sets"]["production"]["orphan_files"]["findings"]
        .as_array()
        .expect("orphan findings");
    assert!(orphans.is_empty(), "unexpected orphans: {orphans:?}");

    let overridden = check_json_with_config(
        repo.path(),
        r#"{"source_sets": {"production": ["qa/Suite/FakeClock.cs"]}}"#,
    );
    assert_eq!(overridden["source_sets"]["production"]["files"], 2);
    assert_eq!(overridden["source_sets"]["test"]["files"], 2);
    assert_dependency_findings(
        &overridden,
        "dev_in_production_dependencies",
        &[("qa/Suite/Suite.csproj", "FluentAssertions")],
    );
}

#[test]
fn csharp_polyglot_nested_package_and_nested_prod_csproj_respect_csproj_ownership() {
    let suite_csproj = concat!(
        "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
        "  <PropertyGroup><IsTestProject>true</IsTestProject></PropertyGroup>\n",
        "  <ItemGroup>\n",
        "    <PackageReference Include=\"FluentAssertions\" Version=\"6.12.0\" />\n",
        "  </ItemGroup>\n",
        "</Project>\n",
    );
    let sub_prod_csproj = concat!(
        "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
        "  <PropertyGroup><OutputType>Library</OutputType></PropertyGroup>\n",
        "  <ItemGroup>\n",
        "    <PackageReference Include=\"Dapper\" Version=\"2.1.35\" />\n",
        "  </ItemGroup>\n",
        "</Project>\n",
    );
    let repo = init_git_repo(&[
        (
            "package.json",
            "{\"private\": true, \"workspaces\": [\"qa/Suite/sub\"]}\n",
        ),
        ("qa/Suite/Suite.csproj", suite_csproj),
        (
            "qa/Suite/FakeClock.cs",
            "using FluentAssertions;\nnamespace Suite;\npublic class FakeClock { public int Now() => 1; }\n",
        ),
        (
            "qa/Suite/sub/package.json",
            "{\"name\": \"suite-sub\", \"version\": \"1.0.0\"}\n",
        ),
        (
            "qa/Suite/sub/NestedHelper.cs",
            "using FluentAssertions;\nnamespace Suite.Sub;\npublic class NestedHelper { public int Value() => 2; }\n",
        ),
        (
            "qa/Suite/sub/helper.ts",
            "export function helper(): number { return 1; }\n",
        ),
        ("qa/Suite/SubProd/SubProd.csproj", sub_prod_csproj),
        (
            "qa/Suite/SubProd/App.cs",
            "using Dapper;\nnamespace SubProd;\npublic class App { public int Run() => 3; }\n",
        ),
        (
            "qa/SuiteProd/App.cs",
            "namespace SuiteProd;\npublic class App { public int Run() => 4; }\n",
        ),
    ]);

    let report = run_check_json(repo.path());
    assert_eq!(
        report["source_sets"]["production"]["files"], 3,
        "report: {report}"
    );
    assert_eq!(
        report["source_sets"]["test"]["files"], 2,
        "report: {report}"
    );
    for key in [
        "dev_in_production_dependencies",
        "unused_dependencies",
        "unlisted_dependencies",
    ] {
        assert_dependency_findings(&report, key, &[]);
    }

    assert_eq!(
        package_file_counts(&report, "production"),
        vec![(".", 1), ("qa/Suite/SubProd", 1), ("qa/Suite/sub", 1)]
    );
    assert_eq!(package_file_counts(&report, "test"), vec![("qa/Suite", 2)]);

    let suite_scoped = run_codeint_json(repo.path(), &["check", "--package", "qa/Suite"], 0);
    assert_eq!(suite_scoped["source_sets"]["test"]["files"], json!(2));
    let sub_scoped = run_codeint_json(repo.path(), &["check", "--package", "qa/Suite/sub"], 0);
    assert_eq!(sub_scoped["source_sets"]["production"]["files"], json!(1));
    assert_eq!(sub_scoped["source_sets"]["test"], Value::Null);

    let root_test_repo = init_git_repo(&[
        ("Root.csproj", suite_csproj),
        (
            "Helper.cs",
            "using FluentAssertions;\nnamespace Root;\npublic class Helper { public int One() => 1; }\n",
        ),
        ("src/App/App.csproj", sub_prod_csproj),
        (
            "src/App/Program.cs",
            "using Dapper;\nnamespace App;\npublic class Program { public static int Main() => 0; }\n",
        ),
    ]);
    let root_test_report = run_check_json(root_test_repo.path());
    assert_eq!(root_test_report["source_sets"]["production"]["files"], 1);
    assert_eq!(root_test_report["source_sets"]["test"]["files"], 1);
    assert_dependency_findings(&root_test_report, "dev_in_production_dependencies", &[]);

    let root_prod_repo = init_git_repo(&[
        ("Root.csproj", sub_prod_csproj),
        (
            "Program.cs",
            "using Dapper;\nnamespace Root;\npublic class Program { public static int Main() => 0; }\n",
        ),
        ("qa/Suite/Suite.csproj", suite_csproj),
        (
            "qa/Suite/FakeClock.cs",
            "using FluentAssertions;\nnamespace Suite;\npublic class FakeClock { public int Now() => 1; }\n",
        ),
    ]);
    let root_prod_report = run_check_json(root_prod_repo.path());
    assert_eq!(root_prod_report["source_sets"]["production"]["files"], 1);
    assert_eq!(root_prod_report["source_sets"]["test"]["files"], 1);
    assert_dependency_findings(&root_prod_report, "dev_in_production_dependencies", &[]);
}

fn check_shared_dir_workspace(
    prod_name: &str,
    test_name: &str,
    prod_sdk: &str,
    prod_extra: &str,
    test_items: &str,
    extra_files: &[(&str, &str)],
) -> Value {
    let config = r#"boundaries:
  zones:
    consumer:
      patterns: ["src/Consumer/**"]
    shared:
      patterns: ["src/Shared/**"]
  rules:
    - from: consumer
      deny: [shared]
      reason: Consumer must not import Shared
"#;
    let prod_csproj_path = format!("src/Shared/{prod_name}");
    let test_csproj_path = format!("src/Shared/{test_name}");
    let prod_csproj = format!(
        "<Project Sdk=\"{prod_sdk}\">\n  <PropertyGroup>\n    <OutputType>Library</OutputType>\n    <RootNamespace>Shared</RootNamespace>\n  </PropertyGroup>\n{prod_extra}</Project>\n"
    );
    let test_csproj = format!(
        "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <IsTestProject>true</IsTestProject>\n    <RootNamespace>Shared.Tests</RootNamespace>\n  </PropertyGroup>\n  <ItemGroup>\n    <ProjectReference Include=\"{prod_name}\" />\n    <PackageReference Include=\"xunit\" Version=\"2.9.0\" />\n{test_items}  </ItemGroup>\n</Project>\n"
    );
    let consumer_csproj = format!(
        "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <OutputType>Exe</OutputType>\n    <RootNamespace>Consumer</RootNamespace>\n  </PropertyGroup>\n  <ItemGroup>\n    <ProjectReference Include=\"..\\Shared\\{prod_name}\" />\n  </ItemGroup>\n</Project>\n"
    );
    let program = "using Shared;\n\nnamespace Consumer;\n\npublic class Program { public static int Main() => 0; }\n";
    let mut files: Vec<(&str, &str)> = vec![
        ("codeint.yaml", config),
        (&prod_csproj_path, &prod_csproj),
        (&test_csproj_path, &test_csproj),
        ("src/Consumer/Consumer.csproj", &consumer_csproj),
        ("src/Consumer/Program.cs", program),
    ];
    files.extend_from_slice(extra_files);
    let repo = init_git_repo(&files);
    run_check_json(repo.path())
}

fn check_shared_dir_repo(
    prod_name: &str,
    test_name: &str,
    prod_compile_items: &str,
    extra_test_items: &str,
    extra_files: &[(&str, &str)],
) -> Value {
    let test_items = format!(
        "    <PackageReference Include=\"Microsoft.AspNetCore.Mvc.Testing\" Version=\"8.0.0\" />\n{extra_test_items}"
    );
    let greeter = "using Microsoft.AspNetCore.Http;\n\nnamespace Shared;\n\npublic class Greeter { public int Greet() => 1; }\n";
    let mut files = vec![("src/Shared/Greeter.cs", greeter)];
    files.extend_from_slice(extra_files);
    check_shared_dir_workspace(
        prod_name,
        test_name,
        "Microsoft.NET.Sdk.Web",
        prod_compile_items,
        &test_items,
        &files,
    )
}

fn assert_single_boundary_target(report: &Value, expected_target: &str, label: &str) {
    let boundaries = report["source_sets"]["production"]["boundaries"]["findings"]
        .as_array()
        .expect("boundary findings");
    assert_eq!(
        boundaries.len(),
        1,
        "{label}: boundary findings: {boundaries:?}"
    );
    assert_eq!(boundaries[0]["importer"], json!("src/Consumer/Program.cs"));
    assert_eq!(boundaries[0]["target"], json!(expected_target));
}

fn assert_greeter_only_boundary(report: &Value, label: &str) {
    assert_single_boundary_target(report, "src/Shared/Greeter.cs", label);
}

fn check_same_directory_prod_and_test_csproj(prod_name: &str, test_name: &str) -> Value {
    let dead_helper =
        "namespace Shared.Internal;\n\npublic class DeadHelper { public int Unused() => 0; }\n";
    let greeter_tests = "using Xunit;\nusing Microsoft.AspNetCore.Mvc.Testing;\nusing Shared;\n\nnamespace Shared.Tests;\n\npublic class GreeterTests { [Fact] public void Works() {} }\n";
    check_shared_dir_repo(
        prod_name,
        test_name,
        "",
        "",
        &[
            ("src/Shared/Internal/DeadHelper.cs", dead_helper),
            ("src/Shared/GreeterTests.cs", greeter_tests),
        ],
    )
}

fn assert_same_directory_prod_and_test_report(report: &Value, label: &str) {
    assert_eq!(
        report["source_sets"]["production"]["files"], 3,
        "{label}: production files: {report}"
    );
    assert_eq!(
        report["source_sets"]["test"]["files"], 1,
        "{label}: test files: {report}"
    );
    assert_eq!(
        report["source_sets"]["production"]["import_cycles"]["unresolved_imports"]["count"], 0,
        "{label}: unresolved imports: {report}"
    );
    assert_greeter_only_boundary(report, label);

    assert_orphan_findings(
        report,
        &[("src/Shared/Internal/DeadHelper.cs", "unreferenced")],
        label,
    );

    for key in [
        "unlisted_dependencies",
        "unused_dependencies",
        "dev_in_production_dependencies",
    ] {
        assert_dependency_findings(report, key, &[]);
    }
}

#[test]
fn csharp_same_directory_prod_and_test_csproj_match_across_alphabetical_orders() {
    let prod_first = check_same_directory_prod_and_test_csproj("App.csproj", "Tests.csproj");
    let test_first = check_same_directory_prod_and_test_csproj("ZApp.csproj", "ATests.csproj");

    assert_same_directory_prod_and_test_report(&prod_first, "App.csproj + Tests.csproj");
    assert_same_directory_prod_and_test_report(&test_first, "ZApp.csproj + ATests.csproj");

    assert_eq!(
        prod_first["source_sets"]["production"]["boundaries"]["findings"],
        test_first["source_sets"]["production"]["boundaries"]["findings"]
    );
    assert_eq!(
        prod_first["source_sets"]["production"]["orphan_files"]["findings"],
        test_first["source_sets"]["production"]["orphan_files"]["findings"]
    );
    assert_eq!(
        prod_first["source_sets"]["production"]["import_cycles"]["unresolved_imports"],
        test_first["source_sets"]["production"]["import_cycles"]["unresolved_imports"]
    );
    assert_eq!(prod_first["dependencies"], test_first["dependencies"]);
}

fn check_same_directory_attr_test_helper(
    prod_name: &str,
    test_name: &str,
    prod_compile_items: &str,
) -> Value {
    let extra_test_items = "    <ProjectReference Include=\"..\\TestUtils\\TestUtils.csproj\" />\n    <PackageReference Include=\"AutoFixture.Xunit2\" Version=\"4.18.1\" />\n";
    let test_utils_csproj = "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <OutputType>Library</OutputType>\n    <RootNamespace>TestUtils</RootNamespace>\n  </PropertyGroup>\n</Project>\n";
    let helper = "using Xunit;\nusing Microsoft.AspNetCore.Mvc.Testing;\nusing AutoFixture;\nusing TestUtils;\nusing Shared.Tests.Fixtures;\nusing Shared;\n\nnamespace Shared.Tests;\n\npublic class Helper { [Fact] public void Works() {} }\n";
    let fake_clock =
        "namespace Shared.Tests.Fixtures;\n\npublic class FakeClock { public int Now() => 1; }\n";
    let clock = "namespace TestUtils;\npublic class Clock { public int Tick() => 1; }\n";
    check_shared_dir_repo(
        prod_name,
        test_name,
        prod_compile_items,
        extra_test_items,
        &[
            ("src/Shared/Helper.cs", helper),
            ("src/Shared/Fixtures/FakeClock.cs", fake_clock),
            ("src/TestUtils/TestUtils.csproj", test_utils_csproj),
            ("src/TestUtils/Clock.cs", clock),
        ],
    )
}

fn assert_same_directory_attr_test_helper_report(report: &Value, label: &str) {
    assert_dependency_findings(report, "unused_dependencies", &[]);
    assert_dependency_findings(report, "unlisted_dependencies", &[]);
    assert_dependency_findings(report, "dev_in_production_dependencies", &[]);
    assert_eq!(
        report["source_sets"]["production"]["import_cycles"]["unresolved_imports"]["count"], 0,
        "{label}: prod unresolved: {report}"
    );
    assert_eq!(
        report["source_sets"]["test"]["import_cycles"]["unresolved_imports"]["count"], 0,
        "{label}: test unresolved: {report}"
    );
    assert_greeter_only_boundary(report, label);
}

#[test]
fn csharp_same_directory_attribute_test_helper_resolves_against_test_csproj_with_and_without_compile_remove()
 {
    let compile_remove = "  <ItemGroup>\n    <Compile Remove=\"Helper.cs\" />\n  </ItemGroup>\n";
    let cases = [
        ("App.csproj", "Tests.csproj", "", "prod-first inferred"),
        ("ZApp.csproj", "ATests.csproj", "", "test-first inferred"),
        (
            "App.csproj",
            "Tests.csproj",
            compile_remove,
            "prod-first Compile Remove",
        ),
        (
            "ZApp.csproj",
            "ATests.csproj",
            compile_remove,
            "test-first Compile Remove",
        ),
    ];
    for (prod_name, test_name, compile_items, label) in cases {
        let report = check_same_directory_attr_test_helper(prod_name, test_name, compile_items);
        assert_same_directory_attr_test_helper_report(&report, label);
    }
}

fn check_shared_dir_sdk_builtins(
    prod_name: &str,
    test_name: &str,
    prod_sdk: &str,
    prod_extra_items: &str,
    include_http: bool,
) -> Value {
    let http_pkg = if include_http {
        "    <PackageReference Include=\"Microsoft.AspNetCore.Http\" Version=\"2.2.2\" />\n    <PackageReference Include=\"Microsoft.AspNetCore.Mvc.Testing\" Version=\"8.0.0\" />\n"
    } else {
        ""
    };
    let test_items = format!(
        "    <PackageReference Include=\"Microsoft.Extensions.Logging\" Version=\"8.0.0\" />\n{http_pkg}"
    );
    let http_using = if include_http {
        "using Microsoft.AspNetCore.Http;\n"
    } else {
        ""
    };
    let prod_service = format!(
        "using Microsoft.Extensions.Logging;\n{http_using}\nnamespace Shared;\n\npublic class ProdService {{ public int Serve() => 1; }}\n"
    );
    let tests_cs = format!(
        "using Xunit;\nusing Microsoft.Extensions.Logging;\n{http_using}using Shared;\n\nnamespace Shared.Tests;\n\npublic class ProdServiceTests {{ [Fact] public void Works() {{}} }}\n"
    );
    let helper_cs = "using Microsoft.AspNetCore.Mvc.Testing;\nusing Shared;\n\nnamespace Shared.Tests;\n\npublic class Helper { [Fact] public void Boots() {} }\n";
    let mut files: Vec<(&str, &str)> = vec![
        ("src/Shared/ProdService.cs", &prod_service),
        ("src/Shared/ProdServiceTests.cs", &tests_cs),
    ];
    if include_http {
        files.push(("src/Shared/Helper.cs", helper_cs));
    }
    check_shared_dir_workspace(
        prod_name,
        test_name,
        prod_sdk,
        prod_extra_items,
        &test_items,
        &files,
    )
}

#[test]
fn csharp_shared_dir_prod_sdk_and_framework_ref_builtins_resist_test_package_refs() {
    let framework_ref = "  <ItemGroup>\n    <FrameworkReference Include=\"Microsoft.AspNetCore.App\" />\n  </ItemGroup>\n";
    let variants = [
        ("Microsoft.NET.Sdk.Web", "", true, "Web SDK"),
        ("Microsoft.NET.Sdk.Worker", "", false, "Worker SDK"),
        (
            "Microsoft.NET.Sdk",
            framework_ref,
            true,
            "FrameworkReference",
        ),
    ];
    let orders = [
        ("App.csproj", "Tests.csproj", "prod-first"),
        ("ZApp.csproj", "ATests.csproj", "test-first"),
    ];
    for (sdk, extra_items, include_http, variant_label) in variants {
        for (prod_name, test_name, order_label) in orders {
            let label = format!("{variant_label} ({order_label})");
            let report =
                check_shared_dir_sdk_builtins(prod_name, test_name, sdk, extra_items, include_http);
            let expected_tests = if include_http { 2 } else { 1 };
            assert_eq!(
                report["source_sets"]["production"]["files"], 2,
                "{label}: production files: {report}"
            );
            assert_eq!(
                report["source_sets"]["test"]["files"], expected_tests,
                "{label}: test files: {report}"
            );
            assert_eq!(
                report["source_sets"]["production"]["import_cycles"]["unresolved_imports"]["count"],
                0,
                "{label}: prod unresolved: {report}"
            );
            assert_eq!(
                report["source_sets"]["test"]["import_cycles"]["unresolved_imports"]["count"], 0,
                "{label}: test unresolved: {report}"
            );
            for key in [
                "dev_in_production_dependencies",
                "unlisted_dependencies",
                "unused_dependencies",
            ] {
                assert_dependency_findings(&report, key, &[]);
            }
            assert_single_boundary_target(&report, "src/Shared/ProdService.cs", &label);
        }
    }
}

#[test]
fn csharp_shared_dir_plain_test_helper_excluded_from_prod_csproj_promotes_to_test_source_set() {
    let support_helper = "using AutoFixture;\nusing Xunit;\nusing Microsoft.AspNetCore.Mvc.Testing;\n\nnamespace Shared.Tests;\n\npublic class SupportHelper { public int Seed() => 1; }\n";
    let compile_remove =
        "  <ItemGroup>\n    <Compile Remove=\"SupportHelper.cs\" />\n  </ItemGroup>\n";
    let explicit_compile = concat!(
        "  <PropertyGroup>\n",
        "    <EnableDefaultCompileItems>false</EnableDefaultCompileItems>\n",
        "  </PropertyGroup>\n",
        "  <ItemGroup>\n",
        "    <Compile Include=\"Greeter.cs\" />\n",
        "  </ItemGroup>\n",
    );
    let cases = [
        (
            "App.csproj",
            "Tests.csproj",
            compile_remove,
            "prod-first Compile Remove",
        ),
        (
            "ZApp.csproj",
            "ATests.csproj",
            compile_remove,
            "test-first Compile Remove",
        ),
        (
            "App.csproj",
            "Tests.csproj",
            explicit_compile,
            "prod-first EnableDefaultCompileItems=false",
        ),
        (
            "ZApp.csproj",
            "ATests.csproj",
            explicit_compile,
            "test-first EnableDefaultCompileItems=false",
        ),
    ];
    for (prod_name, test_name, compile_items, label) in cases {
        let report = check_shared_dir_repo(
            prod_name,
            test_name,
            compile_items,
            "    <PackageReference Include=\"AutoFixture\" Version=\"4.18.1\" />\n",
            &[("src/Shared/SupportHelper.cs", support_helper)],
        );
        assert_eq!(
            report["source_sets"]["production"]["files"], 2,
            "{label}: production files: {report}"
        );
        assert_eq!(
            report["source_sets"]["test"]["files"], 1,
            "{label}: test files: {report}"
        );
        for key in [
            "dev_in_production_dependencies",
            "unlisted_dependencies",
            "unused_dependencies",
        ] {
            assert_dependency_findings(&report, key, &[]);
        }
        assert_greeter_only_boundary(&report, label);
    }
}

fn assert_zero_dependency_findings(report: &Value) {
    for key in [
        "dev_in_production_dependencies",
        "unlisted_dependencies",
        "unused_dependencies",
    ] {
        assert_dependency_findings(report, key, &[]);
    }
}

fn assert_workspace_counts_and_boundary(
    report: &Value,
    prod_files: u64,
    test_files: u64,
    expected_target: &str,
    label: &str,
) {
    assert_eq!(
        report["source_sets"]["production"]["files"], prod_files,
        "{label}: production files: {report}"
    );
    assert_eq!(
        report["source_sets"]["test"]["files"], test_files,
        "{label}: test files: {report}"
    );
    assert_eq!(
        report["source_sets"]["production"]["import_cycles"]["unresolved_imports"]["count"], 0,
        "{label}: prod unresolved: {report}"
    );
    assert_eq!(
        report["source_sets"]["test"]["import_cycles"]["unresolved_imports"]["count"], 0,
        "{label}: test unresolved: {report}"
    );
    assert_single_boundary_target(report, expected_target, label);
}

fn check_consumer_boundary_repo(
    denied_zone: &str,
    denied_pattern: &str,
    consumer_proj_ref: &str,
    consumer_using: &str,
    extra_files: &[(&str, &str)],
) -> Value {
    let config = format!(
        "boundaries:\n  zones:\n    consumer:\n      patterns: [\"src/Consumer/**\"]\n    {denied_zone}:\n      patterns: [\"{denied_pattern}\"]\n  rules:\n    - from: consumer\n      deny: [{denied_zone}]\n      reason: Consumer must not import {denied_zone}\n"
    );
    let consumer_csproj = format!(
        "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <OutputType>Exe</OutputType>\n    <RootNamespace>Consumer</RootNamespace>\n  </PropertyGroup>\n  <ItemGroup>\n    <ProjectReference Include=\"{consumer_proj_ref}\" />\n  </ItemGroup>\n</Project>\n"
    );
    let program = format!(
        "using {consumer_using};\n\nnamespace Consumer;\n\npublic class Program {{ public static int Main() => 0; }}\n"
    );
    let mut files: Vec<(&str, &str)> = vec![
        ("codeint.yaml", &config),
        ("src/Consumer/Consumer.csproj", &consumer_csproj),
        ("src/Consumer/Program.cs", &program),
    ];
    files.extend_from_slice(extra_files);
    let repo = init_git_repo(&files);
    run_check_json(repo.path())
}

#[test]
fn csharp_shared_dir_explicit_test_compile_include_keeps_default_prod_file_in_production() {
    let prod_csproj = "<Project Sdk=\"Microsoft.NET.Sdk.Web\">\n  <PropertyGroup>\n    <OutputType>Library</OutputType>\n    <RootNamespace>Shared</RootNamespace>\n  </PropertyGroup>\n  <ItemGroup>\n    <Compile Remove=\"GreeterTests.cs\" />\n  </ItemGroup>\n</Project>\n";
    let greeter = "using Microsoft.AspNetCore.Http;\n\nnamespace Shared;\n\npublic class Greeter { public int Greet() => 1; }\n";
    let greeter_tests = "using Xunit;\nusing Shared;\n\nnamespace Shared.Tests;\n\npublic class GreeterTests { [Fact] public void Works() {} }\n";
    for (prod_name, test_name, label) in [
        ("App.csproj", "Tests.csproj", "prod-first"),
        ("ZApp.csproj", "ATests.csproj", "test-first"),
    ] {
        let prod_path = format!("src/Shared/{prod_name}");
        let test_path = format!("src/Shared/{test_name}");
        let test_csproj = format!(
            "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <IsTestProject>true</IsTestProject>\n    <RootNamespace>Shared.Tests</RootNamespace>\n    <EnableDefaultCompileItems>false</EnableDefaultCompileItems>\n  </PropertyGroup>\n  <ItemGroup>\n    <ProjectReference Include=\"{prod_name}\" />\n    <Compile Include=\"Greeter.cs;GreeterTests.cs\" />\n    <PackageReference Include=\"xunit\" Version=\"2.9.0\" />\n  </ItemGroup>\n</Project>\n"
        );
        let proj_ref = format!("..\\Shared\\{prod_name}");
        let report = check_consumer_boundary_repo(
            "shared",
            "src/Shared/**",
            &proj_ref,
            "Shared",
            &[
                (&prod_path, prod_csproj),
                (&test_path, &test_csproj),
                ("src/Shared/Greeter.cs", greeter),
                ("src/Shared/GreeterTests.cs", greeter_tests),
            ],
        );
        assert_workspace_counts_and_boundary(&report, 2, 1, "src/Shared/Greeter.cs", label);
        assert_zero_dependency_findings(&report);
    }
}

#[test]
fn csharp_nested_csproj_compile_exclusions_yield_to_enclosing_compiling_project() {
    let forward_variants = [
        (
            "forward Compile Remove",
            "  <ItemGroup>\n    <Compile Remove=\"ProdFeature.cs\" />\n  </ItemGroup>\n",
        ),
        (
            "forward EnableDefaultCompileItems=false",
            "  <PropertyGroup>\n    <EnableDefaultCompileItems>false</EnableDefaultCompileItems>\n  </PropertyGroup>\n  <ItemGroup>\n    <Compile Include=\"SubTests.cs\" />\n  </ItemGroup>\n",
        ),
    ];
    for (label, nested_test_extra) in forward_variants {
        let sub_tests_csproj = format!(
            "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <IsTestProject>true</IsTestProject>\n    <RootNamespace>App.Sub.Tests</RootNamespace>\n  </PropertyGroup>\n  <ItemGroup>\n    <ProjectReference Include=\"..\\App.csproj\" />\n    <PackageReference Include=\"xunit\" Version=\"2.9.0\" />\n  </ItemGroup>\n{nested_test_extra}</Project>\n"
        );
        let report = check_consumer_boundary_repo(
            "app",
            "src/App/**",
            "..\\App\\App.csproj",
            "App.Sub",
            &[
                (
                    "src/App/App.csproj",
                    "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <OutputType>Library</OutputType>\n    <RootNamespace>App</RootNamespace>\n  </PropertyGroup>\n</Project>\n",
                ),
                ("src/App/Sub/Sub.Tests.csproj", &sub_tests_csproj),
                (
                    "src/App/Sub/ProdFeature.cs",
                    "namespace App.Sub;\n\npublic class ProdFeature { public int Run() => 1; }\n",
                ),
                (
                    "src/App/Sub/SubTests.cs",
                    "using Xunit;\nusing App.Sub;\n\nnamespace App.Sub.Tests;\n\npublic class SubTests { [Fact] public void Works() {} }\n",
                ),
            ],
        );
        assert_workspace_counts_and_boundary(&report, 2, 1, "src/App/Sub/ProdFeature.cs", label);
    }

    let reverse_variants = [
        (
            "reverse Compile Remove",
            "  <ItemGroup>\n    <Compile Remove=\"TestHelper.cs\" />\n  </ItemGroup>\n",
        ),
        (
            "reverse EnableDefaultCompileItems=false",
            "  <PropertyGroup>\n    <EnableDefaultCompileItems>false</EnableDefaultCompileItems>\n  </PropertyGroup>\n  <ItemGroup>\n    <Compile Include=\"ProdFeature.cs\" />\n  </ItemGroup>\n",
        ),
    ];
    for (label, nested_prod_extra) in reverse_variants {
        let prod_sub_csproj = format!(
            "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <OutputType>Library</OutputType>\n    <RootNamespace>ProdSub</RootNamespace>\n  </PropertyGroup>\n{nested_prod_extra}</Project>\n"
        );
        let report = check_consumer_boundary_repo(
            "prod_sub",
            "src/Suite/ProdSub/**",
            "..\\Suite\\ProdSub\\ProdSub.csproj",
            "ProdSub",
            &[
                (
                    "src/Suite/Suite.Tests.csproj",
                    "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <IsTestProject>true</IsTestProject>\n    <RootNamespace>Suite.Tests</RootNamespace>\n  </PropertyGroup>\n  <ItemGroup>\n    <PackageReference Include=\"xunit\" Version=\"2.9.0\" />\n  </ItemGroup>\n</Project>\n",
                ),
                (
                    "src/Suite/SuiteTests.cs",
                    "using Xunit;\n\nnamespace Suite.Tests;\n\npublic class SuiteTests { [Fact] public void Works() {} }\n",
                ),
                ("src/Suite/ProdSub/ProdSub.csproj", &prod_sub_csproj),
                (
                    "src/Suite/ProdSub/ProdFeature.cs",
                    "namespace ProdSub;\n\npublic class ProdFeature { public int Run() => 1; }\n",
                ),
                (
                    "src/Suite/ProdSub/TestHelper.cs",
                    "namespace Suite.Tests.ProdSub;\n\npublic class TestHelper { public int Seed() => 1; }\n",
                ),
            ],
        );
        assert_workspace_counts_and_boundary(
            &report,
            2,
            2,
            "src/Suite/ProdSub/ProdFeature.cs",
            label,
        );
    }
}

const SHARED_DIR_ORDERS: [(&str, &str, &str); 2] = [
    ("App.csproj", "Tests.csproj", "prod-first"),
    ("ZApp.csproj", "ATests.csproj", "test-first"),
];

const GREETER_TESTS_CS: &str = "using Xunit;\nusing Microsoft.AspNetCore.Mvc.Testing;\nusing Shared;\n\nnamespace Shared.Tests;\n\npublic class GreeterTests { [Fact] public void Works() {} }\n";

fn assert_shared_dir_repo_both_orders(
    extra_pkgs: &str,
    extra_files: &[(&str, &str)],
    expected_test_files: u64,
) {
    for (prod_name, test_name, label) in SHARED_DIR_ORDERS {
        let report = check_shared_dir_repo(prod_name, test_name, "", extra_pkgs, extra_files);
        assert_workspace_counts_and_boundary(
            &report,
            2,
            expected_test_files,
            "src/Shared/Greeter.cs",
            label,
        );
        assert_zero_dependency_findings(&report);
    }
}

fn assert_shared_dir_workspace_both_orders(
    prod_sdk: &str,
    prod_extra: &str,
    test_items: &str,
    files: &[(&str, &str)],
    expected_target: &str,
) {
    for (prod_name, test_name, label) in SHARED_DIR_ORDERS {
        let report = check_shared_dir_workspace(
            prod_name, test_name, prod_sdk, prod_extra, test_items, files,
        );
        assert_workspace_counts_and_boundary(&report, 2, 1, expected_target, label);
        assert_zero_dependency_findings(&report);
    }
}

fn assert_shared_dir_helper_packages(
    packages: &[(&str, &str)],
    helpers: &[(&str, &str, &str, &str)],
) {
    let extra_pkgs: String = packages
        .iter()
        .map(|(name, version)| {
            format!("    <PackageReference Include=\"{name}\" Version=\"{version}\" />\n")
        })
        .collect();
    let owned_helpers: Vec<(String, String)> = helpers
        .iter()
        .map(|(file_name, using_ns, attr, method_name)| {
            let class_name = file_name.trim_end_matches(".cs");
            (
                format!("src/Shared/{file_name}"),
                format!(
                    "using {using_ns};\nusing Shared;\n\nnamespace Shared.Tests;\n\npublic class {class_name} {{ [{attr}] public void {method_name}() {{}} }}\n"
                ),
            )
        })
        .collect();
    let mut files: Vec<(&str, &str)> = vec![("src/Shared/GreeterTests.cs", GREETER_TESTS_CS)];
    for (path, content) in &owned_helpers {
        files.push((path.as_str(), content.as_str()));
    }
    assert_shared_dir_repo_both_orders(&extra_pkgs, &files, (helpers.len() + 1) as u64);
}

#[test]
fn csharp_shared_dir_transitive_testhost_and_non_core_test_packages_avoid_boundary_leaks_and_unused_deps()
 {
    assert_shared_dir_helper_packages(
        &[],
        &[(
            "Helper.cs",
            "Microsoft.AspNetCore.TestHost",
            "Fact",
            "Boots",
        )],
    );
    assert_shared_dir_helper_packages(
        &[
            ("Microsoft.AspNetCore.SignalR.Client", "8.0.0"),
            ("Microsoft.AspNetCore.Authentication.JwtBearer", "8.0.0"),
            ("Microsoft.Extensions.Http.Resilience", "8.0.0"),
            ("System.IO.Abstractions.TestingHelpers", "21.0.0"),
        ],
        &[
            (
                "SignalrHelper.cs",
                "Microsoft.AspNetCore.SignalR.Client",
                "Fact",
                "Connects",
            ),
            (
                "JwtHelper.cs",
                "Microsoft.AspNetCore.Authentication.JwtBearer",
                "Fact",
                "Signs",
            ),
            (
                "ResilienceHelper.cs",
                "Microsoft.Extensions.Http.Resilience",
                "Fact",
                "Retries",
            ),
            (
                "FsHelper.cs",
                "System.IO.Abstractions.TestingHelpers",
                "Fact",
                "Mocks",
            ),
        ],
    );
}

#[test]
fn csharp_shared_dir_web_sdk_builtins_are_not_hijacked_by_test_resilience_or_http_packages() {
    let greeter = concat!(
        "using Microsoft.Extensions.Http;\n",
        "using Microsoft.AspNetCore.Authentication.BearerToken;\n",
        "using Microsoft.AspNetCore.StaticAssets;\n",
        "using Microsoft.Net.Http.Headers;\n\n",
        "namespace Shared;\n\n",
        "public class Greeter { public int Greet() => 1; }\n",
    );
    let tests_cs = concat!(
        "using Xunit;\n",
        "using Microsoft.Extensions.Http;\n",
        "using Microsoft.Extensions.Http.Resilience;\n",
        "using Shared;\n\n",
        "namespace Shared.Tests;\n\n",
        "public class GreeterTests { [Fact] public void Works() {} }\n",
    );
    let test_items = concat!(
        "    <PackageReference Include=\"Microsoft.Extensions.Http\" Version=\"8.0.0\" />\n",
        "    <PackageReference Include=\"Microsoft.Extensions.Http.Resilience\" Version=\"8.0.0\" />\n",
    );
    assert_shared_dir_workspace_both_orders(
        "Microsoft.NET.Sdk.Web",
        "",
        test_items,
        &[
            ("src/Shared/Greeter.cs", greeter),
            ("src/Shared/GreeterTests.cs", tests_cs),
        ],
        "src/Shared/Greeter.cs",
    );
}

#[test]
fn csharp_shared_dir_test_helpers_with_qualified_fact_and_system_or_mvc_nuget_packages_have_zero_leaks()
 {
    assert_shared_dir_helper_packages(
        &[
            ("Microsoft.AspNetCore.Mvc.NewtonsoftJson", "8.0.0"),
            ("System.Data.SqlClient", "4.8.6"),
            ("System.Security.Cryptography.Pkcs", "8.0.0"),
            ("System.IO.Packaging", "8.0.0"),
        ],
        &[
            (
                "JsonHelper.cs",
                "Microsoft.AspNetCore.Mvc.NewtonsoftJson",
                "Xunit.Fact",
                "Checks",
            ),
            (
                "SqlHelper.cs",
                "System.Data.SqlClient",
                "Xunit.Fact",
                "Queries",
            ),
            (
                "PkcsHelper.cs",
                "System.Security.Cryptography.Pkcs",
                "Xunit.Fact",
                "Signs",
            ),
            ("PkgHelper.cs", "System.IO.Packaging", "Xunit.Fact", "Packs"),
        ],
    );
}

#[test]
fn csharp_shared_dir_non_bcl_system_parent_usings_resolve_to_declared_direct_sub_packages() {
    assert_shared_dir_helper_packages(
        &[
            ("System.IO.Abstractions.TestingHelpers", "21.0.0"),
            ("System.Reactive.Linq", "6.0.0"),
        ],
        &[
            (
                "FsHelper.cs",
                "System.IO.Abstractions",
                "Xunit.Fact",
                "Mocks",
            ),
            ("RxHelper.cs", "System.Reactive", "Xunit.Fact", "Streams"),
        ],
    );
}

#[test]
fn csharp_shared_dir_prod_files_using_testing_or_testhost_namespaces_stay_in_production() {
    let tests_cs = "using Xunit;\nusing Shared;\n\nnamespace Shared.Tests;\n\npublic class SuiteTests { [Fact] public void Works() {} }\n";
    assert_shared_dir_workspace_both_orders(
        "Microsoft.NET.Sdk",
        "  <ItemGroup>\n    <PackageReference Include=\"Acme.Diagnostics\" Version=\"1.0.0\" />\n  </ItemGroup>\n",
        "",
        &[
            (
                "src/Shared/Experiment.cs",
                "using Acme.Diagnostics.Testing;\n\nnamespace Shared;\n\npublic class Experiment { public int Probe() => 1; }\n",
            ),
            ("src/Shared/SuiteTests.cs", tests_cs),
        ],
        "src/Shared/Experiment.cs",
    );

    let harness_prod_extra = concat!(
        "  <PropertyGroup>\n",
        "    <IsTestProject>false</IsTestProject>\n",
        "  </PropertyGroup>\n",
        "  <ItemGroup>\n",
        "    <PackageReference Include=\"Microsoft.AspNetCore.Mvc.Testing\" Version=\"8.0.0\" />\n",
        "  </ItemGroup>\n",
    );
    assert_shared_dir_workspace_both_orders(
        "Microsoft.NET.Sdk.Web",
        harness_prod_extra,
        "",
        &[
            (
                "src/Shared/Harness.cs",
                "using Microsoft.AspNetCore.TestHost;\n\nnamespace Shared;\n\npublic class Harness { public int Boot() => 1; }\n",
            ),
            ("src/Shared/SuiteTests.cs", tests_cs),
        ],
        "src/Shared/Harness.cs",
    );
}

#[test]
fn csharp_nested_excluded_files_under_enclosing_shared_dir_resolve_ownership_and_deps_cleanly() {
    let prod_csproj = "<Project Sdk=\"Microsoft.NET.Sdk.Web\">\n  <PropertyGroup>\n    <OutputType>Library</OutputType>\n    <RootNamespace>Shared</RootNamespace>\n  </PropertyGroup>\n</Project>\n";
    let sub_csproj = concat!(
        "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
        "  <PropertyGroup>\n",
        "    <OutputType>Library</OutputType>\n",
        "    <RootNamespace>Sub</RootNamespace>\n",
        "  </PropertyGroup>\n",
        "  <ItemGroup>\n",
        "    <Compile Remove=\"SubHelper.cs;SubProd.cs\" />\n",
        "  </ItemGroup>\n",
        "</Project>\n",
    );
    let sub_owned = "namespace Sub;\n\npublic class SubOwned { public int Owned() => 1; }\n";
    let sub_prod = "namespace Shared.Sub;\n\npublic class SubProd { public int Run() => 1; }\n";
    let sub_helper = concat!(
        "using Xunit;\n",
        "using Microsoft.AspNetCore.Authentication.JwtBearer;\n",
        "using Shared.Sub;\n\n",
        "namespace Shared.Tests;\n\n",
        "public class SubHelper { [Fact] public void Checks() {} }\n",
    );
    for (prod_name, test_name, label) in SHARED_DIR_ORDERS {
        let prod_path = format!("src/Shared/{prod_name}");
        let test_path = format!("src/Shared/{test_name}");
        let test_csproj = format!(
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup>\n",
                "    <IsTestProject>true</IsTestProject>\n",
                "    <RootNamespace>Shared.Tests</RootNamespace>\n",
                "  </PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <ProjectReference Include=\"{prod_name}\" />\n",
                "    <PackageReference Include=\"xunit\" Version=\"2.9.0\" />\n",
                "    <PackageReference Include=\"Microsoft.AspNetCore.Authentication.JwtBearer\" Version=\"8.0.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
            prod_name = prod_name
        );
        let proj_ref = format!("..\\Shared\\{prod_name}");
        let report = check_consumer_boundary_repo(
            "shared",
            "src/Shared/**",
            &proj_ref,
            "Shared.Sub",
            &[
                (&prod_path, prod_csproj),
                (&test_path, &test_csproj),
                ("src/Shared/Sub/Sub.csproj", sub_csproj),
                ("src/Shared/Sub/SubOwned.cs", sub_owned),
                ("src/Shared/Sub/SubProd.cs", sub_prod),
                ("src/Shared/Sub/SubHelper.cs", sub_helper),
            ],
        );
        assert_workspace_counts_and_boundary(&report, 3, 1, "src/Shared/Sub/SubProd.cs", label);
        assert_zero_dependency_findings(&report);
    }
}

fn assert_trace_distance(
    repo_root: &std::path::Path,
    from: &str,
    to: &str,
    expected_distance: Option<u64>,
) {
    let trace = run_codeint_json(repo_root, &["trace", from, to], 0);
    match expected_distance {
        Some(distance) => {
            assert_eq!(trace["connected"], json!(true), "{from} -> {to}: {trace}");
            assert_eq!(
                trace["shortest_distance"],
                json!(distance),
                "{from} -> {to}: {trace}"
            );
        }
        None => assert_eq!(trace["connected"], json!(false), "{from} -> {to}: {trace}"),
    }
}

fn check_sibling_lib_repo(
    referenced_csproj: &str,
    consumer_usings: &str,
    lib_files: &[(&str, &str)],
    expected_connected: &[&str],
    expected_disconnected: &[&str],
    label: &str,
) {
    let consumer_csproj = format!(
        "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup><OutputType>Exe</OutputType><RootNamespace>Consumer</RootNamespace></PropertyGroup>\n  <ItemGroup><ProjectReference Include=\"..\\Lib\\{referenced_csproj}\" /></ItemGroup>\n</Project>\n"
    );
    let program = format!(
        "{consumer_usings}\nnamespace Consumer;\n\npublic class Program {{ public static int Main() => 0; }}\n"
    );
    let mut files: Vec<(&str, &str)> = vec![
        ("src/Consumer/Consumer.csproj", &consumer_csproj),
        ("src/Consumer/Program.cs", &program),
    ];
    files.extend_from_slice(lib_files);
    let repo = init_git_repo(&files);
    let report = run_check_json(repo.path());
    assert_eq!(
        report["source_sets"]["production"]["import_cycles"]["unresolved_imports"]["count"], 0,
        "{label} unresolved imports: {report}"
    );
    for target in expected_connected {
        assert_trace_distance(repo.path(), "src/Consumer/Program.cs", target, Some(1));
    }
    for target in expected_disconnected {
        assert_trace_distance(repo.path(), "src/Consumer/Program.cs", target, None);
    }
}

#[test]
fn csharp_sibling_prod_csproj_shared_files_resolve_cleanly_for_referenced_earlier_project() {
    let lib_base = "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Library</OutputType><RootNamespace>Lib</RootNamespace></PropertyGroup>";
    let lib_a =
        format!("{lib_base}<ItemGroup><Compile Remove=\"OnlyB.cs\" /></ItemGroup></Project>\n");
    let lib_b =
        format!("{lib_base}<ItemGroup><Compile Remove=\"OnlyA.cs\" /></ItemGroup></Project>\n");
    let lib_plain = format!("{lib_base}</Project>\n");

    check_sibling_lib_repo(
        "LibA.csproj",
        "using Lib;\nusing Lib.Common;\n",
        &[
            ("src/Lib/LibA.csproj", &lib_a),
            ("src/Lib/LibB.csproj", &lib_b),
            (
                "src/Lib/OnlyA.cs",
                "using Lib.Common;\n\nnamespace Lib;\n\npublic class OnlyA { public int Run() => 1; }\n",
            ),
            (
                "src/Lib/OnlyB.cs",
                "using Lib.Common;\n\nnamespace Lib;\n\npublic class OnlyB { public int Run() => 2; }\n",
            ),
            (
                "src/Lib/Common/Util.cs",
                "namespace Lib.Common;\n\npublic class Util { public int Compute() => 3; }\n",
            ),
        ],
        &["src/Lib/Common/Util.cs", "src/Lib/OnlyA.cs"],
        &["src/Lib/OnlyB.cs"],
        "LibA/LibB",
    );

    check_sibling_lib_repo(
        "Lib.Aot.csproj",
        "using Lib.Core;\n",
        &[
            ("src/Lib/Lib.Aot.csproj", &lib_plain),
            ("src/Lib/Lib.Standard.csproj", &lib_plain),
            (
                "src/Lib/Core/Engine.cs",
                "namespace Lib.Core;\n\npublic class Engine { public int Start() => 1; }\n",
            ),
        ],
        &["src/Lib/Core/Engine.cs"],
        &[],
        "Lib.Aot/Lib.Standard",
    );
}

#[test]
fn csharp_test_files_inside_non_test_csproj_resolve_sibling_test_helpers() {
    let override_repo = init_git_repo(&[
        (
            "codeint.yaml",
            concat!(
                "source_sets:\n",
                "  test:\n",
                "    - \"src/App/TestSupport/**\"\n",
                "    - \"src/App/TestCases/**\"\n",
            ),
        ),
        (
            "src/App/App.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Exe</OutputType><RootNamespace>App</RootNamespace></PropertyGroup></Project>\n",
        ),
        (
            "src/App/Program.cs",
            "namespace App;\n\npublic class Program { public static int Main() => 0; }\n",
        ),
        (
            "src/App/TestSupport/HelperB.cs",
            "namespace App.TestSupport;\n\npublic class HelperB { public int Seed() => 1; }\n",
        ),
        (
            "src/App/TestCases/Runner.cs",
            "using App.TestSupport;\n\nnamespace App.TestCases;\n\npublic class Runner { public int Run() => 2; }\n",
        ),
    ]);
    let override_report = run_check_json(override_repo.path());
    assert_eq!(
        override_report["source_sets"]["test"]["import_cycles"]["unresolved_imports"]["count"], 0,
        "source_sets.test override unresolved: {override_report}"
    );
    assert_eq!(
        override_report["source_sets"]["production"]["import_cycles"]["unresolved_imports"]["count"],
        0,
        "prod unresolved: {override_report}"
    );
    let trace_helper = run_codeint_json(
        override_repo.path(),
        &[
            "trace",
            "src/App/TestCases/Runner.cs",
            "src/App/TestSupport/HelperB.cs",
        ],
        0,
    );
    assert_eq!(trace_helper["connected"], json!(true));
    assert_eq!(trace_helper["shortest_distance"], json!(1));

    let is_test_false_repo = init_git_repo(&[
        (
            "src/App/App.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup>\n",
                "    <OutputType>Library</OutputType>\n",
                "    <RootNamespace>App</RootNamespace>\n",
                "    <IsTestProject>false</IsTestProject>\n",
                "  </PropertyGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "src/App/Service.cs",
            "namespace App;\n\npublic class Service { public int Run() => 1; }\n",
        ),
        (
            "src/App/Tests/Helpers/TestHelper.cs",
            "namespace App.Tests.Helpers;\n\npublic class TestHelper { public int Seed() => 1; }\n",
        ),
        (
            "src/App/Tests/ServiceTests.cs",
            "using App.Tests.Helpers;\n\nnamespace App.Tests;\n\npublic class ServiceTests { public int Verify() => 1; }\n",
        ),
    ]);
    let is_test_false_report = run_check_json(is_test_false_repo.path());
    assert_eq!(
        is_test_false_report["source_sets"]["test"]["import_cycles"]["unresolved_imports"]["count"],
        0,
        "IsTestProject=false unresolved: {is_test_false_report}"
    );

    let conditional_xunit_repo = init_git_repo(&[
        (
            "src/App/App.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup>\n",
                "    <OutputType>Library</OutputType>\n",
                "    <RootNamespace>App</RootNamespace>\n",
                "  </PropertyGroup>\n",
                "  <ItemGroup Condition=\"'$(Configuration)' == 'Test'\">\n",
                "    <PackageReference Include=\"xunit\" Version=\"2.9.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "src/App/Service.cs",
            "namespace App;\n\npublic class Service { public int Run() => 1; }\n",
        ),
        (
            "src/App/Helpers/AssertHelper.cs",
            "using Xunit;\n\nnamespace App.Helpers;\n\npublic class AssertHelper { [Fact] public void Checks() {} }\n",
        ),
        (
            "src/App/Suite/Runner.cs",
            "using Xunit;\nusing App.Helpers;\n\nnamespace App.Suite;\n\npublic class Runner { [Fact] public void Runs() {} }\n",
        ),
    ]);
    let conditional_report = run_check_json(conditional_xunit_repo.path());
    assert_eq!(
        conditional_report["source_sets"]["test"]["import_cycles"]["unresolved_imports"]["count"],
        0,
        "conditional xunit unresolved: {conditional_report}"
    );
}

#[test]
fn csharp_bcl_system_namespaces_flag_unused_child_packages_while_non_bcl_allow_list_resolves() {
    let repo = init_git_repo(&[
        (
            "src/App/App.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup>\n",
                "    <OutputType>Exe</OutputType>\n",
                "    <RootNamespace>App</RootNamespace>\n",
                "  </PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <PackageReference Include=\"System.Text.Json.JsonDiffPatch\" Version=\"2.0.0\" />\n",
                "    <PackageReference Include=\"System.IO.Pipes.AccessControl\" Version=\"5.0.0\" />\n",
                "    <PackageReference Include=\"System.Net.WebSockets.Client\" Version=\"4.3.2\" />\n",
                "    <PackageReference Include=\"System.Xml.XPath.XDocument\" Version=\"4.3.0\" />\n",
                "    <PackageReference Include=\"System.Threading.Channels.Extensions\" Version=\"1.0.0\" />\n",
                "    <PackageReference Include=\"System.Collections.Immutable.Extensions\" Version=\"1.0.0\" />\n",
                "    <PackageReference Include=\"System.Security.Cryptography.X509Certificates.Extensions\" Version=\"1.0.0\" />\n",
                "    <PackageReference Include=\"System.IO.Abstractions.TestingHelpers\" Version=\"21.0.0\" />\n",
                "    <PackageReference Include=\"System.Reactive.Linq\" Version=\"6.0.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "src/App/Program.cs",
            concat!(
                "using System.Text.Json;\n",
                "using System.IO.Pipes;\n",
                "using System.Net.WebSockets;\n",
                "using System.Xml.XPath;\n",
                "using System.Threading.Channels;\n",
                "using System.Collections.Immutable;\n",
                "using System.Security.Cryptography.X509Certificates;\n",
                "using System.IO.Abstractions;\n",
                "using System.Reactive;\n\n",
                "namespace App;\n\n",
                "public class Program { public static int Main() => 0; }\n",
            ),
        ),
    ]);

    let report = run_check_json(repo.path());
    assert_dependency_findings(
        &report,
        "unused_dependencies",
        &[
            (
                "src/App/App.csproj",
                "System.Collections.Immutable.Extensions",
            ),
            ("src/App/App.csproj", "System.IO.Pipes.AccessControl"),
            ("src/App/App.csproj", "System.Net.WebSockets.Client"),
            (
                "src/App/App.csproj",
                "System.Security.Cryptography.X509Certificates.Extensions",
            ),
            ("src/App/App.csproj", "System.Text.Json.JsonDiffPatch"),
            ("src/App/App.csproj", "System.Threading.Channels.Extensions"),
            ("src/App/App.csproj", "System.Xml.XPath.XDocument"),
        ],
    );
    assert_dependency_findings(&report, "unlisted_dependencies", &[]);
    assert_dependency_findings(&report, "dev_in_production_dependencies", &[]);
}

#[test]
fn csharp_package_filter_and_trace_follow_file_dependency_owners_for_nested_excluded_files() {
    let indirect_only_repo = init_git_repo(&[
        (
            "src/Shared/App.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup>\n",
                "    <OutputType>Library</OutputType>\n",
                "    <RootNamespace>Shared</RootNamespace>\n",
                "  </PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <PackageReference Include=\"Dapper\" Version=\"2.1.35\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "src/Shared/Sub/Sub.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup>\n",
                "    <OutputType>Library</OutputType>\n",
                "    <RootNamespace>Sub</RootNamespace>\n",
                "  </PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <Compile Remove=\"SubProd.cs\" />\n",
                "    <PackageReference Include=\"Serilog\" Version=\"4.0.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "src/Shared/Sub/SubOwned.cs",
            "using Serilog;\n\nnamespace Sub;\n\npublic class SubOwned { public int Owned() => 1; }\n",
        ),
        (
            "src/Shared/Sub/SubProd.cs",
            "using Dapper;\n\nnamespace Shared.Sub;\n\npublic class SubProd { public int Run() => 1; }\n",
        ),
    ]);

    let shared_pkg = run_codeint_json(
        indirect_only_repo.path(),
        &["check", "--package", "src/Shared"],
        0,
    );
    assert_eq!(shared_pkg["files"], json!(1));
    assert_eq!(shared_pkg["source_sets"]["production"]["files"], json!(1));
    assert!(
        shared_pkg["source_sets"]["production"]["import_cycles"]["reference_range"]["source"]
            .as_str()
            .is_some_and(|source| source.contains("C#")),
        "expected C# language reference range for src/Shared: {shared_pkg}"
    );
    assert_zero_dependency_findings(&shared_pkg);

    let sub_pkg = run_codeint_json(
        indirect_only_repo.path(),
        &["check", "--package", "src/Shared/Sub"],
        0,
    );
    assert_eq!(sub_pkg["files"], json!(1));
    assert_eq!(sub_pkg["source_sets"]["production"]["files"], json!(1));
    assert!(
        sub_pkg["source_sets"]["production"]["import_cycles"]["reference_range"]["source"]
            .as_str()
            .is_some_and(|source| source.contains("C#")),
        "expected C# language reference range for src/Shared/Sub: {sub_pkg}"
    );
    assert_zero_dependency_findings(&sub_pkg);

    let shared_with_program_repo = init_git_repo(&[
        (
            "src/Shared/App.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup>\n",
                "    <OutputType>Exe</OutputType>\n",
                "    <RootNamespace>Shared</RootNamespace>\n",
                "  </PropertyGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "src/Shared/Tests.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup>\n",
                "    <IsTestProject>true</IsTestProject>\n",
                "    <RootNamespace>Shared.Tests</RootNamespace>\n",
                "  </PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <ProjectReference Include=\"App.csproj\" />\n",
                "    <PackageReference Include=\"xunit\" Version=\"2.9.0\" />\n",
                "    <PackageReference Include=\"Microsoft.AspNetCore.Authentication.JwtBearer\" Version=\"8.0.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "src/Shared/Program.cs",
            "using Shared.Sub;\n\nnamespace Shared;\n\npublic class Program { public static int Main() => 0; }\n",
        ),
        (
            "src/Shared/Sub/Sub.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup>\n",
                "    <OutputType>Library</OutputType>\n",
                "    <RootNamespace>Sub</RootNamespace>\n",
                "  </PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <Compile Remove=\"SubHelper.cs;SubProd.cs\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "src/Shared/Sub/SubOwned.cs",
            "namespace Sub;\n\npublic class SubOwned { public int Owned() => 1; }\n",
        ),
        (
            "src/Shared/Sub/SubProd.cs",
            "namespace Shared.Sub;\n\npublic class SubProd { public int Run() => 1; }\n",
        ),
        (
            "src/Shared/Sub/SubHelper.cs",
            concat!(
                "using Xunit;\n",
                "using Microsoft.AspNetCore.Authentication.JwtBearer;\n",
                "using Shared.Sub;\n\n",
                "namespace Shared.Tests;\n\n",
                "public class SubHelper { [Fact] public void Checks() {} }\n",
            ),
        ),
    ]);

    let e3_shared = run_codeint_json(
        shared_with_program_repo.path(),
        &["check", "--package", "src/Shared"],
        0,
    );
    assert_eq!(e3_shared["source_sets"]["production"]["files"], json!(2));
    assert_eq!(e3_shared["source_sets"]["test"]["files"], json!(1));
    assert_eq!(
        e3_shared["source_sets"]["production"]["import_cycles"]["unresolved_imports"]["count"],
        json!(0)
    );
    assert_eq!(
        e3_shared["source_sets"]["test"]["import_cycles"]["unresolved_imports"]["count"],
        json!(0)
    );
    assert_zero_dependency_findings(&e3_shared);

    let e3_sub = run_codeint_json(
        shared_with_program_repo.path(),
        &["check", "--package", "src/Shared/Sub"],
        0,
    );
    assert_eq!(e3_sub["source_sets"]["production"]["files"], json!(1));
    assert_eq!(e3_sub["source_sets"]["test"], Value::Null);
    assert_eq!(e3_sub["dependencies"], Value::Null);

    let e3_trace = run_codeint_json(
        shared_with_program_repo.path(),
        &[
            "trace",
            "--package",
            "src/Shared",
            "src/Shared/Program.cs",
            "src/Shared/Sub/SubProd.cs",
        ],
        0,
    );
    assert_eq!(e3_trace["connected"], json!(true));
    assert_eq!(e3_trace["shortest_distance"], json!(1));

    let e3_whole = run_codeint_json(shared_with_program_repo.path(), &["check", "--all"], 0);
    assert_eq!(
        package_file_counts(&e3_whole, "test"),
        vec![("src/Shared", 1)],
        "whole-repo test packages must match --package for nested excluded test file: {e3_whole}"
    );
}

fn find_package<'a>(report: &'a Value, source_set: &str, package_path: &str) -> &'a Value {
    report["source_sets"][source_set]["packages"]
        .as_array()
        .expect("source set packages")
        .iter()
        .find(|entry| entry["path"] == json!(package_path))
        .unwrap_or_else(|| panic!("missing package {package_path} in {source_set}: {report}"))
}

fn nested_excluded_sub_repo(
    app_sdk: &str,
    app_output_type: &str,
    compile_remove: &str,
    extra_files: &[(&str, &str)],
) -> tempfile::TempDir {
    let app_csproj = format!(
        "<Project Sdk=\"{app_sdk}\">\n  <PropertyGroup>\n    <OutputType>{app_output_type}</OutputType>\n    <RootNamespace>Shared</RootNamespace>\n  </PropertyGroup>\n</Project>\n"
    );
    let sub_csproj = format!(
        "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <OutputType>Library</OutputType>\n    <RootNamespace>Sub</RootNamespace>\n  </PropertyGroup>\n  <ItemGroup>\n    <Compile Remove=\"{compile_remove}\" />\n  </ItemGroup>\n</Project>\n"
    );
    let mut files: Vec<(&str, &str)> = vec![
        ("src/Shared/App.csproj", app_csproj.as_str()),
        ("src/Shared/Sub/Sub.csproj", sub_csproj.as_str()),
        (
            "src/Shared/Sub/SubOwned.cs",
            "namespace Sub;\n\npublic class SubOwned { public int Owned() => 1; }\n",
        ),
    ];
    files.extend_from_slice(extra_files);
    init_git_repo(&files)
}

fn assert_scoped_production_matches_whole_package(
    repo_path: &std::path::Path,
    package_path: &str,
    whole_pkg: &Value,
) -> Value {
    let scoped = run_codeint_json(repo_path, &["check", "--all", "--package", package_path], 0);
    assert_eq!(
        scoped["source_sets"]["production"]["files"],
        whole_pkg["files"]
    );
    assert_eq!(
        scoped["source_sets"]["production"]["source_lines"],
        whole_pkg["source_lines"]
    );
    assert_eq!(
        scoped["source_sets"]["production"]["erosion"]["total_function_mass"],
        whole_pkg["erosion"]["total_function_mass"]
    );
    assert_eq!(
        scoped["source_sets"]["production"]["import_cycles"]["modules_in_import_cycles"],
        whole_pkg["import_cycles"]["modules_in_import_cycles"]
    );
    scoped
}

#[test]
fn csharp_whole_repo_packages_breakdown_matches_package_filter_and_framework_profiles() {
    let repo = nested_excluded_sub_repo(
        "Microsoft.NET.Sdk.Web",
        "Exe",
        "SubProd.cs;Other/SubOther.cs",
        &[
            (
                "src/Shared/Sub/SubProd.cs",
                "using Shared.Sub.Other;\n\nnamespace Shared.Sub;\n\npublic class SubProd { public int Run() => 1; }\n",
            ),
            (
                "src/Shared/Sub/Other/SubOther.cs",
                "using Shared.Sub;\n\nnamespace Shared.Sub.Other;\n\npublic class SubOther { public int Run() => 2; }\n",
            ),
        ],
    );

    let whole = run_codeint_json(repo.path(), &["check", "--all"], 0);
    let shared = find_package(&whole, "production", "src/Shared");
    let sub = find_package(&whole, "production", "src/Shared/Sub");

    assert_eq!(shared["files"], json!(2), "whole={whole}");
    assert_eq!(
        shared["import_cycles"]["modules_in_import_cycles"],
        json!(2),
        "whole={whole}"
    );
    assert_eq!(
        shared["import_cycles"]["ratio"],
        json!(1.0),
        "whole={whole}"
    );
    assert_eq!(
        shared["framework_profiles"],
        json!(["aspnet-core"]),
        "whole={whole}"
    );

    assert_eq!(sub["files"], json!(1), "whole={whole}");
    assert_eq!(
        sub["import_cycles"]["modules_in_import_cycles"],
        json!(0),
        "whole={whole}"
    );
    assert_eq!(sub["import_cycles"]["ratio"], json!(0.0), "whole={whole}");

    let scoped_shared =
        assert_scoped_production_matches_whole_package(repo.path(), "src/Shared", shared);
    assert_eq!(
        scoped_shared["framework_profiles"],
        shared["framework_profiles"]
    );
    let _ = assert_scoped_production_matches_whole_package(repo.path(), "src/Shared/Sub", sub);
}

#[test]
fn csharp_skipped_nested_excluded_file_follows_enclosing_package_under_package_filter() {
    let repo = nested_excluded_sub_repo(
        "Microsoft.NET.Sdk",
        "Library",
        "Broken.cs",
        &[(
            "src/Shared/Sub/Broken.cs",
            "namespace Shared.Sub;\npublic class Broken { string s = \"unterminated;\n",
        )],
    );

    let shared_pkg = run_codeint_json(
        repo.path(),
        &["check", "--all", "--package", "src/Shared"],
        0,
    );
    let shared_skipped: Vec<&str> = shared_pkg["skipped"]
        .as_array()
        .expect("src/Shared skipped array")
        .iter()
        .filter_map(|entry| entry["path"].as_str())
        .collect();
    assert_eq!(
        shared_skipped,
        vec!["src/Shared/Sub/Broken.cs"],
        "shared_pkg={shared_pkg}"
    );

    let sub_pkg = run_codeint_json(
        repo.path(),
        &["check", "--all", "--package", "src/Shared/Sub"],
        0,
    );
    assert_eq!(
        sub_pkg["skipped"],
        Value::Null,
        "excluded skipped file must not appear in src/Shared/Sub: {sub_pkg}"
    );
}

#[test]
fn csharp_test_project_resolves_referenced_non_test_helper_library_under_tests_folder() {
    let variants = [
        (
            "plain library",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup>\n",
                "    <OutputType>Library</OutputType>\n",
                "    <RootNamespace>TestSupport</RootNamespace>\n",
                "  </PropertyGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "explicit IsTestProject=false",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup>\n",
                "    <OutputType>Library</OutputType>\n",
                "    <IsTestProject>false</IsTestProject>\n",
                "    <RootNamespace>TestSupport</RootNamespace>\n",
                "  </PropertyGroup>\n",
                "</Project>\n",
            ),
        ),
    ];

    for (label, helper_csproj) in variants {
        let repo = init_git_repo(&[
            ("tests/TestSupport/TestSupport.csproj", helper_csproj),
            (
                "tests/TestSupport/OrderBuilder.cs",
                "namespace TestSupport;\n\npublic class OrderBuilder { public int Build() => 1; }\n",
            ),
            (
                "tests/App.Tests/App.Tests.csproj",
                concat!(
                    "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                    "  <PropertyGroup>\n",
                    "    <IsTestProject>true</IsTestProject>\n",
                    "    <RootNamespace>App.Tests</RootNamespace>\n",
                    "  </PropertyGroup>\n",
                    "  <ItemGroup>\n",
                    "    <ProjectReference Include=\"../TestSupport/TestSupport.csproj\" />\n",
                    "    <PackageReference Include=\"xunit\" Version=\"2.9.0\" />\n",
                    "  </ItemGroup>\n",
                    "</Project>\n",
                ),
            ),
            (
                "tests/App.Tests/OrderTests.cs",
                concat!(
                    "using Xunit;\n",
                    "using TestSupport;\n\n",
                    "namespace App.Tests;\n\n",
                    "public class OrderTests { [Fact] public void Builds() => _ = new OrderBuilder().Build(); }\n",
                ),
            ),
        ]);

        let report = run_codeint_json(repo.path(), &["check", "--all"], 0);
        assert_eq!(
            report["source_sets"]["test"]["import_cycles"]["unresolved_imports"]["count"],
            json!(0),
            "{label}: {report}"
        );

        let trace = run_codeint_json(
            repo.path(),
            &[
                "trace",
                "tests/App.Tests/OrderTests.cs",
                "tests/TestSupport/OrderBuilder.cs",
            ],
            0,
        );
        assert_eq!(trace["connected"], json!(true), "{label}: {trace}");
        assert_eq!(trace["shortest_distance"], json!(1), "{label}: {trace}");
    }
}

#[test]
fn csharp_declared_namespaces_reach_only_matching_files() {
    let repo = init_git_repo(&[
        (
            "App/App.csproj",
            r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><OutputType>Exe</OutputType></PropertyGroup></Project>"#,
        ),
        (
            "App/Program.cs",
            "using App.Models; namespace App; public class Program { public static void Main() {} }",
        ),
        (
            "App/Models/Billing/Invoice.cs",
            "namespace App.Models { public class Invoice {} }",
        ),
        (
            "App/Elsewhere/Item.cs",
            "namespace App.Models; public class Item {}",
        ),
        ("App/Models/Global.cs", "public class Global {}"),
        (
            "App/Models/Unused.cs",
            "namespace App.Unused; public class Unused {}",
        ),
    ]);
    let report = run_codeint_json(repo.path(), &["check", "--all"], 0);
    let prod = &report["source_sets"]["production"];
    assert_eq!(prod["import_cycles"]["unresolved_imports"]["count"], 0);
    let paths: Vec<_> = prod["orphan_files"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, ["App/Models/Global.cs", "App/Models/Unused.cs"]);
}

#[test]
fn csharp_production_imports_keep_inherited_dev_classification_across_cycles() {
    let repo = init_git_repo(&[
        (
            "App/App.csproj",
            r#"<Project Sdk="Microsoft.NET.Sdk"><ItemGroup><ProjectReference Include="../Left/Left.csproj"/><ProjectReference Include="../Right/Right.csproj"/></ItemGroup></Project>"#,
        ),
        (
            "App/Program.cs",
            "using Xunit; namespace App; public class Program {}",
        ),
        (
            "Left/Left.csproj",
            r#"<Project Sdk="Microsoft.NET.Sdk"><ItemGroup><ProjectReference Include="../Shared/Shared.csproj"/></ItemGroup></Project>"#,
        ),
        (
            "Right/Right.csproj",
            r#"<Project Sdk="Microsoft.NET.Sdk"><ItemGroup><ProjectReference Include="../Shared/Shared.csproj"/></ItemGroup></Project>"#,
        ),
        (
            "Shared/Shared.csproj",
            r#"<Project Sdk="Microsoft.NET.Sdk"><ItemGroup><ProjectReference Include="../App/App.csproj"/><PackageReference Include="xunit" Version="2.9.3"/></ItemGroup></Project>"#,
        ),
        ("Shared/Types.cs", "namespace Shared; public class Types {}"),
    ]);
    let report = run_codeint_json(repo.path(), &["check"], 0);
    assert_dependency_findings(
        &report,
        "dev_in_production_dependencies",
        &[("App/App.csproj", "xunit")],
    );
    assert_dependency_findings(&report, "unused_dependencies", &[]);
    assert_dependency_findings(&report, "unlisted_dependencies", &[]);
}

#[test]
fn csharp_static_imports_find_the_type_in_its_declared_namespace() {
    let project = r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><OutputType>Exe</OutputType></PropertyGroup></Project>"#;
    let repo = init_git_repo(&[
        ("App/App.csproj", project),
        (
            "App/Program.cs",
            "using static App.Models.Invoice; namespace App; public class Program { public static void Main() { Print(); } }",
        ),
        (
            "App/Models/Invoice.cs",
            "namespace App.Models; public static class Invoice { public static void Print() {} }",
        ),
    ]);
    let report = run_codeint_json(repo.path(), &["check"], 0);
    assert_eq!(
        report["source_sets"]["production"]["import_cycles"]["unresolved_imports"]["count"],
        0
    );
    assert_orphan_findings(&report, &[], "static import");
}
