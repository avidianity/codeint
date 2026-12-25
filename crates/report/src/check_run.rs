use std::collections::BTreeMap;

use codeint_config::{
    AcceptedTestRemoval, CHECK_RUN_ANNOTATION_MESSAGE_MAX_BYTES, CHECK_RUN_ANNOTATIONS_PER_REQUEST,
    CHECK_RUN_SUMMARY_MAX_BYTES, CheckRunConclusionMode,
};
use serde::Serialize;

use crate::diff::{ReviewedTestRemovals, with_short_reason};
use crate::markdown::{code, prose};
use crate::sarif::{FindingLocation, LocatedFinding, SarifLevel};

#[cfg(test)]
mod tests;

const SUMMARY_TRUNCATED_LINE: &str = "- and more; see the full codeint report.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReportScope {
    Check,
    Diff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CheckRunLineRange {
    pub start: u32,
    pub end: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckRunAnnotationLevel {
    Notice,
    Warning,
    Failure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckRunStatus {
    InProgress,
    Completed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckRunConclusion {
    Success,
    Neutral,
    Failure,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CheckRunAnnotation {
    pub path: String,
    pub start_line: u32,
    pub end_line: u32,
    pub annotation_level: CheckRunAnnotationLevel,
    pub title: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CheckRunOutput {
    pub title: String,
    pub summary: String,
    pub annotations: Vec<CheckRunAnnotation>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CreateCheckRunBody {
    pub name: String,
    pub head_sha: String,
    pub status: CheckRunStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conclusion: Option<CheckRunConclusion>,
    pub output: CheckRunOutput,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UpdateCheckRunBody {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<CheckRunStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conclusion: Option<CheckRunConclusion>,
    pub output: CheckRunOutput,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "method", rename_all = "UPPERCASE")]
pub enum CheckRunRequest {
    Post { body: CreateCheckRunBody },
    Patch { body: UpdateCheckRunBody },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckRunPlan {
    pub create: CreateCheckRunBody,
    pub updates: Vec<UpdateCheckRunBody>,
    pub final_conclusion: CheckRunConclusion,
}

impl CheckRunPlan {
    pub fn as_requests(&self) -> Vec<CheckRunRequest> {
        let mut requests = Vec::with_capacity(1 + self.updates.len());
        requests.push(CheckRunRequest::Post {
            body: self.create.clone(),
        });
        for update in &self.updates {
            requests.push(CheckRunRequest::Patch {
                body: update.clone(),
            });
        }
        requests
    }

    pub fn title(&self) -> &str {
        &self.create.output.title
    }

    pub fn summary(&self) -> &str {
        &self.create.output.summary
    }
}

pub struct CheckRunRequestOptions<'a> {
    pub name: &'a str,
    pub head_sha: &'a str,
    pub conclusion_mode: CheckRunConclusionMode,
    pub max_annotations: usize,
    pub changed_lines: &'a BTreeMap<String, Vec<CheckRunLineRange>>,
}

struct SummaryInput<'a> {
    scope: ReportScope,
    total_findings: usize,
    annotated: usize,
    max_annotations: usize,
    gate_failures: &'a [String],
    capped: &'a [&'a LocatedFinding],
    unannotated: &'a [&'a LocatedFinding],
    test_removals: &'a ReviewedTestRemovals,
}

pub(crate) fn build_check_run_plan(
    scope: ReportScope,
    findings: &[LocatedFinding],
    gate_failures: &[String],
    test_removals: &ReviewedTestRemovals,
    options: &CheckRunRequestOptions<'_>,
) -> CheckRunPlan {
    let mut annotations = Vec::new();
    let mut capped = Vec::new();
    let mut unannotated = Vec::new();
    for finding in findings {
        if let Some(location) = matching_changed_location(finding, options.changed_lines) {
            if annotations.len() < options.max_annotations {
                annotations.push(to_annotation(finding, location));
            } else {
                capped.push(finding);
            }
        } else {
            unannotated.push(finding);
        }
    }

    let final_conclusion = resolve_conclusion(findings, gate_failures, options.conclusion_mode);
    let mut title = format_title(findings.len(), annotations.len(), gate_failures.len());
    match test_removals.accepted.len() {
        0 => {}
        1 => title.push_str(", 1 accepted test removal"),
        count => title.push_str(&format!(", {count} accepted test removals")),
    }
    let summary = format_summary(&SummaryInput {
        scope,
        total_findings: findings.len(),
        annotated: annotations.len(),
        max_annotations: options.max_annotations,
        gate_failures,
        capped: &capped,
        unannotated: &unannotated,
        test_removals,
    });

    let mut batches = annotations
        .chunks(CHECK_RUN_ANNOTATIONS_PER_REQUEST)
        .map(<[CheckRunAnnotation]>::to_vec);
    let first_batch = batches.next().unwrap_or_default();
    let remaining_batches: Vec<Vec<CheckRunAnnotation>> = batches.collect();
    let has_updates = !remaining_batches.is_empty();

    let create = CreateCheckRunBody {
        name: options.name.to_owned(),
        head_sha: options.head_sha.to_owned(),
        status: if has_updates {
            CheckRunStatus::InProgress
        } else {
            CheckRunStatus::Completed
        },
        conclusion: (!has_updates).then_some(final_conclusion),
        output: CheckRunOutput {
            title: title.clone(),
            summary: summary.clone(),
            annotations: first_batch,
        },
    };

    let last_update = remaining_batches.len().saturating_sub(1);
    let updates = remaining_batches
        .into_iter()
        .enumerate()
        .map(|(index, batch)| {
            let is_last = index == last_update;
            UpdateCheckRunBody {
                status: is_last.then_some(CheckRunStatus::Completed),
                conclusion: is_last.then_some(final_conclusion),
                output: CheckRunOutput {
                    title: title.clone(),
                    summary: summary.clone(),
                    annotations: batch,
                },
            }
        })
        .collect();

    CheckRunPlan {
        create,
        updates,
        final_conclusion,
    }
}

fn matching_changed_location<'a>(
    finding: &'a LocatedFinding,
    changed_lines: &BTreeMap<String, Vec<CheckRunLineRange>>,
) -> Option<&'a FindingLocation> {
    std::iter::once(&finding.primary)
        .chain(&finding.related)
        .find(|location| location_overlaps_changed_lines(location, changed_lines))
}

fn location_overlaps_changed_lines(
    location: &FindingLocation,
    changed_lines: &BTreeMap<String, Vec<CheckRunLineRange>>,
) -> bool {
    changed_lines.get(&location.path).is_some_and(|ranges| {
        ranges
            .iter()
            .any(|range| range.start <= location.end_line && location.start_line <= range.end)
    })
}

fn to_annotation(finding: &LocatedFinding, location: &FindingLocation) -> CheckRunAnnotation {
    let annotation_level = match finding.level {
        SarifLevel::Error => CheckRunAnnotationLevel::Failure,
        SarifLevel::Warning => CheckRunAnnotationLevel::Warning,
        SarifLevel::Note => CheckRunAnnotationLevel::Notice,
    };
    CheckRunAnnotation {
        path: location.path.clone(),
        start_line: location.start_line,
        end_line: location.end_line,
        annotation_level,
        title: finding.rule_id.clone(),
        message: truncate_utf8_bytes(&finding.message, CHECK_RUN_ANNOTATION_MESSAGE_MAX_BYTES)
            .to_owned(),
    }
}

fn resolve_conclusion(
    findings: &[LocatedFinding],
    gate_failures: &[String],
    mode: CheckRunConclusionMode,
) -> CheckRunConclusion {
    if findings.is_empty() && gate_failures.is_empty() {
        return CheckRunConclusion::Success;
    }
    match mode {
        CheckRunConclusionMode::Auto => {
            if gate_failures.is_empty() {
                CheckRunConclusion::Neutral
            } else {
                CheckRunConclusion::Failure
            }
        }
        CheckRunConclusionMode::Neutral => CheckRunConclusion::Neutral,
        CheckRunConclusionMode::Failure => CheckRunConclusion::Failure,
    }
}

fn finding_noun(count: usize) -> &'static str {
    if count == 1 { "Finding" } else { "Findings" }
}

fn format_title(total_findings: usize, annotated: usize, gate_failures: usize) -> String {
    let findings_part = if total_findings == 0 {
        "No Findings".to_owned()
    } else {
        format!(
            "{total_findings} {}, {annotated} on changed lines",
            finding_noun(total_findings)
        )
    };
    if gate_failures == 0 {
        findings_part
    } else {
        let failure_noun = if gate_failures == 1 {
            "failure"
        } else {
            "failures"
        };
        format!("{findings_part}, {gate_failures} gate {failure_noun}")
    }
}

fn format_summary(input: &SummaryInput<'_>) -> String {
    let mut summary = format_lead_line(input);
    let gate_entries: Vec<String> = input
        .gate_failures
        .iter()
        .map(|failure| format!("- {}", prose(failure)))
        .collect();
    let capped_heading = format!(
        "Additional Findings on changed lines (above the {}-annotation limit):",
        input.max_annotations
    );
    let capped_entries: Vec<String> = input.capped.iter().copied().map(format_bullet).collect();
    let unannotated_entries: Vec<String> = input
        .unannotated
        .iter()
        .copied()
        .map(format_bullet)
        .collect();

    let [accepted, unmatched] = input
        .test_removals
        .sections()
        .map(|(heading, _, removals)| {
            let entries: Vec<String> = removals.iter().map(format_test_removal).collect();
            (format!("{heading}:"), entries)
        });

    let sections: [(&str, &[String]); 5] = [
        (&accepted.0, &accepted.1),
        ("Gate failures:", &gate_entries),
        (&unmatched.0, &unmatched.1),
        (&capped_heading, &capped_entries),
        (
            "Not annotated (outside changed lines or file shifted between head SHA and merge commit):",
            &unannotated_entries,
        ),
    ];

    for (heading, entries) in sections {
        if !append_section(&mut summary, heading, entries) {
            return summary;
        }
    }
    summary
}

fn format_lead_line(input: &SummaryInput<'_>) -> String {
    if input.total_findings == 0 {
        return match input.scope {
            ReportScope::Diff => "codeint diff found no new Findings.".to_owned(),
            ReportScope::Check => "codeint check found no Findings.".to_owned(),
        };
    }
    let verb = if input.annotated == 1 { "is" } else { "are" };
    let noun = finding_noun(input.total_findings);
    match input.scope {
        ReportScope::Diff => format!(
            "codeint diff found {} new {noun}; {} {verb} annotated on changed lines.",
            input.total_findings, input.annotated
        ),
        ReportScope::Check => format!(
            "codeint check found {} {noun}; {} {verb} annotated on changed lines.",
            input.total_findings, input.annotated
        ),
    }
}

fn append_section(summary: &mut String, heading: &str, entries: &[String]) -> bool {
    if entries.is_empty() {
        return true;
    }
    let header_block = format!("\n\n{heading}\n");
    if !can_append(summary, header_block.len()) {
        append_truncated(summary);
        return false;
    }
    summary.push_str(&header_block);
    for entry in entries {
        let line = format!("\n{entry}");
        if !can_append(summary, line.len()) {
            append_truncated(summary);
            return false;
        }
        summary.push_str(&line);
    }
    true
}

fn format_test_removal(entry: &AcceptedTestRemoval) -> String {
    let shortened = with_short_reason(entry);
    let escaped = AcceptedTestRemoval {
        path: code(&shortened.path),
        reason: prose(&shortened.reason),
        ..shortened
    };
    format!("- {escaped}")
}

fn format_bullet(finding: &LocatedFinding) -> String {
    format!(
        "- {} {}:{}: {}",
        code(&finding.rule_id),
        code(&finding.primary.path),
        finding.primary.start_line,
        prose(&finding.message)
    )
}

fn can_append(summary: &str, addition_bytes: usize) -> bool {
    let reserve = SUMMARY_TRUNCATED_LINE.len() + 1;
    summary
        .len()
        .saturating_add(addition_bytes)
        .saturating_add(reserve)
        <= CHECK_RUN_SUMMARY_MAX_BYTES
}

fn append_truncated(summary: &mut String) {
    let reserve = SUMMARY_TRUNCATED_LINE.len() + 1;
    let limit = CHECK_RUN_SUMMARY_MAX_BYTES.saturating_sub(reserve);
    if summary.len() > limit {
        let cut = truncate_utf8_bytes(summary, limit).len();
        summary.truncate(cut);
    }
    summary.push('\n');
    summary.push_str(SUMMARY_TRUNCATED_LINE);
}

fn truncate_utf8_bytes(text: &str, max_bytes: usize) -> &str {
    if text.len() <= max_bytes {
        return text;
    }
    let mut end = max_bytes;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}
