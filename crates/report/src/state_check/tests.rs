use codeint_config::{
    BASELINE_PATH, DEFAULT_RATCHET_PATH, StateCheckComparison, StateCheckFormat,
    StateCheckViolation,
};
use serde_json::Value;

use crate::{
    BaseCommit, Head, HeadCommit, ReportSchemaKind, STATE_CHECK_SCHEMA_VERSION, StateCheckReport,
    validate_report_json,
};

#[test]
fn passing_and_failing_state_check_reports_validate_against_schema_and_render_all_formats() {
    let passing = StateCheckReport::from_comparison(
        BaseCommit {
            git_ref: "main".to_owned(),
            merge_base: "abc1234".to_owned(),
        },
        Head::WorkingTree,
        DEFAULT_RATCHET_PATH,
        BASELINE_PATH,
        StateCheckComparison::default(),
    );
    assert_eq!(passing.schema_version, STATE_CHECK_SCHEMA_VERSION);
    assert!(passing.passed);
    assert!(passing.failure_messages().is_empty());

    let passing_json: Value =
        serde_json::from_str(&passing.render(StateCheckFormat::Json).expect("json")).expect("json");
    validate_report_json(ReportSchemaKind::StateCheck, &passing_json)
        .expect("passing state check validates");
    let passing_toon = passing.render(StateCheckFormat::Toon).expect("toon");
    let decoded_passing: Value = toon_format::decode_default(&passing_toon).expect("decode toon");
    assert_eq!(decoded_passing, passing_json);
    let passing_text = passing.render(StateCheckFormat::Text).expect("text");
    assert!(passing_text.contains("state check: PASS"));
    assert!(passing_text.contains("head: working tree"));
    assert!(passing_text.contains("violations: none"));

    let failing = StateCheckReport::from_comparison(
        BaseCommit {
            git_ref: "origin/main".to_owned(),
            merge_base: "1111111".to_owned(),
        },
        Head::Commit(HeadCommit {
            git_ref: "feature".to_owned(),
            commit: "2222222".to_owned(),
        }),
        DEFAULT_RATCHET_PATH,
        BASELINE_PATH,
        StateCheckComparison {
            violations: vec![
                StateCheckViolation::RatchetFileDeleted {
                    path: DEFAULT_RATCHET_PATH.to_owned(),
                },
                StateCheckViolation::RatchetEntryRemoved {
                    source_set: Some("production".to_owned()),
                    metric: "duplication".to_owned(),
                    base_ceiling: 0.1,
                    metric_version: 2,
                },
                StateCheckViolation::RatchetCeilingRaised {
                    source_set: None,
                    metric: "unused_dependencies".to_owned(),
                    base_ceiling: 0.05,
                    head_ceiling: 0.2,
                    metric_version: 1,
                },
                StateCheckViolation::BaselineFindingsAdded {
                    source_set: Some("production".to_owned()),
                    metric: "erosion".to_owned(),
                    base_count: 1,
                    head_count: 2,
                    added_count: 1,
                    added_ids: vec!["finding-2".to_owned()],
                    metric_version: 1,
                },
            ],
        },
    );
    assert!(!failing.passed);
    assert_eq!(failing.failure_messages().len(), 4);

    let failing_json: Value =
        serde_json::from_str(&failing.render(StateCheckFormat::Json).expect("json")).expect("json");
    validate_report_json(ReportSchemaKind::StateCheck, &failing_json)
        .expect("failing state check validates");
    let failing_toon = failing.render(StateCheckFormat::Toon).expect("toon");
    let decoded_failing: Value = toon_format::decode_default(&failing_toon).expect("decode toon");
    assert_eq!(decoded_failing, failing_json);
    let failing_text = failing.render(StateCheckFormat::Text).expect("text");
    assert!(failing_text.contains("state check: FAIL"));
    assert!(failing_text.contains("head: feature (2222222)"));
    assert!(failing_text.contains("violations (4):"));
}
