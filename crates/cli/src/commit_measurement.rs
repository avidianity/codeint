use std::collections::{BTreeMap, BTreeSet, HashSet};

use codeint_config::{Configuration, ThresholdOverrides};
use codeint_git::{CommitId, Repository, ResultCache, Snapshot};
use codeint_metrics::{
    Crap, DependencyHygiene, Duplication, ImportCycles, MutationGap, TestGap, ThresholdPolicy,
    apply_coverage_reports, apply_mutation_reports,
};
use codeint_model::{
    CodeModel, InlineSuppression, Metric, RepoPath, SourceSet, SourceSetModel, SuppressionKind,
};
use codeint_plugin_host::{PLUGIN_INTERFACE_VERSION, built_in_language_names};
use codeint_report::{
    CommitMeasurement, CommitMeasurementOptions, measure_duplication_by_source_set,
    measure_import_cycles_by_source_set,
};
use serde::Serialize;

use crate::check::coverage::NewFileCoverageSource;
use crate::check::{
    CheckError, LoadedPlugins, LoweringCache, MeasuredSnapshot, SelectedPackage,
    compute_dependency_hygiene, compute_export_hygiene, compute_orphan_files,
    compute_orphan_files_for_subset, compute_policies, compute_policies_for_subset,
    compute_unused_exports, compute_unused_exports_for_subset, compute_unused_members,
    compute_unused_members_for_subset, external_language_plugin_versions,
    filter_languages_to_package, measure_snapshot_with_cache, select_workspace_package,
    workspace_of_languages,
};
use crate::describe;

const CODEINT_VERSION: &str = env!("CARGO_PKG_VERSION");
const MEASUREMENT_CACHE_VERSION: u32 = 15;

#[derive(Serialize)]
struct MeasurementSettings<'configuration> {
    codeint_version: &'static str,
    cache_version: u32,
    plugin_interface_version: String,
    metric_versions: BTreeMap<String, u32>,
    language_plugins: Vec<PluginIdentity>,
    configuration: &'configuration Configuration,
    #[serde(skip_serializing_if = "Option::is_none")]
    package: Option<&'configuration str>,
}

#[derive(Serialize)]
struct PluginIdentity {
    name: String,
    version: String,
}

pub(crate) enum SnapshotRef<'a> {
    Borrowed(&'a Snapshot),
    Owned(Snapshot),
}

impl<'a> SnapshotRef<'a> {
    pub(crate) fn get_or_open<E>(
        snapshot: Option<&'a Snapshot>,
        open: impl FnOnce() -> Result<Snapshot, E>,
    ) -> Result<Self, E> {
        match snapshot {
            Some(opened) => Ok(Self::Borrowed(opened)),
            None => Ok(Self::Owned(open()?)),
        }
    }

    pub(crate) fn as_snapshot(&self) -> &Snapshot {
        match self {
            Self::Borrowed(snapshot) => snapshot,
            Self::Owned(snapshot) => snapshot,
        }
    }
}

pub(crate) struct CommitMeasurer<'run> {
    repository: &'run Repository,
    configuration: &'run Configuration,
    plugins: &'run LoadedPlugins,
    settings: MeasurementSettings<'run>,
    result_cache: Option<&'run ResultCache>,
    lowering_cache: Option<&'run LoweringCache>,
}

impl<'run> CommitMeasurer<'run> {
    pub(crate) fn new(
        repository: &'run Repository,
        configuration: &'run Configuration,
        plugins: &'run LoadedPlugins,
        result_cache: Option<&'run ResultCache>,
        lowering_cache: Option<&'run LoweringCache>,
    ) -> CommitMeasurer<'run> {
        let mut language_plugins: Vec<PluginIdentity> = built_in_language_names()
            .into_iter()
            .map(|name| PluginIdentity {
                name: name.to_owned(),
                version: CODEINT_VERSION.to_owned(),
            })
            .collect();
        let mut external_language_plugins: Vec<(&str, String)> =
            external_language_plugin_versions(configuration)
                .into_iter()
                .collect();
        external_language_plugins.sort_by(|left, right| left.0.cmp(right.0));
        for (name, version) in external_language_plugins {
            language_plugins.push(PluginIdentity {
                name: name.to_owned(),
                version,
            });
        }
        let metric_plugins = plugins.metric_plugins();
        let metric_versions = Metric::versions_with_plugins(&metric_plugins);
        CommitMeasurer {
            repository,
            configuration,
            plugins,
            settings: MeasurementSettings {
                codeint_version: CODEINT_VERSION,
                cache_version: MEASUREMENT_CACHE_VERSION,
                plugin_interface_version: PLUGIN_INTERFACE_VERSION.to_owned(),
                metric_versions,
                language_plugins,
                configuration,
                package: None,
            },
            result_cache,
            lowering_cache,
        }
    }

    pub(crate) fn with_package(mut self, package: Option<&'run str>) -> CommitMeasurer<'run> {
        self.settings.package = package;
        self
    }

    pub(crate) fn measure(&self, commit: CommitId) -> Result<CommitMeasurement, CheckError> {
        self.measure_with(commit, None, None)
    }

    pub(crate) fn measure_with(
        &self,
        commit: CommitId,
        selected: Option<&SelectedPackage>,
        snapshot: Option<&Snapshot>,
    ) -> Result<CommitMeasurement, CheckError> {
        self.measure_with_observer(commit, selected, snapshot, |_| ())
            .map(|(measurement, _)| measurement)
    }

    pub(crate) fn measure_with_observer<T>(
        &self,
        commit: CommitId,
        selected: Option<&SelectedPackage>,
        snapshot: Option<&Snapshot>,
        observe: impl FnOnce(&MeasuredSnapshot) -> T,
    ) -> Result<(CommitMeasurement, Option<T>), CheckError> {
        if let Some(cached) = self
            .result_cache
            .and_then(|cache| cache.read(commit, &self.settings))
        {
            return Ok((cached, None));
        }
        let tree = SnapshotRef::get_or_open(snapshot, || self.repository.commit(commit))?;
        let named = self.plugins.as_named();
        let measured = measure_snapshot_with_cache(
            tree.as_snapshot(),
            &named,
            self.configuration,
            self.lowering_cache,
        )?;
        let observed = observe(&measured);
        let measurement =
            measure_snapshot_to_commit(measured, self.plugins, self.configuration, selected)?;
        if let Some(cache) = self.result_cache
            && let Err(error) = cache.write(commit, &self.settings, &measurement)
        {
            eprintln!(
                "codeint: {}; the next run measures commit {commit} again",
                describe(&error)
            );
        }
        Ok((measurement, Some(observed)))
    }
}

pub(crate) fn measure_all_languages_for_package(
    tree: &Snapshot,
    plugins: &LoadedPlugins,
    configuration: &Configuration,
    package: Option<&str>,
    lowering_cache: Option<&LoweringCache>,
) -> Result<(Option<SelectedPackage>, CommitMeasurement), CheckError> {
    let (selected, measurement, ()) = measure_all_languages_for_package_with(
        tree,
        plugins,
        configuration,
        package,
        lowering_cache,
        |_| (),
    )?;
    Ok((selected, measurement))
}

pub(crate) fn measure_all_languages_for_package_with<T>(
    tree: &Snapshot,
    plugins: &LoadedPlugins,
    configuration: &Configuration,
    package: Option<&str>,
    lowering_cache: Option<&LoweringCache>,
    observe: impl FnOnce(&MeasuredSnapshot) -> T,
) -> Result<(Option<SelectedPackage>, CommitMeasurement, T), CheckError> {
    let named = plugins.as_named();
    let snapshot = measure_snapshot_with_cache(tree, &named, configuration, lowering_cache)?;
    let observed = observe(&snapshot);
    let selected = resolve_package(&snapshot, package)?;
    let measurement =
        measure_snapshot_to_commit(snapshot, plugins, configuration, selected.as_ref())?;
    Ok((selected, measurement, observed))
}

pub(crate) struct NewFilesMeasurementRequest<'a> {
    pub(crate) tree: &'a Snapshot,
    pub(crate) new_files: &'a HashSet<RepoPath>,
    pub(crate) plugins: &'a LoadedPlugins,
    pub(crate) configuration: &'a Configuration,
    pub(crate) package: Option<&'a str>,
    pub(crate) lowering_cache: Option<&'a LoweringCache>,
    pub(crate) coverage_source: NewFileCoverageSource<'a>,
}

pub(crate) fn measure_all_languages_with_new_files_with<T>(
    request: NewFilesMeasurementRequest<'_>,
    observe: impl FnOnce(&MeasuredSnapshot) -> T,
) -> Result<
    (
        Option<SelectedPackage>,
        CommitMeasurement,
        Option<CommitMeasurement>,
        T,
    ),
    CheckError,
> {
    let named = request.plugins.as_named();
    let snapshot = measure_snapshot_with_cache(
        request.tree,
        &named,
        request.configuration,
        request.lowering_cache,
    )?;
    let observed = observe(&snapshot);
    let selected = resolve_package(&snapshot, request.package)?;
    let (new_files_measurement, full_duplication, full_import_cycles) = measure_new_files_subset(
        &snapshot,
        request.new_files,
        request.plugins,
        request.configuration,
        selected.as_ref(),
        request.coverage_source,
    )?;
    let reuse_full = selected.is_none();
    let measurement = measure_snapshot_to_commit_with_precomputed(
        snapshot,
        request.plugins,
        request.configuration,
        selected.as_ref(),
        reuse_full.then_some(full_duplication.as_ref()).flatten(),
        reuse_full.then_some(full_import_cycles.as_ref()).flatten(),
    )?;
    Ok((selected, measurement, new_files_measurement, observed))
}

fn resolve_package(
    snapshot: &MeasuredSnapshot,
    package: Option<&str>,
) -> Result<Option<SelectedPackage>, CheckError> {
    let Some(requested) = package else {
        return Ok(None);
    };
    let workspace = workspace_of_languages(&snapshot.languages);
    Ok(Some(select_workspace_package(&workspace, requested)?))
}

type NewFilesSubsetOutcome = (
    Option<CommitMeasurement>,
    Option<BTreeMap<SourceSet, Duplication>>,
    Option<BTreeMap<SourceSet, ImportCycles>>,
);

fn measure_new_files_subset(
    snapshot: &MeasuredSnapshot,
    new_files: &HashSet<RepoPath>,
    plugins: &LoadedPlugins,
    configuration: &Configuration,
    selected: Option<&SelectedPackage>,
    coverage_source: NewFileCoverageSource<'_>,
) -> Result<NewFilesSubsetOutcome, CheckError> {
    let models: Vec<CodeModel> = snapshot
        .languages
        .iter()
        .map(|language| filter_model_to_new_files(&language.model, new_files, selected))
        .filter(|model| !model.files.is_empty())
        .collect();
    if models.is_empty() {
        return Ok((None, None, None));
    }
    let (orphan_files, orphan_files_by_language) =
        compute_orphan_files_for_subset(snapshot, selected, new_files);
    let (policies, policies_by_language) =
        compute_policies_for_subset(snapshot, &configuration.policies, selected, new_files);
    let (unused_exports, unused_exports_by_language) = compute_unused_exports_for_subset(
        snapshot,
        &configuration.unused_exports,
        selected,
        new_files,
    );
    let (unused_members, unused_members_by_language) = compute_unused_members_for_subset(
        snapshot,
        &configuration.unused_members,
        &configuration.unused_exports,
        selected,
        new_files,
    );
    let (export_hygiene, export_hygiene_by_language) = compute_export_hygiene(
        snapshot,
        &configuration.unused_exports,
        configuration.export_hygiene,
        selected,
        Some(new_files),
    );
    let full_models: Vec<CodeModel> = snapshot
        .languages
        .iter()
        .map(|language| language.model.clone())
        .collect();
    let (full_duplication, full_import_cycles) = rayon::join(
        || measure_duplication_by_source_set(&full_models, &configuration.duplication),
        || measure_import_cycles_by_source_set(&full_models),
    );
    let new_file_duplication =
        attribute_duplication_to_subset(&full_duplication, &models, &configuration.duplication);
    let new_file_import_cycles = attribute_import_cycles_to_subset(&full_import_cycles, &models);
    let coverage_metrics = measure_optional_new_file_coverage(
        snapshot,
        &models,
        new_files,
        selected,
        coverage_source,
        configuration,
    )?;
    let mutation_gap = measure_optional_new_file_mutation_gap(
        snapshot,
        &models,
        new_files,
        selected,
        coverage_source,
        configuration,
    )?;
    let metric_plugins = plugins.metric_plugins();
    let disabled_hazard_rules = configuration.hazards.disabled_rules_set();
    let empty_hygiene = DependencyHygiene::default();
    let framework_profiles_by_package = collect_framework_profiles_by_package(&snapshot.languages);
    let scoped_languages: BTreeSet<String> = configuration
        .new_file_budgets
        .language_names()
        .map(str::to_owned)
        .collect();
    let mut options = commit_measurement_options(
        &metric_plugins,
        configuration,
        PrecomputedCommitMetrics {
            orphan_files: orphan_files.as_ref(),
            policies: policies.as_ref(),
            unused_exports: unused_exports.as_ref(),
            unused_members: unused_members.as_ref(),
            export_hygiene: export_hygiene.as_ref(),
            dependency_hygiene: &empty_hygiene,
        },
        &disabled_hazard_rules,
        &framework_profiles_by_package,
    );
    options.orphan_files_by_language = Some(&orphan_files_by_language);
    options.policies_by_language = Some(&policies_by_language);
    options.unused_exports_by_language = Some(&unused_exports_by_language);
    options.unused_members_by_language = Some(&unused_members_by_language);
    options.export_hygiene_by_language = Some(&export_hygiene_by_language);
    options.measure_languages = (!scoped_languages.is_empty()).then_some(&scoped_languages);
    options.precomputed_duplication = Some(&new_file_duplication);
    options.precomputed_import_cycles = Some(&new_file_import_cycles);
    let measurement = CommitMeasurement::of_languages(models, options)
        .map_err(|error| CheckError::metric_plugin(configuration.config_file(), error))?;
    let measurement = attach_new_file_coverage(measurement, coverage_metrics);
    let measurement = attach_new_file_mutation_gap(measurement, mutation_gap);
    Ok((
        Some(measurement),
        Some(full_duplication),
        Some(full_import_cycles),
    ))
}

fn measure_optional_new_file_mutation_gap(
    snapshot: &MeasuredSnapshot,
    models: &[CodeModel],
    new_files: &HashSet<RepoPath>,
    selected: Option<&SelectedPackage>,
    source: NewFileCoverageSource<'_>,
    configuration: &Configuration,
) -> Result<Option<NewFileMutationGapOutcome>, CheckError> {
    if !configuration
        .new_file_budgets
        .has_any_production_mutation_gap()
    {
        return Ok(None);
    }
    let has_new_prod_functions = models.iter().flat_map(|model| &model.files).any(|file| {
        file.model.source_set == SourceSet::Production && !file.model.functions.is_empty()
    });
    if !has_new_prod_functions {
        return Ok(None);
    }
    let mut cloned = clone_models_for_report_apply(snapshot);
    let reports = crate::check::mutation::load_new_file_mutation_reports(
        source,
        &configuration.mutation_reports,
    )?;
    let unmatched_paths =
        apply_mutation_reports(&reports, &mut cloned, &snapshot.file_line_counts)?.unmatched_paths;
    retain_new_production_files(&mut cloned, &snapshot.languages, new_files, selected);
    let by_language =
        measure_language_new_file_mutation_gap(&cloned, &snapshot.languages, configuration)?;
    let total = measure_total_new_file_mutation_gap(cloned, configuration)?;
    Ok(Some(NewFileMutationGapOutcome {
        total,
        by_language,
        unmatched_paths,
    }))
}

fn attach_new_file_mutation_gap(
    mut measurement: CommitMeasurement,
    mutation_gap: Option<NewFileMutationGapOutcome>,
) -> CommitMeasurement {
    let Some(gap) = mutation_gap else {
        return measurement;
    };
    if let Some(total) = gap.total {
        measurement = measurement.with_new_file_mutation_gap(total, gap.unmatched_paths);
    }
    measurement.with_new_file_mutation_gap_by_language(gap.by_language)
}

fn attribute_duplication_to_subset(
    full: &BTreeMap<SourceSet, Duplication>,
    subset_models: &[CodeModel],
    duplication_config: &codeint_config::DuplicationConfig,
) -> BTreeMap<SourceSet, Duplication> {
    let subset_paths: HashSet<&RepoPath> = subset_models
        .iter()
        .flat_map(|model| model.files.iter().map(|file| &file.path))
        .collect();
    let mut by_source_set = BTreeMap::new();
    for source_set in SourceSet::ALL {
        let source_lines: u64 = subset_models
            .iter()
            .flat_map(|model| &model.files)
            .filter(|file| {
                file.model.source_set == source_set && !duplication_config.is_ignored(&file.path)
            })
            .map(|file| u64::from(file.model.source_lines))
            .sum();
        if let Some(duplication) = full.get(&source_set) {
            by_source_set.insert(
                source_set,
                duplication.for_subset(source_lines, |path| subset_paths.contains(path)),
            );
        }
    }
    by_source_set
}

fn attribute_import_cycles_to_subset(
    full: &BTreeMap<SourceSet, ImportCycles>,
    subset_models: &[CodeModel],
) -> BTreeMap<SourceSet, ImportCycles> {
    let import_models: Vec<&CodeModel> = subset_models
        .iter()
        .filter(|model| {
            model.languages.is_empty() || model.languages.iter().any(|facts| facts.has_imports)
        })
        .collect();
    let subset_paths: HashSet<&RepoPath> = import_models
        .iter()
        .flat_map(|model| model.files.iter().map(|file| &file.path))
        .collect();
    let mut by_source_set = BTreeMap::new();
    for source_set in SourceSet::ALL {
        let modules = import_models
            .iter()
            .flat_map(|model| &model.files)
            .filter(|file| file.model.source_set == source_set)
            .count();
        if let Some(cycles) = full.get(&source_set) {
            by_source_set.insert(
                source_set,
                cycles.for_subset(modules, |path| subset_paths.contains(path)),
            );
        }
    }
    by_source_set
}

fn clone_models_for_report_apply(snapshot: &MeasuredSnapshot) -> Vec<CodeModel> {
    snapshot
        .languages
        .iter()
        .map(|language| CodeModel {
            files: language.model.files.clone(),
            languages: language.model.languages.clone(),
            suppressions: language.model.suppressions.clone(),
            ..CodeModel::default()
        })
        .collect()
}

struct NewFileCoverageRatios {
    test_gap: Option<f64>,
    crap: Option<f64>,
    test_gap_by_language: BTreeMap<String, f64>,
    crap_by_language: BTreeMap<String, f64>,
    unmatched_paths: Vec<String>,
}

fn attach_new_file_coverage(
    mut measurement: CommitMeasurement,
    ratios: Option<NewFileCoverageRatios>,
) -> CommitMeasurement {
    let Some(ratios) = ratios else {
        return measurement;
    };
    if let Some(ratio) = ratios.test_gap {
        measurement = measurement.with_new_file_test_gap(ratio, ratios.unmatched_paths.clone());
    }
    if let Some(ratio) = ratios.crap {
        measurement = measurement.with_new_file_crap(ratio, ratios.unmatched_paths);
    }
    measurement
        .with_new_file_test_gap_by_language(ratios.test_gap_by_language)
        .with_new_file_crap_by_language(ratios.crap_by_language)
}

struct CrapThresholdPolicy<'a>(&'a ThresholdOverrides);

impl ThresholdPolicy for CrapThresholdPolicy<'_> {
    fn max_crap(&self, path: &RepoPath, function_name: Option<&str>) -> Option<f64> {
        self.0.max_crap(path, function_name)
    }
}

fn measure_optional_new_file_coverage(
    snapshot: &MeasuredSnapshot,
    models: &[CodeModel],
    new_files: &HashSet<RepoPath>,
    selected: Option<&SelectedPackage>,
    coverage_source: NewFileCoverageSource<'_>,
    configuration: &Configuration,
) -> Result<Option<NewFileCoverageRatios>, CheckError> {
    let need_any = configuration.new_file_budgets.has_any_production_test_gap()
        || configuration.new_file_budgets.has_any_production_crap();
    let has_prod_functions = models.iter().flat_map(|model| &model.files).any(|file| {
        file.model.source_set == SourceSet::Production && !file.model.functions.is_empty()
    });
    if !need_any || !has_prod_functions {
        return Ok(None);
    }
    measure_new_file_coverage_metrics(
        snapshot,
        new_files,
        selected,
        coverage_source,
        configuration,
    )
    .map(Some)
}

fn measure_new_file_coverage_metrics(
    snapshot: &MeasuredSnapshot,
    new_files: &HashSet<RepoPath>,
    selected: Option<&SelectedPackage>,
    coverage_source: NewFileCoverageSource<'_>,
    configuration: &Configuration,
) -> Result<NewFileCoverageRatios, CheckError> {
    let coverage = coverage_source.load(&configuration.coverage_reports)?;
    let mut models = clone_models_for_report_apply(snapshot);
    let outcome = apply_coverage_reports(&coverage, &mut models, &snapshot.file_line_counts)?;
    retain_new_production_files(&mut models, &snapshot.languages, new_files, selected);
    let require_reason = configuration.suppressions.require_reason;
    let test_gap_by_language = measure_language_new_file_coverage_metric(
        &models,
        &snapshot.languages,
        |plugin| {
            configuration
                .new_file_budgets
                .language_production_test_gap(plugin)
                .is_some()
        },
        || CheckError::NewFileTestGapBudgetWithoutCoverage,
        |prod| suppressed_test_gap_ratio(prod, require_reason),
    )?;
    let policy = CrapThresholdPolicy(&configuration.threshold_overrides);
    let crap_by_language = measure_language_new_file_coverage_metric(
        &models,
        &snapshot.languages,
        |plugin| {
            configuration
                .new_file_budgets
                .language_production_crap(plugin)
                .is_some()
        },
        || CheckError::NewFileCrapBudgetWithoutCoverage,
        |prod| suppressed_crap_ratio(prod, configuration.crap.max_crap, &policy, require_reason),
    )?;
    let (test_gap, crap) = measure_total_new_file_coverage(models, configuration)?;
    Ok(NewFileCoverageRatios {
        test_gap,
        crap,
        test_gap_by_language,
        crap_by_language,
        unmatched_paths: outcome.unmatched_paths,
    })
}

struct NewFileMutationGapOutcome {
    total: Option<f64>,
    by_language: BTreeMap<String, f64>,
    unmatched_paths: Vec<String>,
}

fn measure_language_new_file_mutation_gap(
    models: &[CodeModel],
    languages: &[codeint_report::MeasuredLanguage],
    configuration: &Configuration,
) -> Result<BTreeMap<String, f64>, CheckError> {
    let mut by_language = BTreeMap::new();
    for (model, measured) in models.iter().zip(languages) {
        let needs_gap = configuration
            .new_file_budgets
            .language_production_mutation_gap(&measured.plugin)
            .is_some()
            && model
                .files
                .iter()
                .any(|file| !file.model.functions.is_empty());
        if !needs_gap {
            continue;
        }
        if model.function_mutations.is_empty() {
            return Err(CheckError::NewFileMutationGapBudgetWithoutReport);
        }
        let sets = model.clone().into_source_sets();
        if let Some(ratio) = suppressed_mutation_gap_ratio(
            sets.get(SourceSet::Production),
            configuration.suppressions.require_reason,
        ) {
            by_language.insert(measured.plugin.clone(), ratio);
        }
    }
    Ok(by_language)
}

fn measure_total_new_file_mutation_gap(
    models: Vec<CodeModel>,
    configuration: &Configuration,
) -> Result<Option<f64>, CheckError> {
    if configuration
        .new_file_budgets
        .production_mutation_gap()
        .is_none()
    {
        return Ok(None);
    }
    let merged = CodeModel::merge(models.into_iter().filter(|model| {
        model
            .files
            .iter()
            .any(|file| !file.model.functions.is_empty())
            && !model.function_mutations.is_empty()
    }))
    .into_source_sets();
    suppressed_mutation_gap_ratio(
        merged.get(SourceSet::Production),
        configuration.suppressions.require_reason,
    )
    .map(Some)
    .ok_or(CheckError::NewFileMutationGapBudgetWithoutReport)
}

fn retain_new_production_files(
    models: &mut [CodeModel],
    languages: &[codeint_report::MeasuredLanguage],
    new_files: &HashSet<RepoPath>,
    selected: Option<&SelectedPackage>,
) {
    for (model, measured) in models.iter_mut().zip(languages) {
        model.files.retain(|file| {
            file.model.source_set == SourceSet::Production
                && new_files.contains(&file.path)
                && selected
                    .is_none_or(|pkg| pkg.matches(measured.model.package_of_file(&file.path)))
        });
        let retained: HashSet<RepoPath> =
            model.files.iter().map(|file| file.path.clone()).collect();
        model
            .function_mutations
            .retain(|path, _| retained.contains(path));
        model.suppressions.retain(|path, _| retained.contains(path));
    }
}

fn measure_language_new_file_coverage_metric(
    models: &[CodeModel],
    languages: &[codeint_report::MeasuredLanguage],
    is_budgeted: impl Fn(&str) -> bool,
    missing_coverage_error: impl Fn() -> CheckError,
    measure: impl Fn(&codeint_model::SourceSetModel) -> Option<f64>,
) -> Result<BTreeMap<String, f64>, CheckError> {
    let mut by_language = BTreeMap::new();
    for (model, measured) in models.iter().zip(languages) {
        let needs_metric = is_budgeted(&measured.plugin)
            && model
                .files
                .iter()
                .any(|file| !file.model.functions.is_empty());
        if !needs_metric {
            continue;
        }
        if !model.languages.iter().any(|facts| facts.has_coverage) {
            return Err(missing_coverage_error());
        }
        let sets = model.clone().into_source_sets();
        if let Some(ratio) = measure(sets.get(SourceSet::Production)) {
            by_language.insert(measured.plugin.clone(), ratio);
        }
    }
    Ok(by_language)
}

fn measure_total_new_file_coverage(
    models: Vec<CodeModel>,
    configuration: &Configuration,
) -> Result<(Option<f64>, Option<f64>), CheckError> {
    let need_test_gap = configuration
        .new_file_budgets
        .production_test_gap()
        .is_some();
    let need_crap = configuration.new_file_budgets.production_crap().is_some();
    if !need_test_gap && !need_crap {
        return Ok((None, None));
    }
    let covered = CodeModel::merge(models.into_iter().filter(|model| {
        model
            .files
            .iter()
            .any(|file| !file.model.functions.is_empty())
            && model.languages.iter().any(|facts| facts.has_coverage)
    }))
    .into_source_sets();
    let prod = covered.get(SourceSet::Production);
    let require_reason = configuration.suppressions.require_reason;
    let test_gap = need_test_gap
        .then(|| {
            suppressed_test_gap_ratio(prod, require_reason)
                .ok_or(CheckError::NewFileTestGapBudgetWithoutCoverage)
        })
        .transpose()?;
    let crap = need_crap
        .then(|| {
            let policy = CrapThresholdPolicy(&configuration.threshold_overrides);
            suppressed_crap_ratio(prod, configuration.crap.max_crap, &policy, require_reason)
                .ok_or(CheckError::NewFileCrapBudgetWithoutCoverage)
        })
        .transpose()?;
    Ok((test_gap, crap))
}

fn suppressed_test_gap_ratio(prod: &SourceSetModel, require_reason: bool) -> Option<f64> {
    TestGap::measure(prod).map(|gap| {
        suppressed_new_file_ratio(
            prod,
            Metric::TestGap,
            require_reason,
            gap.ratio(),
            gap.findings(),
            |finding| {
                (
                    &finding.path,
                    finding.line,
                    finding.function_mass * finding.untested_share,
                )
            },
        )
    })
}

fn suppressed_crap_ratio(
    prod: &SourceSetModel,
    max_crap: f64,
    policy: &CrapThresholdPolicy<'_>,
    require_reason: bool,
) -> Option<f64> {
    Crap::measure_with_thresholds(prod, max_crap, policy).map(|measured| {
        suppressed_new_file_ratio(
            prod,
            Metric::Crap,
            require_reason,
            measured.ratio(),
            measured.findings(),
            |finding| (&finding.path, finding.line, finding.function_mass),
        )
    })
}

fn suppressed_mutation_gap_ratio(prod: &SourceSetModel, require_reason: bool) -> Option<f64> {
    MutationGap::measure(prod).map(|gap| {
        suppressed_new_file_ratio(
            prod,
            Metric::MutationGap,
            require_reason,
            gap.ratio(),
            gap.findings(),
            |finding| {
                (
                    &finding.path,
                    finding.line,
                    f64::from(finding.surviving_mutants),
                )
            },
        )
    })
}

fn suppressed_new_file_ratio<F>(
    prod: &SourceSetModel,
    metric: Metric,
    require_reason: bool,
    raw_ratio: f64,
    findings: &[F],
    locate_and_weight: impl Fn(&F) -> (&RepoPath, u32, f64),
) -> f64 {
    if prod.suppressions.is_empty() || findings.is_empty() {
        return raw_ratio;
    }
    let metric_key = metric.key();
    let mut total_weight = 0.0;
    let mut visible_weight = 0.0;
    let mut any_suppressed = false;
    for finding in findings {
        let (path, line, weight) = locate_and_weight(finding);
        total_weight += weight;
        if is_line_finding_suppressed(&prod.suppressions, metric_key, require_reason, path, line) {
            any_suppressed = true;
        } else {
            visible_weight += weight;
        }
    }
    if !any_suppressed {
        return raw_ratio;
    }
    let retained_share = if total_weight <= 0.0 {
        0.0
    } else {
        (visible_weight / total_weight).clamp(0.0, 1.0)
    };
    raw_ratio * retained_share
}

fn is_line_finding_suppressed(
    suppressions: &BTreeMap<RepoPath, Vec<InlineSuppression>>,
    metric_key: &str,
    require_reason: bool,
    path: &RepoPath,
    line: u32,
) -> bool {
    let Some(entries) = suppressions.get(path) else {
        return false;
    };
    entries.iter().any(|entry| {
        if require_reason && entry.reason.is_none() {
            return false;
        }
        if entry.target != metric_key {
            return false;
        }
        match entry.kind {
            SuppressionKind::File => true,
            SuppressionKind::NextLine => entry.target_line == Some(line),
        }
    })
}

fn filter_model_to_new_files(
    model: &CodeModel,
    new_files: &HashSet<RepoPath>,
    selected: Option<&SelectedPackage>,
) -> CodeModel {
    let matches = |path: &RepoPath| {
        new_files.contains(path)
            && selected.is_none_or(|pkg| pkg.matches(model.package_of_file(path)))
    };
    let files: Vec<_> = model
        .files
        .iter()
        .filter(|file| matches(&file.path))
        .cloned()
        .collect();
    if files.is_empty() {
        return CodeModel::default();
    }
    let runtime_imports = model
        .runtime_imports
        .iter()
        .filter(|import| matches(&import.importer))
        .cloned()
        .collect();
    let suppressions = model
        .suppressions
        .iter()
        .filter(|(path, _)| matches(path))
        .map(|(path, entries)| (path.clone(), entries.clone()))
        .collect();
    let type_only_imports = model
        .type_only_imports
        .iter()
        .filter(|import| matches(&import.importer))
        .cloned()
        .collect();
    CodeModel {
        files,
        workspace: model.workspace.clone(),
        runtime_imports,
        type_only_imports,
        languages: model.languages.clone(),
        suppressions,
        ..CodeModel::default()
    }
}

fn measure_snapshot_to_commit(
    snapshot: MeasuredSnapshot,
    plugins: &LoadedPlugins,
    configuration: &Configuration,
    selected: Option<&SelectedPackage>,
) -> Result<CommitMeasurement, CheckError> {
    measure_snapshot_to_commit_with_precomputed(
        snapshot,
        plugins,
        configuration,
        selected,
        None,
        None,
    )
}

fn measure_snapshot_to_commit_with_precomputed(
    mut snapshot: MeasuredSnapshot,
    plugins: &LoadedPlugins,
    configuration: &Configuration,
    selected: Option<&SelectedPackage>,
    precomputed_duplication: Option<&BTreeMap<SourceSet, Duplication>>,
    precomputed_import_cycles: Option<&BTreeMap<SourceSet, ImportCycles>>,
) -> Result<CommitMeasurement, CheckError> {
    let metric_plugins = plugins.metric_plugins();
    let manifest_warnings = std::mem::take(&mut snapshot.manifest_warnings);
    let (orphan_files, orphan_files_by_language) = compute_orphan_files(&snapshot, selected);
    let (policies, policies_by_language) =
        compute_policies(&snapshot, &configuration.policies, selected);
    let (unused_exports, unused_exports_by_language) =
        compute_unused_exports(&snapshot, &configuration.unused_exports, selected);
    let (unused_members, unused_members_by_language) = compute_unused_members(
        &snapshot,
        &configuration.unused_members,
        &configuration.unused_exports,
        selected,
    );
    let (export_hygiene, export_hygiene_by_language) = compute_export_hygiene(
        &snapshot,
        &configuration.unused_exports,
        configuration.export_hygiene,
        selected,
        None,
    );
    let (dependency_hygiene, dependency_hygiene_by_language) =
        compute_dependency_hygiene(&snapshot, &configuration.dependencies, selected);
    if let Some(selected) = selected {
        filter_languages_to_package(&mut snapshot.languages, selected);
    }
    let framework_profiles_by_package = collect_framework_profiles_by_package(&snapshot.languages);
    let models = snapshot
        .languages
        .into_iter()
        .map(|language| language.model)
        .collect();
    let disabled_hazard_rules = configuration.hazards.disabled_rules_set();
    let scoped_languages: BTreeSet<String> = configuration
        .budgets
        .language_names()
        .chain(configuration.regression_limits.language_names())
        .map(str::to_owned)
        .collect();
    let mut options = commit_measurement_options(
        &metric_plugins,
        configuration,
        PrecomputedCommitMetrics {
            orphan_files: orphan_files.as_ref(),
            policies: policies.as_ref(),
            unused_exports: unused_exports.as_ref(),
            unused_members: unused_members.as_ref(),
            export_hygiene: export_hygiene.as_ref(),
            dependency_hygiene: &dependency_hygiene,
        },
        &disabled_hazard_rules,
        &framework_profiles_by_package,
    );
    options.orphan_files_by_language = Some(&orphan_files_by_language);
    options.policies_by_language = Some(&policies_by_language);
    options.unused_exports_by_language = Some(&unused_exports_by_language);
    options.unused_members_by_language = Some(&unused_members_by_language);
    options.export_hygiene_by_language = Some(&export_hygiene_by_language);
    options.dependency_hygiene_by_language = Some(&dependency_hygiene_by_language);
    options.measure_languages = (!scoped_languages.is_empty()).then_some(&scoped_languages);
    options.precomputed_duplication = precomputed_duplication;
    options.precomputed_import_cycles = precomputed_import_cycles;
    CommitMeasurement::of_languages(models, options)
        .map(|measurement| measurement.with_manifest_warnings(manifest_warnings))
        .map_err(|error| CheckError::metric_plugin(configuration.config_file(), error))
}

fn collect_framework_profiles_by_package(
    languages: &[codeint_report::MeasuredLanguage],
) -> BTreeMap<String, Vec<String>> {
    let mut combined: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for language in languages {
        for (package, profiles) in &language.framework_profiles_by_package {
            let entry = combined.entry(package.clone()).or_default();
            for profile in profiles {
                if !entry.contains(profile) {
                    entry.push(profile.clone());
                }
            }
        }
    }
    combined
}

struct PrecomputedCommitMetrics<'a> {
    orphan_files: Option<&'a codeint_metrics::OrphanFiles>,
    policies: Option<&'a BTreeMap<SourceSet, codeint_metrics::Policies>>,
    unused_exports: Option<&'a codeint_metrics::UnusedExports>,
    unused_members: Option<&'a codeint_metrics::UnusedMembers>,
    export_hygiene: Option<&'a codeint_metrics::ExportHygiene>,
    dependency_hygiene: &'a DependencyHygiene,
}

fn commit_measurement_options<'a>(
    metric_plugins: &'a [&'a dyn codeint_model::MetricPlugin],
    configuration: &'a Configuration,
    precomputed: PrecomputedCommitMetrics<'a>,
    disabled_hazard_rules: &'a std::collections::BTreeSet<String>,
    framework_profiles_by_package: &'a BTreeMap<String, Vec<String>>,
) -> CommitMeasurementOptions<'a> {
    CommitMeasurementOptions {
        metric_plugins,
        boundaries: configuration.boundaries.as_ref(),
        dependencies: Some(&configuration.dependencies),
        unresolved_imports: Some(&configuration.unresolved_imports),
        duplication: configuration.duplication.clone(),
        file_size: configuration.file_size,
        function_size: configuration.function_size,
        client_server_boundaries: Some(&configuration.client_server_boundaries),
        framework_profiles_by_package: Some(framework_profiles_by_package),
        crap: configuration.crap,
        threshold_overrides: Some(&configuration.threshold_overrides),
        orphan_files: precomputed.orphan_files,
        orphan_files_by_language: None,
        policies: precomputed.policies,
        policies_by_language: None,
        unused_exports: precomputed.unused_exports,
        unused_exports_by_language: None,
        unused_members: precomputed.unused_members,
        unused_members_by_language: None,
        export_hygiene: precomputed.export_hygiene,
        export_hygiene_by_language: None,
        dependency_hygiene: Some(precomputed.dependency_hygiene),
        dependency_hygiene_by_language: None,
        disabled_hazard_rules: Some(disabled_hazard_rules),
        precomputed_duplication: None,
        precomputed_import_cycles: None,
        measure_languages: None,
        suppressions: configuration.suppressions,
    }
}
