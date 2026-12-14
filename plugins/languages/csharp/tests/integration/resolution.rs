use std::collections::BTreeSet;

use codeint_lang_csharp::{CSharp, project_ownership, resolve_imports_with_test_files};
use codeint_model::language::{
    DeclaredDep, DepKind, DependencyManifestOwner, ImportRequest, Resolution,
};
use codeint_model::{LanguagePlugin, Manifest, RepoPath, TokenKind};

fn repo_paths(paths: &[&str]) -> Vec<RepoPath> {
    paths
        .iter()
        .map(|path| RepoPath::new(*path).expect("valid repo path"))
        .collect()
}

fn manifest(path: &str, text: &str) -> Manifest {
    Manifest {
        path: path.to_owned(),
        text: text.to_owned(),
    }
}

fn lower_cs(path: &str, source: &str) -> codeint_model::FileModel {
    CSharp
        .lower(&RepoPath::new(path).expect("valid repo path"), source, None)
        .unwrap_or_else(|error| panic!("expected {path} to lower cleanly: {error}"))
}

#[test]
fn manifest_paths_selects_msbuild_and_solution_files_skipping_ignored_folders() {
    let paths = repo_paths(&[
        "Acme.sln",
        "Acme.slnx",
        "Directory.Build.props",
        "directory.packages.props",
        "src/App/App.csproj",
        "src/Core/Core.CSPROJ",
        "src/App/bin/Debug/App.csproj",
        "src/App/obj/Release/Generated.csproj",
        "vendor/Lib/Lib.csproj",
        "third_party/Ext/Ext.csproj",
        "node_modules/pkg/Tool.csproj",
        ".git/hooks/Fake.csproj",
        "src/App/Program.cs",
        "README.md",
    ]);

    let selected = CSharp.manifest_paths(&paths).expect("manifest paths");
    assert_eq!(
        selected,
        vec![
            "Acme.sln",
            "Acme.slnx",
            "Directory.Build.props",
            "directory.packages.props",
            "src/App/App.csproj",
            "src/Core/Core.CSPROJ",
        ]
    );
}

#[test]
fn analyze_manifests_discovers_packages_inherits_props_cpm_classifies_deps_and_skips_invalid() {
    let manifests = vec![
        manifest(
            "Acme.sln",
            concat!(
                "\u{feff}Microsoft Visual Studio Solution File, Format Version 12.00\n",
                "Project(\"{FAE04EC0-301F-11D3-BF4B-00C04F79EFBC}\") = \"App\", \"src\\App\\App.csproj\", \"{11111111-1111-1111-1111-111111111111}\"\n",
                "EndProject\n",
                "Project(\"{FAE04EC0-301F-11D3-BF4B-00C04F79EFBC}\") = \"Core\", \"src\\Core\\Core.csproj\", \"{22222222-2222-2222-2222-222222222222}\"\n",
                "EndProject\n",
                "Global\n",
                "EndGlobal\n",
            ),
        ),
        manifest(
            "Acme.slnx",
            concat!(
                "<Solution>\n",
                "  <Folder Name=\"/src/\">\n",
                "    <Project Path=\"src/App/App.csproj\" />\n",
                "    <Project Path=\"src/Core/Core.csproj\" />\n",
                "  </Folder>\n",
                "</Solution>\n",
            ),
        ),
        manifest(
            "Directory.Build.props",
            concat!(
                "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n",
                "<!-- shared build properties -->\n",
                "<Project>\n",
                "  <PropertyGroup>\n",
                "    <RootNamespace>Acme.$(MSBuildProjectName)</RootNamespace>\n",
                "    <ImplicitUsings>enable</ImplicitUsings>\n",
                "  </PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <PackageReference Include=\"StyleCop.Analyzers\" PrivateAssets=\"all\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        manifest(
            "Directory.Packages.props",
            concat!(
                "<Project>\n",
                "  <PropertyGroup>\n",
                "    <ManagePackageVersionsCentrally>true</ManagePackageVersionsCentrally>\n",
                "  </PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <PackageVersion Include=\"Newtonsoft.Json\" Version=\"13.0.3\" />\n",
                "    <PackageVersion Include=\"Dapper\" Version=\"2.1.35\" />\n",
                "    <PackageVersion Include=\"UnusedCentralOnly\" Version=\"1.0.0\" />\n",
                "    <PackageVersion Include=\"xunit\" Version=\"2.9.0\" />\n",
                "    <PackageVersion Include=\"StyleCop.Analyzers\" Version=\"1.2.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        manifest(
            "src/App/App.csproj",
            concat!(
                "\u{feff}<Project Sdk=\"Microsoft.NET.Sdk.Web\">\n",
                "  <ItemGroup>\n",
                "    <ProjectReference Include=\"..\\Core\\Core.csproj\" />\n",
                "    <PackageReference Include=\"Newtonsoft.Json\" />\n",
                "    <PackageReference Include=\"Microsoft.Extensions.Logging\" Version=\"8.0.0\" />\n",
                "    <PackageReference Include=\"Roslynator.Analyzers\" Version=\"4.12.0\">\n",
                "      <PrivateAssets>all</PrivateAssets>\n",
                "      <IncludeAssets>runtime; build; native; contentfiles; analyzers</IncludeAssets>\n",
                "    </PackageReference>\n",
                "    <PackageReference Include=\"CustomBuildTool\" Version=\"1.0.0\" ExcludeAssets=\"compile\" />\n",
                "    <PackageReference Include=\"CustomAnalyzerTool\" Version=\"1.0.0\" IncludeAssets=\"analyzers;build\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        manifest(
            "src/Core/Core.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup>\n",
                "    <OutputType>Library</OutputType>\n",
                "  </PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <PackageReference Include=\"Dapper\" />\n",
                "    <PackageReference Include=\"SonarAnalyzer.CSharp\" Version=\"9.0.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        manifest(
            "tests/Core.Tests/Core.Tests.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup>\n",
                "    <IsTestProject>true</IsTestProject>\n",
                "  </PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <ProjectReference Include=\"../../src/Core/Core.csproj\" />\n",
                "    <PackageReference Include=\"Microsoft.NET.Test.Sdk\" Version=\"17.10.0\" />\n",
                "    <PackageReference Include=\"xunit\" />\n",
                "    <PackageReference Include=\"xunit.runner.visualstudio\" Version=\"2.8.0\" />\n",
                "    <PackageReference Include=\"coverlet.collector\" Version=\"6.0.2\" />\n",
                "    <PackageReference Include=\"FluentAssertions\" Version=\"6.12.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        manifest(
            "src/Broken/Broken.csproj",
            "<Project><PropertyGroup></Project>",
        ),
        manifest(
            "Broken.slnx",
            "<Solution><Project Path=\"src/App/App.csproj\" /></Wrong>",
        ),
        manifest(
            "Broken.sln",
            "Microsoft Visual Studio Solution File, Format Version 12.00\nProject(\"{BAD}\") = \"MissingClose\n",
        ),
        manifest("sub/Directory.Build.props", "<Project><Unclosed>"),
    ];

    let analysis = CSharp
        .analyze_manifests(manifests)
        .expect("analyze manifests");

    assert_eq!(
        analysis.workspace_packages,
        vec!["src/App", "src/Core", "tests/Core.Tests"]
    );

    let mut invalid_paths: Vec<&str> = analysis
        .invalid_manifests
        .iter()
        .map(|err| err.path.as_str())
        .collect();
    invalid_paths.sort_unstable();
    assert_eq!(
        invalid_paths,
        vec![
            "Broken.sln",
            "Broken.slnx",
            "src/Broken/Broken.csproj",
            "sub/Directory.Build.props",
        ]
    );

    assert_eq!(
        analysis.dependency_manifests,
        vec![
            DependencyManifestOwner {
                package_root: "src/App".to_owned(),
                path: "src/App/App.csproj".to_owned(),
            },
            DependencyManifestOwner {
                package_root: "src/Core".to_owned(),
                path: "src/Core/Core.csproj".to_owned(),
            },
            DependencyManifestOwner {
                package_root: "tests/Core.Tests".to_owned(),
                path: "tests/Core.Tests/Core.Tests.csproj".to_owned(),
            },
        ]
    );

    assert!(
        !analysis
            .declared_dependencies
            .iter()
            .any(|dep| dep.name == "UnusedCentralOnly"),
        "Directory.Packages.props PackageVersion alone must not declare unused deps: {:?}",
        analysis.declared_dependencies
    );

    let dep_kind = |root: &str, name: &str| -> Option<DepKind> {
        analysis
            .declared_dependencies
            .iter()
            .find(|dep| dep.package_root == root && dep.name == name)
            .map(|dep| dep.kind)
    };

    assert_eq!(
        dep_kind("src/App", "Newtonsoft.Json"),
        Some(DepKind::Runtime)
    );
    assert_eq!(
        dep_kind("src/App", "Microsoft.Extensions.Logging"),
        Some(DepKind::Runtime)
    );
    assert_eq!(
        dep_kind("src/App", "StyleCop.Analyzers"),
        Some(DepKind::Optional)
    );
    assert_eq!(
        dep_kind("src/App", "Roslynator.Analyzers"),
        Some(DepKind::Optional)
    );
    assert_eq!(
        dep_kind("src/App", "CustomBuildTool"),
        Some(DepKind::Optional)
    );
    assert_eq!(
        dep_kind("src/App", "CustomAnalyzerTool"),
        Some(DepKind::Optional)
    );

    assert_eq!(dep_kind("src/Core", "Dapper"), Some(DepKind::Runtime));
    assert_eq!(
        dep_kind("src/Core", "SonarAnalyzer.CSharp"),
        Some(DepKind::Optional)
    );

    assert_eq!(
        dep_kind("tests/Core.Tests", "Microsoft.NET.Test.Sdk"),
        Some(DepKind::Optional)
    );
    assert_eq!(
        dep_kind("tests/Core.Tests", "xunit.runner.visualstudio"),
        Some(DepKind::Optional)
    );
    assert_eq!(
        dep_kind("tests/Core.Tests", "coverlet.collector"),
        Some(DepKind::Optional)
    );
    assert_eq!(dep_kind("tests/Core.Tests", "xunit"), Some(DepKind::Dev));
    assert_eq!(
        dep_kind("tests/Core.Tests", "FluentAssertions"),
        Some(DepKind::Dev)
    );
}

#[test]
fn analyze_manifests_omits_repo_root_from_workspace_packages_but_tracks_root_dependencies() {
    let manifests = vec![manifest(
        "SingleApp.csproj",
        concat!(
            "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
            "  <ItemGroup>\n",
            "    <PackageReference Include=\"Serilog\" Version=\"4.0.0\" />\n",
            "  </ItemGroup>\n",
            "</Project>\n",
        ),
    )];

    let analysis = CSharp
        .analyze_manifests(manifests)
        .expect("analyze root csproj");
    assert!(analysis.workspace_packages.is_empty());
    assert_eq!(
        analysis.dependency_manifests,
        vec![DependencyManifestOwner {
            package_root: String::new(),
            path: "SingleApp.csproj".to_owned(),
        }]
    );
    assert_eq!(
        analysis.declared_dependencies,
        vec![DeclaredDep {
            package_root: String::new(),
            name: "Serilog".to_owned(),
            kind: DepKind::Runtime,
        }]
    );
}

fn assert_runtime_imports(path: &str, source: &str, expected: &[&str]) -> codeint_model::FileModel {
    let model = lower_cs(path, source);
    let specifiers: Vec<&str> = model.runtime_import_specifiers().collect();
    assert_eq!(specifiers, expected);
    model
}

#[test]
fn using_scanner_extracts_all_directive_forms_and_skips_disposal_statements() {
    let source = r#"global using System;
global using static Acme.Core.MathTools;
global using CoreAlias = global::Acme.Core.Models;
using Newtonsoft.Json.Linq;
using static global::Acme.App.Helpers.Formatters;
using Dict = System.Collections.Generic.Dictionary<string, int>;
using TuplePair = (int Left, int Right);

using var topStream = OpenStream();
using StreamReader topReader = new StreamReader("a.txt");
await using var asyncStream = OpenAsync();
await using MemoryStream asyncMem = new MemoryStream();
using (var scoped = OpenScope())
{
    var x = 1;
}
"#;

    let model = assert_runtime_imports(
        "src/App/Program.cs",
        source,
        &[
            "Acme.App.Helpers.Formatters",
            "Acme.Core.MathTools",
            "Acme.Core.Models",
            "Newtonsoft.Json.Linq",
            "System",
            "System.Collections.Generic.Dictionary",
        ],
    );

    assert!(
        model
            .tokens
            .iter()
            .filter(|tok| tok.line <= 7)
            .all(|tok| tok.kind == TokenKind::ImportOrExport),
        "all using directive tokens must be marked ImportOrExport"
    );
    assert!(
        model
            .tokens
            .iter()
            .filter(|tok| tok.line >= 9)
            .all(|tok| tok.kind != TokenKind::ImportOrExport),
        "using disposal statements must never be marked ImportOrExport"
    );
}

#[test]
fn resolve_imports_enforces_priority_order_project_references_case_insensitive_and_test_isolation()
{
    let paths = repo_paths(&[
        "Directory.Build.props",
        "Directory.Packages.props",
        "src/Web/Web.csproj",
        "src/Web/Program.cs",
        "src/Web/Controllers/OrdersController.cs",
        "src/Web/Services/BillingService.cs",
        "src/Web/Services/BillingFormatter.cs",
        "src/Web/Services/BillingServiceTests.cs",
        "src/Core/Core.csproj",
        "src/Core/Orders/Order.cs",
        "src/Core/Orders/OrderValidator.cs",
        "src/Core/Orders/Order.g.cs",
        "src/Core/MathHelper.cs",
        "src/Shared/Shared.csproj",
        "src/Shared/Clock/UtcClock.cs",
        "src/Unreferenced/Unreferenced.csproj",
        "src/Unreferenced/Hidden/Secret.cs",
        "tests/Web.Tests/Web.Tests.csproj",
        "tests/Web.Tests/Fixtures/OrderBuilder.cs",
        "tests/Web.Tests/OrdersTests.cs",
    ]);

    let manifests = vec![
        manifest(
            "Directory.Build.props",
            "<Project><PropertyGroup><RootNamespace>Acme.$(MSBuildProjectName)</RootNamespace></PropertyGroup></Project>",
        ),
        manifest(
            "Directory.Packages.props",
            concat!(
                "<Project><ItemGroup>",
                "<PackageVersion Include=\"Newtonsoft.Json\" Version=\"13.0.3\" />",
                "<PackageVersion Include=\"Vendor.HttpClient\" Version=\"2.0.0\" />",
                "</ItemGroup></Project>",
            ),
        ),
        manifest(
            "src/Web/Web.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk.Web\">\n",
                "  <ItemGroup>\n",
                "    <ProjectReference Include=\"..\\Core\\Core.csproj\" />\n",
                "    <PackageReference Include=\"Newtonsoft.Json\" />\n",
                "    <PackageReference Include=\"Microsoft.AspNetCore.Authentication.JwtBearer\" Version=\"8.0.0\" />\n",
                "    <PackageReference Include=\"Microsoft.Extensions.Logging\" Version=\"8.0.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        manifest(
            "src/Core/Core.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <ItemGroup>\n",
                "    <ProjectReference Include=\"../Shared/Shared.csproj\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        manifest(
            "src/Shared/Shared.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"></Project>",
        ),
        manifest(
            "src/Unreferenced/Unreferenced.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"></Project>",
        ),
        manifest(
            "tests/Web.Tests/Web.Tests.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup><IsTestProject>true</IsTestProject></PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <ProjectReference Include=\"..\\..\\src\\Web\\Web.csproj\" />\n",
                "    <PackageReference Include=\"xunit\" Version=\"2.9.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
    ];

    let requests = vec![
        ImportRequest::new("src/Web/Program.cs", "Acme.Web.Services"),
        ImportRequest::new("src/Web/Program.cs", "acme.core.orders"),
        ImportRequest::new("src/Web/Program.cs", "Acme.Shared.Clock"),
        ImportRequest::new("src/Web/Program.cs", "Acme.Core.MathHelper"),
        ImportRequest::new("src/Web/Program.cs", "Acme.Core.MissingFolder"),
        ImportRequest::new("src/Web/Program.cs", "Newtonsoft.Json.Linq"),
        ImportRequest::new(
            "src/Web/Program.cs",
            "Microsoft.AspNetCore.Authentication.JwtBearer",
        ),
        ImportRequest::new(
            "src/Web/Program.cs",
            "Microsoft.Extensions.Logging.Abstractions",
        ),
        ImportRequest::new("src/Web/Program.cs", "Microsoft.AspNetCore.Builder"),
        ImportRequest::new("src/Web/Program.cs", "Microsoft.Extensions.Configuration"),
        ImportRequest::new("src/Web/Program.cs", "System.Text.Json"),
        ImportRequest::new("src/Web/Program.cs", "Dapper"),
        ImportRequest::new("src/Web/Program.cs", "Vendor.HttpClient.Retries"),
        ImportRequest::new("src/Web/Program.cs", "Polly.Retry"),
        ImportRequest::new(
            "src/Web/Controllers/OrdersController.cs",
            "Acme.Web.Controllers",
        ),
        ImportRequest::new("tests/Web.Tests/OrdersTests.cs", "Xunit"),
        ImportRequest::new("tests/Web.Tests/OrdersTests.cs", "Acme.Web.Services"),
        ImportRequest::new("tests/Web.Tests/OrdersTests.cs", "Acme.Web.Tests.Fixtures"),
    ];

    let resolved = CSharp
        .resolve_imports(&paths, manifests, requests, &[])
        .expect("resolve imports");

    assert_eq!(
        resolved[0],
        Resolution::Resolved(vec![
            "src/Web/Services/BillingFormatter.cs".to_owned(),
            "src/Web/Services/BillingService.cs".to_owned(),
        ])
    );
    assert_eq!(
        resolved[1],
        Resolution::Resolved(vec![
            "src/Core/Orders/Order.cs".to_owned(),
            "src/Core/Orders/OrderValidator.cs".to_owned(),
        ])
    );
    assert_eq!(
        resolved[2],
        Resolution::Resolved(vec!["src/Shared/Clock/UtcClock.cs".to_owned()])
    );
    assert_eq!(
        resolved[3],
        Resolution::Resolved(vec!["src/Core/MathHelper.cs".to_owned()])
    );
    assert!(
        matches!(resolved[4], Resolution::Unresolved(_)),
        "expected unmatched local prefix to be Unresolved, got {:?}",
        resolved[4]
    );
    assert_eq!(
        resolved[5],
        Resolution::External("Newtonsoft.Json".to_owned())
    );
    assert_eq!(
        resolved[6],
        Resolution::External("Microsoft.AspNetCore.Authentication.JwtBearer".to_owned())
    );
    assert_eq!(
        resolved[7],
        Resolution::External("Microsoft.Extensions.Logging".to_owned())
    );
    assert_eq!(resolved[8], Resolution::Builtin);
    assert_eq!(resolved[9], Resolution::Builtin);
    assert_eq!(resolved[10], Resolution::Builtin);
    assert_eq!(resolved[11], Resolution::External("Dapper".to_owned()));
    assert_eq!(
        resolved[12],
        Resolution::External("Vendor.HttpClient".to_owned())
    );
    assert_eq!(resolved[13], Resolution::External("Polly".to_owned()));
    assert_eq!(resolved[14], Resolution::Builtin);
    assert_eq!(resolved[15], Resolution::External("xunit".to_owned()));
    assert_eq!(
        resolved[16],
        Resolution::Resolved(vec![
            "src/Web/Services/BillingFormatter.cs".to_owned(),
            "src/Web/Services/BillingService.cs".to_owned(),
        ])
    );
    assert_eq!(
        resolved[17],
        Resolution::Resolved(vec!["tests/Web.Tests/Fixtures/OrderBuilder.cs".to_owned()])
    );
}

#[test]
fn entry_points_covers_executables_web_startup_object_and_library_public_folders_excluding_tests() {
    let paths = repo_paths(&[
        "src/Cli/Cli.csproj",
        "src/Cli/Program.cs",
        "src/Cli/Boot/CustomEntry.cs",
        "src/Cli/Commands/RunCommand.cs",
        "src/Web/Web.csproj",
        "src/Web/Program.cs",
        "src/Web/Startup.cs",
        "src/Web/Endpoints/Health.cs",
        "src/Lib/Lib.csproj",
        "src/Lib/PublicApi.cs",
        "src/Lib/Models/Order.cs",
        "src/Lib/Internal/SecretEngine.cs",
        "src/Lib/Internal/Deep/Hidden.cs",
        "src/Lib/Generated.g.cs",
        "tests/Lib.Tests/Lib.Tests.csproj",
        "tests/Lib.Tests/Program.cs",
        "tests/Lib.Tests/Helper.cs",
        "tests/Lib.Tests/OrderTests.cs",
    ]);

    let manifests = vec![
        manifest(
            "src/Cli/Cli.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup>\n",
                "    <OutputType>Exe</OutputType>\n",
                "    <RootNamespace>Acme.Cli</RootNamespace>\n",
                "    <StartupObject>Acme.Cli.Boot.CustomEntry</StartupObject>\n",
                "  </PropertyGroup>\n",
                "</Project>\n",
            ),
        ),
        manifest(
            "src/Web/Web.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk.Web\"></Project>",
        ),
        manifest(
            "src/Lib/Lib.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Library</OutputType></PropertyGroup></Project>",
        ),
        manifest(
            "tests/Lib.Tests/Lib.Tests.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><ItemGroup><PackageReference Include=\"xunit\" Version=\"2.9.0\" /></ItemGroup></Project>",
        ),
    ];

    let entries = CSharp
        .entry_points(&paths, manifests)
        .expect("entry points");
    let entry_strs: Vec<&str> = entries.iter().map(RepoPath::as_str).collect();
    assert_eq!(
        entry_strs,
        vec![
            "src/Cli/Boot/CustomEntry.cs",
            "src/Cli/Program.cs",
            "src/Lib/Models/Order.cs",
            "src/Lib/PublicApi.cs",
            "src/Web/Program.cs",
            "src/Web/Startup.cs",
        ]
    );
}

fn resolve_pairs(
    paths: &[RepoPath],
    manifests: Vec<Manifest>,
    pairs: &[(&str, &str)],
) -> Vec<Resolution> {
    let requests: Vec<ImportRequest> = pairs
        .iter()
        .map(|&(importer, specifier)| ImportRequest::new(importer, specifier))
        .collect();
    CSharp
        .resolve_imports(paths, manifests, requests, &[])
        .expect("resolve csharp imports")
}

fn resolve_pairs_with_test_files(
    paths: &[RepoPath],
    manifests: &[Manifest],
    pairs: &[(&str, &str)],
    test_files: &[&str],
) -> Vec<Resolution> {
    let requests: Vec<ImportRequest> = pairs
        .iter()
        .map(|&(importer, specifier)| ImportRequest::new(importer, specifier))
        .collect();
    let known: BTreeSet<String> = test_files.iter().map(|path| (*path).to_owned()).collect();
    resolve_imports_with_test_files(paths, manifests, &requests, &[], Some(&known))
}

#[test]
fn xml_entities_doctype_nested_sdk_props_override_and_worker_sdk_work_cleanly() {
    let paths = repo_paths(&[
        "Directory.Build.props",
        "src/Worker/Directory.Build.props",
        "src/Worker/Worker.csproj",
        "src/Worker/Program.cs",
        "src/Worker/Jobs/PollJob.cs",
        "src/Shared/Shared.csproj",
        "src/Shared/Helpers/Clock.cs",
        "src/Shared/TestOnly/OnlyTests.cs",
        "src/TestHelperLib/TestHelperLib.csproj",
        "src/TestHelperLib/Builders/FakeBuilder.cs",
    ]);

    let manifests = vec![
        manifest(
            "Directory.Build.props",
            concat!(
                "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n",
                "<!DOCTYPE Project>\n",
                "<Project>\n",
                "  <PropertyGroup>\n",
                "    <RootNamespace>Acme</RootNamespace>\n",
                "    <Description>A &amp; B &lt;tag&gt; &quot;q&quot; &apos;s&apos;</Description>\n",
                "  </PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <PackageReference Include=\"SharedTool\" Version=\"1.0.0\" />\n",
                "    <PackageReference Include=\"RemovedTool\" Version=\"1.0.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        manifest(
            "src/Worker/Directory.Build.props",
            concat!(
                "<Project>\n",
                "  <ItemGroup>\n",
                "    <PackageReference Update=\"SharedTool\" PrivateAssets=\"all\" />\n",
                "    <PackageReference Remove=\"RemovedTool\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        manifest(
            "src/Worker/Worker.csproj",
            concat!(
                "<Project>\n",
                "  <Sdk Name=\"Microsoft.NET.Sdk.Worker\" />\n",
                "  <PropertyGroup><RootNamespace><![CDATA[Acme.Worker]]></RootNamespace></PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <ProjectReference Include=\"../Shared/Shared.csproj\" />\n",
                "    <PackageReference Include=\"Microsoft.Extensions.Logging\" Version=\"8.0.0\" />\n",
                "    <PackageReference Include=\"Acme.Worker.PluginSdk\" Version=\"1.0.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        manifest(
            "src/Shared/Shared.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Library</OutputType></PropertyGroup></Project>",
        ),
        manifest(
            "src/TestHelperLib/TestHelperLib.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup>\n",
                "    <OutputType>Library</OutputType>\n",
                "    <IsTestProject>false</IsTestProject>\n",
                "  </PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <PackageReference Include=\"FluentAssertions\" Version=\"6.12.0\" />\n",
                "    <PackageReference Include=\"xunit\" Version=\"2.9.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
    ];

    let analyzed = CSharp
        .analyze_manifests(manifests.clone())
        .expect("analyze manifests");
    assert!(analyzed.invalid_manifests.is_empty());

    let worker_deps: Vec<(&str, DepKind)> = analyzed
        .declared_dependencies
        .iter()
        .filter(|dep| dep.package_root == "src/Worker")
        .map(|dep| (dep.name.as_str(), dep.kind))
        .collect();
    assert!(
        worker_deps.contains(&("SharedTool", DepKind::Optional)),
        "expected Update PrivateAssets=all to mark SharedTool optional: {worker_deps:?}"
    );
    assert!(
        !worker_deps.iter().any(|(name, _)| *name == "RemovedTool"),
        "expected Remove to drop RemovedTool: {worker_deps:?}"
    );
    assert!(
        analyzed
            .declared_dependencies
            .iter()
            .any(|dep| dep.package_root == "src/TestHelperLib"
                && dep.name == "FluentAssertions"
                && dep.kind == DepKind::Runtime),
        "explicit IsTestProject=false must keep non-test-framework dependencies Runtime: {:?}",
        analyzed.declared_dependencies
    );
    assert!(
        analyzed
            .declared_dependencies
            .iter()
            .any(|dep| dep.package_root == "src/TestHelperLib"
                && dep.name == "xunit"
                && dep.kind == DepKind::Dev),
        "test framework package in IsTestProject=false project must stay Dev: {:?}",
        analyzed.declared_dependencies
    );

    let resolved = resolve_pairs(
        &paths,
        manifests.clone(),
        &[
            ("src/Worker/Program.cs", "Microsoft.Extensions.Hosting"),
            ("src/Worker/Program.cs", "Microsoft.Extensions.Logging"),
            ("src/Worker/Program.cs", "Microsoft.AspNetCore.Builder"),
            ("src/Worker/Program.cs", "Acme.Worker.PluginSdk"),
            ("src/Worker/Program.cs", "Acme.Helpers"),
            ("src/Worker/Program.cs", "Acme.Helpers.Clock"),
            ("src/Worker/Program.cs", "Acme.TestOnly"),
        ],
    );
    assert_eq!(resolved[0], Resolution::Builtin);
    assert_eq!(
        resolved[1],
        Resolution::External("Microsoft.Extensions.Logging".to_owned())
    );
    assert_eq!(
        resolved[2],
        Resolution::External("Microsoft.AspNetCore".to_owned())
    );
    assert_eq!(
        resolved[3],
        Resolution::External("Acme.Worker.PluginSdk".to_owned())
    );
    assert_eq!(
        resolved[4],
        Resolution::Resolved(vec!["src/Shared/Helpers/Clock.cs".to_owned()])
    );
    assert_eq!(
        resolved[5],
        Resolution::Resolved(vec!["src/Shared/Helpers/Clock.cs".to_owned()])
    );
    assert!(
        matches!(resolved[6], Resolution::Unresolved(_)),
        "Production importer must not resolve test-only folder: {:?}",
        resolved[6]
    );

    let entries = CSharp
        .entry_points(&paths, manifests)
        .expect("entry points");
    let entry_strs: Vec<&str> = entries.iter().map(RepoPath::as_str).collect();
    assert_eq!(
        entry_strs,
        vec![
            "src/Shared/Helpers/Clock.cs",
            "src/TestHelperLib/Builders/FakeBuilder.cs",
            "src/Worker/Program.cs",
        ]
    );
}

#[test]
fn using_scanner_handles_nested_generic_aliases_verbatim_identifiers_and_block_namespaces() {
    let source = r#"namespace Acme.App
{
    using System;
    using Acme.@internal.Tools;
    using Nested = System.Collections.Generic.List<System.Collections.Generic.Dictionary<string, int>>;
    using NullableArr = Acme.Core.Models.Item[]?;
    using PrimAlias = int[];
    public class Runner
    {
        public void Run()
        {
            using var inner = Create();
            using StreamReader reader = CreateReader();
        }
    }
}
"#;

    assert_runtime_imports(
        "src/App/Runner.cs",
        source,
        &[
            "Acme.Core.Models.Item",
            "Acme.internal.Tools",
            "System",
            "System.Collections.Generic.List",
        ],
    );
}

#[test]
fn resolve_imports_matches_direct_sub_packages_without_hiding_bare_vendors_or_deeper_transitives() {
    let paths = repo_paths(&["src/App/App.csproj", "src/App/Program.cs"]);
    let manifests = vec![manifest(
        "src/App/App.csproj",
        r#"<Project Sdk="Microsoft.NET.Sdk">
  <ItemGroup>
    <PackageReference Include="Microsoft.Extensions.Logging.Abstractions" Version="8.0.0" />
    <PackageReference Include="Microsoft.CodeAnalysis.CSharp" Version="5.12.0" />
    <PackageReference Include="Microsoft.CodeAnalysis.Common" Version="5.12.0" />
    <PackageReference Include="Polly.Core" Version="8.0.0" />
    <PackageReference Include="Serilog.Sinks.Console" Version="6.0.0" />
  </ItemGroup>
</Project>"#,
    )];

    let resolved = resolve_pairs(
        &paths,
        manifests,
        &[
            ("src/App/Program.cs", "Microsoft.Extensions.Logging"),
            ("src/App/Program.cs", "Microsoft.CodeAnalysis"),
            ("src/App/Program.cs", "Microsoft"),
            ("src/App/Program.cs", "Serilog"),
            ("src/App/Program.cs", "Polly"),
        ],
    );

    assert_eq!(
        resolved,
        vec![
            Resolution::External("Microsoft.Extensions.Logging.Abstractions".to_owned()),
            Resolution::External("Microsoft.CodeAnalysis.CSharp".to_owned()),
            Resolution::External("Microsoft".to_owned()),
            Resolution::External("Serilog".to_owned()),
            Resolution::External("Polly.Core".to_owned()),
        ]
    );
}

#[test]
fn direct_sub_package_fallback_runs_after_builtins_prefers_non_optional_and_never_overrides_local_roots()
 {
    let paths = repo_paths(&[
        "src/App/App.csproj",
        "src/App/Sub/Program.cs",
        "src/Web/Web.csproj",
        "src/Web/Program.cs",
    ]);
    let manifests = vec![
        manifest(
            "src/App/App.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup><RootNamespace>Acme</RootNamespace></PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <PackageReference Include=\"System.Text.Json\" Version=\"8.0.0\" />\n",
                "    <PackageReference Include=\"System.IO.Pipelines\" Version=\"8.0.0\" />\n",
                "    <PackageReference Include=\"System.Threading.Channels\" Version=\"8.0.0\" />\n",
                "    <PackageReference Include=\"Microsoft.Extensions.Logging.Abstractions\" Version=\"8.0.0\" />\n",
                "    <PackageReference Include=\"Microsoft.Extensions.Logging.Gen\" Version=\"8.0.0\" PrivateAssets=\"all\" />\n",
                "    <PackageReference Include=\"Microsoft.CodeAnalysis.CSharp\" Version=\"4.11.0\" />\n",
                "    <PackageReference Include=\"Acme.Extras\" Version=\"1.0.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        manifest(
            "src/Web/Web.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk.Web\">\n",
                "  <ItemGroup>\n",
                "    <PackageReference Include=\"Microsoft.AspNetCore.OpenApi\" Version=\"8.0.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
    ];

    let resolved = resolve_pairs(
        &paths,
        manifests,
        &[
            ("src/App/Sub/Program.cs", "System.Text"),
            ("src/App/Sub/Program.cs", "System.IO"),
            ("src/App/Sub/Program.cs", "System.Threading"),
            ("src/Web/Program.cs", "Microsoft.AspNetCore"),
            ("src/App/Sub/Program.cs", "Microsoft.Extensions.Logging"),
            ("src/App/Sub/Program.cs", "Acme"),
            ("src/App/Sub/Program.cs", "Microsoft.CodeAnalysis"),
        ],
    );

    assert_eq!(resolved[0], Resolution::Builtin);
    assert_eq!(resolved[1], Resolution::Builtin);
    assert_eq!(resolved[2], Resolution::Builtin);
    assert_eq!(resolved[3], Resolution::Builtin);
    assert_eq!(
        resolved[4],
        Resolution::External("Microsoft.Extensions.Logging.Abstractions".to_owned())
    );
    assert!(
        matches!(resolved[5], Resolution::Unresolved(_)),
        "expected empty local root Acme to stay Unresolved, got {:?}",
        resolved[5]
    );
    assert_eq!(
        resolved[6],
        Resolution::External("Microsoft.CodeAnalysis.CSharp".to_owned())
    );
}

#[test]
fn conditional_is_test_project_is_ignored_and_test_project_non_test_paths_are_entry_points() {
    let paths = repo_paths(&[
        "Directory.Build.props",
        "src/App/App.csproj",
        "src/App/Program.cs",
        "qa/Suite/Suite.csproj",
        "qa/Suite/FakeClock.cs",
        "qa/Suite/Generated.g.cs",
    ]);
    let manifests = vec![
        manifest(
            "Directory.Build.props",
            concat!(
                "<Project>\n",
                "  <PropertyGroup>\n",
                "    <IsTestProject Condition=\"$(MSBuildProjectName.EndsWith('.Tests'))\">true</IsTestProject>\n",
                "  </PropertyGroup>\n",
                "  <PropertyGroup Condition=\"'$(Configuration)' == 'Test'\">\n",
                "    <IsTestProject>true</IsTestProject>\n",
                "  </PropertyGroup>\n",
                "</Project>\n",
            ),
        ),
        manifest(
            "src/App/App.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup><OutputType>Exe</OutputType></PropertyGroup>\n",
                "  <ItemGroup><PackageReference Include=\"Dapper\" Version=\"2.1.35\" /></ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        manifest(
            "qa/Suite/Suite.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><IsTestProject>true</IsTestProject></PropertyGroup></Project>\n",
        ),
    ];

    let analyzed = CSharp
        .analyze_manifests(manifests.clone())
        .expect("analyze manifests");
    assert!(
        analyzed.declared_dependencies.iter().any(|dep| {
            dep.package_root == "src/App" && dep.name == "Dapper" && dep.kind == DepKind::Runtime
        }),
        "conditional IsTestProject must not demote production packages: {:?}",
        analyzed.declared_dependencies
    );

    let entries = CSharp
        .entry_points(&paths, manifests)
        .expect("entry points");
    let entry_strs: Vec<&str> = entries.iter().map(RepoPath::as_str).collect();
    assert_eq!(
        entry_strs,
        vec!["qa/Suite/FakeClock.cs", "src/App/Program.cs"]
    );
}

#[test]
fn conditional_item_group_test_packages_do_not_demote_production_dependencies() {
    let manifests = vec![
        manifest(
            "src/CondItem/CondItem.csproj",
            r#"<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup><OutputType>Library</OutputType></PropertyGroup>
  <ItemGroup Condition="'$(Configuration)' == 'Test'">
    <PackageReference Include="xunit" Version="2.9.0" />
  </ItemGroup>
  <ItemGroup>
    <PackageReference Include="NUnit" Version="4.0.0" Condition="'$(Configuration)' == 'Test'" />
    <PackageReference Include="Dapper" Version="2.1.0" />
  </ItemGroup>
</Project>
"#,
        ),
        manifest(
            "qa/Suite/Suite.csproj",
            r#"<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup><IsTestProject>true</IsTestProject></PropertyGroup>
  <ItemGroup>
    <PackageReference Include="FluentAssertions" Version="6.12.0" />
  </ItemGroup>
</Project>
"#,
        ),
    ];

    let analyzed = CSharp
        .analyze_manifests(manifests)
        .expect("analyze conditional manifests");
    let actual: Vec<(&str, &str, DepKind)> = analyzed
        .declared_dependencies
        .iter()
        .map(|dep| (dep.package_root.as_str(), dep.name.as_str(), dep.kind))
        .collect();
    assert_eq!(
        actual,
        vec![
            ("qa/Suite", "FluentAssertions", DepKind::Dev),
            ("src/CondItem", "Dapper", DepKind::Runtime),
            ("src/CondItem", "NUnit", DepKind::Optional),
            ("src/CondItem", "xunit", DepKind::Optional),
        ]
    );
}

#[test]
fn framework_reference_aspnet_core_app_resolves_web_namespaces_as_builtin() {
    let paths = repo_paths(&["src/Lib/Lib.csproj", "src/Lib/Middleware.cs"]);
    let manifests = vec![manifest(
        "src/Lib/Lib.csproj",
        concat!(
            "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
            "  <ItemGroup>\n",
            "    <FrameworkReference Include=\"Microsoft.AspNetCore.App\" />\n",
            "  </ItemGroup>\n",
            "</Project>\n",
        ),
    )];

    let resolved = resolve_pairs(
        &paths,
        manifests,
        &[
            ("src/Lib/Middleware.cs", "Microsoft.AspNetCore.Http"),
            (
                "src/Lib/Middleware.cs",
                "Microsoft.Extensions.DependencyInjection",
            ),
            ("src/Lib/Middleware.cs", "Microsoft.JSInterop"),
            ("src/Lib/Middleware.cs", "Dapper"),
        ],
    );

    assert_eq!(
        resolved,
        vec![
            Resolution::Builtin,
            Resolution::Builtin,
            Resolution::Builtin,
            Resolution::External("Dapper".to_owned()),
        ]
    );
}

fn assert_same_dir_prod_and_test_resolution(prod_name: &str, test_name: &str) {
    let prod_path = format!("src/Shared/{prod_name}");
    let test_path = format!("src/Shared/{test_name}");
    let paths = repo_paths(&[
        &prod_path,
        &test_path,
        "src/Shared/Greeter.cs",
        "src/Shared/Internal/DeadHelper.cs",
        "src/Shared/GreeterTests.cs",
        "src/Consumer/Consumer.csproj",
        "src/Consumer/Program.cs",
    ]);
    let prod_xml = "<Project Sdk=\"Microsoft.NET.Sdk.Web\"><PropertyGroup><OutputType>Library</OutputType><RootNamespace>Shared</RootNamespace></PropertyGroup></Project>";
    let test_xml = format!(
        "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><IsTestProject>true</IsTestProject></PropertyGroup><ItemGroup><ProjectReference Include=\"{prod_name}\" /><PackageReference Include=\"xunit\" Version=\"2.9.0\" /><PackageReference Include=\"Microsoft.AspNetCore.Mvc.Testing\" Version=\"8.0.0\" /></ItemGroup></Project>"
    );
    let consumer_xml = "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Exe</OutputType><RootNamespace>Consumer</RootNamespace></PropertyGroup><ItemGroup><ProjectReference Include=\"../Shared\" /></ItemGroup></Project>";
    let manifests = vec![
        manifest(&prod_path, prod_xml),
        manifest(&test_path, &test_xml),
        manifest("src/Consumer/Consumer.csproj", consumer_xml),
    ];

    let resolved = resolve_pairs(
        &paths,
        manifests.clone(),
        &[
            ("src/Consumer/Program.cs", "Shared"),
            ("src/Shared/Greeter.cs", "Microsoft.AspNetCore.Http"),
            (
                "src/Shared/GreeterTests.cs",
                "Microsoft.AspNetCore.Mvc.Testing",
            ),
            ("src/Shared/GreeterTests.cs", "Xunit"),
            ("src/Shared/GreeterTests.cs", "Shared"),
        ],
    );
    assert_eq!(
        resolved,
        vec![
            Resolution::Resolved(vec!["src/Shared/Greeter.cs".to_owned()]),
            Resolution::Builtin,
            Resolution::External("Microsoft.AspNetCore.Mvc.Testing".to_owned()),
            Resolution::External("xunit".to_owned()),
            Resolution::Resolved(vec!["src/Shared/Greeter.cs".to_owned()]),
        ],
        "resolution mismatch for {prod_name} + {test_name}"
    );

    let entries = CSharp
        .entry_points(&paths, manifests)
        .expect("entry points");
    let entry_strs: Vec<&str> = entries.iter().map(RepoPath::as_str).collect();
    assert_eq!(
        entry_strs,
        vec!["src/Consumer/Program.cs", "src/Shared/Greeter.cs"],
        "entry points mismatch for {prod_name} + {test_name}"
    );
}

#[test]
fn same_directory_prod_and_test_csproj_resolve_and_discover_entries_in_both_orders() {
    assert_same_dir_prod_and_test_resolution("App.csproj", "Tests.csproj");
    assert_same_dir_prod_and_test_resolution("ZApp.csproj", "ATests.csproj");
}

#[test]
fn same_directory_compile_items_and_test_exclusive_imports_assign_files_without_hijacking_prod_builtins()
 {
    let paths = repo_paths(&[
        "src/Shared/App.csproj",
        "src/Shared/Tests.csproj",
        "src/Shared/Greeter.cs",
        "src/Shared/MvcController.cs",
        "src/Shared/JsonModel.cs",
        "src/Shared/Helper.cs",
        "src/Shared/PlainTestSupport.cs",
        "src/Shared/Fixtures/FakeClock.cs",
        "src/TestUtils/TestUtils.csproj",
        "src/TestUtils/Clock.cs",
        "src/Consumer/Consumer.csproj",
        "src/Consumer/Program.cs",
    ]);
    let prod_with_explicit_compile = concat!(
        "<Project Sdk=\"Microsoft.NET.Sdk.Web\">\n",
        "  <PropertyGroup>\n",
        "    <OutputType>Library</OutputType>\n",
        "    <RootNamespace>Shared</RootNamespace>\n",
        "    <EnableDefaultCompileItems>false</EnableDefaultCompileItems>\n",
        "  </PropertyGroup>\n",
        "  <ItemGroup>\n",
        "    <Compile Include=\"Greeter.cs;MvcController.cs;JsonModel.cs\" />\n",
        "  </ItemGroup>\n",
        "</Project>\n",
    );
    let test_xml = concat!(
        "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
        "  <PropertyGroup>\n",
        "    <IsTestProject>true</IsTestProject>\n",
        "    <RootNamespace>Shared.Tests</RootNamespace>\n",
        "  </PropertyGroup>\n",
        "  <ItemGroup>\n",
        "    <ProjectReference Include=\"App.csproj\" />\n",
        "    <ProjectReference Include=\"../TestUtils/TestUtils.csproj\" />\n",
        "    <PackageReference Include=\"xunit\" Version=\"2.9.0\" />\n",
        "    <PackageReference Include=\"Microsoft.AspNetCore.Mvc.Testing\" Version=\"8.0.0\" />\n",
        "    <PackageReference Include=\"AutoFixture.Xunit2\" Version=\"4.18.1\" />\n",
        "    <PackageReference Include=\"System.Text.Json\" Version=\"8.0.0\" />\n",
        "  </ItemGroup>\n",
        "</Project>\n",
    );
    let test_utils_xml = "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Library</OutputType><RootNamespace>TestUtils</RootNamespace></PropertyGroup></Project>";
    let consumer_xml = "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Exe</OutputType><RootNamespace>Consumer</RootNamespace></PropertyGroup><ItemGroup><ProjectReference Include=\"../Shared/App.csproj\" /></ItemGroup></Project>";

    let explicit_manifests = vec![
        manifest("src/Shared/App.csproj", prod_with_explicit_compile),
        manifest("src/Shared/Tests.csproj", test_xml),
        manifest("src/TestUtils/TestUtils.csproj", test_utils_xml),
        manifest("src/Consumer/Consumer.csproj", consumer_xml),
    ];
    let explicit_resolved = resolve_pairs(
        &paths,
        explicit_manifests.clone(),
        &[
            ("src/Consumer/Program.cs", "Shared"),
            ("src/Shared/MvcController.cs", "Microsoft.AspNetCore.Mvc"),
            ("src/Shared/JsonModel.cs", "System.Text.Json"),
            ("src/Shared/PlainTestSupport.cs", "TestUtils"),
            ("src/Shared/Helper.cs", "AutoFixture"),
            ("src/Shared/Helper.cs", "Shared.Tests.Fixtures"),
        ],
    );
    assert_eq!(
        explicit_resolved,
        vec![
            Resolution::Resolved(vec![
                "src/Shared/Greeter.cs".to_owned(),
                "src/Shared/JsonModel.cs".to_owned(),
                "src/Shared/MvcController.cs".to_owned(),
            ]),
            Resolution::Builtin,
            Resolution::Builtin,
            Resolution::Resolved(vec!["src/TestUtils/Clock.cs".to_owned()]),
            Resolution::External("AutoFixture.Xunit2".to_owned()),
            Resolution::Resolved(vec!["src/Shared/Fixtures/FakeClock.cs".to_owned()]),
        ]
    );

    let prod_default = "<Project Sdk=\"Microsoft.NET.Sdk.Web\"><PropertyGroup><OutputType>Library</OutputType><RootNamespace>Shared</RootNamespace></PropertyGroup></Project>";
    let inferred_manifests = vec![
        manifest("src/Shared/App.csproj", prod_default),
        manifest("src/Shared/Tests.csproj", test_xml),
        manifest("src/TestUtils/TestUtils.csproj", test_utils_xml),
        manifest("src/Consumer/Consumer.csproj", consumer_xml),
    ];
    let inferred_resolved = resolve_pairs(
        &paths,
        inferred_manifests,
        &[
            ("src/Consumer/Program.cs", "Shared"),
            ("src/Shared/MvcController.cs", "Microsoft.AspNetCore.Mvc"),
            ("src/Shared/JsonModel.cs", "System.Text.Json"),
            ("src/Shared/PlainTestSupport.cs", "TestUtils"),
            ("src/Shared/Helper.cs", "AutoFixture"),
            ("src/Shared/Helper.cs", "Microsoft.AspNetCore.Mvc.Testing"),
            ("src/Shared/Helper.cs", "Shared.Tests.Fixtures"),
        ],
    );
    assert_eq!(
        inferred_resolved,
        vec![
            Resolution::Resolved(vec![
                "src/Shared/Greeter.cs".to_owned(),
                "src/Shared/JsonModel.cs".to_owned(),
                "src/Shared/MvcController.cs".to_owned(),
            ]),
            Resolution::Builtin,
            Resolution::Builtin,
            Resolution::Resolved(vec!["src/TestUtils/Clock.cs".to_owned()]),
            Resolution::External("AutoFixture.Xunit2".to_owned()),
            Resolution::External("Microsoft.AspNetCore.Mvc.Testing".to_owned()),
            Resolution::Resolved(vec!["src/Shared/Fixtures/FakeClock.cs".to_owned()]),
        ]
    );
}

#[test]
fn shared_dir_prod_sdk_and_framework_ref_builtins_are_not_hijacked_by_test_package_refs() {
    let paths = repo_paths(&[
        "src/Shared/App.csproj",
        "src/Shared/Tests.csproj",
        "src/Shared/ProdService.cs",
        "src/Shared/Helper.cs",
        "src/Consumer/Consumer.csproj",
        "src/Consumer/Program.cs",
    ]);
    let consumer_xml = "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Exe</OutputType><RootNamespace>Consumer</RootNamespace></PropertyGroup><ItemGroup><ProjectReference Include=\"../Shared/App.csproj\" /></ItemGroup></Project>";
    let test_xml = concat!(
        "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
        "  <PropertyGroup><IsTestProject>true</IsTestProject><RootNamespace>Shared.Tests</RootNamespace></PropertyGroup>\n",
        "  <ItemGroup>\n",
        "    <ProjectReference Include=\"App.csproj\" />\n",
        "    <PackageReference Include=\"xunit\" Version=\"2.9.0\" />\n",
        "    <PackageReference Include=\"Microsoft.Extensions.Logging\" Version=\"8.0.0\" />\n",
        "    <PackageReference Include=\"Microsoft.AspNetCore.Http\" Version=\"2.2.2\" />\n",
        "    <PackageReference Include=\"Microsoft.AspNetCore.Mvc.Testing\" Version=\"8.0.0\" />\n",
        "  </ItemGroup>\n",
        "</Project>\n",
    );

    let web_cases = [
        (
            "web sdk",
            "<Project Sdk=\"Microsoft.NET.Sdk.Web\"><PropertyGroup><OutputType>Library</OutputType><RootNamespace>Shared</RootNamespace></PropertyGroup></Project>",
        ),
        (
            "framework reference",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Library</OutputType><RootNamespace>Shared</RootNamespace></PropertyGroup><ItemGroup><FrameworkReference Include=\"Microsoft.AspNetCore.App\" /></ItemGroup></Project>",
        ),
    ];
    for (label, prod_xml) in web_cases {
        let manifests = vec![
            manifest("src/Shared/App.csproj", prod_xml),
            manifest("src/Shared/Tests.csproj", test_xml),
            manifest("src/Consumer/Consumer.csproj", consumer_xml),
        ];
        let resolved = resolve_pairs_with_test_files(
            &paths,
            &manifests,
            &[
                ("src/Consumer/Program.cs", "Shared"),
                ("src/Shared/ProdService.cs", "Microsoft.Extensions.Logging"),
                ("src/Shared/ProdService.cs", "Microsoft.AspNetCore.Http"),
                ("src/Shared/ProdService.cs", "Microsoft.Net.Http.Headers"),
                ("src/Shared/Helper.cs", "Microsoft.AspNetCore.Mvc.Testing"),
            ],
            &["src/Shared/Helper.cs"],
        );
        assert_eq!(
            resolved,
            vec![
                Resolution::Resolved(vec!["src/Shared/ProdService.cs".to_owned()]),
                Resolution::Builtin,
                Resolution::Builtin,
                Resolution::Builtin,
                Resolution::External("Microsoft.AspNetCore.Mvc.Testing".to_owned()),
            ],
            "failed for {label}"
        );
    }

    let worker_manifests = vec![
        manifest(
            "src/Shared/App.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk.Worker\"><PropertyGroup><OutputType>Library</OutputType><RootNamespace>Shared</RootNamespace></PropertyGroup></Project>",
        ),
        manifest("src/Shared/Tests.csproj", test_xml),
        manifest("src/Consumer/Consumer.csproj", consumer_xml),
    ];
    let worker_resolved = resolve_pairs_with_test_files(
        &paths,
        &worker_manifests,
        &[
            ("src/Consumer/Program.cs", "Shared"),
            ("src/Shared/ProdService.cs", "Microsoft.Extensions.Logging"),
            ("src/Shared/Helper.cs", "Microsoft.AspNetCore.Mvc.Testing"),
        ],
        &["src/Shared/Helper.cs"],
    );
    assert_eq!(
        worker_resolved,
        vec![
            Resolution::Resolved(vec!["src/Shared/ProdService.cs".to_owned()]),
            Resolution::Builtin,
            Resolution::External("Microsoft.AspNetCore.Mvc.Testing".to_owned()),
        ]
    );
}

#[test]
fn compile_include_exclude_only_filters_its_own_element_and_honors_conditional_exclude() {
    let paths = repo_paths(&[
        "src/Shared/App.csproj",
        "src/Shared/Tests.csproj",
        "src/Shared/Greeter.cs",
        "src/Shared/Other.cs",
        "src/Shared/Helper.cs",
        "src/Consumer/Consumer.csproj",
        "src/Consumer/Program.cs",
    ]);
    let test_xml = "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><IsTestProject>true</IsTestProject></PropertyGroup><ItemGroup><ProjectReference Include=\"App.csproj\" /><PackageReference Include=\"xunit\" Version=\"2.9.0\" /></ItemGroup></Project>";
    let consumer_xml = "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Exe</OutputType><RootNamespace>Consumer</RootNamespace></PropertyGroup><ItemGroup><ProjectReference Include=\"../Shared/App.csproj\" /></ItemGroup></Project>";

    let cases = [
        (
            "prior include preserved",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup><OutputType>Library</OutputType><RootNamespace>Shared</RootNamespace><EnableDefaultCompileItems>false</EnableDefaultCompileItems></PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <Compile Include=\"Greeter.cs\" />\n",
                "    <Compile Include=\"**/*.cs\" Exclude=\"Greeter.cs;Helper.cs\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        (
            "conditional exclude honored",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup><OutputType>Library</OutputType><RootNamespace>Shared</RootNamespace><EnableDefaultCompileItems>false</EnableDefaultCompileItems></PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <Compile Include=\"**/*.cs\" Exclude=\"Helper.cs\" Condition=\"'$(TargetFramework)' == 'net10.0'\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
    ];
    for (label, prod_xml) in cases {
        let manifests = vec![
            manifest("src/Shared/App.csproj", prod_xml),
            manifest("src/Shared/Tests.csproj", test_xml),
            manifest("src/Consumer/Consumer.csproj", consumer_xml),
        ];
        let ownership = project_ownership(&manifests);
        assert!(
            !ownership.is_test_project_file("src/Shared/Greeter.cs"),
            "{label}"
        );
        assert!(
            !ownership.is_test_project_file("src/Shared/Other.cs"),
            "{label}"
        );
        assert!(
            ownership.is_test_project_file("src/Shared/Helper.cs"),
            "{label}"
        );
        let resolved = resolve_pairs(
            &paths,
            manifests,
            &[
                ("src/Consumer/Program.cs", "Shared"),
                ("src/Shared/Helper.cs", "Xunit"),
            ],
        );
        assert_eq!(
            resolved,
            vec![
                Resolution::Resolved(vec![
                    "src/Shared/Greeter.cs".to_owned(),
                    "src/Shared/Other.cs".to_owned(),
                ]),
                Resolution::External("xunit".to_owned()),
            ],
            "{label}"
        );
    }
}

#[test]
fn enable_default_items_false_is_not_overridden_by_enable_default_compile_items_true() {
    let paths = repo_paths(&[
        "Directory.Build.props",
        "src/Shared/App.csproj",
        "src/Shared/Tests.csproj",
        "src/Shared/Greeter.cs",
        "src/Shared/Helper.cs",
        "src/Consumer/Consumer.csproj",
        "src/Consumer/Program.cs",
    ]);
    let test_xml = "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><IsTestProject>true</IsTestProject></PropertyGroup><ItemGroup><ProjectReference Include=\"App.csproj\" /></ItemGroup></Project>";
    let consumer_xml = "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Exe</OutputType><RootNamespace>Consumer</RootNamespace></PropertyGroup><ItemGroup><ProjectReference Include=\"../Shared/App.csproj\" /></ItemGroup></Project>";

    let variants = [
        (
            "inherited Directory.Build.props",
            Some(
                "<Project><PropertyGroup><EnableDefaultCompileItems>true</EnableDefaultCompileItems></PropertyGroup></Project>",
            ),
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Library</OutputType><RootNamespace>Shared</RootNamespace><EnableDefaultItems>false</EnableDefaultItems></PropertyGroup><ItemGroup><Compile Include=\"Greeter.cs\" /></ItemGroup></Project>",
        ),
        (
            "both properties in csproj",
            None,
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Library</OutputType><RootNamespace>Shared</RootNamespace><EnableDefaultItems>false</EnableDefaultItems><EnableDefaultCompileItems>true</EnableDefaultCompileItems></PropertyGroup><ItemGroup><Compile Include=\"Greeter.cs\" /></ItemGroup></Project>",
        ),
    ];
    for (label, props_xml, app_xml) in variants {
        let mut manifests = Vec::new();
        if let Some(props) = props_xml {
            manifests.push(manifest("Directory.Build.props", props));
        }
        manifests.push(manifest("src/Shared/App.csproj", app_xml));
        manifests.push(manifest("src/Shared/Tests.csproj", test_xml));
        manifests.push(manifest("src/Consumer/Consumer.csproj", consumer_xml));
        let ownership = project_ownership(&manifests);
        assert!(
            !ownership.is_test_project_file("src/Shared/Greeter.cs"),
            "{label}"
        );
        assert!(
            ownership.is_test_project_file("src/Shared/Helper.cs"),
            "{label}"
        );
        let resolved = resolve_pairs(&paths, manifests, &[("src/Consumer/Program.cs", "Shared")]);
        assert_eq!(
            resolved,
            vec![Resolution::Resolved(vec![
                "src/Shared/Greeter.cs".to_owned(),
            ])],
            "{label}"
        );
    }
}

#[test]
fn explicit_test_compile_include_and_nested_excluded_projects_respect_compiles_file_ranking() {
    let shared_paths = repo_paths(&[
        "src/Shared/App.csproj",
        "src/Shared/Tests.csproj",
        "src/Shared/Greeter.cs",
        "src/Shared/GreeterTests.cs",
        "src/Consumer/Consumer.csproj",
        "src/Consumer/Program.cs",
    ]);
    let shared_manifests = vec![
        manifest(
            "src/Shared/App.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Library</OutputType><RootNamespace>Shared</RootNamespace></PropertyGroup><ItemGroup><Compile Remove=\"GreeterTests.cs\" /></ItemGroup></Project>",
        ),
        manifest(
            "src/Shared/Tests.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><IsTestProject>true</IsTestProject><EnableDefaultCompileItems>false</EnableDefaultCompileItems></PropertyGroup><ItemGroup><Compile Include=\"Greeter.cs;GreeterTests.cs\" /><PackageReference Include=\"xunit\" Version=\"2.9.0\" /></ItemGroup></Project>",
        ),
        manifest(
            "src/Consumer/Consumer.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Exe</OutputType></PropertyGroup><ItemGroup><ProjectReference Include=\"../Shared/App.csproj\" /></ItemGroup></Project>",
        ),
    ];
    let shared_ownership = project_ownership(&shared_manifests);
    assert!(!shared_ownership.is_test_project_file("src/Shared/Greeter.cs"));
    assert!(shared_ownership.is_test_project_file("src/Shared/GreeterTests.cs"));
    let shared_resolved = resolve_pairs(
        &shared_paths,
        shared_manifests,
        &[("src/Consumer/Program.cs", "Shared")],
    );
    assert_eq!(
        shared_resolved,
        vec![Resolution::Resolved(vec![
            "src/Shared/Greeter.cs".to_owned(),
        ])]
    );

    let nested_manifests = vec![
        manifest(
            "src/App/App.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Library</OutputType><RootNamespace>App</RootNamespace></PropertyGroup></Project>",
        ),
        manifest(
            "src/App/Sub/Sub.Tests.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><IsTestProject>true</IsTestProject></PropertyGroup><ItemGroup><Compile Remove=\"ProdFeature.cs\" /></ItemGroup></Project>",
        ),
        manifest(
            "src/Suite/Suite.Tests.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><IsTestProject>true</IsTestProject></PropertyGroup></Project>",
        ),
        manifest(
            "src/Suite/ProdSub/ProdSub.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Library</OutputType></PropertyGroup><ItemGroup><Compile Remove=\"TestHelper.cs\" /></ItemGroup></Project>",
        ),
    ];
    let nested_ownership = project_ownership(&nested_manifests);
    assert!(!nested_ownership.is_test_project_file("src/App/Sub/ProdFeature.cs"));
    assert!(nested_ownership.is_test_project_file("src/App/Sub/SubHelper.cs"));
    assert!(nested_ownership.is_test_project_file("src/Suite/ProdSub/TestHelper.cs"));
    assert!(!nested_ownership.is_test_project_file("src/Suite/ProdSub/ProdFeature.cs"));
}

#[test]
fn shared_dir_transitive_testhost_and_non_core_nuget_packages_classify_as_test_exclusive() {
    let prod_xml = "<Project Sdk=\"Microsoft.NET.Sdk.Web\"><PropertyGroup><OutputType>Library</OutputType><RootNamespace>Shared</RootNamespace></PropertyGroup></Project>";
    let orders = [
        ("App.csproj", "Tests.csproj", "prod-first"),
        ("ZApp.csproj", "ATests.csproj", "test-first"),
    ];
    for (prod_name, test_name, label) in orders {
        let prod_path = format!("src/Shared/{prod_name}");
        let test_path = format!("src/Shared/{test_name}");
        let test_xml = format!(
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup><IsTestProject>true</IsTestProject><RootNamespace>Shared.Tests</RootNamespace></PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <ProjectReference Include=\"{prod_name}\" />\n",
                "    <PackageReference Include=\"xunit\" Version=\"2.9.0\" />\n",
                "    <PackageReference Include=\"Microsoft.AspNetCore.Mvc.Testing\" Version=\"8.0.0\" />\n",
                "    <PackageReference Include=\"Microsoft.AspNetCore.SignalR.Client\" Version=\"8.0.0\" />\n",
                "    <PackageReference Include=\"Microsoft.AspNetCore.Authentication.JwtBearer\" Version=\"8.0.0\" />\n",
                "    <PackageReference Include=\"Microsoft.Extensions.Http.Resilience\" Version=\"8.0.0\" />\n",
                "    <PackageReference Include=\"System.IO.Abstractions.TestingHelpers\" Version=\"21.0.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
            prod_name = prod_name
        );
        let consumer_xml = format!(
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Exe</OutputType><RootNamespace>Consumer</RootNamespace></PropertyGroup><ItemGroup><ProjectReference Include=\"../Shared/{prod_name}\" /></ItemGroup></Project>"
        );
        let paths = repo_paths(&[
            &prod_path,
            &test_path,
            "src/Shared/Greeter.cs",
            "src/Shared/HostHelper.cs",
            "src/Shared/SignalrHelper.cs",
            "src/Shared/JwtHelper.cs",
            "src/Shared/ResilienceHelper.cs",
            "src/Shared/FsHelper.cs",
            "src/Consumer/Consumer.csproj",
            "src/Consumer/Program.cs",
        ]);
        let manifests = vec![
            manifest(&prod_path, prod_xml),
            manifest(&test_path, &test_xml),
            manifest("src/Consumer/Consumer.csproj", &consumer_xml),
        ];
        let resolved = resolve_pairs_with_test_files(
            &paths,
            &manifests,
            &[
                ("src/Consumer/Program.cs", "Shared"),
                ("src/Shared/Greeter.cs", "Microsoft.AspNetCore.Http"),
                ("src/Shared/HostHelper.cs", "Microsoft.AspNetCore.TestHost"),
                (
                    "src/Shared/SignalrHelper.cs",
                    "Microsoft.AspNetCore.SignalR.Client",
                ),
                (
                    "src/Shared/JwtHelper.cs",
                    "Microsoft.AspNetCore.Authentication.JwtBearer",
                ),
                (
                    "src/Shared/ResilienceHelper.cs",
                    "Microsoft.Extensions.Http.Resilience",
                ),
                (
                    "src/Shared/FsHelper.cs",
                    "System.IO.Abstractions.TestingHelpers",
                ),
                ("src/Shared/FsHelper.cs", "System.IO.Abstractions"),
            ],
            &[
                "src/Shared/HostHelper.cs",
                "src/Shared/SignalrHelper.cs",
                "src/Shared/JwtHelper.cs",
                "src/Shared/ResilienceHelper.cs",
                "src/Shared/FsHelper.cs",
            ],
        );
        assert_eq!(
            resolved,
            vec![
                Resolution::Resolved(vec!["src/Shared/Greeter.cs".to_owned()]),
                Resolution::Builtin,
                Resolution::External("Microsoft.AspNetCore.Mvc.Testing".to_owned()),
                Resolution::External("Microsoft.AspNetCore.SignalR.Client".to_owned()),
                Resolution::External("Microsoft.AspNetCore.Authentication.JwtBearer".to_owned()),
                Resolution::External("Microsoft.Extensions.Http.Resilience".to_owned()),
                Resolution::External("System.IO.Abstractions.TestingHelpers".to_owned()),
                Resolution::External("System.IO.Abstractions.TestingHelpers".to_owned()),
            ],
            "resolution mismatch for {label}"
        );
    }
}

#[test]
fn non_bcl_system_sub_packages_and_nested_excluded_fallback_resolve_cleanly() {
    let paths = repo_paths(&[
        "src/Shared/App.csproj",
        "src/Shared/Tests.csproj",
        "src/Shared/Sub/Sub.csproj",
        "src/Shared/Sub/SubOwned.cs",
        "src/Shared/Sub/SubProd.cs",
        "src/Shared/Sub/SubHelper.cs",
        "src/Consumer/Consumer.csproj",
        "src/Consumer/Program.cs",
    ]);
    let manifests = vec![
        manifest(
            "src/Shared/App.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk.Web\"><PropertyGroup><OutputType>Library</OutputType><RootNamespace>Shared</RootNamespace></PropertyGroup></Project>",
        ),
        manifest(
            "src/Shared/Tests.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup><IsTestProject>true</IsTestProject><RootNamespace>Shared.Tests</RootNamespace></PropertyGroup>\n",
                "  <ItemGroup>\n",
                "    <ProjectReference Include=\"App.csproj\" />\n",
                "    <PackageReference Include=\"xunit\" Version=\"2.9.0\" />\n",
                "    <PackageReference Include=\"System.Reactive.Linq\" Version=\"6.0.0\" />\n",
                "  </ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        manifest(
            "src/Shared/Sub/Sub.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Library</OutputType><RootNamespace>Sub</RootNamespace></PropertyGroup><ItemGroup><Compile Remove=\"SubHelper.cs;SubProd.cs\" /></ItemGroup></Project>",
        ),
        manifest(
            "src/Consumer/Consumer.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Exe</OutputType></PropertyGroup><ItemGroup><ProjectReference Include=\"../Shared/App.csproj\" /></ItemGroup></Project>",
        ),
    ];
    let ownership = project_ownership(&manifests);
    assert_eq!(
        ownership.owning_package_root("src/Shared/Sub/SubHelper.cs", true),
        Some("src/Shared")
    );
    assert_eq!(
        ownership.owning_package_root("src/Shared/Sub/SubProd.cs", false),
        Some("src/Shared")
    );
    assert_eq!(
        ownership.owning_package_root("src/Shared/Sub/SubOwned.cs", false),
        Some("src/Shared/Sub")
    );

    let fallback_resolved = resolve_pairs(
        &paths,
        manifests,
        &[
            ("src/Consumer/Program.cs", "Shared.Sub"),
            ("src/Shared/Sub/SubHelper.cs", "Xunit"),
            ("src/Shared/Sub/SubHelper.cs", "System.Reactive"),
        ],
    );
    assert_eq!(
        fallback_resolved,
        vec![
            Resolution::Resolved(vec!["src/Shared/Sub/SubProd.cs".to_owned()]),
            Resolution::External("xunit".to_owned()),
            Resolution::External("System.Reactive.Linq".to_owned()),
        ]
    );
}

#[test]
fn bcl_system_namespaces_stay_builtin_even_with_unused_child_packages_while_non_bcl_allow_list_matches()
 {
    let paths = repo_paths(&["src/App/App.csproj", "src/App/Program.cs"]);
    let manifests = vec![manifest(
        "src/App/App.csproj",
        concat!(
            "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
            "  <PropertyGroup><OutputType>Exe</OutputType></PropertyGroup>\n",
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
            "    <PackageReference Include=\"System.ServiceModel.Http\" Version=\"8.0.0\" />\n",
            "    <PackageReference Include=\"System.IdentityModel.Tokens.Jwt\" Version=\"8.0.0\" />\n",
            "  </ItemGroup>\n",
            "</Project>\n",
        ),
    )];

    let bcl_namespaces = [
        "System.Text.Json",
        "System.IO.Pipes",
        "System.Net.WebSockets",
        "System.Xml.XPath",
        "System.Threading.Channels",
        "System.Collections.Immutable",
        "System.Security.Cryptography.X509Certificates",
    ];
    let allow_listed = [
        (
            "System.IO.Abstractions",
            "System.IO.Abstractions.TestingHelpers",
        ),
        ("System.Reactive", "System.Reactive.Linq"),
        ("System.ServiceModel", "System.ServiceModel.Http"),
        (
            "System.IdentityModel.Tokens",
            "System.IdentityModel.Tokens.Jwt",
        ),
    ];
    let pairs: Vec<(&str, &str)> = bcl_namespaces
        .iter()
        .copied()
        .chain(allow_listed.iter().map(|&(ns, _)| ns))
        .map(|ns| ("src/App/Program.cs", ns))
        .collect();
    let expected: Vec<Resolution> = bcl_namespaces
        .iter()
        .map(|_| Resolution::Builtin)
        .chain(
            allow_listed
                .iter()
                .map(|&(_, pkg)| Resolution::External(pkg.to_owned())),
        )
        .collect();

    assert_eq!(resolve_pairs(&paths, manifests, &pairs), expected);
}

#[test]
fn sibling_prod_csproj_shared_files_and_test_files_in_non_test_csproj_resolve_local_namespaces() {
    let sibling_paths = repo_paths(&[
        "src/Lib/LibA.csproj",
        "src/Lib/LibB.csproj",
        "src/Lib/OnlyA.cs",
        "src/Lib/OnlyB.cs",
        "src/Lib/Common/Util.cs",
        "src/Consumer/Consumer.csproj",
        "src/Consumer/Program.cs",
    ]);
    let sibling_manifests = vec![
        manifest(
            "src/Lib/LibA.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup><OutputType>Library</OutputType><RootNamespace>Lib</RootNamespace></PropertyGroup>\n",
                "  <ItemGroup><Compile Remove=\"OnlyB.cs\" /></ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        manifest(
            "src/Lib/LibB.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup><OutputType>Library</OutputType><RootNamespace>Lib</RootNamespace></PropertyGroup>\n",
                "  <ItemGroup><Compile Remove=\"OnlyA.cs\" /></ItemGroup>\n",
                "</Project>\n",
            ),
        ),
        manifest(
            "src/Consumer/Consumer.csproj",
            concat!(
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
                "  <PropertyGroup><OutputType>Exe</OutputType></PropertyGroup>\n",
                "  <ItemGroup><ProjectReference Include=\"../Lib/LibA.csproj\" /></ItemGroup>\n",
                "</Project>\n",
            ),
        ),
    ];

    let sibling_resolved = resolve_pairs(
        &sibling_paths,
        sibling_manifests,
        &[
            ("src/Consumer/Program.cs", "Lib.Common"),
            ("src/Consumer/Program.cs", "Lib"),
            ("src/Lib/OnlyA.cs", "Lib.Common"),
            ("src/Lib/OnlyB.cs", "Lib.Common"),
        ],
    );
    assert_eq!(
        sibling_resolved,
        vec![
            Resolution::Resolved(vec!["src/Lib/Common/Util.cs".to_owned()]),
            Resolution::Resolved(vec!["src/Lib/OnlyA.cs".to_owned()]),
            Resolution::Resolved(vec!["src/Lib/Common/Util.cs".to_owned()]),
            Resolution::Resolved(vec!["src/Lib/Common/Util.cs".to_owned()]),
        ]
    );

    let non_test_paths = repo_paths(&[
        "src/App/App.csproj",
        "src/App/Program.cs",
        "src/App/TestSupport/HelperB.cs",
        "src/App/TestCases/Runner.cs",
    ]);
    let non_test_manifests = vec![manifest(
        "src/App/App.csproj",
        "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Exe</OutputType><RootNamespace>App</RootNamespace></PropertyGroup></Project>",
    )];
    let non_test_resolved = resolve_pairs_with_test_files(
        &non_test_paths,
        &non_test_manifests,
        &[
            ("src/App/TestCases/Runner.cs", "App.TestSupport"),
            ("src/App/Program.cs", "App.TestSupport"),
        ],
        &[
            "src/App/TestSupport/HelperB.cs",
            "src/App/TestCases/Runner.cs",
        ],
    );
    assert_eq!(
        non_test_resolved[0],
        Resolution::Resolved(vec!["src/App/TestSupport/HelperB.cs".to_owned()])
    );
    assert!(
        matches!(non_test_resolved[1], Resolution::Unresolved(_)),
        "production importer must not resolve TestSupport: {:?}",
        non_test_resolved[1]
    );
}

#[test]
fn test_project_resolves_referenced_non_test_helper_library_while_production_stays_isolated() {
    let paths = repo_paths(&[
        "src/App/App.csproj",
        "src/App/Program.cs",
        "tests/TestSupport/TestSupport.csproj",
        "tests/TestSupport/OrderBuilder.cs",
        "tests/App.Tests/App.Tests.csproj",
        "tests/App.Tests/OrderTests.cs",
    ]);
    let helper_variants = [
        (
            "plain library",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Library</OutputType><RootNamespace>TestSupport</RootNamespace></PropertyGroup></Project>",
        ),
        (
            "explicit IsTestProject=false",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Library</OutputType><IsTestProject>false</IsTestProject><RootNamespace>TestSupport</RootNamespace></PropertyGroup></Project>",
        ),
    ];

    for (label, helper_xml) in helper_variants {
        let manifests = vec![
            manifest(
                "src/App/App.csproj",
                "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Exe</OutputType><RootNamespace>App</RootNamespace></PropertyGroup><ItemGroup><ProjectReference Include=\"../../tests/TestSupport/TestSupport.csproj\" /></ItemGroup></Project>",
            ),
            manifest("tests/TestSupport/TestSupport.csproj", helper_xml),
            manifest(
                "tests/App.Tests/App.Tests.csproj",
                "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><IsTestProject>true</IsTestProject><RootNamespace>App.Tests</RootNamespace></PropertyGroup><ItemGroup><ProjectReference Include=\"../TestSupport/TestSupport.csproj\" /></ItemGroup></Project>",
            ),
        ];

        let resolved = resolve_pairs(
            &paths,
            manifests,
            &[
                ("tests/App.Tests/OrderTests.cs", "TestSupport"),
                ("src/App/Program.cs", "TestSupport"),
            ],
        );
        assert_eq!(
            resolved[0],
            Resolution::Resolved(vec!["tests/TestSupport/OrderBuilder.cs".to_owned()]),
            "{label}: test project must resolve referenced test-helper library"
        );
        assert!(
            matches!(resolved[1], Resolution::Unresolved(_)),
            "{label}: production importer must not resolve Test files in TestSupport: {:?}",
            resolved[1]
        );
    }
}

#[test]
fn global_using_edges_are_package_scoped_and_other_directives_file_scoped() {
    use codeint_model::language::ImportScope;
    let model = lower_cs(
        "src/App/GlobalUsings.cs",
        "using App.Models;\nglobal using App.Models;\nglobal using static App.Tools.Math;\nusing App.Parts;\n",
    );
    let scopes: Vec<(&str, ImportScope)> = model
        .runtime_imports
        .iter()
        .map(|edge| (edge.specifier.as_str(), edge.scope))
        .collect();
    assert_eq!(
        scopes,
        [
            ("App.Models", ImportScope::Package),
            ("App.Parts", ImportScope::File),
            ("App.Tools.Math", ImportScope::Package),
        ]
    );
}

const APP_CSPROJ: &str = "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><RootNamespace>App</RootNamespace></PropertyGroup></Project>";

fn resolve_with_declarations(
    sources: &[(&str, &str)],
    importer: &str,
    specifiers: &[&str],
) -> Vec<Resolution> {
    let files: Vec<codeint_model::SourceFile> = sources
        .iter()
        .map(|(path, source)| codeint_model::SourceFile {
            path: RepoPath::new(*path).expect("valid repo path"),
            model: lower_cs(path, source),
        })
        .collect();
    let mut paths: Vec<&str> = sources.iter().map(|(path, _)| *path).collect();
    paths.push("src/App/App.csproj");
    codeint_lang_csharp::with_test_files(BTreeSet::new())
        .with_namespaces(&files)
        .resolve_imports(
            &repo_paths(&paths),
            vec![manifest("src/App/App.csproj", APP_CSPROJ)],
            specifiers
                .iter()
                .map(|specifier| ImportRequest {
                    importer: importer.to_owned(),
                    specifier: (*specifier).to_owned(),
                    kind: codeint_model::language::ImportKind::Unknown,
                })
                .collect(),
            &[],
        )
        .expect("resolve imports")
}

#[test]
fn relative_using_resolves_from_the_innermost_enclosing_namespace_first() {
    let sources = [
        (
            "src/App/Program.cs",
            "namespace App.Tools\n{\n    using Models;\n    public class Program { }\n}\n",
        ),
        (
            "src/App/Tools/Models/Gear.cs",
            "namespace App.Tools.Models;\npublic class Gear { }\n",
        ),
        (
            "src/App/Models/Widget.cs",
            "namespace App.Models;\npublic class Widget { }\n",
        ),
    ];
    let resolve =
        |specifier: &str| resolve_with_declarations(&sources, "src/App/Program.cs", &[specifier]);
    assert_eq!(
        resolve("Models"),
        [Resolution::Resolved(vec![
            "src/App/Tools/Models/Gear.cs".to_owned()
        ])]
    );
    assert_eq!(
        resolve("App.Models"),
        [Resolution::Resolved(vec![
            "src/App/Models/Widget.cs".to_owned()
        ])]
    );
}

#[test]
fn using_static_resolves_each_declared_type_by_its_full_name() {
    let sources = [
        (
            "src/App/Program.cs",
            "namespace App;\npublic static class Program { }\n",
        ),
        (
            "src/App/Shapes.cs",
            "namespace App.Geometry\n{\n    public static class Outer\n    {\n        public static class Inner { }\n    }\n    public record struct Point(int X, int Y);\n    public sealed record class Line;\n    public interface IShape<T> where T : class, new() { }\n}\n",
        ),
        (
            "src/App/Loose.cs",
            "public enum Color { Red }\nnamespace App.Late { public struct Clock { } }\n",
        ),
        (
            "src/App/Tricky.cs",
            "namespace App.Tricky\n{\n    public class Pair<T, U> where T : struct where U : class\n    {\n        public static class Inside { }\n        public void Swap<V>() where V : class { }\n    }\n    public class Derived(int x) : Base(new[] { x })\n    {\n        public static class Nested { }\n    }\n    public delegate void Handler<T>(T value) where T : class;\n    public delegate System.Collections.Generic.List<int> Factory();\n    public class User\n    {\n        public object Copy(Point record) { var next = record with { X = 1 }; Func<int> f = delegate { return 1; }; return next; }\n    }\n}\n",
        ),
    ];
    let resolved = [
        ("App.Geometry.Outer", "src/App/Shapes.cs"),
        ("App.Geometry.Outer.Inner", "src/App/Shapes.cs"),
        ("App.Geometry.Point", "src/App/Shapes.cs"),
        ("App.Geometry.Line", "src/App/Shapes.cs"),
        ("App.Geometry.IShape", "src/App/Shapes.cs"),
        ("Color", "src/App/Loose.cs"),
        ("App.Late.Clock", "src/App/Loose.cs"),
        ("App.Tricky.Pair.Inside", "src/App/Tricky.cs"),
        ("App.Tricky.Derived.Nested", "src/App/Tricky.cs"),
        ("App.Tricky.Handler", "src/App/Tricky.cs"),
        ("App.Tricky.Factory", "src/App/Tricky.cs"),
    ];
    let unresolved = [
        "App.Geometry.Inner",
        "App.Geometry.Color",
        "App.Tricky.Pair.where",
        "App.Tricky.where",
        "App.Tricky.User.with",
        "App.Tricky.Nested",
    ];
    let specifiers: Vec<&str> = resolved.iter().map(|(specifier, _)| *specifier).collect();
    let resolutions = resolve_with_declarations(&sources, "src/App/Program.cs", &specifiers);
    for ((specifier, path), resolution) in resolved.iter().zip(&resolutions) {
        assert_eq!(
            resolution,
            &Resolution::Resolved(vec![(*path).to_owned()]),
            "{specifier}"
        );
    }
    let resolutions = resolve_with_declarations(&sources, "src/App/Program.cs", &unresolved);
    for (specifier, resolution) in unresolved.iter().zip(&resolutions) {
        assert!(
            !matches!(resolution, Resolution::Resolved(_)),
            "{specifier} must not resolve: {resolution:?}"
        );
    }
}

#[test]
fn testhost_companion_follows_project_references_respects_compile_assets_and_prefers_importer() {
    let paths = repo_paths(&[
        "tests/TestSupport/TestSupport.csproj",
        "tests/TestSupport/Harness.cs",
        "tests/App.Tests/App.Tests.csproj",
        "tests/App.Tests/ApiTests.cs",
    ]);
    let resolve_case = |test_pkg: &str, support_pkg: &str| {
        let test_xml = format!(
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><IsTestProject>true</IsTestProject></PropertyGroup><ItemGroup><ProjectReference Include=\"../TestSupport/TestSupport.csproj\" /><PackageReference Include=\"xunit\" Version=\"2.9.0\" />{test_pkg}</ItemGroup></Project>"
        );
        let support_xml = format!(
            "<Project Sdk=\"Microsoft.NET.Sdk\"><ItemGroup>{support_pkg}</ItemGroup></Project>"
        );
        resolve_pairs(
            &paths,
            vec![
                manifest("tests/App.Tests/App.Tests.csproj", &test_xml),
                manifest("tests/TestSupport/TestSupport.csproj", &support_xml),
            ],
            &[
                (
                    "tests/App.Tests/ApiTests.cs",
                    "Microsoft.AspNetCore.TestHost",
                ),
                (
                    "tests/App.Tests/ApiTests.cs",
                    "Microsoft.AspNetCore.TestHost.Extensions",
                ),
            ],
        )
    };

    let exported =
        r#"<PackageReference Include="Microsoft.AspNetCore.Mvc.Testing" Version="9.0.0" />"#;
    assert_eq!(
        resolve_case("", exported),
        vec![
            Resolution::External("Microsoft.AspNetCore.Mvc.Testing".to_owned()),
            Resolution::External("Microsoft.AspNetCore.Mvc.Testing".to_owned()),
        ]
    );

    for non_compile in [
        r#"<PackageReference Include="Microsoft.AspNetCore.Mvc.Testing" Version="9.0.0" PrivateAssets="all" />"#,
        r#"<PackageReference Include="Microsoft.AspNetCore.Mvc.Testing" Version="9.0.0" PrivateAssets="compile" />"#,
        r#"<PackageReference Include="Microsoft.AspNetCore.Mvc.Testing" Version="9.0.0" ExcludeAssets="compile" />"#,
    ] {
        assert_eq!(
            resolve_case("", non_compile),
            vec![
                Resolution::External("Microsoft.AspNetCore".to_owned()),
                Resolution::External("Microsoft.AspNetCore".to_owned()),
            ],
            "non-compile companion ref must not flow transitively: {non_compile}"
        );
    }

    let importer_lowercase =
        r#"<PackageReference Include="microsoft.aspnetcore.mvc.testing" Version="9.0.0" />"#;
    assert_eq!(
        resolve_case(importer_lowercase, exported),
        vec![
            Resolution::External("microsoft.aspnetcore.mvc.testing".to_owned()),
            Resolution::External("microsoft.aspnetcore.mvc.testing".to_owned()),
        ]
    );
}
