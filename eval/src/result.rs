use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EvaluationResult {
    #[serde(rename = "PASS")]
    Pass,
    #[serde(rename = "FAIL")]
    Fail,
    #[serde(rename = "not checked")]
    NotChecked,
}

impl EvaluationResult {
    pub(crate) fn of(succeeded: bool, oracle: OracleStatus) -> EvaluationResult {
        match (succeeded, oracle) {
            (false, _) => EvaluationResult::Fail,
            (true, OracleStatus::Measured) => EvaluationResult::Pass,
            (true, OracleStatus::Skipped | OracleStatus::NotApplicable) => {
                EvaluationResult::NotChecked
            }
        }
    }

    pub(crate) fn combined(
        results: impl IntoIterator<Item = EvaluationResult>,
    ) -> EvaluationResult {
        results
            .into_iter()
            .fold(EvaluationResult::NotChecked, |combined, result| {
                match (combined, result) {
                    (EvaluationResult::Fail, _) | (_, EvaluationResult::Fail) => {
                        EvaluationResult::Fail
                    }
                    (EvaluationResult::Pass, _) | (_, EvaluationResult::Pass) => {
                        EvaluationResult::Pass
                    }
                    (EvaluationResult::NotChecked, EvaluationResult::NotChecked) => {
                        EvaluationResult::NotChecked
                    }
                }
            })
    }

    pub fn label(self) -> &'static str {
        match self {
            EvaluationResult::Pass => "PASS",
            EvaluationResult::Fail => "FAIL",
            EvaluationResult::NotChecked => "not checked",
        }
    }

    pub fn failed(self) -> bool {
        self == EvaluationResult::Fail
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OracleStatus {
    Measured,
    Skipped,
    NotApplicable,
}
