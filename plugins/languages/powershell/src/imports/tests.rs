use codeint_model::language::ImportKind;

use crate::lexer::scan as lex;

use super::scan;

fn scanned_pairs(src: &str) -> Vec<(String, ImportKind)> {
    let lexed = lex(src).unwrap();
    scan(&lexed.tokens, &lexed.requires_directives)
        .runtime
        .into_iter()
        .map(|edge| (edge.specifier, edge.kind))
        .collect()
}

#[test]
fn extracts_dot_sourcing_with_psscriptroot_and_join_path_variants() {
    let src = "\
. .\\alpha.ps1
. ./beta.ps1
. \"$PSScriptRoot\\lib\\gamma.ps1\"
. \"${PSScriptRoot}/lib/delta.ps1\"
. (Join-Path $PSScriptRoot 'eps.ps1')
. (Join-Path (Join-Path $PSScriptRoot 'nested') 'zeta.ps1')
. (Join-Path (Split-Path $PSScriptRoot -Parent) 'shared/eta.ps1')
& \"$PSScriptRoot/child.ps1\"
& git status
";
    assert_eq!(
        scanned_pairs(src),
        vec![
            ("../shared/eta.ps1".to_owned(), ImportKind::Import),
            ("./alpha.ps1".to_owned(), ImportKind::Import),
            ("./beta.ps1".to_owned(), ImportKind::Import),
            ("./child.ps1".to_owned(), ImportKind::Import),
            ("./eps.ps1".to_owned(), ImportKind::Import),
            ("./lib/delta.ps1".to_owned(), ImportKind::Import),
            ("./lib/gamma.ps1".to_owned(), ImportKind::Import),
            ("./nested/zeta.ps1".to_owned(), ImportKind::Import),
        ]
    );
}

#[test]
fn extracts_requires_using_and_import_module_arrays() {
    let src = "\
#Requires -Modules 'Az.Accounts', @{ ModuleName = 'Az.Storage'; ModuleVersion = '4.0' }
using module @{ ModuleName = 'SqlServer'; ModuleVersion = '21.0' }
Import-Module -Name @('ModuleA', 'ModuleB') -MinimumVersion '1.0' -Force
Import-Module -FullyQualifiedName @{ ModuleName = 'ModuleC'; RequiredVersion = '2.0' }
";
    assert_eq!(
        scanned_pairs(src),
        vec![
            ("Az.Accounts".to_owned(), ImportKind::Require),
            ("Az.Storage".to_owned(), ImportKind::Require),
            ("ModuleA".to_owned(), ImportKind::Import),
            ("ModuleB".to_owned(), ImportKind::Import),
            ("ModuleC".to_owned(), ImportKind::Import),
            ("SqlServer".to_owned(), ImportKind::Import),
        ]
    );
}

#[test]
fn detects_dynamic_get_child_item_loader_pattern_only_when_dot_sourced() {
    let loader = "\
$files = Get-ChildItem -Path (Join-Path $PSScriptRoot 'Private') -Filter '*.ps1' -Recurse
foreach ($f in $files) { . $f.FullName }
";
    assert_eq!(
        scanned_pairs(loader),
        vec![("glob:./Private/**/*.ps1".to_owned(), ImportKind::Import)]
    );

    let listing_only = "\
$files = Get-ChildItem -Path \"$PSScriptRoot/Private/*.ps1\"
$files | Format-Table
";
    assert!(scanned_pairs(listing_only).is_empty());
}
