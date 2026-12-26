use std::fs;
use std::path::Path;
use std::process::Command;

pub(crate) fn write_repo_file(root: &Path, relative: &str, content: &str) {
    let full = root.join(relative);
    fs::create_dir_all(full.parent().expect("parent folder")).expect("create parent");
    fs::write(&full, content).expect("write file");
}

pub(crate) const REPOSITORY_ENVIRONMENT: &[&str] = &[
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_COMMON_DIR",
    "GIT_CONFIG",
    "GIT_CONFIG_COUNT",
    "GIT_CONFIG_PARAMETERS",
    "GIT_DIR",
    "GIT_GRAFT_FILE",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_NO_REPLACE_OBJECTS",
    "GIT_OBJECT_DIRECTORY",
    "GIT_PREFIX",
    "GIT_REPLACE_REF_BASE",
    "GIT_SHALLOW_FILE",
    "GIT_WORK_TREE",
];

pub(crate) fn isolate_git_environment(command: &mut Command, home: &Path) {
    for name in REPOSITORY_ENVIRONMENT {
        command.env_remove(name);
    }
    command
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_ATTR_NOSYSTEM", "1");
}

pub(crate) fn fixture_git(dir: &Path) -> Command {
    let mut command = Command::new("git");
    command.current_dir(dir);
    isolate_git_environment(&mut command, &dir.join(".git"));
    command
}

pub(crate) fn run_git(dir: &Path, args: &[&str]) {
    let output = fixture_git(dir)
        .args(["-c", "maintenance.auto=false"])
        .args(args)
        .env("GIT_AUTHOR_NAME", "Test")
        .env("GIT_AUTHOR_EMAIL", "test@example.com")
        .env("GIT_COMMITTER_NAME", "Test")
        .env("GIT_COMMITTER_EMAIL", "test@example.com")
        .output()
        .expect("run git");
    assert!(
        output.status.success(),
        "git {args:?} failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

pub(crate) fn commit_all(dir: &Path, message: &str) {
    run_git(dir, &["add", "-A"]);
    run_git(dir, &["commit", "-q", "-m", message]);
}

pub(crate) fn init_main(dir: &Path) -> gix::Repository {
    gix::ThreadSafeRepository::init_opts(
        dir,
        gix::create::Kind::WithWorktree,
        Default::default(),
        gix::open::Options::isolated().config_overrides([
            "init.defaultBranch=main",
            "user.name=Test",
            "user.email=test@example.com",
        ]),
    )
    .expect("initialize fixture repository")
    .into()
}

pub(crate) fn init_git_repo(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("create fixture directory");
    let repo = init_main(dir.path());
    super::write_repo_files(dir.path(), files);
    run_git(dir.path(), &["add", "-A"]);
    let index = repo.index().expect("read staged fixture files");
    assert!(
        !index.entries().is_empty(),
        "fixture commit needs staged files"
    );
    let mut tree = repo.empty_tree().edit().expect("edit fixture tree");
    for entry in index.entries() {
        let kind = entry
            .mode
            .to_tree_entry_mode()
            .expect("valid staged file mode")
            .kind();
        tree.upsert(entry.path(&index), kind, entry.id)
            .expect("add staged file to fixture tree");
    }
    let tree_id = tree.write().expect("write fixture tree");
    repo.commit("HEAD", "initial\n", tree_id, None::<gix::ObjectId>)
        .expect("commit fixture tree");
    dir
}
