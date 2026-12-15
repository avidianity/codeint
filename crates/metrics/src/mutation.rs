use std::collections::BTreeMap;

use serde::Deserialize;

mod apply;
#[cfg(test)]
mod tests;

pub use apply::{
    MutationApplyError, MutationApplyOutcome, NamedMutationReport, apply_mutation_reports,
};

pub const MAX_MUTATION_REPORT_BYTES: usize = 64 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MutationLimits {
    pub max_bytes: usize,
}

impl Default for MutationLimits {
    fn default() -> MutationLimits {
        MutationLimits {
            max_bytes: MAX_MUTATION_REPORT_BYTES,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MutantOutcome {
    Killed,
    Survived,
    Excluded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MutantRecord {
    pub line: u32,
    pub column: Option<u32>,
    pub outcome: MutantOutcome,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MutationFileRecord {
    pub path: String,
    pub mutants: Vec<MutantRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedMutationReport {
    pub files: Vec<MutationFileRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum MutationParseError {
    #[error("Mutation report is {size_bytes} bytes, exceeding the {max_bytes}-byte limit")]
    ReportTooLarge { size_bytes: usize, max_bytes: usize },
    #[error("Mutation report is not valid UTF-8")]
    InvalidUtf8,
    #[error("invalid mutation-testing-report-schema JSON: {reason}")]
    InvalidJson { reason: String },
    #[error("Mutation report lists unknown mutant status {status:?} for {file:?}")]
    InvalidMutantStatus { file: String, status: String },
    #[error("Mutation report lists invalid mutant line {line} for {file:?}; lines start at 1")]
    InvalidMutantLine { file: String, line: u32 },
}

#[derive(Deserialize)]
struct RawMutationReport {
    files: BTreeMap<String, RawFileResult>,
}

#[derive(Deserialize)]
struct RawFileResult {
    mutants: Vec<RawMutant>,
}

#[derive(Deserialize)]
struct RawMutant {
    status: String,
    location: RawLocation,
}

#[derive(Deserialize)]
struct RawLocation {
    start: RawPosition,
}

#[derive(Deserialize)]
struct RawPosition {
    line: u32,
    #[serde(default)]
    column: Option<u32>,
}

pub fn parse_mutation_report(bytes: &[u8]) -> Result<ParsedMutationReport, MutationParseError> {
    parse_mutation_report_with_limits(bytes, MutationLimits::default())
}

pub fn parse_mutation_report_with_limits(
    bytes: &[u8],
    limits: MutationLimits,
) -> Result<ParsedMutationReport, MutationParseError> {
    if bytes.len() > limits.max_bytes {
        return Err(MutationParseError::ReportTooLarge {
            size_bytes: bytes.len(),
            max_bytes: limits.max_bytes,
        });
    }
    let text = std::str::from_utf8(bytes).map_err(|_| MutationParseError::InvalidUtf8)?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let raw: RawMutationReport =
        serde_json::from_str(text).map_err(|error| MutationParseError::InvalidJson {
            reason: error.to_string(),
        })?;
    let mut files = Vec::with_capacity(raw.files.len());
    for (path, file_result) in raw.files {
        let mut mutants = Vec::with_capacity(file_result.mutants.len());
        for raw_mutant in file_result.mutants {
            let line = raw_mutant.location.start.line;
            if line == 0 {
                return Err(MutationParseError::InvalidMutantLine { file: path, line });
            }
            let outcome = parse_mutant_status(&path, &raw_mutant.status)?;
            mutants.push(MutantRecord {
                line,
                column: raw_mutant.location.start.column,
                outcome,
            });
        }
        files.push(MutationFileRecord { path, mutants });
    }
    Ok(ParsedMutationReport { files })
}

fn parse_mutant_status(file: &str, status: &str) -> Result<MutantOutcome, MutationParseError> {
    match status {
        "Killed" | "Timeout" => Ok(MutantOutcome::Killed),
        "Survived" | "NoCoverage" => Ok(MutantOutcome::Survived),
        "CompileError" | "RuntimeError" | "Ignored" | "Pending" => Ok(MutantOutcome::Excluded),
        other => Err(MutationParseError::InvalidMutantStatus {
            file: file.to_owned(),
            status: other.to_owned(),
        }),
    }
}
