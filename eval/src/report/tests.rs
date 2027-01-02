use super::*;

fn count(matched: u64, total: u64, actual: u64) -> RecallCount {
    RecallCount {
        matched,
        total,
        actual,
    }
}

#[test]
fn a_percentage_below_the_bar_never_displays_as_the_bar() {
    assert_eq!(
        recall_percent(&count(48_999, 50_000, 50_000)),
        "97.99% (48999/50000)"
    );
    assert_eq!(
        recall_percent(&count(979_999, 1_000_000, 1_000_000)),
        "97.99% (979999/1000000)"
    );
    assert_eq!(
        precision_percent(&count(48_999, 48_999, 50_000)),
        "97.99% (48999/50000)"
    );
}

#[test]
fn a_percentage_at_or_above_the_bar_displays_its_value() {
    assert_eq!(
        recall_percent(&count(49_000, 50_000, 50_000)),
        "98.00% (49000/50000)"
    );
    assert_eq!(
        precision_percent(&count(49_000, 49_000, 50_000)),
        "98.00% (49000/50000)"
    );
    assert_eq!(recall_percent(&count(1, 1, 1)), "100.00% (1/1)");
    assert_eq!(recall_percent(&count(0, 0, 0)), "-");
    assert_eq!(precision_percent(&count(0, 0, 0)), "-");
    assert_eq!(recall_percent(&count(0, 7, 0)), "0.00% (0/7)");
    assert_eq!(precision_percent(&count(0, 0, 7)), "0.00% (0/7)");
}

#[test]
fn precision_percent_renders_dash_when_legacy_actual_is_missing() {
    let legacy: RecallCount =
        serde_json::from_str(r#"{"matched":448532,"total":448532}"#).expect("legacy recall count");
    assert_eq!(precision_percent(&legacy), "-");
}

#[test]
fn fact_cells_show_the_share_found_the_share_correct_and_the_examples() {
    assert_eq!(
        count_cells(Some(&count(98, 100, 99))),
        "98.00% (98/100) | 98.98% (98/99) | 100"
    );
    assert_eq!(count_cells(Some(&count(0, 0, 0))), "- | - | 0");
    assert_eq!(count_cells(Some(&count(0, 0, 7))), "- | 0.00% (0/7) | 0");
    assert_eq!(count_cells(None), "- | - | -");
}

#[test]
fn a_reason_never_breaks_the_fact_table() {
    let score = FactScore {
        result: crate::result::EvaluationResult::Fail,
        reason: Some("case \"pipe\": codeint reads 0 of a|b\nnot 1".to_owned()),
        cases: CaseTally {
            passed: 0,
            total: 1,
        },
    };

    assert_eq!(
        fact_result(&score),
        "FAIL: case \"pipe\": codeint reads 0 of a\\|b not 1"
    );
    assert_eq!(case_cell(score.cases), "0 of 1 pass");
}

#[test]
fn the_audit_review_is_labelled_agent_reviewed_with_per_category_rates() {
    let review = AuditReview {
        reviewer: "agent".to_owned(),
        categories: vec![crate::review::CategoryReview {
            category: AuditCategory::FlaggedLines,
            sampled: 100,
            reviewed: 100,
            false_positives: 3,
            false_positive_percent: 3.0,
        }],
    };
    let mut out = String::new();
    write_audit_review(&mut out, Some(&review));
    assert!(out.contains("agent-reviewed"), "{out}");
    assert!(!out.contains("human-audited"), "{out}");
    assert!(
        out.contains("| Flagged lines | 100 | 100 | 3 | 3.00% |"),
        "{out}"
    );
    let mut empty = String::new();
    write_audit_review(&mut empty, None);
    assert_eq!(empty, "");
}

#[test]
fn case_study_repository_urls_are_autolinked_not_bare() {
    let study = CaseStudyResult {
        name: "owner/repo abc1234".to_owned(),
        url: "https://github.com/owner/repo".to_owned(),
        change: "Refactor module".to_owned(),
        before: None,
        after: None,
        error: None,
    };
    let mut out = String::new();
    write_case_studies(&mut out, &[study]);
    assert!(
        out.contains("Repository: <https://github.com/owner/repo>"),
        "{out}"
    );
}

#[test]
fn header_and_panels_render_calibration_provenance() {
    use std::collections::BTreeMap;

    use crate::result::EvaluationResult;
    use crate::stats::Distribution;
    use crate::summary::{MachineProfile, MetricCalibration, PanelMetric, PerformanceSummary};

    let mut metrics = BTreeMap::new();
    metrics.insert(
        "erosion".to_owned(),
        PanelMetric {
            version: 2,
            distribution: Distribution::of(&[0.1, 0.5]).expect("distribution"),
        },
    );
    let summary = EvaluationSummary {
        schema_version: 5,
        measured_on: "2026-12-02".to_owned(),
        codeint_version: "codeint 0.10.3".to_owned(),
        binary_commit: Some("deadbeef1234".to_owned()),
        dataset: Some("eval/panels.json".to_owned()),
        metric_versions: [("erosion".to_owned(), 2)].into_iter().collect(),
        metric_calibrations: BTreeMap::new(),
        machine: MachineProfile {
            os: "macos".to_owned(),
            arch: "aarch64".to_owned(),
            logical_cpus: 10,
            cpu_model: None,
            memory_bytes: None,
        },
        runs_per_repository: 1,
        recall_bar: 0.98,
        precision_bar: 0.98,
        result: EvaluationResult::Pass,
        languages: Vec::new(),
        performance: PerformanceSummary {
            largest_repository: None,
            largest_production_lines: None,
            largest_median_wall_seconds: None,
            largest_peak_rss_bytes: None,
            highest_peak_rss_bytes: None,
            median_production_lines_per_second: None,
        },
        panels: vec![PanelSummary {
            language: "rust".to_owned(),
            panel: None,
            repositories: 2,
            small: 1,
            medium: 1,
            large: 0,
            calibration: None,
            metrics,
        }],
        repositories: Vec::new(),
        case_studies: Vec::new(),
        audit: Vec::new(),
        audit_review: None,
    };

    let markdown = render_markdown(&summary);
    assert!(
        markdown.contains("Binary: `codeint 0.10.3` (commit `deadbeef1234`)."),
        "{markdown}"
    );
    assert!(
        markdown.contains("Manifest: `eval/panels.json`"),
        "{markdown}"
    );
    assert!(
        markdown.contains("Calibration provenance: measured on 2026-12-02 with `codeint 0.10.3` (commit `deadbeef1234`) on `eval/panels.json` (Erosion v2)."),
        "{markdown}"
    );

    let mut summary = summary;
    summary
        .metric_versions
        .insert("import_cycles".to_owned(), 3);
    summary.metric_calibrations.insert(
        "import_cycles".to_owned(),
        MetricCalibration {
            measured_on: "2026-12-03".to_owned(),
            codeint_version: "codeint 0.10.4".to_owned(),
            binary_commit: "abcdef123456".to_owned(),
            note: Some(
                "The Python measurements succeeded and the import oracle failed.".to_owned(),
            ),
        },
    );
    let mixed = render_markdown(&summary);
    assert!(mixed.contains("Original evaluation result: PASS."));
    assert!(mixed.contains("on `eval/panels.json` (Erosion v2)."));
    assert!(mixed.contains(
        "Import cycles v3 calibration: measured on 2026-12-03 with `codeint 0.10.4` (commit `abcdef123456`) on `eval/panels.json`."
    ));
    assert!(mixed.contains("The Python measurements succeeded and the import oracle failed."));

    summary.panels[0].calibration = Some(MetricCalibration {
        measured_on: "2026-12-10".to_owned(),
        codeint_version: "codeint 0.10.7".to_owned(),
        binary_commit: "667a53b6b3d9".to_owned(),
        note: None,
    });
    let panel_calibrated = render_markdown(&summary);
    assert!(panel_calibrated.contains(
        "rust calibration: measured on 2026-12-10 with `codeint 0.10.7` (commit `667a53b6b3d9`) on `eval/panels.json`."
    ));
}
