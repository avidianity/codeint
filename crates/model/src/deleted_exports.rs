use std::collections::BTreeSet;
use std::ops::Range;

use crate::RepoPath;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportTarget {
    Files(Vec<RepoPath>),
    OutsideRepository,
    Unknown,
}

pub trait SourceChange {
    fn base_text(&self, path: &RepoPath) -> Option<String>;
    fn head_text(&self, path: &RepoPath) -> Option<String>;
    fn head_path(&self, base_path: &RepoPath) -> Option<RepoPath>;
    fn base_path(&self, head_path: &RepoPath) -> Option<RepoPath>;
    fn changed_head_files(&self) -> Option<Vec<RepoPath>>;
    fn is_test_file(&self, base_path: &RepoPath) -> bool;
    fn base_import(&self, importer: &RepoPath, specifier: &str) -> ImportTarget;
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DeletedExport {
    pub path: RepoPath,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemovedTest {
    pub span: Range<usize>,
    pub proof: Result<BTreeSet<DeletedExport>, String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TestRemovals {
    pub cases: Vec<RemovedTest>,
    pub assertions: Vec<RemovedTest>,
}

pub trait DeletedExportAnalysis {
    fn test_removals(&self, base_test: &RepoPath) -> Option<TestRemovals>;
}
