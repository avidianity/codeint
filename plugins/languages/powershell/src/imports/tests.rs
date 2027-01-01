use codeint_model::language::ImportKind::{Import, Require};

use crate::lexer::scan as lex;

use super::scan;

type ImportCase<'a> = (
    &'a str,
    &'a str,
    &'a [(&'a str, codeint_model::language::ImportKind)],
);

#[test]
fn extracts_dot_sourcing_requires_using_and_dynamic_loaders() {
    let cases: &[ImportCase<'_>] = &[
        (
            "dot_sourcing_and_join_path",
            "\
. .\\alpha.ps1
. ./beta.ps1
. \"$PSScriptRoot\\lib\\gamma.ps1\"
. \"${PSScriptRoot}/lib/delta.ps1\"
. (Join-Path $PSScriptRoot 'eps.ps1')
. (Join-Path (Join-Path $PSScriptRoot 'nested') 'zeta.ps1')
. (Join-Path (Split-Path $PSScriptRoot -Parent) 'shared/eta.ps1')
& \"$PSScriptRoot/child.ps1\"
& git status
",
            &[
                ("../shared/eta.ps1", Import),
                ("./alpha.ps1", Import),
                ("./beta.ps1", Import),
                ("./child.ps1", Import),
                ("./eps.ps1", Import),
                ("./lib/delta.ps1", Import),
                ("./lib/gamma.ps1", Import),
                ("./nested/zeta.ps1", Import),
            ],
        ),
        (
            "requires_using_and_import_module",
            "\
#Requires -Modules 'Az.Accounts', @{ ModuleName = 'Az.Storage'; ModuleVersion = '4.0' }
using module @{ ModuleName = 'SqlServer'; ModuleVersion = '21.0' }
Import-Module -Name @('ModuleA', 'ModuleB') -MinimumVersion '1.0' -Force
Import-Module -FullyQualifiedName @{ ModuleName = 'ModuleC'; RequiredVersion = '2.0' }
",
            &[
                ("Az.Accounts", Require),
                ("Az.Storage", Require),
                ("ModuleA", Import),
                ("ModuleB", Import),
                ("ModuleC", Import),
                ("SqlServer", Import),
            ],
        ),
        (
            "dynamic_loader_dot_sourced",
            "\
$files = Get-ChildItem -Path (Join-Path $PSScriptRoot 'Private') -Filter '*.ps1' -Recurse
foreach ($f in $files) { . $f.FullName }
",
            &[("glob:./Private/**/*.ps1", Import)],
        ),
        (
            "dynamic_listing_without_dot_source",
            "\
$files = Get-ChildItem -Path \"$PSScriptRoot/Private/*.ps1\"
$files | Format-Table
",
            &[],
        ),
        (
            "unquoted_psscriptroot_paths",
            "\
. $PSScriptRoot\\Utils.ps1
. $PSScriptRoot\\CheckRequirements.ps1 > $null
. $PSScriptRoot/Get-Planet.ps1
Import-Module $PSScriptRoot/Helper.psm1
Import-Module $PSScriptRoot\\p.psm1 -DisableNameChecking
Import-Module $PSScriptRoot\\..\\bin\\Pester.psd1
Import-Module -Name $PSScriptRoot/Named.psm1
& $PSScriptRoot\\child.ps1
. ${PSScriptRoot}\\Braced.ps1
. $PSScriptRoot\\$dynamic.ps1
",
            &[
                ("./../bin/Pester.psd1", Import),
                ("./Braced.ps1", Import),
                ("./CheckRequirements.ps1", Import),
                ("./Get-Planet.ps1", Import),
                ("./Helper.psm1", Import),
                ("./Named.psm1", Import),
                ("./Utils.ps1", Import),
                ("./child.ps1", Import),
                ("./p.psm1", Import),
            ],
        ),
    ];
    for &(label, src, expected) in cases {
        let lexed = lex(src).unwrap();
        let scanned = scan(&lexed.tokens, &lexed.requires_directives).runtime;
        assert!(
            scanned
                .iter()
                .map(|edge| (edge.specifier.as_str(), edge.kind))
                .eq(expected.iter().copied()),
            "case {label} mismatch: got {scanned:?}"
        );
    }
}

#[test]
fn handles_trailing_colon_flag_at_eof_without_panicking() {
    for src in [
        "Import-Module Foo -Force:",
        "Import-Module Foo -Prefix:",
        "Import-Module Foo -Force: # note",
    ] {
        let lexed = lex(src).unwrap();
        let scanned = scan(&lexed.tokens, &lexed.requires_directives).runtime;
        let actual: Vec<(&str, codeint_model::language::ImportKind)> = scanned
            .iter()
            .map(|edge| (edge.specifier.as_str(), edge.kind))
            .collect();
        assert_eq!(actual, vec![("Foo", Import)], "input: {src}");
    }
}
