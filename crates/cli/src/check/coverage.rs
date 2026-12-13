use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use codeint_git::{CommitId, GitError, Repository, SnapshotFileLookup};
use codeint_metrics::{
    CoverageApplyOutcome, CoverageParseError, MAX_COVERAGE_REPORT_BYTES, MAX_MUTATION_REPORT_BYTES,
    MutationParseError, NamedCoverageReport, apply_coverage_reports, parse_coverage_report,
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

pub(super) fn load_reports<T>(
    repository_root: &Path,
    paths: &[ResolvedCoverageReportPath],
    kind: ReportFileKind,
    parse: impl Fn(&str, &[u8]) -> Result<T, CheckError>,
) -> Result<Vec<T>, CheckError> {
    paths
        .iter()
        .map(|target| {
            let bytes =
                read_bounded_report_bytes(repository_root, &target.display, &target.full, kind)?;
            parse(&target.display, &bytes)
        })
        .collect()
}

pub(crate) fn load_coverage_reports(
    repository_root: &Path,
    paths: &[ResolvedCoverageReportPath],
) -> Result<Vec<NamedCoverageReport>, CheckError> {
    load_reports(
        repository_root,
        paths,
        ReportFileKind::Coverage,
        parse_named_coverage_report,
    )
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

#[derive(Clone, Copy)]
pub(super) enum ReportFileKind {
    Coverage,
    Mutation,
}

impl ReportFileKind {
    fn max_bytes(self) -> usize {
        match self {
            ReportFileKind::Coverage => MAX_COVERAGE_REPORT_BYTES,
            ReportFileKind::Mutation => MAX_MUTATION_REPORT_BYTES,
        }
    }

    fn missing(self, path: String) -> CheckError {
        match self {
            ReportFileKind::Coverage => CheckError::MissingCoverageReport { path },
            ReportFileKind::Mutation => CheckError::MissingMutationReport { path },
        }
    }

    fn missing_head(self, path: String) -> CheckError {
        match self {
            ReportFileKind::Coverage => CheckError::MissingHeadCoverageReport { path },
            ReportFileKind::Mutation => CheckError::MissingHeadMutationReport { path },
        }
    }

    fn outside(self, path: String) -> CheckError {
        match self {
            ReportFileKind::Coverage => CheckError::CoverageReportOutsideRepository { path },
            ReportFileKind::Mutation => CheckError::MutationReportOutsideRepository { path },
        }
    }

    fn unreadable(self, path: String, source: std::io::Error) -> CheckError {
        match self {
            ReportFileKind::Coverage => CheckError::UnreadableCoverageReport { path, source },
            ReportFileKind::Mutation => CheckError::UnreadableMutationReport { path, source },
        }
    }

    fn too_large(self, path: String, size_bytes: usize) -> CheckError {
        match self {
            ReportFileKind::Coverage => CheckError::InvalidCoverageReport {
                path,
                source: CoverageParseError::ReportTooLarge {
                    size_bytes,
                    max_bytes: MAX_COVERAGE_REPORT_BYTES,
                },
            },
            ReportFileKind::Mutation => CheckError::InvalidMutationReport {
                path,
                source: MutationParseError::ReportTooLarge {
                    size_bytes,
                    max_bytes: MAX_MUTATION_REPORT_BYTES,
                },
            },
        }
    }
}

pub(super) fn read_head_report_bytes(
    repository: &Repository,
    commit: CommitId,
    path: &str,
    kind: ReportFileKind,
) -> Result<Vec<u8>, CheckError> {
    let normalized = Path::new(path)
        .components()
        .filter(|part| !matches!(part, std::path::Component::CurDir))
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/");
    let repo_path = RepoPath::new(normalized).map_err(|_| kind.missing_head(path.to_owned()))?;
    match repository.read_commit_file_following_symlinks_bounded(
        commit,
        &repo_path,
        kind.max_bytes() as u64,
    ) {
        Err(GitError::FileTooLarge { size_bytes, .. }) => Err(kind.too_large(
            path.to_owned(),
            usize::try_from(size_bytes).unwrap_or(usize::MAX),
        )),
        Err(error) => Err(error.into()),
        Ok(SnapshotFileLookup::File(bytes)) => Ok(bytes),
        Ok(SnapshotFileLookup::OutsideRepository) => Err(kind.outside(path.to_owned())),
        Ok(
            SnapshotFileLookup::Missing
            | SnapshotFileLookup::BrokenSymlink
            | SnapshotFileLookup::NotAFile,
        ) => Err(kind.missing_head(path.to_owned())),
    }
}

fn load_head_coverage_report(
    repository: &Repository,
    commit: CommitId,
    path: &str,
) -> Result<NamedCoverageReport, CheckError> {
    let bytes = read_head_report_bytes(repository, commit, path, ReportFileKind::Coverage)?;
    parse_named_coverage_report(path, &bytes)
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

pub(super) fn apply_reports_to_languages<R, O: Default, E: Into<CheckError>>(
    reports: &[R],
    languages: &mut [MeasuredLanguage],
    apply: impl FnOnce(&[R], &mut [codeint_model::CodeModel]) -> Result<O, E>,
) -> Result<O, CheckError> {
    if reports.is_empty() {
        return Ok(O::default());
    }
    let mut models: Vec<_> = languages
        .iter_mut()
        .map(|language| std::mem::take(&mut language.model))
        .collect();
    let outcome = apply(reports, &mut models);
    for (language, model) in languages.iter_mut().zip(models) {
        language.model = model;
    }
    outcome.map_err(Into::into)
}

pub(crate) fn apply_loaded_coverage_reports(
    reports: &[NamedCoverageReport],
    languages: &mut [MeasuredLanguage],
    file_line_counts: &BTreeMap<RepoPath, usize>,
) -> Result<CoverageApplyOutcome, CheckError> {
    apply_reports_to_languages(reports, languages, |items, models| {
        apply_coverage_reports(items, models, file_line_counts)
    })
}

pub(super) fn read_bounded_report_bytes(
    repository_root: &Path,
    display_path: &str,
    full_path: &Path,
    kind: ReportFileKind,
) -> Result<Vec<u8>, CheckError> {
    let max_bytes = kind.max_bytes();
    let map_io = |source: std::io::Error| {
        if source.kind() == std::io::ErrorKind::NotFound {
            kind.missing(display_path.to_owned())
        } else {
            kind.unreadable(display_path.to_owned(), source)
        }
    };
    let canonical_root = std::fs::canonicalize(repository_root).map_err(map_io)?;
    let canonical_path = std::fs::canonicalize(full_path).map_err(map_io)?;
    if !canonical_path.starts_with(&canonical_root) {
        return Err(kind.outside(display_path.to_owned()));
    }
    let file = std::fs::File::open(&canonical_path).map_err(map_io)?;
    if let Ok(metadata) = file.metadata() {
        let len = metadata.len();
        if len > max_bytes as u64 {
            let size_bytes = usize::try_from(len).unwrap_or(usize::MAX);
            return Err(kind.too_large(display_path.to_owned(), size_bytes));
        }
    }
    let limit = (max_bytes as u64).saturating_add(1);
    let mut bytes = Vec::new();
    file.take(limit)
        .read_to_end(&mut bytes)
        .map_err(|source| kind.unreadable(display_path.to_owned(), source))?;
    if bytes.len() > max_bytes {
        return Err(kind.too_large(display_path.to_owned(), bytes.len()));
    }
    Ok(bytes)
}
