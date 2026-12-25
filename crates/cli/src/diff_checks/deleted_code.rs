use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

use codeint_config::DiffCheckRule;
use codeint_git::Snapshot;
use codeint_model::{
    DeletedExport, DeletedExportAnalysis, ImportTarget, RemovedTest, RepoPath, SourceChange,
    SourceSet, TestRemovals,
};
use codeint_report::ExcusedTestRemoval;

use super::{
    DiffCheckResults, DiffChecksContext, LanguageKind, changed_line_ranges, classify_source_set,
    count_assertions, count_test_cases, make_finding, plural, read_base_bytes_for_head,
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

    fn count_at(&self, kind: RemovalKind, test: &RemovedTest) -> usize {
        self.base_text
            .get(test.span.clone())
            .map_or(0, |text| (kind.count)(text, self.language).min(1))
    }

    fn line_of(&self, test: &RemovedTest) -> usize {
        self.base_text
            .bytes()
            .take(test.span.start)
            .filter(|byte| *byte == b'\n')
            .count()
            + 1
    }

    fn judge(&self, kind: RemovalKind, removed: usize, tests: &[RemovedTest]) -> Judgement {
        let (mut excused, mut unproven) = (0, 0);
        let mut deleted_exports = BTreeSet::new();
        let mut reason = None;
        for test in tests {
            let count = self.count_at(kind, test);
            match &test.proof {
                Ok(exports) if count > 0 => {
                    excused += count;
                    deleted_exports.extend(exports);
                }
                Err(why) if count > 0 => {
                    unproven += count;
                    reason.get_or_insert_with(|| {
                        format!("on old line {}, {why}", self.line_of(test))
                    });
                }
                _ => {}
            }
        }
        let excused = excused.min(removed);
        Judgement {
            excused,
            reported: (removed - excused).max(unproven.min(removed)),
            deleted_exports: export_names(deleted_exports),
            reason: reason
                .unwrap_or_else(|| "codeint does not recognize every removed test".to_owned()),
        }
    }

    fn excuse(&self, kind: RemovalKind, judgement: &Judgement, results: &mut DiffCheckResults) {
        if judgement.excused > 0 {
            results.excused_test_removals.push(ExcusedTestRemoval {
                path: self.path.to_owned(),
                kind: kind.key.to_owned(),
                removed: judgement.excused,
                deleted_exports: judgement.deleted_exports.clone(),
            });
        }
    }

    fn report(&self, kind: RemovalKind, detail: String, results: &mut DiffCheckResults) {
        results.of(DiffCheckRule::WeakenedTests).push(make_finding(
            DiffCheckRule::WeakenedTests,
            self.path,
            1,
            kind.key,
            detail,
        ));
    }

    fn record(
        &self,
        kind: RemovalKind,
        tests: Option<&[RemovedTest]>,
        results: &mut DiffCheckResults,
    ) {
        let (base_count, head_count) = self.counts(kind);
        let removed = base_count.saturating_sub(head_count);
        let judgement = self.judge(kind, removed, tests.unwrap_or_default());
        self.excuse(kind, &judgement, results);
        let reported = judgement.reported;
        if reported == 0 {
            return;
        }
        let detail = format!(
            "Removed {reported} {} ({base_count} to {head_count}{})",
            plural(reported, kind.nouns.0, kind.nouns.1),
            judgement.excused_note()
        );
        self.report(kind, judgement.explain(detail, tests), results);
    }
}

struct Judgement {
    excused: usize,
    reported: usize,
    deleted_exports: Vec<String>,
    reason: String,
}

impl Judgement {
    fn excused_note(&self) -> String {
        match self.excused {
            0 => String::new(),
            excused => format!(", {excused} excused"),
        }
    }

    fn explain(&self, detail: String, tests: Option<&[RemovedTest]>) -> String {
        match tests {
            Some(_) => format!("{detail}; not excused: {}", self.reason),
            None => detail,
        }
    }
}

fn export_names(exports: BTreeSet<&DeletedExport>) -> Vec<String> {
    exports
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
        .and_then(|base_path| excuses.removals(&base_path));
    let tests = removals.as_ref();
    file.record(
        TEST_CASES,
        tests.map(|found| found.cases.as_slice()),
        results,
    );
    file.record(
        ASSERTIONS,
        tests.map(|found| found.assertions.as_slice()),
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
    let removals = excuses.removals(file.path);
    let as_changed = ChangedTestFile {
        path: file.path.as_str(),
        language: file.language,
        base_text: file.text,
        head_text: "",
    };
    let tests = removals.as_ref().map(|found| found.cases.as_slice());
    let judgement = match (tests, deleted_modules) {
        (Some(tests), _) => as_changed.judge(TEST_CASES, total, tests),
        (None, deleted_modules) => whole_file_judgement(total, deleted_modules()),
    };
    as_changed.excuse(TEST_CASES, &judgement, results);
    let reported = judgement.reported;
    if reported == 0 {
        return;
    }
    let note = match judgement.excused {
        0 => String::new(),
        excused => format!(" ({total} to 0, {excused} excused)"),
    };
    let detail = format!(
        "Removed {reported} {} by deleting Test file{note}",
        plural(reported, TEST_CASES.nouns.0, TEST_CASES.nouns.1)
    );
    as_changed.report(TEST_CASES, judgement.explain(detail, tests), results);
}

fn whole_file_judgement(total: usize, deleted_modules: Option<BTreeSet<String>>) -> Judgement {
    let excused = if deleted_modules.is_some() { total } else { 0 };
    Judgement {
        excused,
        reported: total - excused,
        deleted_exports: deleted_modules.into_iter().flatten().collect(),
        reason: String::new(),
    }
}

pub(super) fn code_added_elsewhere(ctx: &DiffChecksContext<'_>) -> Vec<String> {
    let changed = ctx
        .head_snapshot
        .changed_files_from(ctx.base_snapshot)
        .unwrap_or_default();
    changed
        .iter()
        .filter(|path| adds_production_code(ctx, path))
        .map(ToString::to_string)
        .collect()
}

fn adds_production_code(ctx: &DiffChecksContext<'_>, path: &RepoPath) -> bool {
    let (Some(language), Some(head)) = (
        LanguageKind::from_path(path.as_str()),
        read_text(ctx.head_snapshot, path),
    ) else {
        return false;
    };
    let source_set = classify_source_set(
        path,
        &head,
        language,
        ctx.configuration,
        ctx.head_source_sets,
    );
    let base = read_base_bytes_for_head(ctx, path).unwrap_or_default();
    source_set == SourceSet::Production && !changed_line_ranges(&base, head.as_bytes()).is_empty()
}
