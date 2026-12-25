#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use codeint_config::{
    Baseline, Boundaries as BoundariesConfig, Budgets, ClientServerBoundariesConfig,
    DependenciesConfig, DuplicationConfig, FileSizeConfig, FindingsShown, FunctionSizeConfig,
    LanguageBudgets, MeasuredBaselineMetric, MeasuredRatchetMetric, Ratchet,
    RatchetVersionMismatch, ReportFormat, SuppressionsConfig, ThresholdOverrides,
    UnresolvedImportsConfig, UnusedExportsConfig, UnusedMembersConfig,
};
use codeint_metrics::{
    DependencyHygiene, Duplication, ExportHygiene, OrphanFiles, Policies, UnusedExports,
    UnusedExportsPolicy, UnusedMembers, UnusedMembersPolicy,
};
use codeint_model::{
    CodeModel, Metric, MetricPlugin, MetricPluginError, ReferenceRanges, RepoPath, SourceSet,
};
use serde::{Deserialize, Serialize};

macro_rules! for_optional_source_set_metrics {
    ($callback:ident) => {
        $callback!(
            import_cycles: ImportCycleFinding,
            boundaries: BoundaryFindingRow,
            orphan_files: OrphanFileRow,
            unresolved_imports: UnresolvedImportFindingRow,
            unused_exports: UnusedExportRow,
            unused_members: UnusedMemberRow,
            export_hygiene: ExportHygieneRow,
            file_size: OversizedFileRow,
            function_size: OversizedFunctionRow,
            hazards: HazardLineRow,
            policies: PolicyFindingRow,
        );
    };
}

macro_rules! listed_dependencies_from {
    ($deps:expr, $branch:ident) => {
        match $deps {
            Some(deps) => crate::sarif::ListedDependencies::from_slices(
                &deps.unused_dependencies.$branch.listed,
                [
                    &deps.unlisted_dependencies.$branch.listed,
                    &deps.dev_in_production_dependencies.$branch.listed,
                    &deps.type_only_dependencies.$branch.listed,
                    &deps.test_only_dependencies.$branch.listed,
                ],
                &deps.unused_optional_dependencies.$branch.listed,
                &deps.dependency_catalogs_and_overrides.$branch.listed,
                &deps.unlisted_binaries.$branch.listed,
            ),
            None => crate::sarif::ListedDependencies::EMPTY,
        }
    };
}

macro_rules! crate_structs {
    (
        $(
            $(#[$meta:meta])*
            struct $name:ident {
                $(
                    $(#[$field_meta:meta])*
                    $field:ident: $ty:ty,
                )*
            }
        )*
    ) => {
        $(
            $(#[$meta])*
            pub(crate) struct $name {
                $(
                    $(#[$field_meta])*
                    pub(crate) $field: $ty,
                )*
            }
        )*
    };
    (
        @finding
        $(
            $(#[$meta:meta])*
            struct $name:ident {
                $(
                    $(#[$field_meta:meta])*
                    $field:ident: $ty:ty,
                )*
            }
        )*
    ) => {
        $(
            crate_structs! {
                $(#[$meta])*
                struct $name {
                    id: String,
                    $(
                        $(#[$field_meta])*
                        $field: $ty,
                    )*
                    #[serde(default, skip_serializing_if = "Vec::is_empty")]
                    owners: Vec<String>,
                    #[serde(default)]
                    actions: Vec<String>,
                    #[serde(default)]
                    auto_fixable: bool,
                    #[serde(skip)]
                    anchor: Option<codeint_config::FindingAnchor>,
                }
            }
        )*
    };
    (
        @function_finding
        $(
            $(#[$meta:meta])*
            struct $name:ident {
                $(
                    $(#[$field_meta:meta])*
                    $field:ident: $ty:ty,
                )*
            }
        )*
    ) => {
        $(
            crate_structs! {
                @finding
                $(#[$meta])*
                struct $name {
                    path: String,
                    line: u32,
                    end_line: u32,
                    #[serde(default, skip_serializing_if = "Option::is_none")]
                    name: Option<String>,
                    $(
                        $(#[$field_meta])*
                        $field: $ty,
                    )*
                }
            }
        )*
    };
    (
        @finding_opt_strings
        $(#[$meta:meta])*
        struct $name:ident {
            required { $($req:ident: $req_ty:ty,)* }
            optional { $($opt:ident,)* }
        }
    ) => {
        crate_structs! {
            @finding
            $(#[$meta])*
            struct $name {
                $($req: $req_ty,)*
                $(
                    #[serde(default, skip_serializing_if = "Option::is_none")]
                    $opt: Option<String>,
                )*
            }
        }
    };
}

macro_rules! impl_ratchet_metrics_source {
    ($($ty:ty => $ratio:ident),* $(,)?) => {
        $(
            impl crate::ratchet::RatchetMetricsSource for $ty {
                fn push_ratchet_metrics(
                    &self,
                    source_set: Option<codeint_model::SourceSet>,
                    out: &mut Vec<codeint_config::MeasuredRatchetMetric>,
                ) {
                    crate::ratchet::push_ratchet_entries(
                        out,
                        source_set,
                        self.metric_summaries()
                            .into_iter()
                            .map(|s| (s.key, s.$ratio.0, s.metric_version)),
                    );
                }
            }
        )*
    };
}

mod agent;
mod baseline;
mod baseline_listing;
mod baseline_rows;
mod check_run;
mod churn;
mod clone_line_anchors;
mod codeclimate;
mod config;
mod coupling;
mod dependencies;
mod diff;
mod doctor;
mod finding_actions;
mod findings;
mod guard;
#[cfg(test)]
mod hazards_tests;
mod impact;
mod lsp;
mod markdown;
mod measurement;
mod ownership;
mod plugin_test;
mod ratchet;
mod remediation;
mod render;
mod report_schema;
mod sarif;
mod saved;
mod schema;
mod sections;
mod state_check;
mod summary;
mod suppressions;
#[cfg(test)]
mod tests;
mod text;
mod trace;
mod trend;

pub use agent::{
    AgentHookEntry, AgentInstallAction, AgentInstallEntry, AgentInstallReport,
    AgentInstructionsEntry, AgentStatusEntry, AgentStatusReport, AgentUninstallReport,
};
pub use baseline_listing::render_baseline_update;
pub use check_run::{
    CheckRunAnnotation, CheckRunAnnotationLevel, CheckRunConclusion, CheckRunLineRange,
    CheckRunOutput, CheckRunPlan, CheckRunRequest, CheckRunRequestOptions, CheckRunStatus,
    CreateCheckRunBody, UpdateCheckRunBody,
};
pub use churn::{ChurnHistoryInput, ChurnReport};
pub use codeint_metrics::{ExportTraceError, TraceError};
pub use config::ConfigReport;
pub use coupling::{CouplingHistoryInput, CouplingReport};
pub use diff::{
    BaseCommit, BaseDiffEdits, BaseFileEdits, DiffCheckFinding, DiffCheckRuleChanges,
    DiffChecksSection, DiffReport, DiffReportOptions, EditedLineRange, Head, HeadCommit,
    NewFileBudgetFailure, ReviewedTestRemovals,
};
pub use doctor::{DoctorCheck, DoctorReport, DoctorStatus, DoctorSummary};
pub use findings::{FileDiagnosticEntry, HazardLineRow, ScopeSummaryEntry};
pub use guard::{GuardAllowedTarget, GuardDeniedTarget, GuardExternalImports, GuardReport};
pub use impact::{ChangedBase, ImpactReport};
pub use lsp::{LspFinding, LspSeverity, LspSuppressionTarget};
pub use measurement::{
    CommitMeasurement, CommitMeasurementOptions, measure_duplication_by_source_set,
    measure_import_cycles_by_source_set,
};
pub use ownership::OwnershipOptions;
pub use plugin_test::{PluginTestCheck, PluginTestReport, PluginTestStatus, PluginTestSummary};
pub use ratchet::{RATCHET_PACKAGE_SKIPPED_NOTE, RatchetFailure, RatchetUpdateReport};
pub use remediation::ExplainReport;
pub use render::{ReportError, render_toon};
pub use report_schema::{
    ReportSchemaKind, all_report_schemas, report_schema, schema_for, validate_json_against_schema,
    validate_report_json,
};
pub use saved::{SavedReport, SavedReportError};
pub use schema::{ExitCodeSchema, LanguageSchema, McpToolSchema, MetricSchema, SchemaReport};
pub use state_check::{
    STATE_CHECK_SCHEMA_VERSION, StateCheckBase, StateCheckHead, StateCheckReport,
};
pub use suppressions::{
    ReportSuppressions, StaleSuppressionRow, StaleSuppressionStatus, SuppressionEntryRow,
};
pub use trace::{ExportTraceReport, TraceMultiFileImport, TraceReport};
pub use trend::{TrendPoint, TrendReport};

pub(crate) use baseline::{BudgetedRatio, ReportBaseline};
pub(crate) use dependencies::{
    CatalogOverrideRow, ImportedDependencyRow, UnlistedBinaryRow, UnusedDependencyRow,
    UnusedOptionalDependencyRow,
};
pub(crate) use findings::{
    BoundaryFindingRow, ClientServerBoundaryFindingRow, CloneFamilyFinding, CloneGroupFinding,
    CloneLocation, CognitiveComplexityFinding, CrapFindingRow, DivergedCloneSiblingFinding,
    ErodedFunctionFinding, ExportHygieneRow, ExternalMetricFinding, FlaggedLineRow,
    ImportCycleFinding, MutationGapFindingRow, OrphanFileRow, OversizedFileRow,
    OversizedFunctionRow, PackageCycleFinding, PolicyFindingRow, SkippedEntry, TestGapFindingRow,
    ThresholdOverrideRow, UnresolvedImportFindingRow, UnresolvedImportRow, UnusedExportRow,
    UnusedMemberRow, clustered_clone_group_ids, unlisted_clone_family_group_ids,
};
pub(crate) use render::{
    Decimal, FindingKind, Findings, MUTATION_GAP_DIFF_NOTE, MUTATION_GAP_TREND_NOTE, PerSourceSet,
    ReferenceRangeEntry, ReferenceRangeScope, TEST_GAP_DIFF_NOTE, TEST_GAP_TREND_NOTE,
    format_unmatched_coverage_note, format_unmatched_mutation_note, render_json,
    render_text_report,
};
pub(crate) use sections::{
    DependenciesSection, HazardsSection, ImportCyclesSection, MeasuredSection, PackageSection,
    SourceSetSection, SourceSetSections,
};
pub(crate) use summary::{Measured, MeasuredSectionModels, SectionModels, SectionOptions};

#[derive(Debug, Serialize, Deserialize)]
pub struct Report {
    #[serde(flatten)]
    measured: MeasuredSection,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    coverage_unmatched_note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ratchet_note: Option<String>,
    #[serde(skip)]
    show_all: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    manifest_warnings: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    baseline: Option<ReportBaseline>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    suppressions: Option<ReportSuppressions>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    languages: BTreeMap<String, MeasuredSection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    skipped: Vec<SkippedEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mutation_unmatched_note: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    file_diagnostics: Vec<FileDiagnosticEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    scope_summaries: Vec<ScopeSummaryEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    declaration_only: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    submodules: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    over_budget: Vec<BudgetFailure>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    over_ratchet: Vec<RatchetFailure>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    next_steps: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct BudgetFailure {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source_set: Option<String>,
    metric: String,
    ratio: Decimal,
    budget: f64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    non_baselined: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    finding_ids: Vec<String>,
}

impl std::fmt::Display for BudgetFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        const FINDING_ID_LIMIT: usize = 10;
        let scope = if self.non_baselined {
            "the non-baselined"
        } else {
            "the"
        };
        let language = self
            .language
            .as_deref()
            .map(|language| format!(" {language}"))
            .unwrap_or_default();
        let source_set = self
            .source_set
            .as_deref()
            .map(|source_set| format!(" {source_set}"))
            .unwrap_or_default();
        write!(
            formatter,
            "{scope}{language}{source_set} {} ratio {} is over its Budget {}",
            self.metric, self.ratio.0, self.budget
        )?;
        if !self.finding_ids.is_empty() {
            let shown = self.finding_ids.len().min(FINDING_ID_LIMIT);
            write!(
                formatter,
                " (Finding IDs {}",
                self.finding_ids[..shown].join(", ")
            )?;
            let remaining = self.finding_ids.len() - shown;
            if remaining > 0 {
                write!(formatter, ", and {remaining} more")?;
            }
            write!(formatter, ")")?;
        }
        Ok(())
    }
}

impl BudgetFailure {
    fn exceeding(
        language: Option<&str>,
        source_set: Option<SourceSet>,
        metric: &str,
        measured: BudgetedRatio,
        budget: codeint_config::Budget,
    ) -> Option<BudgetFailure> {
        (!budget.admits(measured.ratio)).then(|| BudgetFailure {
            language: language.map(str::to_owned),
            source_set: source_set.map(|source_set| source_set.key().to_owned()),
            metric: metric.to_owned(),
            ratio: Decimal(measured.ratio),
            budget: budget.ratio(),
            non_baselined: measured.non_baselined,
            finding_ids: Vec::new(),
        })
    }
}

fn over_budget_with<'a, R: Into<BudgetedRatio>>(
    language: Option<&str>,
    lookup: impl Fn(SourceSet, &str) -> Option<codeint_config::Budget>,
    displayed_ratios: impl Iterator<Item = (SourceSet, &'a str, R)>,
) -> Vec<BudgetFailure> {
    displayed_ratios
        .filter_map(|(source_set, metric, ratio)| {
            let budget = lookup(source_set, metric)?;
            BudgetFailure::exceeding(language, Some(source_set), metric, ratio.into(), budget)
        })
        .collect()
}

pub(crate) fn over_budget<'a, R: Into<BudgetedRatio>>(
    budgets: &Budgets,
    displayed_ratios: impl Iterator<Item = (SourceSet, &'a str, R)>,
) -> Vec<BudgetFailure> {
    over_budget_with(
        None,
        |source_set, metric| budgets.budget_for_key(source_set, metric),
        displayed_ratios,
    )
}

pub(crate) fn over_language_budget<'a, R: Into<BudgetedRatio>>(
    language: &str,
    budgets: &LanguageBudgets,
    displayed_ratios: impl Iterator<Item = (SourceSet, &'a str, R)>,
) -> Vec<BudgetFailure> {
    over_budget_with(
        Some(language),
        |source_set, metric| budgets.budget_for_key(source_set, metric),
        displayed_ratios,
    )
}

pub(crate) fn dependency_over_budget(
    budgets: &Budgets,
    ratios: [(Metric, BudgetedRatio); 8],
) -> Vec<BudgetFailure> {
    dependency_over_budget_with(None, |key| budgets.dependency_budget(key), ratios)
}

pub(crate) fn language_dependency_over_budget(
    language: &str,
    budgets: &LanguageBudgets,
    ratios: [(Metric, BudgetedRatio); 8],
) -> Vec<BudgetFailure> {
    dependency_over_budget_with(Some(language), |key| budgets.dependency_budget(key), ratios)
}

fn dependency_over_budget_with(
    language: Option<&str>,
    lookup: impl Fn(&str) -> Option<codeint_config::Budget>,
    ratios: [(Metric, BudgetedRatio); 8],
) -> Vec<BudgetFailure> {
    ratios
        .into_iter()
        .filter_map(|(metric, ratio)| {
            let budget = lookup(metric.key())?;
            BudgetFailure::exceeding(language, None, metric.key(), ratio, budget)
        })
        .collect()
}

impl DependenciesSection {
    fn budgeted_ratios(&self) -> [(Metric, BudgetedRatio); 8] {
        let [
            unused,
            unlisted,
            dev_in_production,
            type_only,
            test_only,
            unused_optional,
            catalogs_and_overrides,
            unlisted_binaries,
        ] = self.metric_summaries();
        [
            (Metric::UnusedDependencies, unused.budgeted_ratio),
            (Metric::UnlistedDependencies, unlisted.budgeted_ratio),
            (
                Metric::DevInProductionDependencies,
                dev_in_production.budgeted_ratio,
            ),
            (Metric::TypeOnlyDependencies, type_only.budgeted_ratio),
            (Metric::TestOnlyDependencies, test_only.budgeted_ratio),
            (
                Metric::UnusedOptionalDependencies,
                unused_optional.budgeted_ratio,
            ),
            (
                Metric::DependencyCatalogsAndOverrides,
                catalogs_and_overrides.budgeted_ratio,
            ),
            (Metric::UnlistedBinaries, unlisted_binaries.budgeted_ratio),
        ]
    }

    fn over_budget(&self, budgets: &Budgets) -> Vec<BudgetFailure> {
        dependency_over_budget(budgets, self.budgeted_ratios())
    }

    fn over_language_budget(
        &self,
        language: &str,
        budgets: &LanguageBudgets,
    ) -> Vec<BudgetFailure> {
        language_dependency_over_budget(language, budgets, self.budgeted_ratios())
    }
}

impl SourceSetSections {
    fn over_budget(&self, budgets: &Budgets) -> Vec<BudgetFailure> {
        self.over_budget_with(None, |source_set, key| {
            budgets.budget_for_key(source_set, key)
        })
    }

    fn over_language_budget(
        &self,
        language: &str,
        budgets: &LanguageBudgets,
    ) -> Vec<BudgetFailure> {
        self.over_budget_with(Some(language), |source_set, key| {
            budgets.budget_for_key(source_set, key)
        })
    }

    fn over_budget_with(
        &self,
        language: Option<&str>,
        lookup: impl Fn(SourceSet, &str) -> Option<codeint_config::Budget>,
    ) -> Vec<BudgetFailure> {
        let lookup = &lookup;
        self.iter()
            .flat_map(|(source_set, section)| {
                section
                    .metric_summaries()
                    .into_iter()
                    .filter_map(move |summary| {
                        let budget = lookup(source_set, summary.key)?;
                        let mut failure = BudgetFailure::exceeding(
                            language,
                            Some(source_set),
                            summary.key,
                            summary.budgeted_ratio,
                            budget,
                        )?;
                        if summary.key == Metric::Duplication.key() {
                            failure
                                .finding_ids
                                .clone_from(&section.duplication.non_baselined_finding_ids);
                        }
                        Some(failure)
                    })
            })
            .collect()
    }
}

pub struct MeasuredLanguage {
    pub plugin: String,
    pub model: CodeModel,
    pub reference_ranges: ReferenceRanges,
    pub reference_range_note: Option<String>,
    pub has_imports: bool,
    pub framework_profiles: Vec<String>,
    pub framework_profiles_by_package: BTreeMap<String, Vec<String>>,
}

impl MeasuredLanguage {
    pub fn new(
        plugin: impl Into<String>,
        model: CodeModel,
        reference_ranges: ReferenceRanges,
        has_imports: bool,
    ) -> MeasuredLanguage {
        MeasuredLanguage {
            plugin: plugin.into(),
            model,
            reference_ranges,
            reference_range_note: None,
            has_imports,
            framework_profiles: Vec::new(),
            framework_profiles_by_package: BTreeMap::new(),
        }
    }
}

pub fn combine_reference_range_notes<'a>(
    notes: impl IntoIterator<Item = &'a str>,
) -> Option<String> {
    let unique: BTreeSet<&str> = notes.into_iter().filter(|note| !note.is_empty()).collect();
    (!unique.is_empty()).then(|| unique.into_iter().collect::<Vec<_>>().join("; "))
}

pub struct ReportOptions<'a> {
    pub findings: FindingsShown,
    pub budgets: &'a Budgets,
    pub metric_plugins: &'a [&'a dyn MetricPlugin],
    pub boundaries: Option<&'a BoundariesConfig>,
    pub dependencies: Option<&'a DependenciesConfig>,
    pub unresolved_imports: Option<&'a UnresolvedImportsConfig>,
    pub dependency_hygiene: Option<&'a DependencyHygiene>,
    pub dependency_hygiene_by_language: Option<&'a BTreeMap<String, DependencyHygiene>>,
    pub duplication: DuplicationConfig,
    pub file_size: FileSizeConfig,
    pub function_size: FunctionSizeConfig,
    pub client_server_boundaries: Option<&'a ClientServerBoundariesConfig>,
    pub crap: codeint_config::CrapConfig,
    pub threshold_overrides: Option<&'a ThresholdOverrides>,
    pub orphan_files: Option<&'a OrphanFiles>,
    pub orphan_files_by_language: Option<&'a BTreeMap<String, OrphanFiles>>,
    pub policies: Option<&'a BTreeMap<SourceSet, Policies>>,
    pub policies_by_language: Option<&'a BTreeMap<String, BTreeMap<SourceSet, Policies>>>,
    pub unused_exports: Option<&'a UnusedExports>,
    pub unused_exports_by_language: Option<&'a BTreeMap<String, UnusedExports>>,
    pub export_hygiene: Option<&'a ExportHygiene>,
    pub export_hygiene_by_language: Option<&'a BTreeMap<String, ExportHygiene>>,
    pub ownership: OwnershipOptions<'a>,
    pub coverage_reports_named: bool,
    pub unmatched_coverage_paths: &'a [String],
    pub mutation_reports_named: bool,
    pub unmatched_mutation_paths: &'a [String],
    pub baseline: Option<&'a Baseline>,
    pub retain_clone_line_anchors: bool,
    pub unused_members: Option<&'a UnusedMembers>,
    pub unused_members_by_language: Option<&'a BTreeMap<String, UnusedMembers>>,
    pub extras: ReportExtras,
}

impl<'a> ReportOptions<'a> {
    pub fn new(findings: FindingsShown, budgets: &'a Budgets) -> ReportOptions<'a> {
        ReportOptions {
            findings,
            budgets,
            metric_plugins: &[],
            boundaries: None,
            dependencies: None,
            unresolved_imports: None,
            dependency_hygiene: None,
            dependency_hygiene_by_language: None,
            duplication: DuplicationConfig::default(),
            file_size: FileSizeConfig::default(),
            function_size: FunctionSizeConfig::default(),
            client_server_boundaries: None,
            crap: codeint_config::CrapConfig::default(),
            threshold_overrides: None,
            orphan_files: None,
            orphan_files_by_language: None,
            policies: None,
            policies_by_language: None,
            unused_exports: None,
            unused_exports_by_language: None,
            unused_members: None,
            unused_members_by_language: None,
            export_hygiene: None,
            export_hygiene_by_language: None,
            ownership: OwnershipOptions::default(),
            coverage_reports_named: false,
            unmatched_coverage_paths: &[],
            mutation_reports_named: false,
            unmatched_mutation_paths: &[],
            baseline: None,
            retain_clone_line_anchors: true,
            extras: ReportExtras::default(),
        }
    }
}

pub struct ConfigUnusedExportsPolicy<'a>(pub &'a UnusedExportsConfig);

impl UnusedExportsPolicy for ConfigUnusedExportsPolicy<'_> {
    fn keep_tag(&self, tags: &[String]) -> Option<String> {
        self.0.has_keep_tag(tags)
    }

    fn is_ignored(&self, path: &RepoPath, export_name: &str) -> bool {
        self.0.is_ignored(path.as_str(), export_name)
    }

    fn ignore_exports_used_in_file(&self) -> bool {
        self.0.ignore_exports_used_in_file()
    }

    fn is_public_package(&self, package_root: &str) -> bool {
        self.0.is_public_package(package_root)
    }
}

pub struct ConfigUnusedMembersPolicy<'a> {
    pub members: &'a UnusedMembersConfig,
    pub exports: &'a UnusedExportsConfig,
    pub active_profiles: &'a dyn Fn(&str) -> Vec<String>,
}

impl UnusedMembersPolicy for ConfigUnusedMembersPolicy<'_> {
    fn ignore_decorators(&self) -> bool {
        self.members.ignore_decorators()
    }

    fn keep_tag(&self, tags: &[String]) -> Option<String> {
        self.members.has_keep_tag(tags)
    }

    fn is_ignored(&self, path: &RepoPath, owner: &str, member: &str) -> bool {
        self.members.is_ignored(path.as_str(), owner, member)
    }

    fn is_used_class_member(
        &self,
        extends: Option<&str>,
        implements: &[String],
        member: &str,
    ) -> bool {
        self.members
            .is_used_class_member(extends, implements, member)
    }

    fn is_public_package(&self, package_root: &str) -> bool {
        self.exports.is_public_package(package_root)
    }

    fn active_framework_profiles(&self, package_root: &str) -> Vec<String> {
        (self.active_profiles)(package_root)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReportExtras {
    pub disabled_hazard_rules: BTreeSet<String>,
    pub file_diagnostics: Vec<FileDiagnosticEntry>,
    pub scope_summaries: Vec<ScopeSummaryEntry>,
    pub manifest_warnings: Vec<String>,
    pub suppressions: SuppressionsConfig,
}

impl ReportExtras {
    pub fn with_suppressions(mut self, suppressions: SuppressionsConfig) -> ReportExtras {
        self.suppressions = suppressions;
        self
    }

    pub fn with_manifest_warnings(mut self, warnings: Vec<String>) -> ReportExtras {
        self.manifest_warnings = warnings;
        self
    }

    pub fn with_disabled_hazard_rules(mut self, rules: BTreeSet<String>) -> ReportExtras {
        self.disabled_hazard_rules = rules;
        self
    }

    pub fn with_file_diagnostics(
        mut self,
        file_diagnostics: Vec<FileDiagnosticEntry>,
    ) -> ReportExtras {
        self.file_diagnostics = file_diagnostics;
        self
    }

    pub fn with_scope_summaries(mut self, scope_summaries: Vec<ScopeSummaryEntry>) -> ReportExtras {
        self.scope_summaries = scope_summaries;
        self
    }
}

impl Report {
    pub fn manifest_warnings(&self) -> &[String] {
        &self.manifest_warnings
    }

    pub fn suppressions(&self) -> Option<&ReportSuppressions> {
        self.suppressions.as_ref()
    }

    pub fn summarize(
        languages: Vec<MeasuredLanguage>,
        submodules: Vec<RepoPath>,
        findings: FindingsShown,
        budgets: &Budgets,
    ) -> Report {
        Report::summarize_with_options(languages, submodules, ReportOptions::new(findings, budgets))
            .expect("built-in metrics cannot fail")
    }

    pub fn summarize_with_options(
        languages: Vec<MeasuredLanguage>,
        submodules: Vec<RepoPath>,
        options: ReportOptions<'_>,
    ) -> Result<Report, MetricPluginError> {
        let extras = options.extras;
        let measured_total_hygiene;
        let total_hygiene = match options.dependency_hygiene {
            Some(precomputed) => precomputed,
            None => {
                measured_total_hygiene = measure_combined_hygiene(&languages, options.dependencies);
                &measured_total_hygiene
            }
        };
        let (measured, unmeasured): (Vec<MeasuredLanguage>, Vec<MeasuredLanguage>) = languages
            .into_iter()
            .partition(|language| !language.model.files.is_empty());
        let only_language = (measured.len() == 1).then(|| measured[0].plugin.clone());
        let top_has_imports =
            measured.is_empty() || measured.iter().any(|language| language.has_imports);
        let top_has_hazard_rules = measured
            .iter()
            .any(|language| model_has_hazard_rules(&language.model));
        let top_framework_profiles = collect_framework_profiles(&measured);
        let top_framework_profiles_by_package = collect_framework_profiles_by_package(&measured);
        let top_reference_range_note = collect_reference_range_note(&measured);
        let section_options = SectionOptions {
            findings: options.findings,
            metric_plugins: options.metric_plugins,
            boundaries: options.boundaries,
            unresolved_imports: options.unresolved_imports,
            duplication: &options.duplication,
            file_size: options.file_size,
            function_size: options.function_size,
            client_server_boundaries: options.client_server_boundaries,
            crap: options.crap,
            threshold_overrides: options.threshold_overrides,
            orphan_files: options.orphan_files,
            policies: options.policies,
            unused_exports: options.unused_exports,
            unused_members: options.unused_members,
            export_hygiene: options.export_hygiene,
            ownership: options.ownership,
            has_imports: top_has_imports,
            has_hazard_rules: top_has_hazard_rules,
            disabled_hazard_rules: &extras.disabled_hazard_rules,
            coverage_reports_named: options.coverage_reports_named,
            mutation_reports_named: options.mutation_reports_named,
            per_language_section: false,
            framework_profiles: &top_framework_profiles,
            framework_profiles_by_package: &top_framework_profiles_by_package,
            reference_range_note: top_reference_range_note.as_deref(),
            baseline: options.baseline,
            retain_clone_line_anchors: options.retain_clone_line_anchors,
            suppressions: extras.suppressions,
        };
        let (total_ranges, sections_per_language, precomputed_duplication) =
            build_per_language_sections(
                &measured,
                PerLanguagePrecomputed {
                    dependency_hygiene: options.dependency_hygiene_by_language,
                    orphan_files: options.orphan_files_by_language,
                    policies: options.policies_by_language,
                    unused_exports: options.unused_exports_by_language,
                    unused_members: options.unused_members_by_language,
                    export_hygiene: options.export_hygiene_by_language,
                },
                options.dependencies,
                section_options,
            )?;
        let import_bearing_model = collect_import_bearing_model(&measured, top_has_imports);
        let coverage_bearing_model = collect_coverage_bearing_model(&measured);
        let mutation_bearing_model = collect_mutation_bearing_model(&measured);
        let hazards_bearing_model = collect_hazards_bearing_model(&measured, top_has_hazard_rules);
        let model = CodeModel::merge(
            measured
                .into_iter()
                .chain(unmeasured)
                .map(|language| language.model),
        );
        let skipped = model.skipped.iter().map(SkippedEntry::from).collect();
        let declaration_only = model
            .declaration_only
            .iter()
            .map(RepoPath::to_string)
            .collect();
        let (measured, _, suppressions) = MeasuredSection::new(
            MeasuredSectionModels {
                model,
                import_model: import_bearing_model,
                coverage_model: coverage_bearing_model,
                mutation_model: mutation_bearing_model,
                hazards_model: hazards_bearing_model,
            },
            total_hygiene,
            &total_ranges,
            section_options,
            precomputed_duplication,
        )?;
        let mut failures = measured.source_sets.over_budget(options.budgets);
        if let Some(dependencies) = &measured.dependencies {
            failures.extend(dependencies.over_budget(options.budgets));
        }
        collect_language_budget_failures(
            options.budgets,
            &measured,
            &sections_per_language,
            only_language.as_deref(),
            &mut failures,
        );
        let baseline = options
            .baseline
            .map(|_| ReportBaseline::new(measured.hidden_by_baseline()));
        let next_steps = check_next_steps(&measured, &failures, &[], baseline.is_some());
        Ok(Report {
            baseline,
            suppressions,
            over_budget: failures,
            over_ratchet: Vec::new(),
            next_steps,
            skipped,
            file_diagnostics: extras.file_diagnostics,
            scope_summaries: extras.scope_summaries,
            declaration_only,
            submodules: submodules.iter().map(RepoPath::to_string).collect(),
            measured,
            coverage_unmatched_note: format_unmatched_coverage_note(
                options.unmatched_coverage_paths,
            ),
            mutation_unmatched_note: format_unmatched_mutation_note(
                options.unmatched_mutation_paths,
            ),
            ratchet_note: None,
            manifest_warnings: extras.manifest_warnings,
            languages: sections_per_language,
            show_all: options.findings == FindingsShown::All,
        })
    }

    pub fn has_production_test_gap(&self) -> bool {
        self.measured
            .source_sets
            .production()
            .is_some_and(|section| section.test_gap.is_some())
    }

    pub fn has_production_mutation_gap(&self) -> bool {
        self.measured
            .source_sets
            .production()
            .is_some_and(|section| section.mutation_gap.is_some())
    }

    pub fn has_production_crap(&self) -> bool {
        self.measured
            .source_sets
            .production()
            .is_some_and(|section| section.crap.is_some())
    }

    fn has_language_production_metric(
        &self,
        language: &str,
        present: impl Fn(&SourceSetSection) -> bool,
    ) -> Option<bool> {
        if let Some(section) = self.languages.get(language) {
            return section.source_sets.production().map(present);
        }
        if self.languages.is_empty() {
            return self.measured.source_sets.production().map(present);
        }
        None
    }

    pub fn has_language_production_test_gap(&self, language: &str) -> Option<bool> {
        self.has_language_production_metric(language, |prod| prod.test_gap.is_some())
    }

    pub fn has_language_production_mutation_gap(&self, language: &str) -> Option<bool> {
        self.has_language_production_metric(language, |prod| prod.mutation_gap.is_some())
    }

    pub fn has_language_production_crap(&self, language: &str) -> Option<bool> {
        self.has_language_production_metric(language, |prod| prod.crap.is_some())
    }

    pub(crate) fn populate_external_metric_names(&mut self) {
        self.measured.populate_external_metric_names();
        for section in self.languages.values_mut() {
            section.populate_external_metric_names();
        }
    }

    pub fn over_budget(&self) -> &[BudgetFailure] {
        &self.over_budget
    }

    pub fn over_ratchet(&self) -> &[RatchetFailure] {
        &self.over_ratchet
    }

    pub fn failure_messages(&self) -> Vec<String> {
        self.over_budget
            .iter()
            .map(ToString::to_string)
            .chain(self.over_ratchet.iter().map(ToString::to_string))
            .collect()
    }

    pub fn set_ratchet_note(&mut self, note: impl Into<String>) {
        self.ratchet_note = Some(note.into());
    }

    pub fn baseline_metrics(&self) -> Vec<MeasuredBaselineMetric> {
        self.measured.baseline_metrics()
    }

    pub fn ratchet_metrics(&self) -> Vec<MeasuredRatchetMetric> {
        ratchet::collect_ratchet_metrics(
            &self.measured.source_sets,
            self.measured.dependencies.as_ref(),
        )
    }

    pub fn apply_ratchet(&mut self, ratchet: &Ratchet) -> Result<(), Vec<RatchetVersionMismatch>> {
        self.over_ratchet = ratchet::evaluate_ratchet(ratchet, &self.ratchet_metrics())?;
        self.next_steps = check_next_steps(
            &self.measured,
            &self.over_budget,
            &self.over_ratchet,
            self.baseline.is_some(),
        );
        Ok(())
    }

    pub(crate) fn set_show_all(&mut self, show_all: bool) {
        self.show_all = show_all;
    }

    pub fn render(&self, format: ReportFormat) -> Result<String, ReportError> {
        match format {
            ReportFormat::Toon => render_toon(self),
            ReportFormat::Text => Ok(text::render_check(self)),
            ReportFormat::Json => render_json(self),
            ReportFormat::Sarif => serde_json::to_string_pretty(&sarif::SarifLog::new(self))
                .map_err(ReportError::Sarif),
            ReportFormat::Markdown => Ok(markdown::render(self)),
            ReportFormat::Codeclimate => codeclimate::render_check(self),
        }
    }
}

fn collect_language_budget_failures(
    budgets: &Budgets,
    measured: &MeasuredSection,
    sections_per_language: &BTreeMap<String, MeasuredSection>,
    only_language: Option<&str>,
    failures: &mut Vec<BudgetFailure>,
) {
    if !budgets.has_language_budgets() {
        return;
    }
    if !sections_per_language.is_empty() {
        for (language, section) in sections_per_language {
            if let Some(lang_budgets) = budgets.language_budgets(language) {
                failures.extend(
                    section
                        .source_sets
                        .over_language_budget(language, lang_budgets),
                );
                if let Some(dependencies) = &section.dependencies {
                    failures.extend(dependencies.over_language_budget(language, lang_budgets));
                }
            }
        }
        return;
    }
    if let Some(language) = only_language
        && let Some(lang_budgets) = budgets.language_budgets(language)
    {
        failures.extend(
            measured
                .source_sets
                .over_language_budget(language, lang_budgets),
        );
        if let Some(dependencies) = &measured.dependencies {
            failures.extend(dependencies.over_language_budget(language, lang_budgets));
        }
    }
}

fn measure_combined_hygiene(
    languages: &[MeasuredLanguage],
    dependencies: Option<&DependenciesConfig>,
) -> DependencyHygiene {
    let empty_ignored = BTreeSet::new();
    DependencyHygiene::merge(
        languages
            .iter()
            .filter(|language| {
                language.has_imports
                    && dependencies
                        .is_none_or(|deps| deps.is_enabled_for_language(&language.plugin))
            })
            .map(|language| {
                let ignored_binaries =
                    dependencies.map_or(&empty_ignored, DependenciesConfig::ignored_binaries);
                match dependencies {
                    Some(deps) => {
                        let ignored = deps.ignored_for_language(&language.plugin);
                        DependencyHygiene::measure_with_ignored_binaries(
                            &language.model,
                            &ignored,
                            ignored_binaries,
                        )
                    }
                    None => DependencyHygiene::measure_with_ignored_binaries(
                        &language.model,
                        &empty_ignored,
                        ignored_binaries,
                    ),
                }
            }),
    )
}

fn collect_filtered_model(
    measured: &[MeasuredLanguage],
    predicate: impl Fn(&MeasuredLanguage) -> bool,
) -> Option<CodeModel> {
    let mut selected = Vec::new();
    for language in measured {
        if predicate(language) {
            selected.push(language);
        }
    }
    if selected.is_empty() || selected.len() == measured.len() {
        return None;
    }
    Some(CodeModel::merge(
        selected.into_iter().map(|language| language.model.clone()),
    ))
}

fn collect_coverage_bearing_model(measured: &[MeasuredLanguage]) -> Option<CodeModel> {
    collect_filtered_model(measured, |language| {
        language
            .model
            .languages
            .iter()
            .any(|facts| facts.has_coverage)
    })
}

fn collect_mutation_bearing_model(measured: &[MeasuredLanguage]) -> Option<CodeModel> {
    collect_filtered_model(measured, |language| {
        !language.model.function_mutations.is_empty()
    })
}

pub(crate) fn model_has_hazard_rules(model: &CodeModel) -> bool {
    model.languages.iter().any(|facts| facts.has_hazard_rules)
}

fn collect_hazards_bearing_model(
    measured: &[MeasuredLanguage],
    any_has_hazard_rules: bool,
) -> Option<CodeModel> {
    let all_measured_have_hazard_rules = measured
        .iter()
        .all(|language| model_has_hazard_rules(&language.model));
    (any_has_hazard_rules && !all_measured_have_hazard_rules).then(|| {
        CodeModel::merge(
            measured
                .iter()
                .filter(|language| model_has_hazard_rules(&language.model))
                .map(|language| language.model.clone()),
        )
    })
}

fn collect_import_bearing_model(
    measured: &[MeasuredLanguage],
    top_has_imports: bool,
) -> Option<CodeModel> {
    let all_measured_have_imports = measured.iter().all(|language| language.has_imports);
    (top_has_imports && !all_measured_have_imports).then(|| {
        CodeModel::merge(
            measured
                .iter()
                .filter(|language| language.has_imports)
                .map(|language| language.model.clone()),
        )
    })
}

fn collect_framework_profiles(measured: &[MeasuredLanguage]) -> Vec<String> {
    let mut profiles = BTreeSet::new();
    for language in measured {
        profiles.extend(language.framework_profiles.iter().cloned());
    }
    profiles.into_iter().collect()
}

fn collect_reference_range_note(measured: &[MeasuredLanguage]) -> Option<String> {
    combine_reference_range_notes(
        measured
            .iter()
            .filter_map(|language| language.reference_range_note.as_deref()),
    )
}

fn collect_framework_profiles_by_package(
    measured: &[MeasuredLanguage],
) -> BTreeMap<String, Vec<String>> {
    let mut by_package: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for language in measured {
        for (package, profiles) in &language.framework_profiles_by_package {
            by_package
                .entry(package.clone())
                .or_default()
                .extend(profiles.iter().cloned());
        }
    }
    by_package
        .into_iter()
        .filter(|(_, profiles)| !profiles.is_empty())
        .map(|(package, profiles)| (package, profiles.into_iter().collect()))
        .collect()
}

type PerLanguageSections = (
    ReferenceRangeScope,
    BTreeMap<String, MeasuredSection>,
    Option<BTreeMap<SourceSet, Duplication>>,
);

#[derive(Clone, Copy)]
struct PerLanguagePrecomputed<'a> {
    dependency_hygiene: Option<&'a BTreeMap<String, DependencyHygiene>>,
    orphan_files: Option<&'a BTreeMap<String, OrphanFiles>>,
    policies: Option<&'a BTreeMap<String, BTreeMap<SourceSet, Policies>>>,
    unused_exports: Option<&'a BTreeMap<String, UnusedExports>>,
    unused_members: Option<&'a BTreeMap<String, UnusedMembers>>,
    export_hygiene: Option<&'a BTreeMap<String, ExportHygiene>>,
}

fn build_per_language_sections(
    measured: &[MeasuredLanguage],
    precomputed: PerLanguagePrecomputed<'_>,
    dependencies: Option<&DependenciesConfig>,
    section_options: SectionOptions<'_>,
) -> Result<PerLanguageSections, MetricPluginError> {
    match measured {
        [] => Ok((
            ReferenceRangeScope::OneLanguage(ReferenceRanges::default()),
            BTreeMap::new(),
            None,
        )),
        [only] => Ok((
            ReferenceRangeScope::OneLanguage(only.reference_ranges.clone()),
            BTreeMap::new(),
            None,
        )),
        _ => {
            let mut per_language = BTreeMap::new();
            let mut duplication_parts: BTreeMap<SourceSet, Vec<Duplication>> = BTreeMap::new();
            for language in measured {
                let (section, lang_duplication) = build_single_language_section(
                    language,
                    precomputed,
                    dependencies,
                    section_options,
                )?;
                per_language.insert(language.plugin.clone(), section);
                for (source_set, dup) in lang_duplication {
                    duplication_parts.entry(source_set).or_default().push(dup);
                }
            }
            let merged_duplication = duplication_parts
                .into_iter()
                .map(|(source_set, parts)| (source_set, Duplication::merge(parts)))
                .collect();
            Ok((
                ReferenceRangeScope::SeveralLanguages,
                per_language,
                Some(merged_duplication),
            ))
        }
    }
}

fn build_single_language_section(
    language: &MeasuredLanguage,
    precomputed: PerLanguagePrecomputed<'_>,
    dependencies: Option<&DependenciesConfig>,
    section_options: SectionOptions<'_>,
) -> Result<(MeasuredSection, BTreeMap<SourceSet, Duplication>), MetricPluginError> {
    let measured_language_hygiene;
    let enabled = language.has_imports
        && dependencies.is_none_or(|deps| deps.is_enabled_for_language(&language.plugin));
    let language_hygiene = if enabled {
        match precomputed
            .dependency_hygiene
            .and_then(|map| map.get(&language.plugin))
        {
            Some(precomputed_item) => precomputed_item,
            None => {
                let empty_ignored = BTreeSet::new();
                let ignored = dependencies
                    .map(|deps| deps.ignored_for_language(&language.plugin))
                    .unwrap_or_default();
                let ignored_binaries =
                    dependencies.map_or(&empty_ignored, DependenciesConfig::ignored_binaries);
                measured_language_hygiene = DependencyHygiene::measure_with_ignored_binaries(
                    &language.model,
                    &ignored,
                    ignored_binaries,
                );
                &measured_language_hygiene
            }
        }
    } else {
        measured_language_hygiene = DependencyHygiene::default();
        &measured_language_hygiene
    };
    let language_orphans = language
        .has_imports
        .then(|| {
            precomputed
                .orphan_files
                .and_then(|map| map.get(&language.plugin))
        })
        .flatten();
    let language_policies = precomputed
        .policies
        .and_then(|map| map.get(&language.plugin));
    let language_unused_exports = language
        .has_imports
        .then(|| {
            precomputed
                .unused_exports
                .and_then(|map| map.get(&language.plugin))
        })
        .flatten();
    let language_unused_members = language
        .has_imports
        .then(|| {
            precomputed
                .unused_members
                .and_then(|map| map.get(&language.plugin))
        })
        .flatten();
    let language_export_hygiene = language
        .has_imports
        .then(|| {
            precomputed
                .export_hygiene
                .and_then(|map| map.get(&language.plugin))
        })
        .flatten();
    let language_has_hazard_rules = model_has_hazard_rules(&language.model);
    let (section, duplication, _) = MeasuredSection::new(
        MeasuredSectionModels {
            model: language.model.clone(),
            import_model: None,
            coverage_model: None,
            mutation_model: None,
            hazards_model: None,
        },
        language_hygiene,
        &ReferenceRangeScope::OneLanguage(language.reference_ranges.clone()),
        SectionOptions {
            orphan_files: language_orphans,
            policies: language_policies,
            unused_exports: language_unused_exports,
            unused_members: language_unused_members,
            export_hygiene: language_export_hygiene,
            has_imports: language.has_imports,
            has_hazard_rules: language_has_hazard_rules,
            per_language_section: true,
            retain_clone_line_anchors: false,
            framework_profiles: &language.framework_profiles,
            framework_profiles_by_package: &language.framework_profiles_by_package,
            reference_range_note: language.reference_range_note.as_deref(),
            ..section_options
        },
        None,
    )?;
    Ok((section, duplication))
}

fn check_next_steps(
    measured: &MeasuredSection,
    over_budget: &[BudgetFailure],
    over_ratchet: &[RatchetFailure],
    has_baseline: bool,
) -> Vec<String> {
    let failing_metrics = over_budget
        .iter()
        .map(|failure| failure.metric.as_str())
        .chain(over_ratchet.iter().map(|failure| failure.metric.as_str()));
    let cycle_pair = remediation::first_import_cycle_pair(
        measured
            .source_sets
            .iter()
            .filter_map(|(_, section)| section.import_cycles.as_ref())
            .flat_map(|cycles| cycles.findings.listed.iter())
            .map(|cycle| cycle.modules.as_slice()),
    );
    let boundary_importer = measured
        .source_sets
        .iter()
        .filter_map(|(_, section)| section.boundaries.as_ref())
        .find_map(|boundaries| boundaries.findings.listed.first())
        .map(|finding| finding.importer.as_str());
    remediation::assemble_next_steps(
        failing_metrics,
        cycle_pair,
        boundary_importer,
        has_baseline && (!over_budget.is_empty() || !over_ratchet.is_empty()),
        !over_ratchet.is_empty(),
    )
}
