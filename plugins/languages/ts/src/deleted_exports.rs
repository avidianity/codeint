use std::collections::BTreeSet;

use codeint_model::{
    DeletedExport, DeletedExportAnalysis, RemovedTest, RepoPath, SourceChange, TestRemovals,
};

use crate::EXTENSIONS;

mod arrivals;
mod deletion;
mod reach;
mod script;
mod test_file;

use deletion::{Deletions, not_deleted};
use test_file::{TestFile, TestItem, is_test_primitive};

type Proof<T> = Result<T, String>;

pub(crate) struct ScriptAnalysis<'change> {
    change: &'change dyn SourceChange,
    deletions: Deletions<'change>,
}

impl<'change> ScriptAnalysis<'change> {
    pub(crate) fn new(change: &'change dyn SourceChange) -> ScriptAnalysis<'change> {
        ScriptAnalysis {
            change,
            deletions: Deletions::new(change),
        }
    }

    fn prove(
        &self,
        path: &RepoPath,
        file: &TestFile,
        item: &TestItem,
    ) -> Proof<BTreeSet<DeletedExport>> {
        if let Some(setup) = &item.setup {
            return Err(setup.clone());
        }
        if item.reach.reads_this {
            return Err("it reads `this`".to_owned());
        }
        let uses = self
            .deletions
            .uses_of(path, &file.script, &item.reach, |name| {
                if is_test_primitive(name) && !file.script.declared.contains_key(name) {
                    Ok(None)
                } else {
                    Err(not_deleted(name))
                }
            })?;
        if !uses.iter().any(|used| self.deletions.is_production(used)) {
            return Err("it uses no Production export".to_owned());
        }
        self.deletions.prove_all(uses)
    }

    fn compare(&self, path: &RepoPath, base: &TestFile, head: Option<&TestFile>) -> TestRemovals {
        let (head_cases, head_assertions) =
            head.map_or((&[][..], &[][..]), |head| (&head.cases, &head.assertions));
        let kept = pair_cases(&base.cases, head_cases);
        let cases: Vec<Option<RemovedTest>> = base
            .cases
            .iter()
            .zip(&kept)
            .map(|(case, kept)| {
                kept.is_none().then(|| RemovedTest {
                    span: case.span.clone(),
                    proof: self.prove(path, base, case),
                })
            })
            .collect();
        let mut unmatched: Vec<&TestItem> = head_assertions.iter().collect();
        let mut assertions = Vec::new();
        for assertion in &base.assertions {
            let removed_case = assertion.case.and_then(|case| cases[case].as_ref());
            let head_case = assertion.case.and_then(|case| kept[case]);
            let same = unmatched.iter().position(|other| {
                removed_case.is_none() && other.case == head_case && other.code == assertion.code
            });
            if let Some(index) = same {
                unmatched.swap_remove(index);
                continue;
            }
            assertions.push(RemovedTest {
                span: assertion.span.clone(),
                proof: removed_case.map_or_else(
                    || self.prove(path, base, assertion),
                    |case| case.proof.clone(),
                ),
            });
        }
        TestRemovals {
            cases: cases.into_iter().flatten().collect(),
            assertions,
        }
    }
}

impl DeletedExportAnalysis for ScriptAnalysis<'_> {
    fn test_removals(&self, base_test: &RepoPath) -> Option<TestRemovals> {
        if !is_script_path(base_test) {
            return None;
        }
        let base_text = self.change.base_text(base_test)?;
        let head = self
            .change
            .head_path(base_test)
            .map(|path| TestFile::read(&path, &self.change.head_text(&path)?));
        Some(match (TestFile::read(base_test, &base_text), head) {
            (Some(base), None) => self.compare(base_test, &base, None),
            (Some(base), Some(Some(head))) => self.compare(base_test, &base, Some(&head)),
            _ => {
                let unread = vec![RemovedTest {
                    span: 0..base_text.len(),
                    proof: Err(format!("codeint cannot parse `{base_test}`")),
                }];
                TestRemovals {
                    cases: unread.clone(),
                    assertions: unread,
                }
            }
        })
    }
}

fn pair_cases(base: &[TestItem], head: &[TestItem]) -> Vec<Option<usize>> {
    let mut pairs = vec![None; base.len()];
    let mut free: BTreeSet<usize> = (0..head.len()).collect();
    for is_same in [
        (|a, b| a.title == b.title) as fn(&TestItem, &TestItem) -> bool,
        |a, b| a.code == b.code,
    ] {
        for (case, pair) in base.iter().zip(&mut pairs) {
            if pair.is_none() {
                *pair = free.iter().copied().find(|&at| is_same(case, &head[at]));
                pair.iter().for_each(|at| {
                    free.remove(at);
                });
            }
        }
    }
    pairs
}

fn is_script_path(path: &RepoPath) -> bool {
    path.as_str()
        .rsplit_once('.')
        .is_some_and(|(_, extension)| EXTENSIONS.contains(&extension))
}
