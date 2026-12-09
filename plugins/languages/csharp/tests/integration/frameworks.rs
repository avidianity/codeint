use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use codeint_lang_csharp::CSharp;
use codeint_model::language::{FrameworkProfileResult, Manifest};
use codeint_model::{FrameworkProfileSelection, LanguagePlugin, RepoPath};

struct CSharpProfileCase<'a> {
    root: &'a str,
    files: Vec<RepoPath>,
    manifests: Vec<Manifest>,
}

impl<'a> CSharpProfileCase<'a> {
    fn from_paths(root: &'a str, paths: &[&str], manifests: &[(&str, &str)]) -> Self {
        Self {
            root,
            files: paths
                .iter()
                .map(|path| RepoPath::new(*path).expect("valid repo path"))
                .collect(),
            manifests: manifests
                .iter()
                .map(|&(path, text)| Manifest {
                    path: path.to_owned(),
                    text: text.to_owned(),
                })
                .collect(),
        }
    }

    fn from_lines(root: &'a str, path_lines: &str, manifests: &[(&str, &str)]) -> Self {
        let paths: Vec<&str> = path_lines.lines().filter(|line| !line.is_empty()).collect();
        Self::from_paths(root, &paths, manifests)
    }

    fn resolve(
        self,
        selection: FrameworkProfileSelection,
    ) -> Result<FrameworkProfileResult, String> {
        CSharp
            .resolve_framework_profiles(self.root, &self.files, self.manifests, selection)
            .map_err(|err| err.to_string())
    }

    fn resolve_auto(self) -> FrameworkProfileResult {
        self.resolve(FrameworkProfileSelection::Auto)
            .expect("auto framework profile resolution")
    }
}

fn resolve_with(
    root: &str,
    paths: &[&str],
    manifests: &[(&str, &str)],
    selection: FrameworkProfileSelection,
) -> Result<FrameworkProfileResult, String> {
    CSharpProfileCase::from_paths(root, paths, manifests).resolve(selection)
}

fn resolve_auto(root: &str, paths: &[&str], manifests: &[(&str, &str)]) -> FrameworkProfileResult {
    CSharpProfileCase::from_paths(root, paths, manifests).resolve_auto()
}

fn expected_lines(block: &str) -> Vec<&str> {
    block.lines().filter(|line| !line.is_empty()).collect()
}

#[test]
fn known_framework_profiles_lists_aspnet_core_and_ef_core() {
    assert_eq!(
        CSharp.known_framework_profiles(),
        vec!["aspnet-core", "ef-core"]
    );
}

fn assert_single_profile_case(
    files_block: &str,
    manifest: (&str, &str),
    expected_profile: &str,
    expected_entries: &str,
    expected_generated: &[&str],
) {
    let resolved = CSharpProfileCase::from_lines("", files_block, &[manifest]).resolve_auto();
    assert_eq!(resolved.active_profiles, vec![expected_profile]);
    assert_eq!(resolved.entry_points, expected_lines(expected_entries));
    assert_eq!(resolved.generated_paths, expected_generated);
    assert!(resolved.reference_ranges.is_empty());
    assert_eq!(resolved.reference_range_note, None);
}

#[test]
fn aspnet_core_detects_manifest_signals_and_collects_convention_entry_points() {
    let files = r#"Web.csproj
Program.cs
Startup.cs
Controllers/OrdersController.cs
Areas/Admin/Controllers/Users.cs
Endpoints/Health.cs
Middleware/RequestTiming.cs
Middlewares/RateLimit.cs
Hubs/Chat.cs
Filters/Audit.cs
BackgroundServices/Outbox.cs
HostedServices/Cleanup.cs
Workers/QueueRunner.cs
Features/Orders/CreateOrderEndpoint.cs
Features/Orders/OrderEndpoints.cs
Features/Billing/BillingController.cs
Pipeline/CorrelationMiddleware.cs
Realtime/NotificationsHub.cs
Validation/InputFilter.cs
Jobs/EmailBackgroundService.cs
Jobs/SyncHostedService.cs
Services/OrderService.cs
Domain/Order.cs
Nested/Program.cs
Nested/Startup.cs
Controllers/OrdersControllerTests.cs
Controllers/OrdersControllerTest.cs
Tests/Controllers/FakeController.cs
Controllers/OrdersController.g.cs
Controllers/OrdersController.Designer.cs
bin/Debug/Controllers/BuiltController.cs
obj/Debug/App.g.cs
vendor/ThirdParty/Controllers/ExtController.cs"#;

    let web_sdk_csproj = r#"<Project Sdk="Microsoft.NET.Sdk.Web"><PropertyGroup><TargetFramework>net8.0</TargetFramework></PropertyGroup></Project>"#;
    assert_single_profile_case(
        files,
        ("Web.csproj", web_sdk_csproj),
        "aspnet-core",
        r#"Areas/Admin/Controllers/Users.cs
BackgroundServices/Outbox.cs
Controllers/OrdersController.cs
Endpoints/Health.cs
Features/Billing/BillingController.cs
Features/Orders/CreateOrderEndpoint.cs
Features/Orders/OrderEndpoints.cs
Filters/Audit.cs
HostedServices/Cleanup.cs
Hubs/Chat.cs
Jobs/EmailBackgroundService.cs
Jobs/SyncHostedService.cs
Middleware/RequestTiming.cs
Middlewares/RateLimit.cs
Pipeline/CorrelationMiddleware.cs
Program.cs
Realtime/NotificationsHub.cs
Startup.cs
Validation/InputFilter.cs
Workers/QueueRunner.cs"#,
        &[],
    );

    for (label, manifest_xml) in [
        (
            "versioned web sdk",
            r#"<Project Sdk="microsoft.net.sdk.web/8.0.100;Custom.Sdk" />"#,
        ),
        (
            "nested web sdk",
            r#"<Project><Sdk Name="Microsoft.NET.Sdk.Web" /></Project>"#,
        ),
        (
            "framework reference",
            r#"<Project Sdk="Microsoft.NET.Sdk"><ItemGroup><FrameworkReference Include="Microsoft.AspNetCore.App" /></ItemGroup></Project>"#,
        ),
        (
            "package reference",
            r#"<Project Sdk="Microsoft.NET.Sdk"><ItemGroup><PackageReference Include="microsoft.aspnetcore.authentication.jwtbearer" Version="8.0.0" /></ItemGroup></Project>"#,
        ),
    ] {
        let detected = resolve_auto(
            "",
            &["Web.csproj", "Program.cs"],
            &[("Web.csproj", manifest_xml)],
        );
        assert_eq!(
            detected.active_profiles,
            vec!["aspnet-core"],
            "expected aspnet-core activation for {label}"
        );
    }

    let removed_framework_ref = resolve_auto(
        "",
        &["Web.csproj", "Program.cs"],
        &[(
            "Web.csproj",
            r#"<Project Sdk="Microsoft.NET.Sdk"><ItemGroup><FrameworkReference Include="Microsoft.AspNetCore.App" /><FrameworkReference Remove="Microsoft.AspNetCore.App" /></ItemGroup></Project>"#,
        )],
    );
    assert!(removed_framework_ref.active_profiles.is_empty());
}

#[test]
fn ef_core_detects_package_references_and_separates_editable_migrations_from_generated_files() {
    let files = r#"Data.csproj
Migrations/20260101000000_Init.cs
Migrations/20260101000000_Init.Designer.cs
Migrations/AppDbContextModelSnapshot.cs
Data/Migrations/20260201000000_AddIndexes.cs
Data/Migrations/20260201000000_AddIndexes.Designer.cs
Data/Migrations/ShopDbContextModelSnapshot.cs
Configurations/OrderMap.cs
EntityConfigurations/UserMap.cs
Data/Configurations/InvoiceMap.cs
Persistence/Configurations/TenantMap.cs
AppDbContext.cs
Data/ShopContext.cs
Persistence/BillingContext.cs
Database/LedgerContext.cs
Infrastructure/ReportingContext.cs
Data/OrderConfiguration.cs
Persistence/UserConfiguration.cs
Domain/ProductEntityTypeConfiguration.cs
Design/AppContextFactory.cs
Design/ShopDbContextFactory.cs
Services/OrderService.cs
Services/RequestContext.cs
Services/LoggingConfiguration.cs
Migrations/20260101000000_InitTests.cs
Tests/Data/FakeDbContext.cs
vendor/Ext/Migrations/VendorMigration.cs
vendor/Ext/Migrations/VendorModelSnapshot.cs
vendor/Ext/Migrations/VendorMigration.Designer.cs"#;

    let ef_csproj = r#"<Project Sdk="Microsoft.NET.Sdk"><ItemGroup><PackageReference Include="Microsoft.EntityFrameworkCore.SqlServer" Version="8.0.0" /></ItemGroup></Project>"#;
    assert_single_profile_case(
        files,
        ("Data.csproj", ef_csproj),
        "ef-core",
        r#"AppDbContext.cs
Configurations/OrderMap.cs
Data/Configurations/InvoiceMap.cs
Data/Migrations/20260201000000_AddIndexes.cs
Data/OrderConfiguration.cs
Data/ShopContext.cs
Database/LedgerContext.cs
Design/AppContextFactory.cs
Design/ShopDbContextFactory.cs
Domain/ProductEntityTypeConfiguration.cs
EntityConfigurations/UserMap.cs
Infrastructure/ReportingContext.cs
Migrations/20260101000000_Init.cs
Persistence/BillingContext.cs
Persistence/Configurations/TenantMap.cs
Persistence/UserConfiguration.cs"#,
        &[
            "Data/Migrations/20260201000000_AddIndexes.Designer.cs",
            "Data/Migrations/ShopDbContextModelSnapshot.cs",
            "Migrations/20260101000000_Init.Designer.cs",
            "Migrations/AppDbContextModelSnapshot.cs",
        ],
    );

    let exact_pkg = resolve_auto(
        "",
        &["Data.csproj", "AppDbContext.cs"],
        &[(
            "Data.csproj",
            r#"<Project Sdk="Microsoft.NET.Sdk"><ItemGroup><PackageReference Include="microsoft.entityframeworkcore" Version="8.0.0" /></ItemGroup></Project>"#,
        )],
    );
    assert_eq!(exact_pkg.active_profiles, vec!["ef-core"]);

    for non_ef_pkg in ["Microsoft.EntityFrameworkCoreExtensions", "Dapper"] {
        let negative = resolve_auto(
            "",
            &["Data.csproj", "AppDbContext.cs"],
            &[(
                "Data.csproj",
                &format!(
                    r#"<Project Sdk="Microsoft.NET.Sdk"><ItemGroup><PackageReference Include="{non_ef_pkg}" Version="1.0.0" /></ItemGroup></Project>"#
                ),
            )],
        );
        assert!(
            negative.active_profiles.is_empty(),
            "expected no ef-core activation for {non_ef_pkg}"
        );
    }
}

#[test]
fn combined_profiles_isolation_test_projects_invalid_xml_and_selection_modes() {
    let combined_files = [
        "src/Api/Api.csproj",
        "src/Api/Program.cs",
        "src/Api/Controllers/OrdersController.cs",
        "src/Api/Migrations/20260101_Init.cs",
        "src/Api/Migrations/20260101_Init.Designer.cs",
        "src/Api/Migrations/AppDbContextModelSnapshot.cs",
        "src/Api/Data/AppDbContext.cs",
        "src/Api/Services/DeadService.cs",
    ];
    let combined_csproj = concat!(
        "<Project Sdk=\"Microsoft.NET.Sdk.Web\">\n",
        "  <ItemGroup>\n",
        "    <PackageReference Include=\"Microsoft.EntityFrameworkCore.Sqlite\" Version=\"8.0.0\" />\n",
        "  </ItemGroup>\n",
        "</Project>\n",
    );
    let combined = resolve_auto(
        "src/Api",
        &combined_files,
        &[("src/Api/Api.csproj", combined_csproj)],
    );
    assert_eq!(combined.active_profiles, vec!["aspnet-core", "ef-core"]);
    assert_eq!(
        combined.entry_points,
        vec![
            "src/Api/Controllers/OrdersController.cs",
            "src/Api/Data/AppDbContext.cs",
            "src/Api/Migrations/20260101_Init.cs",
            "src/Api/Program.cs",
        ]
    );
    assert_eq!(
        combined.generated_paths,
        vec![
            "src/Api/Migrations/20260101_Init.Designer.cs",
            "src/Api/Migrations/AppDbContextModelSnapshot.cs",
        ]
    );

    let isolated_sibling = resolve_auto(
        "src/Domain",
        &[
            "src/Domain/Domain.csproj",
            "src/Domain/Controllers/FakeController.cs",
            "src/Domain/Migrations/20260101_Init.cs",
            "src/Domain/Migrations/AppDbContextModelSnapshot.cs",
        ],
        &[
            (
                "src/Api/Directory.Build.props",
                "<Project><ItemGroup><PackageReference Include=\"Microsoft.AspNetCore.OpenApi\" /><PackageReference Include=\"Microsoft.EntityFrameworkCore\" /></ItemGroup></Project>",
            ),
            ("App.csproj", combined_csproj),
            ("src/Api/Api.csproj", combined_csproj),
            (
                "src/Domain/Domain.csproj",
                "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Library</OutputType></PropertyGroup></Project>",
            ),
        ],
    );
    assert!(isolated_sibling.active_profiles.is_empty());
    assert!(isolated_sibling.entry_points.is_empty());
    assert!(isolated_sibling.generated_paths.is_empty());

    let inherited_root_props = resolve_auto(
        "src/Domain",
        &[
            "src/Domain/Domain.csproj",
            "src/Domain/Controllers/OrdersController.cs",
            "src/Domain/Migrations/20260101_Init.cs",
        ],
        &[
            (
                "Directory.Build.props",
                "<Project><ItemGroup><FrameworkReference Include=\"Microsoft.AspNetCore.App\" /><PackageReference Include=\"Microsoft.EntityFrameworkCore\" Version=\"8.0.0\" /></ItemGroup></Project>",
            ),
            (
                "src/Domain/Domain.csproj",
                "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Library</OutputType></PropertyGroup></Project>",
            ),
        ],
    );
    assert_eq!(
        inherited_root_props.active_profiles,
        vec!["aspnet-core", "ef-core"]
    );

    for (label, test_csproj) in [
        (
            "explicit IsTestProject",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk.Web\">\n",
                "  <PropertyGroup><IsTestProject>true</IsTestProject></PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <PackageReference Include=\"Microsoft.AspNetCore.Mvc.Testing\" Version=\"8.0.0\" />\n",
                "    <PackageReference Include=\"Microsoft.EntityFrameworkCore.InMemory\" Version=\"8.0.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "xunit reference",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <ItemGroup>\n",
                "    <PackageReference Include=\"xunit\" Version=\"2.9.0\" />\n",
                "    <PackageReference Include=\"Microsoft.AspNetCore.Mvc.Testing\" Version=\"8.0.0\" />\n",
                "    <PackageReference Include=\"Microsoft.EntityFrameworkCore.InMemory\" Version=\"8.0.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
    ] {
        let test_pkg = resolve_auto(
            "tests/Api.Tests",
            &[
                "tests/Api.Tests/Api.Tests.csproj",
                "tests/Api.Tests/Controllers/OrderTestHelper.cs",
            ],
            &[("tests/Api.Tests/Api.Tests.csproj", test_csproj)],
        );
        assert!(
            test_pkg.active_profiles.is_empty(),
            "test project ({label}) must not auto-activate app profiles"
        );
    }

    let vendored = resolve_auto(
        "",
        &[
            "vendor/External/Web.csproj",
            "Controllers/HomeController.cs",
        ],
        &[("vendor/External/Web.csproj", combined_csproj)],
    );
    assert!(vendored.active_profiles.is_empty());

    let invalid = resolve_auto(
        "",
        &["Broken.csproj", "Controllers/HomeController.cs"],
        &[("Broken.csproj", "<Project><PropertyGroup>")],
    );
    assert!(invalid.active_profiles.is_empty());

    let disabled = resolve_with(
        "src/Api",
        &combined_files,
        &[("src/Api/Api.csproj", combined_csproj)],
        FrameworkProfileSelection::Disabled,
    )
    .expect("disabled selection");
    assert!(disabled.active_profiles.is_empty());
    assert!(disabled.entry_points.is_empty());
    assert!(disabled.generated_paths.is_empty());

    let excluded = resolve_with(
        "src/Api",
        &combined_files,
        &[("src/Api/Api.csproj", combined_csproj)],
        FrameworkProfileSelection::Exclude(vec!["ef-core".to_owned()]),
    )
    .expect("exclude ef-core");
    assert_eq!(excluded.active_profiles, vec!["aspnet-core"]);
    assert!(excluded.generated_paths.is_empty());
    assert!(
        !excluded
            .entry_points
            .iter()
            .any(|path| path.contains("Migrations"))
    );

    let forced_only = resolve_with(
        "",
        &[
            "Controllers/OrdersController.cs",
            "Migrations/20260101_Init.cs",
            "Migrations/AppDbContextModelSnapshot.cs",
        ],
        &[],
        FrameworkProfileSelection::Only(vec!["ef-core".to_owned()]),
    )
    .expect("forced ef-core");
    assert_eq!(forced_only.active_profiles, vec!["ef-core"]);
    assert_eq!(
        forced_only.entry_points,
        vec!["Migrations/20260101_Init.cs"]
    );
    assert_eq!(
        forced_only.generated_paths,
        vec!["Migrations/AppDbContextModelSnapshot.cs"]
    );

    let unknown = resolve_with(
        "src/Api",
        &combined_files,
        &[("src/Api/Api.csproj", combined_csproj)],
        FrameworkProfileSelection::Only(vec!["aspnet-typo".to_owned()]),
    );
    assert!(unknown.is_err());
}

#[test]
fn sibling_framework_modules_do_not_import_each_other() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/frameworks");
    let mut stems = BTreeSet::new();
    for entry in fs::read_dir(&root).expect("read src/frameworks") {
        let path = entry.expect("dir entry").path();
        if path.extension().is_some_and(|ext| ext == "rs") {
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .expect("utf8 stem");
            if stem != "mod" {
                stems.insert(stem.to_owned());
            }
        }
    }
    assert_eq!(
        stems,
        BTreeSet::from(["aspnet_core".to_owned(), "ef_core".to_owned()])
    );
    for module in &stems {
        let source =
            fs::read_to_string(root.join(format!("{module}.rs"))).expect("read module source");
        for sibling in stems.iter().filter(|other| *other != module) {
            for pattern in [
                format!("super::{sibling}"),
                format!("frameworks::{sibling}"),
            ] {
                assert!(
                    !source.contains(&pattern),
                    "C# framework module {module} must not reference {pattern}"
                );
            }
        }
    }
}
