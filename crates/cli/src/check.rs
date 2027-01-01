use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use codeint_config::{
    Baseline, Codeowners, ConfigFileKind, Configuration, DependenciesConfig, EntryPoints,
    ExportHygieneConfig, FindingsShown, LanguageCoverage, OwnerFilter, PluginHostConfig,
    PluginKind, UnusedExportsConfig, UnusedMembersConfig, display_package_key, read_configuration,
};
use codeint_git::{CommitId, Repository, Snapshot, SymlinkDiagnostic, SymlinkIssueKind};
use codeint_metrics::{
    DependencyHygiene, ExportHygiene, OrphanFiles, UnusedExports, UnusedMembers,
};
use codeint_model::{
    CodeModel, ImportResolution, LanguagePlugin, Manifest, MetricPlugin, RepoPath, SourceFile,
    SourceSet, Workspace,
};
use codeint_plugin_host::{
    CSS_PLUGIN_NAME, NamedLanguagePlugin, TYPESCRIPT_JAVASCRIPT_PLUGIN_NAME, WasmLanguagePlugin,
    WasmMetricPlugin, built_in_language_descriptors, built_in_language_names,
    built_in_language_plugins, load_language_plugins_with_limits, load_metric_plugins_with_limits,
};
use codeint_report::{
    ConfigUnusedExportsPolicy, ConfigUnusedMembersPolicy, FileDiagnosticEntry, LanguageSchema,
    MeasuredLanguage, OwnershipOptions, Report, ReportExtras, ReportOptions, ScopeSummaryEntry,
};

mod control_characters;
pub(crate) mod coverage;
mod errors;
mod frameworks;
mod lowering;
mod manifests;
pub(crate) mod mutation;
mod package_filter;
mod policies;
mod scope;
#[cfg(test)]
mod tests;

pub(crate) use errors::CheckError;
pub(crate) use lowering::{LoweringCache, VersionedLanguagePlugin};
pub(crate) use manifests::{find_workspace, read_manifests};
#[cfg(test)]
use package_filter::filter_model_to_package;
pub(crate) use package_filter::{
    SelectedPackage, filter_languages_to_package, select_workspace_package, workspace_of_languages,
};
pub(crate) use policies::{compute_policies, compute_policies_for_subset};

pub(crate) fn built_in_languages() -> Vec<LanguageSchema> {
    built_in_language_descriptors()
        .into_iter()
        .map(|descriptor| LanguageSchema {
            name: descriptor.name,
            extensions: descriptor.extensions,
        })
        .collect()
}

#[derive(Default)]
pub(crate) struct LoadedPlugins {
    external_languages: Vec<(String, WasmLanguagePlugin)>,
    external_metrics: Vec<(String, WasmMetricPlugin)>,
}

impl LoadedPlugins {
    fn load_external_metrics(
        repository_root: &Path,
        configuration: &Configuration,
        plugin_host: &PluginHostConfig,
        reserved: &[&str],
    ) -> Result<Vec<(String, WasmMetricPlugin)>, CheckError> {
        let config_file = configuration.config_file();
        load_metric_plugins_with_limits(
            repository_root,
            &configuration.plugins,
            reserved,
            plugin_host,
            configuration.plugin_limits,
        )
        .map_err(|error| CheckError::plugin_host(config_file, error))
    }

    pub(crate) fn load(
        repository_root: &Path,
        configuration: &Configuration,
        plugin_host: &PluginHostConfig,
    ) -> Result<LoadedPlugins, CheckError> {
        let reserved = built_in_language_names();
        let config_file = configuration.config_file();
        let external_languages = load_language_plugins_with_limits(
            repository_root,
            &configuration.plugins,
            &reserved,
            plugin_host,
            configuration.plugin_limits,
        )
        .map_err(|error| CheckError::plugin_host(config_file, error))?;
        let external_metrics =
            Self::load_external_metrics(repository_root, configuration, plugin_host, &reserved)?;
        let metric_keys: Vec<&str> = external_metrics
            .iter()
            .map(|(_, plugin)| plugin.key())
            .collect();
        configuration.validate_metrics(&metric_keys)?;
        let loaded = LoadedPlugins {
            external_languages,
            external_metrics,
        };
        let named = loaded.as_named();
        let plugin_names: Vec<&str> = named.iter().map(|plugin| plugin.name).collect();
        configuration.validate_scoped_languages(&plugin_names)?;
        scope::validate_configured_dialects(&named, configuration)?;
        scope::validate_disabled_hazard_rules(&named, configuration)?;
        frameworks::validate_configured_framework_profiles(&named, configuration)?;
        Ok(loaded)
    }

    pub(crate) fn load_metric_plugins(
        repository_root: &Path,
        configuration: &Configuration,
        plugin_host: &PluginHostConfig,
    ) -> Result<LoadedPlugins, CheckError> {
        let reserved = built_in_language_names();
        let external_metrics =
            Self::load_external_metrics(repository_root, configuration, plugin_host, &reserved)?;
        Ok(LoadedPlugins {
            external_languages: Vec::new(),
            external_metrics,
        })
    }

    pub(crate) fn as_named(&self) -> Vec<NamedLanguagePlugin<'_>> {
        built_in_language_plugins()
            .iter()
            .copied()
            .chain(self.external_languages.iter().map(|(name, plugin)| {
                NamedLanguagePlugin::new(name.as_str(), plugin as &dyn LanguagePlugin)
            }))
            .collect()
    }

    pub(crate) fn metric_plugins(&self) -> Vec<&dyn MetricPlugin> {
        self.external_metrics
            .iter()
            .map(|(_, plugin)| plugin as &dyn MetricPlugin)
            .collect()
    }
}

#[derive(Clone, Copy)]
pub(crate) struct WorkspaceRef<'a> {
    pub(crate) repository: &'a Repository,
    pub(crate) configuration: &'a Configuration,
    pub(crate) plugins: &'a LoadedPlugins,
}

impl<'a> WorkspaceRef<'a> {
    pub(crate) fn measure_working_tree_model(self) -> Result<CodeModel, CheckError> {
        self.measure_working_tree_model_for_package(None)
    }

    pub(crate) fn measure_commit_model(self, commit: CommitId) -> Result<CodeModel, CheckError> {
        let plugins = self.plugins.as_named();
        let tree = self.repository.commit(commit)?;
        let languages = measure_with(&tree, &plugins, self.configuration)?;
        Ok(CodeModel::merge(
            languages.into_iter().map(|language| language.model),
        ))
    }

    pub(crate) fn measure_working_tree_model_for_package(
        self,
        package: Option<&str>,
    ) -> Result<CodeModel, CheckError> {
        let plugins = self.plugins.as_named();
        let tree = self.repository.working_tree()?;
        let mut languages = measure_with(&tree, &plugins, self.configuration)?;
        let workspace = if let Some(requested) = package {
            let workspace = workspace_of_languages(&languages);
            let selected = select_workspace_package(&workspace, requested)?;
            filter_languages_to_package(&mut languages, &selected);
            Some(workspace)
        } else {
            None
        };
        let mut model = CodeModel::merge(languages.into_iter().map(|language| language.model));
        if let Some(workspace) = workspace {
            model.workspace = workspace;
        }
        Ok(model)
    }

    pub(crate) fn measure_working_tree_snapshot(self) -> Result<MeasuredSnapshot, CheckError> {
        let plugins = self.plugins.as_named();
        let tree = self.repository.working_tree()?;
        measure_snapshot(&tree, &plugins, self.configuration)
    }
}

pub(crate) struct WorkspaceContext {
    pub(crate) repository: Repository,
    pub(crate) configuration: Configuration,
    pub(crate) plugins: LoadedPlugins,
}

impl WorkspaceContext {
    pub(crate) fn load(
        folder: &Path,
        plugin_host: &PluginHostConfig,
    ) -> Result<WorkspaceContext, CheckError> {
        let repository = Repository::discover(folder)?;
        let configuration = read_configuration(repository.root())?;
        let plugins = LoadedPlugins::load(repository.root(), &configuration, plugin_host)?;
        Ok(WorkspaceContext {
            repository,
            configuration,
            plugins,
        })
    }

    pub(crate) fn as_ref(&self) -> WorkspaceRef<'_> {
        WorkspaceRef {
            repository: &self.repository,
            configuration: &self.configuration,
            plugins: &self.plugins,
        }
    }
}

pub(crate) struct PreparedOwnership {
    pub(crate) codeowners: Option<Codeowners>,
    pub(crate) owner_filter: Option<OwnerFilter>,
}

impl PreparedOwnership {
    pub(crate) fn load(
        repository_root: &Path,
        owner_pattern: Option<&str>,
    ) -> Result<PreparedOwnership, CheckError> {
        let codeowners = Codeowners::load(repository_root)?;
        let owner_filter = owner_pattern.map(OwnerFilter::new).transpose()?;
        Ok(PreparedOwnership {
            codeowners,
            owner_filter,
        })
    }

    pub(crate) fn options(&self) -> OwnershipOptions<'_> {
        OwnershipOptions {
            codeowners: self.codeowners.as_ref(),
            owner_filter: self.owner_filter.as_ref(),
        }
    }
}

pub(crate) struct CheckScope<'a> {
    pub(crate) findings: FindingsShown,
    pub(crate) package: Option<&'a str>,
    pub(crate) owner: Option<&'a str>,
    pub(crate) coverage_reports: Option<&'a [PathBuf]>,
    pub(crate) mutation_reports: Option<&'a [PathBuf]>,
    pub(crate) ignore_baseline: bool,
}

pub(crate) fn check(
    folder: &Path,
    scope: CheckScope<'_>,
    plugin_host: &PluginHostConfig,
) -> Result<Report, CheckError> {
    let context = WorkspaceContext::load(folder, plugin_host)?;
    check_with_workspace(folder, scope, context.as_ref())
}

pub(crate) fn check_with_workspace(
    folder: &Path,
    scope: CheckScope<'_>,
    workspace: WorkspaceRef<'_>,
) -> Result<Report, CheckError> {
    check_with_workspace_and_cache(folder, scope, workspace, None)
}

pub(crate) fn check_with_workspace_and_cache(
    folder: &Path,
    scope: CheckScope<'_>,
    workspace: WorkspaceRef<'_>,
    lowering_cache: Option<&LoweringCache>,
) -> Result<Report, CheckError> {
    let ownership = PreparedOwnership::load(workspace.repository.root(), scope.owner)?;
    let plugins = workspace.plugins.as_named();
    let metric_plugins = workspace.plugins.metric_plugins();
    let baseline = if scope.ignore_baseline {
        None
    } else {
        Baseline::load_optional(workspace.repository.root())?
    };
    check_loaded(
        workspace.repository,
        workspace.configuration,
        &plugins,
        &metric_plugins,
        CheckRequest {
            folder,
            findings: scope.findings,
            package: scope.package,
            cli_coverage_reports: scope.coverage_reports,
            cli_mutation_reports: scope.mutation_reports,
            ownership: ownership.options(),
            baseline: baseline.as_ref(),
            retain_clone_line_anchors: false,
            lowering_cache,
        },
    )
}

#[cfg(test)]
fn check_with(
    folder: &Path,
    plugins: &[NamedLanguagePlugin<'_>],
    findings: FindingsShown,
) -> Result<Report, CheckError> {
    let repository = Repository::discover(folder)?;
    let configuration = read_configuration(repository.root())?;
    configuration.validate_metrics(&[])?;
    let plugin_names: Vec<&str> = plugins.iter().map(|plugin| plugin.name).collect();
    configuration.validate_scoped_languages(&plugin_names)?;
    scope::validate_configured_dialects(plugins, &configuration)?;
    scope::validate_disabled_hazard_rules(plugins, &configuration)?;
    frameworks::validate_configured_framework_profiles(plugins, &configuration)?;
    check_loaded(
        &repository,
        &configuration,
        plugins,
        &[],
        CheckRequest {
            folder,
            findings,
            package: None,
            cli_coverage_reports: None,
            cli_mutation_reports: None,
            ownership: OwnershipOptions::default(),
            baseline: None,
            retain_clone_line_anchors: false,
            lowering_cache: None,
        },
    )
}

struct CheckRequest<'a> {
    folder: &'a Path,
    findings: FindingsShown,
    package: Option<&'a str>,
    cli_coverage_reports: Option<&'a [PathBuf]>,
    cli_mutation_reports: Option<&'a [PathBuf]>,
    ownership: OwnershipOptions<'a>,
    baseline: Option<&'a Baseline>,
    retain_clone_line_anchors: bool,
    lowering_cache: Option<&'a LoweringCache>,
}

pub(crate) struct MeasuredSnapshot {
    pub(crate) languages: Vec<MeasuredLanguage>,
    pub(crate) entry_points_by_language: BTreeMap<String, Vec<RepoPath>>,
    pub(crate) explicit_entry_points_by_language: BTreeMap<String, Vec<RepoPath>>,
    pub(crate) framework_profiles_by_language:
        BTreeMap<String, frameworks::ResolvedLanguageProfiles>,
    pub(crate) file_line_counts: BTreeMap<RepoPath, usize>,
    pub(crate) structural: policies::StructuralFindings,
    pub(crate) policy_source_texts: BTreeMap<RepoPath, String>,
    pub(crate) file_diagnostics: Vec<FileDiagnosticEntry>,
    pub(crate) scope_summaries: Vec<ScopeSummaryEntry>,
    pub(crate) manifest_warnings: Vec<String>,
}

fn matches_package_and_subset(
    language: &MeasuredLanguage,
    path: &RepoPath,
    selected: Option<&SelectedPackage>,
    subset: Option<&HashSet<RepoPath>>,
) -> bool {
    subset.is_none_or(|paths| paths.contains(path))
        && selected.is_none_or(|pkg| pkg.matches(language.model.package_of_file(path)))
}

pub(crate) fn compute_orphan_files(
    snapshot: &MeasuredSnapshot,
    selected: Option<&SelectedPackage>,
) -> (Option<OrphanFiles>, BTreeMap<String, OrphanFiles>) {
    compute_orphan_files_inner(snapshot, selected, None)
}

pub(crate) fn compute_orphan_files_for_subset(
    snapshot: &MeasuredSnapshot,
    selected: Option<&SelectedPackage>,
    subset: &HashSet<RepoPath>,
) -> (Option<OrphanFiles>, BTreeMap<String, OrphanFiles>) {
    compute_orphan_files_inner(snapshot, selected, Some(subset))
}

fn compute_orphan_files_inner(
    snapshot: &MeasuredSnapshot,
    selected: Option<&SelectedPackage>,
    subset: Option<&HashSet<RepoPath>>,
) -> (Option<OrphanFiles>, BTreeMap<String, OrphanFiles>) {
    compute_per_language_entry_metric(
        snapshot,
        |language, path| matches_package_and_subset(language, path, selected, subset),
        |language, entry_points, explicit_entry_points, filter| {
            OrphanFiles::measure_filtered_with_explicit_entry_points(
                &language.model,
                entry_points,
                explicit_entry_points,
                filter,
            )
        },
        OrphanFiles::merge,
    )
}

pub(crate) fn compute_unused_exports(
    snapshot: &MeasuredSnapshot,
    config: &UnusedExportsConfig,
    selected: Option<&SelectedPackage>,
) -> (Option<UnusedExports>, BTreeMap<String, UnusedExports>) {
    compute_unused_exports_inner(snapshot, config, selected, None)
}

pub(crate) fn compute_unused_exports_for_subset(
    snapshot: &MeasuredSnapshot,
    config: &UnusedExportsConfig,
    selected: Option<&SelectedPackage>,
    subset: &HashSet<RepoPath>,
) -> (Option<UnusedExports>, BTreeMap<String, UnusedExports>) {
    compute_unused_exports_inner(snapshot, config, selected, Some(subset))
}

pub(crate) fn compute_export_hygiene(
    snapshot: &MeasuredSnapshot,
    unused_config: &UnusedExportsConfig,
    hygiene_config: ExportHygieneConfig,
    selected: Option<&SelectedPackage>,
    subset: Option<&HashSet<RepoPath>>,
) -> (Option<ExportHygiene>, BTreeMap<String, ExportHygiene>) {
    let policy = ConfigUnusedExportsPolicy(unused_config);
    compute_export_metric(
        snapshot,
        selected,
        subset,
        |model, entry_points, explicit_entry_points, filter| {
            ExportHygiene::measure_filtered(
                model,
                entry_points,
                explicit_entry_points,
                &policy,
                hygiene_config,
                filter,
            )
        },
        ExportHygiene::merge,
    )
}

fn compute_unused_exports_inner(
    snapshot: &MeasuredSnapshot,
    config: &UnusedExportsConfig,
    selected: Option<&SelectedPackage>,
    subset: Option<&HashSet<RepoPath>>,
) -> (Option<UnusedExports>, BTreeMap<String, UnusedExports>) {
    let policy = ConfigUnusedExportsPolicy(config);
    compute_export_metric(
        snapshot,
        selected,
        subset,
        |model, entry_points, explicit_entry_points, filter| {
            (!model.file_exports.is_empty())
                .then(|| {
                    UnusedExports::measure_filtered(
                        model,
                        entry_points,
                        explicit_entry_points,
                        &policy,
                        filter,
                    )
                })
                .flatten()
        },
        UnusedExports::merge,
    )
}

pub(crate) fn compute_unused_members(
    snapshot: &MeasuredSnapshot,
    members_config: &UnusedMembersConfig,
    exports_config: &UnusedExportsConfig,
    selected: Option<&SelectedPackage>,
) -> (Option<UnusedMembers>, BTreeMap<String, UnusedMembers>) {
    compute_unused_members_inner(snapshot, members_config, exports_config, selected, None)
}

pub(crate) fn compute_unused_members_for_subset(
    snapshot: &MeasuredSnapshot,
    members_config: &UnusedMembersConfig,
    exports_config: &UnusedExportsConfig,
    selected: Option<&SelectedPackage>,
    subset: &HashSet<RepoPath>,
) -> (Option<UnusedMembers>, BTreeMap<String, UnusedMembers>) {
    compute_unused_members_inner(
        snapshot,
        members_config,
        exports_config,
        selected,
        Some(subset),
    )
}

fn compute_unused_members_inner(
    snapshot: &MeasuredSnapshot,
    members_config: &UnusedMembersConfig,
    exports_config: &UnusedExportsConfig,
    selected: Option<&SelectedPackage>,
    subset: Option<&HashSet<RepoPath>>,
) -> (Option<UnusedMembers>, BTreeMap<String, UnusedMembers>) {
    compute_per_language_entry_metric(
        snapshot,
        |language, path| matches_package_and_subset(language, path, selected, subset),
        |language, entry_points, explicit_entry_points, filter| {
            let active_profiles = |package_root: &str| {
                let display_key = display_package_key(package_root);
                language
                    .framework_profiles_by_package
                    .get(display_key)
                    .cloned()
                    .unwrap_or_else(|| language.framework_profiles.clone())
            };
            let policy = ConfigUnusedMembersPolicy {
                members: members_config,
                exports: exports_config,
                active_profiles: &active_profiles,
            };
            (!language.model.file_exports.is_empty())
                .then(|| {
                    UnusedMembers::measure_filtered(
                        &language.model,
                        entry_points,
                        explicit_entry_points,
                        &policy,
                        filter,
                    )
                })
                .flatten()
        },
        UnusedMembers::merge,
    )
}

fn compute_export_metric<T: Clone>(
    snapshot: &MeasuredSnapshot,
    selected: Option<&SelectedPackage>,
    subset: Option<&HashSet<RepoPath>>,
    measure: impl Fn(&CodeModel, &[RepoPath], &[RepoPath], &dyn Fn(&RepoPath) -> bool) -> Option<T>,
    merge: fn(Vec<T>) -> Option<T>,
) -> (Option<T>, BTreeMap<String, T>) {
    compute_per_language_entry_metric(
        snapshot,
        |language, path| matches_package_and_subset(language, path, selected, subset),
        |language, entry_points, explicit_entry_points, filter| {
            measure(&language.model, entry_points, explicit_entry_points, filter)
        },
        merge,
    )
}

fn compute_per_language_entry_metric<T: Clone>(
    snapshot: &MeasuredSnapshot,
    include: impl Fn(&MeasuredLanguage, &RepoPath) -> bool,
    measure: impl Fn(
        &MeasuredLanguage,
        &[RepoPath],
        &[RepoPath],
        &dyn Fn(&RepoPath) -> bool,
    ) -> Option<T>,
    merge: fn(Vec<T>) -> Option<T>,
) -> (Option<T>, BTreeMap<String, T>) {
    let mut by_language = BTreeMap::new();
    for language in &snapshot.languages {
        if !language.has_imports {
            continue;
        }
        let entry_points = snapshot
            .entry_points_by_language
            .get(&language.plugin)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let explicit_entry_points = snapshot
            .explicit_entry_points_by_language
            .get(&language.plugin)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let filter = |path: &RepoPath| include(language, path);
        if let Some(measured) = measure(language, entry_points, explicit_entry_points, &filter) {
            by_language.insert(language.plugin.clone(), measured);
        }
    }
    let total = merge(by_language.values().cloned().collect());
    (total, by_language)
}

pub(crate) fn compute_dependency_hygiene(
    snapshot: &MeasuredSnapshot,
    dependencies: &DependenciesConfig,
    selected: Option<&SelectedPackage>,
) -> (DependencyHygiene, BTreeMap<String, DependencyHygiene>) {
    let ignored_binaries = dependencies.ignored_binaries();
    let mut by_language = BTreeMap::new();
    for language in &snapshot.languages {
        if !language.has_imports || !dependencies.is_enabled_for_language(&language.plugin) {
            continue;
        }
        let ignored = dependencies.ignored_for_language(&language.plugin);
        let measured = DependencyHygiene::measure_filtered_with_ignored_binaries(
            &language.model,
            &ignored,
            ignored_binaries,
            |root| {
                selected.is_none_or(|pkg| {
                    package_filter::package_root_matches_selected(
                        &language.model.workspace,
                        pkg,
                        root,
                    )
                })
            },
        );
        by_language.insert(language.plugin.clone(), measured);
    }
    let total = DependencyHygiene::merge(by_language.values().cloned());
    (total, by_language)
}

pub(crate) fn measure_whole_repo(
    context: &WorkspaceContext,
    folder: &Path,
    coverage_reports: &[PathBuf],
    mutation_reports: &[PathBuf],
) -> Result<Report, CheckError> {
    let plugins = context.plugins.as_named();
    let metric_plugins = context.plugins.metric_plugins();
    measure_check_report(
        &context.repository,
        &context.configuration,
        &plugins,
        &metric_plugins,
        CheckRequest {
            folder,
            findings: FindingsShown::All,
            package: None,
            cli_coverage_reports: (!coverage_reports.is_empty()).then_some(coverage_reports),
            cli_mutation_reports: (!mutation_reports.is_empty()).then_some(mutation_reports),
            ownership: OwnershipOptions::default(),
            baseline: None,
            retain_clone_line_anchors: true,
            lowering_cache: None,
        },
    )
}

pub(crate) fn load_and_measure_whole_repo(
    folder: &Path,
    coverage_reports: &[PathBuf],
    mutation_reports: &[PathBuf],
    plugin_host: &PluginHostConfig,
) -> Result<(WorkspaceContext, Report), CheckError> {
    let context = WorkspaceContext::load(folder, plugin_host)?;
    let report = measure_whole_repo(&context, folder, coverage_reports, mutation_reports)?;
    Ok((context, report))
}

fn check_loaded(
    repository: &Repository,
    configuration: &Configuration,
    plugins: &[NamedLanguagePlugin<'_>],
    metric_plugins: &[&dyn MetricPlugin],
    request: CheckRequest<'_>,
) -> Result<Report, CheckError> {
    let package_scoped = request.package.is_some();
    let baseline = request.baseline;
    let mut report =
        measure_check_report(repository, configuration, plugins, metric_plugins, request)?;
    ensure_report_backed_budgets_present(configuration, &report)?;
    ensure_baseline_versions_match(baseline, &report)?;
    apply_ratchet_to_check_report(
        repository.root(),
        configuration,
        package_scoped,
        &mut report,
    )?;
    Ok(report)
}

fn ensure_baseline_versions_match(
    baseline: Option<&Baseline>,
    report: &Report,
) -> Result<(), CheckError> {
    let mismatches = baseline
        .map(|baseline| baseline.version_mismatches(&report.baseline_metrics()))
        .unwrap_or_default();
    if mismatches.is_empty() {
        Ok(())
    } else {
        Err(CheckError::BaselineVersionMismatch {
            mismatches,
            supports_ignore_baseline: true,
        })
    }
}

fn apply_ratchet_to_check_report(
    repository_root: &Path,
    configuration: &Configuration,
    package_scoped: bool,
    report: &mut Report,
) -> Result<(), CheckError> {
    crate::ratchet::enforce_if_present(
        repository_root,
        &configuration.ratchet.path,
        package_scoped,
        report,
        Report::set_ratchet_note,
        Report::apply_ratchet,
    )
}

fn measure_check_report(
    repository: &Repository,
    configuration: &Configuration,
    plugins: &[NamedLanguagePlugin<'_>],
    metric_plugins: &[&dyn MetricPlugin],
    request: CheckRequest<'_>,
) -> Result<Report, CheckError> {
    let selected_coverage_paths = coverage::select_coverage_report_paths(
        request.folder,
        repository.root(),
        &configuration.coverage_reports,
        request.cli_coverage_reports,
    );
    let coverage_reports_named = !selected_coverage_paths.is_empty();
    let loaded_coverage =
        coverage::load_coverage_reports(repository.root(), &selected_coverage_paths)?;
    let selected_mutation_paths = coverage::select_coverage_report_paths(
        request.folder,
        repository.root(),
        &configuration.mutation_reports,
        request.cli_mutation_reports,
    );
    let mutation_reports_named = !selected_mutation_paths.is_empty();
    let loaded_mutations =
        mutation::load_mutation_reports(repository.root(), &selected_mutation_paths)?;
    let tree = repository.working_tree()?;
    let mut snapshot =
        measure_snapshot_with_cache(&tree, plugins, configuration, request.lowering_cache)?;
    let coverage_outcome = coverage::apply_loaded_coverage_reports(
        &loaded_coverage,
        &mut snapshot.languages,
        &snapshot.file_line_counts,
    )?;
    let mutation_outcome = mutation::apply_loaded_mutation_reports(
        &loaded_mutations,
        &mut snapshot.languages,
        &snapshot.file_line_counts,
    )?;
    let selected = package_filter::resolve_package_selection(&snapshot.languages, request.package)?;
    let selected_ref = selected.as_ref().map(|(pkg, _)| pkg);
    let (orphan_files, orphan_files_by_language) = compute_orphan_files(&snapshot, selected_ref);
    let (policies, policies_by_language) =
        compute_policies(&snapshot, &configuration.policies, selected_ref);
    let (unused_exports, unused_exports_by_language) =
        compute_unused_exports(&snapshot, &configuration.unused_exports, selected_ref);
    let (unused_members, unused_members_by_language) = compute_unused_members(
        &snapshot,
        &configuration.unused_members,
        &configuration.unused_exports,
        selected_ref,
    );
    let (export_hygiene, export_hygiene_by_language) = compute_export_hygiene(
        &snapshot,
        &configuration.unused_exports,
        configuration.export_hygiene,
        selected_ref,
        None,
    );
    let (dependency_hygiene, dependency_hygiene_by_language) =
        compute_dependency_hygiene(&snapshot, &configuration.dependencies, selected_ref);
    apply_selected_package(
        &mut snapshot,
        plugins,
        selected.as_ref(),
        configuration.config_file(),
    )?;
    Report::summarize_with_options(
        snapshot.languages,
        tree.submodules().to_vec(),
        ReportOptions {
            findings: request.findings,
            budgets: &configuration.budgets,
            metric_plugins,
            boundaries: configuration.boundaries.as_ref(),
            dependencies: Some(&configuration.dependencies),
            unresolved_imports: Some(&configuration.unresolved_imports),
            dependency_hygiene: Some(&dependency_hygiene),
            dependency_hygiene_by_language: Some(&dependency_hygiene_by_language),
            duplication: configuration.duplication.clone(),
            file_size: configuration.file_size,
            function_size: configuration.function_size,
            client_server_boundaries: Some(&configuration.client_server_boundaries),
            crap: configuration.crap,
            threshold_overrides: Some(&configuration.threshold_overrides),
            orphan_files: orphan_files.as_ref(),
            orphan_files_by_language: Some(&orphan_files_by_language),
            policies: policies.as_ref(),
            policies_by_language: (!policies_by_language.is_empty())
                .then_some(&policies_by_language),
            unused_exports: unused_exports.as_ref(),
            unused_exports_by_language: Some(&unused_exports_by_language),
            unused_members: unused_members.as_ref(),
            unused_members_by_language: Some(&unused_members_by_language),
            export_hygiene: export_hygiene.as_ref(),
            export_hygiene_by_language: Some(&export_hygiene_by_language),
            ownership: request.ownership,
            coverage_reports_named,
            unmatched_coverage_paths: &coverage_outcome.unmatched_paths,
            mutation_reports_named,
            unmatched_mutation_paths: &mutation_outcome.unmatched_paths,
            baseline: request.baseline,
            retain_clone_line_anchors: request.retain_clone_line_anchors,
            extras: ReportExtras::default()
                .with_disabled_hazard_rules(configuration.hazards.disabled_rules_set())
                .with_file_diagnostics(snapshot.file_diagnostics)
                .with_scope_summaries(snapshot.scope_summaries)
                .with_manifest_warnings(snapshot.manifest_warnings)
                .with_suppressions(configuration.suppressions),
        },
    )
    .map_err(|error| CheckError::metric_plugin(configuration.config_file(), error))
}

fn apply_selected_package(
    snapshot: &mut MeasuredSnapshot,
    plugins: &[NamedLanguagePlugin<'_>],
    selected: Option<&(SelectedPackage, Workspace)>,
    config_file: ConfigFileKind,
) -> Result<(), CheckError> {
    let Some((selected_pkg, workspace)) = selected else {
        return Ok(());
    };
    scope::filter_extras_to_package(
        &mut snapshot.file_diagnostics,
        &mut snapshot.scope_summaries,
        &snapshot.languages,
        workspace,
        selected_pkg,
    );
    filter_languages_to_package(&mut snapshot.languages, selected_pkg);
    manifests::refresh_profiles_for_package(
        &mut snapshot.languages,
        plugins,
        &snapshot.framework_profiles_by_language,
        selected_pkg,
        config_file,
    )
}

struct ReportBackedBudgetCheck {
    top_budget: fn(&codeint_config::Budgets) -> Option<f64>,
    has_top: fn(&Report) -> bool,
    language_budget: fn(&codeint_config::Budgets, &str) -> Option<f64>,
    has_language: fn(&Report, &str) -> Option<bool>,
    missing_error: fn(f64) -> CheckError,
}

const REPORT_BACKED_BUDGET_CHECKS: [ReportBackedBudgetCheck; 3] = [
    ReportBackedBudgetCheck {
        top_budget: codeint_config::Budgets::production_test_gap,
        has_top: Report::has_production_test_gap,
        language_budget: codeint_config::Budgets::language_production_test_gap,
        has_language: Report::has_language_production_test_gap,
        missing_error: |budget| CheckError::TestGapBudgetWithoutCoverage { budget },
    },
    ReportBackedBudgetCheck {
        top_budget: codeint_config::Budgets::production_crap,
        has_top: Report::has_production_crap,
        language_budget: codeint_config::Budgets::language_production_crap,
        has_language: Report::has_language_production_crap,
        missing_error: |budget| CheckError::CrapBudgetWithoutCoverage { budget },
    },
    ReportBackedBudgetCheck {
        top_budget: codeint_config::Budgets::production_mutation_gap,
        has_top: Report::has_production_mutation_gap,
        language_budget: codeint_config::Budgets::language_production_mutation_gap,
        has_language: Report::has_language_production_mutation_gap,
        missing_error: |budget| CheckError::MutationGapBudgetWithoutReport { budget },
    },
];

fn ensure_report_backed_budgets_present(
    configuration: &Configuration,
    report: &Report,
) -> Result<(), CheckError> {
    for check in &REPORT_BACKED_BUDGET_CHECKS {
        if let Some(budget) = (check.top_budget)(&configuration.budgets)
            && !(check.has_top)(report)
        {
            return Err((check.missing_error)(budget));
        }
        for language in configuration.budgets.language_names() {
            if let Some(budget) = (check.language_budget)(&configuration.budgets, language)
                && (check.has_language)(report, language) == Some(false)
            {
                return Err((check.missing_error)(budget));
            }
        }
    }
    Ok(())
}

pub(crate) fn measure_with(
    tree: &Snapshot,
    plugins: &[NamedLanguagePlugin<'_>],
    configuration: &Configuration,
) -> Result<Vec<MeasuredLanguage>, CheckError> {
    Ok(measure_snapshot(tree, plugins, configuration)?.languages)
}

pub(crate) fn measure_snapshot(
    tree: &Snapshot,
    plugins: &[NamedLanguagePlugin<'_>],
    configuration: &Configuration,
) -> Result<MeasuredSnapshot, CheckError> {
    measure_snapshot_with_cache(tree, plugins, configuration, None)
}

pub(crate) fn measure_snapshot_with_cache(
    tree: &Snapshot,
    plugins: &[NamedLanguagePlugin<'_>],
    configuration: &Configuration,
    lowering_cache: Option<&LoweringCache>,
) -> Result<MeasuredSnapshot, CheckError> {
    let external_versions = external_language_plugin_versions(configuration);
    let versioned: Vec<VersionedLanguagePlugin<'_>> = plugins
        .iter()
        .copied()
        .map(|named| VersionedLanguagePlugin {
            version: external_versions
                .get(named.name)
                .map(String::as_str)
                .unwrap_or(env!("CARGO_PKG_VERSION")),
            named,
        })
        .collect();
    measure_snapshot_with_versions(tree, &versioned, configuration, lowering_cache)
}

fn measure_snapshot_with_versions(
    tree: &Snapshot,
    plugins: &[VersionedLanguagePlugin<'_>],
    configuration: &Configuration,
    lowering_cache: Option<&LoweringCache>,
) -> Result<MeasuredSnapshot, CheckError> {
    let names: Vec<&str> = plugins.iter().map(|plugin| plugin.named.name).collect();
    let coverage = configuration.languages.coverage_of(&names)?;
    measure(tree, plugins, &coverage, configuration, lowering_cache)
}

pub(crate) fn external_language_plugin_versions(
    configuration: &Configuration,
) -> HashMap<&str, String> {
    configuration
        .plugins
        .iter()
        .filter(|declared| declared.kind == PluginKind::Language)
        .map(|declared| (declared.name.as_str(), declared.sha256.to_hex()))
        .collect()
}

fn measure(
    tree: &Snapshot,
    plugins: &[VersionedLanguagePlugin<'_>],
    coverage: &[LanguageCoverage<'_>],
    configuration: &Configuration,
    lowering_cache: Option<&LoweringCache>,
) -> Result<MeasuredSnapshot, CheckError> {
    let named_plugins: Vec<NamedLanguagePlugin<'_>> =
        plugins.iter().map(|plugin| plugin.named).collect();
    let config_file = configuration.config_file();
    let covered_files =
        lowering::assign_files_to_plugins(tree, &named_plugins, coverage, config_file)?;
    let covered_files =
        lowering::append_embedded_style_files(tree, &named_plugins, coverage, covered_files);
    let file_dialects = scope::resolve_file_dialects(
        &named_plugins,
        &covered_files,
        &configuration.dialects,
        config_file,
    )?;
    let discovery = manifests::find_plugin_workspaces(
        &named_plugins,
        read_manifests(tree, &named_plugins, config_file)?,
    )?;
    let workspace = discovery.workspace();
    let manifest_warnings = discovery.warnings();
    let manifest_facts_by_plugin = discovery.plugins;
    let manifests_by_plugin: Vec<Vec<Manifest>> = manifest_facts_by_plugin
        .iter()
        .map(|facts| facts.valid_manifests.clone())
        .collect();
    let outcomes = lowering::lower_covered_files(
        tree,
        plugins,
        &covered_files,
        &file_dialects,
        config_file,
        lowering_cache,
    )?;
    let mut collected = lowering::collect_plugin_models(plugins.len(), workspace.clone(), outcomes);
    let profiles_by_plugin = frameworks::resolve_all_language_profiles(
        tree,
        &named_plugins,
        &collected.models,
        &manifests_by_plugin,
        &workspace,
        configuration,
    )?;
    frameworks::apply_all_source_set_priorities(
        &named_plugins,
        &mut collected.models,
        &profiles_by_plugin,
        &manifests_by_plugin,
        &configuration.source_set_overrides,
    );
    let scope_summaries = scope::apply_scope_analysis(
        &named_plugins,
        &mut collected.models,
        &collected.file_dialects,
        &collected.file_line_counts,
        config_file,
    )?;
    let mut snapshot = resolve_measured_snapshot(SnapshotInputs {
        tree,
        plugins: &named_plugins,
        models: collected.models,
        type_only_imports_by_plugin: collected.type_only_imports,
        manifest_facts_by_plugin,
        profiles_by_plugin,
        structural_rules: &configuration.policies.structural,
        configured_entry_points: &configuration.entry_points,
        config_file,
    })?;
    snapshot.file_line_counts = collected.file_line_counts;
    snapshot.policy_source_texts =
        policies::read_policy_source_texts(tree, &snapshot.languages, &configuration.policies)?;
    snapshot.file_diagnostics = collected.file_diagnostics;
    append_symlink_diagnostics(&mut snapshot.file_diagnostics, tree.symlink_diagnostics());
    snapshot.scope_summaries = scope_summaries;
    snapshot.manifest_warnings = manifest_warnings;
    Ok(snapshot)
}

struct SnapshotInputs<'a> {
    tree: &'a Snapshot,
    plugins: &'a [NamedLanguagePlugin<'a>],
    models: Vec<CodeModel>,
    type_only_imports_by_plugin: Vec<Vec<(RepoPath, codeint_model::language::ImportEdge)>>,
    manifest_facts_by_plugin: Vec<manifests::PluginManifestFacts>,
    profiles_by_plugin: Vec<frameworks::ResolvedLanguageProfiles>,
    structural_rules: &'a [codeint_model::StructuralRule],
    configured_entry_points: &'a EntryPoints,
    config_file: ConfigFileKind,
}

fn resolve_measured_snapshot(inputs: SnapshotInputs<'_>) -> Result<MeasuredSnapshot, CheckError> {
    let SnapshotInputs {
        tree,
        plugins,
        mut models,
        type_only_imports_by_plugin,
        manifest_facts_by_plugin,
        profiles_by_plugin,
        structural_rules,
        configured_entry_points,
        config_file,
    } = inputs;
    let mut structural = BTreeMap::new();
    forward_non_import_script_binaries(plugins, &mut models);
    let resolution_paths = import_resolution_paths(tree);
    let mut languages = Vec::with_capacity(plugins.len());
    let mut entry_points_by_language = BTreeMap::new();
    let mut explicit_entry_points_by_language = BTreeMap::new();
    let mut framework_profiles_by_language = BTreeMap::new();
    for ((((named, model), type_only_imports), manifest_facts), profiles) in plugins
        .iter()
        .zip(models)
        .zip(type_only_imports_by_plugin)
        .zip(manifest_facts_by_plugin)
        .zip(profiles_by_plugin)
    {
        let manifest_entries = if named.plugin.has_imports() {
            named
                .plugin
                .entry_points(&resolution_paths, manifest_facts.valid_manifests.clone())
                .map_err(|error| CheckError::language_plugin(config_file, error))?
                .into_iter()
                .map(|path| tree.symlinks().get(&path).cloned().unwrap_or(path))
                .collect()
        } else {
            Vec::new()
        };
        let (discovered_entries, explicit_entries) = if named.plugin.has_imports() {
            (
                combine_discovered_entry_points(
                    manifest_entries,
                    profiles.entry_points(),
                    &model.files,
                ),
                collect_configured_entry_points(&model.files, configured_entry_points),
            )
        } else {
            (Vec::new(), Vec::new())
        };
        let measured = manifests::finalize_language_model(manifests::FinalizeLanguageInputs {
            named,
            model,
            type_only_imports,
            manifest_facts,
            profiles: &profiles,
            repository_paths: &resolution_paths,
            structural_rules,
            structural: &mut structural,
            symlinks: tree.symlinks(),
            config_file,
        })?;
        entry_points_by_language.insert(named.name.to_owned(), discovered_entries);
        explicit_entry_points_by_language.insert(named.name.to_owned(), explicit_entries);
        framework_profiles_by_language.insert(named.name.to_owned(), profiles);
        languages.push(measured);
    }
    bridge_cross_language_stylesheet_entry_points(
        &languages,
        &mut entry_points_by_language,
        &explicit_entry_points_by_language,
    );
    Ok(MeasuredSnapshot {
        languages,
        entry_points_by_language,
        explicit_entry_points_by_language,
        framework_profiles_by_language,
        file_line_counts: BTreeMap::new(),
        structural,
        policy_source_texts: BTreeMap::new(),
        file_diagnostics: Vec::new(),
        scope_summaries: Vec::new(),
        manifest_warnings: Vec::new(),
    })
}

fn bridge_cross_language_stylesheet_entry_points(
    languages: &[MeasuredLanguage],
    entry_points_by_language: &mut BTreeMap<String, Vec<RepoPath>>,
    explicit_entry_points_by_language: &BTreeMap<String, Vec<RepoPath>>,
) {
    let Some(css_language) = languages
        .iter()
        .find(|language| language.plugin == CSS_PLUGIN_NAME && !language.model.files.is_empty())
    else {
        return;
    };
    let css_files: HashSet<&RepoPath> = css_language
        .model
        .files
        .iter()
        .map(|file| &file.path)
        .collect();
    let mut bridged = BTreeSet::new();
    for language in languages {
        if language.plugin == CSS_PLUGIN_NAME || !language.has_imports {
            continue;
        }
        collect_reachable_stylesheet_imports(
            language,
            entry_points_by_language
                .get(&language.plugin)
                .map_or(&[], Vec::as_slice),
            explicit_entry_points_by_language
                .get(&language.plugin)
                .map_or(&[], Vec::as_slice),
            &css_files,
            &mut bridged,
        );
    }
    if bridged.is_empty() {
        return;
    }
    let css_entries = entry_points_by_language
        .entry(CSS_PLUGIN_NAME.to_owned())
        .or_default();
    css_entries.extend(bridged);
    css_entries.sort();
    css_entries.dedup();
}

fn collect_reachable_stylesheet_imports(
    language: &MeasuredLanguage,
    entry_points: &[RepoPath],
    explicit_entry_points: &[RepoPath],
    css_files: &HashSet<&RepoPath>,
    bridged: &mut BTreeSet<RepoPath>,
) {
    let Some(orphan_report) = OrphanFiles::measure_with_explicit_entry_points(
        &language.model,
        entry_points,
        explicit_entry_points,
    ) else {
        return;
    };
    let orphan_paths: HashSet<&RepoPath> = orphan_report
        .findings()
        .iter()
        .map(|finding| &finding.path)
        .collect();
    let reachable_production: HashSet<&RepoPath> = language
        .model
        .files
        .iter()
        .filter(|file| {
            file.model.source_set == SourceSet::Production && !orphan_paths.contains(&file.path)
        })
        .map(|file| &file.path)
        .collect();
    for import in language
        .model
        .runtime_imports
        .iter()
        .chain(language.model.type_only_imports.iter())
    {
        if !reachable_production.contains(&import.importer) {
            continue;
        }
        let ImportResolution::Resolved(targets) = &import.resolution else {
            continue;
        };
        for target in targets {
            if css_files.contains(target) {
                bridged.insert(target.clone());
            }
        }
    }
}

fn import_resolution_paths(tree: &Snapshot) -> Cow<'_, [RepoPath]> {
    if tree.symlinks().is_empty() {
        return Cow::Borrowed(tree.files());
    }
    let mut paths = Vec::with_capacity(tree.files().len() + tree.symlinks().len());
    paths.extend(tree.files().iter().cloned());
    paths.extend(tree.symlinks().keys().cloned());
    paths.sort();
    paths.dedup();
    Cow::Owned(paths)
}

fn append_symlink_diagnostics(
    file_diagnostics: &mut Vec<FileDiagnosticEntry>,
    symlink_diagnostics: &[SymlinkDiagnostic],
) {
    if symlink_diagnostics.is_empty() {
        return;
    }
    for entry in symlink_diagnostics {
        let (kind, message) = match entry.kind {
            SymlinkIssueKind::OutsideRepository => (
                "symlink-escaped",
                "symbolic link escapes the repository and was not followed",
            ),
            SymlinkIssueKind::Broken => (
                "symlink-broken",
                "symbolic link target does not exist and was not followed",
            ),
            SymlinkIssueKind::Loop => (
                "symlink-loop",
                "symbolic link forms a cycle and was not followed",
            ),
        };
        file_diagnostics.push(FileDiagnosticEntry {
            path: entry.path.to_string(),
            line: 1,
            kind: kind.to_owned(),
            message: message.to_owned(),
        });
    }
    lowering::sort_and_dedup_file_diagnostics(file_diagnostics);
}

fn combine_discovered_entry_points(
    manifest_entries: Vec<RepoPath>,
    framework_entries: Vec<RepoPath>,
    files: &[SourceFile],
) -> Vec<RepoPath> {
    let mut entries: BTreeSet<RepoPath> = manifest_entries
        .into_iter()
        .chain(framework_entries)
        .collect();
    for file in files {
        if file.model.program_start && file.model.source_set == SourceSet::Production {
            entries.insert(file.path.clone());
        }
    }
    entries.into_iter().collect()
}

fn collect_configured_entry_points(
    files: &[SourceFile],
    configured: &EntryPoints,
) -> Vec<RepoPath> {
    if configured.is_empty() {
        return Vec::new();
    }
    let mut entries = BTreeSet::new();
    for file in files {
        if configured.matches(&file.path) {
            entries.insert(file.path.clone());
        }
    }
    entries.into_iter().collect()
}

fn forward_non_import_script_binaries(
    plugins: &[NamedLanguagePlugin<'_>],
    models: &mut [CodeModel],
) {
    let Some(ts_index) = plugins
        .iter()
        .position(|named| named.name == TYPESCRIPT_JAVASCRIPT_PLUGIN_NAME)
    else {
        return;
    };
    let mut forwarded = Vec::new();
    for (index, named) in plugins.iter().enumerate() {
        if !named.plugin.has_imports() {
            forwarded.extend(std::mem::take(&mut models[index].script_binaries));
        }
    }
    models[ts_index].script_binaries.extend(forwarded);
}
