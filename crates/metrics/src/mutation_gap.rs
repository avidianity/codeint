use std::collections::BTreeMap;

use codeint_model::{
    FunctionMutation, Metric, Package, RepoPath, SourceFile, SourceSet, SourceSetModel,
};

use crate::FindingId;
use crate::finding_id::{FindingContext, FindingIds, function_finding_identity, group_by_package};

#[cfg(test)]
mod tests;

pub const MUTATION_GAP_METRIC_KEY: &str = Metric::MutationGap.key();

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MutationGapTotals {
    pub surviving_mutants: u64,
    pub killed_mutants: u64,
    pub total_mutants: u64,
    pub measured_functions: usize,
    pub files: usize,
}

impl MutationGapTotals {
    pub fn ratio(&self) -> f64 {
        if self.total_mutants == 0 {
            return 0.0;
        }
        self.surviving_mutants as f64 / self.total_mutants as f64
    }

    fn merge_from(&mut self, other: MutationGapTotals) {
        self.surviving_mutants = self
            .surviving_mutants
            .saturating_add(other.surviving_mutants);
        self.killed_mutants = self.killed_mutants.saturating_add(other.killed_mutants);
        self.total_mutants = self.total_mutants.saturating_add(other.total_mutants);
        self.measured_functions = self
            .measured_functions
            .saturating_add(other.measured_functions);
        self.files = self.files.saturating_add(other.files);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MutationGapFinding {
    pub surviving_mutants: u32,
    pub killed_mutants: u32,
    pub total_mutants: u32,
    pub surviving_ratio: f64,
    pub id: FindingId,
    pub context: FindingContext,
    pub path: RepoPath,
    pub name: Option<String>,
    pub line: u32,
    pub end_line: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MutationGap {
    pub totals: MutationGapTotals,
    totals_by_file: BTreeMap<RepoPath, MutationGapTotals>,
    findings: Vec<MutationGapFinding>,
}

impl MutationGap {
    pub fn measure(model: &SourceSetModel) -> Option<MutationGap> {
        if model.function_mutations.is_empty() {
            return None;
        }
        let mut totals = MutationGapTotals::default();
        let mut totals_by_file = BTreeMap::new();
        let mut findings = Vec::new();
        let mut ids = FindingIds::new(Metric::MutationGap);
        for file in model
            .files
            .iter()
            .filter(|file| file.model.source_set == SourceSet::Production)
        {
            let Some(mutations) = model.function_mutations.get(&file.path) else {
                continue;
            };
            let file_totals =
                accumulate_file_mutations(model, file, mutations, &mut ids, &mut findings);
            totals.merge_from(file_totals);
            totals_by_file.insert(file.path.clone(), file_totals);
        }
        if totals_by_file.is_empty() {
            return None;
        }
        sort_mutation_findings(&mut findings);
        Some(MutationGap {
            totals,
            totals_by_file,
            findings,
        })
    }

    pub fn by_package<'model>(
        &self,
        model: &'model SourceSetModel,
    ) -> BTreeMap<Package<'model>, MutationGapTotals> {
        group_by_package(model, &self.totals_by_file, MutationGapTotals::merge_from)
    }

    pub fn findings(&self) -> &[MutationGapFinding] {
        &self.findings
    }

    pub fn totals(&self) -> MutationGapTotals {
        self.totals
    }

    pub fn ratio(&self) -> f64 {
        self.totals.ratio()
    }
}

fn sort_mutation_findings(findings: &mut [MutationGapFinding]) {
    findings.sort_by(|left, right| {
        right
            .surviving_mutants
            .cmp(&left.surviving_mutants)
            .then_with(|| right.surviving_ratio.total_cmp(&left.surviving_ratio))
            .then_with(|| left.path.cmp(&right.path))
            .then_with(|| left.line.cmp(&right.line))
            .then_with(|| left.name.cmp(&right.name))
    });
}

fn accumulate_file_mutations(
    model: &SourceSetModel,
    file: &SourceFile,
    mutations: &[FunctionMutation],
    ids: &mut FindingIds,
    findings: &mut Vec<MutationGapFinding>,
) -> MutationGapTotals {
    let mut totals = MutationGapTotals {
        files: 1,
        ..MutationGapTotals::default()
    };
    for (function_index, (function, &mutation)) in
        file.model.functions.iter().zip(mutations).enumerate()
    {
        let total_mutants = mutation.total_mutants();
        if total_mutants == 0 {
            continue;
        }
        totals.surviving_mutants = totals
            .surviving_mutants
            .saturating_add(u64::from(mutation.surviving_mutants));
        totals.killed_mutants = totals
            .killed_mutants
            .saturating_add(u64::from(mutation.killed_mutants));
        totals.total_mutants = totals
            .total_mutants
            .saturating_add(u64::from(total_mutants));
        totals.measured_functions = totals.measured_functions.saturating_add(1);
        if mutation.surviving_mutants > 0 {
            let surviving_ratio = f64::from(mutation.surviving_mutants) / f64::from(total_mutants);
            let (id, context) = function_finding_identity(
                ids,
                &file.path,
                &file.model.functions,
                function_index,
                &file.model.tokens,
                model.function_token_span(&file.path, function_index),
            );
            findings.push(MutationGapFinding {
                surviving_mutants: mutation.surviving_mutants,
                killed_mutants: mutation.killed_mutants,
                total_mutants,
                surviving_ratio,
                id,
                context,
                path: file.path.clone(),
                name: function.name.clone(),
                line: function.line,
                end_line: function.end_line,
            });
        }
    }
    totals
}
