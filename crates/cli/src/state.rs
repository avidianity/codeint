use std::collections::BTreeMap;
use std::path::Path;

use codeint_config::{
    BASELINE_PATH, Baseline, ConfigurationFileError, MAX_RENAME_THRESHOLD, Ratchet, RepoStateFile,
    StateFileError, compare_state, read_configuration,
};
use codeint_git::{GitError, Repository, Snapshot};
use codeint_model::RepoPath;
use codeint_report::{BaseCommit, StateCheckReport};

use crate::diff::{Refs, Sides, sides};

#[derive(Debug, thiserror::Error)]
pub(crate) enum StateCheckError {
    #[error(transparent)]
    Git(#[from] GitError),
    #[error(transparent)]
    Configuration(#[from] ConfigurationFileError),
    #[error(transparent)]
    StateFile(#[from] StateFileError),
    #[error("rename threshold {threshold} is out of range (0..={MAX_RENAME_THRESHOLD})")]
    InvalidRenameThreshold { threshold: u8 },
    #[error("invalid {file} path {path:?}")]
    InvalidStateFilePath { file: RepoStateFile, path: String },
    #[error("{file} file {path:?} in {side} is not valid UTF-8")]
    NonUtf8StateFile {
        file: RepoStateFile,
        path: String,
        side: &'static str,
    },
}

pub(crate) fn check(
    folder: &Path,
    base_ref: &str,
    head_ref: Option<&str>,
    rename_threshold: u8,
) -> Result<StateCheckReport, StateCheckError> {
    if rename_threshold > MAX_RENAME_THRESHOLD {
        return Err(StateCheckError::InvalidRenameThreshold {
            threshold: rename_threshold,
        });
    }
    let repository = Repository::discover(folder)?;
    let configuration = read_configuration(repository.root())?;
    let ratchet_path = configuration.ratchet.path.as_str();
    let Sides {
        merge_base,
        head,
        head_commit,
    } = sides(
        &repository,
        &Refs {
            base: base_ref,
            head: head_ref,
        },
    )?;

    let base_snapshot = repository.commit(merge_base)?;
    let base_state = load_snapshot_state(&base_snapshot, ratchet_path, "base commit")?;
    let head_state = load_head_state(&repository, head_commit, ratchet_path)?;

    let renames = detect_baseline_renames(
        &repository,
        &base_snapshot,
        head_state.snapshot.as_ref(),
        base_state.baseline.is_some() && head_state.baseline.is_some(),
        rename_threshold,
    )?;

    let comparison = compare_state(
        ratchet_path,
        base_state.ratchet.as_ref(),
        head_state.ratchet.as_ref(),
        base_state.baseline.as_ref(),
        head_state.baseline.as_ref(),
        &renames,
    );

    Ok(StateCheckReport::from_comparison(
        BaseCommit {
            git_ref: base_ref.to_owned(),
            merge_base: merge_base.to_string(),
        },
        head,
        ratchet_path,
        BASELINE_PATH,
        comparison,
    ))
}

struct LoadedState {
    snapshot: Option<Snapshot>,
    ratchet: Option<Ratchet>,
    baseline: Option<Baseline>,
}

fn load_snapshot_state(
    snapshot: &Snapshot,
    ratchet_path: &str,
    side: &'static str,
) -> Result<LoadedState, StateCheckError> {
    let ratchet = read_snapshot_state(snapshot, RepoStateFile::Ratchet, ratchet_path, side, |t| {
        Ratchet::parse(t, ratchet_path)
    })?;
    let baseline = read_snapshot_state(
        snapshot,
        RepoStateFile::Baseline,
        BASELINE_PATH,
        side,
        Baseline::parse,
    )?;
    Ok(LoadedState {
        snapshot: None,
        ratchet,
        baseline,
    })
}

fn load_head_state(
    repository: &Repository,
    head_commit: Option<codeint_git::CommitId>,
    ratchet_path: &str,
) -> Result<LoadedState, StateCheckError> {
    match head_commit {
        Some(commit) => {
            let snapshot = repository.commit(commit)?;
            let mut state = load_snapshot_state(&snapshot, ratchet_path, "head commit")?;
            state.snapshot = Some(snapshot);
            Ok(state)
        }
        None => Ok(LoadedState {
            snapshot: None,
            ratchet: Ratchet::load_optional(repository.root(), ratchet_path)?,
            baseline: Baseline::load_optional(repository.root())?,
        }),
    }
}

fn detect_baseline_renames(
    repository: &Repository,
    base_snapshot: &Snapshot,
    head_snapshot: Option<&Snapshot>,
    both_baselines_present: bool,
    rename_threshold: u8,
) -> Result<BTreeMap<String, String>, StateCheckError> {
    if !both_baselines_present || rename_threshold == 0 {
        return Ok(BTreeMap::new());
    }
    let owned_working_tree;
    let head_ref_snapshot = match head_snapshot {
        Some(snapshot) => snapshot,
        None => {
            owned_working_tree = repository.working_tree()?;
            &owned_working_tree
        }
    };
    Ok(head_ref_snapshot
        .detect_renames_from(base_snapshot, rename_threshold)?
        .as_string_map())
}

fn canonicalize_relative_repo_path(
    file: RepoStateFile,
    relative_path: &str,
) -> Result<RepoPath, StateCheckError> {
    let normalized = relative_path
        .split(['/', '\\'])
        .filter(|segment| !segment.is_empty() && *segment != ".")
        .collect::<Vec<_>>()
        .join("/");
    RepoPath::new(normalized).map_err(|_| StateCheckError::InvalidStateFilePath {
        file,
        path: relative_path.to_owned(),
    })
}

fn read_snapshot_text(
    snapshot: &Snapshot,
    file: RepoStateFile,
    relative_path: &str,
    side: &'static str,
) -> Result<Option<String>, StateCheckError> {
    let repo_path = canonicalize_relative_repo_path(file, relative_path)?;
    if snapshot.files().binary_search(&repo_path).is_err() {
        return Ok(None);
    }
    let bytes = snapshot.read(&repo_path)?;
    let text = String::from_utf8(bytes).map_err(|_| StateCheckError::NonUtf8StateFile {
        file,
        path: relative_path.to_owned(),
        side,
    })?;
    Ok(Some(text))
}

fn read_snapshot_state<T>(
    snapshot: &Snapshot,
    file: RepoStateFile,
    relative_path: &str,
    side: &'static str,
    parse: impl FnOnce(&str) -> Result<T, StateFileError>,
) -> Result<Option<T>, StateCheckError> {
    let Some(text) = read_snapshot_text(snapshot, file, relative_path, side)? else {
        return Ok(None);
    };
    parse(&text).map(Some).map_err(StateCheckError::StateFile)
}
