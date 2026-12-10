use serde_json::{Value, json};

use crate::common::{
    check_json_with_config, init_git_repo, run_check_json, run_codeint_output, write_repo_file,
};

fn orphan_paths(report: &Value) -> Vec<&str> {
    report["source_sets"]["production"]["orphan_files"]["findings"]
        .as_array()
        .expect("orphan findings")
        .iter()
        .filter_map(|finding| finding["path"].as_str())
        .collect()
}

fn package_profiles<'a>(report: &'a Value, pkg_path: &str) -> Option<Vec<&'a str>> {
    let pkg = report["source_sets"]["production"]["packages"]
        .as_array()
        .expect("production packages")
        .iter()
        .find(|candidate| candidate["path"] == pkg_path)
        .unwrap_or_else(|| panic!("package {pkg_path} missing from {report}"));
    pkg.get("framework_profiles").map(|value| {
        value
            .as_array()
            .expect("framework_profiles array")
            .iter()
            .map(|item| item.as_str().expect("profile name"))
            .collect()
    })
}

fn assert_package_profiles(report: &Value, pkg_path: &str, expected: Option<&[&str]>) {
    let actual = package_profiles(report, pkg_path);
    let expected_vec = expected.map(|slice| slice.to_vec());
    assert_eq!(actual, expected_vec, "profiles mismatch for {pkg_path}");
}

#[test]
fn aspnet_core_auto_activates_prevents_false_orphans_and_respects_disable() {
    let repo = init_git_repo(&[
        (
            "src/Web/Web.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk.Web\">\n",
                "  <PropertyGroup>\n",
                "    <RootNamespace>Shop.Web</RootNamespace>\n",
                "  </PropertyGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "src/Web/Program.cs",
            concat!(
                "using Microsoft.AspNetCore.Builder;\n\n",
                "namespace Shop.Web;\n\n",
                "public class Program { public static int Main() { return 0; } }\n",
            ),
        ),
        (
            "src/Web/Startup.cs",
            concat!(
                "namespace Shop.Web;\n\n",
                "public class Startup { public int Configure() { return 1; } }\n",
            ),
        ),
        (
            "src/Web/Controllers/OrdersController.cs",
            concat!(
                "using Shop.Web.Services;\n\n",
                "namespace Shop.Web.Controllers;\n\n",
                "public class OrdersController { public int List() { return 1; } }\n",
            ),
        ),
        (
            "src/Web/Endpoints/HealthEndpoints.cs",
            concat!(
                "namespace Shop.Web.Endpoints;\n\n",
                "public class HealthEndpoints { public int Ping() { return 200; } }\n",
            ),
        ),
        (
            "src/Web/Middleware/CorrelationMiddleware.cs",
            concat!(
                "namespace Shop.Web.Middleware;\n\n",
                "public class CorrelationMiddleware { public int Invoke() { return 1; } }\n",
            ),
        ),
        (
            "src/Web/Hubs/NotificationsHub.cs",
            concat!(
                "namespace Shop.Web.Hubs;\n\n",
                "public class NotificationsHub { public int Broadcast() { return 1; } }\n",
            ),
        ),
        (
            "src/Web/Services/OrderService.cs",
            concat!(
                "namespace Shop.Web.Services;\n\n",
                "public class OrderService { public int Count() { return 1; } }\n",
            ),
        ),
        (
            "src/Web/Unused/DeadService.cs",
            concat!(
                "namespace Shop.Web.Unused;\n\n",
                "public class DeadService { public int Run() { return 0; } }\n",
            ),
        ),
    ]);

    let report = run_check_json(repo.path());
    assert_eq!(report["framework_profiles"], json!(["aspnet-core"]));
    assert_package_profiles(&report, "src/Web", Some(&["aspnet-core"]));
    assert_eq!(orphan_paths(&report), vec!["src/Web/Unused/DeadService.cs"]);

    let disabled = check_json_with_config(repo.path(), r#"{ "framework_profiles": false }"#);
    assert!(disabled.get("framework_profiles").is_none());
    assert_package_profiles(&disabled, "src/Web", None);
    let disabled_orphans = orphan_paths(&disabled);
    assert!(
        disabled_orphans.contains(&"src/Web/Controllers/OrdersController.cs"),
        "expected controller to become orphan when profile disabled: {disabled_orphans:?}"
    );
    assert!(
        disabled_orphans.contains(&"src/Web/Endpoints/HealthEndpoints.cs"),
        "expected endpoints to become orphan when profile disabled: {disabled_orphans:?}"
    );
    assert!(
        disabled_orphans.contains(&"src/Web/Middleware/CorrelationMiddleware.cs"),
        "expected middleware to become orphan when profile disabled: {disabled_orphans:?}"
    );
    assert!(
        disabled_orphans.contains(&"src/Web/Hubs/NotificationsHub.cs"),
        "expected hub to become orphan when profile disabled: {disabled_orphans:?}"
    );
    assert!(
        disabled_orphans.contains(&"src/Web/Services/OrderService.cs"),
        "expected service imported only by controller to become orphan when disabled: {disabled_orphans:?}"
    );
}

#[test]
fn ef_core_auto_activates_keeps_editable_migrations_in_production_and_snapshots_in_generated() {
    let repo = init_git_repo(&[
        (
            "src/Worker/Worker.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup>\n",
                "    <OutputType>Exe</OutputType>\n",
                "    <RootNamespace>Shop.Worker</RootNamespace>\n",
                "  </PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <PackageReference Include=\"Microsoft.EntityFrameworkCore.SqlServer\" Version=\"8.0.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "src/Worker/Program.cs",
            concat!(
                "using Microsoft.EntityFrameworkCore;\n\n",
                "namespace Shop.Worker;\n\n",
                "public class Program { public static int Main() { return 0; } }\n",
            ),
        ),
        (
            "src/Worker/Migrations/20260101000000_Init.cs",
            concat!(
                "namespace Shop.Worker.Migrations;\n\n",
                "public class InitMigration { public int Up() { return 1; } }\n",
            ),
        ),
        (
            "src/Worker/Migrations/20260101000000_Init.Designer.cs",
            concat!(
                "namespace Shop.Worker.Migrations;\n\n",
                "public partial class InitMigration { public int Build() { return 1; } }\n",
            ),
        ),
        (
            "src/Worker/Migrations/AppDbContextModelSnapshot.cs",
            concat!(
                "namespace Shop.Worker.Migrations;\n\n",
                "public class AppDbContextModelSnapshot { public int BuildModel() { return 1; } }\n",
            ),
        ),
        (
            "src/Worker/Data/AppDbContext.cs",
            concat!(
                "using Shop.Worker.Models;\n\n",
                "namespace Shop.Worker.Data;\n\n",
                "public class AppDbContext { public int Save() { return 1; } }\n",
            ),
        ),
        (
            "src/Worker/Data/Configurations/OrderConfiguration.cs",
            concat!(
                "namespace Shop.Worker.Data.Configurations;\n\n",
                "public class OrderConfiguration { public int Configure() { return 1; } }\n",
            ),
        ),
        (
            "src/Worker/Models/Order.cs",
            concat!(
                "namespace Shop.Worker.Models;\n\n",
                "public class Order { public int Id() { return 1; } }\n",
            ),
        ),
        (
            "src/Worker/Unused/DeadWorkerHelper.cs",
            concat!(
                "namespace Shop.Worker.Unused;\n\n",
                "public class DeadWorkerHelper { public int Nope() { return 0; } }\n",
            ),
        ),
        (
            "src/Worker/vendor/ThirdParty/Migrations/VendorModelSnapshot.cs",
            concat!(
                "namespace Vendor.Migrations;\n\n",
                "public class VendorModelSnapshot { public int Build() { return 1; } }\n",
            ),
        ),
    ]);

    let report = run_check_json(repo.path());
    assert_eq!(report["framework_profiles"], json!(["ef-core"]));
    assert_package_profiles(&report, "src/Worker", Some(&["ef-core"]));
    assert_eq!(
        report["source_sets"]["production"]["files"], 6,
        "hand-editable migration must stay in production: {report}"
    );
    assert_eq!(
        report["source_sets"]["generated"]["files"], 2,
        "designer and snapshot must be in generated: {report}"
    );
    assert_eq!(
        report["source_sets"]["vendored"]["files"], 1,
        "vendored snapshot must remain vendored: {report}"
    );
    assert_eq!(
        orphan_paths(&report),
        vec!["src/Worker/Unused/DeadWorkerHelper.cs"]
    );

    let overridden_prod = check_json_with_config(
        repo.path(),
        r#"{ "source_sets": { "production": ["src/Worker/Migrations/AppDbContextModelSnapshot.cs"] } }"#,
    );
    assert_eq!(overridden_prod["framework_profiles"], json!(["ef-core"]));
    assert_eq!(overridden_prod["source_sets"]["production"]["files"], 7);
    assert_eq!(overridden_prod["source_sets"]["generated"]["files"], 1);

    let disabled = check_json_with_config(repo.path(), r#"{ "framework_profiles": false }"#);
    assert!(disabled.get("framework_profiles").is_none());
    let disabled_orphans = orphan_paths(&disabled);
    assert!(
        disabled_orphans.contains(&"src/Worker/Migrations/20260101000000_Init.cs"),
        "expected hand-editable migration to become orphan when ef-core disabled: {disabled_orphans:?}"
    );
    assert!(
        disabled_orphans.contains(&"src/Worker/Data/AppDbContext.cs"),
        "expected DbContext to become orphan when ef-core disabled: {disabled_orphans:?}"
    );
    assert!(
        disabled_orphans.contains(&"src/Worker/Data/Configurations/OrderConfiguration.cs"),
        "expected configuration to become orphan when ef-core disabled: {disabled_orphans:?}"
    );
}

#[test]
fn multi_project_solution_isolates_profiles_honors_overrides_and_fails_fast_on_unknown_names() {
    let repo = init_git_repo(&[
        (
            "Directory.Build.props",
            "<Project><PropertyGroup><RootNamespace>Acme.$(MSBuildProjectName)</RootNamespace></PropertyGroup></Project>\n",
        ),
        (
            "src/Web/Web.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk.Web\">\n",
                "  <ItemGroup>\n",
                "    <PackageReference Include=\"Microsoft.EntityFrameworkCore.Sqlite\" Version=\"8.0.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "src/Web/Program.cs",
            "namespace Acme.Web;\npublic class Program { public static int Main() { return 0; } }\n",
        ),
        (
            "src/Web/Controllers/OrdersController.cs",
            "namespace Acme.Web.Controllers;\npublic class OrdersController { public int Get() { return 1; } }\n",
        ),
        (
            "src/Web/Migrations/20260101_Init.cs",
            "namespace Acme.Web.Migrations;\npublic class Init { public int Up() { return 1; } }\n",
        ),
        (
            "src/Data/Data.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup><OutputType>Library</OutputType></PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <PackageReference Include=\"Microsoft.EntityFrameworkCore\" Version=\"8.0.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "src/Data/AppDbContext.cs",
            "namespace Acme.Data;\npublic class AppDbContext { public int Open() { return 1; } }\n",
        ),
        (
            "src/Domain/Domain.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Library</OutputType></PropertyGroup></Project>\n",
        ),
        (
            "src/Domain/Order.cs",
            "namespace Acme.Domain;\npublic class Order { public int Id() { return 1; } }\n",
        ),
        (
            "src/Domain/Internal/Controllers/LeakyController.cs",
            "namespace Acme.Domain.Internal.Controllers;\npublic class LeakyController { public int Run() { return 1; } }\n",
        ),
        (
            "tests/Web.Tests/Web.Tests.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup><IsTestProject>true</IsTestProject></PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <PackageReference Include=\"Microsoft.AspNetCore.Mvc.Testing\" Version=\"8.0.0\" />\n",
                "    <PackageReference Include=\"Microsoft.EntityFrameworkCore.InMemory\" Version=\"8.0.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "tests/Web.Tests/TestFactory.cs",
            "namespace Acme.Web.Tests;\npublic class TestFactory { public int Build() { return 1; } }\n",
        ),
    ]);

    let initial = run_check_json(repo.path());
    assert_eq!(
        initial["framework_profiles"],
        json!(["aspnet-core", "ef-core"])
    );
    assert_package_profiles(&initial, "src/Web", Some(&["aspnet-core", "ef-core"]));
    assert_package_profiles(&initial, "src/Data", Some(&["ef-core"]));
    assert_package_profiles(&initial, "src/Domain", None);
    assert_package_profiles(&initial, "tests/Web.Tests", None);
    assert!(
        orphan_paths(&initial).contains(&"src/Domain/Internal/Controllers/LeakyController.cs"),
        "sibling project must not inherit aspnet-core conventions: {initial}"
    );

    let overridden = check_json_with_config(
        repo.path(),
        r#"{
  "framework_profiles": { "exclude": ["ef-core"] },
  "packages": {
    "src/Web": { "framework_profiles": false },
    "src/Data": { "framework_profiles": { "only": ["ef-core"] } },
    "src/Domain": { "framework_profiles": ["aspnet-core"] }
  }
}"#,
    );
    assert_eq!(
        overridden["framework_profiles"],
        json!(["aspnet-core", "ef-core"])
    );
    assert_package_profiles(&overridden, "src/Web", None);
    assert_package_profiles(&overridden, "src/Data", Some(&["ef-core"]));
    assert_package_profiles(&overridden, "src/Domain", Some(&["aspnet-core"]));
    assert!(
        !orphan_paths(&overridden).contains(&"src/Domain/Internal/Controllers/LeakyController.cs"),
        "per-package only override must activate aspnet-core conventions on src/Domain: {overridden}"
    );
    assert!(
        orphan_paths(&overridden).contains(&"src/Web/Controllers/OrdersController.cs"),
        "per-package false override must disable aspnet-core conventions on src/Web: {overridden}"
    );

    for (config_body, typo) in [
        (
            r#"{ "framework_profiles": ["aspnet-typo"] }"#,
            "aspnet-typo",
        ),
        (
            r#"{ "packages": { "src/Data": { "framework_profiles": { "exclude": ["ef-typo"] } } } }"#,
            "ef-typo",
        ),
    ] {
        write_repo_file(repo.path(), "codeint.json", config_body);
        let output = run_codeint_output(repo.path(), &["check"]);
        assert_eq!(output.status.code(), Some(2));
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains(typo) && stderr.contains("aspnet-core") && stderr.contains("ef-core"),
            "expected unknown profile error mentioning {typo} and known C# profiles, got:\n{stderr}"
        );
    }
}

#[test]
fn ancestor_directory_build_props_drives_framework_profile_detection_and_test_exclusion() {
    let repo = init_git_repo(&[
        (
            "Directory.Build.props",
            concat!(
                "<Project>\n",
                "  <ItemGroup>\n",
                "    <FrameworkReference Include=\"Microsoft.AspNetCore.App\" />\n",
                "    <PackageReference Include=\"Microsoft.EntityFrameworkCore\" Version=\"8.0.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "tests/Directory.Build.props",
            concat!(
                "<Project>\n",
                "  <ItemGroup>\n",
                "    <PackageReference Include=\"xunit\" Version=\"2.9.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "src/Api/Api.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Exe</OutputType></PropertyGroup></Project>\n",
        ),
        (
            "src/Api/Program.cs",
            "namespace Api;\npublic class Program { public static int Main() { return 0; } }\n",
        ),
        (
            "src/Api/Controllers/StatusController.cs",
            "namespace Api.Controllers;\npublic class StatusController { public int Get() { return 200; } }\n",
        ),
        (
            "src/Api/Data/ApiDbContext.cs",
            "namespace Api.Data;\npublic class ApiDbContext { public int Save() { return 1; } }\n",
        ),
        (
            "tests/Api.Tests/Api.Tests.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"></Project>\n",
        ),
        (
            "tests/Api.Tests/StatusTests.cs",
            "namespace Api.Tests;\npublic class StatusTests { public int Run() { return 1; } }\n",
        ),
    ]);

    let report = run_check_json(repo.path());
    assert_eq!(
        report["framework_profiles"],
        json!(["aspnet-core", "ef-core"])
    );
    assert_package_profiles(&report, "src/Api", Some(&["aspnet-core", "ef-core"]));
    assert_package_profiles(&report, "tests/Api.Tests", None);
    assert!(
        orphan_paths(&report).is_empty(),
        "expected inherited framework conventions to mark controller and DbContext as entries: {report}"
    );
}
