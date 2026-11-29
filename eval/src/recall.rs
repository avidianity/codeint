use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::lowering::{LoweredFile, LoweredOutcome};

pub const RECALL_BAR: f64 = 0.98;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecallCount {
    pub matched: u64,
    pub total: u64,
}

impl RecallCount {
    pub fn ratio(&self) -> f64 {
        if self.total == 0 {
            return 1.0;
        }
        self.matched as f64 / self.total as f64
    }

    fn add(&mut self, other: &RecallCount) {
        self.matched += other.matched;
        self.total += other.total;
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LanguageRecall {
    pub files_compared: u64,
    pub functions: RecallCount,
    pub decision_points: RecallCount,
    pub imports: RecallCount,
    pub oracle_unparsable_files: Vec<String>,
    pub unexpected_unparsable_files: Vec<String>,
    pub unmeasured_files: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct OracleFile {
    pub(crate) path: String,
    #[serde(default)]
    functions: Option<Vec<[u32; 3]>>,
    #[serde(default)]
    imports: Option<Vec<String>>,
    #[serde(default)]
    error: Option<String>,
}

impl OracleFile {
    pub(crate) fn is_unparsable(&self) -> bool {
        self.error.is_some()
    }

    pub(crate) fn functions(&self) -> &[[u32; 3]] {
        self.functions.as_deref().unwrap_or_default()
    }

    pub(crate) fn imports(&self) -> &[String] {
        self.imports.as_deref().unwrap_or_default()
    }
}

impl LanguageRecall {
    pub fn meets_bar(&self) -> bool {
        self.unexpected_unparsable_files.is_empty()
            && [&self.functions, &self.decision_points, &self.imports]
                .iter()
                .all(|count| count.ratio() >= RECALL_BAR)
    }

    pub(crate) fn compare(oracle: &[OracleFile], lowered: &[LoweredFile]) -> LanguageRecall {
        let by_path: BTreeMap<&str, &LoweredOutcome> = lowered
            .iter()
            .map(|file| (file.path.as_str(), &file.outcome))
            .collect();
        let mut recall = LanguageRecall::default();
        for file in oracle {
            recall.compare_file(file, by_path.get(file.path.as_str()).copied());
        }
        recall
    }

    fn compare_file(&mut self, oracle: &OracleFile, codeint: Option<&LoweredOutcome>) {
        if oracle.is_unparsable() {
            self.oracle_unparsable_files.push(oracle.path.clone());
            return;
        }
        match codeint {
            Some(LoweredOutcome::Measured {
                functions, imports, ..
            }) => {
                self.files_compared += 1;
                self.compare_functions(oracle.functions(), functions);
                self.compare_imports(oracle.imports(), imports);
            }
            Some(LoweredOutcome::Unparsable) => {
                self.unexpected_unparsable_files.push(oracle.path.clone());
            }
            Some(LoweredOutcome::NotMeasured) | None => {
                self.unmeasured_files.push(oracle.path.clone());
                self.compare_functions(oracle.functions(), &[]);
                self.compare_imports(oracle.imports(), &BTreeSet::new());
            }
        }
    }

    fn compare_functions(&mut self, oracle: &[[u32; 3]], codeint: &[[u32; 3]]) {
        let mut oracle_spans: BTreeMap<(u32, u32), Vec<u32>> = BTreeMap::new();
        for [line, end_line, decisions] in oracle {
            self.functions.total += 1;
            self.decision_points.total += u64::from(*decisions);
            oracle_spans
                .entry((*line, *end_line))
                .or_default()
                .push(*decisions);
        }
        let mut codeint_spans: BTreeMap<(u32, u32), Vec<u32>> = BTreeMap::new();
        for [line, end_line, decisions] in codeint {
            codeint_spans
                .entry((*line, *end_line))
                .or_default()
                .push(*decisions);
        }
        for (span, mut expected) in oracle_spans {
            let Some(mut actual) = codeint_spans.remove(&span) else {
                continue;
            };
            expected.sort_unstable_by(|left, right| right.cmp(left));
            actual.sort_unstable_by(|left, right| right.cmp(left));
            for (expected, actual) in expected.iter().zip(&actual) {
                self.functions.matched += 1;
                self.decision_points.matched += u64::from(*actual.min(expected));
            }
        }
    }

    fn compare_imports(&mut self, oracle: &[String], codeint: &BTreeSet<String>) {
        let expected: BTreeSet<&String> = oracle.iter().collect();
        self.imports.total += expected.len() as u64;
        self.imports.matched += expected
            .iter()
            .filter(|import| codeint.contains(**import))
            .count() as u64;
    }

    pub(crate) fn absorb(&mut self, repository: &str, other: &LanguageRecall) {
        self.files_compared += other.files_compared;
        self.functions.add(&other.functions);
        self.decision_points.add(&other.decision_points);
        self.imports.add(&other.imports);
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
    }
}

#[cfg(test)]
mod tests;
