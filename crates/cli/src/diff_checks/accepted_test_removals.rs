use std::collections::BTreeMap;

use codeint_config::{AcceptedTestRemoval, DiffCheckRule};
use codeint_model::RepoPath;
use codeint_report::{DiffCheckFinding, ReviewedTestRemovals};

use super::{DiffChecksContext, matches_package_str};
use crate::check::CheckError;
use crate::state::{RevisionSource, test_removal_entries};

pub(super) const REMOVED_TEST_CASES: &str = "removed_test_cases";
pub(super) const REMOVED_ASSERTIONS: &str = "removed_assertions";

#[derive(Default)]
pub(super) struct WeakenedTests {
    pub(super) findings: Vec<DiffCheckFinding>,
    removed_counts: BTreeMap<(String, &'static str), usize>,
}

impl WeakenedTests {
    pub(super) fn record_removed_count(&mut self, path: &str, kind: &'static str, removed: usize) {
        self.removed_counts.insert((path.to_owned(), kind), removed);
    }

    pub(super) fn record_removal(
        &mut self,
        path: &str,
        kind: &'static str,
        removed: usize,
        detail: String,
    ) {
        self.record_removed_count(path, kind, removed);
        self.findings.push(super::make_finding(
            DiffCheckRule::WeakenedTests,
            path,
            1,
            kind,
            detail,
        ));
    }

    pub(super) fn accept_reviewed_removals(
        &mut self,
        ctx: &DiffChecksContext<'_>,
    ) -> Result<ReviewedTestRemovals, CheckError> {
        let head = match ctx.head_commit {
            Some(_) => RevisionSource::Commit(ctx.head_snapshot),
            None => RevisionSource::WorkingTree(ctx.repository),
        };
        let mut entries = load_test_removal_entries(head, "head commit")?.unwrap_or_default();
        retain_package_entries(ctx, &mut entries);
        if entries.is_empty() {
            return Ok(ReviewedTestRemovals::default());
        }
        let Some(old_entries) =
            load_test_removal_entries(RevisionSource::Commit(ctx.base_snapshot), "merge base")?
        else {
            return Ok(ReviewedTestRemovals {
                accepted: Vec::new(),
                unmatched: entries,
            });
        };
        remove_prior_entries(&mut entries, old_entries);
        let (accepted, unmatched) = entries.into_iter().partition(|entry| self.accept(entry));
        Ok(ReviewedTestRemovals {
            accepted,
            unmatched,
        })
    }

    fn accept(&mut self, entry: &AcceptedTestRemoval) -> bool {
        let accepted_counts = [
            (REMOVED_TEST_CASES, entry.test_cases),
            (REMOVED_ASSERTIONS, entry.assertions),
        ];
        let matches_exactly = accepted_counts.iter().all(|&(kind, accepted)| {
            let removed = self.removed_counts.get(&(entry.path.clone(), kind));
            removed.copied().unwrap_or(0) == accepted
        });
        if matches_exactly {
            for (kind, _) in accepted_counts {
                self.removed_counts.remove(&(entry.path.clone(), kind));
                self.findings
                    .retain(|finding| finding.path != entry.path || finding.kind != kind);
            }
        }
        matches_exactly
    }
}

fn load_test_removal_entries(
    source: RevisionSource<'_>,
    commit_name: &str,
) -> Result<Option<Vec<AcceptedTestRemoval>>, CheckError> {
    match test_removal_entries(source) {
        Ok(entries) => Ok(Some(entries)),
        Err(error) if error.is_invalid_configuration() => {
            eprintln!(
                "codeint: accepted no test removal, because the configuration of the {commit_name} is invalid: {}",
                crate::describe(&error)
            );
            Ok(None)
        }
        Err(error) => Err(Box::new(error).into()),
    }
}

fn retain_package_entries(ctx: &DiffChecksContext<'_>, entries: &mut Vec<AcceptedTestRemoval>) {
    entries.retain(|entry| {
        let workspace = match RepoPath::new(&entry.path) {
            Ok(repo_path)
                if !ctx.head_snapshot.contains_file(&repo_path)
                    && ctx.base_snapshot.contains_file(&repo_path) =>
            {
                ctx.base_workspace
            }
            _ => ctx.head_workspace,
        };
        matches_package_str(&entry.path, ctx.selected_package, workspace)
    });
}

fn remove_prior_entries(
    entries: &mut Vec<AcceptedTestRemoval>,
    old_entries: Vec<AcceptedTestRemoval>,
) {
    for old in old_entries {
        let states_same_removal = |entry: &AcceptedTestRemoval| {
            (&entry.path, entry.test_cases, entry.assertions)
                == (&old.path, old.test_cases, old.assertions)
        };
        let position = entries
            .iter()
            .position(|entry| *entry == old)
            .or_else(|| entries.iter().position(states_same_removal));
        if let Some(position) = position {
            entries.remove(position);
        }
    }
}
