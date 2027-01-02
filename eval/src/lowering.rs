use std::path::Path;

use codeint_model::{LowerError, RepoPath, SourceSet, settle_source_set};
use codeint_plugin_host::{NamedLanguagePlugin, built_in_language_plugin};
use serde::{Deserialize, Serialize};

use crate::error::EvaluationError;
use crate::facts::FactSet;
use crate::scratch::tracked_files;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatementParseSummary {
    pub total_files: u64,
    pub measured_files: u64,
    pub unparsable_files: u64,
    pub total_statements: u64,
    pub parsed_statements: u64,
    pub rejected_statements: u64,
}

pub(crate) struct LoweredFile {
    pub(crate) path: String,
    pub(crate) outcome: LoweredOutcome,
}

pub(crate) enum LoweredOutcome {
    Measured {
        source_set: SourceSet,
        facts: FactSet,
        rejected_statements: u64,
    },
    Unparsable,
    NotMeasured,
}

pub(crate) fn lower_language_files(
    checkout: &Path,
    language: &str,
    dialect: Option<&str>,
) -> Result<Vec<LoweredFile>, EvaluationError> {
    let plugin = language_plugin(language)?;
    let extensions = plugin.plugin.extensions();
    let paths = tracked_files(checkout)?
        .into_iter()
        .filter(|path| has_extension(path, &extensions))
        .collect();
    Ok(lower_files(plugin, checkout, paths, dialect))
}

pub(crate) fn lower_listed_files(
    checkout: &Path,
    language: &str,
    dialect: Option<&str>,
    paths: Vec<String>,
) -> Result<Vec<LoweredFile>, EvaluationError> {
    let plugin = language_plugin(language)?;
    Ok(lower_files(plugin, checkout, paths, dialect))
}

fn language_plugin(language: &str) -> Result<NamedLanguagePlugin<'static>, EvaluationError> {
    built_in_language_plugin(language).ok_or_else(|| EvaluationError::Command {
        command: format!("lower {language} files"),
        detail: format!("{language} is not a built-in Language plugin"),
    })
}

fn lower_files(
    plugin: NamedLanguagePlugin<'_>,
    checkout: &Path,
    paths: Vec<String>,
    dialect: Option<&str>,
) -> Vec<LoweredFile> {
    paths
        .into_iter()
        .map(|path| LoweredFile {
            outcome: if is_measured_file(checkout, &path) {
                lower_file(plugin, checkout, &path, dialect)
            } else {
                LoweredOutcome::NotMeasured
            },
            path,
        })
        .collect()
}

pub(crate) fn summarize_statement_parse(lowered: &[LoweredFile]) -> StatementParseSummary {
    let mut summary = StatementParseSummary {
        total_files: lowered.len() as u64,
        ..StatementParseSummary::default()
    };
    for file in lowered {
        match &file.outcome {
            LoweredOutcome::Measured {
                facts,
                rejected_statements,
                ..
            } => {
                summary.measured_files += 1;
                let total = facts.functions.as_ref().map_or(0, Vec::len) as u64;
                summary.total_statements += total;
                summary.rejected_statements += *rejected_statements;
                summary.parsed_statements += total.saturating_sub(*rejected_statements);
            }
            LoweredOutcome::Unparsable => {
                summary.unparsable_files += 1;
            }
            LoweredOutcome::NotMeasured => {}
        }
    }
    summary
}

fn is_measured_file(checkout: &Path, path: &str) -> bool {
    std::fs::symlink_metadata(checkout.join(path)).is_ok_and(|metadata| metadata.is_file())
}

pub(crate) fn has_extension(path: &str, extensions: &[String]) -> bool {
    let file_name = path.rsplit('/').next().unwrap_or(path);
    file_name.rsplit_once('.').is_some_and(|(stem, extension)| {
        !stem.is_empty()
            && extensions
                .iter()
                .any(|known| known.eq_ignore_ascii_case(extension))
    })
}

fn lower_file(
    plugin: NamedLanguagePlugin<'_>,
    checkout: &Path,
    path: &str,
    dialect: Option<&str>,
) -> LoweredOutcome {
    let Ok(text) = std::fs::read_to_string(checkout.join(path)) else {
        return LoweredOutcome::NotMeasured;
    };
    let Ok(repo_path) = RepoPath::new(path) else {
        return LoweredOutcome::NotMeasured;
    };
    let lowered_path = repo_path.with_lowercase_extension();
    match plugin.plugin.lower(lowered_path.as_ref(), &text, dialect) {
        Ok(model) => {
            let rejected_statements = model
                .diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.kind == "rejected-statement")
                .count() as u64;
            LoweredOutcome::Measured {
                source_set: settle_source_set(&repo_path, &text, model.source_set),
                facts: FactSet {
                    functions: Some(
                        model
                            .functions
                            .iter()
                            .map(|function| {
                                [function.line, function.end_line, function.decision_points]
                            })
                            .collect(),
                    ),
                    imports: Some(
                        model
                            .runtime_imports
                            .into_iter()
                            .map(|edge| edge.specifier)
                            .collect(),
                    ),
                },
                rejected_statements,
            }
        }
        Err(LowerError::Unparsable { .. }) => LoweredOutcome::Unparsable,
        Err(_) => LoweredOutcome::NotMeasured,
    }
}

#[cfg(test)]
mod tests;
