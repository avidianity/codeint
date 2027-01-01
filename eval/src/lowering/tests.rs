use std::fs;
use std::process::Command;

use super::{LoweredOutcome, has_extension, lower_language_files};

#[test]
fn has_extension_matches_case_insensitively_without_matching_directory_dots() {
    let ps = vec!["ps1".to_owned(), "psm1".to_owned()];
    let batch = vec!["bat".to_owned(), "cmd".to_owned()];
    let rust = vec!["rs".to_owned()];
    let ts = vec!["ts".to_owned()];

    assert!(has_extension("scripts/Deploy.PS1", &ps));
    assert!(has_extension("modules/Util.PsM1", &ps));
    assert!(has_extension("scripts/BUILD.BAT", &batch));
    assert!(has_extension("scripts/Run.CMD", &batch));
    assert!(has_extension("src/Lib.RS", &rust));
    assert!(has_extension("src/App.TS", &ts));
    assert!(!has_extension("dir.rs/README", &rust));
    assert!(!has_extension(".rs", &rust));
}

#[test]
fn lower_language_files_measures_uppercase_extensions_preserving_original_path() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    fs::create_dir_all(root.join("src")).expect("create src");
    fs::write(
        root.join("src/Lib.RS"),
        "pub fn answer() -> i32 {\n    42\n}\n",
    )
    .expect("write rust file");
    fs::write(
        root.join("src/App.TS"),
        "export function answer(): number {\n  return 42;\n}\n",
    )
    .expect("write ts file");

    for args in [
        &["init", "--quiet"][..],
        &["add", "--all"][..],
        &[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit",
            "--quiet",
            "-m",
            "init",
        ][..],
    ] {
        let status = Command::new("git")
            .args(args)
            .current_dir(root)
            .status()
            .expect("run git");
        assert!(status.success(), "git {args:?} failed");
    }

    let rust_files = lower_language_files(root, "rust", None).expect("lower rust");
    assert_eq!(rust_files.len(), 1);
    assert_eq!(rust_files[0].path, "src/Lib.RS");
    assert!(matches!(
        rust_files[0].outcome,
        LoweredOutcome::Measured { .. }
    ));

    let ts_files =
        lower_language_files(root, "typescript-javascript", None).expect("lower typescript");
    assert_eq!(ts_files.len(), 1);
    assert_eq!(ts_files[0].path, "src/App.TS");
    assert!(matches!(
        ts_files[0].outcome,
        LoweredOutcome::Measured { .. }
    ));
}
