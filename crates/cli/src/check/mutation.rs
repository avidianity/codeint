use std::collections::BTreeMap;
use std::path::Path;

use codeint_metrics::{
    MutationApplyOutcome, NamedMutationReport, apply_mutation_reports, parse_mutation_report,
};
use codeint_model::RepoPath;
use codeint_report::MeasuredLanguage;

use super::coverage::{
    NewFileCoverageSource, ReportFileKind, ResolvedCoverageReportPath, apply_reports_to_languages,
    load_reports, read_head_report_bytes, select_coverage_report_paths,
};
use super::errors::CheckError;

pub(crate) fn apply_loaded_mutation_reports(
    reports: &[NamedMutationReport],
    languages: &mut [MeasuredLanguage],
    file_line_counts: &BTreeMap<RepoPath, usize>,
) -> Result<MutationApplyOutcome, CheckError> {
    apply_reports_to_languages(reports, languages, |items, models| {
        apply_mutation_reports(items, models, file_line_counts)
    })
}

pub(crate) fn load_mutation_reports(
    repository_root: &Path,
    paths: &[ResolvedCoverageReportPath],
) -> Result<Vec<NamedMutationReport>, CheckError> {
    load_reports(
        repository_root,
        paths,
        ReportFileKind::Mutation,
        |path, bytes| {
            let report = parse_mutation_report(bytes).map_err(|source| {
                CheckError::InvalidMutationReport {
                    path: path.to_owned(),
                    source,
                }
            })?;
            Ok(NamedMutationReport {
                path: path.to_owned(),
                report,
            })
        },
    )
}

pub(crate) fn load_new_file_mutation_reports(
    source: NewFileCoverageSource<'_>,
    paths: &[String],
) -> Result<Vec<NamedMutationReport>, CheckError> {
    match source {
        NewFileCoverageSource::WorkingTree(root) => {
            let selected = select_coverage_report_paths(root, root, paths, None);
            load_mutation_reports(root, &selected)
        }
        NewFileCoverageSource::Head(repository, commit) => paths
            .iter()
            .map(|path| {
                let bytes =
                    read_head_report_bytes(repository, commit, path, ReportFileKind::Mutation)?;
                let report = parse_mutation_report(&bytes).map_err(|source| {
                    CheckError::InvalidMutationReport {
                        path: path.to_owned(),
                        source,
                    }
                })?;
                Ok(NamedMutationReport {
                    path: path.to_owned(),
                    report,
                })
            })
            .collect(),
    }
}
