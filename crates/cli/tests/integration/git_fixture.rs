use std::collections::BTreeSet;
use std::fs;
use std::process::Command;

use crate::common::{REPOSITORY_ENVIRONMENT, fixture_git, git_head_sha, init_git_repo};

#[test]
fn fixture_isolation_covers_the_installed_gits_repository_variables() {
    let dir = tempfile::tempdir().expect("create fixture directory");
    let output = fixture_git(dir.path())
        .args(["rev-parse", "--local-env-vars"])
        .output()
        .expect("list repository-local Git variables");
    assert!(output.status.success());
    let names = String::from_utf8(output.stdout).expect("Git variable names are UTF-8");
    let isolated: BTreeSet<_> = REPOSITORY_ENVIRONMENT.iter().copied().collect();
    for name in names.lines() {
        assert!(isolated.contains(name), "fixture must isolate {name}");
    }
}

#[test]
fn fixture_commits_ignore_the_callers_git_environment() {
    let caller = init_git_repo(&[("outside.txt", "caller")]);
    let original_head = git_head_sha(caller.path());
    let git_dir = caller.path().join(".git");
    let alternate_index = git_dir.join("next-index.lock");
    assert_test_passes(test_command("file_size_diff::a_file_growing_from_720_to_1248_source_lines_fails_diff_under_a_limit_of_800")
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", "core.bare")
        .env("GIT_CONFIG_VALUE_0", "true")
        .env("GIT_DIR", &git_dir)
        .env("GIT_INDEX_FILE", &alternate_index)
        .env("GIT_WORK_TREE", caller.path())
        .env("GIT_OBJECT_DIRECTORY", git_dir.join("objects")));
    assert!(!alternate_index.exists());
    assert_eq!(git_head_sha(caller.path()), original_head);
}

#[test]
fn fixture_commit_contains_the_supplied_file() {
    let fixture = init_git_repo(&[("tracked.txt", "fixture contents"), ("other.txt", "other")]);
    let output = fixture_git(fixture.path())
        .args(["show", "HEAD:tracked.txt"])
        .output()
        .expect("read file from fixture commit");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, b"fixture contents");
}

#[test]
fn global_ignore_files_cannot_exclude_a_fixture_file() {
    let home = tempfile::tempdir().expect("create caller home");
    let xdg = home.path().join("custom-config");
    for config in [&xdg, &home.path().join(".config")] {
        let git = config.join("git");
        fs::create_dir_all(&git).expect("create caller Git config folder");
        fs::write(git.join("ignore"), "tracked.txt\nnext.ts\n")
            .expect("write caller global ignore");
    }
    for test in [
        "git_fixture::fixture_commit_contains_the_supplied_file",
        "check::files_git_ignores_are_not_measured_and_untracked_files_are",
    ] {
        assert_test_passes(
            test_command(test)
                .env("HOME", home.path())
                .env("XDG_CONFIG_HOME", &xdg),
        );
        assert_test_passes(
            test_command(test)
                .env("HOME", home.path())
                .env_remove("XDG_CONFIG_HOME"),
        );
    }
}

#[cfg(unix)]
#[test]
fn staged_launcher_measures_a_file_ignored_by_the_callers_global_rules() {
    let repo = init_git_repo(&[("README.md", "fixture")]);
    fs::write(repo.path().join("next.ts"), "export const next = 1;\n").unwrap();
    let caller = tempfile::tempdir().unwrap();
    let config = caller.path().join("git");
    fs::create_dir(&config).unwrap();
    fs::write(config.join("ignore"), "next.ts\n").unwrap();
    let (_directory, launcher) = crate::common::isolated_codeint_launcher();
    let output = Command::new(launcher)
        .arg("check")
        .current_dir(repo.path())
        .env("XDG_CONFIG_HOME", caller.path())
        .output()
        .expect("run staged CLI");
    assert!(output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .any(|line| line == "files: 1"),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
}

fn test_command(test: &str) -> Command {
    let mut command = Command::new(std::env::current_exe().expect("locate test executable"));
    command.args(["--exact", test]);
    command
}

fn assert_test_passes(command: &mut Command) {
    let output = command.output().expect("run fixture test as a child");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "{stdout}"
    );
}
