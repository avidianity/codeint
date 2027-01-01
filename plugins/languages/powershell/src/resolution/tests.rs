use codeint_model::language::{ImportRequest, Resolution};
use codeint_model::{Manifest, RepoPath};

use super::resolve_imports;

fn rp(path: &str) -> RepoPath {
    RepoPath::new(path).unwrap()
}

#[test]
fn resolves_module_directories_absolute_paths_and_empty_globs() {
    let paths = vec![
        rp("scripts/Run.ps1"),
        rp("modules/Alpha/Alpha.psd1"),
        rp("modules/Alpha/Alpha.psm1"),
        rp("modules/Standalone/Standalone.psm1"),
    ];
    let manifests = vec![Manifest {
        path: "modules/Alpha/Alpha.psd1".to_owned(),
        text: "@{ RootModule = 'Alpha.psm1'; ModuleVersion = '1.0' }\n".to_owned(),
    }];
    let requests = vec![
        ImportRequest::new("scripts/Run.ps1", "../modules/Alpha"),
        ImportRequest::new("scripts/Run.ps1", "Standalone"),
        ImportRequest::new("scripts/Run.ps1", "C:/Absolute/Mod.psm1"),
        ImportRequest::new("scripts/Run.ps1", "glob:./Empty/*.ps1"),
    ];
    let resolved = resolve_imports(&paths, &manifests, &requests, &[]);
    assert_eq!(
        resolved[0],
        Resolution::Resolved(vec!["modules/Alpha/Alpha.psm1".to_owned()])
    );
    assert_eq!(
        resolved[1],
        Resolution::Resolved(vec!["modules/Standalone/Standalone.psm1".to_owned()])
    );
    assert!(matches!(resolved[2], Resolution::Unresolved(_)));
    assert_eq!(resolved[3], Resolution::Builtin);
}
