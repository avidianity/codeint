use codeint_lang_powershell::PowerShell;
use codeint_model::language::{ImportKind, ImportRequest, Resolution};
use codeint_model::{
    DepKind, LanguagePlugin, LowerError, Manifest, ProjectPolicy, RepoPath, TokenKind,
};

fn repo_path(path: &str) -> RepoPath {
    RepoPath::new(path).unwrap()
}

fn manifest(path: &str, text: &str) -> Manifest {
    Manifest {
        path: path.to_owned(),
        text: text.to_owned(),
    }
}

#[test]
fn parses_psd1_module_manifests_without_lowering_them_as_code() {
    assert!(PowerShell.has_imports());

    let psd1_src = "\
@{
    RootModule = 'MyMod.psm1'
    ModuleVersion = '1.2.0'
    GUID = '11111111-2222-3333-4444-555555555555'
    NestedModules = @('Sub.psm1', '.\\Helpers\\Util.ps1')
    ScriptsToProcess = @('Init.ps1')
    RequiredModules = @(
        'Az.Accounts',
        @{ ModuleName = 'Pester'; ModuleVersion = '5.5.0' },
        'Microsoft.PowerShell.Utility'
    )
    FunctionsToExport = @('Get-Widget', 'Set-Widget')
    CmdletsToExport = @()
    AliasesToExport = '*'
}
";
    assert!(matches!(
        PowerShell.lower(&repo_path("modules/MyMod/MyMod.psd1"), psd1_src, None),
        Err(LowerError::UnsupportedFile { .. })
    ));

    let repo_paths = vec![
        repo_path("modules/MyMod/MyMod.psd1"),
        repo_path("modules/MyMod/MyMod.psm1"),
        repo_path("modules/Legacy/Legacy.PSD1"),
        repo_path("modules/Legacy/Legacy.psm1"),
        repo_path("en-US/Strings.psd1"),
        repo_path("vendor/ThirdParty/ThirdParty.psd1"),
    ];
    let selected = PowerShell.manifest_paths(&repo_paths).unwrap();
    assert_eq!(
        selected,
        vec![
            "en-US/Strings.psd1",
            "modules/Legacy/Legacy.PSD1",
            "modules/MyMod/MyMod.psd1",
        ]
    );

    let legacy_psd1 = "\
@{
    ModuleToProcess = 'Legacy.psm1'
    ModuleVersion = '0.9.0'
    RequiredModules = 'MyMod', 'PSScriptAnalyzer'
}
";
    let localized_strings = "@{ Greeting = 'Hello'; Farewell = 'Bye' }\n";
    let analysis = PowerShell
        .analyze_manifests(vec![
            manifest("modules/MyMod/MyMod.psd1", psd1_src),
            manifest("modules/Legacy/Legacy.PSD1", legacy_psd1),
            manifest("en-US/Strings.psd1", localized_strings),
        ])
        .unwrap();

    assert!(analysis.invalid_manifests.is_empty());
    assert_eq!(
        analysis.workspace_packages,
        vec!["modules/Legacy", "modules/MyMod"]
    );
    assert_eq!(analysis.dependency_manifests.len(), 2);
    assert_eq!(analysis.declared_dependencies.len(), 3);
    assert_eq!(
        analysis
            .declared_dependencies
            .iter()
            .map(|d| (d.package_root.as_str(), d.name.as_str(), d.kind))
            .collect::<Vec<_>>(),
        vec![
            ("modules/Legacy", "PSScriptAnalyzer", DepKind::Runtime),
            ("modules/MyMod", "Az.Accounts", DepKind::Runtime),
            ("modules/MyMod", "Pester", DepKind::Runtime),
        ]
    );

    let bad = PowerShell
        .analyze_manifests(vec![manifest(
            "modules/Broken/Broken.psd1",
            "@{ RootModule = 'unclosed",
        )])
        .unwrap();
    assert_eq!(bad.invalid_manifests.len(), 1);
    assert_eq!(bad.invalid_manifests[0].path, "modules/Broken/Broken.psd1");
}

#[test]
fn extracts_and_resolves_module_requires_using_and_dot_source_imports() {
    let script_src = "\
#Requires -Version 7.0 -Modules Az.Accounts, @{ ModuleName = 'Pester'; ModuleVersion = '5.0' }
using namespace System.Collections.Generic
using module ./Core.psm1
using module Az.Storage

Import-Module -Force -Name './Sub/Sub.psd1'
ipmo Microsoft.PowerShell.Utility
Import-Module (Join-Path $PSScriptRoot 'Extra.psm1')
Import-Module $dynamicModule

. .\\foo.ps1
. \"$PSScriptRoot/bar.ps1\"
. (Join-Path $PSScriptRoot 'sub' 'baz.ps1')
. (Join-Path -Path $PSScriptRoot -ChildPath 'qux.ps1')
. $dynamicScript

$obj = [pscustomobject]@{ Prop = 1 }
$val = $obj.Prop
Export-ModuleMember -Function Get-Thing
";
    let model = PowerShell
        .lower(&repo_path("modules/App/App.psm1"), script_src, None)
        .unwrap();

    let expected = [
        ("./Core.psm1", ImportKind::Import),
        ("./Extra.psm1", ImportKind::Import),
        ("./Sub/Sub.psd1", ImportKind::Import),
        ("./bar.ps1", ImportKind::Import),
        ("./foo.ps1", ImportKind::Import),
        ("./qux.ps1", ImportKind::Import),
        ("./sub/baz.ps1", ImportKind::Import),
        ("Az.Accounts", ImportKind::Require),
        ("Az.Storage", ImportKind::Import),
        ("Microsoft.PowerShell.Utility", ImportKind::Import),
        ("Pester", ImportKind::Require),
    ];
    assert!(
        model
            .runtime_imports
            .iter()
            .map(|edge| (edge.specifier.as_str(), edge.kind))
            .eq(expected),
        "unexpected runtime_imports: {:?}",
        model.runtime_imports
    );
    assert!(
        model
            .tokens
            .iter()
            .any(|tok| tok.kind == TokenKind::ImportOrExport),
        "expected using/Import-Module/Export-ModuleMember tokens to be marked ImportOrExport"
    );

    let loader_src = "\
Get-ChildItem -Path \"$PSScriptRoot/Public/*.ps1\" -ErrorAction SilentlyContinue | ForEach-Object {
    . $_.FullName
}
";
    let loader_model = PowerShell
        .lower(&repo_path("modules/App/Loader.psm1"), loader_src, None)
        .unwrap();
    let loader_specs: Vec<&str> = loader_model
        .runtime_imports
        .iter()
        .map(|edge| edge.specifier.as_str())
        .collect();
    assert_eq!(loader_specs, vec!["glob:./Public/*.ps1"]);

    let repo_paths = vec![
        repo_path("modules/App/App.psd1"),
        repo_path("modules/App/App.psm1"),
        repo_path("modules/App/Loader.psm1"),
        repo_path("modules/App/Core.psm1"),
        repo_path("modules/App/Extra.psm1"),
        repo_path("modules/App/Foo.ps1"),
        repo_path("modules/App/bar.ps1"),
        repo_path("modules/App/qux.ps1"),
        repo_path("modules/App/sub/baz.ps1"),
        repo_path("modules/App/Sub/Sub.psd1"),
        repo_path("modules/App/Sub/SubRoot.psm1"),
        repo_path("modules/App/Public/Get-One.ps1"),
        repo_path("modules/App/Public/Get-One.Tests.ps1"),
        repo_path("modules/App/Public/Set-Two.ps1"),
        repo_path("modules/Shared/Shared.psd1"),
        repo_path("modules/Shared/Shared.psm1"),
    ];
    let manifests = vec![
        manifest(
            "modules/App/App.psd1",
            "@{ RootModule = 'App.psm1'; RequiredModules = @('Az.Accounts') }\n",
        ),
        manifest(
            "modules/App/Sub/Sub.psd1",
            "@{ RootModule = 'SubRoot.psm1'; ModuleVersion = '1.0.0' }\n",
        ),
        manifest(
            "modules/Shared/Shared.psd1",
            "@{ RootModule = 'Shared.psm1'; ModuleVersion = '1.0.0' }\n",
        ),
    ];

    let requests = vec![
        ImportRequest::new("modules/App/App.psm1", "./foo.ps1"),
        ImportRequest::new("modules/App/App.psm1", "./Sub/Sub.psd1"),
        ImportRequest::new("modules/App/App.psm1", "Shared"),
        ImportRequest::new("modules/App/App.psm1", "Microsoft.PowerShell.Utility"),
        ImportRequest::new("modules/App/App.psm1", "az.accounts"),
        ImportRequest::new("modules/App/App.psm1", "Az.Storage"),
        ImportRequest::new("modules/App/App.psm1", "./missing.ps1"),
        ImportRequest::new("modules/App/Loader.psm1", "glob:./Public/*.ps1"),
    ];
    let resolved = PowerShell
        .resolve_imports(&repo_paths, manifests, requests, &[])
        .unwrap();

    assert_eq!(
        resolved[0],
        Resolution::Resolved(vec!["modules/App/Foo.ps1".to_owned()])
    );
    assert_eq!(
        resolved[1],
        Resolution::Resolved(vec!["modules/App/Sub/SubRoot.psm1".to_owned()])
    );
    assert_eq!(
        resolved[2],
        Resolution::Resolved(vec!["modules/Shared/Shared.psm1".to_owned()])
    );
    assert_eq!(resolved[3], Resolution::Builtin);
    assert_eq!(resolved[4], Resolution::External("Az.Accounts".to_owned()));
    assert_eq!(resolved[5], Resolution::External("Az.Storage".to_owned()));
    assert!(matches!(resolved[6], Resolution::Unresolved(_)));
    assert_eq!(
        resolved[7],
        Resolution::Resolved(vec![
            "modules/App/Public/Get-One.ps1".to_owned(),
            "modules/App/Public/Set-Two.ps1".to_owned(),
        ])
    );
}

#[test]
fn discovers_module_entry_points_and_marks_standalone_scripts_as_program_start() {
    let repo_paths = vec![
        repo_path("modules/App/App.psd1"),
        repo_path("modules/App/App.psm1"),
        repo_path("modules/App/Nested.psm1"),
        repo_path("modules/App/Init.ps1"),
        repo_path("modules/App/DeadModule.psm1"),
        repo_path("modules/Legacy/Legacy.psd1"),
        repo_path("modules/Legacy/Legacy.psm1"),
        repo_path("Standalone.psm1"),
        repo_path("private/Internal.psm1"),
        repo_path("tests/Helper.psm1"),
        repo_path("vendor/Vendor.psm1"),
    ];
    let manifests = vec![
        manifest(
            "modules/App/App.psd1",
            "\
@{
    RootModule = 'App.psm1'
    NestedModules = @('Nested.psm1')
    ScriptsToProcess = @('Init.ps1')
    ModuleVersion = '1.0.0'
}
",
        ),
        manifest(
            "modules/Legacy/Legacy.psd1",
            "@{ ModuleToProcess = 'Legacy.psm1'; ModuleVersion = '1.0.0' }\n",
        ),
    ];

    let entries = PowerShell.entry_points(&repo_paths, manifests).unwrap();
    let entry_strs: Vec<&str> = entries.iter().map(RepoPath::as_str).collect();
    assert_eq!(
        entry_strs,
        vec![
            "Standalone.psm1",
            "modules/App/App.psm1",
            "modules/App/Init.ps1",
            "modules/App/Nested.psm1",
            "modules/Legacy/Legacy.psm1",
        ]
    );

    let standalone_script = PowerShell
        .lower(
            &repo_path("scripts/Deploy.ps1"),
            "[CmdletBinding()]\nparam([string]$Env = 'prod')\nfunction Step { 1 }\nStep\nWrite-Output $Env\n",
            None,
        )
        .unwrap();
    assert!(standalone_script.program_start);

    let library_script = PowerShell
        .lower(
            &repo_path("lib/Helper.ps1"),
            "using module ./Base.psm1\nImport-Module Az.Accounts\nfunction Get-HelpData { return 1 }\nclass Widget { [int] Size() { return 1 } }\n",
            None,
        )
        .unwrap();
    assert!(!library_script.program_start);

    let module_file = PowerShell
        .lower(
            &repo_path("modules/App/App.psm1"),
            "function Get-App { 1 }\nExport-ModuleMember -Function Get-App\n",
            None,
        )
        .unwrap();
    assert!(!module_file.program_start);

    let empty_script = PowerShell
        .lower(&repo_path("empty.ps1"), "# only comment\n", None)
        .unwrap();
    assert!(!empty_script.program_start);
}

#[test]
fn counts_pester_test_cases_assertions_and_skips_through_project_policy() {
    let pester_src = "\
# It 'commented out' { 1 | Should -Be 1 }
<# Describe 'block comment' { It 'ignored' { 1 | Should -Be 1 } } #>
Describe 'Widget' {
    BeforeAll {
        $text = \"It 'in string' { 1 | Should -Be 1 }\"
    }
    Context 'when active' {
        It 'creates a widget' {
            $w = New-Widget
            $w | Should -Not -BeNullOrEmpty
            $w.Name | Should -Be 'default'
        }
        It 'supports explicit false skip' -Skip:$false {
            Should -Invoke Write-Host -Times 1
        }
        It 'supports parameterized cases' -ForEach @(1, 2) {
            $_ | Should -BeGreaterThan 0
        }
        It 'skips bare flag' -Skip {
            1 | Should -Be 2
        }
        It 'skips explicit true flag' -Skip:$true {
            1 | Should -Be 2
        }
        It 'skips pending v4 flag' -Pending {
            1 | Should -Be 2
        }
        It 'pending without body'
        It 'empty table does not run' -TestCases @() {
            1 | Should -Be 1
        }
    }
    Context 'when skipped' -Skip {
        It 'never runs inside skipped context' {
            1 | Should -Be 1
        }
    }
}
Describe 'Whole skipped suite' -Skip:$true {
    It 'never runs inside skipped describe' {
        Assert-MockCalled Get-Item
    }
}
";
    let counts = PowerShell
        .count_tests(&repo_path("tests/Widget.Tests.ps1"), pester_src)
        .expect("pester test counts");
    assert_eq!(counts.cases, 3);
    assert_eq!(counts.assertions, 4);
    assert!(counts.focus_lines.is_empty());

    assert_eq!(
        PowerShell.count_tests(&repo_path("tests/Widget.test.ts"), pester_src),
        None
    );
    assert_eq!(
        PowerShell.count_tests(&repo_path("MyMod.psd1"), "@{ RootModule = 'a.psm1' }"),
        None
    );
    assert_eq!(
        PowerShell.count_tests(&repo_path("tests/Broken.Tests.ps1"), "Describe 'x' {"),
        None
    );
}

#[test]
fn extracts_script_binaries_from_scripts_powershell_files() {
    let script_src = "\
& npx --yes eslint .
bunx vitest@2.0.0 run
pnpm --dir app exec biome check .
npx $dynamicTool
";
    let found: Vec<String> = PowerShell
        .file_script_binaries(&repo_path("scripts/ci.ps1"), script_src)
        .into_iter()
        .map(|inv| inv.binary)
        .collect();
    assert_eq!(found, vec!["biome", "eslint", "vitest"]);

    assert!(
        PowerShell
            .file_script_binaries(&repo_path("tools/ci.ps1"), script_src)
            .is_empty()
    );
    assert!(
        PowerShell
            .file_script_binaries(&repo_path("scripts/ci.sh"), script_src)
            .is_empty()
    );
}
