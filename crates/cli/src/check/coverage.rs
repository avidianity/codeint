use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use codeint_git::{CommitId, GitError, Repository, SnapshotFileLookup};
use codeint_metrics::{
    CoverageApplyOutcome, CoverageParseError, MAX_COVERAGE_REPORT_BYTES, NamedCoverageReport,
    apply_coverage_reports, parse_coverage_report,
};
use codeint_model::RepoPath;
use codeint_report::MeasuredLanguage;

use super::errors::CheckError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ResolvedCoverageReportPath {
    pub(crate) display: String,
    pub(crate) full: PathBuf,
}

pub(crate) fn select_coverage_report_paths(
    folder: &Path,
    repository_root: &Path,
    configured: &[String],
    override_paths: Option<&[PathBuf]>,
) -> Vec<ResolvedCoverageReportPath> {
    if let Some(paths) = override_paths {
        return paths
            .iter()
            .map(|raw| ResolvedCoverageReportPath {
                display: raw.display().to_string(),
                full: resolve_cli_coverage_path(folder, repository_root, raw),
            })
            .collect();
    }
    configured
        .iter()
        .map(|entry| ResolvedCoverageReportPath {
            display: entry.clone(),
            full: repository_root.join(entry),
        })
        .collect()
}

fn resolve_cli_coverage_path(folder: &Path, repository_root: &Path, raw: &Path) -> PathBuf {
    if raw.is_absolute() {
        return raw.to_path_buf();
    }
    let under_folder = folder.join(raw);
    if under_folder.exists() {
        return under_folder;
    }
    repository_root.join(raw)
}

pub(crate) fn load_coverage_reports(
    repository_root: &Path,
    paths: &[ResolvedCoverageReportPath],
) -> Result<Vec<NamedCoverageReport>, CheckError> {
    paths
        .iter()
        .map(|target| {
            let bytes = read_bounded_coverage_file(repository_root, &target.display, &target.full)?;
            parse_named_coverage_report(&target.display, &bytes)
        })
        .collect()
}

#[derive(Clone, Copy)]
pub(crate) enum NewFileCoverageSource<'a> {
    WorkingTree(&'a Path),
    Head(&'a Repository, CommitId),
}

impl NewFileCoverageSource<'_> {
    pub(crate) fn load(self, paths: &[String]) -> Result<Vec<NamedCoverageReport>, CheckError> {
        match self {
            Self::WorkingTree(root) => {
                let paths = select_coverage_report_paths(root, root, paths, None);
                load_coverage_reports(root, &paths)
            }
            Self::Head(repository, commit) => paths
                .iter()
                .map(|path| load_head_coverage_report(repository, commit, path))
                .collect(),
        }
    }
}

fn load_head_coverage_report(
    repository: &Repository,
    commit: CommitId,
    path: &str,
) -> Result<NamedCoverageReport, CheckError> {
    let missing = || CheckError::MissingHeadCoverageReport {
        path: path.to_owned(),
    };
    let normalized = Path::new(path)
        .components()
        .filter(|part| !matches!(part, std::path::Component::CurDir))
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/");
    let repo_path = RepoPath::new(normalized).map_err(|_| missing())?;
    match repository.read_commit_file_following_symlinks_bounded(
        commit,
        &repo_path,
        MAX_COVERAGE_REPORT_BYTES as u64,
    ) {
        Err(GitError::FileTooLarge { size_bytes, .. }) => Err(CheckError::InvalidCoverageReport {
            path: path.to_owned(),
            source: CoverageParseError::ReportTooLarge {
                size_bytes: usize::try_from(size_bytes).unwrap_or(usize::MAX),
                max_bytes: MAX_COVERAGE_REPORT_BYTES,
            },
        }),
        Err(error) => Err(error.into()),
        Ok(SnapshotFileLookup::File(bytes)) => parse_named_coverage_report(path, &bytes),
        Ok(SnapshotFileLookup::OutsideRepository) => {
            Err(CheckError::CoverageReportOutsideRepository {
                path: path.to_owned(),
            })
        }
        Ok(
            SnapshotFileLookup::Missing
            | SnapshotFileLookup::BrokenSymlink
            | SnapshotFileLookup::NotAFile,
        ) => Err(missing()),
    }
}

fn parse_named_coverage_report(
    path: &str,
    bytes: &[u8],
) -> Result<NamedCoverageReport, CheckError> {
    let report =
        parse_coverage_report(bytes).map_err(|source| CheckError::InvalidCoverageReport {
            path: path.to_owned(),
            source,
        })?;
    Ok(NamedCoverageReport {
        path: path.to_owned(),
        report,
    })
}

pub(crate) fn apply_loaded_coverage_reports(
    reports: &[NamedCoverageReport],
    languages: &mut [MeasuredLanguage],
    file_line_counts: &BTreeMap<RepoPath, usize>,
) -> Result<CoverageApplyOutcome, CheckError> {
    if reports.is_empty() {
        return Ok(CoverageApplyOutcome::default());
    }
    let mut models: Vec<_> = languages
        .iter_mut()
        .map(|language| std::mem::take(&mut language.model))
        .collect();
    let outcome = apply_coverage_reports(reports, &mut models, file_line_counts);
    for (language, model) in languages.iter_mut().zip(models) {
        language.model = model;
    }
    Ok(outcome?)
}

fn read_bounded_coverage_file(
    repository_root: &Path,
    display_path: &str,
    full_path: &Path,
) -> Result<Vec<u8>, CheckError> {
    let canonical_path = ensure_within_repository(repository_root, display_path, full_path)?;
    let file = std::fs::File::open(&canonical_path)
        .map_err(|source| map_coverage_io_error(display_path, source))?;
    if let Ok(metadata) = file.metadata() {
        let len = metadata.len();
        let max_bytes = MAX_COVERAGE_REPORT_BYTES as u64;
        if len > max_bytes {
            let size_bytes = usize::try_from(len).unwrap_or(usize::MAX);
            return Err(CheckError::InvalidCoverageReport {
                path: display_path.to_owned(),
                source: CoverageParseError::ReportTooLarge {
                    size_bytes,
                    max_bytes: MAX_COVERAGE_REPORT_BYTES,
                },
            });
        }
    }
    let limit = (MAX_COVERAGE_REPORT_BYTES as u64).saturating_add(1);
    let mut bytes = Vec::new();
    file.take(limit).read_to_end(&mut bytes).map_err(|source| {
        CheckError::UnreadableCoverageReport {
            path: display_path.to_owned(),
            source,
        }
    })?;
    if bytes.len() > MAX_COVERAGE_REPORT_BYTES {
        return Err(CheckError::InvalidCoverageReport {
            path: display_path.to_owned(),
            source: CoverageParseError::ReportTooLarge {
                size_bytes: bytes.len(),
                max_bytes: MAX_COVERAGE_REPORT_BYTES,
            },
        });
    }
    Ok(bytes)
}

fn ensure_within_repository(
    repository_root: &Path,
    display_path: &str,
    full_path: &Path,
) -> Result<PathBuf, CheckError> {
    let canonical_root = std::fs::canonicalize(repository_root)
        .map_err(|source| map_coverage_io_error(display_path, source))?;
    let canonical_path = std::fs::canonicalize(full_path)
        .map_err(|source| map_coverage_io_error(display_path, source))?;
    if !canonical_path.starts_with(&canonical_root) {
        return Err(CheckError::CoverageReportOutsideRepository {
            path: display_path.to_owned(),
        });
    }
    Ok(canonical_path)
}

fn map_coverage_io_error(display_path: &str, source: std::io::Error) -> CheckError {
    if source.kind() == std::io::ErrorKind::NotFound {
        CheckError::MissingCoverageReport {
            path: display_path.to_owned(),
        }
    } else {
        CheckError::UnreadableCoverageReport {
            path: display_path.to_owned(),
            source,
        }
    }
}
