use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::cases::{CaseOutcome, OracleAnswer};
use crate::facts::Fact;
use crate::recall::LanguageRecall;
use crate::result::{EvaluationResult, OracleStatus};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaseTally {
    pub passed: u64,
    pub total: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactScore {
    pub result: EvaluationResult,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub cases: CaseTally,
}

pub(crate) struct LanguageEvidence<'run> {
    pub(crate) reported: &'run [Fact],
    pub(crate) oracle_status: OracleStatus,
    pub(crate) recall: Option<&'run LanguageRecall>,
    pub(crate) repositories: Vec<(&'run str, &'run LanguageRecall)>,
    pub(crate) cases: &'run [CaseOutcome],
}

pub(crate) fn score_facts(evidence: &LanguageEvidence<'_>) -> BTreeMap<Fact, FactScore> {
    Fact::ALL
        .into_iter()
        .map(|fact| (fact, evidence.score(fact)))
        .collect()
}

impl LanguageEvidence<'_> {
    fn score(&self, fact: Fact) -> FactScore {
        if !self.reported.contains(&fact) {
            return FactScore {
                result: EvaluationResult::NotChecked,
                reason: Some("the Language plugin does not report it".to_owned()),
                cases: CaseTally::default(),
            };
        }
        let failures = self.failures(fact);
        let (result, reason) = if !failures.is_empty() {
            (EvaluationResult::Fail, Some(failures.join("; ")))
        } else if let Some(gap) = self.gap(fact) {
            (EvaluationResult::NotChecked, Some(gap.to_owned()))
        } else {
            (EvaluationResult::Pass, None)
        };
        FactScore {
            result,
            reason,
            cases: self.tally(fact),
        }
    }

    fn cases(&self, fact: Fact) -> impl Iterator<Item = &CaseOutcome> {
        self.cases.iter().filter(move |case| case.fact == fact)
    }

    fn tally(&self, fact: Fact) -> CaseTally {
        CaseTally {
            passed: self
                .cases(fact)
                .filter(|case| case.failure.is_none() && case.oracle_answer == OracleAnswer::Sent)
                .count() as u64,
            total: self.cases(fact).count() as u64,
        }
    }

    fn failures(&self, fact: Fact) -> Vec<String> {
        let below: Vec<&str> = self
            .repositories
            .iter()
            .filter(|(_, recall)| {
                recall
                    .facts
                    .get(&fact)
                    .is_some_and(|count| !count.meets_bar())
            })
            .map(|(name, _)| *name)
            .collect();
        let below = (!below.is_empty()).then(|| format!("below the bar in {}", below.join(", ")));
        let partly_sent = self
            .is_partly_sent(fact)
            .then(|| "the Oracle sends it for some files only".to_owned());
        below
            .into_iter()
            .chain(partly_sent)
            .chain(self.cases(fact).filter_map(|case| case.failure.clone()))
            .collect()
    }

    fn is_partly_sent(&self, fact: Fact) -> bool {
        let answered = |answer| self.cases(fact).any(|case| case.oracle_answer == answer);
        let sent = self
            .recall
            .is_some_and(|recall| recall.facts.contains_key(&fact))
            || answered(OracleAnswer::Sent);
        let left_out = self
            .recall
            .is_some_and(|recall| recall.files_without_fact.contains_key(&fact))
            || answered(OracleAnswer::LeftOut);
        sent && left_out
    }

    fn gap(&self, fact: Fact) -> Option<&'static str> {
        match self.oracle_status {
            OracleStatus::NotApplicable => return Some("no Oracle compares it"),
            OracleStatus::Skipped => return Some("the Oracle was skipped"),
            OracleStatus::Measured => {}
        }
        let Some(recall) = self.recall else {
            return Some("no repository was compared");
        };
        let Some(count) = recall.facts.get(&fact) else {
            return Some(if recall.files_without_fact.contains_key(&fact) {
                "the Oracle does not send it"
            } else {
                "no file was compared"
            });
        };
        let has_example = count.total > 0 || self.cases(fact).any(|case| case.has_example);
        (!has_example).then_some("no example in the pinned repositories or in a hand-written case")
    }
}

#[cfg(test)]
mod tests;
