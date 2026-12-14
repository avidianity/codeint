use std::collections::BTreeMap;
use std::num::NonZeroU32;

use codeint_model::{Metric, Package, RepoPath, SourceFile, SourceSetModel};

use crate::finding_id::{
    FindingContext, FindingId, FindingIds, function_finding_identity, group_by_package,
};
use crate::thresholds::{DEFAULT_MAX_COGNITIVE_COMPLEXITY, NoThresholdOverrides, ThresholdPolicy};

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComplexFunction {
    pub id: FindingId,
    pub context: FindingContext,
    pub path: RepoPath,
    pub line: u32,
    pub end_line: u32,
    pub name: Option<String>,
    pub cognitive_complexity: u32,
    pub cyclomatic_complexity: u32,
    pub source_lines: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CognitiveComplexityTotals {
    pub complex: u64,
    pub total: u64,
}

impl CognitiveComplexityTotals {
    pub fn ratio(&self) -> f64 {
        match self.total {
            0 => 0.0,
            total => self.complex as f64 / total as f64,
        }
    }
}

fn merge_totals(target: &mut CognitiveComplexityTotals, delta: CognitiveComplexityTotals) {
    target.complex += delta.complex;
    target.total += delta.total;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CognitiveComplexity {
    totals: CognitiveComplexityTotals,
    totals_by_file: BTreeMap<RepoPath, CognitiveComplexityTotals>,
    complex_functions: Vec<ComplexFunction>,
}

impl CognitiveComplexity {
    pub fn measure_with_thresholds(
        model: &SourceSetModel,
        thresholds: &dyn ThresholdPolicy,
    ) -> CognitiveComplexity {
        let mut ids = FindingIds::new(Metric::CognitiveComplexity);
        let mut complex_functions = Vec::new();
        let mut totals_by_file = BTreeMap::new();
        let mut totals = CognitiveComplexityTotals::default();
        for file in &model.files {
            let file_totals =
                measure_file(model, file, thresholds, &mut ids, &mut complex_functions);
            merge_totals(&mut totals, file_totals);
            merge_totals(
                totals_by_file.entry(file.path.clone()).or_default(),
                file_totals,
            );
        }
        complex_functions.sort_by_key(|item| {
            (
                std::cmp::Reverse(item.cognitive_complexity),
                std::cmp::Reverse(item.source_lines),
                item.path.clone(),
                item.line,
            )
        });
        CognitiveComplexity {
            totals,
            totals_by_file,
            complex_functions,
        }
    }

    pub fn measure(model: &SourceSetModel) -> CognitiveComplexity {
        CognitiveComplexity::measure_with_thresholds(model, &NoThresholdOverrides)
    }

    pub fn complex_functions(&self) -> &[ComplexFunction] {
        &self.complex_functions
    }

    pub fn totals_by_file(&self) -> &BTreeMap<RepoPath, CognitiveComplexityTotals> {
        &self.totals_by_file
    }

    pub fn by_package<'model>(
        &self,
        model: &'model SourceSetModel,
    ) -> BTreeMap<Package<'model>, CognitiveComplexityTotals> {
        group_by_package(model, &self.totals_by_file, merge_totals)
    }

    pub fn totals(&self) -> CognitiveComplexityTotals {
        self.totals
    }

    pub fn ratio(&self) -> f64 {
        self.totals.ratio()
    }

    pub fn complex_cognitive_complexity(&self) -> u64 {
        self.totals.complex
    }

    pub fn total_cognitive_complexity(&self) -> u64 {
        self.totals.total
    }
}

fn measure_file(
    model: &SourceSetModel,
    file: &SourceFile,
    thresholds: &dyn ThresholdPolicy,
    ids: &mut FindingIds,
    findings: &mut Vec<ComplexFunction>,
) -> CognitiveComplexityTotals {
    let mut totals = CognitiveComplexityTotals::default();
    for (function_index, function) in file.model.functions.iter().enumerate() {
        let cognitive = u64::from(function.cognitive_complexity);
        totals.total += cognitive;
        let limit = thresholds
            .max_cognitive_complexity(&file.path, function.name.as_deref())
            .map_or(DEFAULT_MAX_COGNITIVE_COMPLEXITY, NonZeroU32::get);
        if function.cognitive_complexity <= limit {
            continue;
        }
        totals.complex += cognitive;
        let (id, context) = function_finding_identity(
            ids,
            &file.path,
            &file.model.functions,
            function_index,
            &file.model.tokens,
            model.function_token_span(&file.path, function_index),
        );
        findings.push(ComplexFunction {
            id,
            context,
            path: file.path.clone(),
            line: function.line,
            end_line: function.end_line,
            name: function.name.clone(),
            cognitive_complexity: function.cognitive_complexity,
            cyclomatic_complexity: function.decision_points.saturating_add(1),
            source_lines: function.source_lines,
        });
    }
    totals
}
