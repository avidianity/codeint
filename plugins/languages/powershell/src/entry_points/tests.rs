use codeint_model::{Manifest, RepoPath};

use super::discover;

#[test]
fn root_manifest_governs_root_modules_and_excludes_unlisted_siblings() {
    let paths: Vec<RepoPath> = [
        "MyMod.psd1",
        "MyMod.psm1",
        "UnusedSibling.psm1",
        "Bootstrap.ps1",
    ]
    .into_iter()
    .map(|path| RepoPath::new(path).unwrap())
    .collect();
    let manifests = [Manifest {
        path: "MyMod.psd1".to_owned(),
        text: "@{ RootModule = 'MyMod.psm1'; ScriptsToProcess = @('Bootstrap.ps1') }\n".to_owned(),
    }];
    assert_eq!(
        discover(&paths, &manifests),
        vec!["Bootstrap.ps1", "MyMod.psm1"]
    );
}
