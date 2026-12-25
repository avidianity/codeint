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
    fn base_files(&self) -> &[RepoPath];
    fn is_test_file(&self, base_path: &RepoPath) -> bool;
    fn base_import(&self, importer: &RepoPath, specifier: &str) -> ImportTarget;
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DeletedExport {
    pub path: RepoPath,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExportFate {
    Deleted(BTreeSet<DeletedExport>),
    Kept,
    Unknown,
}

impl ExportFate {
    pub fn and(self, other: ExportFate) -> ExportFate {
        match (self, other) {
            (ExportFate::Kept, _) | (_, ExportFate::Kept) => ExportFate::Kept,
            (ExportFate::Unknown, _) | (_, ExportFate::Unknown) => ExportFate::Unknown,
            (ExportFate::Deleted(mut left), ExportFate::Deleted(right)) => {
                left.extend(right);
                ExportFate::Deleted(left)
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExcusedRemoval {
    pub span: Range<usize>,
    pub deleted_exports: BTreeSet<DeletedExport>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TestRemovals {
    pub excused_cases: Vec<ExcusedRemoval>,
    pub remaining_cases: Vec<Range<usize>>,
    pub excused_assertions: Vec<ExcusedRemoval>,
    pub remaining_assertions: Vec<Range<usize>>,
}

pub trait DeletedExportAnalysis {
    fn test_removals(&self, base_test: &RepoPath) -> Option<TestRemovals>;
    fn tested_export_fate(&self, base_test: &RepoPath, modules: &[RepoPath]) -> ExportFate;
}
