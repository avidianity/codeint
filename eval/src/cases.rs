use std::path::{Path, PathBuf};

use crate::corpus::FactCase;
use crate::error::{EvaluationError, io_error};
use crate::facts::{Fact, FactSet, first_difference};
use crate::lowering::{LoweredFile, LoweredOutcome, lower_listed_files};
use crate::oracle::{OracleCommand, run_oracle};
use crate::recall::OracleFile;
use crate::scratch::ScratchFolder;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OracleAnswer {
    Sent,
    LeftOut,
    Missing,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct CaseOutcome {
    pub(crate) fact: Fact,
    pub(crate) has_example: bool,
    pub(crate) oracle_answer: OracleAnswer,
    pub(crate) failure: Option<String>,
}

impl CaseOutcome {
    pub(crate) fn passed(&self) -> bool {
        self.failure.is_none() && self.oracle_answer == OracleAnswer::Sent
    }
}

pub(crate) struct CaseFolders<'config> {
    pub(crate) protected_repositories: &'config [PathBuf],
    pub(crate) scratch_root: Option<&'config Path>,
}

pub(crate) fn run_cases(
    cases: &[&FactCase],
    oracle: Option<&OracleCommand>,
    folders: &CaseFolders<'_>,
) -> Vec<CaseOutcome> {
    if cases.is_empty() {
        return Vec::new();
    }
    match read_cases(cases, oracle, folders) {
        Ok(readings) => cases
            .iter()
            .zip(&readings)
            .flat_map(|(case, reading)| {
                case_outcomes(case, |fact| reading.failure(&case.facts, fact))
            })
            .collect(),
        Err(error) => cases
            .iter()
            .flat_map(|case| {
                case_outcomes(case, |_| {
                    (OracleAnswer::Missing, Some(format!("did not run: {error}")))
                })
            })
            .collect(),
    }
}

fn case_outcomes(
    case: &FactCase,
    judge: impl Fn(Fact) -> (OracleAnswer, Option<String>),
) -> Vec<CaseOutcome> {
    Fact::ALL
        .into_iter()
        .filter_map(|fact| {
            let expected = case.facts.items(fact)?;
            let (oracle_answer, failure) = judge(fact);
            Some(CaseOutcome {
                fact,
                has_example: !expected.is_empty(),
                oracle_answer,
                failure: failure.map(|detail| format!("case {:?}: {detail}", case.name)),
            })
        })
        .collect()
}

struct CaseReading {
    codeint: LoweredOutcome,
    oracle: Option<OracleFile>,
}

impl CaseReading {
    fn failure(&self, expected: &FactSet, fact: Fact) -> (OracleAnswer, Option<String>) {
        let (answer, oracle_failure) = self.oracle_failure(expected, fact);
        (
            answer,
            self.codeint_failure(expected, fact).or(oracle_failure),
        )
    }

    fn codeint_failure(&self, expected: &FactSet, fact: Fact) -> Option<String> {
        match &self.codeint {
            LoweredOutcome::Measured { facts, .. } => difference("codeint", expected, facts, fact),
            LoweredOutcome::Unparsable => Some("codeint cannot parse it".to_owned()),
            LoweredOutcome::NotMeasured => Some("codeint does not measure it".to_owned()),
        }
    }

    fn oracle_failure(&self, expected: &FactSet, fact: Fact) -> (OracleAnswer, Option<String>) {
        let Some(oracle) = &self.oracle else {
            return (OracleAnswer::Missing, None);
        };
        if let Some(error) = &oracle.error {
            return (
                OracleAnswer::Missing,
                Some(format!("the Oracle cannot parse it: {error}")),
            );
        }
        let answer = if oracle.facts.items(fact).is_some() {
            OracleAnswer::Sent
        } else {
            OracleAnswer::LeftOut
        };
        (
            answer,
            difference("the Oracle", expected, &oracle.facts, fact),
        )
    }
}

fn difference(reader: &str, expected: &FactSet, actual: &FactSet, fact: Fact) -> Option<String> {
    first_difference(&expected.items(fact)?, &actual.items(fact)?)
        .map(|difference| format!("{reader} {difference}"))
}

fn read_cases(
    cases: &[&FactCase],
    oracle: Option<&OracleCommand>,
    folders: &CaseFolders<'_>,
) -> Result<Vec<CaseReading>, EvaluationError> {
    let scratch = ScratchFolder::outside(folders.protected_repositories, folders.scratch_root)?;
    let checkout = scratch.path().join("cases");
    let paths = write_cases(&checkout, cases)?;
    let lowered = match cases {
        [first, ..] => lower_listed_files(
            &checkout,
            &first.language,
            first.dialect.as_deref(),
            paths.clone(),
        )?,
        [] => Vec::new(),
    };
    let mut records = match oracle {
        Some(command) => {
            let listed: Vec<&str> = paths.iter().map(String::as_str).collect();
            run_oracle(command, &checkout, scratch.path(), &listed)?
        }
        None => Vec::new(),
    };
    Ok(lowered
        .into_iter()
        .map(|LoweredFile { path, outcome }| CaseReading {
            codeint: outcome,
            oracle: records
                .iter()
                .position(|record| record.path == path)
                .map(|index| records.swap_remove(index)),
        })
        .collect())
}

fn write_cases(checkout: &Path, cases: &[&FactCase]) -> Result<Vec<String>, EvaluationError> {
    cases
        .iter()
        .enumerate()
        .map(|(index, case)| {
            let path = format!("{index}/{}", case.path);
            let file = checkout.join(&path);
            if let Some(folder) = file.parent() {
                std::fs::create_dir_all(folder).map_err(io_error(folder))?;
            }
            let text: String = case
                .source
                .iter()
                .flat_map(|line| [line.as_str(), "\n"])
                .collect();
            std::fs::write(&file, text).map_err(io_error(&file))?;
            Ok(path)
        })
        .collect()
}

#[cfg(test)]
mod tests;
