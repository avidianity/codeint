use std::collections::BTreeMap;
use std::path::Path;

use codeint_config::{
    BASELINE_PATH, Baseline, ConfigFileKind, Configuration, ConfigurationFileError,
    MAX_RENAME_THRESHOLD, Ratchet, RepoStateFile, StateFileError, compare_state,
    parse_configuration_files, read_configuration,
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
    #[error("configuration file {file} in {side} is not valid UTF-8")]
    NonUtf8ConfigurationFile {
        file: ConfigFileKind,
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
    let base_state = load_snapshot_state(&base_snapshot, "base commit")?;
    let head_state = load_head_state(&repository, head_commit)?;

    let renames = detect_baseline_renames(
        &repository,
        &base_snapshot,
        head_state.snapshot.as_ref(),
        base_state.baseline.is_some() && head_state.baseline.is_some(),
        rename_threshold,
    )?;

    let comparison = compare_state(
        &base_state.ratchet_path,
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
        &head_state.ratchet_path,
        BASELINE_PATH,
        comparison,
    ))
}

struct LoadedState {
    snapshot: Option<Snapshot>,
    ratchet_path: String,
    ratchet: Option<Ratchet>,
    baseline: Option<Baseline>,
}

fn load_snapshot_configuration(
    snapshot: &Snapshot,
    side: &'static str,
) -> Result<Configuration, StateCheckError> {
    let mut owned = Vec::new();
    for kind in ConfigFileKind::ALL {
        let repo_path = RepoPath::new(kind.file_name())
            .expect("built-in configuration file path is a valid RepoPath");
        if snapshot.files().binary_search(&repo_path).is_err() {
            continue;
        }
        let bytes = snapshot.read(&repo_path)?;
        let text = String::from_utf8(bytes)
            .map_err(|_| StateCheckError::NonUtf8ConfigurationFile { file: kind, side })?;
        owned.push((kind, text));
    }
    let entries: Vec<(ConfigFileKind, &str)> = owned
        .iter()
        .map(|(kind, text)| (*kind, text.as_str()))
        .collect();
    Ok(parse_configuration_files(&entries)?)
}

fn load_snapshot_state(
    snapshot: &Snapshot,
    side: &'static str,
) -> Result<LoadedState, StateCheckError> {
    let configuration = load_snapshot_configuration(snapshot, side)?;
    let ratchet_path = configuration.ratchet.path;
    let ratchet =
        read_snapshot_state(snapshot, RepoStateFile::Ratchet, &ratchet_path, side, |t| {
            Ratchet::parse(t, &ratchet_path)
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
        ratchet_path,
        ratchet,
        baseline,
    })
}

fn load_head_state(
    repository: &Repository,
    head_commit: Option<codeint_git::CommitId>,
) -> Result<LoadedState, StateCheckError> {
    match head_commit {
        Some(commit) => {
            let snapshot = repository.commit(commit)?;
            let mut state = load_snapshot_state(&snapshot, "head commit")?;
            state.snapshot = Some(snapshot);
            Ok(state)
        }
        None => {
            let configuration = read_configuration(repository.root())?;
            let ratchet_path = configuration.ratchet.path;
            Ok(LoadedState {
                snapshot: None,
                ratchet: Ratchet::load_optional(repository.root(), &ratchet_path)?,
                baseline: Baseline::load_optional(repository.root())?,
                ratchet_path,
            })
        }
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
