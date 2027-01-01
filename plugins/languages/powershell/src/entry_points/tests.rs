use codeint_model::{Manifest, RepoPath};

use super::discover;

fn rp(path: &str) -> RepoPath {
    RepoPath::new(path).unwrap()
}

#[test]
fn root_manifest_governs_root_modules_and_excludes_unlisted_siblings() {
    let paths = vec![
        rp("MyMod.psd1"),
        rp("MyMod.psm1"),
        rp("UnusedSibling.psm1"),
        rp("Bootstrap.ps1"),
    ];
    let manifests = vec![Manifest {
        path: "MyMod.psd1".to_owned(),
        text: "@{ RootModule = 'MyMod.psm1'; ScriptsToProcess = @('Bootstrap.ps1') }\n".to_owned(),
    }];
    assert_eq!(
        discover(&paths, &manifests),
        vec!["Bootstrap.ps1", "MyMod.psm1"]
    );
}
