use std::fs;
use std::process::Command;

use tempfile::TempDir;

use crate::common::{codeint_command, init_git_repo};

fn assert_diff_leaves_the_user_home_empty(mut command: Command) {
    let user_home = TempDir::new().expect("user home");
    let repo = init_git_repo(&[(
        "src/app.ts",
        "export function total(a: number, b: number) {\n  return a + b;\n}\n",
    )]);

    let output = command
        .args(["diff", "HEAD", "--format", "json"])
        .current_dir(repo.path())
        .env("HOME", user_home.path())
        .env("XDG_CACHE_HOME", user_home.path().join(".cache"))
        .env("LOCALAPPDATA", user_home.path())
        .output()
        .expect("run codeint diff");

    assert!(output.status.success(), "{output:?}");
    let written: Vec<_> = fs::read_dir(user_home.path())
        .expect("read user home")
        .map(|entry| entry.expect("entry").path())
        .collect();
    assert_eq!(written, Vec::<std::path::PathBuf>::new());
}

#[test]
fn codeint_run_by_the_shared_command_never_writes_to_the_user_cache_folder() {
    assert_diff_leaves_the_user_home_empty(codeint_command());
}

#[cfg(unix)]
#[test]
fn codeint_run_through_the_staged_launcher_never_writes_to_the_user_cache_folder() {
    let (_folder, launcher) = crate::common::isolated_codeint_launcher();
    let mut command = Command::new(launcher);
    command.env_remove("CODEINT_CACHE_DIR");

    assert_diff_leaves_the_user_home_empty(command);
}

fn integration_sources() -> Vec<std::path::PathBuf> {
    let mut pending =
        vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/integration")];
    let mut sources = Vec::new();
    while let Some(folder) = pending.pop() {
        for entry in fs::read_dir(&folder).expect("read test folder") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                sources.push(path);
            }
        }
    }
    sources
}

fn sources_naming_any_of(forbidden: &[&str], allowed: &[&str]) -> Vec<std::path::PathBuf> {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/integration");
    let allowed: Vec<_> = allowed.iter().map(|name| folder.join(name)).collect();
    integration_sources()
        .into_iter()
        .filter(|path| !allowed.contains(path))
        .filter(|path| {
            let source = fs::read_to_string(path).expect("read test source");
            forbidden.iter().any(|text| source.contains(text))
        })
        .collect()
}

#[test]
fn only_the_shared_helpers_can_reach_the_real_codeint_binary_path() {
    let offenders = sources_naming_any_of(
        &[
            concat!("CARGO_BIN", "_EXE_"),
            concat!("codeint", "_binary("),
        ],
        &["common/mod.rs"],
    );

    assert_eq!(
        offenders,
        Vec::<std::path::PathBuf>::new(),
        "run codeint through crate::common::codeint_command or isolate_codeint_cache, and hand a codeint path to another program only through crate::common::isolated_codeint_launcher"
    );
}

#[test]
fn only_the_isolated_or_packaging_tests_place_a_real_codeint_copy() {
    let mut offenders = sources_naming_any_of(
        &[
            concat!("place_codeint", "_executable"),
            concat!("try_hard_link", "_codeint"),
        ],
        &["common/mod.rs", "update.rs", "install_windows.rs"],
    );
    offenders.extend(sources_naming_any_of(
        &[concat!("stage_codeint", "_for_packaging")],
        &[
            "common/mod.rs",
            "action.rs",
            "install.rs",
            "npm_packages.rs",
        ],
    ));

    assert_eq!(
        offenders,
        Vec::<std::path::PathBuf>::new(),
        "a real codeint copy runs outside the test cache folder; hand another program crate::common::isolated_codeint_launcher instead"
    );
}

#[test]
fn the_real_codeint_binary_path_stays_private_to_the_shared_helpers() {
    let shared_helpers = fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/integration/common/mod.rs"),
    )
    .expect("read shared helpers");
    let public = concat!("pub(crate) fn ", "codeint", "_binary(");

    assert!(
        !shared_helpers.contains(public),
        "keep codeint_binary private so no test hands the bare binary to another program"
    );
}
