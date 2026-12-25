use std::collections::BTreeMap;

use codeint_config::{
    CHECK_RUN_ANNOTATIONS_PER_REQUEST, CHECK_RUN_SUMMARY_MAX_BYTES, CheckRunConclusionMode,
};

use super::{
    CheckRunAnnotationLevel, CheckRunConclusion, CheckRunLineRange, CheckRunRequestOptions,
    CheckRunStatus, ReportScope, build_check_run_plan,
};
use crate::diff::ReviewedTestRemovals;
use crate::sarif::{FindingLocation, LocatedFinding, SarifLevel};

fn finding(rule_id: &str, path: &str, start_line: u32, end_line: u32, msg: &str) -> LocatedFinding {
    LocatedFinding {
        rule_id: rule_id.to_owned(),
        level: SarifLevel::Note,
        message: msg.to_owned(),
        primary: FindingLocation {
            path: path.to_owned(),
            start_line,
            end_line,
        },
        related: Vec::new(),
    }
}

#[test]
fn clean_report_produces_single_completed_success_post() {
    let changed = BTreeMap::new();
    let plan = build_check_run_plan(
        ReportScope::Diff,
        &[],
        &[],
        &ReviewedTestRemovals::default(),
        &CheckRunRequestOptions {
            name: "codeint",
            head_sha: "abc123",
            conclusion_mode: CheckRunConclusionMode::Failure,
            max_annotations: 250,
            changed_lines: &changed,
        },
    );
    assert!(plan.updates.is_empty());
    assert_eq!(plan.create.name, "codeint");
    assert_eq!(plan.create.head_sha, "abc123");
    assert_eq!(plan.create.status, CheckRunStatus::Completed);
    assert_eq!(plan.create.conclusion, Some(CheckRunConclusion::Success));
    assert_eq!(plan.create.output.title, "No Findings");
    assert!(plan.create.output.annotations.is_empty());
}

#[test]
fn batches_annotations_at_50_per_request_and_caps_total_with_overflow_summarized() {
    let mut changed = BTreeMap::new();
    changed.insert(
        "src/app.ts".to_owned(),
        vec![CheckRunLineRange { start: 1, end: 200 }],
    );
    let findings: Vec<LocatedFinding> = (1..=115)
        .map(|line| finding("verbosity", "src/app.ts", line, line, "Flagged line."))
        .collect();

    let plan = build_check_run_plan(
        ReportScope::Diff,
        &findings,
        &[],
        &ReviewedTestRemovals::default(),
        &CheckRunRequestOptions {
            name: "codeint",
            head_sha: "abc123",
            conclusion_mode: CheckRunConclusionMode::Auto,
            max_annotations: 110,
            changed_lines: &changed,
        },
    );

    assert_eq!(plan.updates.len(), 2);
    assert_eq!(plan.create.status, CheckRunStatus::InProgress);
    assert_eq!(plan.create.conclusion, None);
    assert_eq!(
        plan.create.output.annotations.len(),
        CHECK_RUN_ANNOTATIONS_PER_REQUEST
    );
    assert_eq!(
        plan.create.output.annotations[0].annotation_level,
        CheckRunAnnotationLevel::Notice
    );
    assert!(
        plan.create
            .output
            .summary
            .contains("above the 110-annotation limit")
    );
    assert!(plan.create.output.summary.contains("`src/app.ts`:115"));

    assert_eq!(plan.updates[0].status, None);
    assert_eq!(plan.updates[0].conclusion, None);
    assert_eq!(
        plan.updates[0].output.annotations.len(),
        CHECK_RUN_ANNOTATIONS_PER_REQUEST
    );

    assert_eq!(plan.updates[1].status, Some(CheckRunStatus::Completed));
    assert_eq!(
        plan.updates[1].conclusion,
        Some(CheckRunConclusion::Neutral)
    );
    assert_eq!(plan.updates[1].output.annotations.len(), 10);
}

#[test]
fn annotates_related_location_when_primary_location_is_unchanged() {
    let mut changed = BTreeMap::new();
    changed.insert(
        "src/modified.ts".to_owned(),
        vec![CheckRunLineRange { start: 10, end: 20 }],
    );
    let clone_finding = LocatedFinding {
        rule_id: "duplication".to_owned(),
        level: SarifLevel::Note,
        message: "Clone group of 80 tokens in 2 fragments.".to_owned(),
        primary: FindingLocation {
            path: "src/earlier.ts".to_owned(),
            start_line: 1,
            end_line: 12,
        },
        related: vec![FindingLocation {
            path: "src/modified.ts".to_owned(),
            start_line: 12,
            end_line: 24,
        }],
    };

    let plan = build_check_run_plan(
        ReportScope::Diff,
        &[clone_finding],
        &[],
        &ReviewedTestRemovals::default(),
        &CheckRunRequestOptions {
            name: "codeint",
            head_sha: "abc123",
            conclusion_mode: CheckRunConclusionMode::Auto,
            max_annotations: 250,
            changed_lines: &changed,
        },
    );

    assert_eq!(plan.create.output.annotations.len(), 1);
    let ann = &plan.create.output.annotations[0];
    assert_eq!(ann.path, "src/modified.ts");
    assert_eq!(ann.start_line, 12);
    assert_eq!(ann.end_line, 24);
}

#[test]
fn truncates_oversized_utf8_summary_within_65535_byte_limit() {
    let changed = BTreeMap::new();
    let long_message = "é".repeat(500);
    let findings: Vec<LocatedFinding> = (1..=120)
        .map(|line| finding("verbosity", "src/big.ts", line, line, &long_message))
        .collect();

    let plan = build_check_run_plan(
        ReportScope::Diff,
        &findings,
        &["gate failure one".to_owned()],
        &ReviewedTestRemovals::default(),
        &CheckRunRequestOptions {
            name: "codeint",
            head_sha: "abc123",
            conclusion_mode: CheckRunConclusionMode::Auto,
            max_annotations: 250,
            changed_lines: &changed,
        },
    );

    let summary = plan.summary();
    assert!(summary.len() <= CHECK_RUN_SUMMARY_MAX_BYTES);
    assert!(summary.ends_with("- and more; see the full codeint report."));
    assert_eq!(plan.final_conclusion, CheckRunConclusion::Failure);
}

#[test]
fn conclusion_matrix_matches_auto_neutral_and_failure_rules() {
    let changed = BTreeMap::new();
    let one_finding = vec![finding("erosion", "src/a.ts", 1, 1, "Eroded function.")];
    let one_gate = vec!["Production erosion exceeded budget.".to_owned()];

    let run = |f: &[LocatedFinding], g: &[String], mode: CheckRunConclusionMode| {
        build_check_run_plan(
            ReportScope::Diff,
            f,
            g,
            &ReviewedTestRemovals::default(),
            &CheckRunRequestOptions {
                name: "codeint",
                head_sha: "abc",
                conclusion_mode: mode,
                max_annotations: 250,
                changed_lines: &changed,
            },
        )
        .final_conclusion
    };

    assert_eq!(
        run(&[], &[], CheckRunConclusionMode::Auto),
        CheckRunConclusion::Success
    );
    assert_eq!(
        run(&[], &[], CheckRunConclusionMode::Failure),
        CheckRunConclusion::Success
    );
    assert_eq!(
        run(&one_finding, &[], CheckRunConclusionMode::Auto),
        CheckRunConclusion::Neutral
    );
    assert_eq!(
        run(&one_finding, &[], CheckRunConclusionMode::Neutral),
        CheckRunConclusion::Neutral
    );
    assert_eq!(
        run(&one_finding, &[], CheckRunConclusionMode::Failure),
        CheckRunConclusion::Failure
    );
    assert_eq!(
        run(&one_finding, &one_gate, CheckRunConclusionMode::Auto),
        CheckRunConclusion::Failure
    );
    assert_eq!(
        run(&one_finding, &one_gate, CheckRunConclusionMode::Neutral),
        CheckRunConclusion::Neutral
    );
    assert_eq!(
        run(&one_finding, &one_gate, CheckRunConclusionMode::Failure),
        CheckRunConclusion::Failure
    );
    assert_eq!(
        run(&[], &one_gate, CheckRunConclusionMode::Auto),
        CheckRunConclusion::Failure
    );
}
