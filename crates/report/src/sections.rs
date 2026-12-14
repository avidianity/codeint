use std::collections::BTreeMap;

use codeint_model::Metric;
use serde::{Deserialize, Deserializer, Serialize};

use crate::baseline::{Baselined, BudgetedRatio};
use crate::dependencies::{
    CatalogOverrideRow, ImportedDependencyRow, UnlistedBinaryRow, UnusedDependencyRow,
    UnusedOptionalDependencyRow,
};
use crate::findings::{
    BoundaryFindingRow, ClientServerBoundaryFindingRow, CloneFamilyFinding, CloneGroupFinding,
    CognitiveComplexityFinding, CrapFindingRow, ErodedFunctionFinding, ExportHygieneRow,
    ExternalMetricFinding, FlaggedLineRow, HazardLineRow, ImportCycleFinding,
    MutationGapFindingRow, OrphanFileRow, OversizedFileRow, OversizedFunctionRow,
    PackageCycleFinding, PolicyFindingRow, TestGapFindingRow, ThresholdOverrideRow,
    UnresolvedImportFindingRow, UnresolvedImportRow, UnusedExportRow, UnusedMemberRow,
};
use crate::render::{
    Decimal, FindingKind, Findings, PerSourceSet, ReferenceRangeEntry, ReferenceRangeScope,
};

pub(crate) type SourceSetSections = PerSourceSet<SourceSetSection>;
pub(crate) type PackageFunctionSize = PackageFileSize;

pub(crate) fn default_metric_version() -> u32 {
    1
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub(crate) struct PackageFunctionSizeMetric {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) function_size: Option<PackageFunctionSize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) client_server_boundaries: Option<PackageClientServerBoundaries>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct PackageClientServerBoundaries {
    pub(crate) ratio: Decimal,
    pub(crate) violating_files: usize,
    pub(crate) files: usize,
}

impl Default for MetricRatioHeader {
    fn default() -> MetricRatioHeader {
        MetricRatioHeader {
            ratio: Decimal(0.0),
            metric_version: default_metric_version(),
        }
    }
}

crate_structs! {
    #[derive(Debug, Serialize, Deserialize)]
    struct MeasuredSection {
        files: usize,
        source_lines: u64,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        framework_profiles: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reference_range_note: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        import_metrics_note: Option<String>,
        source_sets: SourceSetSections,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        test_gap_note: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mutation_gap_note: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        crap_note: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dependencies: Option<DependenciesSection>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        threshold_overrides: Vec<ThresholdOverrideRow>,
    }
}

impl MeasuredSection {
    pub(crate) fn populate_external_metric_names(&mut self) {
        for slot in self.source_sets.iter_mut() {
            for (key, metric) in &mut slot.external_metrics {
                if metric.name.is_empty() {
                    metric.name = key.clone();
                }
            }
        }
    }
}

crate_structs! {
    #[derive(Debug, Serialize, Deserialize)]
    struct DependenciesSection {
        unused_dependencies: UnusedDependenciesSection,
        unlisted_dependencies: UnlistedDependenciesSection,
        dev_in_production_dependencies: DevInProductionDependenciesSection,
        type_only_dependencies: TypeOnlyDependenciesSection,
        test_only_dependencies: TestOnlyDependenciesSection,
        unused_optional_dependencies: UnusedOptionalDependenciesSection,
        #[serde(default)]
        dependency_catalogs_and_overrides: DependencyCatalogsAndOverridesSection,
        #[serde(default)]
        unlisted_binaries: UnlistedBinariesSection,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct MetricRatioHeader {
        ratio: Decimal,
        #[serde(default = "default_metric_version")]
        metric_version: u32,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct UnusedDependenciesSection {
        #[serde(flatten)]
        header: MetricRatioHeader,
        unused: usize,
        declared: usize,
        #[serde(flatten)]
        findings: Findings<UnusedDependencyRow>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct UnlistedDependenciesSection {
        #[serde(flatten)]
        header: MetricRatioHeader,
        unlisted: usize,
        imported: usize,
        #[serde(flatten)]
        findings: Findings<ImportedDependencyRow>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct DevInProductionDependenciesSection {
        #[serde(flatten)]
        header: MetricRatioHeader,
        dev_in_production: usize,
        production_imported: usize,
        #[serde(flatten)]
        findings: Findings<ImportedDependencyRow>,
    }

    #[derive(Debug, Default, Serialize, Deserialize)]
    struct DependencyCatalogsAndOverridesSection {
        #[serde(flatten)]
        header: MetricRatioHeader,
        issues: usize,
        entries: usize,
        #[serde(flatten)]
        findings: Findings<CatalogOverrideRow>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct TypeOnlyDependenciesSection {
        #[serde(flatten)]
        header: MetricRatioHeader,
        type_only: usize,
        runtime_declared: usize,
        #[serde(flatten)]
        findings: Findings<ImportedDependencyRow>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct TestOnlyDependenciesSection {
        #[serde(flatten)]
        header: MetricRatioHeader,
        test_only: usize,
        runtime_declared: usize,
        #[serde(flatten)]
        findings: Findings<ImportedDependencyRow>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct UnusedOptionalDependenciesSection {
        #[serde(flatten)]
        header: MetricRatioHeader,
        unused_optional: usize,
        optional_declared: usize,
        #[serde(flatten)]
        findings: Findings<UnusedOptionalDependencyRow>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct UnlistedBinariesSection {
        #[serde(flatten)]
        header: MetricRatioHeader,
        unlisted: usize,
        checked: usize,
        #[serde(flatten)]
        findings: Findings<UnlistedBinaryRow>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct SourceSetSection {
        files: usize,
        source_lines: u64,
        erosion: MetricSection<ErosionTotals, ErodedFunctionFinding>,
        cognitive_complexity: MetricSection<CognitiveComplexityTotals, CognitiveComplexityFinding>,
        duplication: DuplicationSection,
        verbosity: MetricSection<VerbosityTotals, FlaggedLineRow>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        import_cycles: Option<ImportCyclesSection>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        boundaries: Option<BoundariesSection>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        orphan_files: Option<OrphanFilesSection>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unresolved_imports: Option<UnresolvedImportsMetricSection>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unused_exports: Option<UnusedExportsSection>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unused_members: Option<UnusedMembersSection>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        export_hygiene: Option<ExportHygieneSection>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        test_gap: Option<TestGapSection>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mutation_gap: Option<MutationGapSection>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        crap: Option<CrapSection>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        file_size: Option<FileSizeSection>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        function_size: Option<FunctionSizeSection>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        package_cycles: Option<PackageCyclesSection>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        client_server_boundaries: Option<ClientServerBoundariesSection>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        hazards: Option<HazardsSection>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        policies: Option<PoliciesSection>,
        #[serde(default, flatten)]
        external_metrics: BTreeMap<String, ExternalMetricSection>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        packages: Vec<PackageSection>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct HazardsSection {
        #[serde(flatten)]
        header: MetricRatioHeader,
        hazard_lines: u64,
        source_lines: u64,
        #[serde(flatten)]
        findings: Findings<HazardLineRow>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct TestGapSection {
        #[serde(flatten)]
        header: MetricRatioHeader,
        untested_function_mass: Decimal,
        total_function_mass: Decimal,
        measured_functions: usize,
        #[serde(flatten)]
        findings: Findings<TestGapFindingRow>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct MutationGapSection {
        #[serde(flatten)]
        header: MetricRatioHeader,
        surviving_mutants: u64,
        killed_mutants: u64,
        total_mutants: u64,
        measured_functions: usize,
        #[serde(flatten)]
        findings: Findings<MutationGapFindingRow>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct CrapSection {
        #[serde(flatten)]
        header: MetricRatioHeader,
        max_crap: Decimal,
        crap_function_mass: Decimal,
        total_function_mass: Decimal,
        measured_functions: usize,
        #[serde(flatten)]
        findings: Findings<CrapFindingRow>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct FileSizeSection {
        #[serde(flatten)]
        header: MetricRatioHeader,
        max_source_lines: u32,
        excess_lines: u64,
        source_lines: u64,
        #[serde(flatten)]
        findings: Findings<OversizedFileRow>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct FunctionSizeSection {
        #[serde(flatten)]
        header: MetricRatioHeader,
        source_lines: u64,
        excess_lines: u64,
        max_source_lines: u32,
        #[serde(flatten)]
        findings: Findings<OversizedFunctionRow>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct PackageCyclesSection {
        #[serde(flatten)]
        header: MetricRatioHeader,
        packages_in_package_cycles: usize,
        packages: usize,
        #[serde(flatten)]
        findings: Findings<PackageCycleFinding>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct ClientServerBoundariesSection {
        #[serde(flatten)]
        header: MetricRatioHeader,
        violating_files: usize,
        files: usize,
        #[serde(flatten)]
        findings: Findings<ClientServerBoundaryFindingRow>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct OrphanFilesSection {
        #[serde(flatten)]
        header: MetricRatioHeader,
        orphan_files: usize,
        evaluated_files: usize,
        entry_points: usize,
        unreferenced: usize,
        test_only: usize,
        #[serde(flatten)]
        findings: Findings<OrphanFileRow>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct UnusedExportsSection {
        #[serde(flatten)]
        header: MetricRatioHeader,
        unused_exports: usize,
        evaluated_exports: usize,
        values: usize,
        types: usize,
        #[serde(flatten)]
        findings: Findings<UnusedExportRow>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct UnusedMembersSection {
        #[serde(flatten)]
        header: MetricRatioHeader,
        unused_members: usize,
        evaluated_members: usize,
        enum_members: usize,
        class_members: usize,
        #[serde(flatten)]
        findings: Findings<UnusedMemberRow>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct ExportHygieneSection {
        #[serde(flatten)]
        header: MetricRatioHeader,
        export_hygiene_findings: usize,
        evaluated_exports: usize,
        duplicate_exports: usize,
        duplicate_export_aliases: usize,
        private_type_leaks: usize,
        test_only_exports: usize,
        #[serde(flatten)]
        findings: Findings<ExportHygieneRow>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct BoundariesSection {
        #[serde(flatten)]
        header: MetricRatioHeader,
        resolved_imports: usize,
        #[serde(flatten)]
        findings: Findings<BoundaryFindingRow>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct UnresolvedImportsMetricSection {
        #[serde(flatten)]
        header: MetricRatioHeader,
        unresolved_imports: usize,
        runtime_imports: usize,
        #[serde(flatten)]
        findings: Findings<UnresolvedImportFindingRow>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct PoliciesSection {
        #[serde(flatten)]
        header: MetricRatioHeader,
        policy_violations: usize,
        evaluated_files: usize,
        #[serde(flatten)]
        findings: Findings<PolicyFindingRow>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct MetricHeader {
        ratio: Decimal,
        #[serde(default = "default_metric_version")]
        metric_version: u32,
        reference_range: ReferenceRangeEntry,
    }
}

impl MetricRatioHeader {
    pub(crate) fn new(ratio: f64, metric: Metric) -> MetricRatioHeader {
        MetricRatioHeader {
            ratio: Decimal::rounded(ratio),
            metric_version: metric.version(),
        }
    }
}

impl MetricHeader {
    pub(crate) fn new(
        ratio: f64,
        ranges: &ReferenceRangeScope,
        key: &str,
        metric_version: u32,
    ) -> MetricHeader {
        MetricHeader {
            ratio: Decimal::rounded(ratio),
            metric_version,
            reference_range: ranges.entry(key, metric_version),
        }
    }
}

crate_structs! {
    #[derive(Debug, Serialize, Deserialize)]
    struct ExternalMetricSection {
        #[serde(skip)]
        name: String,
        #[serde(skip)]
        description: String,
        #[serde(flatten)]
        header: MetricHeader,
        numerator: Decimal,
        denominator: Decimal,
        #[serde(flatten)]
        findings: Findings<ExternalMetricFinding>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct PackageSection {
        path: String,
        files: usize,
        source_lines: u64,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        framework_profiles: Vec<String>,
        erosion: PackageErosion,
        cognitive_complexity: PackageCognitiveComplexity,
        duplication: PackageDuplication,
        verbosity: PackageVerbosity,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        import_cycles: Option<PackageImportCycles>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        test_gap: Option<PackageTestGap>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mutation_gap: Option<PackageMutationGap>,
        #[serde(flatten)]
        crap_metric: PackageCrapMetric,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        file_size: Option<PackageFileSize>,
        #[serde(flatten)]
        function_size_metric: PackageFunctionSizeMetric,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        hazards: Option<PackageHazards>,
    }

    #[derive(Debug, Default, Serialize, Deserialize)]
    struct PackageCrapMetric {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        crap: Option<PackageCrap>,
    }
    #[derive(Debug, Serialize, Deserialize)]
    struct PackageFileSize {
        ratio: Decimal,
        excess_lines: u64,
        source_lines: u64,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct PackageHazards {
        ratio: Decimal,
        hazard_lines: u64,
        source_lines: u64,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct PackageTestGap {
        ratio: Decimal,
        untested_function_mass: Decimal,
        total_function_mass: Decimal,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct PackageMutationGap {
        ratio: Decimal,
        surviving_mutants: u64,
        killed_mutants: u64,
        total_mutants: u64,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct PackageCrap {
        total_function_mass: Decimal,
        crap_function_mass: Decimal,
        ratio: Decimal,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct PackageErosion {
        ratio: Decimal,
        eroded_function_mass: Decimal,
        total_function_mass: Decimal,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct PackageCognitiveComplexity {
        ratio: Decimal,
        complex_cognitive_complexity: u64,
        total_cognitive_complexity: u64,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct PackageDuplication {
        ratio: Decimal,
        clone_lines: u64,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct PackageVerbosity {
        ratio: Decimal,
        verbose_lines: u64,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct PackageImportCycles {
        ratio: Decimal,
        modules_in_import_cycles: usize,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct ErosionTotals {
        eroded_function_mass: Decimal,
        total_function_mass: Decimal,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct CognitiveComplexityTotals {
        complex_cognitive_complexity: u64,
        total_cognitive_complexity: u64,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct VerbosityTotals {
        verbose_lines: u64,
        flagged_lines: u64,
    }

    #[derive(Debug, Serialize)]
    struct DuplicationSection {
        #[serde(flatten)]
        header: MetricHeader,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        near_clones: Option<NearClonesSummary>,
        clone_lines: u64,
        #[serde(flatten)]
        clone_groups: Findings<CloneGroupFinding>,
        #[serde(flatten)]
        clone_families: Findings<CloneFamilyFinding>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        unlisted_clone_family_group_ids: Vec<String>,
        #[serde(skip)]
        non_baselined_finding_ids: Vec<String>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct ImportCyclesSection {
        #[serde(flatten)]
        header: MetricHeader,
        modules_in_import_cycles: usize,
        modules: usize,
        #[serde(flatten)]
        findings: Findings<ImportCycleFinding>,
        unresolved_imports: UnresolvedImportsSection,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct UnresolvedImportsSection {
        count: usize,
        #[serde(flatten)]
        imports: Findings<UnresolvedImportRow>,
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(bound(deserialize = "Totals: Deserialize<'de>, Finding: FindingKind + Deserialize<'de>"))]
pub(crate) struct MetricSection<Totals, Finding: FindingKind> {
    #[serde(flatten)]
    pub(crate) header: MetricHeader,
    #[serde(flatten)]
    pub(crate) totals: Totals,
    #[serde(flatten)]
    pub(crate) findings: Findings<Finding>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct NearClonesSummary {
    pub(crate) min_similarity: f64,
}

pub(crate) struct SourceSetMetricSummary<'a> {
    pub(crate) key: &'a str,
    pub(crate) label: &'a str,
    pub(crate) ratio: Decimal,
    pub(crate) metric_version: u32,
    pub(crate) reference_range: Option<&'a ReferenceRangeEntry>,
    pub(crate) budgeted_ratio: BudgetedRatio,
    pub(crate) baselined_hidden: usize,
    pub(crate) suppressed_count: usize,
}

pub(crate) struct DependencyMetricSummary {
    pub(crate) key: &'static str,
    pub(crate) label: &'static str,
    pub(crate) ratio: Decimal,
    pub(crate) metric_version: u32,
    pub(crate) numerator: usize,
    pub(crate) denominator: usize,
    pub(crate) budgeted_ratio: BudgetedRatio,
    pub(crate) baselined_hidden: usize,
    pub(crate) suppressed_count: usize,
}

impl SourceSetSection {
    pub(crate) fn metric_summaries(&self) -> Vec<SourceSetMetricSummary<'_>> {
        let mut summaries = vec![
            summary_with_reference(
                Metric::Erosion.key(),
                "Erosion",
                &self.erosion.header,
                &self.erosion.findings,
            ),
            summary_with_reference(
                Metric::CognitiveComplexity.key(),
                "Cognitive complexity",
                &self.cognitive_complexity.header,
                &self.cognitive_complexity.findings,
            ),
            summary_with_reference(
                Metric::Duplication.key(),
                "Duplication",
                &self.duplication.header,
                &self.duplication.clone_groups,
            ),
            summary_with_reference(
                Metric::Verbosity.key(),
                "Verbosity",
                &self.verbosity.header,
                &self.verbosity.findings,
            ),
        ];
        macro_rules! push_opt {
            ($field:expr, $metric:expr, $label:expr, ref) => {
                if let Some(item) = &$field {
                    summaries.push(summary_with_reference(
                        $metric.key(),
                        $label,
                        &item.header,
                        &item.findings,
                    ));
                }
            };
            ($field:expr, $metric:expr, $label:expr) => {
                if let Some(item) = &$field {
                    summaries.push(summary_without_reference(
                        $metric.key(),
                        $label,
                        &item.header,
                        &item.findings,
                    ));
                }
            };
        }
        push_opt!(
            self.import_cycles,
            Metric::ImportCycles,
            "Import cycles",
            ref
        );
        push_opt!(self.boundaries, Metric::Boundaries, "Boundaries");
        push_opt!(self.orphan_files, Metric::OrphanFiles, "Orphan files");
        push_opt!(
            self.unresolved_imports,
            Metric::UnresolvedImports,
            "Unresolved imports"
        );
        push_opt!(self.unused_exports, Metric::UnusedExports, "Unused exports");
        push_opt!(self.unused_members, Metric::UnusedMembers, "Unused members");
        push_opt!(self.export_hygiene, Metric::ExportHygiene, "Export hygiene");
        push_opt!(self.test_gap, Metric::TestGap, "Test gap");
        push_opt!(self.mutation_gap, Metric::MutationGap, "Mutation gap");
        push_opt!(self.crap, Metric::Crap, "CRAP");
        push_opt!(self.file_size, Metric::FileSize, "File size");
        push_opt!(self.function_size, Metric::FunctionSize, "Function size");
        push_opt!(self.package_cycles, Metric::PackageCycles, "Package cycles");
        push_opt!(
            self.client_server_boundaries,
            Metric::ClientServerBoundaries,
            "Client-server boundaries"
        );
        push_opt!(self.hazards, Metric::Hazards, "Hazards");
        push_opt!(self.policies, Metric::Policies, "Policies");
        for (key, item) in &self.external_metrics {
            summaries.push(summary_with_reference(
                key.as_str(),
                item.name.as_str(),
                &item.header,
                &item.findings,
            ));
        }
        summaries
    }
}

fn metric_summary<'a, T>(
    key: &'a str,
    label: &'a str,
    ratio: Decimal,
    metric_version: u32,
    reference_range: Option<&'a ReferenceRangeEntry>,
    findings: &Findings<T>,
) -> SourceSetMetricSummary<'a> {
    SourceSetMetricSummary {
        key,
        label,
        ratio,
        metric_version,
        reference_range,
        budgeted_ratio: findings.budgeted(ratio),
        baselined_hidden: findings.baselined.hidden,
        suppressed_count: findings.suppressed,
    }
}

fn summary_with_reference<'a, T>(
    key: &'a str,
    label: &'a str,
    header: &'a MetricHeader,
    findings: &Findings<T>,
) -> SourceSetMetricSummary<'a> {
    metric_summary(
        key,
        label,
        header.ratio,
        header.metric_version,
        Some(&header.reference_range),
        findings,
    )
}

fn summary_without_reference<'a, T>(
    key: &'a str,
    label: &'a str,
    header: &MetricRatioHeader,
    findings: &Findings<T>,
) -> SourceSetMetricSummary<'a> {
    metric_summary(
        key,
        label,
        header.ratio,
        header.metric_version,
        None,
        findings,
    )
}

impl Default for UnlistedBinariesSection {
    fn default() -> UnlistedBinariesSection {
        UnlistedBinariesSection {
            header: MetricRatioHeader::new(0.0, Metric::UnlistedBinaries),
            unlisted: 0,
            checked: 0,
            findings: Findings::listing(Vec::new(), 0),
        }
    }
}

impl DependenciesSection {
    pub(crate) fn metric_summaries(&self) -> [DependencyMetricSummary; 8] {
        [
            DependencyMetricSummary {
                key: Metric::UnusedDependencies.key(),
                label: "Unused dependencies",
                ratio: self.unused_dependencies.header.ratio,
                metric_version: self.unused_dependencies.header.metric_version,
                numerator: self.unused_dependencies.unused,
                denominator: self.unused_dependencies.declared,
                budgeted_ratio: self
                    .unused_dependencies
                    .findings
                    .budgeted(self.unused_dependencies.header.ratio),
                baselined_hidden: self.unused_dependencies.findings.baselined.hidden,
                suppressed_count: self.unused_dependencies.findings.suppressed,
            },
            DependencyMetricSummary {
                key: Metric::UnlistedDependencies.key(),
                label: "Unlisted dependencies",
                ratio: self.unlisted_dependencies.header.ratio,
                metric_version: self.unlisted_dependencies.header.metric_version,
                numerator: self.unlisted_dependencies.unlisted,
                denominator: self.unlisted_dependencies.imported,
                budgeted_ratio: self
                    .unlisted_dependencies
                    .findings
                    .budgeted(self.unlisted_dependencies.header.ratio),
                baselined_hidden: self.unlisted_dependencies.findings.baselined.hidden,
                suppressed_count: self.unlisted_dependencies.findings.suppressed,
            },
            DependencyMetricSummary {
                key: Metric::DevInProductionDependencies.key(),
                label: "Dev dependencies in production",
                ratio: self.dev_in_production_dependencies.header.ratio,
                metric_version: self.dev_in_production_dependencies.header.metric_version,
                numerator: self.dev_in_production_dependencies.dev_in_production,
                denominator: self.dev_in_production_dependencies.production_imported,
                budgeted_ratio: self
                    .dev_in_production_dependencies
                    .findings
                    .budgeted(self.dev_in_production_dependencies.header.ratio),
                baselined_hidden: self
                    .dev_in_production_dependencies
                    .findings
                    .baselined
                    .hidden,
                suppressed_count: self.dev_in_production_dependencies.findings.suppressed,
            },
            DependencyMetricSummary {
                key: Metric::TypeOnlyDependencies.key(),
                label: "Type-only dependencies",
                ratio: self.type_only_dependencies.header.ratio,
                metric_version: self.type_only_dependencies.header.metric_version,
                numerator: self.type_only_dependencies.type_only,
                denominator: self.type_only_dependencies.runtime_declared,
                budgeted_ratio: self
                    .type_only_dependencies
                    .findings
                    .budgeted(self.type_only_dependencies.header.ratio),
                baselined_hidden: self.type_only_dependencies.findings.baselined.hidden,
                suppressed_count: self.type_only_dependencies.findings.suppressed,
            },
            DependencyMetricSummary {
                key: Metric::TestOnlyDependencies.key(),
                label: "Test-only dependencies",
                ratio: self.test_only_dependencies.header.ratio,
                metric_version: self.test_only_dependencies.header.metric_version,
                numerator: self.test_only_dependencies.test_only,
                denominator: self.test_only_dependencies.runtime_declared,
                budgeted_ratio: self
                    .test_only_dependencies
                    .findings
                    .budgeted(self.test_only_dependencies.header.ratio),
                baselined_hidden: self.test_only_dependencies.findings.baselined.hidden,
                suppressed_count: self.test_only_dependencies.findings.suppressed,
            },
            DependencyMetricSummary {
                key: Metric::UnusedOptionalDependencies.key(),
                label: "Unused optional dependencies",
                ratio: self.unused_optional_dependencies.header.ratio,
                metric_version: self.unused_optional_dependencies.header.metric_version,
                numerator: self.unused_optional_dependencies.unused_optional,
                denominator: self.unused_optional_dependencies.optional_declared,
                budgeted_ratio: self
                    .unused_optional_dependencies
                    .findings
                    .budgeted(self.unused_optional_dependencies.header.ratio),
                baselined_hidden: self.unused_optional_dependencies.findings.baselined.hidden,
                suppressed_count: self.unused_optional_dependencies.findings.suppressed,
            },
            DependencyMetricSummary {
                key: Metric::DependencyCatalogsAndOverrides.key(),
                label: "Dependency catalogs and overrides",
                ratio: self.dependency_catalogs_and_overrides.header.ratio,
                metric_version: self.dependency_catalogs_and_overrides.header.metric_version,
                numerator: self.dependency_catalogs_and_overrides.issues,
                denominator: self.dependency_catalogs_and_overrides.entries,
                budgeted_ratio: self
                    .dependency_catalogs_and_overrides
                    .findings
                    .budgeted(self.dependency_catalogs_and_overrides.header.ratio),
                baselined_hidden: self
                    .dependency_catalogs_and_overrides
                    .findings
                    .baselined
                    .hidden,
                suppressed_count: self.dependency_catalogs_and_overrides.findings.suppressed,
            },
            DependencyMetricSummary {
                key: Metric::UnlistedBinaries.key(),
                label: "Unlisted binaries",
                ratio: self.unlisted_binaries.header.ratio,
                metric_version: self.unlisted_binaries.header.metric_version,
                numerator: self.unlisted_binaries.unlisted,
                denominator: self.unlisted_binaries.checked,
                budgeted_ratio: self
                    .unlisted_binaries
                    .findings
                    .budgeted(self.unlisted_binaries.header.ratio),
                baselined_hidden: self.unlisted_binaries.findings.baselined.hidden,
                suppressed_count: self.unlisted_binaries.findings.suppressed,
            },
        ]
    }
}

impl_ratchet_metrics_source!(SourceSetSection => ratio, DependenciesSection => ratio);

impl<'de> Deserialize<'de> for DuplicationSection {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct RawDuplicationSection {
            ratio: Decimal,
            #[serde(default = "default_metric_version")]
            metric_version: u32,
            reference_range: ReferenceRangeEntry,
            #[serde(default)]
            near_clones: Option<NearClonesSummary>,
            clone_lines: u64,
            clone_groups: Vec<CloneGroupFinding>,
            #[serde(default)]
            findings_left_out: usize,
            #[serde(default)]
            baselined_findings: usize,
            #[serde(default)]
            suppressed_findings: usize,
            #[serde(default)]
            clone_families: Vec<CloneFamilyFinding>,
            #[serde(default)]
            clone_families_left_out: usize,
            #[serde(default)]
            unlisted_clone_family_group_ids: Vec<String>,
        }

        let raw = RawDuplicationSection::deserialize(deserializer)?;
        Ok(DuplicationSection {
            header: MetricHeader {
                ratio: raw.ratio,
                metric_version: raw.metric_version,
                reference_range: raw.reference_range,
            },
            near_clones: raw.near_clones,
            clone_lines: raw.clone_lines,
            clone_groups: Findings {
                baselined: Baselined {
                    hidden: raw.baselined_findings,
                    retained_share: None,
                },
                suppressed: raw.suppressed_findings,
                ..Findings::listing(raw.clone_groups, raw.findings_left_out)
            },
            clone_families: Findings::listing(raw.clone_families, raw.clone_families_left_out),
            unlisted_clone_family_group_ids: raw.unlisted_clone_family_group_ids,
            non_baselined_finding_ids: Vec::new(),
        })
    }
}
