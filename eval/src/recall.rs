use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::facts::{Fact, FactItems, FactSet};
use crate::lowering::{LoweredFile, LoweredOutcome};

pub const RECALL_BAR: f64 = 0.98;
pub const PRECISION_BAR: f64 = RECALL_BAR;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecallCount {
    pub matched: u64,
    pub total: u64,
    #[serde(default)]
    pub actual: u64,
}

impl RecallCount {
    pub fn ratio(&self) -> f64 {
        self.recall()
    }

    pub fn recall(&self) -> f64 {
        if self.total == 0 {
            return 1.0;
        }
        self.matched as f64 / self.total as f64
    }

    pub fn has_actual(&self) -> bool {
        self.actual > 0 || self.matched == 0
    }

    pub fn precision(&self) -> f64 {
        if !self.has_actual() {
            return 0.0;
        }
        if self.actual == 0 {
            return 1.0;
        }
        self.matched as f64 / self.actual as f64
    }

    pub(crate) fn meets_bar(&self) -> bool {
        self.has_actual() && self.recall() >= RECALL_BAR && self.precision() >= PRECISION_BAR
    }

    fn compare(expected: &FactItems, actual: &FactItems) -> RecallCount {
        RecallCount {
            matched: expected
                .iter()
                .map(|(key, count)| actual.get(key).map_or(0, |found| *count.min(found)))
                .sum(),
            total: expected.values().sum(),
            actual: actual.values().sum(),
        }
    }

    fn add(&mut self, other: &RecallCount) {
        self.matched += other.matched;
        self.total += other.total;
        self.actual += other.actual;
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LanguageRecall {
    pub files_compared: u64,
    #[serde(flatten)]
    pub facts: BTreeMap<Fact, RecallCount>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub files_without_fact: BTreeMap<Fact, u64>,
    pub oracle_unparsable_files: Vec<String>,
    pub unexpected_unparsable_files: Vec<String>,
    pub unmeasured_files: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing_oracle_files: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct OracleFile {
    pub(crate) path: String,
    #[serde(flatten)]
    pub(crate) facts: FactSet,
    #[serde(default)]
    pub(crate) error: Option<String>,
}

impl OracleFile {
    pub(crate) fn is_unparsable(&self) -> bool {
        self.error.is_some()
    }
}

impl LanguageRecall {
    pub fn meets_bar(&self) -> bool {
        let has_measured_items =
            self.files_compared > 0 || self.facts.values().any(|count| count.total > 0);
        has_measured_items
            && !self.facts.is_empty()
            && self.missing_oracle_files.is_empty()
            && self.unexpected_unparsable_files.is_empty()
            && self.facts.keys().all(|fact| self.fact_meets_bar(*fact))
    }

    pub(crate) fn fact_meets_bar(&self, fact: Fact) -> bool {
        !self.is_partly_sent(fact) && self.facts.get(&fact).is_none_or(RecallCount::meets_bar)
    }

    pub(crate) fn is_partly_sent(&self, fact: Fact) -> bool {
        self.facts.contains_key(&fact) && self.files_without_fact.contains_key(&fact)
    }

    pub(crate) fn compare(
        oracle: &[OracleFile],
        lowered: &[LoweredFile],
        reported: &[Fact],
    ) -> LanguageRecall {
        let by_path: BTreeMap<&str, &LoweredOutcome> = lowered
            .iter()
            .map(|file| (file.path.as_str(), &file.outcome))
            .collect();
        let mut seen_oracle = BTreeSet::new();
        let mut recall = LanguageRecall::default();
        for file in oracle {
            if !seen_oracle.insert(file.path.as_str()) {
                continue;
            }
            let codeint = by_path.get(file.path.as_str()).copied();
            recall.compare_file(file, codeint, reported);
        }
        for file in lowered {
            if !seen_oracle.contains(file.path.as_str()) {
                recall.missing_oracle_files.push(file.path.clone());
            }
        }
        recall
    }

    fn compare_file(
        &mut self,
        oracle: &OracleFile,
        codeint: Option<&LoweredOutcome>,
        reported: &[Fact],
    ) {
        if oracle.is_unparsable() {
            self.oracle_unparsable_files.push(oracle.path.clone());
            return;
        }
        match codeint {
            Some(LoweredOutcome::Measured { facts, .. }) => {
                self.files_compared += 1;
                self.compare_facts(&oracle.facts, facts, reported);
            }
            Some(LoweredOutcome::Unparsable) => {
                self.unexpected_unparsable_files.push(oracle.path.clone());
            }
            Some(LoweredOutcome::NotMeasured) | None => {
                self.unmeasured_files.push(oracle.path.clone());
                self.compare_facts(&oracle.facts, &FactSet::default(), reported);
            }
        }
    }

    fn compare_facts(&mut self, oracle: &FactSet, codeint: &FactSet, reported: &[Fact]) {
        for fact in reported {
            let Some(expected) = oracle.items(*fact) else {
                *self.files_without_fact.entry(*fact).or_default() += 1;
                continue;
            };
            let actual = codeint.items(*fact).unwrap_or_default();
            self.facts
                .entry(*fact)
                .or_default()
                .add(&RecallCount::compare(&expected, &actual));
        }
    }

    pub(crate) fn absorb(&mut self, repository: &str, other: &LanguageRecall) {
        self.files_compared += other.files_compared;
        for (fact, count) in &other.facts {
            self.facts.entry(*fact).or_default().add(count);
        }
        for (fact, files) in &other.files_without_fact {
            *self.files_without_fact.entry(*fact).or_default() += files;
        }
        let prefixed = |paths: &[String]| -> Vec<String> {
            paths
                .iter()
                .map(|path| format!("{repository} {path}"))
                .collect()
        };
        self.oracle_unparsable_files
            .extend(prefixed(&other.oracle_unparsable_files));
        self.unexpected_unparsable_files
            .extend(prefixed(&other.unexpected_unparsable_files));
        self.unmeasured_files
            .extend(prefixed(&other.unmeasured_files));
        self.missing_oracle_files
            .extend(prefixed(&other.missing_oracle_files));
    }
}

#[cfg(test)]
mod tests;
