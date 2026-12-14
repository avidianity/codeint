use std::collections::{BTreeMap, VecDeque};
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SymlinkIssueKind {
    OutsideRepository,
    Broken,
    Loop,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SymlinkDiagnostic {
    pub path: RepoPath,
    pub kind: SymlinkIssueKind,
}

#[derive(Default)]
pub(crate) struct ResolvedSymlinks {
    pub(crate) aliases: BTreeMap<RepoPath, RepoPath>,
    pub(crate) diagnostics: Vec<SymlinkDiagnostic>,
}

impl Repository {
    pub fn read_working_tree_file_following_symlinks(
        &self,
        path: &RepoPath,
    ) -> Result<SnapshotFileLookup, GitError> {
        let index = self.repository.index_or_empty().map_err(GitError::Walk)?;
        read_working_tree_file(&self.root, &index, path)
    }

    pub fn read_commit_file_following_symlinks_bounded(
        &self,
        commit: CommitId,
        path: &RepoPath,
        max_bytes: u64,
    ) -> Result<SnapshotFileLookup, GitError> {
        read_commit_file(&self.repository, commit, path, Some(max_bytes))
    }
}

impl Snapshot {
    pub fn read_following_symlinks(&self, path: &RepoPath) -> Result<SnapshotFileLookup, GitError> {
        match &self.contents {
            Contents::WorkingTree { root, index, .. } => read_working_tree_file(root, index, path),
            Contents::Commit {
                repository, commit, ..
            } => read_commit_file(&repository.to_thread_local(), *commit, path, None),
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
    fn is_file_contained(&self, handle: &Self::FileHandle) -> Result<bool, GitError>;
    fn is_directory_contained(&self, resolved: &[String]) -> Result<bool, GitError>;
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

    fn is_file_contained(&self, _oid: &gix::ObjectId) -> Result<bool, GitError> {
        Ok(true)
    }

    fn is_directory_contained(&self, _resolved: &[String]) -> Result<bool, GitError> {
        Ok(true)
    }
}

struct WorkingTreeFs<'a> {
    root: &'a Path,
    canonical_root: PathBuf,
    index: &'a gix::worktree::Index,
    requested_path: &'a RepoPath,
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
        let bytes =
            std::fs::read(&canonical).map_err(|source| read_error(self.requested_path, source))?;
        Ok(SnapshotFileLookup::File(bytes))
    }

    fn is_file_contained(&self, full: &PathBuf) -> Result<bool, GitError> {
        let canonical = canonicalize_path(full, self.requested_path)?;
        Ok(canonical.starts_with(&self.canonical_root))
    }

    fn is_directory_contained(&self, resolved: &[String]) -> Result<bool, GitError> {
        let mut full = self.root.to_path_buf();
        for part in resolved {
            full.push(part);
        }
        let canonical = canonicalize_path(&full, self.requested_path)?;
        Ok(canonical.starts_with(&self.canonical_root))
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

enum WalkOutcome<H> {
    Missing,
    File { path: RepoPath, handle: H },
    Directory { segments: Vec<String> },
    OutsideRepository,
    BrokenSymlink,
    SymlinkLoop,
    NotAFile,
}

enum WalkStep<H> {
    Continue,
    Done(WalkOutcome<H>),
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
        match self.walk_outcome()? {
            WalkOutcome::Missing => Ok(SnapshotFileLookup::Missing),
            WalkOutcome::File { handle, .. } => self.tree.read_file(handle),
            WalkOutcome::Directory { .. } | WalkOutcome::NotAFile => {
                Ok(SnapshotFileLookup::NotAFile)
            }
            WalkOutcome::OutsideRepository => Ok(SnapshotFileLookup::OutsideRepository),
            WalkOutcome::BrokenSymlink | WalkOutcome::SymlinkLoop => {
                Ok(SnapshotFileLookup::BrokenSymlink)
            }
        }
    }

    fn walk_outcome(&mut self) -> Result<WalkOutcome<T::FileHandle>, GitError> {
        while let Some(segment) = self.pending.pop_front() {
            let from_symlink = self.symlink_target_remaining > 0;
            self.symlink_target_remaining = self.symlink_target_remaining.saturating_sub(1);
            if let WalkStep::Done(outcome) = self.step(segment, from_symlink)? {
                return Ok(outcome);
            }
        }
        Ok(WalkOutcome::Directory {
            segments: self.resolved.clone(),
        })
    }

    fn step(
        &mut self,
        segment: String,
        from_symlink: bool,
    ) -> Result<WalkStep<T::FileHandle>, GitError> {
        if segment.is_empty() || segment == "." {
            return Ok(WalkStep::Continue);
        }
        if segment == ".." {
            return Ok(self.step_parent());
        }
        let node = self.tree.inspect(&self.resolved, &segment)?;
        self.step_node(node, segment, from_symlink)
    }

    fn step_parent(&mut self) -> WalkStep<T::FileHandle> {
        if self.resolved.pop().is_none() {
            return WalkStep::Done(WalkOutcome::OutsideRepository);
        }
        WalkStep::Continue
    }

    fn step_node(
        &mut self,
        node: TreeNode<T::FileHandle>,
        segment: String,
        from_symlink: bool,
    ) -> Result<WalkStep<T::FileHandle>, GitError> {
        match node {
            TreeNode::Missing => Ok(WalkStep::Done(missing_outcome(from_symlink))),
            TreeNode::Symlink(target) => Ok(self.expand_symlink(target)),
            TreeNode::Directory => Ok(self.step_directory(segment)),
            TreeNode::File(handle) => self.step_file(handle, segment, from_symlink),
            TreeNode::Other => Ok(WalkStep::Done(WalkOutcome::NotAFile)),
        }
    }

    fn step_directory(&mut self, segment: String) -> WalkStep<T::FileHandle> {
        self.resolved.push(segment);
        if self.pending.is_empty() {
            return WalkStep::Done(WalkOutcome::Directory {
                segments: self.resolved.clone(),
            });
        }
        WalkStep::Continue
    }

    fn step_file(
        &self,
        handle: T::FileHandle,
        segment: String,
        from_symlink: bool,
    ) -> Result<WalkStep<T::FileHandle>, GitError> {
        if !self.pending.is_empty() {
            return Ok(WalkStep::Done(missing_outcome(from_symlink)));
        }
        if self.require_directory {
            return Ok(WalkStep::Done(WalkOutcome::BrokenSymlink));
        }
        let path = join_repo_path(&self.resolved, &segment)?;
        Ok(WalkStep::Done(WalkOutcome::File { path, handle }))
    }

    fn expand_symlink(&mut self, target: Option<String>) -> WalkStep<T::FileHandle> {
        self.symlink_hops += 1;
        if self.symlink_hops > MAX_SYMLINK_HOPS {
            return WalkStep::Done(WalkOutcome::SymlinkLoop);
        }
        let Some(target) = target else {
            return WalkStep::Done(WalkOutcome::BrokenSymlink);
        };
        self.enqueue_symlink_target(&target)
    }

    fn enqueue_symlink_target(&mut self, target: &str) -> WalkStep<T::FileHandle> {
        if target.is_empty() {
            return WalkStep::Done(WalkOutcome::BrokenSymlink);
        }
        if is_absolute_target(target) {
            return WalkStep::Done(WalkOutcome::OutsideRepository);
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

    fn step_self_target(&self) -> WalkStep<T::FileHandle> {
        if self.pending.is_empty() {
            return WalkStep::Done(WalkOutcome::Directory {
                segments: self.resolved.clone(),
            });
        }
        WalkStep::Continue
    }
}

fn missing_outcome<H>(from_symlink: bool) -> WalkOutcome<H> {
    if from_symlink {
        WalkOutcome::BrokenSymlink
    } else {
        WalkOutcome::Missing
    }
}

fn join_repo_path(resolved: &[String], segment: &str) -> Result<RepoPath, GitError> {
    let mut joined = String::new();
    for part in resolved {
        joined.push_str(part);
        joined.push('/');
    }
    joined.push_str(segment);
    Ok(RepoPath::new(joined)?)
}

fn join_directory_path(segments: &[String]) -> Result<Option<RepoPath>, GitError> {
    if segments.is_empty() {
        return Ok(None);
    }
    Ok(Some(RepoPath::new(segments.join("/"))?))
}

pub(crate) fn resolve_working_tree_symlinks(
    root: &Path,
    index: &gix::worktree::Index,
    files: &[RepoPath],
    symlink_paths: &[RepoPath],
) -> Result<ResolvedSymlinks, GitError> {
    let Some(first) = symlink_paths.first() else {
        return Ok(ResolvedSymlinks::default());
    };
    let canonical_root = canonicalize_path(root, first)?;
    resolve_symlink_list(files, symlink_paths, |link_path| {
        let tree = WorkingTreeFs {
            root,
            canonical_root: canonical_root.clone(),
            index,
            requested_path: link_path,
        };
        let outcome = PathWalker::new(&tree, link_path).walk_outcome()?;
        classify_symlink_outcome(&tree, outcome)
    })
}

pub(crate) fn resolve_commit_symlinks(
    repository: &gix::Repository,
    commit: CommitId,
    root_tree: &gix::Tree<'_>,
    files: &[RepoPath],
    symlink_paths: &[RepoPath],
) -> Result<ResolvedSymlinks, GitError> {
    if symlink_paths.is_empty() {
        return Ok(ResolvedSymlinks::default());
    }
    resolve_symlink_list(files, symlink_paths, |link_path| {
        let tree = CommitTree {
            repository,
            commit,
            root_tree,
            requested_path: link_path,
            max_bytes: None,
        };
        let outcome = PathWalker::new(&tree, link_path).walk_outcome()?;
        classify_symlink_outcome(&tree, outcome)
    })
}

enum ClassifiedSymlink {
    File(RepoPath),
    Directory(Option<RepoPath>),
    Issue(SymlinkIssueKind),
    Ignored,
}

fn classify_symlink_outcome<T: PathTree>(
    tree: &T,
    outcome: WalkOutcome<T::FileHandle>,
) -> Result<ClassifiedSymlink, GitError> {
    match outcome {
        WalkOutcome::File { path, handle } => classify_file_target(tree, path, &handle),
        WalkOutcome::Directory { segments } => classify_directory_target(tree, &segments),
        WalkOutcome::OutsideRepository => Ok(ClassifiedSymlink::Issue(
            SymlinkIssueKind::OutsideRepository,
        )),
        WalkOutcome::BrokenSymlink => Ok(ClassifiedSymlink::Issue(SymlinkIssueKind::Broken)),
        WalkOutcome::SymlinkLoop => Ok(ClassifiedSymlink::Issue(SymlinkIssueKind::Loop)),
        WalkOutcome::Missing | WalkOutcome::NotAFile => Ok(ClassifiedSymlink::Ignored),
    }
}

fn classify_file_target<T: PathTree>(
    tree: &T,
    path: RepoPath,
    handle: &T::FileHandle,
) -> Result<ClassifiedSymlink, GitError> {
    if tree.is_file_contained(handle)? {
        Ok(ClassifiedSymlink::File(path))
    } else {
        Ok(ClassifiedSymlink::Issue(
            SymlinkIssueKind::OutsideRepository,
        ))
    }
}

fn classify_directory_target<T: PathTree>(
    tree: &T,
    segments: &[String],
) -> Result<ClassifiedSymlink, GitError> {
    if tree.is_directory_contained(segments)? {
        Ok(ClassifiedSymlink::Directory(join_directory_path(segments)?))
    } else {
        Ok(ClassifiedSymlink::Issue(
            SymlinkIssueKind::OutsideRepository,
        ))
    }
}

fn resolve_symlink_list(
    files: &[RepoPath],
    symlink_paths: &[RepoPath],
    mut resolve_one: impl FnMut(&RepoPath) -> Result<ClassifiedSymlink, GitError>,
) -> Result<ResolvedSymlinks, GitError> {
    let mut aliases = BTreeMap::new();
    let mut diagnostics = Vec::new();
    let mut dir_links = Vec::new();
    for link_path in symlink_paths {
        match resolve_one(link_path)? {
            ClassifiedSymlink::File(target_path) => {
                if files.binary_search(&target_path).is_ok() {
                    aliases.insert(link_path.clone(), target_path);
                }
            }
            ClassifiedSymlink::Directory(Some(target_dir)) => {
                if !is_self_or_ancestor(&target_dir, link_path) {
                    dir_links.push((link_path.clone(), target_dir));
                }
            }
            ClassifiedSymlink::Issue(kind) => {
                diagnostics.push(SymlinkDiagnostic {
                    path: link_path.clone(),
                    kind,
                });
            }
            ClassifiedSymlink::Directory(None) | ClassifiedSymlink::Ignored => {}
        }
    }
    expand_directory_symlinks(files, &dir_links, &mut aliases)?;
    diagnostics.sort();
    diagnostics.dedup();
    Ok(ResolvedSymlinks {
        aliases,
        diagnostics,
    })
}

fn expand_directory_symlinks(
    files: &[RepoPath],
    dir_links: &[(RepoPath, RepoPath)],
    aliases: &mut BTreeMap<RepoPath, RepoPath>,
) -> Result<(), GitError> {
    if dir_links.is_empty() {
        return Ok(());
    }
    let file_aliases: Vec<(RepoPath, RepoPath)> = aliases
        .iter()
        .map(|(link, target)| (link.clone(), target.clone()))
        .collect();
    for (dir_link, target_dir) in dir_links {
        let prefix = format!("{target_dir}/");
        for file in files {
            if let Some(suffix) = file.as_str().strip_prefix(&prefix) {
                let alias = RepoPath::new(format!("{dir_link}/{suffix}"))?;
                aliases.entry(alias).or_insert_with(|| file.clone());
            }
        }
        for (file_link, target) in &file_aliases {
            if let Some(suffix) = file_link.as_str().strip_prefix(&prefix) {
                let alias = RepoPath::new(format!("{dir_link}/{suffix}"))?;
                aliases.entry(alias).or_insert_with(|| target.clone());
            }
        }
    }
    Ok(())
}

fn is_self_or_ancestor(dir_path: &RepoPath, link_path: &RepoPath) -> bool {
    link_path == dir_path || link_path.as_str().starts_with(&format!("{dir_path}/"))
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
) -> Result<SnapshotFileLookup, GitError> {
    let canonical_root = canonicalize_path(root, path)?;
    let tree = WorkingTreeFs {
        root,
        canonical_root,
        index,
        requested_path: path,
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
