use std::collections::{BTreeMap, BTreeSet, HashMap};

use codeint_model::language::Function;
use codeint_model::{CodeModel, FunctionMutation, RepoPath};

use crate::coverage::{
    FunctionSpan, PathMatcher, advance_active_spans, collect_inferred_line_counts,
    collect_known_paths, collect_valid_spans, has_strictly_nested_child, resolve_line_count,
};

use super::{MutantOutcome, MutantRecord, ParsedMutationReport};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedMutationReport {
    pub path: String,
    pub report: ParsedMutationReport,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MutationApplyOutcome {
    pub unmatched_paths: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum MutationApplyError {
    #[error(
        "Mutation report {report:?} lists line {line} for {file}, which is beyond the file's {line_count} lines"
    )]
    LineOutOfRange {
        report: String,
        file: RepoPath,
        line: u32,
        line_count: usize,
    },
}

pub fn apply_mutation_reports(
    reports: &[NamedMutationReport],
    models: &mut [CodeModel],
    file_line_counts: &BTreeMap<RepoPath, usize>,
) -> Result<MutationApplyOutcome, MutationApplyError> {
    if reports.is_empty() {
        return Ok(MutationApplyOutcome::default());
    }
    let known_paths = collect_known_paths(models, file_line_counts);
    let inferred_counts = collect_inferred_line_counts(models);
    let matcher = PathMatcher::new(&known_paths);
    let mut merged_mutants: HashMap<RepoPath, Vec<MutantRecord>> = HashMap::new();
    let mut unmatched_paths: BTreeSet<String> = BTreeSet::new();

    for named in reports {
        for record in &named.report.files {
            let Some(matched_path) = matcher.match_path(&record.path, &[]) else {
                unmatched_paths.insert(record.path.clone());
                continue;
            };
            let line_count = resolve_line_count(matched_path, file_line_counts, &inferred_counts);
            let target = merged_mutants.entry(matched_path.clone()).or_default();
            record_file_mutants(
                &named.path,
                matched_path,
                line_count,
                &record.mutants,
                target,
            )?;
        }
    }

    apply_merged_mutations(models, &mut merged_mutants);
    Ok(MutationApplyOutcome {
        unmatched_paths: unmatched_paths.into_iter().collect(),
    })
}

fn record_file_mutants(
    report_path: &str,
    matched_path: &RepoPath,
    line_count: usize,
    mutants: &[MutantRecord],
    target: &mut Vec<MutantRecord>,
) -> Result<(), MutationApplyError> {
    for &mutant in mutants {
        let line_usize = usize::try_from(mutant.line).unwrap_or(usize::MAX);
        if mutant.line == 0 || line_usize > line_count {
            return Err(MutationApplyError::LineOutOfRange {
                report: report_path.to_owned(),
                file: matched_path.clone(),
                line: mutant.line,
                line_count,
            });
        }
        if mutant.outcome != MutantOutcome::Excluded {
            target.push(mutant);
        }
    }
    Ok(())
}

fn apply_merged_mutations(
    models: &mut [CodeModel],
    merged_mutants: &mut HashMap<RepoPath, Vec<MutantRecord>>,
) {
    for mutants in merged_mutants.values_mut() {
        mutants.sort_unstable_by_key(|mutant| mutant.line);
    }
    for model in models {
        for file in &model.files {
            let Some(mutants) = merged_mutants.get(&file.path) else {
                continue;
            };
            let summarized = summarize_file_mutations(&file.model.functions, mutants);
            model
                .function_mutations
                .insert(file.path.clone(), summarized);
        }
    }
}

fn summarize_file_mutations(
    functions: &[Function],
    sorted_mutants: &[MutantRecord],
) -> Vec<FunctionMutation> {
    let mut results = vec![FunctionMutation::default(); functions.len()];
    let spans = collect_valid_spans(functions);
    if spans.is_empty() || sorted_mutants.is_empty() {
        return results;
    }

    let mut active = Vec::new();
    let mut next_span = 0;

    for &mutant in sorted_mutants {
        advance_active_spans(&spans, &mut next_span, &mut active, mutant.line);
        attribute_mutant_to_innermost(&active, mutant.outcome, &mut results);
    }

    results
}

fn attribute_mutant_to_innermost(
    active: &[FunctionSpan],
    outcome: MutantOutcome,
    results: &mut [FunctionMutation],
) {
    let Some(target) = select_innermost_span(active) else {
        return;
    };
    match outcome {
        MutantOutcome::Killed => {
            results[target.index].killed_mutants =
                results[target.index].killed_mutants.saturating_add(1);
        }
        MutantOutcome::Survived => {
            results[target.index].surviving_mutants =
                results[target.index].surviving_mutants.saturating_add(1);
        }
        MutantOutcome::Excluded => {}
    }
}

fn select_innermost_span(active: &[FunctionSpan]) -> Option<FunctionSpan> {
    active
        .iter()
        .copied()
        .filter(|&span| !has_strictly_nested_child(active, span))
        .min_by(|left, right| {
            let left_len = left.end.saturating_sub(left.start);
            let right_len = right.end.saturating_sub(right.start);
            left_len
                .cmp(&right_len)
                .then_with(|| right.start.cmp(&left.start))
                .then_with(|| left.index.cmp(&right.index))
        })
}
