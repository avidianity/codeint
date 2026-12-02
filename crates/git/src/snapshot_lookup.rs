use std::collections::VecDeque;
use std::io::Read;
use std::path::{Path, PathBuf};

use codeint_model::RepoPath;
use gix::index::entry::{Mode, Stage};

use crate::{CommitId, Contents, GitError, Repository, Snapshot};

const MAX_SYMLINK_HOPS: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapshotFileLookup {
    Missing,
    File(Vec<u8>),
    OutsideRepository,
    BrokenSymlink,
    NotAFile,
}

impl Repository {
    pub fn read_working_tree_file_following_symlinks(
        &self,
        path: &RepoPath,
    ) -> Result<SnapshotFileLookup, GitError> {
        let index = self.repository.index_or_empty().map_err(GitError::Walk)?;
        read_working_tree_file(&self.root, &index, path, None)
    }
}

impl Snapshot {
    pub fn read_following_symlinks(&self, path: &RepoPath) -> Result<SnapshotFileLookup, GitError> {
        self.read_path_following_symlinks(path, None)
    }

    pub fn read_following_symlinks_bounded(
        &self,
        path: &RepoPath,
        max_bytes: u64,
    ) -> Result<SnapshotFileLookup, GitError> {
        self.read_path_following_symlinks(path, Some(max_bytes))
    }

    fn read_path_following_symlinks(
        &self,
        path: &RepoPath,
        max_bytes: Option<u64>,
    ) -> Result<SnapshotFileLookup, GitError> {
        match &self.contents {
            Contents::WorkingTree { root, index, .. } => {
                read_working_tree_file(root, index, path, max_bytes)
            }
            Contents::Commit {
                repository, commit, ..
            } => read_commit_file(&repository.to_thread_local(), *commit, path, max_bytes),
        }
    }
}

enum TreeNode<H> {
    Missing,
    File(H),
    Directory,
    Symlink(Option<String>),
    Other,
}

trait PathTree {
    type FileHandle;

    fn inspect(
        &self,
        resolved: &[String],
        segment: &str,
    ) -> Result<TreeNode<Self::FileHandle>, GitError>;
    fn read_file(&self, handle: Self::FileHandle) -> Result<SnapshotFileLookup, GitError>;
}

struct CommitTree<'a> {
    repository: &'a gix::Repository,
    commit: CommitId,
    root_tree: &'a gix::Tree<'a>,
    requested_path: &'a RepoPath,
    max_bytes: Option<u64>,
}

impl CommitTree<'_> {
    fn read_blob(&self, oid: gix::ObjectId) -> Result<Vec<u8>, GitError> {
        let read_error = |source| GitError::ReadBlob {
            path: self.requested_path.clone(),
            commit: self.commit,
            source,
        };
        if let Some(max_bytes) = self.max_bytes {
            let header = self.repository.find_header(oid).map_err(read_error)?;
            enforce_size_limit(self.requested_path, header.size(), max_bytes)?;
        }
        self.repository
            .find_blob(oid)
            .map(|mut blob| blob.take_data())
            .map_err(read_error)
    }
}

impl PathTree for CommitTree<'_> {
    type FileHandle = gix::ObjectId;

    fn inspect(
        &self,
        resolved: &[String],
        segment: &str,
    ) -> Result<TreeNode<gix::ObjectId>, GitError> {
        let Some(entry) = lookup_tree_entry(self.root_tree, resolved, segment, self.commit)? else {
            return Ok(TreeNode::Missing);
        };
        let mode = entry.mode();
        if mode.is_link() {
            let bytes = self.read_blob(entry.object_id())?;
            return Ok(TreeNode::Symlink(
                std::str::from_utf8(&bytes).ok().map(str::to_owned),
            ));
        }
        if mode.is_tree() {
            return Ok(TreeNode::Directory);
        }
        if mode.is_blob() {
            return Ok(TreeNode::File(entry.object_id()));
        }
        Ok(TreeNode::Other)
    }

    fn read_file(&self, oid: gix::ObjectId) -> Result<SnapshotFileLookup, GitError> {
        let bytes = self.read_blob(oid)?;
        Ok(SnapshotFileLookup::File(bytes))
    }
}

struct WorkingTreeFs<'a> {
    root: &'a Path,
    canonical_root: PathBuf,
    index: &'a gix::worktree::Index,
    requested_path: &'a RepoPath,
    max_bytes: Option<u64>,
}

impl WorkingTreeFs<'_> {
    fn join(&self, resolved: &[String], segment: &str) -> PathBuf {
        let mut full = self.root.to_path_buf();
        for part in resolved {
            full.push(part);
        }
        full.push(segment);
        full
    }

    fn is_indexed_submodule(&self, resolved: &[String], segment: &str) -> bool {
        let mut rel = String::new();
        for part in resolved {
            rel.push_str(part);
            rel.push('/');
        }
        rel.push_str(segment);
        self.index
            .entry_by_path_and_stage(rel.as_str().into(), Stage::Unconflicted)
            .is_some_and(|entry| entry.mode == Mode::COMMIT)
    }
}

impl PathTree for WorkingTreeFs<'_> {
    type FileHandle = PathBuf;

    fn inspect(&self, resolved: &[String], segment: &str) -> Result<TreeNode<PathBuf>, GitError> {
        if segment.eq_ignore_ascii_case(".git") || self.is_indexed_submodule(resolved, segment) {
            return Ok(TreeNode::Other);
        }
        let full = self.join(resolved, segment);
        match std::fs::symlink_metadata(&full) {
            Ok(meta) => inspect_disk_metadata(full, meta, self.requested_path),
            Err(error) if is_missing_error(&error) => Ok(TreeNode::Missing),
            Err(source) => Err(read_error(self.requested_path, source)),
        }
    }

    fn read_file(&self, full: PathBuf) -> Result<SnapshotFileLookup, GitError> {
        let canonical = canonicalize_path(&full, self.requested_path)?;
        if !canonical.starts_with(&self.canonical_root) {
            return Ok(SnapshotFileLookup::OutsideRepository);
        }
        let map_read_error = |source| read_error(self.requested_path, source);
        let bytes = match self.max_bytes {
            Some(max_bytes) => {
                let file = std::fs::File::open(canonical).map_err(map_read_error)?;
                enforce_size_limit(
                    self.requested_path,
                    file.metadata().map_err(map_read_error)?.len(),
                    max_bytes,
                )?;
                let mut bytes = Vec::new();
                file.take(max_bytes.saturating_add(1))
                    .read_to_end(&mut bytes)
                    .map_err(map_read_error)?;
                enforce_size_limit(self.requested_path, bytes.len() as u64, max_bytes)?;
                bytes
            }
            None => std::fs::read(canonical).map_err(map_read_error)?,
        };
        Ok(SnapshotFileLookup::File(bytes))
    }
}

fn inspect_disk_metadata(
    full: PathBuf,
    meta: std::fs::Metadata,
    requested_path: &RepoPath,
) -> Result<TreeNode<PathBuf>, GitError> {
    let file_type = meta.file_type();
    if file_type.is_symlink() {
        let target =
            std::fs::read_link(&full).map_err(|source| read_error(requested_path, source))?;
        let normalized = target
            .to_str()
            .map(|raw| normalize_disk_symlink_target(raw, cfg!(windows)));
        return Ok(TreeNode::Symlink(normalized));
    }
    if file_type.is_dir() {
        if is_nested_git_repository(&full, requested_path)? {
            return Ok(TreeNode::Other);
        }
        return Ok(TreeNode::Directory);
    }
    if file_type.is_file() {
        return Ok(TreeNode::File(full));
    }
    Ok(TreeNode::Other)
}

fn is_nested_git_repository(dir: &Path, requested_path: &RepoPath) -> Result<bool, GitError> {
    match std::fs::symlink_metadata(dir.join(".git")) {
        Ok(_) => Ok(true),
        Err(error) if is_missing_error(&error) => Ok(false),
        Err(source) => Err(read_error(requested_path, source)),
    }
}

enum WalkStep {
    Continue,
    Done(SnapshotFileLookup),
}

struct PathWalker<'a, T: PathTree> {
    tree: &'a T,
    pending: VecDeque<String>,
    resolved: Vec<String>,
    symlink_hops: usize,
    symlink_target_remaining: usize,
    require_directory: bool,
}

impl<'a, T: PathTree> PathWalker<'a, T> {
    fn new(tree: &'a T, requested_path: &RepoPath) -> Self {
        Self {
            tree,
            pending: requested_path
                .as_str()
                .split('/')
                .map(str::to_owned)
                .collect(),
            resolved: Vec::new(),
            symlink_hops: 0,
            symlink_target_remaining: 0,
            require_directory: false,
        }
    }

    fn walk(&mut self) -> Result<SnapshotFileLookup, GitError> {
        while let Some(segment) = self.pending.pop_front() {
            let from_symlink = self.symlink_target_remaining > 0;
            self.symlink_target_remaining = self.symlink_target_remaining.saturating_sub(1);
            if let WalkStep::Done(outcome) = self.step(segment, from_symlink)? {
                return Ok(outcome);
            }
        }
        Ok(SnapshotFileLookup::NotAFile)
    }

    fn step(&mut self, segment: String, from_symlink: bool) -> Result<WalkStep, GitError> {
        if segment.is_empty() || segment == "." {
            return Ok(WalkStep::Continue);
        }
        if segment == ".." {
            return Ok(self.step_parent());
        }
        let node = self.tree.inspect(&self.resolved, &segment)?;
        self.step_node(node, segment, from_symlink)
    }

    fn step_parent(&mut self) -> WalkStep {
        if self.resolved.pop().is_none() {
            return WalkStep::Done(SnapshotFileLookup::OutsideRepository);
        }
        WalkStep::Continue
    }

    fn step_node(
        &mut self,
        node: TreeNode<T::FileHandle>,
        segment: String,
        from_symlink: bool,
    ) -> Result<WalkStep, GitError> {
        match node {
            TreeNode::Missing => Ok(WalkStep::Done(missing_outcome(from_symlink))),
            TreeNode::Symlink(target) => Ok(self.expand_symlink(target)),
            TreeNode::Directory => Ok(self.step_directory(segment)),
            TreeNode::File(handle) => self.step_file(handle, from_symlink),
            TreeNode::Other => Ok(WalkStep::Done(SnapshotFileLookup::NotAFile)),
        }
    }

    fn step_directory(&mut self, segment: String) -> WalkStep {
        self.resolved.push(segment);
        if self.pending.is_empty() {
            return WalkStep::Done(SnapshotFileLookup::NotAFile);
        }
        WalkStep::Continue
    }

    fn step_file(&self, handle: T::FileHandle, from_symlink: bool) -> Result<WalkStep, GitError> {
        if !self.pending.is_empty() {
            return Ok(WalkStep::Done(missing_outcome(from_symlink)));
        }
        if self.require_directory {
            return Ok(WalkStep::Done(SnapshotFileLookup::BrokenSymlink));
        }
        let outcome = self.tree.read_file(handle)?;
        Ok(WalkStep::Done(outcome))
    }

    fn expand_symlink(&mut self, target: Option<String>) -> WalkStep {
        self.symlink_hops += 1;
        if self.symlink_hops > MAX_SYMLINK_HOPS {
            return WalkStep::Done(SnapshotFileLookup::BrokenSymlink);
        }
        let Some(target) = target else {
            return WalkStep::Done(SnapshotFileLookup::BrokenSymlink);
        };
        self.enqueue_symlink_target(&target)
    }

    fn enqueue_symlink_target(&mut self, target: &str) -> WalkStep {
        if target.is_empty() {
            return WalkStep::Done(SnapshotFileLookup::BrokenSymlink);
        }
        if is_absolute_target(target) {
            return WalkStep::Done(SnapshotFileLookup::OutsideRepository);
        }
        let target_segments = split_relative_segments(target);
        if target_segments.is_empty() {
            return self.step_self_target();
        }
        if target_requires_directory(target) && self.pending.is_empty() {
            self.require_directory = true;
        }
        self.symlink_target_remaining += target_segments.len();
        for piece in target_segments.into_iter().rev() {
            self.pending.push_front(piece);
        }
        WalkStep::Continue
    }

    fn step_self_target(&self) -> WalkStep {
        if self.pending.is_empty() {
            return WalkStep::Done(SnapshotFileLookup::NotAFile);
        }
        WalkStep::Continue
    }
}

fn missing_outcome(from_symlink: bool) -> SnapshotFileLookup {
    if from_symlink {
        SnapshotFileLookup::BrokenSymlink
    } else {
        SnapshotFileLookup::Missing
    }
}

fn target_requires_directory(target: &str) -> bool {
    target.ends_with('/')
        || target == "."
        || target.ends_with("/.")
        || target == ".."
        || target.ends_with("/..")
}

fn split_relative_segments(target: &str) -> Vec<String> {
    target
        .split('/')
        .filter(|piece| !piece.is_empty() && *piece != ".")
        .map(str::to_owned)
        .collect()
}

fn read_commit_file(
    repository: &gix::Repository,
    commit: CommitId,
    path: &RepoPath,
    max_bytes: Option<u64>,
) -> Result<SnapshotFileLookup, GitError> {
    let root_tree = repository
        .find_commit(commit.0)
        .and_then(|found| found.tree())
        .map_err(|source| GitError::CommitTree { commit, source })?;
    let tree = CommitTree {
        repository,
        commit,
        root_tree: &root_tree,
        requested_path: path,
        max_bytes,
    };
    PathWalker::new(&tree, path).walk()
}

fn read_working_tree_file(
    root: &Path,
    index: &gix::worktree::Index,
    path: &RepoPath,
    max_bytes: Option<u64>,
) -> Result<SnapshotFileLookup, GitError> {
    let canonical_root = canonicalize_path(root, path)?;
    let tree = WorkingTreeFs {
        root,
        canonical_root,
        index,
        requested_path: path,
        max_bytes,
    };
    PathWalker::new(&tree, path).walk()
}

fn lookup_tree_entry<'repo>(
    root_tree: &gix::Tree<'repo>,
    resolved: &[String],
    segment: &str,
    commit: CommitId,
) -> Result<Option<gix::object::tree::Entry<'repo>>, GitError> {
    let components = resolved
        .iter()
        .map(String::as_bytes)
        .chain(std::iter::once(segment.as_bytes()));
    root_tree
        .lookup_entry(components)
        .map_err(|source| GitError::CommitTree { commit, source })
}

fn enforce_size_limit(path: &RepoPath, size_bytes: u64, max_bytes: u64) -> Result<(), GitError> {
    if size_bytes > max_bytes {
        return Err(GitError::FileTooLarge {
            path: path.clone(),
            size_bytes,
            max_bytes,
        });
    }
    Ok(())
}

fn is_absolute_target(target: &str) -> bool {
    let bytes = target.as_bytes();
    target.starts_with('/')
        || target.starts_with('\\')
        || (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
}

fn canonicalize_path(target: &Path, path: &RepoPath) -> Result<PathBuf, GitError> {
    std::fs::canonicalize(target).map_err(|source| read_error(path, source))
}

fn read_error(path: &RepoPath, source: std::io::Error) -> GitError {
    GitError::Read {
        path: path.clone(),
        source,
    }
}

pub(crate) fn normalize_disk_symlink_target(target: &str, windows_separators: bool) -> String {
    if windows_separators {
        target.replace('\\', "/")
    } else {
        target.to_owned()
    }
}

fn is_missing_error(error: &std::io::Error) -> bool {
    matches!(
        error.kind(),
        std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
    )
}
