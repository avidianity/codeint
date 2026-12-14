use std::collections::BTreeMap;

use codeint_model::{ImportResolution, Metric, RepoPath, SourceSetModel, token_text_hash};

use crate::FindingId;
use crate::finding_id::{FindingContext, FindingIds};

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnresolvedImports {
    findings: Vec<UnresolvedImportFinding>,
    runtime_imports: usize,
}

impl UnresolvedImports {
    pub fn measure(model: &SourceSetModel) -> UnresolvedImports {
        UnresolvedImports::measure_with_ignore(model, |_| false)
    }

    pub fn measure_with_ignore(
        model: &SourceSetModel,
        is_ignored: impl Fn(&str) -> bool,
    ) -> UnresolvedImports {
        let mut pending: Vec<(RepoPath, String, String)> = model
            .runtime_imports
            .iter()
            .filter_map(|runtime_import| match &runtime_import.resolution {
                ImportResolution::Unresolved { reason }
                    if !is_ignored(&runtime_import.specifier) =>
                {
                    Some((
                        runtime_import.importer.clone(),
                        runtime_import.specifier.clone(),
                        reason.clone(),
                    ))
                }
                ImportResolution::Unresolved { .. }
                | ImportResolution::Resolved(_)
                | ImportResolution::External(_)
                | ImportResolution::Builtin => None,
            })
            .collect();
        pending.sort_by(|left, right| {
            left.0
                .cmp(&right.0)
                .then_with(|| left.1.cmp(&right.1))
                .then_with(|| left.2.cmp(&right.2))
        });

        let mut ids = FindingIds::new(Metric::UnresolvedImports);
        let findings = pending
            .into_iter()
            .map(|(importer, specifier, reason)| {
                let specifier_hash = token_text_hash(&specifier);
                let (id, hashes) = ids.next_with_content_hash([&importer], [specifier_hash]);
                UnresolvedImportFinding {
                    id,
                    context: FindingContext::from_hashes(hashes),
                    importer,
                    specifier,
                    reason,
                }
            })
            .collect();

        UnresolvedImports {
            runtime_imports: model.runtime_imports.len(),
            findings,
        }
    }

    pub fn ratio(&self) -> f64 {
        if self.runtime_imports > 0 {
            self.findings.len() as f64 / self.runtime_imports as f64
        } else {
            0.0
        }
    }

    pub fn unresolved_count(&self) -> usize {
        self.findings.len()
    }

    pub fn runtime_imports(&self) -> usize {
        self.runtime_imports
    }

    pub fn findings(&self) -> &[UnresolvedImportFinding] {
        &self.findings
    }

    pub fn finding_counts_by_file(&self) -> BTreeMap<RepoPath, usize> {
        let mut counts = BTreeMap::new();
        for finding in &self.findings {
            *counts.entry(finding.importer.clone()).or_insert(0) += 1;
        }
        counts
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnresolvedImportFinding {
    pub importer: RepoPath,
    pub specifier: String,
    pub reason: String,
    pub id: FindingId,
    pub context: FindingContext,
}
