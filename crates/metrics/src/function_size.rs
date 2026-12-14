use std::collections::BTreeMap;
use std::num::NonZeroU32;

use codeint_model::{Metric, Package, RepoPath, SourceFile, SourceSetModel};

use crate::finding_id::{
    FindingContext, FindingId, FindingIds, function_finding_identity, group_by_package,
};
use crate::line_share::LineShare;
use crate::thresholds::{NoThresholdOverrides, ThresholdPolicy};

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OversizedFunction {
    pub max_source_lines: u32,
    pub excess_lines: u32,
    pub source_lines: u32,
    pub name: Option<String>,
    pub line: u32,
    pub end_line: u32,
    pub path: RepoPath,
    pub id: FindingId,
    pub context: FindingContext,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FunctionSize {
    oversized_functions: Vec<OversizedFunction>,
    lines_by_file: BTreeMap<RepoPath, LineShare>,
    lines: LineShare,
    max_source_lines: NonZeroU32,
}

fn add_line_share(target: &mut LineShare, delta: LineShare) {
    target.lines += delta.lines;
    target.source_lines += delta.source_lines;
}

impl FunctionSize {
    pub fn measure_with_thresholds(
        model: &SourceSetModel,
        max_source_lines: NonZeroU32,
        thresholds: &dyn ThresholdPolicy,
    ) -> FunctionSize {
        let mut ids = FindingIds::new(Metric::FunctionSize);
        let mut lines = LineShare::default();
        let mut lines_by_file = BTreeMap::new();
        let mut oversized_functions = Vec::new();
        let mut files: Vec<&SourceFile> = model.files.iter().collect();
        files.sort_by(|left, right| left.path.cmp(&right.path));
        for file in files {
            let file_lines = measure_file(
                model,
                file,
                max_source_lines,
                thresholds,
                &mut ids,
                &mut oversized_functions,
            );
            add_line_share(&mut lines, file_lines);
            lines_by_file.insert(file.path.clone(), file_lines);
        }
        oversized_functions.sort_by(|left, right| {
            right
                .excess_lines
                .cmp(&left.excess_lines)
                .then_with(|| right.source_lines.cmp(&left.source_lines))
                .then_with(|| left.path.cmp(&right.path))
                .then_with(|| left.line.cmp(&right.line))
        });
        FunctionSize {
            oversized_functions,
            lines_by_file,
            lines,
            max_source_lines,
        }
    }

    pub fn measure(model: &SourceSetModel, max_source_lines: NonZeroU32) -> FunctionSize {
        FunctionSize::measure_with_thresholds(model, max_source_lines, &NoThresholdOverrides)
    }

    pub fn by_package<'model>(
        &self,
        model: &'model SourceSetModel,
    ) -> BTreeMap<Package<'model>, LineShare> {
        group_by_package(model, &self.lines_by_file, add_line_share)
    }

    pub fn excess_lines_by_file(&self) -> impl Iterator<Item = (&RepoPath, u64)> {
        self.lines_by_file
            .iter()
            .filter(|(_, counts)| counts.lines > 0)
            .map(|(path, counts)| (path, counts.lines))
    }

    pub fn oversized_functions(&self) -> &[OversizedFunction] {
        &self.oversized_functions
    }

    pub fn ratio(&self) -> f64 {
        self.lines.ratio()
    }

    pub fn excess_lines(&self) -> u64 {
        self.lines.lines
    }

    pub fn source_lines(&self) -> u64 {
        self.lines.source_lines
    }

    pub fn max_source_lines(&self) -> NonZeroU32 {
        self.max_source_lines
    }
}

fn measure_file(
    model: &SourceSetModel,
    file: &SourceFile,
    default_limit: NonZeroU32,
    thresholds: &dyn ThresholdPolicy,
    ids: &mut FindingIds,
    findings: &mut Vec<OversizedFunction>,
) -> LineShare {
    let mut file_lines = LineShare::default();
    for (function_index, function) in file.model.functions.iter().enumerate() {
        file_lines.source_lines += u64::from(function.source_lines);
        let limit = thresholds
            .max_source_lines(&file.path, function.name.as_deref())
            .unwrap_or(default_limit)
            .get();
        let excess = function.source_lines.saturating_sub(limit);
        if excess == 0 {
            continue;
        }
        file_lines.lines += u64::from(excess);
        let (id, context) = function_finding_identity(
            ids,
            &file.path,
            &file.model.functions,
            function_index,
            &file.model.tokens,
            model.function_token_span(&file.path, function_index),
        );
        findings.push(OversizedFunction {
            max_source_lines: limit,
            excess_lines: excess,
            source_lines: function.source_lines,
            name: function.name.clone(),
            line: function.line,
            end_line: function.end_line,
            path: file.path.clone(),
            id,
            context,
        });
    }
    file_lines
}
