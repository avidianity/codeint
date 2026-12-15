use std::collections::{BTreeMap, BTreeSet};

use codeint_config::{
    Boundaries as BoundariesConfig, ClientServerBoundariesConfig, CrapConfig, DependenciesConfig,
    DuplicationConfig, FileSizeConfig, FindingAnchor, FunctionSizeConfig, SuppressionsConfig,
    ThresholdOverrides, UnresolvedImportsConfig,
};
use codeint_metrics::{
    BoundaryFinding, CatalogOverrideFinding, ClientServerBoundaryFinding, CloneFamily, CloneGroup,
    ComplexFunction, DependencyHygiene, DevInProductionDependencyFinding, Duplication,
    ErodedFunction, ExportHygiene, ExportHygieneFinding, FlaggedLineFinding, HazardLineFinding,
    ImportCycle, ImportCycles, OrphanFileFinding, OrphanFiles, OversizedFile, OversizedFunction,
    PackageCycle, Policies, PolicyFinding, TestOnlyDependencyFinding, TypeOnlyDependencyFinding,
    UnlistedBinaryFinding, UnlistedDependencyFinding, UnresolvedImportFinding,
    UnusedDependencyFinding, UnusedExportFinding, UnusedExports, UnusedMemberFinding,
    UnusedMembers, UnusedOptionalDependencyFinding,
};
use codeint_model::{
    CodeModel, MetricPlugin, MetricPluginError, RepoPath, SourceSet, SourceSetModel, SourceSets,
};
use serde::{Deserialize, Serialize};

use crate::baseline::{BaselineWeight, Identified};
use crate::clone_line_anchors::CloneLineAnchors;
use crate::summary::MeasureSettings;
use crate::suppressions::{Suppressible, SuppressionTracker, apply_retained_share};
use crate::{
    BoundaryFindingRow, CatalogOverrideRow, ClientServerBoundaryFindingRow, CloneFamilyFinding,
    CloneGroupFinding, CognitiveComplexityFinding, ErodedFunctionFinding, ExportHygieneRow,
    ExternalMetricFinding, FlaggedLineRow, HazardLineRow, ImportCycleFinding,
    ImportedDependencyRow, Measured, OrphanFileRow, OversizedFileRow, OversizedFunctionRow,
    PackageCycleFinding, PolicyFindingRow, SectionModels, UnlistedBinaryRow,
    UnresolvedImportFindingRow, UnusedDependencyRow, UnusedExportRow, UnusedMemberRow,
    UnusedOptionalDependencyRow, model_has_hazard_rules,
};

#[derive(Debug, Serialize, Deserialize)]
pub struct CommitMeasurement {
    production: SourceSetMeasurement,
    test: SourceSetMeasurement,
    generated: SourceSetMeasurement,
    vendored: SourceSetMeasurement,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dependencies: Option<DependenciesMeasurement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) only_language: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) languages: BTreeMap<String, LanguageCommitMeasurement>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    manifest_warnings: Vec<String>,
    #[serde(skip)]
    pub(crate) new_file_test_gap: Option<NewFileTestGap>,
    #[serde(skip)]
    pub(crate) new_file_mutation_gap: Option<NewFileMutationGap>,
    #[serde(skip)]
    pub(crate) new_file_crap: Option<NewFileTestGap>,
    #[serde(skip)]
    pub(crate) new_file_test_gap_by_language: BTreeMap<String, f64>,
    #[serde(skip)]
    pub(crate) new_file_mutation_gap_by_language: BTreeMap<String, f64>,
    #[serde(skip)]
    pub(crate) new_file_crap_by_language: BTreeMap<String, f64>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub(crate) struct LanguageCommitMeasurement {
    pub(crate) production: SourceSetMeasurement,
    pub(crate) test: SourceSetMeasurement,
    pub(crate) generated: SourceSetMeasurement,
    pub(crate) vendored: SourceSetMeasurement,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) dependencies: Option<DependenciesMeasurement>,
}

impl LanguageCommitMeasurement {
    pub(crate) fn into_source_sets(self) -> [(SourceSet, SourceSetMeasurement); 4] {
        [
            (SourceSet::Production, self.production),
            (SourceSet::Test, self.test),
            (SourceSet::Generated, self.generated),
            (SourceSet::Vendored, self.vendored),
        ]
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        [(SourceSet, SourceSetMeasurement); 4],
        Option<DependenciesMeasurement>,
    ) {
        let dependencies = self.dependencies;
        (
            source_set_array(self.production, self.test, self.generated, self.vendored),
            dependencies,
        )
    }
}

fn source_set_array(
    production: SourceSetMeasurement,
    test: SourceSetMeasurement,
    generated: SourceSetMeasurement,
    vendored: SourceSetMeasurement,
) -> [(SourceSet, SourceSetMeasurement); 4] {
    [
        (SourceSet::Production, production),
        (SourceSet::Test, test),
        (SourceSet::Generated, generated),
        (SourceSet::Vendored, vendored),
    ]
}

#[derive(Debug)]
pub(crate) struct NewFileTestGap {
    pub(crate) ratio: f64,
    pub(crate) unmatched_coverage_paths: Vec<String>,
}

#[derive(Debug)]
pub(crate) struct NewFileMutationGap {
    pub(crate) ratio: f64,
    pub(crate) unmatched_mutation_paths: Vec<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub(crate) struct DependenciesMeasurement {
    pub(crate) unused_dependencies: MetricMeasurement<UnusedDependencyRow>,
    pub(crate) unlisted_dependencies: MetricMeasurement<ImportedDependencyRow>,
    pub(crate) dev_in_production_dependencies: MetricMeasurement<ImportedDependencyRow>,
    #[serde(default)]
    pub(crate) type_only_dependencies: MetricMeasurement<ImportedDependencyRow>,
    #[serde(default)]
    pub(crate) test_only_dependencies: MetricMeasurement<ImportedDependencyRow>,
    #[serde(default)]
    pub(crate) unused_optional_dependencies: MetricMeasurement<UnusedOptionalDependencyRow>,
    #[serde(default)]
    pub(crate) dependency_catalogs_and_overrides: MetricMeasurement<CatalogOverrideRow>,
    #[serde(default)]
    pub(crate) unlisted_binaries: MetricMeasurement<UnlistedBinaryRow>,
}

macro_rules! define_source_set_measurement {
    ($($opt_field:ident: $opt_ty:ty,)*) => {
        #[derive(Debug, Default, Serialize, Deserialize)]
        pub(crate) struct SourceSetMeasurement {
            pub(crate) files: usize,
            pub(crate) erosion: MetricMeasurement<ErodedFunctionFinding>,
            #[serde(default)]
            pub(crate) cognitive_complexity: MetricMeasurement<CognitiveComplexityFinding>,
            pub(crate) duplication: MetricMeasurement<CloneGroupFinding>,
            pub(crate) clone_families: Vec<CloneFamilyFinding>,
            #[serde(default, skip_serializing_if = "Vec::is_empty")]
            pub(crate) clone_family_anchors: Vec<FindingAnchor>,
            #[serde(default, skip_serializing_if = "Vec::is_empty")]
            pub(crate) clone_family_body_hashes: Vec<Option<u64>>,
            pub(crate) verbosity: MetricMeasurement<FlaggedLineRow>,
            $(
                #[serde(default, skip_serializing_if = "Option::is_none")]
                pub(crate) $opt_field: Option<MetricMeasurement<$opt_ty>>,
            )*
            #[serde(default, flatten)]
            pub(crate) extra_boundaries: ExtraBoundaryMeasurements,
            #[serde(default, flatten)]
            pub(crate) package_cycles: PackageCyclesMeasurementSlot,
            #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
            pub(crate) external_metrics: BTreeMap<String, ExternalMetricCommitMeasurement>,
        }
    };
}

for_optional_source_set_metrics!(define_source_set_measurement);

#[derive(Debug, Default, Serialize, Deserialize)]
pub(crate) struct ExtraBoundaryMeasurements {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) client_server_boundaries: Option<MetricMeasurement<ClientServerBoundaryFindingRow>>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub(crate) struct PackageCyclesMeasurementSlot {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) package_cycles: Option<MetricMeasurement<PackageCycleFinding>>,
}

#[derive(Clone, Default)]
pub struct CommitMeasurementOptions<'a> {
    pub metric_plugins: &'a [&'a dyn MetricPlugin],
    pub boundaries: Option<&'a BoundariesConfig>,
    pub dependencies: Option<&'a DependenciesConfig>,
    pub unresolved_imports: Option<&'a UnresolvedImportsConfig>,
    pub duplication: DuplicationConfig,
    pub file_size: FileSizeConfig,
    pub function_size: FunctionSizeConfig,
    pub client_server_boundaries: Option<&'a ClientServerBoundariesConfig>,
    pub framework_profiles_by_package: Option<&'a BTreeMap<String, Vec<String>>>,
    pub crap: CrapConfig,
    pub threshold_overrides: Option<&'a ThresholdOverrides>,
    pub orphan_files: Option<&'a OrphanFiles>,
    pub orphan_files_by_language: Option<&'a BTreeMap<String, OrphanFiles>>,
    pub policies: Option<&'a BTreeMap<SourceSet, Policies>>,
    pub policies_by_language: Option<&'a BTreeMap<String, BTreeMap<SourceSet, Policies>>>,
    pub unused_exports: Option<&'a UnusedExports>,
    pub unused_exports_by_language: Option<&'a BTreeMap<String, UnusedExports>>,
    pub unused_members: Option<&'a UnusedMembers>,
    pub unused_members_by_language: Option<&'a BTreeMap<String, UnusedMembers>>,
    pub export_hygiene: Option<&'a ExportHygiene>,
    pub export_hygiene_by_language: Option<&'a BTreeMap<String, ExportHygiene>>,
    pub dependency_hygiene: Option<&'a DependencyHygiene>,
    pub dependency_hygiene_by_language: Option<&'a BTreeMap<String, DependencyHygiene>>,
    pub disabled_hazard_rules: Option<&'a BTreeSet<String>>,
    pub precomputed_duplication: Option<&'a BTreeMap<SourceSet, Duplication>>,
    pub precomputed_import_cycles: Option<&'a BTreeMap<SourceSet, ImportCycles>>,
    pub measure_languages: Option<&'a BTreeSet<String>>,
    pub suppressions: SuppressionsConfig,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct ExternalMetricCommitMeasurement {
    pub(crate) name: String,
    pub(crate) description: String,
    #[serde(default = "crate::sections::default_metric_version")]
    pub(crate) metric_version: u32,
    pub(crate) measurement: MetricMeasurement<ExternalMetricFinding>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct MetricMeasurement<T> {
    pub(crate) ratio: f64,
    pub(crate) numerator: f64,
    pub(crate) findings_worst_first: Vec<T>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) finding_anchors: Vec<FindingAnchor>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) finding_body_hashes: Vec<Option<u64>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) file_numerators: BTreeMap<String, f64>,
}

impl<T> MetricMeasurement<T> {
    fn has_missing_body_hashes(&self) -> bool {
        !self.findings_worst_first.is_empty()
            && self.finding_body_hashes.len() != self.findings_worst_first.len()
    }
}

impl SourceSetMeasurement {
    fn has_missing_body_hashes(&self) -> bool {
        self.erosion.has_missing_body_hashes()
            || self.cognitive_complexity.has_missing_body_hashes()
            || self.duplication.has_missing_body_hashes()
            || (!self.clone_families.is_empty()
                && self.clone_family_body_hashes.len() != self.clone_families.len())
            || self.verbosity.has_missing_body_hashes()
            || self.optional_metrics_missing_body_hashes()
    }

    fn optional_metrics_missing_body_hashes(&self) -> bool {
        [
            self.import_cycles
                .as_ref()
                .map(MetricMeasurement::has_missing_body_hashes),
            self.boundaries
                .as_ref()
                .map(MetricMeasurement::has_missing_body_hashes),
            self.orphan_files
                .as_ref()
                .map(MetricMeasurement::has_missing_body_hashes),
            self.unresolved_imports
                .as_ref()
                .map(MetricMeasurement::has_missing_body_hashes),
            self.unused_exports
                .as_ref()
                .map(MetricMeasurement::has_missing_body_hashes),
            self.unused_members
                .as_ref()
                .map(MetricMeasurement::has_missing_body_hashes),
            self.export_hygiene
                .as_ref()
                .map(MetricMeasurement::has_missing_body_hashes),
            self.file_size
                .as_ref()
                .map(MetricMeasurement::has_missing_body_hashes),
            self.function_size
                .as_ref()
                .map(MetricMeasurement::has_missing_body_hashes),
            self.package_cycles
                .package_cycles
                .as_ref()
                .map(MetricMeasurement::has_missing_body_hashes),
            self.extra_boundaries
                .client_server_boundaries
                .as_ref()
                .map(MetricMeasurement::has_missing_body_hashes),
            self.hazards
                .as_ref()
                .map(MetricMeasurement::has_missing_body_hashes),
            self.policies
                .as_ref()
                .map(MetricMeasurement::has_missing_body_hashes),
        ]
        .into_iter()
        .flatten()
        .any(|missing| missing)
    }
}

impl DependenciesMeasurement {
    fn has_missing_body_hashes(&self) -> bool {
        self.unused_dependencies.has_missing_body_hashes()
            || self.unlisted_dependencies.has_missing_body_hashes()
            || self
                .dev_in_production_dependencies
                .has_missing_body_hashes()
            || self.type_only_dependencies.has_missing_body_hashes()
            || self.test_only_dependencies.has_missing_body_hashes()
            || self.unused_optional_dependencies.has_missing_body_hashes()
            || self
                .dependency_catalogs_and_overrides
                .has_missing_body_hashes()
            || self.unlisted_binaries.has_missing_body_hashes()
    }
}

impl<T> Default for MetricMeasurement<T> {
    fn default() -> MetricMeasurement<T> {
        MetricMeasurement {
            ratio: 0.0,
            numerator: 0.0,
            findings_worst_first: Vec::new(),
            finding_anchors: Vec::new(),
            finding_body_hashes: Vec::new(),
            file_numerators: BTreeMap::new(),
        }
    }
}

pub(crate) fn rehydrate_anchors<T: Identified>(
    mut findings: Vec<T>,
    anchors: Vec<FindingAnchor>,
) -> Vec<T> {
    if findings.len() == anchors.len() {
        for (finding, anchor) in findings.iter_mut().zip(anchors) {
            finding.set_anchor(anchor);
        }
    }
    findings
}

trait MetricBodyHash {
    fn body_hash(&self) -> Option<u64>;
}

macro_rules! impl_metric_body_hash {
    ($($ty:ty),+ $(,)?) => {
        $(
            impl MetricBodyHash for $ty {
                fn body_hash(&self) -> Option<u64> {
                    Some(self.context.body_hash)
                }
            }
        )+
    };
}

impl_metric_body_hash!(
    ErodedFunction,
    ComplexFunction,
    CloneGroup,
    CloneFamily,
    FlaggedLineFinding,
    BoundaryFinding,
    OrphanFileFinding,
    UnresolvedImportFinding,
    UnusedExportFinding,
    UnusedMemberFinding,
    ExportHygieneFinding,
    OversizedFile,
    OversizedFunction,
    ClientServerBoundaryFinding,
    HazardLineFinding,
    PolicyFinding,
    UnusedDependencyFinding,
    UnlistedDependencyFinding,
    DevInProductionDependencyFinding,
    TypeOnlyDependencyFinding,
    TestOnlyDependencyFinding,
    UnusedOptionalDependencyFinding,
    CatalogOverrideFinding,
    UnlistedBinaryFinding,
);

impl MetricBodyHash for ImportCycle {
    fn body_hash(&self) -> Option<u64> {
        Some(self.context().body_hash)
    }
}

impl MetricBodyHash for PackageCycle {
    fn body_hash(&self) -> Option<u64> {
        Some(self.context().body_hash)
    }
}

pub(crate) struct CommitDiffParts {
    pub(crate) source_sets: [(SourceSet, SourceSetMeasurement); 4],
    pub(crate) dependencies: Option<DependenciesMeasurement>,
    pub(crate) only_language: Option<String>,
    pub(crate) languages: BTreeMap<String, LanguageCommitMeasurement>,
}

impl CommitMeasurement {
    pub fn clone_group_anchors(&self, source_set: SourceSet) -> &[FindingAnchor] {
        let measurement = match source_set {
            SourceSet::Production => &self.production,
            SourceSet::Test => &self.test,
            SourceSet::Generated => &self.generated,
            SourceSet::Vendored => &self.vendored,
        };
        &measurement.duplication.finding_anchors
    }

    pub fn has_missing_body_hashes(&self) -> bool {
        let sets_missing = [
            &self.production,
            &self.test,
            &self.generated,
            &self.vendored,
        ]
        .into_iter()
        .any(SourceSetMeasurement::has_missing_body_hashes);
        let deps_missing = self
            .dependencies
            .as_ref()
            .is_some_and(DependenciesMeasurement::has_missing_body_hashes);
        let languages_missing = self.languages.values().any(|lang| {
            [
                &lang.production,
                &lang.test,
                &lang.generated,
                &lang.vendored,
            ]
            .into_iter()
            .any(SourceSetMeasurement::has_missing_body_hashes)
                || lang
                    .dependencies
                    .as_ref()
                    .is_some_and(DependenciesMeasurement::has_missing_body_hashes)
        });
        sets_missing || deps_missing || languages_missing
    }

    pub fn with_manifest_warnings(mut self, warnings: Vec<String>) -> CommitMeasurement {
        self.manifest_warnings = warnings;
        self
    }

    pub fn with_new_file_test_gap(
        mut self,
        ratio: f64,
        unmatched_coverage_paths: Vec<String>,
    ) -> CommitMeasurement {
        self.new_file_test_gap = Some(NewFileTestGap {
            ratio,
            unmatched_coverage_paths,
        });
        self
    }

    pub fn with_new_file_mutation_gap(
        mut self,
        ratio: f64,
        unmatched_mutation_paths: Vec<String>,
    ) -> CommitMeasurement {
        self.new_file_mutation_gap = Some(NewFileMutationGap {
            ratio,
            unmatched_mutation_paths,
        });
        self
    }

    pub fn with_new_file_crap(
        mut self,
        ratio: f64,
        unmatched_coverage_paths: Vec<String>,
    ) -> CommitMeasurement {
        self.new_file_crap = Some(NewFileTestGap {
            ratio,
            unmatched_coverage_paths,
        });
        self
    }

    pub fn with_new_file_test_gap_by_language(
        mut self,
        ratios: BTreeMap<String, f64>,
    ) -> CommitMeasurement {
        self.new_file_test_gap_by_language = ratios;
        self
    }

    pub fn with_new_file_mutation_gap_by_language(
        mut self,
        ratios: BTreeMap<String, f64>,
    ) -> CommitMeasurement {
        self.new_file_mutation_gap_by_language = ratios;
        self
    }

    pub fn with_new_file_crap_by_language(
        mut self,
        ratios: BTreeMap<String, f64>,
    ) -> CommitMeasurement {
        self.new_file_crap_by_language = ratios;
        self
    }

    pub(crate) fn manifest_warnings(&self) -> &[String] {
        &self.manifest_warnings
    }

    pub fn of(model: CodeModel) -> CommitMeasurement {
        CommitMeasurement::of_languages(vec![model], CommitMeasurementOptions::default())
            .expect("built-in metrics cannot fail")
    }

    pub fn of_languages(
        languages: Vec<CodeModel>,
        options: CommitMeasurementOptions<'_>,
    ) -> Result<CommitMeasurement, MetricPluginError> {
        let measured_hygiene;
        let hygiene = match options.dependency_hygiene {
            Some(precomputed) => precomputed,
            None => {
                measured_hygiene = measure_commit_hygiene(&languages, options.dependencies);
                &measured_hygiene
            }
        };
        let measured: Vec<&CodeModel> = languages
            .iter()
            .filter(|model| !model.files.is_empty())
            .collect();
        let only_language = single_measured_language_name(&measured);
        let per_language_measurements = measure_selected_languages(&measured, &options)?;
        let (any_has_imports, separate_import_source_sets) =
            split_capability_source_sets(&measured, &languages, model_has_imports, true);
        let (any_has_hazard_rules, separate_hazards_source_sets) =
            split_capability_source_sets(&measured, &languages, model_has_hazard_rules, false);
        let dependencies = any_has_imports
            .then(|| DependenciesMeasurement::from_hygiene(hygiene))
            .flatten();
        let multi_language = measured.len() >= 2;
        let (source_sets, mut precomputed_duplication) = resolve_source_sets_and_duplication(
            languages,
            multi_language,
            &options.duplication,
            options.precomputed_duplication.is_some(),
        );
        let mut measure = |source_set: SourceSet, precomputed: PrecomputedProductionMetrics<'_>| {
            let import_model = select_subset_model(
                source_set,
                any_has_imports,
                &source_sets,
                separate_import_source_sets.as_ref(),
                false,
            );
            let hazards_model = select_subset_model(
                source_set,
                any_has_hazard_rules,
                &source_sets,
                separate_hazards_source_sets.as_ref(),
                true,
            );
            let duplication = take_precomputed_duplication(
                source_set,
                options.precomputed_duplication,
                &mut precomputed_duplication,
            );
            let import_cycles = options
                .precomputed_import_cycles
                .and_then(|map| map.get(&source_set).cloned());
            measure_source_set(
                source_set,
                SectionModels {
                    model: source_sets.get(source_set),
                    import_model,
                    coverage_model: None,
                    mutation_model: None,
                    hazards_model,
                },
                &options,
                precomputed,
                duplication,
                import_cycles,
            )
        };
        Ok(CommitMeasurement {
            production: measure(
                SourceSet::Production,
                PrecomputedProductionMetrics {
                    orphan_files: options.orphan_files,
                    unused_exports: options.unused_exports,
                    unused_members: options.unused_members,
                    export_hygiene: options.export_hygiene,
                },
            )?,
            test: measure(SourceSet::Test, PrecomputedProductionMetrics::default())?,
            generated: measure(
                SourceSet::Generated,
                PrecomputedProductionMetrics::default(),
            )?,
            vendored: measure(SourceSet::Vendored, PrecomputedProductionMetrics::default())?,
            dependencies,
            only_language,
            languages: per_language_measurements,
            manifest_warnings: Vec::new(),
            new_file_test_gap: None,
            new_file_mutation_gap: None,
            new_file_crap: None,
            new_file_test_gap_by_language: BTreeMap::new(),
            new_file_mutation_gap_by_language: BTreeMap::new(),
            new_file_crap_by_language: BTreeMap::new(),
        })
    }

    pub(crate) fn into_source_sets(self) -> [(SourceSet, SourceSetMeasurement); 4] {
        source_set_array(self.production, self.test, self.generated, self.vendored)
    }

    pub(crate) fn into_diff_parts(self) -> CommitDiffParts {
        CommitDiffParts {
            source_sets: source_set_array(
                self.production,
                self.test,
                self.generated,
                self.vendored,
            ),
            dependencies: self.dependencies,
            only_language: self.only_language,
            languages: self.languages,
        }
    }
}

fn single_measured_language_name(measured: &[&CodeModel]) -> Option<String> {
    (measured.len() == 1)
        .then(|| model_language_name(measured[0]).map(str::to_owned))
        .flatten()
}

fn split_capability_source_sets(
    measured: &[&CodeModel],
    languages: &[CodeModel],
    predicate: fn(&CodeModel) -> bool,
    true_when_empty: bool,
) -> (bool, Option<SourceSets>) {
    let any = (true_when_empty && measured.is_empty()) || measured.iter().copied().any(predicate);
    let all = (true_when_empty || !measured.is_empty()) && measured.iter().copied().all(predicate);
    let separate = (any && !all).then(|| build_filtered_source_sets(languages, predicate));
    (any, separate)
}

fn take_precomputed_duplication(
    source_set: SourceSet,
    provided: Option<&BTreeMap<SourceSet, Duplication>>,
    computed: &mut Option<BTreeMap<SourceSet, Duplication>>,
) -> Option<Duplication> {
    provided
        .and_then(|map| map.get(&source_set).cloned())
        .or_else(|| computed.as_mut().and_then(|map| map.remove(&source_set)))
}

impl DependenciesMeasurement {
    fn from_hygiene(hygiene: &DependencyHygiene) -> Option<DependenciesMeasurement> {
        if !hygiene.has_activity() {
            return None;
        }
        Some(DependenciesMeasurement {
            unused_dependencies: MetricMeasurement::from_items(
                hygiene.unused_ratio(),
                hygiene.unused().len() as f64,
                hygiene.unused(),
                UnusedDependencyRow::from,
            )
            .with_file_numerators(count_file_numerators(
                hygiene.unused().iter().map(|finding| &finding.manifest),
            )),
            unlisted_dependencies: MetricMeasurement::from_items(
                hygiene.unlisted_ratio(),
                hygiene.unlisted().len() as f64,
                hygiene.unlisted(),
                ImportedDependencyRow::from,
            )
            .with_file_numerators(count_file_numerators(
                hygiene
                    .unlisted()
                    .iter()
                    .flat_map(|finding| finding.importers.iter()),
            )),
            dev_in_production_dependencies: MetricMeasurement::from_items(
                hygiene.dev_in_production_ratio(),
                hygiene.dev_in_production().len() as f64,
                hygiene.dev_in_production(),
                ImportedDependencyRow::from,
            )
            .with_file_numerators(count_file_numerators(
                hygiene
                    .dev_in_production()
                    .iter()
                    .flat_map(|finding| finding.importers.iter()),
            )),
            type_only_dependencies: MetricMeasurement::from_items(
                hygiene.type_only_ratio(),
                hygiene.type_only().len() as f64,
                hygiene.type_only(),
                ImportedDependencyRow::from,
            )
            .with_file_numerators(count_file_numerators(
                hygiene
                    .type_only()
                    .iter()
                    .flat_map(|finding| finding.importers.iter()),
            )),
            test_only_dependencies: MetricMeasurement::from_items(
                hygiene.test_only_ratio(),
                hygiene.test_only().len() as f64,
                hygiene.test_only(),
                ImportedDependencyRow::from,
            )
            .with_file_numerators(count_file_numerators(
                hygiene
                    .test_only()
                    .iter()
                    .flat_map(|finding| finding.importers.iter()),
            )),
            unused_optional_dependencies: MetricMeasurement::from_items(
                hygiene.unused_optional_ratio(),
                hygiene.unused_optional().len() as f64,
                hygiene.unused_optional(),
                UnusedOptionalDependencyRow::from,
            )
            .with_file_numerators(count_file_numerators(
                hygiene
                    .unused_optional()
                    .iter()
                    .map(|finding| &finding.manifest),
            )),
            dependency_catalogs_and_overrides: MetricMeasurement::from_items(
                hygiene.catalog_overrides_ratio(),
                hygiene.catalog_overrides().len() as f64,
                hygiene.catalog_overrides(),
                CatalogOverrideRow::from,
            )
            .with_file_numerators(count_file_numerators(
                hygiene
                    .catalog_overrides()
                    .iter()
                    .map(|finding| &finding.manifest),
            )),
            unlisted_binaries: MetricMeasurement::from_items(
                hygiene.unlisted_binaries_ratio(),
                hygiene.unlisted_binaries().len() as f64,
                hygiene.unlisted_binaries(),
                UnlistedBinaryRow::from,
            )
            .with_file_numerators(count_file_numerators(
                hygiene
                    .unlisted_binaries()
                    .iter()
                    .map(|finding| &finding.manifest),
            )),
        })
    }
}

fn model_has_imports(model: &CodeModel) -> bool {
    model.languages.is_empty() || model.languages.iter().any(|facts| facts.has_imports)
}

impl SourceSetMeasurement {
    fn of(
        source_set: SourceSet,
        models: SectionModels<'_>,
        boundaries: Option<&BoundariesConfig>,
        options: &CommitMeasurementOptions<'_>,
        precomputed: PrecomputedProductionMetrics<'_>,
        precomputed_duplication: Option<Duplication>,
        precomputed_import_cycles: Option<ImportCycles>,
    ) -> Result<SourceSetMeasurement, MetricPluginError> {
        let model = models.model;
        let is_production_with_imports =
            source_set == SourceSet::Production && models.import_model.is_some();
        let orphan_files = is_production_with_imports
            .then_some(precomputed.orphan_files)
            .flatten();
        let unused_exports = is_production_with_imports
            .then_some(precomputed.unused_exports)
            .flatten();
        let unused_members = is_production_with_imports
            .then_some(precomputed.unused_members)
            .flatten();
        let export_hygiene = is_production_with_imports
            .then_some(precomputed.export_hygiene)
            .flatten();
        let empty_disabled = BTreeSet::new();
        let disabled_hazard_rules = options.disabled_hazard_rules.unwrap_or(&empty_disabled);
        let empty_profiles = BTreeMap::new();
        let framework_profiles_by_package = options
            .framework_profiles_by_package
            .unwrap_or(&empty_profiles);
        let measured = Measured::new(
            models,
            MeasureSettings {
                boundaries,
                unresolved_imports: options.unresolved_imports,
                duplication: &options.duplication,
                file_size: options.file_size,
                function_size: options.function_size,
                client_server_boundaries: options.client_server_boundaries,
                framework_profiles_by_package,
                crap: options.crap,
                threshold_overrides: options.threshold_overrides,
                disabled_hazard_rules,
            },
            precomputed_duplication,
            precomputed_import_cycles,
        );
        let tracker =
            SuppressionTracker::new(&model.suppressions, options.suppressions.require_reason);
        let boundaries = measured.boundaries.as_ref().map(|evaluated| {
            finding_measurement(evaluated.ratio(), evaluated.findings())
                .with_file_numerators(count_file_numerators(
                    evaluated.findings().iter().map(|finding| &finding.importer),
                ))
                .apply_suppressions(&tracker, codeint_model::Metric::Boundaries.key())
        });
        let orphan_files = orphan_files.map(|evaluated| {
            finding_measurement(evaluated.ratio(), evaluated.findings())
                .with_file_numerators(presence_file_numerators(
                    evaluated.findings().iter().map(|finding| &finding.path),
                ))
                .apply_suppressions(&tracker, codeint_model::Metric::OrphanFiles.key())
        });
        let unresolved_imports = measured.unresolved_imports.as_ref().map(|evaluated| {
            finding_measurement(evaluated.ratio(), evaluated.findings())
                .with_file_numerators(count_file_numerators(
                    evaluated.findings().iter().map(|finding| &finding.importer),
                ))
                .apply_suppressions(&tracker, codeint_model::Metric::UnresolvedImports.key())
        });
        let policies = options
            .policies
            .and_then(|map| map.get(&model.source_set))
            .map(|evaluated| {
                finding_measurement(evaluated.ratio(), evaluated.findings())
                    .with_file_numerators(count_file_numerators(
                        evaluated.findings().iter().map(|finding| &finding.path),
                    ))
                    .apply_suppressions(&tracker, codeint_model::Metric::Policies.key())
            });
        let unused_exports = unused_exports.map(|evaluated| {
            finding_measurement(evaluated.ratio(), evaluated.findings())
                .with_file_numerators(count_file_numerators(
                    evaluated.findings().iter().map(|finding| &finding.path),
                ))
                .apply_suppressions(&tracker, codeint_model::Metric::UnusedExports.key())
        });
        let unused_members = unused_members.map(|evaluated| {
            finding_measurement(evaluated.ratio(), evaluated.findings())
                .with_file_numerators(count_file_numerators(
                    evaluated.findings().iter().map(|finding| &finding.path),
                ))
                .apply_suppressions(&tracker, codeint_model::Metric::UnusedMembers.key())
        });
        let export_hygiene = export_hygiene.map(|evaluated| {
            finding_measurement(evaluated.ratio(), evaluated.findings())
                .with_file_numerators(count_file_numerators(
                    evaluated.findings().iter().map(|finding| &finding.path),
                ))
                .apply_suppressions(&tracker, codeint_model::Metric::ExportHygiene.key())
        });
        let hazards = measured.hazards.as_ref().map(|evaluated| {
            suppressed_line_metric(
                &tracker,
                codeint_model::Metric::Hazards,
                evaluated.ratio(),
                evaluated.hazard_lines(),
                evaluated.findings(),
                HazardLineRow::from,
                evaluated
                    .lines_by_file()
                    .iter()
                    .map(|(path, lines)| (path, lines.hazard_lines)),
            )
        });
        let file_size = measured.file_size.as_ref().map(|evaluated| {
            suppressed_line_metric(
                &tracker,
                codeint_model::Metric::FileSize,
                evaluated.ratio(),
                evaluated.excess_lines(),
                evaluated.oversized_files(),
                OversizedFileRow::from,
                evaluated.excess_lines_by_file(),
            )
        });
        let function_size = measured.function_size.as_ref().map(|evaluated| {
            suppressed_line_metric(
                &tracker,
                codeint_model::Metric::FunctionSize,
                evaluated.ratio(),
                evaluated.excess_lines(),
                evaluated.oversized_functions(),
                OversizedFunctionRow::from,
                evaluated.excess_lines_by_file(),
            )
        });
        let client_server_boundaries =
            measured.client_server_boundaries.as_ref().map(|evaluated| {
                MetricMeasurement::from_items(
                    evaluated.ratio(),
                    evaluated.violating_files() as f64,
                    evaluated.findings(),
                    ClientServerBoundaryFindingRow::from,
                )
                .with_file_numerators(presence_file_numerators(
                    evaluated.findings().iter().map(|finding| &finding.path),
                ))
                .apply_suppressions(
                    &tracker,
                    codeint_model::Metric::ClientServerBoundaries.key(),
                )
            });
        let mut external_metrics = BTreeMap::new();
        let external_model = (!options.metric_plugins.is_empty()).then(|| model.to_code_model());
        for plugin in options.metric_plugins {
            if let Some(plugin_model) = external_model.as_ref() {
                let result = plugin.measure(plugin_model)?;
                let file_numerators =
                    count_file_numerators(result.findings.iter().map(|finding| &finding.path));
                let findings_worst_first: Vec<ExternalMetricFinding> = result
                    .findings
                    .iter()
                    .map(ExternalMetricFinding::from)
                    .collect();
                let finding_anchors = findings_worst_first
                    .iter()
                    .map(Identified::anchor)
                    .collect();
                external_metrics.insert(
                    plugin.key().to_owned(),
                    ExternalMetricCommitMeasurement {
                        name: plugin.name().to_owned(),
                        description: plugin.description().to_owned(),
                        metric_version: plugin.version(),
                        measurement: MetricMeasurement {
                            ratio: result.ratio,
                            numerator: result.numerator,
                            findings_worst_first,
                            finding_anchors,
                            finding_body_hashes: Vec::new(),
                            file_numerators,
                        },
                    },
                );
            }
        }
        let clone_families: Vec<CloneFamilyFinding> = measured
            .duplication
            .clone_families
            .iter()
            .map(CloneFamilyFinding::from)
            .collect();
        let clone_family_anchors = clone_families.iter().map(Identified::anchor).collect();
        let clone_family_body_hashes = measured
            .duplication
            .clone_families
            .iter()
            .map(MetricBodyHash::body_hash)
            .collect();
        let clone_line_anchors = CloneLineAnchors::new(model, &measured.duplication);
        Ok(SourceSetMeasurement {
            files: model.files.len(),
            erosion: MetricMeasurement::from_items(
                measured.erosion.ratio(),
                measured.erosion.eroded_function_mass(),
                measured.erosion.eroded_functions(),
                ErodedFunctionFinding::from,
            )
            .with_file_numerators(map_file_numerators(
                measured
                    .erosion
                    .masses_by_file()
                    .iter()
                    .map(|(path, masses)| (path, masses.eroded)),
            ))
            .apply_suppressions(&tracker, codeint_model::Metric::Erosion.key()),
            cognitive_complexity: MetricMeasurement::from_items(
                measured.cognitive_complexity.ratio(),
                measured.cognitive_complexity.complex_cognitive_complexity() as f64,
                measured.cognitive_complexity.complex_functions(),
                CognitiveComplexityFinding::from,
            )
            .with_file_numerators(map_file_numerators(
                measured
                    .cognitive_complexity
                    .totals_by_file()
                    .iter()
                    .map(|(path, totals)| (path, totals.complex as f64)),
            ))
            .apply_suppressions(&tracker, codeint_model::Metric::CognitiveComplexity.key()),
            duplication: MetricMeasurement::from_items(
                measured.duplication.ratio(),
                measured.duplication.clone_lines.count() as f64,
                &measured.duplication.clone_groups,
                |group| clone_line_anchors.finding(group),
            )
            .with_file_numerators(map_file_numerators(
                measured
                    .duplication
                    .clone_lines
                    .count_by_file()
                    .map(|(path, lines)| (path, lines as f64)),
            ))
            .apply_suppressions(&tracker, codeint_model::Metric::Duplication.key()),
            clone_families,
            clone_family_anchors,
            clone_family_body_hashes,
            verbosity: MetricMeasurement::from_items(
                measured.verbosity.ratio(),
                measured.verbosity.verbose_lines() as f64,
                measured.verbosity.flagged_lines(),
                FlaggedLineRow::from,
            )
            .with_file_numerators(map_file_numerators(
                measured
                    .verbosity
                    .verbose_lines_by_file()
                    .iter()
                    .map(|(path, &lines)| (path, lines as f64)),
            ))
            .apply_suppressions(&tracker, codeint_model::Metric::Verbosity.key()),
            import_cycles: measured.import_cycles.as_ref().map(|cycles| {
                MetricMeasurement::from_items(
                    cycles.ratio(),
                    cycles.modules_in_import_cycles() as f64,
                    cycles.cycles(),
                    ImportCycleFinding::from,
                )
                .with_file_numerators(presence_file_numerators(
                    cycles
                        .cycles()
                        .iter()
                        .flat_map(|cycle| cycle.modules().iter()),
                ))
                .apply_suppressions(&tracker, codeint_model::Metric::ImportCycles.key())
            }),
            boundaries,
            orphan_files,
            unresolved_imports,
            unused_exports,
            unused_members,
            export_hygiene,
            file_size,
            function_size,
            extra_boundaries: ExtraBoundaryMeasurements {
                client_server_boundaries,
            },
            hazards,
            policies,
            package_cycles: PackageCyclesMeasurementSlot {
                package_cycles: measured.package_cycles.as_ref().map(|cycles| {
                    MetricMeasurement::from_items(
                        cycles.ratio(),
                        cycles.packages_in_package_cycles() as f64,
                        cycles.cycles(),
                        PackageCycleFinding::from,
                    )
                    .with_file_numerators(presence_file_numerators(
                        cycles
                            .cycles()
                            .iter()
                            .flat_map(|cycle| cycle.edges().iter().map(|edge| &edge.from_file)),
                    ))
                    .apply_suppressions(&tracker, codeint_model::Metric::PackageCycles.key())
                }),
            },
            external_metrics,
        })
    }
}

impl<F: Identified> MetricMeasurement<F> {
    fn from_items<'a, T: MetricBodyHash>(
        ratio: f64,
        numerator: f64,
        items: &'a [T],
        convert: impl Fn(&'a T) -> F,
    ) -> MetricMeasurement<F> {
        let findings_worst_first: Vec<F> = items.iter().map(convert).collect();
        let finding_anchors = findings_worst_first
            .iter()
            .map(Identified::anchor)
            .collect();
        let finding_body_hashes = items.iter().map(MetricBodyHash::body_hash).collect();
        MetricMeasurement {
            ratio,
            numerator,
            findings_worst_first,
            finding_anchors,
            finding_body_hashes,
            file_numerators: BTreeMap::new(),
        }
    }

    fn with_file_numerators(
        mut self,
        file_numerators: BTreeMap<String, f64>,
    ) -> MetricMeasurement<F> {
        self.file_numerators = file_numerators;
        self
    }

    fn apply_suppressions(
        mut self,
        tracker: &SuppressionTracker,
        metric: &str,
    ) -> MetricMeasurement<F>
    where
        F: Suppressible + BaselineWeight,
    {
        if tracker.is_empty() || self.findings_worst_first.is_empty() {
            return self;
        }
        let total_weights_by_path = (!self.file_numerators.is_empty())
            .then(|| file_finding_weights(&self.findings_worst_first));
        let outcome = tracker.apply(metric, self.findings_worst_first);
        self.findings_worst_first = outcome.visible;
        if outcome.suppressed_count == 0 {
            return self;
        }
        let retained_ids = outcome.suppressed_ids;
        self.ratio = apply_retained_share(self.ratio, outcome.retained_share);
        self.numerator = apply_retained_share(self.numerator, outcome.retained_share);
        if let Some(total_weights) = total_weights_by_path {
            recompute_suppressed_file_numerators(
                &mut self.file_numerators,
                &total_weights,
                &self.findings_worst_first,
            );
        }
        if self.finding_anchors.len() == self.finding_body_hashes.len() {
            let mut next_anchors = Vec::with_capacity(self.findings_worst_first.len());
            let mut next_hashes = Vec::with_capacity(self.findings_worst_first.len());
            for (anchor, hash) in self
                .finding_anchors
                .into_iter()
                .zip(self.finding_body_hashes)
            {
                if !retained_ids.contains(&anchor.id) {
                    next_anchors.push(anchor);
                    next_hashes.push(hash);
                }
            }
            self.finding_anchors = next_anchors;
            self.finding_body_hashes = next_hashes;
        }
        self
    }
}

fn file_finding_weights<F: Suppressible + BaselineWeight>(
    findings: &[F],
) -> BTreeMap<String, (usize, f64)> {
    let mut grouped: BTreeMap<String, Vec<&F>> = BTreeMap::new();
    for finding in findings {
        for path in finding.suppression_paths() {
            grouped.entry(path.to_owned()).or_default().push(finding);
        }
    }
    grouped
        .into_iter()
        .map(|(path, rows)| (path, (rows.len(), F::weight(&rows))))
        .collect()
}

fn recompute_suppressed_file_numerators<F: Suppressible + BaselineWeight>(
    file_numerators: &mut BTreeMap<String, f64>,
    total_weights_by_path: &BTreeMap<String, (usize, f64)>,
    visible_findings: &[F],
) {
    if visible_findings.is_empty() {
        file_numerators.clear();
        return;
    }
    let visible_weights_by_path = file_finding_weights(visible_findings);
    file_numerators.retain(|path, value| {
        let Some(&(total_count, total_weight)) = total_weights_by_path.get(path) else {
            return *value > 0.0;
        };
        let Some(&(visible_count, visible_weight)) = visible_weights_by_path.get(path) else {
            return false;
        };
        if visible_count == total_count {
            return *value > 0.0;
        }
        if total_weight <= 0.0 || visible_weight <= 0.0 {
            return false;
        }
        if (*value - total_weight).abs() <= 1e-9 * total_weight.max(1.0) {
            *value = visible_weight;
        } else {
            let share = (visible_weight / total_weight).clamp(0.0, 1.0);
            *value *= share;
        }
        *value > 0.0
    });
}

fn map_file_numerators<'a>(
    entries: impl Iterator<Item = (&'a RepoPath, f64)>,
) -> BTreeMap<String, f64> {
    entries
        .filter(|(_, value)| *value > 0.0)
        .map(|(path, value)| (path.to_string(), value))
        .collect()
}

fn suppressed_metric_measurement<
    'a,
    T: MetricBodyHash,
    F: Identified + Suppressible + BaselineWeight,
>(
    tracker: &SuppressionTracker,
    metric: &str,
    ratio: f64,
    numerator: f64,
    items: &'a [T],
    convert: impl Fn(&'a T) -> F,
    file_entries: impl Iterator<Item = (&'a RepoPath, f64)>,
) -> MetricMeasurement<F> {
    MetricMeasurement::from_items(ratio, numerator, items, convert)
        .with_file_numerators(map_file_numerators(file_entries))
        .apply_suppressions(tracker, metric)
}

fn suppressed_line_metric<'a, T: MetricBodyHash, F: Identified + Suppressible + BaselineWeight>(
    tracker: &SuppressionTracker,
    metric: codeint_model::Metric,
    ratio: f64,
    lines: u64,
    items: &'a [T],
    convert: impl Fn(&'a T) -> F,
    file_entries: impl Iterator<Item = (&'a RepoPath, u64)>,
) -> MetricMeasurement<F> {
    suppressed_metric_measurement(
        tracker,
        metric.key(),
        ratio,
        lines as f64,
        items,
        convert,
        file_entries.map(|(path, count)| (path, count as f64)),
    )
}

fn count_file_numerators<'a>(paths: impl Iterator<Item = &'a RepoPath>) -> BTreeMap<String, f64> {
    let mut counts: BTreeMap<String, f64> = BTreeMap::new();
    for path in paths {
        *counts.entry(path.to_string()).or_insert(0.0) += 1.0;
    }
    counts
}

fn presence_file_numerators<'a>(
    paths: impl Iterator<Item = &'a RepoPath>,
) -> BTreeMap<String, f64> {
    paths.map(|path| (path.to_string(), 1.0)).collect()
}

fn finding_measurement<'a, T: 'a + MetricBodyHash, R: From<&'a T> + Identified>(
    ratio: f64,
    findings: &'a [T],
) -> MetricMeasurement<R> {
    MetricMeasurement::from_items(ratio, findings.len() as f64, findings, R::from)
}

fn model_language_name(model: &CodeModel) -> Option<&str> {
    (model.languages.len() == 1).then(|| model.languages[0].language.as_str())
}

fn measure_selected_languages(
    measured: &[&CodeModel],
    options: &CommitMeasurementOptions<'_>,
) -> Result<BTreeMap<String, LanguageCommitMeasurement>, MetricPluginError> {
    let Some(targets) = options.measure_languages else {
        return Ok(BTreeMap::new());
    };
    if targets.is_empty() || measured.len() < 2 {
        return Ok(BTreeMap::new());
    }
    let mut results = BTreeMap::new();
    for &model in measured {
        let Some(language) = model_language_name(model) else {
            continue;
        };
        if !targets.contains(language) {
            continue;
        }
        let lang_measurement = measure_single_language_commit(language, model, options)?;
        results.insert(language.to_owned(), lang_measurement);
    }
    Ok(results)
}

fn measure_single_language_commit(
    language: &str,
    model: &CodeModel,
    options: &CommitMeasurementOptions<'_>,
) -> Result<LanguageCommitMeasurement, MetricPluginError> {
    let has_imports = model_has_imports(model);
    let has_hazard_rules = model_has_hazard_rules(model);
    let enabled_deps = has_imports
        && options
            .dependencies
            .is_none_or(|deps| deps.is_enabled_for_language(language));
    let measured_hygiene;
    let hygiene = if enabled_deps {
        match options
            .dependency_hygiene_by_language
            .and_then(|map| map.get(language))
        {
            Some(precomputed) => precomputed,
            None => {
                let empty_ignored = BTreeSet::new();
                let ignored = options
                    .dependencies
                    .map(|deps| deps.ignored_for_language(language))
                    .unwrap_or_default();
                let ignored_binaries = options
                    .dependencies
                    .map_or(&empty_ignored, DependenciesConfig::ignored_binaries);
                measured_hygiene = DependencyHygiene::measure_with_ignored_binaries(
                    model,
                    &ignored,
                    ignored_binaries,
                );
                &measured_hygiene
            }
        }
    } else {
        measured_hygiene = DependencyHygiene::default();
        &measured_hygiene
    };
    let dependencies = enabled_deps
        .then(|| DependenciesMeasurement::from_hygiene(hygiene))
        .flatten();
    let orphans = has_imports
        .then(|| {
            options
                .orphan_files_by_language
                .and_then(|map| map.get(language))
        })
        .flatten();
    let language_options = CommitMeasurementOptions {
        policies: options
            .policies_by_language
            .and_then(|map| map.get(language)),
        ..options.clone()
    };
    let unused_exports = has_imports
        .then(|| {
            options
                .unused_exports_by_language
                .and_then(|map| map.get(language))
        })
        .flatten();
    let unused_members = has_imports
        .then(|| {
            options
                .unused_members_by_language
                .and_then(|map| map.get(language))
        })
        .flatten();
    let export_hygiene = has_imports
        .then(|| {
            options
                .export_hygiene_by_language
                .and_then(|map| map.get(language))
        })
        .flatten();
    let source_sets = model.clone().into_source_sets();
    let measure = |source_set: SourceSet, precomputed: PrecomputedProductionMetrics<'_>| {
        let set_model = source_sets.get(source_set);
        let import_model = has_imports.then_some(set_model);
        let hazards_model = (has_hazard_rules && !set_model.files.is_empty()).then_some(set_model);
        measure_source_set(
            source_set,
            SectionModels {
                model: set_model,
                import_model,
                coverage_model: None,
                mutation_model: None,
                hazards_model,
            },
            &language_options,
            precomputed,
            None,
            None,
        )
    };
    Ok(LanguageCommitMeasurement {
        production: measure(
            SourceSet::Production,
            PrecomputedProductionMetrics {
                orphan_files: orphans,
                unused_exports,
                unused_members,
                export_hygiene,
            },
        )?,
        test: measure(SourceSet::Test, PrecomputedProductionMetrics::default())?,
        generated: measure(
            SourceSet::Generated,
            PrecomputedProductionMetrics::default(),
        )?,
        vendored: measure(SourceSet::Vendored, PrecomputedProductionMetrics::default())?,
        dependencies,
    })
}

fn measure_commit_hygiene(
    languages: &[CodeModel],
    dependencies: Option<&DependenciesConfig>,
) -> DependencyHygiene {
    let empty_ignored = BTreeSet::new();
    let mut measured = Vec::new();
    for model in languages {
        if !model_has_imports(model) {
            continue;
        }
        let ignored_binaries =
            dependencies.map_or(&empty_ignored, DependenciesConfig::ignored_binaries);
        let language = model_language_name(model);
        if let (Some(deps), Some(lang)) = (dependencies, language) {
            if !deps.is_enabled_for_language(lang) {
                continue;
            }
            let ignored = deps.ignored_for_language(lang);
            measured.push(DependencyHygiene::measure_with_ignored_binaries(
                model,
                &ignored,
                ignored_binaries,
            ));
        } else {
            let ignored = dependencies.map_or(&empty_ignored, DependenciesConfig::ignored);
            measured.push(DependencyHygiene::measure_with_ignored_binaries(
                model,
                ignored,
                ignored_binaries,
            ));
        }
    }
    DependencyHygiene::merge(measured)
}

fn build_filtered_source_sets(
    languages: &[CodeModel],
    predicate: fn(&CodeModel) -> bool,
) -> SourceSets {
    let mut models = Vec::new();
    for model in languages {
        if !model.files.is_empty() && predicate(model) {
            models.push(model.clone());
        }
    }
    CodeModel::merge(models).into_source_sets()
}

fn select_subset_model<'a>(
    source_set: SourceSet,
    enabled: bool,
    source_sets: &'a SourceSets,
    separate_source_sets: Option<&'a SourceSets>,
    require_non_empty_shared: bool,
) -> Option<&'a SourceSetModel> {
    if !enabled {
        return None;
    }
    match separate_source_sets {
        None => {
            let candidate = source_sets.get(source_set);
            (!require_non_empty_shared || !candidate.files.is_empty()).then_some(candidate)
        }
        Some(sets) => {
            let candidate = sets.get(source_set);
            (!candidate.files.is_empty()).then_some(candidate)
        }
    }
}

fn resolve_source_sets_and_duplication(
    languages: Vec<CodeModel>,
    multi_language: bool,
    duplication_config: &DuplicationConfig,
    has_precomputed_duplication: bool,
) -> (SourceSets, Option<BTreeMap<SourceSet, Duplication>>) {
    if has_precomputed_duplication {
        return (CodeModel::merge(languages).into_source_sets(), None);
    }
    prepare_source_sets_and_duplication(languages, multi_language, duplication_config)
}

fn prepare_source_sets_and_duplication(
    languages: Vec<CodeModel>,
    multi_language: bool,
    duplication_config: &DuplicationConfig,
) -> (SourceSets, Option<BTreeMap<SourceSet, Duplication>>) {
    if !multi_language {
        return (CodeModel::merge(languages).into_source_sets(), None);
    }
    let lang_source_sets: Vec<SourceSets> = languages
        .into_iter()
        .map(CodeModel::into_source_sets)
        .collect();
    let duplication = measure_per_language_duplication(&lang_source_sets, duplication_config);
    (SourceSets::merge(lang_source_sets), Some(duplication))
}

fn measure_per_language_duplication(
    lang_source_sets: &[SourceSets],
    duplication_config: &DuplicationConfig,
) -> BTreeMap<SourceSet, Duplication> {
    let mut by_source_set = BTreeMap::new();
    for source_set in SourceSet::ALL {
        let parts: Vec<Duplication> = lang_source_sets
            .iter()
            .map(|sets| sets.get(source_set))
            .filter(|model| !model.files.is_empty())
            .map(|model| crate::summary::measure_duplication(model, duplication_config))
            .collect();
        if !parts.is_empty() {
            by_source_set.insert(source_set, Duplication::merge(parts));
        }
    }
    by_source_set
}

pub fn measure_duplication_by_source_set(
    languages: &[CodeModel],
    duplication_config: &DuplicationConfig,
) -> BTreeMap<SourceSet, Duplication> {
    let lang_source_sets: Vec<SourceSets> = languages
        .iter()
        .filter(|model| !model.files.is_empty())
        .cloned()
        .map(CodeModel::into_source_sets)
        .collect();
    measure_per_language_duplication(&lang_source_sets, duplication_config)
}

pub fn measure_import_cycles_by_source_set(
    languages: &[CodeModel],
) -> BTreeMap<SourceSet, ImportCycles> {
    let source_sets = build_filtered_source_sets(languages, model_has_imports);
    let mut by_source_set = BTreeMap::new();
    for source_set in SourceSet::ALL {
        let model = source_sets.get(source_set);
        if !model.files.is_empty() {
            by_source_set.insert(source_set, ImportCycles::measure(model));
        }
    }
    by_source_set
}

#[derive(Clone, Copy, Default)]
struct PrecomputedProductionMetrics<'a> {
    orphan_files: Option<&'a OrphanFiles>,
    unused_exports: Option<&'a UnusedExports>,
    unused_members: Option<&'a UnusedMembers>,
    export_hygiene: Option<&'a ExportHygiene>,
}

fn measure_source_set(
    source_set: SourceSet,
    models: SectionModels<'_>,
    options: &CommitMeasurementOptions<'_>,
    precomputed: PrecomputedProductionMetrics<'_>,
    precomputed_duplication: Option<Duplication>,
    precomputed_import_cycles: Option<ImportCycles>,
) -> Result<SourceSetMeasurement, MetricPluginError> {
    let applicable_boundaries = options
        .boundaries
        .filter(|config| models.import_model.is_some() && config.applies_to_source_set(source_set));
    SourceSetMeasurement::of(
        source_set,
        models,
        applicable_boundaries,
        options,
        precomputed,
        precomputed_duplication,
        precomputed_import_cycles,
    )
}
