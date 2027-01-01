use super::{ExportSpec, ModuleSpec, parse_psd1_manifest};

#[test]
fn parses_root_nested_required_scripts_and_exports() {
    let src = "\
@{
    RootModule = 'MyMod.psm1'
    ModuleVersion = '2.0.0'
    NestedModules = @('Sub.psm1', @{ ModuleName = 'Inner'; ModuleVersion = '1.0' })
    ScriptsToProcess = @('Init.ps1', 'Bootstrap.ps1')
    RequiredModules = @(
        'Az.Accounts'
        @{ ModuleName = 'Az.Storage'; RequiredVersion = '4.0.0' }
    )
    FunctionsToExport = @('Get-Alpha', 'Set-Beta')
    CmdletsToExport = @()
    AliasesToExport = '*'
}
";
    let parsed = parse_psd1_manifest("modules/MyMod/MyMod.psd1", src)
        .unwrap()
        .expect("module manifest");
    assert_eq!(parsed.package_root, "modules/MyMod");
    assert_eq!(parsed.module_name, "MyMod");
    assert_eq!(parsed.root_module.as_deref(), Some("MyMod.psm1"));
    assert_eq!(
        parsed.nested_modules,
        vec![
            ModuleSpec {
                name: "Sub.psm1".to_owned()
            },
            ModuleSpec {
                name: "Inner".to_owned()
            },
        ]
    );
    assert_eq!(parsed.scripts_to_process, vec!["Init.ps1", "Bootstrap.ps1"]);
    assert_eq!(
        parsed.required_modules,
        vec![
            ModuleSpec {
                name: "Az.Accounts".to_owned()
            },
            ModuleSpec {
                name: "Az.Storage".to_owned()
            },
        ]
    );
    assert_eq!(
        parsed.functions_to_export,
        ExportSpec::Explicit(vec!["Get-Alpha".to_owned(), "Set-Beta".to_owned()])
    );
    assert_eq!(parsed.cmdlets_to_export, ExportSpec::Explicit(Vec::new()));
    assert_eq!(parsed.aliases_to_export, ExportSpec::Wildcard);
}

#[test]
fn falls_back_to_legacy_module_to_process_and_ignores_plain_data_tables() {
    let legacy =
        "@{ ModuleToProcess = 'OldMod.psm1'; FunctionsToExport = 'Invoke-Legacy', 'Get-Legacy' }\n";
    let parsed = parse_psd1_manifest("OldMod.psd1", legacy)
        .unwrap()
        .expect("legacy manifest");
    assert_eq!(parsed.package_root, "");
    assert_eq!(parsed.root_module.as_deref(), Some("OldMod.psm1"));
    assert_eq!(
        parsed.functions_to_export,
        ExportSpec::Explicit(vec!["Invoke-Legacy".to_owned(), "Get-Legacy".to_owned()])
    );
    assert_eq!(parsed.cmdlets_to_export, ExportSpec::Unspecified);

    let data_only = "@{ AllNodes = @(@{ NodeName = 'localhost' }) }\n";
    assert_eq!(
        parse_psd1_manifest("config/Data.psd1", data_only).unwrap(),
        None
    );
}

#[test]
fn rejects_malformed_psd1_manifests() {
    assert!(parse_psd1_manifest("Bad.psd1", "").is_err());
    assert!(parse_psd1_manifest("Bad.psd1", "not a hashtable").is_err());
    assert!(parse_psd1_manifest("Bad.psd1", "@{ RootModule = }").is_err());
    assert!(parse_psd1_manifest("Bad.psd1", "@{ RootModule 'MissingEq.psm1' }").is_err());
    assert!(parse_psd1_manifest("Bad.psd1", "@{ RootModule = 'Ok.psm1' } extra").is_err());
}

#[test]
fn ignores_convertfrom_stringdata_localization_psd1_files() {
    let localized = "ConvertFrom-StringData @'\nKey1 = Hello\nKey2 = World\n'@\n";
    assert_eq!(
        parse_psd1_manifest("en-US/Strings.psd1", localized).unwrap(),
        None
    );

    let named_param = "convertfrom-stringdata -StringData @\"\nTitle = App\n\"@\n";
    assert_eq!(
        parse_psd1_manifest("fr-FR/Strings.psd1", named_param).unwrap(),
        None
    );
}

#[test]
fn parses_manifest_with_multiline_conditional_root_module() {
    let src = "\
@{
    RootModule = if ($PSEdition -eq 'Core')
    {
        'MyMod.Core.psm1'
    }
    elseif ($IsWindows)
    {
        'MyMod.Win.psm1'
    }
    else
    {
        'MyMod.Desktop.psm1'
    }
    ModuleVersion = '1.2.3'
    RequiredModules = @('Az.Accounts')
}
";
    let parsed = parse_psd1_manifest("MyMod.psd1", src)
        .unwrap()
        .expect("module manifest");
    assert_eq!(parsed.module_name, "MyMod");
    assert_eq!(
        parsed.required_modules,
        vec![ModuleSpec {
            name: "Az.Accounts".to_owned()
        }]
    );
}
