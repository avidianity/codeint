use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

use codeint_config::DiffCheckRule;
use codeint_git::Snapshot;
use codeint_model::{
    DeletedExport, DeletedExportAnalysis, ExcusedRemoval, ExportFate, ImportTarget, RepoPath,
    SourceChange, SourceSet, TestRemovals,
};
use codeint_report::ExcusedTestRemoval;

use super::{
    DiffCheckResults, DiffChecksContext, LanguageKind, classify_source_set, count_assertions,
    count_test_cases, make_finding, plural,
};

pub(super) struct SnapshotChange<'a> {
    ctx: &'a DiffChecksContext<'a>,
    renamed_to: BTreeMap<&'a str, &'a str>,
}

impl<'a> SnapshotChange<'a> {
    pub(super) fn new(ctx: &'a DiffChecksContext<'a>) -> SnapshotChange<'a> {
        SnapshotChange {
            ctx,
            renamed_to: ctx
                .renames
                .iter()
                .map(|(head, base)| (base.as_str(), head.as_str()))
                .collect(),
        }
    }
}

fn read_text(snapshot: &Snapshot, path: &RepoPath) -> Option<String> {
    if !snapshot.contains_file(path) {
        return None;
    }
    String::from_utf8(snapshot.read(path).ok()?).ok()
}

fn following_rename(renamed: Option<&str>, path: &RepoPath, side: &Snapshot) -> Option<RepoPath> {
    match renamed {
        Some(other) => RepoPath::new(other).ok(),
        None => side.contains_file(path).then(|| path.clone()),
    }
}

impl SourceChange for SnapshotChange<'_> {
    fn base_text(&self, path: &RepoPath) -> Option<String> {
        read_text(self.ctx.base_snapshot, path)
    }

    fn head_text(&self, path: &RepoPath) -> Option<String> {
        read_text(self.ctx.head_snapshot, path)
    }

    fn head_path(&self, base_path: &RepoPath) -> Option<RepoPath> {
        let renamed = self.renamed_to.get(base_path.as_str()).copied();
        following_rename(renamed, base_path, self.ctx.head_snapshot)
    }

    fn base_path(&self, head_path: &RepoPath) -> Option<RepoPath> {
        let renamed = self.ctx.renames.get(head_path.as_str());
        following_rename(
            renamed.map(String::as_str),
            head_path,
            self.ctx.base_snapshot,
        )
    }

    fn changed_head_files(&self) -> Option<Vec<RepoPath>> {
        self.ctx
            .head_snapshot
            .changed_files_from(self.ctx.base_snapshot)
            .ok()
    }

    fn base_files(&self) -> &[RepoPath] {
        self.ctx.base_snapshot.files()
    }

    fn is_test_file(&self, base_path: &RepoPath) -> bool {
        let (Some(language), Some(text)) = (
            LanguageKind::from_path(base_path.as_str()),
            self.base_text(base_path),
        ) else {
            return false;
        };
        let source_set = classify_source_set(
            base_path,
            &text,
            language,
            self.ctx.configuration,
            self.ctx.base_source_sets,
        );
        source_set == SourceSet::Test
    }

    fn base_import(&self, importer: &RepoPath, specifier: &str) -> ImportTarget {
        let Some(imports) = self.ctx.base_imports.get(importer) else {
            return ImportTarget::Unknown;
        };
        let resolved = imports
            .resolved
            .iter()
            .find(|(written, _)| written == specifier);
        match resolved {
            Some((_, files)) => ImportTarget::Files(files.clone()),
            None if imports.outside.contains(specifier) => ImportTarget::OutsideRepository,
            None => ImportTarget::Unknown,
        }
    }
}

pub(super) struct RemovalExcuses<'a> {
    ctx: &'a DiffChecksContext<'a>,
    change: &'a SnapshotChange<'a>,
    analyses: OnceCell<Vec<Box<dyn DeletedExportAnalysis + 'a>>>,
}

impl<'a> RemovalExcuses<'a> {
    pub(super) fn new(
        ctx: &'a DiffChecksContext<'a>,
        change: &'a SnapshotChange<'a>,
    ) -> RemovalExcuses<'a> {
        RemovalExcuses {
            ctx,
            change,
            analyses: OnceCell::new(),
        }
    }

    fn analyses(&self) -> &[Box<dyn DeletedExportAnalysis + 'a>] {
        self.analyses.get_or_init(|| {
            self.ctx
                .project_policies
                .iter()
                .filter_map(|policy| policy.deleted_export_analysis(self.change))
                .collect()
        })
    }

    fn removals(&self, base_test: &RepoPath) -> Option<TestRemovals> {
        self.analyses()
            .iter()
            .find_map(|analysis| analysis.test_removals(base_test))
    }

    fn tested_export_fate(&self, base_test: &RepoPath, modules: &[RepoPath]) -> ExportFate {
        self.analyses()
            .iter()
            .map(|analysis| analysis.tested_export_fate(base_test, modules))
            .reduce(ExportFate::and)
            .unwrap_or(ExportFate::Unknown)
    }
}

#[derive(Clone, Copy)]
struct RemovalKind {
    key: &'static str,
    nouns: (&'static str, &'static str),
    count: fn(&str, LanguageKind) -> usize,
}

const TEST_CASES: RemovalKind = RemovalKind {
    key: "removed_test_cases",
    nouns: ("test case", "test cases"),
    count: count_test_cases,
};
const ASSERTIONS: RemovalKind = RemovalKind {
    key: "removed_assertions",
    nouns: ("assertion", "assertions"),
    count: count_assertions,
};

#[derive(Clone, Copy)]
pub(super) struct ChangedTestFile<'a> {
    pub(super) path: &'a str,
    pub(super) language: LanguageKind,
    pub(super) base_text: &'a str,
    pub(super) head_text: &'a str,
}

impl ChangedTestFile<'_> {
    fn counts(&self, kind: RemovalKind) -> (usize, usize) {
        (
            (kind.count)(self.base_text, self.language),
            (kind.count)(self.head_text, self.language),
        )
    }

    fn count_at(&self, kind: RemovalKind, span: &std::ops::Range<usize>) -> usize {
        self.base_text
            .get(span.clone())
            .map_or(0, |text| (kind.count)(text, self.language).min(1))
    }

    fn excused(&self, kind: RemovalKind, removals: &[ExcusedRemoval]) -> usize {
        removals
            .iter()
            .map(|removal| self.count_at(kind, &removal.span))
            .sum()
    }

    fn record(
        &self,
        kind: RemovalKind,
        excuses: &[ExcusedRemoval],
        remaining: &[std::ops::Range<usize>],
        results: &mut DiffCheckResults,
    ) {
        let (base_count, head_count) = self.counts(kind);
        let removed = base_count.saturating_sub(head_count);
        let excused = self.excused(kind, excuses).min(removed);
        let unexcused: usize = remaining.iter().map(|span| self.count_at(kind, span)).sum();
        let reported = (removed - excused).max(unexcused.min(removed));
        if excused > 0 {
            results.excused_test_removals.push(ExcusedTestRemoval {
                path: self.path.to_owned(),
                kind: kind.key.to_owned(),
                removed: excused,
                deleted_exports: export_names(
                    excuses
                        .iter()
                        .flat_map(|excuse| excuse.deleted_exports.iter()),
                ),
            });
        }
        if reported > 0 {
            let note = if excused > 0 {
                format!(", {excused} excused")
            } else {
                String::new()
            };
            let detail = format!(
                "Removed {reported} {} ({base_count} to {head_count}{note})",
                plural(reported, kind.nouns.0, kind.nouns.1)
            );
            results.of(DiffCheckRule::WeakenedTests).push(make_finding(
                DiffCheckRule::WeakenedTests,
                self.path,
                1,
                kind.key,
                detail,
            ));
        }
    }
}

fn export_names<'e>(exports: impl Iterator<Item = &'e DeletedExport>) -> Vec<String> {
    exports
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|export| format!("{}#{}", export.path, export.name))
        .collect()
}

pub(super) fn record_removed_tests(
    file: ChangedTestFile<'_>,
    excuses: &RemovalExcuses<'_>,
    results: &mut DiffCheckResults,
) {
    let removes = |kind| {
        let (base, head) = file.counts(kind);
        head < base
    };
    if !removes(TEST_CASES) && !removes(ASSERTIONS) {
        return;
    }
    let removals = RepoPath::new(file.path)
        .ok()
        .and_then(|head_path| excuses.change.base_path(&head_path))
        .and_then(|base_path| excuses.removals(&base_path))
        .unwrap_or_default();
    file.record(
        TEST_CASES,
        &removals.excused_cases,
        &removals.remaining_cases,
        results,
    );
    file.record(
        ASSERTIONS,
        &removals.excused_assertions,
        &removals.remaining_assertions,
        results,
    );
}

pub(super) struct DeletedTestFile<'a> {
    pub(super) path: &'a RepoPath,
    pub(super) language: LanguageKind,
    pub(super) text: &'a str,
}

pub(super) fn record_deleted_test_file(
    file: &DeletedTestFile<'_>,
    excuses: &RemovalExcuses<'_>,
    deleted_modules: impl FnOnce() -> Option<BTreeSet<String>>,
    results: &mut DiffCheckResults,
) {
    let total = count_test_cases(file.text, file.language);
    if total == 0 {
        return;
    }
    let as_changed = ChangedTestFile {
        path: file.path.as_str(),
        language: file.language,
        base_text: file.text,
        head_text: "",
    };
    let cases = excuses
        .removals(file.path)
        .unwrap_or_default()
        .excused_cases;
    let mut excused = as_changed.excused(TEST_CASES, &cases).min(total);
    let mut deleted_exports = export_names(
        cases
            .iter()
            .flat_map(|excuse| excuse.deleted_exports.iter()),
    );
    if excused < total
        && let Some(names) = whole_file_excuse(file.path, excuses, deleted_modules)
    {
        excused = total;
        deleted_exports = names;
    }
    if excused > 0 {
        results.excused_test_removals.push(ExcusedTestRemoval {
            path: file.path.to_string(),
            kind: TEST_CASES.key.to_owned(),
            removed: excused,
            deleted_exports,
        });
    }
    let reported = total - excused;
    if reported > 0 {
        let note = if excused > 0 {
            format!(" ({total} to 0, {excused} excused)")
        } else {
            String::new()
        };
        results.of(DiffCheckRule::WeakenedTests).push(make_finding(
            DiffCheckRule::WeakenedTests,
            file.path.as_str(),
            1,
            TEST_CASES.key,
            format!(
                "Removed {reported} {} by deleting Test file{note}",
                plural(reported, TEST_CASES.nouns.0, TEST_CASES.nouns.1)
            ),
        ));
    }
}

fn whole_file_excuse(
    test: &RepoPath,
    excuses: &RemovalExcuses<'_>,
    deleted_modules: impl FnOnce() -> Option<BTreeSet<String>>,
) -> Option<Vec<String>> {
    let modules = deleted_modules()?;
    let paths: Vec<RepoPath> = modules
        .iter()
        .filter_map(|module| RepoPath::new(module).ok())
        .collect();
    match excuses.tested_export_fate(test, &paths) {
        ExportFate::Kept => None,
        ExportFate::Deleted(exports) if !exports.is_empty() => Some(export_names(exports.iter())),
        ExportFate::Deleted(_) | ExportFate::Unknown => Some(modules.into_iter().collect()),
    }
}
