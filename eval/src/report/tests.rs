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
    assert_eq!(recall_percent(&count(0, 0, 0)), "100.00% (0/0)");
    assert_eq!(precision_percent(&count(0, 0, 0)), "100.00% (0/0)");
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
fn recall_cells_render_recall_and_precision_side_by_side() {
    let recall = LanguageRecall {
        files_compared: 2,
        functions: count(98, 100, 99),
        decision_points: count(49, 50, 50),
        imports: count(10, 10, 10),
        oracle_unparsable_files: Vec::new(),
        unexpected_unparsable_files: Vec::new(),
        unmeasured_files: Vec::new(),
    };
    assert_eq!(
        recall_cells(Some(&recall)),
        "98.00% (98/100) | 98.98% (98/99) | 98.00% (49/50) | 98.00% (49/50) | 100.00% (10/10) | 100.00% (10/10) | 0 | 0 | 0"
    );
    assert_eq!(recall_cells(None), "- | - | - | - | - | - | - | - | -");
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
