use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::audit::{AuditCategory, AuditSample};
use crate::error::{EvaluationError, io_error};

pub(crate) const MIN_VERDICT_NOTE_NON_WHITESPACE_CHARS: usize = 12;
pub(crate) const MAX_DUPLICATE_NOTE_COUNT: usize = 4;
pub(crate) const MAX_DUPLICATE_NOTE_PERCENT: usize = 25;
pub(crate) const MIN_CATEGORY_SIZE_FOR_RATIO_CHECK: usize = 3;
pub(crate) const MIN_CATEGORY_SIZE_FOR_UNIQUE_CHECK: usize = 4;
pub(crate) const MIN_UNIQUE_NOTE_PERCENT: usize = 75;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Judgement {
    Correct,
    FalsePositive,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Verdict {
    pub category: AuditCategory,
    pub item: String,
    pub verdict: Judgement,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerdictFile {
    pub reviewer: String,
    pub verdicts: Vec<Verdict>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CategoryReview {
    pub category: AuditCategory,
    pub sampled: u64,
    pub reviewed: u64,
    pub false_positives: u64,
    pub false_positive_percent: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AuditReview {
    pub reviewer: String,
    pub categories: Vec<CategoryReview>,
}

fn normalize_note(note: &str) -> String {
    note.split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

fn validate_verdict_note(verdict: &Verdict) -> Result<String, String> {
    let trimmed = verdict.note.trim();
    if trimmed.is_empty() {
        return Err(format!(
            "verdict for {:?} `{}` has an empty note; provide a concrete explanation",
            verdict.category, verdict.item
        ));
    }
    let non_whitespace = trimmed.chars().filter(|ch| !ch.is_whitespace()).count();
    if non_whitespace < MIN_VERDICT_NOTE_NON_WHITESPACE_CHARS {
        return Err(format!(
            "verdict for {:?} `{}` has a trivially short note ({non_whitespace} non-whitespace chars; minimum is {MIN_VERDICT_NOTE_NON_WHITESPACE_CHARS})",
            verdict.category, verdict.item
        ));
    }
    Ok(normalize_note(trimmed))
}

fn exceeds_duplicate_limit(count: usize, total: usize) -> bool {
    count > MAX_DUPLICATE_NOTE_COUNT
        || (total >= MIN_CATEGORY_SIZE_FOR_RATIO_CHECK
            && count >= 3
            && count * 100 > total * MAX_DUPLICATE_NOTE_PERCENT)
}

fn collect_category_notes(
    file: &VerdictFile,
) -> Result<BTreeMap<AuditCategory, BTreeMap<String, usize>>, String> {
    let mut seen_items: BTreeSet<(AuditCategory, &str)> = BTreeSet::new();
    let mut by_category: BTreeMap<AuditCategory, BTreeMap<String, usize>> = BTreeMap::new();
    for verdict in &file.verdicts {
        if !seen_items.insert((verdict.category, verdict.item.as_str())) {
            return Err(format!(
                "duplicate verdict for {:?} `{}`",
                verdict.category, verdict.item
            ));
        }
        let normalized = validate_verdict_note(verdict)?;
        *by_category
            .entry(verdict.category)
            .or_default()
            .entry(normalized)
            .or_default() += 1;
    }
    Ok(by_category)
}

fn validate_category_notes(
    category: AuditCategory,
    note_counts: &BTreeMap<String, usize>,
) -> Result<(), String> {
    let total: usize = note_counts.values().sum();
    for (note, count) in note_counts {
        if exceeds_duplicate_limit(*count, total) {
            return Err(format!(
                "category {:?} repeats the same verdict note {count} times out of {total} verdicts (`{note}`); provide concrete per-item explanations",
                category
            ));
        }
    }
    let unique = note_counts.len();
    if total >= MIN_CATEGORY_SIZE_FOR_UNIQUE_CHECK && unique * 100 < total * MIN_UNIQUE_NOTE_PERCENT
    {
        return Err(format!(
            "category {:?} has only {unique} distinct verdict notes across {total} verdicts (minimum is {MIN_UNIQUE_NOTE_PERCENT}%); provide concrete per-item explanations",
            category
        ));
    }
    Ok(())
}

pub fn validate_verdicts(file: &VerdictFile) -> Result<(), String> {
    let by_category = collect_category_notes(file)?;
    for (category, note_counts) in &by_category {
        validate_category_notes(*category, note_counts)?;
    }
    Ok(())
}

pub fn load_verdicts(path: &Path) -> Result<VerdictFile, EvaluationError> {
    let text = std::fs::read_to_string(path).map_err(io_error(path))?;
    let file: VerdictFile =
        serde_json::from_str(&text).map_err(|error| EvaluationError::Manifest {
            path: path.to_path_buf(),
            message: error.to_string(),
        })?;
    validate_verdicts(&file).map_err(|message| EvaluationError::Manifest {
        path: path.to_path_buf(),
        message,
    })?;
    Ok(file)
}

pub(crate) fn review_samples(samples: &[AuditSample], file: &VerdictFile) -> AuditReview {
    let judged: BTreeMap<(AuditCategory, &str), Judgement> = file
        .verdicts
        .iter()
        .map(|verdict| ((verdict.category, verdict.item.as_str()), verdict.verdict))
        .collect();
    let categories = samples
        .iter()
        .map(|sample| {
            let judgements: Vec<Judgement> = sample
                .items
                .iter()
                .filter_map(|item| judged.get(&(sample.category, item.as_str())).copied())
                .collect();
            let false_positives = judgements
                .iter()
                .filter(|judgement| **judgement == Judgement::FalsePositive)
                .count() as u64;
            let reviewed = judgements.len() as u64;
            CategoryReview {
                category: sample.category,
                sampled: sample.items.len() as u64,
                reviewed,
                false_positives,
                false_positive_percent: if reviewed == 0 {
                    0.0
                } else {
                    false_positives as f64 * 100.0 / reviewed as f64
                },
            }
        })
        .collect();
    AuditReview {
        reviewer: file.reviewer.clone(),
        categories,
    }
}

#[cfg(test)]
mod tests;
