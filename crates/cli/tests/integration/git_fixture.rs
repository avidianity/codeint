use std::fs;
use std::process::Command;

use crate::common::{fixture_git, git_head_sha, init_git_repo};

#[test]
fn fixture_commits_ignore_the_callers_git_environment() {
    let caller = init_git_repo(&[("outside.txt", "caller")]);
    let original_head = git_head_sha(caller.path());
    let git_dir = caller.path().join(".git");
    let alternate_index = git_dir.join("next-index.lock");
    assert_test_passes(test_command("file_size_diff::a_file_growing_from_720_to_1248_source_lines_fails_diff_under_a_limit_of_800")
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
        fs::write(git.join("ignore"), "tracked.txt\n").expect("write caller global ignore");
    }
    let test = "git_fixture::fixture_commit_contains_the_supplied_file";
    assert_test_passes(
        test_command(test)
            .env("HOME", home.path())
            .env("XDG_CONFIG_HOME", xdg),
    );
    assert_test_passes(
        test_command(test)
            .env("HOME", home.path())
            .env_remove("XDG_CONFIG_HOME"),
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
