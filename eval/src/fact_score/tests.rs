use super::*;
use crate::recall::RecallCount;

const PASSING_CASE: CaseOutcome = CaseOutcome {
    fact: Fact::Imports,
    has_example: true,
    oracle_answer: OracleAnswer::Sent,
    failure: None,
};

fn compared(matched: u64, total: u64, actual: u64) -> LanguageRecall {
    LanguageRecall {
        files_compared: 1,
        facts: [(
            Fact::Imports,
            RecallCount {
                matched,
                total,
                actual,
            },
        )]
        .into(),
        ..LanguageRecall::default()
    }
}

fn imports_score(
    status: OracleStatus,
    recall: Option<&LanguageRecall>,
    cases: &[CaseOutcome],
) -> (EvaluationResult, String) {
    let scores = score_facts(&LanguageEvidence {
        reported: &Fact::ALL,
        oracle_status: status,
        recall,
        repositories: recall
            .map(|recall| ("owner/a", recall))
            .into_iter()
            .collect(),
        cases,
    });
    let score = &scores[&Fact::Imports];
    (score.result, score.reason.clone().unwrap_or_default())
}

#[test]
fn a_fact_that_codeint_invents_where_the_oracle_finds_none_fails() {
    assert_eq!(
        imports_score(
            OracleStatus::Measured,
            Some(&compared(0, 0, 3)),
            &[PASSING_CASE]
        ),
        (
            EvaluationResult::Fail,
            "below the bar in owner/a".to_owned()
        )
    );
}

#[test]
fn a_case_that_expects_nothing_does_not_prove_a_fact_without_an_example() {
    let negative = CaseOutcome {
        has_example: false,
        ..PASSING_CASE
    };

    assert_eq!(
        imports_score(
            OracleStatus::Measured,
            Some(&compared(0, 0, 0)),
            &[negative]
        ),
        (
            EvaluationResult::NotChecked,
            "no example in the pinned repositories or in a hand-written case".to_owned()
        )
    );
}

#[test]
fn a_passing_case_proves_nothing_without_an_oracle_but_a_failing_one_still_fails() {
    let failing = CaseOutcome {
        failure: Some("case \"a\": codeint cannot parse it".to_owned()),
        ..PASSING_CASE
    };
    for (status, gap) in [
        (OracleStatus::NotApplicable, "no Oracle compares it"),
        (OracleStatus::Skipped, "the Oracle was skipped"),
    ] {
        assert_eq!(
            imports_score(status, None, &[PASSING_CASE]),
            (EvaluationResult::NotChecked, gap.to_owned())
        );
        assert_eq!(
            imports_score(status, None, std::slice::from_ref(&failing)).0,
            EvaluationResult::Fail
        );
    }
}

#[test]
fn a_fact_that_the_oracle_sends_for_repositories_but_not_for_a_case_fails() {
    let unsent = CaseOutcome {
        oracle_answer: OracleAnswer::LeftOut,
        ..PASSING_CASE
    };

    assert_eq!(
        imports_score(OracleStatus::Measured, Some(&compared(1, 1, 1)), &[unsent]),
        (
            EvaluationResult::Fail,
            "the Oracle sends it for some files only".to_owned()
        )
    );
}

#[test]
fn a_partly_sent_fact_does_not_name_a_repository_that_meets_the_bar() {
    let mut partly_sent = compared(1, 1, 1);
    partly_sent.files_without_fact = [(Fact::Imports, 1)].into();

    assert_eq!(
        imports_score(OracleStatus::Measured, Some(&partly_sent), &[]),
        (
            EvaluationResult::Fail,
            "the Oracle sends it for some files only".to_owned()
        )
    );
}
