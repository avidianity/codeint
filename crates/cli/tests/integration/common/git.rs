use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::process::Command;

use rayon::prelude::*;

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

fn can_stage_in_process(files: &[(&str, &str)]) -> bool {
    !files.is_empty()
        && files.iter().all(|(path, _)| {
            !path.is_empty()
                && !path.starts_with('/')
                && !path.ends_with('/')
                && !path.contains('\\')
                && !path.split('/').any(|part| {
                    matches!(
                        part,
                        "" | "." | ".." | ".git" | ".gitignore" | ".gitattributes" | ".gitmodules"
                    )
                })
        })
}

fn write_blobs_dedup(repo: &gix::Repository, files: &[(&str, &str)]) -> Vec<gix::ObjectId> {
    let mut unique: Vec<&[u8]> = Vec::new();
    let mut index_by_bytes: HashMap<&[u8], usize> = HashMap::new();
    let mut file_to_unique: Vec<usize> = Vec::with_capacity(files.len());
    for (_, content) in files {
        let bytes = content.as_bytes();
        let slot = match index_by_bytes.get(bytes) {
            Some(&existing) => existing,
            None => {
                let next = unique.len();
                index_by_bytes.insert(bytes, next);
                unique.push(bytes);
                next
            }
        };
        file_to_unique.push(slot);
    }
    let unique_ids: Vec<gix::ObjectId> = if unique.len() >= 128 {
        let shared = repo.clone().into_sync();
        unique
            .par_iter()
            .map_init(
                || shared.to_thread_local(),
                |local_repo, bytes| {
                    local_repo
                        .write_blob(*bytes)
                        .expect("write fixture blob")
                        .detach()
                },
            )
            .collect()
    } else {
        unique
            .iter()
            .map(|bytes| {
                repo.write_blob(*bytes)
                    .expect("write fixture blob")
                    .detach()
            })
            .collect()
    };
    file_to_unique
        .into_iter()
        .map(|slot| unique_ids[slot])
        .collect()
}

fn write_working_tree_files(root: &Path, files: &[(&str, &str)]) {
    let mut parents = HashSet::new();
    for (relative, _) in files {
        let full = root.join(relative);
        if let Some(parent) = full.parent()
            && parents.insert(parent.to_path_buf())
        {
            fs::create_dir_all(parent).expect("create parent");
        }
    }
    if files.len() >= 128 {
        files.par_iter().for_each(|(relative, content)| {
            fs::write(root.join(relative), content).expect("write file");
        });
    } else {
        for (relative, content) in files {
            fs::write(root.join(relative), content).expect("write file");
        }
    }
}

pub(crate) fn init_git_repo_with_working_tree(
    committed: &[(&str, &str)],
    working: &[(&str, &str)],
) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("create fixture directory");
    let repo = init_main(dir.path());
    assert!(
        can_stage_in_process(committed),
        "in-process working-tree fixture requires plain tracked paths"
    );
    let blob_ids = write_blobs_dedup(&repo, committed);
    let mut tree = repo.empty_tree().edit().expect("edit fixture tree");
    for ((path, _), blob_id) in committed.iter().zip(blob_ids) {
        tree.upsert(*path, gix::objs::tree::EntryKind::Blob, blob_id)
            .expect("add staged file to fixture tree");
    }
    let tree_id = tree.write().expect("write fixture tree");
    repo.commit("HEAD", "initial\n", tree_id, None::<gix::ObjectId>)
        .expect("commit fixture tree");
    let mut index = repo
        .index_from_tree(&tree_id)
        .expect("build fixture index from tree");
    index
        .write(Default::default())
        .expect("write fixture index");
    write_working_tree_files(dir.path(), working);
    dir
}

pub(crate) fn init_git_repo(files: &[(&str, &str)]) -> tempfile::TempDir {
    if can_stage_in_process(files) {
        return init_git_repo_with_working_tree(files, files);
    }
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
