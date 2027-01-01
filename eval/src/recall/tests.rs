use super::*;
use codeint_model::SourceSet;

fn measured(path: &str, functions: Vec<[u32; 3]>, imports: &[&str]) -> LoweredFile {
    LoweredFile {
        path: path.to_owned(),
        outcome: LoweredOutcome::Measured {
            source_set: SourceSet::Production,
            functions,
            imports: imports.iter().map(|import| (*import).to_owned()).collect(),
            rejected_statements: 0,
        },
    }
}

fn oracle_file(path: &str, functions: Vec<[u32; 3]>, imports: &[&str]) -> OracleFile {
    OracleFile {
        path: path.to_owned(),
        functions: Some(functions),
        imports: Some(imports.iter().map(|import| (*import).to_owned()).collect()),
        error: None,
    }
}

#[test]
fn recall_matches_functions_by_span_and_caps_decision_points_at_the_oracle_count() {
    let lowered = vec![
        measured("a.py", vec![[1, 4, 3], [6, 9, 1]], &["os", "sys"]),
        LoweredFile {
            path: "b.py".to_owned(),
            outcome: LoweredOutcome::Unparsable,
        },
    ];
    let oracle = vec![
        oracle_file(
            "a.py",
            vec![[1, 4, 2], [6, 9, 2], [11, 12, 1]],
            &["os", "json"],
        ),
        oracle_file("b.py", Vec::new(), &[]),
        OracleFile {
            path: "c.py".to_owned(),
            functions: None,
            imports: None,
            error: Some("invalid syntax".to_owned()),
        },
    ];
    let recall = LanguageRecall::compare(&oracle, &lowered);
    assert_eq!(recall.files_compared, 1);
    assert_eq!(
        recall.functions,
        RecallCount {
            matched: 2,
            total: 3,
            actual: 2,
        }
    );
    assert_eq!(
        recall.decision_points,
        RecallCount {
            matched: 3,
            total: 5,
            actual: 4,
        }
    );
    assert_eq!(
        recall.imports,
        RecallCount {
            matched: 1,
            total: 2,
            actual: 2,
        }
    );
    assert_eq!(recall.oracle_unparsable_files, vec!["c.py".to_owned()]);
    assert_eq!(recall.unexpected_unparsable_files, vec!["b.py".to_owned()]);
    assert!(!recall.meets_bar());
}

#[test]
fn recall_meets_the_bar_at_ninety_eight_percent_with_no_unexpected_unparsable_files() {
    let mut recall = LanguageRecall {
        functions: RecallCount {
            matched: 98,
            total: 100,
            actual: 98,
        },
        ..LanguageRecall::default()
    };
    assert!(recall.meets_bar());
    recall.functions.matched = 97;
    assert!(!recall.meets_bar());
    assert_eq!(RecallCount::default().ratio(), 1.0);
    assert_eq!(RecallCount::default().precision(), 1.0);
}

#[test]
fn recall_counts_oracle_items_in_unmeasured_files_as_misses() {
    let lowered = vec![
        LoweredFile {
            path: "latin.php".to_owned(),
            outcome: LoweredOutcome::NotMeasured,
        },
        measured("a.php", vec![[1, 2, 1]], &[]),
    ];
    let oracle = vec![
        oracle_file("latin.php", vec![[3, 5, 2]], &["a"]),
        oracle_file("a.php", vec![[1, 2, 1]], &[]),
    ];
    let recall = LanguageRecall::compare(&oracle, &lowered);
    assert_eq!(recall.unmeasured_files, vec!["latin.php".to_owned()]);
    assert_eq!(
        recall.functions,
        RecallCount {
            matched: 1,
            total: 2,
            actual: 1,
        }
    );
    assert_eq!(
        recall.decision_points,
        RecallCount {
            matched: 1,
            total: 3,
            actual: 1,
        }
    );
    assert_eq!(
        recall.imports,
        RecallCount {
            matched: 0,
            total: 1,
            actual: 0,
        }
    );
    assert!(!recall.meets_bar());
}

fn shared_span_scores(codeint: Vec<[u32; 3]>, oracle: Vec<[u32; 3]>) -> [u64; 4] {
    let recall = LanguageRecall::compare(
        &[oracle_file("a.py", oracle, &[])],
        &[measured("a.py", codeint, &[])],
    );
    [
        recall.functions.matched,
        recall.functions.total,
        recall.decision_points.matched,
        recall.decision_points.total,
    ]
}

#[test]
fn functions_that_share_a_line_span_pair_without_losing_decision_points() {
    let shared = vec![[1, 1, 0], [1, 1, 1]];

    assert_eq!(shared_span_scores(shared.clone(), shared), [2, 2, 1, 1]);
}

#[test]
fn functions_that_share_a_line_span_never_earn_more_than_the_oracle_decision_points() {
    let scores = shared_span_scores(vec![[1, 1, 3], [1, 1, 0]], vec![[1, 1, 1], [1, 1, 0]]);

    assert_eq!(scores, [2, 2, 1, 1]);
}

#[test]
fn a_shared_span_with_fewer_codeint_functions_matches_only_what_codeint_has() {
    let scores = shared_span_scores(vec![[1, 1, 1]], vec![[1, 1, 0], [1, 1, 1]]);

    assert_eq!(scores, [1, 2, 1, 1]);
}

fn compare_single(
    expected_fns: Vec<[u32; 3]>,
    expected_imports: &[&str],
    actual_fns: Vec<[u32; 3]>,
    actual_imports: &[&str],
) -> LanguageRecall {
    LanguageRecall::compare(
        &[oracle_file("a.py", expected_fns, expected_imports)],
        &[measured("a.py", actual_fns, actual_imports)],
    )
}

fn assert_scores(recall: &LanguageRecall, expected: [(f64, f64); 3], passes: bool) {
    let actual = [
        (recall.functions.recall(), recall.functions.precision()),
        (
            recall.decision_points.recall(),
            recall.decision_points.precision(),
        ),
        (recall.imports.recall(), recall.imports.precision()),
    ];
    assert_eq!(actual, expected);
    assert_eq!(recall.meets_bar(), passes);
}

#[test]
fn extra_functions_extra_imports_and_inflated_decision_points_fail_the_precision_bar() {
    let extra_function = compare_single(
        vec![[1, 3, 1]],
        &["os"],
        vec![[1, 3, 1], [5, 7, 1]],
        &["os"],
    );
    assert_scores(&extra_function, [(1.0, 0.5), (1.0, 0.5), (1.0, 1.0)], false);

    let extra_import = compare_single(vec![[1, 3, 1]], &["os"], vec![[1, 3, 1]], &["os", "sys"]);
    assert_scores(&extra_import, [(1.0, 1.0), (1.0, 1.0), (1.0, 0.5)], false);

    let inflated_decisions = compare_single(vec![[1, 3, 1]], &["os"], vec![[1, 3, 3]], &["os"]);
    assert_scores(
        &inflated_decisions,
        [(1.0, 1.0), (1.0, 1.0 / 3.0), (1.0, 1.0)],
        false,
    );
}

#[test]
fn exact_agreement_and_under_counting_score_recall_and_precision() {
    let exact = compare_single(
        vec![[1, 4, 2]],
        &["os", "sys"],
        vec![[1, 4, 2]],
        &["os", "sys"],
    );
    assert_scores(&exact, [(1.0, 1.0), (1.0, 1.0), (1.0, 1.0)], true);

    let under = compare_single(
        vec![[1, 4, 2], [6, 9, 2]],
        &["os", "sys"],
        vec![[1, 4, 1]],
        &["os"],
    );
    assert_scores(&under, [(0.5, 1.0), (0.25, 1.0), (0.5, 1.0)], false);
}

#[test]
fn empty_expected_files_score_one_when_actual_is_empty_and_zero_when_actual_is_positive() {
    let both_empty = compare_single(Vec::new(), &[], Vec::new(), &[]);
    assert_scores(&both_empty, [(1.0, 1.0), (1.0, 1.0), (1.0, 1.0)], true);

    let extra_on_empty = compare_single(Vec::new(), &[], vec![[1, 2, 1]], &["os"]);
    assert_scores(&extra_on_empty, [(1.0, 0.0), (1.0, 0.0), (1.0, 0.0)], false);
}

#[test]
fn precision_enforces_the_ninety_eight_percent_boundary_for_all_three_dimensions() {
    let at_bar = RecallCount {
        matched: 98,
        total: 98,
        actual: 100,
    };
    let below_bar = RecallCount {
        matched: 97,
        total: 97,
        actual: 100,
    };
    let passing = LanguageRecall {
        functions: at_bar.clone(),
        decision_points: at_bar.clone(),
        imports: at_bar.clone(),
        ..LanguageRecall::default()
    };
    assert!(passing.meets_bar());

    for mut failing in [
        LanguageRecall {
            functions: below_bar.clone(),
            ..passing.clone()
        },
        LanguageRecall {
            decision_points: below_bar.clone(),
            ..passing.clone()
        },
        LanguageRecall {
            imports: below_bar,
            ..passing
        },
    ] {
        assert!(!failing.meets_bar());
        failing.absorb("repo", &LanguageRecall::default());
        assert!(!failing.meets_bar());
    }
}

#[test]
fn legacy_recall_count_json_without_actual_field_deserializes() {
    let parsed: RecallCount = serde_json::from_str(r#"{"matched":98,"total":100}"#).expect("json");
    assert_eq!(
        parsed,
        RecallCount {
            matched: 98,
            total: 100,
            actual: 0,
        }
    );
    assert!(!parsed.has_actual());
    assert_eq!(parsed.precision(), 0.0);
    let recall = LanguageRecall {
        functions: parsed,
        ..LanguageRecall::default()
    };
    assert!(!recall.meets_bar());
}

#[test]
fn empty_or_truncated_oracle_output_fails_meets_bar() {
    assert!(!LanguageRecall::default().meets_bar());
    assert!(!LanguageRecall::compare(&[], &[]).meets_bar());

    let lowered = vec![
        measured("a.py", vec![[1, 3, 1]], &["os"]),
        measured("b.py", vec![[1, 2, 0]], &[]),
    ];
    let empty_oracle = LanguageRecall::compare(&[], &lowered);
    assert_eq!(
        empty_oracle.missing_oracle_files,
        vec!["a.py".to_owned(), "b.py".to_owned()]
    );
    assert!(!empty_oracle.meets_bar());

    let truncated_oracle =
        LanguageRecall::compare(&[oracle_file("a.py", vec![[1, 3, 1]], &["os"])], &lowered);
    assert_eq!(truncated_oracle.files_compared, 1);
    assert_eq!(
        truncated_oracle.missing_oracle_files,
        vec!["b.py".to_owned()]
    );
    assert!(!truncated_oracle.meets_bar());

    let mut aggregated = compare_single(vec![[1, 3, 1]], &["os"], vec![[1, 3, 1]], &["os"]);
    assert!(aggregated.meets_bar());
    aggregated.absorb("owner/repo", &truncated_oracle);
    assert_eq!(
        aggregated.missing_oracle_files,
        vec!["owner/repo b.py".to_owned()]
    );
    assert!(!aggregated.meets_bar());
}
