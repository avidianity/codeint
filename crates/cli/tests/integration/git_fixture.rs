use std::process::Command;

use crate::common::{git_head_sha, init_git_repo};

#[test]
fn fixture_commits_ignore_the_callers_git_environment() {
    let caller = init_git_repo(&[("outside.txt", "caller")]);
    let original_head = git_head_sha(caller.path());
    let git_dir = caller.path().join(".git");
    let alternate_index = git_dir.join("next-index.lock");
    let output = Command::new(std::env::current_exe().expect("locate test executable"))
        .args([
            "--exact",
            "file_size_diff::a_file_growing_from_720_to_1248_source_lines_fails_diff_under_a_limit_of_800",
        ])
        .env("GIT_DIR", &git_dir)
        .env("GIT_INDEX_FILE", &alternate_index)
        .env("GIT_WORK_TREE", caller.path())
        .env("GIT_OBJECT_DIRECTORY", git_dir.join("objects"))
        .output()
        .expect("run fixture construction inside a Git hook environment");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "{stdout}"
    );
    assert!(!alternate_index.exists());
    assert_eq!(git_head_sha(caller.path()), original_head);
}
