use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

use codeint_config::{Baseline, FindingsShown, PluginHostConfig};
use codeint_git::{CommitId, GitError, RenameMap, Repository, ResultCache, Snapshot};
use codeint_model::{Metric, RepoPath, SourceSet, Workspace};
use codeint_report::{
    BaseCommit, BaseDiffEdits, BaseFileEdits, CommitMeasurement, DiffReport, DiffReportOptions,
    EditedLineRange,
};

use crate::check::coverage::NewFileCoverageSource;
use crate::check::{
    CheckError, LoweringCache, MeasuredSnapshot, PreparedOwnership, SelectedPackage,
    WorkspaceContext, WorkspaceRef, measure_snapshot_with_cache, workspace_of_languages,
};
use crate::commit_measurement::{
    CommitMeasurer, NewFilesMeasurementRequest, SnapshotRef,
    measure_all_languages_for_package_with, measure_all_languages_with_new_files_with,
};
use crate::diff_checks::{
    BaseFileImports, DiffCheckResults, DiffChecksContext, collect_diff_checks,
};
pub(crate) use crate::diff_refs::Refs;
use crate::diff_refs::{Sides, sides};

pub(crate) struct DiffScope<'a> {
    pub(crate) findings: FindingsShown,
    pub(crate) package: Option<&'a str>,
    pub(crate) owner: Option<&'a str>,
    pub(crate) rename_threshold: u8,
}

struct MeasuredHead {
    selected: Option<SelectedPackage>,
    measurement: CommitMeasurement,
    new_files: Option<CommitMeasurement>,
    changed_files: BTreeSet<String>,
    renames: BTreeMap<String, String>,
    base_edits: BaseDiffEdits,
    base_snapshot: Option<Snapshot>,
    head_snapshot: Option<Snapshot>,
    head_index: Option<SnapshotIndex>,
}

pub(crate) fn diff(
    folder: &Path,
    refs: Refs<'_>,
    scope: DiffScope<'_>,
    result_cache: Option<&ResultCache>,
    plugin_host: &PluginHostConfig,
) -> Result<DiffReport, CheckError> {
    let context = WorkspaceContext::load(folder, plugin_host)?;
    diff_with_workspace(context.as_ref(), refs, scope, result_cache)
}

pub(crate) fn diff_with_workspace(
    workspace: WorkspaceRef<'_>,
    refs: Refs<'_>,
    scope: DiffScope<'_>,
    result_cache: Option<&ResultCache>,
) -> Result<DiffReport, CheckError> {
    let DiffScope {
        findings,
        package,
        owner,
        rename_threshold,
    } = scope;
    let ownership = PreparedOwnership::load(workspace.repository.root(), owner)?;
    let Sides {
        merge_base,
        head: head_label,
        head_commit,
    } = sides(workspace.repository, &refs)?;
    let check_new_file_budgets = !workspace.configuration.new_file_budgets.is_empty();
    let check_per_file = workspace.configuration.regression_limits.per_file();
    let check_diverged_clone_siblings = workspace.configuration.duplication.diverged_clone_siblings;
    let diff_check_needs = DiffCheckNeeds::from_workspace(workspace);
    let lowering_cache = LoweringCache::new();
    let mut head = measure_head(
        workspace,
        MeasureHeadRequest {
            merge_base,
            head_commit,
            package,
            result_cache,
            lowering_cache: &lowering_cache,
            check_new_file_budgets,
            check_per_file,
            check_diverged_clone_siblings,
            run_diff_checks: diff_check_needs.run,
            needs_head_index: diff_check_needs.head_index,
            rename_threshold,
        },
    )?;
    remeasure_head_if_missing_body_hashes(
        workspace,
        head_commit,
        &lowering_cache,
        diff_check_needs.head_index,
        &mut head,
    )?;
    let (base_measurement, base_index) = measure_commit_with_cache_fallback(
        workspace,
        merge_base,
        head.selected.as_ref(),
        head.base_snapshot.as_ref(),
        result_cache,
        &lowering_cache,
        CommitFallbackOptions {
            require_body_hashes: !head.renames.is_empty(),
            collect_index: diff_check_needs.base_index,
        },
    )?;
    let diff_checks = collect_diff_checks_if_enabled(
        workspace,
        &head,
        base_index,
        head_commit,
        &lowering_cache,
        diff_check_needs,
    )?;
    let baseline = Baseline::load_optional(workspace.repository.root())?;
    let mut report = DiffReport::compare_with_options(
        BaseCommit {
            git_ref: refs.base.to_owned(),
            merge_base: merge_base.to_string(),
        },
        head_label,
        base_measurement,
        head.measurement,
        DiffReportOptions {
            findings,
            budgets: &workspace.configuration.budgets,
            new_file_budgets: Some(&workspace.configuration.new_file_budgets),
            new_files: head.new_files,
            changed_files: head.changed_files,
            renames: head.renames,
            limits: &workspace.configuration.regression_limits,
            ownership: ownership.options(),
            baseline: baseline.as_ref(),
            include_test_gap_note: !workspace.configuration.coverage_reports.is_empty(),
            include_mutation_gap_note: !workspace.configuration.mutation_reports.is_empty(),
            diverged_clone_siblings: check_diverged_clone_siblings,
            base_edits: head.base_edits,
            diff_checks: diff_checks.findings,
            test_removals: diff_checks.test_removals,
        },
    );
    check_baseline_version_mismatches(baseline.as_ref(), &report)?;
    crate::ratchet::enforce_if_present(
        workspace.repository.root(),
        &workspace.configuration.ratchet.path,
        package.is_some(),
        &mut report,
        DiffReport::set_ratchet_note,
        DiffReport::apply_ratchet,
    )?;
    Ok(report)
}

#[derive(Clone, Copy)]
struct DiffCheckNeeds {
    run: bool,
    head_index: bool,
    base_index: bool,
}

impl DiffCheckNeeds {
    fn from_workspace(workspace: WorkspaceRef<'_>) -> Self {
        let config = &workspace.configuration.diff_checks;
        let run = config.any_enabled();
        let head_index = run
            && (config.weakened_tests || config.added_suppressions || config.test_only_branches);
        let base_index = run && config.weakened_tests;
        Self {
            run,
            head_index,
            base_index,
        }
    }
}

fn resolve_head_index(
    workspace: WorkspaceRef<'_>,
    needs_head_index: bool,
    head: &MeasuredHead,
    head_snapshot: &Snapshot,
    lowering_cache: &LoweringCache,
) -> Result<Option<SnapshotIndex>, CheckError> {
    if !needs_head_index || head.head_index.is_some() {
        return Ok(None);
    }
    Ok(Some(collect_snapshot_index(
        workspace,
        head_snapshot,
        workspace.configuration,
        lowering_cache,
        false,
    )?))
}

fn drop_unloaded_base_languages(
    workspace: WorkspaceRef<'_>,
    base_configuration: Option<&mut codeint_config::Configuration>,
) {
    let Some(base_configuration) = base_configuration else {
        return;
    };
    let loaded_names: Vec<&str> = workspace
        .plugins
        .as_named()
        .iter()
        .map(|named| named.name)
        .collect();
    let dropped = base_configuration.languages.retain_plugins(&loaded_names);
    if !dropped.is_empty() {
        eprintln!(
            "codeint: ignored merge-base languages entries for unloaded Language plugins: {}",
            dropped.join(", ")
        );
    }
}

fn resolve_base_index(
    workspace: WorkspaceRef<'_>,
    needs_base_index: bool,
    precomputed: Option<SnapshotIndex>,
    base_snapshot: &Snapshot,
    base_configuration: &codeint_config::Configuration,
    lowering_cache: &LoweringCache,
) -> Result<SnapshotIndex, CheckError> {
    if !needs_base_index {
        return Ok(SnapshotIndex::default());
    }
    let same_configuration = serde_json::to_value(base_configuration).ok()
        == serde_json::to_value(workspace.configuration).ok();
    match precomputed.filter(|_| same_configuration) {
        Some(index) => Ok(index),
        None => collect_snapshot_index(
            workspace,
            base_snapshot,
            base_configuration,
            lowering_cache,
            true,
        ),
    }
}

fn collect_diff_checks_if_enabled(
    workspace: WorkspaceRef<'_>,
    head: &MeasuredHead,
    precomputed_base_index: Option<SnapshotIndex>,
    head_commit: Option<CommitId>,
    lowering_cache: &LoweringCache,
    needs: DiffCheckNeeds,
) -> Result<DiffCheckResults, CheckError> {
    if !needs.run {
        return Ok(DiffCheckResults::default());
    }
    let (Some(base_snapshot), Some(head_snapshot)) =
        (head.base_snapshot.as_ref(), head.head_snapshot.as_ref())
    else {
        return Ok(DiffCheckResults::default());
    };
    let fallback_head_index = resolve_head_index(
        workspace,
        needs.head_index,
        head,
        head_snapshot,
        lowering_cache,
    )?;
    let empty_index = SnapshotIndex::default();
    let head_index = head
        .head_index
        .as_ref()
        .or(fallback_head_index.as_ref())
        .unwrap_or(&empty_index);
    let mut loaded_base_configuration = if needs.base_index {
        crate::state::load_base_configuration(base_snapshot).map_err(Box::new)?
    } else {
        None
    };
    drop_unloaded_base_languages(workspace, loaded_base_configuration.as_mut());
    let base_configuration = loaded_base_configuration
        .as_ref()
        .unwrap_or(workspace.configuration);
    let base_index = resolve_base_index(
        workspace,
        needs.base_index,
        precomputed_base_index,
        base_snapshot,
        base_configuration,
        lowering_cache,
    )?;
    let base_workspace = if base_index.workspace.has_members() {
        &base_index.workspace
    } else {
        &head_index.workspace
    };
    let project_policies: Vec<_> = workspace
        .plugins
        .as_named()
        .iter()
        .filter_map(|named| named.project_policy)
        .collect();
    let metric_plugins = workspace.plugins.metric_plugins();
    let current_metric_versions = Metric::versions_with_plugins(&metric_plugins);
    collect_diff_checks(&DiffChecksContext {
        repository: workspace.repository,
        configuration: workspace.configuration,
        base_configuration,
        base_snapshot,
        head_snapshot,
        head_commit,
        renames: &head.renames,
        current_metric_versions: &current_metric_versions,
        selected_package: head.selected.as_ref(),
        base_workspace,
        head_workspace: &head_index.workspace,
        base_source_sets: &base_index.source_sets,
        head_source_sets: &head_index.source_sets,
        base_imports: &base_index.imports,
        project_policies: &project_policies,
    })
}

#[derive(Default)]
struct SnapshotIndex {
    source_sets: BTreeMap<RepoPath, SourceSet>,
    imports: BTreeMap<RepoPath, BaseFileImports>,
    workspace: Workspace,
}

fn collect_snapshot_index(
    workspace: WorkspaceRef<'_>,
    snapshot: &Snapshot,
    configuration: &codeint_config::Configuration,
    lowering_cache: &LoweringCache,
    include_imports: bool,
) -> Result<SnapshotIndex, CheckError> {
    let named = workspace.plugins.as_named();
    let measured =
        measure_snapshot_with_cache(snapshot, &named, configuration, Some(lowering_cache))?;
    Ok(snapshot_index_from_measured(&measured, include_imports))
}

fn snapshot_index_from_measured(
    measured: &MeasuredSnapshot,
    include_imports: bool,
) -> SnapshotIndex {
    let workspace = workspace_of_languages(&measured.languages);
    let source_sets = measured
        .languages
        .iter()
        .flat_map(|language| language.model.files.iter())
        .map(|file| (file.path.clone(), file.model.source_set))
        .collect();
    if !include_imports {
        return SnapshotIndex {
            source_sets,
            imports: BTreeMap::new(),
            workspace,
        };
    }
    let mut imports: BTreeMap<RepoPath, BaseFileImports> = BTreeMap::new();
    for language in &measured.languages {
        let all_imports = language
            .model
            .runtime_imports
            .iter()
            .chain(&language.model.type_only_imports)
            .chain(&language.model.type_imports);
        for item in all_imports {
            let entry = imports.entry(item.importer.clone()).or_default();
            match &item.resolution {
                codeint_model::ImportResolution::Resolved(targets) => {
                    entry
                        .resolved
                        .push((item.specifier.clone(), targets.clone()));
                }
                codeint_model::ImportResolution::External(_)
                | codeint_model::ImportResolution::Unresolved { .. } => {
                    entry.unresolved.push(item.specifier.clone());
                }
                codeint_model::ImportResolution::Builtin => {}
            }
        }
    }
    SnapshotIndex {
        source_sets,
        imports,
        workspace,
    }
}

fn remeasure_head_if_missing_body_hashes(
    workspace: WorkspaceRef<'_>,
    head_commit: Option<CommitId>,
    lowering_cache: &LoweringCache,
    needs_head_index: bool,
    head: &mut MeasuredHead,
) -> Result<(), CheckError> {
    if head.renames.is_empty() || !head.measurement.has_missing_body_hashes() {
        return Ok(());
    }
    if let Some(commit) = head_commit {
        let (measurement, index) = measure_commit_with_cache_fallback(
            workspace,
            commit,
            head.selected.as_ref(),
            head.head_snapshot.as_ref(),
            None,
            lowering_cache,
            CommitFallbackOptions {
                require_body_hashes: false,
                collect_index: needs_head_index && head.head_index.is_none(),
            },
        )?;
        head.measurement = measurement;
        if head.head_index.is_none() {
            head.head_index = index;
        }
    }
    Ok(())
}

struct CommitFallbackOptions {
    require_body_hashes: bool,
    collect_index: bool,
}

fn measure_commit_with_cache_fallback(
    workspace: WorkspaceRef<'_>,
    commit: CommitId,
    selected: Option<&SelectedPackage>,
    snapshot: Option<&Snapshot>,
    result_cache: Option<&ResultCache>,
    lowering_cache: &LoweringCache,
    options: CommitFallbackOptions,
) -> Result<(CommitMeasurement, Option<SnapshotIndex>), CheckError> {
    let package = selected.map(|pkg| pkg.as_str());
    let measurer = CommitMeasurer::new(
        workspace.repository,
        workspace.configuration,
        workspace.plugins,
        result_cache,
        Some(lowering_cache),
    )
    .with_package(package);
    let (measurement, observed) =
        measurer.measure_with_observer(commit, selected, snapshot, |m| {
            options
                .collect_index
                .then(|| snapshot_index_from_measured(m, true))
        })?;
    if options.require_body_hashes && measurement.has_missing_body_hashes() {
        let fresh = CommitMeasurer::new(
            workspace.repository,
            workspace.configuration,
            workspace.plugins,
            None,
            Some(lowering_cache),
        )
        .with_package(package);
        let (fresh_measurement, fresh_observed) =
            fresh.measure_with_observer(commit, selected, snapshot, |m| {
                options
                    .collect_index
                    .then(|| snapshot_index_from_measured(m, true))
            })?;
        return Ok((fresh_measurement, fresh_observed.flatten()));
    }
    Ok((measurement, observed.flatten()))
}

fn check_baseline_version_mismatches(
    baseline: Option<&Baseline>,
    report: &DiffReport,
) -> Result<(), CheckError> {
    let Some(baseline) = baseline else {
        return Ok(());
    };
    let mismatches = baseline.version_mismatches(&report.head_baseline_metrics());
    if !mismatches.is_empty() {
        return Err(CheckError::BaselineVersionMismatch {
            mismatches,
            supports_ignore_baseline: false,
        });
    }
    Ok(())
}

struct NewFilesHeadMeasurement {
    selected: Option<SelectedPackage>,
    measurement: CommitMeasurement,
    new_files: Option<CommitMeasurement>,
    head_index: Option<SnapshotIndex>,
}

struct MeasureHeadRequest<'a> {
    merge_base: CommitId,
    head_commit: Option<CommitId>,
    package: Option<&'a str>,
    result_cache: Option<&'a ResultCache>,
    lowering_cache: &'a LoweringCache,
    check_new_file_budgets: bool,
    check_per_file: bool,
    check_diverged_clone_siblings: bool,
    run_diff_checks: bool,
    needs_head_index: bool,
    rename_threshold: u8,
}

fn measure_head(
    context: WorkspaceRef<'_>,
    request: MeasureHeadRequest<'_>,
) -> Result<MeasuredHead, CheckError> {
    if !request.check_new_file_budgets
        && !request.check_per_file
        && !request.check_diverged_clone_siblings
        && !request.run_diff_checks
        && request.rename_threshold == 0
    {
        let (selected, measurement, head_index) = measure_head_without_new_files(
            context,
            request.head_commit,
            None,
            request.package,
            request.result_cache,
            request.lowering_cache,
            false,
        )?;
        return Ok(MeasuredHead {
            selected,
            measurement,
            new_files: None,
            changed_files: BTreeSet::new(),
            renames: BTreeMap::new(),
            base_edits: BaseDiffEdits::default(),
            base_snapshot: None,
            head_snapshot: None,
            head_index,
        });
    }
    measure_head_with_snapshots(context, request)
}

fn measure_head_with_snapshots(
    context: WorkspaceRef<'_>,
    request: MeasureHeadRequest<'_>,
) -> Result<MeasuredHead, CheckError> {
    let head_snapshot = open_head_snapshot(context.repository, request.head_commit)?;
    let base_snapshot = context.repository.commit(request.merge_base)?;
    let rename_map = head_snapshot.detect_renames_from(&base_snapshot, request.rename_threshold)?;
    let renames = rename_map.as_string_map();
    let changed_files =
        collect_changed_files(&base_snapshot, &head_snapshot, request.check_per_file)?;
    let base_edits = collect_base_edits(
        &base_snapshot,
        &head_snapshot,
        &rename_map,
        request.check_diverged_clone_siblings,
    )?;
    if let Some(measured) = measure_head_if_new_files(
        context,
        &base_snapshot,
        &head_snapshot,
        &rename_map,
        &request,
    )? {
        return Ok(MeasuredHead {
            selected: measured.selected,
            measurement: measured.measurement,
            new_files: measured.new_files,
            changed_files,
            renames,
            base_edits,
            base_snapshot: Some(base_snapshot),
            head_snapshot: Some(head_snapshot),
            head_index: measured.head_index,
        });
    }
    let (selected, measurement, head_index) = measure_head_without_new_files(
        context,
        request.head_commit,
        Some(&head_snapshot),
        request.package,
        request.result_cache,
        request.lowering_cache,
        request.needs_head_index,
    )?;
    Ok(MeasuredHead {
        selected,
        measurement,
        new_files: None,
        changed_files,
        renames,
        base_edits,
        base_snapshot: Some(base_snapshot),
        head_snapshot: Some(head_snapshot),
        head_index,
    })
}

fn collect_base_edits(
    base_snapshot: &Snapshot,
    head_snapshot: &Snapshot,
    renames: &RenameMap,
    enabled: bool,
) -> Result<BaseDiffEdits, GitError> {
    if !enabled {
        return Ok(BaseDiffEdits::default());
    }
    let git_edits = head_snapshot.base_diff_edits_from(base_snapshot, renames)?;
    Ok(BaseDiffEdits {
        edited_files: git_edits
            .edited_files
            .into_iter()
            .map(|(path, edits)| {
                (
                    path,
                    BaseFileEdits {
                        changed_lines: edits
                            .changed_lines
                            .into_iter()
                            .map(|range| EditedLineRange {
                                start: range.start,
                                end: range.end,
                            })
                            .collect(),
                        insertions_after: edits.insertions_after,
                    },
                )
            })
            .collect(),
        deleted_files: git_edits.deleted_files,
    })
}

fn collect_changed_files(
    base_snapshot: &Snapshot,
    head_snapshot: &Snapshot,
    enabled: bool,
) -> Result<BTreeSet<String>, GitError> {
    if !enabled {
        return Ok(BTreeSet::new());
    }
    Ok(head_snapshot
        .changed_files_from(base_snapshot)?
        .into_iter()
        .map(|path| path.to_string())
        .collect())
}

fn measure_head_if_new_files(
    context: WorkspaceRef<'_>,
    base_snapshot: &Snapshot,
    head_snapshot: &Snapshot,
    renames: &RenameMap,
    request: &MeasureHeadRequest<'_>,
) -> Result<Option<NewFilesHeadMeasurement>, CheckError> {
    if !request.check_new_file_budgets {
        return Ok(None);
    }
    let new_files = newly_added_files(base_snapshot, head_snapshot, renames);
    if new_files.is_empty() {
        return Ok(None);
    }
    let coverage_source = match request.head_commit {
        Some(commit) => NewFileCoverageSource::Head(context.repository, commit),
        None => NewFileCoverageSource::WorkingTree(context.repository.root()),
    };
    let needs_head_index = request.needs_head_index;
    let (selected, measurement, new_files, head_index) = measure_all_languages_with_new_files_with(
        NewFilesMeasurementRequest {
            tree: head_snapshot,
            new_files: &new_files,
            plugins: context.plugins,
            configuration: context.configuration,
            package: request.package,
            lowering_cache: Some(request.lowering_cache),
            coverage_source,
        },
        |measured| needs_head_index.then(|| snapshot_index_from_measured(measured, false)),
    )?;
    Ok(Some(NewFilesHeadMeasurement {
        selected,
        measurement,
        new_files,
        head_index,
    }))
}

fn open_head_snapshot(
    repository: &Repository,
    head_commit: Option<CommitId>,
) -> Result<Snapshot, GitError> {
    match head_commit {
        None => repository.working_tree(),
        Some(commit) => repository.commit(commit),
    }
}

fn newly_added_files(
    base_snapshot: &Snapshot,
    head_snapshot: &Snapshot,
    renames: &RenameMap,
) -> HashSet<RepoPath> {
    let base_files: HashSet<&RepoPath> = base_snapshot.files().iter().collect();
    head_snapshot
        .files()
        .iter()
        .filter(|path| !base_files.contains(path) && !renames.is_renamed_destination(path))
        .cloned()
        .collect()
}

fn measure_head_without_new_files(
    context: WorkspaceRef<'_>,
    head_commit: Option<CommitId>,
    head_snapshot: Option<&Snapshot>,
    package: Option<&str>,
    result_cache: Option<&ResultCache>,
    lowering_cache: &LoweringCache,
    needs_head_index: bool,
) -> Result<
    (
        Option<SelectedPackage>,
        CommitMeasurement,
        Option<SnapshotIndex>,
    ),
    CheckError,
> {
    let Some(commit) = head_commit else {
        let tree = SnapshotRef::get_or_open(head_snapshot, || context.repository.working_tree())?;
        return measure_all_languages_for_package_with(
            tree.as_snapshot(),
            context.plugins,
            context.configuration,
            package,
            Some(lowering_cache),
            |measured| needs_head_index.then(|| snapshot_index_from_measured(measured, false)),
        );
    };
    if let Some(requested) = package {
        let tree = SnapshotRef::get_or_open(head_snapshot, || context.repository.commit(commit))?;
        measure_all_languages_for_package_with(
            tree.as_snapshot(),
            context.plugins,
            context.configuration,
            Some(requested),
            Some(lowering_cache),
            |measured| needs_head_index.then(|| snapshot_index_from_measured(measured, false)),
        )
    } else {
        let measurer = CommitMeasurer::new(
            context.repository,
            context.configuration,
            context.plugins,
            result_cache,
            Some(lowering_cache),
        );
        let (measurement, observed) =
            measurer.measure_with_observer(commit, None, head_snapshot, |measured| {
                needs_head_index.then(|| snapshot_index_from_measured(measured, false))
            })?;
        Ok((None, measurement, observed.flatten()))
    }
}
