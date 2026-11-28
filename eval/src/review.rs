use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::audit::{AuditCategory, AuditSample};
use crate::error::{EvaluationError, io_error};

pub(crate) const MIN_VERDICT_NOTE_NON_WHITESPACE_CHARS: usize = 12;
pub(crate) const MAX_DUPLICATE_NOTE_COUNT: usize = 4;
pub(crate) const MAX_DUPLICATE_NOTE_PERCENT: usize = 25;
pub(crate) const MIN_CATEGORY_SIZE_FOR_RATIO_CHECK: usize = 4;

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

pub fn validate_verdicts(file: &VerdictFile) -> Result<(), String> {
    let mut totals: BTreeMap<AuditCategory, usize> = BTreeMap::new();
    let mut note_counts: BTreeMap<(AuditCategory, String), usize> = BTreeMap::new();
    for verdict in &file.verdicts {
        let normalized = validate_verdict_note(verdict)?;
        *totals.entry(verdict.category).or_default() += 1;
        *note_counts
            .entry((verdict.category, normalized))
            .or_default() += 1;
    }
    for ((category, note), count) in note_counts {
        let total = totals.get(&category).copied().unwrap_or(0);
        if exceeds_duplicate_limit(count, total) {
            return Err(format!(
                "category {:?} repeats the same verdict note {count} times out of {total} verdicts (`{note}`); provide concrete per-item explanations",
                category
            ));
        }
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
