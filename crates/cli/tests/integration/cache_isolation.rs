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

#[test]
fn only_the_shared_helpers_name_the_codeint_binary() {
    let binary_variable = concat!("CARGO_BIN_EXE_", "codeint\")");
    let integration = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/integration");
    let shared_helpers = integration.join("common/mod.rs");
    let mut pending = vec![integration];
    let mut offenders = Vec::new();
    while let Some(folder) = pending.pop() {
        for entry in fs::read_dir(&folder).expect("read test folder") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs")
                && path != shared_helpers
                && fs::read_to_string(&path)
                    .expect("read test source")
                    .contains(binary_variable)
            {
                offenders.push(path);
            }
        }
    }

    assert_eq!(
        offenders,
        Vec::<std::path::PathBuf>::new(),
        "spawn codeint through crate::common::codeint_command or isolate_codeint_cache"
    );
}
