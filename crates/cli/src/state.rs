use std::collections::BTreeMap;
use std::path::Path;

use codeint_config::{
    AcceptedTestRemoval, BASELINE_PATH, Baseline, ConfigFileKind, Configuration,
    ConfigurationFileError, MAX_RENAME_THRESHOLD, PluginHostConfig, Ratchet, RepoStateFile,
    StateFileError, compare_state, parse_configuration_files,
    parse_configuration_files_without_test_removals,
};
use codeint_git::{GitError, Repository, Snapshot, SnapshotFileLookup};
use codeint_model::{Metric, RepoPath, SourceSet};
use codeint_report::{BaseCommit, StateCheckReport};

use crate::check::{CheckError, LoadedPlugins};
use crate::commit_measurement::measure_all_languages_for_package;
use crate::diff_refs::{Refs, Sides, sides};

#[derive(Debug, thiserror::Error)]
pub(crate) enum StateCheckError {
    #[error(transparent)]
    Git(#[from] GitError),
    #[error(transparent)]
    Configuration(#[from] ConfigurationFileError),
    #[error(transparent)]
    StateFile(#[from] StateFileError),
    #[error("cannot verify the Duplication Baseline upgrade: {0}")]
    BaselineMeasurement(#[source] Box<CheckError>),
    #[error(transparent)]
    PluginLoad(Box<CheckError>),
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
    #[error("configuration file {file} in {side} is outside the Git repository")]
    ConfigurationOutsideRepository {
        file: ConfigFileKind,
        side: &'static str,
    },
}

impl StateCheckError {
    pub(crate) fn is_invalid_configuration(&self) -> bool {
        match self {
            StateCheckError::Configuration(ConfigurationFileError::Unreadable { .. }) => false,
            StateCheckError::Configuration(_)
            | StateCheckError::NonUtf8ConfigurationFile { .. }
            | StateCheckError::ConfigurationOutsideRepository { .. } => true,
            _ => false,
        }
    }
}

pub(crate) fn check(
    folder: &Path,
    base_ref: &str,
    head_ref: Option<&str>,
    rename_threshold: u8,
    plugin_host: &PluginHostConfig,
) -> Result<StateCheckReport, StateCheckError> {
    if rename_threshold > MAX_RENAME_THRESHOLD {
        return Err(StateCheckError::InvalidRenameThreshold {
            threshold: rename_threshold,
        });
    }
    let repository = Repository::discover(folder)?;
    let revisions = sides(
        &repository,
        &Refs {
            base: base_ref,
            head: head_ref,
        },
    )?;

    compare_revisions(
        &repository,
        base_ref,
        revisions,
        rename_threshold,
        plugin_host,
    )
}

fn compare_revisions(
    repository: &Repository,
    base_ref: &str,
    revisions: Sides,
    rename_threshold: u8,
    plugin_host: &PluginHostConfig,
) -> Result<StateCheckReport, StateCheckError> {
    let Sides {
        merge_base,
        head,
        head_commit,
    } = revisions;
    let base_snapshot = repository.commit(merge_base)?;
    let mut base_state =
        load_revision_state(RevisionSource::Commit(&base_snapshot), "base commit")?;
    let head_state = load_head_state(repository, head_commit)?;

    let renames = detect_baseline_renames(
        repository,
        &base_snapshot,
        head_state.snapshot.as_ref(),
        base_state.baseline.is_some() && head_state.baseline.is_some(),
        rename_threshold,
    )?;

    verify_clone_anchor_upgrades(
        &base_snapshot,
        base_state.baseline.as_mut(),
        head_state.baseline.as_ref(),
    )?;
    let plugins = LoadedPlugins::load_metric_plugins(
        repository.root(),
        &head_state.configuration,
        plugin_host,
    )
    .map_err(|error| StateCheckError::PluginLoad(Box::new(error)))?;
    let current_metric_versions = Metric::versions_with_plugins(&plugins.metric_plugins());
    let comparison = compare_state(
        &base_state.ratchet_path,
        base_state.ratchet.as_ref(),
        head_state.ratchet.as_ref(),
        base_state.baseline.as_ref(),
        head_state.baseline.as_ref(),
        &renames,
        &current_metric_versions,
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

fn verify_clone_anchor_upgrades(
    base_snapshot: &Snapshot,
    base: Option<&mut Baseline>,
    head: Option<&Baseline>,
) -> Result<(), StateCheckError> {
    let (Some(base), Some(head)) = (base, head) else {
        return Ok(());
    };
    let metric = Metric::Duplication.key();
    let upgraded_sets: Vec<SourceSet> = base
        .source_sets
        .iter()
        .into_iter()
        .filter_map(|(source_set, entries)| {
            let before = entries.get(metric)?;
            let after = head.entry(Some(source_set), metric)?;
            if before.metric_version != after.metric_version {
                return None;
            }
            let has_legacy = before
                .findings
                .iter()
                .any(|finding| finding.clone_lines.is_empty());
            let has_anchors = after
                .findings
                .iter()
                .any(|finding| !finding.clone_lines.is_empty());
            (has_legacy && has_anchors).then_some(source_set)
        })
        .collect();
    if upgraded_sets.is_empty() {
        return Ok(());
    }
    let configuration =
        load_revision_configuration(RevisionSource::Commit(base_snapshot), "base commit")?;
    let (_, measurement) = measure_all_languages_for_package(
        base_snapshot,
        &LoadedPlugins::default(),
        &configuration,
        None,
        None,
    )
    .map_err(|error| StateCheckError::BaselineMeasurement(Box::new(error)))?;
    for source_set in upgraded_sets {
        if let Some(entry) = base.source_sets.get_mut(source_set).get_mut(metric) {
            entry.upgrade_clone_line_anchors(measurement.clone_group_anchors(source_set));
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
pub(crate) enum RevisionSource<'a> {
    Commit(&'a Snapshot),
    WorkingTree(&'a Repository),
}

impl RevisionSource<'_> {
    fn read_following_symlinks(&self, path: &RepoPath) -> Result<SnapshotFileLookup, GitError> {
        match self {
            RevisionSource::Commit(snapshot) => snapshot.read_following_symlinks(path),
            RevisionSource::WorkingTree(repository) => {
                repository.read_working_tree_file_following_symlinks(path)
            }
        }
    }
}

enum RevisionFileKind<'a> {
    Config(ConfigFileKind),
    State {
        file: RepoStateFile,
        relative_path: &'a str,
    },
}

impl RevisionFileKind<'_> {
    fn outside_error(self, side: &'static str) -> StateCheckError {
        match self {
            RevisionFileKind::Config(file) => {
                StateCheckError::ConfigurationOutsideRepository { file, side }
            }
            RevisionFileKind::State {
                file,
                relative_path,
            } => StateCheckError::StateFile(StateFileError::OutsideRepository {
                file,
                path: relative_path.to_owned(),
            }),
        }
    }

    fn broken_symlink_error(self) -> StateCheckError {
        match self {
            RevisionFileKind::Config(file) => {
                StateCheckError::Configuration(ConfigurationFileError::BrokenSymlink { file })
            }
            RevisionFileKind::State {
                file,
                relative_path,
            } => StateCheckError::StateFile(StateFileError::BrokenSymlink {
                file,
                path: relative_path.to_owned(),
            }),
        }
    }

    fn not_a_file_error(self, side: &'static str) -> StateCheckError {
        match self {
            RevisionFileKind::Config(file) => {
                StateCheckError::Configuration(ConfigurationFileError::Unreadable {
                    file,
                    source: std::io::Error::new(
                        std::io::ErrorKind::InvalidInput,
                        format!("{file} in {side} is not a regular file"),
                    ),
                })
            }
            RevisionFileKind::State {
                file,
                relative_path,
            } => StateCheckError::StateFile(StateFileError::Unreadable {
                file,
                path: relative_path.to_owned(),
                source: std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    format!("{file} file {relative_path:?} in {side} is not a regular file"),
                ),
            }),
        }
    }

    fn non_utf8_error(self, side: &'static str) -> StateCheckError {
        match self {
            RevisionFileKind::Config(file) => {
                StateCheckError::NonUtf8ConfigurationFile { file, side }
            }
            RevisionFileKind::State {
                file,
                relative_path,
            } => StateCheckError::NonUtf8StateFile {
                file,
                path: relative_path.to_owned(),
                side,
            },
        }
    }
}

pub(crate) struct LoadedState {
    pub(crate) snapshot: Option<Snapshot>,
    pub(crate) has_config: bool,
    pub(crate) config_path: Option<String>,
    pub(crate) configuration: Configuration,
    pub(crate) ratchet_path: String,
    pub(crate) ratchet: Option<Ratchet>,
    pub(crate) baseline: Option<Baseline>,
}

pub(crate) fn load_states_for_diff(
    repository: &Repository,
    base_snapshot: &Snapshot,
    head_snapshot: Option<&Snapshot>,
    head_commit: Option<codeint_git::CommitId>,
) -> Result<Option<(LoadedState, LoadedState)>, StateCheckError> {
    let head_state = load_head_state_for_diff(repository, head_snapshot, head_commit)?;
    let Some(mut base_state) = load_base_state_for_diff(base_snapshot)? else {
        return Ok(None);
    };
    verify_clone_anchor_upgrades(
        base_snapshot,
        base_state.baseline.as_mut(),
        head_state.baseline.as_ref(),
    )?;
    Ok(Some((base_state, head_state)))
}

fn skip_invalid_base_configuration<T>(
    result: Result<T, StateCheckError>,
    notice: &str,
) -> Result<Option<T>, StateCheckError> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.is_invalid_configuration() => {
            eprintln!("codeint: {notice}: {}", crate::describe(&error));
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

fn load_base_state_for_diff(
    base_snapshot: &Snapshot,
) -> Result<Option<LoadedState>, StateCheckError> {
    skip_invalid_base_configuration(
        load_revision_state(RevisionSource::Commit(base_snapshot), "base commit"),
        "loosened_checks skipped: the configuration of the merge base is invalid",
    )
}

fn load_head_state_for_diff(
    repository: &Repository,
    head_snapshot: Option<&Snapshot>,
    head_commit: Option<codeint_git::CommitId>,
) -> Result<LoadedState, StateCheckError> {
    match (head_commit, head_snapshot) {
        (Some(_), Some(snapshot)) => {
            load_revision_state_for_diff(RevisionSource::Commit(snapshot), "head commit")
        }
        (Some(commit), None) => {
            let snapshot = repository.commit(commit)?;
            load_revision_state_for_diff(RevisionSource::Commit(&snapshot), "head commit")
        }
        (None, _) => {
            load_revision_state_for_diff(RevisionSource::WorkingTree(repository), "working tree")
        }
    }
}

pub(crate) fn test_removal_entries(
    source: RevisionSource<'_>,
) -> Result<Vec<AcceptedTestRemoval>, StateCheckError> {
    let configuration = load_revision_configuration(source, "compared revision")?;
    Ok(configuration.diff_checks.accepted_test_removals)
}

pub(crate) fn load_base_configuration(
    base_snapshot: &Snapshot,
) -> Result<Option<Configuration>, StateCheckError> {
    skip_invalid_base_configuration(
        load_revision_configuration(RevisionSource::Commit(base_snapshot), "base commit"),
        "using head configuration for merge-base indexing, because the configuration of the merge base is invalid",
    )
}

fn read_revision_text(
    source: RevisionSource<'_>,
    repo_path: &RepoPath,
    kind: RevisionFileKind<'_>,
    side: &'static str,
) -> Result<Option<String>, StateCheckError> {
    let bytes = match source.read_following_symlinks(repo_path)? {
        SnapshotFileLookup::Missing => return Ok(None),
        SnapshotFileLookup::File(bytes) => bytes,
        SnapshotFileLookup::OutsideRepository => return Err(kind.outside_error(side)),
        SnapshotFileLookup::BrokenSymlink => return Err(kind.broken_symlink_error()),
        SnapshotFileLookup::NotAFile => return Err(kind.not_a_file_error(side)),
    };
    let text = String::from_utf8(bytes).map_err(|_| kind.non_utf8_error(side))?;
    Ok(Some(text))
}

fn read_revision_config_entries(
    source: RevisionSource<'_>,
    side: &'static str,
) -> Result<Vec<(ConfigFileKind, String)>, StateCheckError> {
    let mut owned = Vec::new();
    for kind in ConfigFileKind::ALL {
        let repo_path = RepoPath::new(kind.file_name())
            .expect("built-in configuration file path is a valid RepoPath");
        let Some(text) =
            read_revision_text(source, &repo_path, RevisionFileKind::Config(kind), side)?
        else {
            continue;
        };
        owned.push((kind, text));
    }
    Ok(owned)
}

fn load_revision_configuration_with_meta(
    source: RevisionSource<'_>,
    side: &'static str,
    allow_invalid_test_removals: bool,
) -> Result<(bool, Option<String>, Configuration), StateCheckError> {
    let owned = read_revision_config_entries(source, side)?;
    let has_config = !owned.is_empty();
    let config_path = owned.first().map(|(kind, _)| kind.file_name().to_owned());
    let entries: Vec<(ConfigFileKind, &str)> = owned
        .iter()
        .map(|(kind, text)| (*kind, text.as_str()))
        .collect();
    let configuration = match parse_configuration_files(&entries) {
        Ok(configuration) => configuration,
        Err(ConfigurationFileError::InvalidAcceptedTestRemoval { .. })
            if allow_invalid_test_removals =>
        {
            parse_configuration_files_without_test_removals(&entries)?
        }
        Err(error) => return Err(error.into()),
    };
    Ok((has_config, config_path, configuration))
}

fn load_revision_configuration(
    source: RevisionSource<'_>,
    side: &'static str,
) -> Result<Configuration, StateCheckError> {
    Ok(load_revision_configuration_with_meta(source, side, false)?.2)
}

fn load_revision_state(
    source: RevisionSource<'_>,
    side: &'static str,
) -> Result<LoadedState, StateCheckError> {
    load_revision_state_with_mode(source, side, false)
}

fn load_revision_state_for_diff(
    source: RevisionSource<'_>,
    side: &'static str,
) -> Result<LoadedState, StateCheckError> {
    load_revision_state_with_mode(source, side, true)
}

fn load_revision_state_with_mode(
    source: RevisionSource<'_>,
    side: &'static str,
    allow_invalid_test_removals: bool,
) -> Result<LoadedState, StateCheckError> {
    let (has_config, config_path, configuration) =
        load_revision_configuration_with_meta(source, side, allow_invalid_test_removals)?;
    let ratchet_path = configuration.ratchet.path.clone();
    let ratchet = read_revision_state(source, RepoStateFile::Ratchet, &ratchet_path, side, |t| {
        Ratchet::parse(t, &ratchet_path)
    })?;
    let baseline = read_revision_state(
        source,
        RepoStateFile::Baseline,
        BASELINE_PATH,
        side,
        Baseline::parse,
    )?;
    Ok(LoadedState {
        snapshot: None,
        has_config,
        config_path,
        configuration,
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
            let mut state = load_revision_state(RevisionSource::Commit(&snapshot), "head commit")?;
            state.snapshot = Some(snapshot);
            Ok(state)
        }
        None => load_revision_state(RevisionSource::WorkingTree(repository), "working tree"),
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

fn read_revision_state<T>(
    source: RevisionSource<'_>,
    file: RepoStateFile,
    relative_path: &str,
    side: &'static str,
    parse: impl FnOnce(&str) -> Result<T, StateFileError>,
) -> Result<Option<T>, StateCheckError> {
    let repo_path = canonicalize_relative_repo_path(file, relative_path)?;
    let kind = RevisionFileKind::State {
        file,
        relative_path,
    };
    let Some(text) = read_revision_text(source, &repo_path, kind, side)? else {
        return Ok(None);
    };
    parse(&text).map(Some).map_err(StateCheckError::StateFile)
}
