use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use codeint_model::{
    DeletedExport, DeletedExportAnalysis, ExcusedRemoval, ExportFate, RepoPath, SourceChange,
    TestRemovals,
};
use oxc_span::Span;

use crate::EXTENSIONS;

mod arrivals;
mod fates;
mod fingerprint;
mod globals;
mod module_facts;
mod outside_packages;
mod pairing;
mod test_calls;
mod test_file;

use fates::ExportFates;
use module_facts::Selection;
use pairing::{pair_assertions, pair_cases, pair_moved};
use test_file::{ModuleUse, TestFile, TestItem};

pub(crate) struct ScriptAnalysis<'change> {
    change: &'change dyn SourceChange,
    fates: ExportFates<'change>,
}

impl<'change> ScriptAnalysis<'change> {
    pub(crate) fn new(change: &'change dyn SourceChange) -> ScriptAnalysis<'change> {
        ScriptAnalysis {
            change,
            fates: ExportFates::new(change),
        }
    }

    fn read_base(&self, path: &RepoPath) -> Option<TestFile> {
        TestFile::read(path, &self.change.base_text(path)?)
    }

    fn excuse(
        &self,
        test: &RepoPath,
        file: &TestFile,
        item: &TestItem,
        uses: Option<BTreeSet<ModuleUse>>,
    ) -> Option<BTreeSet<DeletedExport>> {
        let ExportFate::Deleted(exports) = self.fates.of_uses(test, &uses?) else {
            return None;
        };
        let ExportFate::Deleted(direct) = self.fates.of_uses(test, &file.direct_uses(item)) else {
            return None;
        };
        direct
            .iter()
            .any(|export| !self.change.is_test_file(&export.path))
            .then_some(exports)
    }

    fn compare(&self, test: &RepoPath, base: &TestFile, head: Option<&TestFile>) -> TestRemovals {
        let base_cases: Vec<&TestItem> = base.cases().iter().collect();
        let head_cases: Vec<&TestItem> = head.map_or(&[][..], TestFile::cases).iter().collect();
        let kept_cases = pair_cases(&base_cases, &head_cases);
        let excuses: Vec<_> = base_cases
            .iter()
            .zip(&kept_cases)
            .map(|(case, kept)| match kept {
                Some(_) => None,
                None => self.excuse(test, base, case, base.case_uses(case)),
            })
            .collect();
        let mut removals = TestRemovals::default();
        for (index, case) in base_cases.iter().enumerate() {
            if kept_cases[index].is_none() {
                record(
                    case,
                    excuses[index].clone(),
                    &mut removals.excused_cases,
                    &mut removals.remaining_cases,
                );
            }
        }
        let (in_excused_cases, candidates): (Vec<_>, Vec<_>) = assertions_by_case(base)
            .partition(|(case, _)| case.is_some_and(|case| excuses[case].is_some()));
        let with_case_excuse = in_excused_cases
            .into_iter()
            .map(|(case, assertion)| (assertion, case.and_then(|case| excuses[case].clone())));
        let head_assertions = head.into_iter().flat_map(assertions_by_case).collect();
        let on_their_own = removed_assertions(candidates, head_assertions, &kept_cases)
            .into_iter()
            .map(|(case, assertion)| {
                let in_removed_case = case.is_some_and(|case| kept_cases[case].is_none());
                let excuse = (!in_removed_case)
                    .then(|| self.excuse(test, base, assertion, base.assertion_uses(assertion)))
                    .flatten();
                (assertion, excuse)
            });
        for (assertion, excuse) in with_case_excuse.chain(on_their_own) {
            record(
                assertion,
                excuse,
                &mut removals.excused_assertions,
                &mut removals.remaining_assertions,
            );
        }
        removals
    }
}

impl DeletedExportAnalysis for ScriptAnalysis<'_> {
    fn test_removals(&self, base_test: &RepoPath) -> Option<TestRemovals> {
        let base = self.read_base(base_test)?;
        let head = match self.change.head_path(base_test) {
            Some(path) => Some(TestFile::read(&path, &self.change.head_text(&path)?)?),
            None => None,
        };
        Some(self.compare(base_test, &base, head.as_ref()))
    }

    fn tested_export_fate(&self, base_test: &RepoPath, modules: &[RepoPath]) -> ExportFate {
        let uses = self
            .read_base(base_test)
            .map(|file| file.all_uses())
            .unwrap_or_default();
        let tested: BTreeSet<ModuleUse> = uses
            .into_iter()
            .filter(|used| {
                self.fates
                    .files_of_use(base_test, used)
                    .iter()
                    .any(|file| modules.contains(file))
            })
            .collect();
        if tested.is_empty() {
            return modules
                .iter()
                .map(|module| self.fates.of_file(module, &Selection::All))
                .reduce(ExportFate::and)
                .unwrap_or(ExportFate::Unknown);
        }
        self.fates.of_uses(base_test, &tested)
    }
}

type PlacedAssertion<'a> = (Option<usize>, &'a TestItem);

fn assertions_by_case(file: &TestFile) -> impl Iterator<Item = PlacedAssertion<'_>> {
    file.assertions()
        .iter()
        .map(|assertion| (file.case_of(assertion), assertion))
}

fn removed_assertions<'a>(
    base: Vec<PlacedAssertion<'a>>,
    mut head: Vec<PlacedAssertion<'a>>,
    kept_cases: &[Option<usize>],
) -> Vec<PlacedAssertion<'a>> {
    let mut by_case: BTreeMap<Option<usize>, Vec<&TestItem>> = BTreeMap::new();
    for (case, assertion) in base {
        by_case.entry(case).or_default().push(assertion);
    }
    let mut leftover = Vec::new();
    for (case, assertions) in by_case {
        let head_case = case.and_then(|case| kept_cases[case]);
        if case.is_some() && head_case.is_none() {
            leftover.extend(assertions.into_iter().map(|assertion| (case, assertion)));
            continue;
        }
        let (same_case, elsewhere): (Vec<_>, Vec<_>) =
            head.into_iter().partition(|(other, _)| *other == head_case);
        let same_case: Vec<&TestItem> = same_case.into_iter().map(|(_, item)| item).collect();
        let pairing = pair_assertions(&assertions, &same_case);
        let is_paired = |index: usize| pairing.contains(&Some(index));
        head = elsewhere;
        head.extend(
            same_case
                .iter()
                .enumerate()
                .filter(|(index, _)| !is_paired(*index))
                .map(|(_, assertion)| (None, *assertion)),
        );
        leftover.extend(
            assertions
                .into_iter()
                .zip(&pairing)
                .filter(|(_, head)| head.is_none())
                .map(|(assertion, _)| (case, assertion)),
        );
    }
    let moved = pair_moved(
        &leftover.iter().map(|(_, item)| *item).collect::<Vec<_>>(),
        &head.iter().map(|(_, item)| *item).collect::<Vec<_>>(),
    );
    leftover
        .into_iter()
        .zip(moved)
        .filter(|(_, head)| head.is_none())
        .map(|(placed, _)| placed)
        .collect()
}

fn record(
    item: &TestItem,
    excuse: Option<BTreeSet<DeletedExport>>,
    excused: &mut Vec<ExcusedRemoval>,
    remaining: &mut Vec<Range<usize>>,
) {
    let span = byte_range(item.span);
    match excuse {
        Some(deleted_exports) => excused.push(ExcusedRemoval {
            span,
            deleted_exports,
        }),
        None => remaining.push(span),
    }
}

fn byte_range(span: Span) -> Range<usize> {
    span.start as usize..span.end as usize
}

fn is_script_path(path: &RepoPath) -> bool {
    path.as_str()
        .rsplit_once('.')
        .is_some_and(|(_, extension)| EXTENSIONS.contains(&extension))
}

fn file_stem(path: &RepoPath) -> String {
    let path = path.as_str();
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    let stem = name.split('.').next().unwrap_or(name);
    if stem == "index" {
        folder.rsplit('/').next().unwrap_or(stem).to_owned()
    } else {
        stem.to_owned()
    }
}

fn relative_candidates(importer: &RepoPath, text: &str) -> Vec<RepoPath> {
    if !text.starts_with("./") && !text.starts_with("../") {
        return Vec::new();
    }
    let mut segments: Vec<&str> = importer.as_str().split('/').collect();
    segments.pop();
    for segment in text.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                segments.pop();
            }
            _ => segments.push(segment),
        }
    }
    let target = segments.join("/");
    let without_extension = target
        .rsplit_once('.')
        .map_or(target.as_str(), |(stem, _)| stem);
    let mut candidates = vec![target.clone()];
    for extension in EXTENSIONS {
        candidates.push(format!("{target}.{extension}"));
        candidates.push(format!("{target}/index.{extension}"));
        candidates.push(format!("{without_extension}.{extension}"));
    }
    candidates
        .into_iter()
        .filter_map(|path| RepoPath::new(path).ok())
        .collect()
}
