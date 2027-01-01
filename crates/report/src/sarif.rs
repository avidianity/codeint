use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde::Serialize;

use codeint_config::{AcceptedTestRemoval, DiffCheckRule};
use codeint_model::{Metric, SourceSet};

use crate::diff::{DiffCheckFinding, DiffChecksSection, Regression, ReviewedTestRemovals};
use crate::schema::built_in_metric_descriptor;
use crate::{
    BoundaryFindingRow, CatalogOverrideRow, ClientServerBoundaryFindingRow, CloneFamilyFinding,
    CloneGroupFinding, CloneLocation, CognitiveComplexityFinding, CrapFindingRow,
    DivergedCloneSiblingFinding, ErodedFunctionFinding, ExportHygieneRow, ExternalMetricFinding,
    FlaggedLineRow, HazardLineRow, ImportCycleFinding, ImportedDependencyRow,
    MutationGapFindingRow, NewFileBudgetFailure, OrphanFileRow, OversizedFileRow,
    OversizedFunctionRow, PackageCycleFinding, PolicyFindingRow, RatchetFailure, Report,
    ReportBaseline, ReportSuppressions, SourceSetSection, StaleSuppressionRow, TestGapFindingRow,
    ThresholdOverrideRow, UnlistedBinaryRow, UnresolvedImportFindingRow, UnusedDependencyRow,
    UnusedExportRow, UnusedMemberRow, UnusedOptionalDependencyRow,
};

#[cfg(test)]
mod tests;

const SARIF_SCHEMA: &str =
    "https://docs.oasis-open.org/sarif/sarif/v2.1.0/errata01/os/schemas/sarif-schema-2.1.0.json";
const SARIF_VERSION: &str = "2.1.0";
const SOURCE_ROOT: &str = "SRCROOT";

#[derive(Debug, Serialize)]
pub(crate) struct SarifLog {
    #[serde(rename = "$schema")]
    schema: &'static str,
    version: &'static str,
    runs: [Run; 1],
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Run {
    tool: Tool,
    original_uri_base_ids: OriginalUriBaseIds,
    results: Vec<SarifResult>,
    #[serde(skip_serializing_if = "Option::is_none")]
    properties: Option<RunProperties>,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct RunProperties {
    #[serde(flatten)]
    baseline: SarifBaselineProperties,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    new_file_budget_failures: Vec<SarifNewFileBudgetFailure>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    ratchet_failures: Vec<SarifRatchetFailure>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    per_file_regressions: Vec<SarifPerFileRegression>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    threshold_overrides: Vec<ThresholdOverrideRow>,
    #[serde(skip_serializing_if = "Option::is_none")]
    suppressed_findings: Option<usize>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    accepted_test_removals: Vec<AcceptedTestRemoval>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    unmatched_test_removals: Vec<AcceptedTestRemoval>,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct SarifBaselineProperties {
    #[serde(skip_serializing_if = "Option::is_none")]
    baseline_hidden_findings: Option<usize>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SarifPerFileRegression {
    #[serde(skip_serializing_if = "Option::is_none")]
    source_set: Option<String>,
    file: String,
    metric: String,
    rule: String,
    base: f64,
    head: f64,
    new_findings: usize,
    message: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SarifRatchetFailure {
    #[serde(skip_serializing_if = "Option::is_none")]
    source_set: Option<String>,
    metric: String,
    ratio: f64,
    ceiling: f64,
    message: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SarifNewFileBudgetFailure {
    source_set: String,
    metric: String,
    ratio: f64,
    budget: f64,
    files: usize,
    message: String,
}

#[derive(Debug, Serialize)]
struct Tool {
    driver: Driver,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Driver {
    name: &'static str,
    version: &'static str,
    information_uri: &'static str,
    rules: Vec<Rule>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Rule {
    id: String,
    name: String,
    short_description: Text,
    full_description: Text,
    help: Text,
}

#[derive(Debug, Serialize)]
struct OriginalUriBaseIds {
    #[serde(rename = "SRCROOT")]
    source_root: BaseIdDescription,
}

#[derive(Debug, Serialize)]
struct BaseIdDescription {
    description: Text,
}

#[derive(Debug, Serialize)]
struct Text {
    text: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SarifResult {
    rule_id: String,
    rule_index: usize,
    level: &'static str,
    message: Text,
    locations: [Location; 1],
    #[serde(skip_serializing_if = "Vec::is_empty")]
    related_locations: Vec<Location>,
    partial_fingerprints: PartialFingerprints,
    properties: ResultProperties,
    #[serde(skip)]
    category: ResultCategory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ResultCategory {
    Metric(Metric),
    Hazard,
    External,
}

enum FunctionMetricRule<'a> {
    Metric(Metric),
    Hazard(&'a str),
}

impl FunctionMetricRule<'_> {
    fn category(&self) -> ResultCategory {
        match self {
            FunctionMetricRule::Metric(metric) => ResultCategory::Metric(*metric),
            FunctionMetricRule::Hazard(_) => ResultCategory::Hazard,
        }
    }

    fn rule_id(&self) -> &str {
        match self {
            FunctionMetricRule::Metric(metric) => metric.key(),
            FunctionMetricRule::Hazard(rule) => rule,
        }
    }
}

pub(crate) struct SarifResultEntry<'a> {
    pub(crate) category: ResultCategory,
    pub(crate) rule_id: &'a str,
    pub(crate) message: &'a str,
    pub(crate) path: &'a str,
    pub(crate) start_line: u32,
    pub(crate) finding_id: &'a str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PartialFingerprints {
    codeint_finding_id: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ResultProperties {
    #[serde(skip_serializing_if = "Option::is_none")]
    source_set: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    package: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Location {
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<usize>,
    physical_location: PhysicalLocation,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PhysicalLocation {
    artifact_location: ArtifactLocation,
    region: Region,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ArtifactLocation {
    uri: String,
    uri_base_id: &'static str,
    #[serde(skip)]
    raw_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FindingLocation {
    pub(crate) path: String,
    pub(crate) start_line: u32,
    pub(crate) end_line: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SarifLevel {
    Note,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LocatedFinding {
    pub(crate) rule_id: String,
    pub(crate) level: SarifLevel,
    pub(crate) message: String,
    pub(crate) primary: FindingLocation,
    pub(crate) related: Vec<FindingLocation>,
}

pub(crate) struct SarifLspEntry<'a> {
    pub(crate) category: ResultCategory,
    pub(crate) rule_id: &'a str,
    pub(crate) rule_name: &'a str,
    pub(crate) rule_description: &'a str,
    pub(crate) rule_help: &'a str,
    pub(crate) level: SarifLevel,
    pub(crate) message: &'a str,
    pub(crate) primary: FindingLocation,
    pub(crate) related: Vec<FindingLocation>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Region {
    start_line: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    end_line: Option<u32>,
}

pub(crate) struct ListedExternalMetric<'findings> {
    pub(crate) key: &'findings str,
    pub(crate) name: &'findings str,
    pub(crate) description: &'findings str,
    pub(crate) findings: &'findings [ExternalMetricFinding],
}

#[derive(Default)]
pub(crate) struct ListedFindings<'findings> {
    pub(crate) eroded_functions: &'findings [ErodedFunctionFinding],
    pub(crate) cognitive_complexity: &'findings [CognitiveComplexityFinding],
    pub(crate) clone_groups: &'findings [CloneGroupFinding],
    pub(crate) clone_families: &'findings [CloneFamilyFinding],
    pub(crate) clustered_clone_group_ids: &'findings [String],
    pub(crate) diverged_clone_siblings: &'findings [DivergedCloneSiblingFinding],
    pub(crate) flagged_lines: &'findings [FlaggedLineRow],
    pub(crate) import_cycles: &'findings [ImportCycleFinding],
    pub(crate) boundaries: &'findings [BoundaryFindingRow],
    pub(crate) orphan_files: &'findings [OrphanFileRow],
    pub(crate) unresolved_imports: &'findings [UnresolvedImportFindingRow],
    pub(crate) unused_exports: &'findings [UnusedExportRow],
    pub(crate) unused_members: &'findings [UnusedMemberRow],
    pub(crate) export_hygiene: &'findings [ExportHygieneRow],
    pub(crate) file_size: &'findings [OversizedFileRow],
    pub(crate) function_size: &'findings [OversizedFunctionRow],
    pub(crate) package_cycles: &'findings [PackageCycleFinding],
    pub(crate) client_server_boundaries: &'findings [ClientServerBoundaryFindingRow],
    pub(crate) test_gap: &'findings [TestGapFindingRow],
    pub(crate) mutation_gap: &'findings [MutationGapFindingRow],
    pub(crate) crap: &'findings [CrapFindingRow],
    pub(crate) hazards: &'findings [HazardLineRow],
    pub(crate) policies: &'findings [PolicyFindingRow],
    pub(crate) external_metrics: Vec<ListedExternalMetric<'findings>>,
}

pub(crate) struct ListedDependencies<'findings> {
    pub(crate) unused: &'findings [UnusedDependencyRow],
    pub(crate) imported: [(Metric, &'findings [ImportedDependencyRow]); 4],
    pub(crate) unused_optional: &'findings [UnusedOptionalDependencyRow],
    pub(crate) catalogs_and_overrides: &'findings [CatalogOverrideRow],
    pub(crate) unlisted_binaries: &'findings [UnlistedBinaryRow],
}

impl ListedDependencies<'static> {
    pub(crate) const EMPTY: ListedDependencies<'static> = ListedDependencies {
        unused: &[],
        imported: [
            (Metric::UnlistedDependencies, &[]),
            (Metric::DevInProductionDependencies, &[]),
            (Metric::TypeOnlyDependencies, &[]),
            (Metric::TestOnlyDependencies, &[]),
        ],
        unused_optional: &[],
        catalogs_and_overrides: &[],
        unlisted_binaries: &[],
    };
}

impl<'findings> ListedDependencies<'findings> {
    pub(crate) fn from_slices(
        unused: &'findings [UnusedDependencyRow],
        imported: [&'findings [ImportedDependencyRow]; 4],
        unused_optional: &'findings [UnusedOptionalDependencyRow],
        catalogs_and_overrides: &'findings [CatalogOverrideRow],
        unlisted_binaries: &'findings [UnlistedBinaryRow],
    ) -> ListedDependencies<'findings> {
        let [unlisted, dev_in_production, type_only, test_only] = imported;
        ListedDependencies {
            unused,
            imported: [
                (Metric::UnlistedDependencies, unlisted),
                (Metric::DevInProductionDependencies, dev_in_production),
                (Metric::TypeOnlyDependencies, type_only),
                (Metric::TestOnlyDependencies, test_only),
            ],
            unused_optional,
            catalogs_and_overrides,
            unlisted_binaries,
        }
    }
}

impl SarifLog {
    pub(crate) fn new(report: &Report) -> SarifLog {
        let dependencies = listed_dependencies_from!(&report.measured.dependencies, findings);
        SarifLog::listing(
            report
                .measured
                .source_sets
                .iter()
                .map(|(source_set, section)| (source_set, ListedFindings::of_section(section))),
            dependencies,
        )
        .with_ratchet_failures(&report.over_ratchet)
        .with_baseline(report.baseline.as_ref())
        .with_threshold_overrides(&report.measured.threshold_overrides)
        .with_suppressions(report.suppressions.as_ref())
    }

    pub(crate) fn listing<'findings>(
        findings: impl Iterator<Item = (SourceSet, ListedFindings<'findings>)>,
        dependencies: ListedDependencies<'findings>,
    ) -> SarifLog {
        let collected: Vec<(SourceSet, ListedFindings<'findings>)> = findings.collect();
        let mut rules: Vec<Rule> = CORE_SARIF_RULES.map(descriptor).into();
        let boundaries_rule_index = collected
            .iter()
            .any(|(_, listed)| !listed.boundaries.is_empty())
            .then(|| push_rule(&mut rules, descriptor(Metric::Boundaries)));
        let orphan_files_rule_index = collected
            .iter()
            .any(|(_, listed)| !listed.orphan_files.is_empty())
            .then(|| push_rule(&mut rules, descriptor(Metric::OrphanFiles)));
        let unresolved_imports_rule_index = collected
            .iter()
            .any(|(_, listed)| !listed.unresolved_imports.is_empty())
            .then(|| push_rule(&mut rules, descriptor(Metric::UnresolvedImports)));
        let unused_exports_rule_index = collected
            .iter()
            .any(|(_, listed)| !listed.unused_exports.is_empty())
            .then(|| push_rule(&mut rules, descriptor(Metric::UnusedExports)));
        let unused_members_rule_index = collected
            .iter()
            .any(|(_, listed)| !listed.unused_members.is_empty())
            .then(|| push_rule(&mut rules, descriptor(Metric::UnusedMembers)));
        let export_hygiene_rule_index = collected
            .iter()
            .any(|(_, listed)| !listed.export_hygiene.is_empty())
            .then(|| push_rule(&mut rules, descriptor(Metric::ExportHygiene)));
        let test_gap_rule_index = collected
            .iter()
            .any(|(_, listed)| !listed.test_gap.is_empty())
            .then(|| push_rule(&mut rules, descriptor(Metric::TestGap)));
        let mutation_gap_rule_index = collected
            .iter()
            .any(|(_, listed)| !listed.mutation_gap.is_empty())
            .then(|| push_rule(&mut rules, descriptor(Metric::MutationGap)));
        let crap_rule_index = collected
            .iter()
            .any(|(_, listed)| !listed.crap.is_empty())
            .then(|| push_rule(&mut rules, descriptor(Metric::Crap)));
        let file_size_rule_index = collected
            .iter()
            .any(|(_, listed)| !listed.file_size.is_empty())
            .then(|| push_rule(&mut rules, descriptor(Metric::FileSize)));
        let function_size_rule_index = collected
            .iter()
            .any(|(_, listed)| !listed.function_size.is_empty())
            .then(|| push_rule(&mut rules, descriptor(Metric::FunctionSize)));
        let package_cycles_rule_index = collected
            .iter()
            .any(|(_, listed)| !listed.package_cycles.is_empty())
            .then(|| push_rule(&mut rules, descriptor(Metric::PackageCycles)));
        let client_server_boundaries_rule_index = collected
            .iter()
            .any(|(_, listed)| !listed.client_server_boundaries.is_empty())
            .then(|| push_rule(&mut rules, descriptor(Metric::ClientServerBoundaries)));
        let policies_rule_index = collected
            .iter()
            .any(|(_, listed)| !listed.policies.is_empty())
            .then(|| push_rule(&mut rules, descriptor(Metric::Policies)));
        let diverged_clone_siblings_rule_index = collected
            .iter()
            .any(|(_, listed)| !listed.diverged_clone_siblings.is_empty())
            .then(|| push_rule(&mut rules, diverged_clone_siblings_rule()));
        let dependency_rules = register_dependency_rules(&mut rules, &dependencies);
        let hazard_rule_indices = register_hazard_rules(&mut rules, &collected);
        let external_rule_indices = register_external_rules(&mut rules, &collected);
        let optional_rules = OptionalRuleIndices {
            boundaries: boundaries_rule_index,
            orphan_files: orphan_files_rule_index,
            unresolved_imports: unresolved_imports_rule_index,
            unused_exports: unused_exports_rule_index,
            unused_members: unused_members_rule_index,
            export_hygiene: export_hygiene_rule_index,
            test_gap: test_gap_rule_index,
            mutation_gap: mutation_gap_rule_index,
            crap: crap_rule_index,
            file_size: file_size_rule_index,
            function_size: function_size_rule_index,
            package_cycles: package_cycles_rule_index,
            client_server_boundaries: client_server_boundaries_rule_index,
            policies: policies_rule_index,
            diverged_clone_siblings: diverged_clone_siblings_rule_index,
            hazards: &hazard_rule_indices,
            external: &external_rule_indices,
        };
        let mut all_results: Vec<SarifResult> = collected
            .iter()
            .flat_map(|(source_set, listed)| results(*source_set, listed, &optional_rules))
            .collect();
        all_results.extend(dependency_results(&dependencies, &dependency_rules));
        SarifLog {
            schema: SARIF_SCHEMA,
            version: SARIF_VERSION,
            runs: [Run {
                tool: Tool {
                    driver: Driver {
                        name: "codeint",
                        version: env!("CARGO_PKG_VERSION"),
                        information_uri: "https://github.com/avidianity/codeint",
                        rules,
                    },
                },
                original_uri_base_ids: OriginalUriBaseIds {
                    source_root: BaseIdDescription {
                        description: Text {
                            text: "The root of the Git repository".to_owned(),
                        },
                    },
                },
                results: all_results,
                properties: None,
            }],
        }
    }

    fn run_properties_mut(&mut self) -> &mut RunProperties {
        self.runs[0]
            .properties
            .get_or_insert_with(RunProperties::default)
    }

    fn with_threshold_overrides(mut self, overrides: &[ThresholdOverrideRow]) -> SarifLog {
        if !overrides.is_empty() {
            self.run_properties_mut().threshold_overrides = overrides.to_vec();
        }
        self
    }

    pub(crate) fn with_new_file_budget_failures(
        mut self,
        failures: &[NewFileBudgetFailure],
    ) -> SarifLog {
        if !failures.is_empty() {
            self.run_properties_mut().new_file_budget_failures = failures
                .iter()
                .map(SarifNewFileBudgetFailure::from)
                .collect();
        }
        self
    }

    pub(crate) fn with_ratchet_failures(mut self, failures: &[RatchetFailure]) -> SarifLog {
        if !failures.is_empty() {
            self.run_properties_mut().ratchet_failures =
                failures.iter().map(SarifRatchetFailure::from).collect();
        }
        self
    }

    fn with_baseline(mut self, baseline: Option<&ReportBaseline>) -> SarifLog {
        if let Some(baseline) = baseline {
            self.run_properties_mut().baseline.baseline_hidden_findings =
                Some(baseline.hidden_findings);
        }
        self
    }

    fn with_suppressions(mut self, suppressions: Option<&ReportSuppressions>) -> SarifLog {
        let Some(suppressions) = suppressions else {
            return self;
        };
        if suppressions.suppressed_findings > 0 {
            self.run_properties_mut().suppressed_findings = Some(suppressions.suppressed_findings);
        }
        if !suppressions.stale.is_empty() {
            let rule_index = push_rule(
                &mut self.runs[0].tool.driver.rules,
                stale_suppression_rule(),
            );
            for row in &suppressions.stale {
                self.runs[0]
                    .results
                    .push(stale_suppression_result(row, rule_index));
            }
        }
        self
    }

    pub(crate) fn result_entries(&self) -> impl Iterator<Item = SarifResultEntry<'_>> {
        self.runs.iter().flat_map(|run| &run.results).map(|result| {
            let physical = &result.locations[0].physical_location;
            SarifResultEntry {
                category: result.category,
                rule_id: result.rule_id.as_str(),
                message: result.message.text.as_str(),
                path: physical.artifact_location.raw_path.as_str(),
                start_line: physical.region.start_line.max(1),
                finding_id: result.partial_fingerprints.codeint_finding_id.as_str(),
            }
        })
    }

    pub(crate) fn located_findings(&self) -> Vec<LocatedFinding> {
        self.runs
            .iter()
            .flat_map(|run| &run.results)
            .map(|result| LocatedFinding {
                rule_id: result.rule_id.clone(),
                level: sarif_level_of(result.level),
                message: result.message.text.clone(),
                primary: finding_location_of(&result.locations[0]),
                related: finding_locations_of(&result.related_locations),
            })
            .collect()
    }

    pub(crate) fn lsp_entries(&self) -> Vec<SarifLspEntry<'_>> {
        let mut entries = Vec::new();
        for run in &self.runs {
            let rules = &run.tool.driver.rules;
            for result in &run.results {
                let rule = rules.get(result.rule_index);
                entries.push(SarifLspEntry {
                    category: result.category,
                    rule_id: result.rule_id.as_str(),
                    rule_name: rule
                        .map(|r| r.name.as_str())
                        .unwrap_or(result.rule_id.as_str()),
                    rule_description: rule
                        .map(|r| r.full_description.text.as_str())
                        .unwrap_or_default(),
                    rule_help: rule.map(|r| r.help.text.as_str()).unwrap_or_default(),
                    level: sarif_level_of(result.level),
                    message: result.message.text.as_str(),
                    primary: finding_location_of(&result.locations[0]),
                    related: finding_locations_of(&result.related_locations),
                });
            }
        }
        entries
    }

    pub(crate) fn with_per_file_regressions(mut self, regressions: &[Regression]) -> SarifLog {
        let per_file: Vec<SarifPerFileRegression> = regressions
            .iter()
            .filter_map(SarifPerFileRegression::from_regression)
            .collect();
        if !per_file.is_empty() {
            self.run_properties_mut().per_file_regressions = per_file;
        }
        self
    }

    pub(crate) fn with_test_removals(mut self, removals: &ReviewedTestRemovals) -> SarifLog {
        if !removals.accepted.is_empty() || !removals.unmatched.is_empty() {
            let properties = self.run_properties_mut();
            properties.accepted_test_removals = removals.accepted.clone();
            properties.unmatched_test_removals = removals.unmatched.clone();
        }
        self
    }

    pub(crate) fn with_diff_checks(mut self, diff_checks: Option<&DiffChecksSection>) -> SarifLog {
        let Some(diff_checks) = diff_checks else {
            return self;
        };
        for (rule, changes) in diff_checks.iter() {
            if changes.findings.listed.is_empty() {
                continue;
            }
            let rule_index = push_rule(&mut self.runs[0].tool.driver.rules, diff_check_rule(rule));
            for finding in &changes.findings.listed {
                self.runs[0]
                    .results
                    .push(diff_check_result(rule, finding, rule_index));
            }
        }
        self
    }
}

impl SarifPerFileRegression {
    fn from_regression(regression: &Regression) -> Option<SarifPerFileRegression> {
        let file = regression.file.as_ref()?.clone();
        Some(SarifPerFileRegression {
            source_set: regression.source_set.clone(),
            file,
            metric: regression.metric.clone(),
            rule: regression.rule.as_str().to_owned(),
            base: regression.base.0,
            head: regression.head.0,
            new_findings: regression.new_findings,
            message: regression.to_string(),
        })
    }
}

impl From<&NewFileBudgetFailure> for SarifNewFileBudgetFailure {
    fn from(failure: &NewFileBudgetFailure) -> SarifNewFileBudgetFailure {
        SarifNewFileBudgetFailure {
            source_set: failure.source_set.clone(),
            metric: failure.metric.clone(),
            ratio: failure.ratio.0,
            budget: failure.budget,
            files: failure.files,
            message: failure.to_string(),
        }
    }
}

impl From<&RatchetFailure> for SarifRatchetFailure {
    fn from(failure: &RatchetFailure) -> SarifRatchetFailure {
        SarifRatchetFailure {
            source_set: failure.source_set.clone(),
            metric: failure.metric.clone(),
            ratio: failure.ratio.0,
            ceiling: failure.ceiling.0,
            message: failure.to_string(),
        }
    }
}

fn sarif_level_of(level: &str) -> SarifLevel {
    match level {
        "error" => SarifLevel::Error,
        "warning" => SarifLevel::Warning,
        _ => SarifLevel::Note,
    }
}

fn finding_locations_of(locations: &[Location]) -> Vec<FindingLocation> {
    locations.iter().map(finding_location_of).collect()
}

fn finding_location_of(location: &Location) -> FindingLocation {
    let physical = &location.physical_location;
    let start_line = physical.region.start_line.max(1);
    let end_line = physical
        .region
        .end_line
        .unwrap_or(start_line)
        .max(start_line);
    FindingLocation {
        path: physical.artifact_location.raw_path.clone(),
        start_line,
        end_line,
    }
}

fn push_rule(rules: &mut Vec<Rule>, rule: Rule) -> usize {
    let index = rules.len();
    rules.push(rule);
    index
}

struct OptionalRuleIndices<'a> {
    boundaries: Option<usize>,
    orphan_files: Option<usize>,
    unresolved_imports: Option<usize>,
    unused_exports: Option<usize>,
    unused_members: Option<usize>,
    export_hygiene: Option<usize>,
    test_gap: Option<usize>,
    mutation_gap: Option<usize>,
    crap: Option<usize>,
    file_size: Option<usize>,
    function_size: Option<usize>,
    package_cycles: Option<usize>,
    client_server_boundaries: Option<usize>,
    policies: Option<usize>,
    diverged_clone_siblings: Option<usize>,
    hazards: &'a BTreeMap<String, usize>,
    external: &'a BTreeMap<String, usize>,
}

fn diverged_clone_siblings_rule() -> Rule {
    Rule {
        id: "diverged_clone_siblings".to_owned(),
        name: "DivergedCloneSiblings".to_owned(),
        short_description: Text::from(
            "A base Clone group had one or more copies edited while sibling copies stayed unchanged.",
        ),
        full_description: Text::from(
            "A change modified at least one copy of a base Clone group so it no longer matches its siblings, while leaving at least one other copy unchanged. Check whether the same change belongs in the unchanged copies.",
        ),
        help: Text::from(
            "Inspect the unchanged sibling locations to decide whether the edit should also be applied there, or extract shared logic.",
        ),
    }
}

fn register_hazard_rules(
    rules: &mut Vec<Rule>,
    collected: &[(SourceSet, ListedFindings<'_>)],
) -> BTreeMap<String, usize> {
    let unique_rules: BTreeSet<&str> = collected
        .iter()
        .flat_map(|(_, listed)| listed.hazards.iter().map(|finding| finding.rule.as_str()))
        .collect();
    let mut indices = BTreeMap::new();
    for rule_name in unique_rules {
        let description = format!("Hazard line matched rule {rule_name}.");
        let index = push_rule(
            rules,
            Rule {
                id: rule_name.to_owned(),
                name: rule_name.to_owned(),
                short_description: Text::from(description.as_str()),
                full_description: Text::from(description.as_str()),
                help: Text::from(built_in_metric_descriptor(Metric::Hazards).help),
            },
        );
        indices.insert(rule_name.to_owned(), index);
    }
    indices
}

fn register_external_rules(
    rules: &mut Vec<Rule>,
    collected: &[(SourceSet, ListedFindings<'_>)],
) -> BTreeMap<String, usize> {
    let mut external_rules: BTreeMap<String, (&str, &str)> = BTreeMap::new();
    for (_, listed) in collected {
        for external in &listed.external_metrics {
            external_rules
                .entry(external.key.to_owned())
                .or_insert((external.name, external.description));
        }
    }
    let mut indices = BTreeMap::new();
    for (key, (name, description)) in external_rules {
        let index = push_rule(
            rules,
            Rule {
                id: key.clone(),
                name: name.to_owned(),
                short_description: Text::from(description),
                full_description: Text::from(description),
                help: Text::from(description),
            },
        );
        indices.insert(key, index);
    }
    indices
}

struct DependencyRuleIndices {
    unused: Option<usize>,
    imported: [Option<usize>; 4],
    unused_optional: Option<usize>,
    catalogs_and_overrides: Option<usize>,
    unlisted_binaries: Option<usize>,
}

fn register_dependency_rules(
    rules: &mut Vec<Rule>,
    dependencies: &ListedDependencies<'_>,
) -> DependencyRuleIndices {
    DependencyRuleIndices {
        unused: (!dependencies.unused.is_empty())
            .then(|| push_rule(rules, descriptor(Metric::UnusedDependencies))),
        imported: dependencies
            .imported
            .map(|(metric, rows)| (!rows.is_empty()).then(|| push_rule(rules, descriptor(metric)))),
        unused_optional: (!dependencies.unused_optional.is_empty())
            .then(|| push_rule(rules, descriptor(Metric::UnusedOptionalDependencies))),
        catalogs_and_overrides: (!dependencies.catalogs_and_overrides.is_empty())
            .then(|| push_rule(rules, descriptor(Metric::DependencyCatalogsAndOverrides))),
        unlisted_binaries: (!dependencies.unlisted_binaries.is_empty())
            .then(|| push_rule(rules, descriptor(Metric::UnlistedBinaries))),
    }
}

fn catalog_override_sarif_message(finding: &CatalogOverrideRow) -> String {
    match finding.kind.as_str() {
        "unused_catalog_entry" => format!(
            "Unused catalog entry {} in catalog {} declared in {} (package {}).",
            finding.dependency,
            finding.catalog.as_deref().unwrap_or("default"),
            finding.manifest,
            finding.package
        ),
        "missing_catalog_entry" => format!(
            "Catalog reference {} points to a missing entry in catalog {} from {} (package {}).",
            finding.dependency,
            finding.catalog.as_deref().unwrap_or("default"),
            finding.manifest,
            finding.package
        ),
        "misconfigured_override" => format!(
            "Misconfigured override key {} in {} (package {}): {}.",
            finding.dependency,
            finding.manifest,
            finding.package,
            finding.reason.as_deref().unwrap_or("invalid override key")
        ),
        _ => format!(
            "Unused dependency override {} declared in {} (package {}).",
            finding.dependency, finding.manifest, finding.package
        ),
    }
}

fn dependency_sarif_result(
    metric: Metric,
    rule_index: usize,
    id: &str,
    package: &str,
    primary: &str,
    others: &[String],
    message: String,
) -> SarifResult {
    SarifResult {
        rule_id: metric.key().to_owned(),
        rule_index,
        level: "note",
        message: Text { text: message },
        locations: [Location::in_repository(primary, 1, None)],
        related_locations: related(
            others
                .iter()
                .map(|path| Location::in_repository(path, 1, None)),
        ),
        partial_fingerprints: PartialFingerprints {
            codeint_finding_id: id.to_owned(),
        },
        properties: ResultProperties {
            source_set: None,
            package: Some(package.to_owned()),
        },
        category: ResultCategory::Metric(metric),
    }
}

fn imported_dependency_message(metric: Metric, finding: &ImportedDependencyRow) -> String {
    let importers = finding.importers.join(", ");
    match metric {
        Metric::UnlistedDependencies => format!(
            "Unlisted dependency {} imported in {} (not declared in {} for package {}).",
            finding.dependency, importers, finding.manifest, finding.package
        ),
        Metric::DevInProductionDependencies => format!(
            "Dev dependency {} imported in production file {} (declared only as dev in {} for package {}).",
            finding.dependency, importers, finding.manifest, finding.package
        ),
        Metric::TypeOnlyDependencies => format!(
            "Runtime dependency {} imported only through type-only imports in {} (declared in {} for package {}).",
            finding.dependency, importers, finding.manifest, finding.package
        ),
        _ => format!(
            "Runtime dependency {} imported only by Test files {} (declared in {} for package {}).",
            finding.dependency, importers, finding.manifest, finding.package
        ),
    }
}

fn dependency_results(
    dependencies: &ListedDependencies<'_>,
    indices: &DependencyRuleIndices,
) -> Vec<SarifResult> {
    let mut results = Vec::new();
    for finding in dependencies.unused {
        results.push(dependency_sarif_result(
            Metric::UnusedDependencies,
            indices.unused.unwrap_or_default(),
            &finding.id,
            &finding.package,
            &finding.manifest,
            &[],
            format!(
                "Unused {} dependency {} declared in {} (package {}).",
                finding.kind, finding.dependency, finding.manifest, finding.package
            ),
        ));
    }
    for ((metric, rows), rule_index) in dependencies.imported.into_iter().zip(indices.imported) {
        let index = rule_index.unwrap_or_default();
        for finding in rows {
            let (primary, others) = match finding.importers.split_first() {
                Some((first, rest)) => (first.as_str(), rest),
                None => (finding.manifest.as_str(), &[][..]),
            };
            results.push(dependency_sarif_result(
                metric,
                index,
                &finding.id,
                &finding.package,
                primary,
                others,
                imported_dependency_message(metric, finding),
            ));
        }
    }
    for finding in dependencies.unused_optional {
        results.push(dependency_sarif_result(
            Metric::UnusedOptionalDependencies,
            indices.unused_optional.unwrap_or_default(),
            &finding.id,
            &finding.package,
            &finding.manifest,
            &[],
            format!(
                "Unused optional dependency {} declared in {} (package {}).",
                finding.dependency, finding.manifest, finding.package
            ),
        ));
    }
    for finding in dependencies.catalogs_and_overrides {
        let mut result = dependency_sarif_result(
            Metric::DependencyCatalogsAndOverrides,
            indices.catalogs_and_overrides.unwrap_or_default(),
            &finding.id,
            &finding.package,
            &finding.manifest,
            &[],
            catalog_override_sarif_message(finding),
        );
        if matches!(
            finding.kind.as_str(),
            "missing_catalog_entry" | "misconfigured_override"
        ) {
            result.level = "warning";
        }
        results.push(result);
    }
    for finding in dependencies.unlisted_binaries {
        results.push(dependency_sarif_result(
            Metric::UnlistedBinaries,
            indices.unlisted_binaries.unwrap_or_default(),
            &finding.id,
            &finding.package,
            &finding.manifest,
            &[],
            format!(
                "Unlisted binary {} called by {} (no declared dependency in {} for package {} provides it).",
                finding.binary,
                finding.scripts.join(", "),
                finding.manifest,
                finding.package
            ),
        ));
    }
    results
}

const CORE_SARIF_RULES: [Metric; 5] = [
    Metric::Erosion,
    Metric::Duplication,
    Metric::Verbosity,
    Metric::ImportCycles,
    Metric::CognitiveComplexity,
];

fn descriptor(metric: Metric) -> Rule {
    let info = built_in_metric_descriptor(metric);
    Rule {
        id: metric.key().to_owned(),
        name: info.name.to_owned(),
        short_description: Text::from(info.short_description),
        full_description: Text::from(info.full_description),
        help: Text::from(info.help),
    }
}

fn metric_result(
    metric: Metric,
    source_set: SourceSet,
    finding_id: &str,
    message: String,
    located_at: Location,
    related_locations: Vec<Location>,
) -> SarifResult {
    SarifResult {
        rule_id: metric.key().to_owned(),
        rule_index: CORE_SARIF_RULES
            .iter()
            .position(|rule| *rule == metric)
            .unwrap_or_default(),
        level: "note",
        message: Text { text: message },
        locations: [located_at],
        related_locations,
        partial_fingerprints: PartialFingerprints {
            codeint_finding_id: finding_id.to_owned(),
        },
        properties: ResultProperties {
            source_set: Some(source_set.key()),
            package: None,
        },
        category: ResultCategory::Metric(metric),
    }
}

impl From<&str> for Text {
    fn from(text: &str) -> Text {
        Text {
            text: text.to_owned(),
        }
    }
}

impl Location {
    fn in_repository(path: &str, start_line: u32, end_line: Option<u32>) -> Location {
        Location {
            id: None,
            physical_location: PhysicalLocation {
                artifact_location: ArtifactLocation {
                    uri: relative_uri(path),
                    uri_base_id: SOURCE_ROOT,
                    raw_path: path.to_owned(),
                },
                region: Region {
                    start_line,
                    end_line,
                },
            },
        }
    }

    fn related(self, id: usize) -> Location {
        Location {
            id: Some(id),
            ..self
        }
    }
}

impl<'findings> ListedFindings<'findings> {
    fn of_section(section: &'findings SourceSetSection) -> ListedFindings<'findings> {
        ListedFindings {
            eroded_functions: &section.erosion.findings.listed,
            cognitive_complexity: &section.cognitive_complexity.findings.listed,
            clone_groups: &section.duplication.clone_groups.listed,
            clone_families: &section.duplication.clone_families.listed,
            clustered_clone_group_ids: &section.duplication.unlisted_clone_family_group_ids,
            diverged_clone_siblings: &[],
            flagged_lines: &section.verbosity.findings.listed,
            import_cycles: section.import_cycles.as_ref().map_or(&[], |import_cycles| {
                import_cycles.findings.listed.as_slice()
            }),
            boundaries: section
                .boundaries
                .as_ref()
                .map_or(&[], |boundaries| boundaries.findings.listed.as_slice()),
            orphan_files: section
                .orphan_files
                .as_ref()
                .map_or(&[], |orphans| orphans.findings.listed.as_slice()),
            unresolved_imports: section
                .unresolved_imports
                .as_ref()
                .map_or(&[], |unresolved| unresolved.findings.listed.as_slice()),
            unused_exports: section
                .unused_exports
                .as_ref()
                .map_or(&[], |unused| unused.findings.listed.as_slice()),
            unused_members: section
                .unused_members
                .as_ref()
                .map_or(&[], |unused| unused.findings.listed.as_slice()),
            export_hygiene: section
                .export_hygiene
                .as_ref()
                .map_or(&[], |hygiene| hygiene.findings.listed.as_slice()),
            file_size: section
                .file_size
                .as_ref()
                .map_or(&[], |file_size| file_size.findings.listed.as_slice()),
            function_size: section.function_size.as_ref().map_or(&[], |function_size| {
                function_size.findings.listed.as_slice()
            }),
            package_cycles: section
                .package_cycles
                .as_ref()
                .map_or(&[], |package_cycles| {
                    package_cycles.findings.listed.as_slice()
                }),
            client_server_boundaries: section
                .client_server_boundaries
                .as_ref()
                .map_or(&[], |boundaries| boundaries.findings.listed.as_slice()),
            test_gap: section
                .test_gap
                .as_ref()
                .map_or(&[], |test_gap| test_gap.findings.listed.as_slice()),
            mutation_gap: section
                .mutation_gap
                .as_ref()
                .map_or(&[], |mutation_gap| mutation_gap.findings.listed.as_slice()),
            crap: section
                .crap
                .as_ref()
                .map_or(&[], |crap| crap.findings.listed.as_slice()),
            hazards: section
                .hazards
                .as_ref()
                .map_or(&[], |hazards| hazards.findings.listed.as_slice()),
            policies: section
                .policies
                .as_ref()
                .map_or(&[], |policies| policies.findings.listed.as_slice()),
            external_metrics: section
                .external_metrics
                .iter()
                .map(|(key, external)| ListedExternalMetric {
                    key: key.as_str(),
                    name: external.name.as_str(),
                    description: external.description.as_str(),
                    findings: &external.findings.listed,
                })
                .collect(),
        }
    }
}

fn results(
    source_set: SourceSet,
    listed: &ListedFindings<'_>,
    indices: &OptionalRuleIndices<'_>,
) -> Vec<SarifResult> {
    let eroded_functions = listed.eroded_functions.iter().map(|function| {
        metric_result(
            Metric::Erosion,
            source_set,
            &function.id,
            eroded_function_message(function),
            Location::in_repository(&function.path, function.line, None),
            Vec::new(),
        )
    });
    let cognitive_complexity = listed.cognitive_complexity.iter().map(|function| {
        metric_result(
            Metric::CognitiveComplexity,
            source_set,
            &function.id,
            complex_function_message(function),
            Location::in_repository(&function.path, function.line, None),
            Vec::new(),
        )
    });
    let clustered_group_ids: HashSet<&str> = listed
        .clone_families
        .iter()
        .flat_map(|family| family.clone_group_ids.iter().map(String::as_str))
        .chain(listed.clustered_clone_group_ids.iter().map(String::as_str))
        .collect();
    let clone_families = listed
        .clone_families
        .iter()
        .filter_map(|family| clone_family_result(source_set, family));
    let clone_groups = listed
        .clone_groups
        .iter()
        .filter(move |group| !clustered_group_ids.contains(group.id.as_str()))
        .filter_map(|group| clone_group_result(source_set, group));
    let diverged_clone_siblings = listed.diverged_clone_siblings.iter().filter_map(|finding| {
        diverged_clone_sibling_result(
            source_set,
            indices.diverged_clone_siblings.unwrap_or_default(),
            finding,
        )
    });
    let flagged_lines = listed.flagged_lines.iter().map(|flagged| {
        metric_result(
            Metric::Verbosity,
            source_set,
            &flagged.id,
            format!("Flagged line: rule {}.", flagged.rule),
            Location::in_repository(&flagged.path, flagged.line, None),
            Vec::new(),
        )
    });
    let import_cycles = listed
        .import_cycles
        .iter()
        .filter_map(|cycle| import_cycle_result(source_set, cycle));
    let package_cycles = listed.package_cycles.iter().filter_map(|cycle| {
        package_cycle_result(
            source_set,
            indices.package_cycles.unwrap_or_default(),
            cycle,
        )
    });
    let boundaries = listed.boundaries.iter().map(|finding| {
        let related_locations = finding
            .target
            .as_deref()
            .map(|target| vec![Location::in_repository(target, 1, None).related(1)])
            .unwrap_or_default();
        SarifResult {
            rule_id: Metric::Boundaries.key().to_owned(),
            rule_index: indices.boundaries.unwrap_or_default(),
            level: "note",
            message: Text {
                text: finding.message.clone(),
            },
            locations: [Location::in_repository(&finding.importer, 1, None)],
            related_locations,
            partial_fingerprints: PartialFingerprints {
                codeint_finding_id: finding.id.clone(),
            },
            properties: ResultProperties {
                source_set: Some(source_set.key()),
                package: None,
            },
            category: ResultCategory::Metric(Metric::Boundaries),
        }
    });
    let orphan_files = listed.orphan_files.iter().map(|finding| SarifResult {
        rule_id: Metric::OrphanFiles.key().to_owned(),
        rule_index: indices.orphan_files.unwrap_or_default(),
        level: "note",
        message: Text {
            text: finding.message.clone(),
        },
        locations: [Location::in_repository(&finding.path, 1, None)],
        related_locations: related(
            finding
                .test_importers
                .iter()
                .map(|importer| Location::in_repository(importer, 1, None)),
        ),
        partial_fingerprints: PartialFingerprints {
            codeint_finding_id: finding.id.clone(),
        },
        properties: ResultProperties {
            source_set: Some(source_set.key()),
            package: None,
        },
        category: ResultCategory::Metric(Metric::OrphanFiles),
    });
    let unresolved_imports = listed.unresolved_imports.iter().map(|finding| SarifResult {
        rule_id: Metric::UnresolvedImports.key().to_owned(),
        rule_index: indices.unresolved_imports.unwrap_or_default(),
        level: "warning",
        message: Text {
            text: format!(
                "Unresolved import '{}' in {}: {}",
                finding.specifier, finding.importer, finding.reason
            ),
        },
        locations: [Location::in_repository(&finding.importer, 1, None)],
        related_locations: Vec::new(),
        partial_fingerprints: PartialFingerprints {
            codeint_finding_id: finding.id.clone(),
        },
        properties: ResultProperties {
            source_set: Some(source_set.key()),
            package: None,
        },
        category: ResultCategory::Metric(Metric::UnresolvedImports),
    });
    let unused_exports = listed.unused_exports.iter().map(|finding| {
        function_metric_result(
            FunctionMetricRule::Metric(Metric::UnusedExports),
            indices.unused_exports.unwrap_or_default(),
            source_set,
            &finding.id,
            finding.message.clone(),
            &finding.path,
            finding.line,
        )
    });
    let unused_members = listed.unused_members.iter().map(|finding| {
        function_metric_result(
            FunctionMetricRule::Metric(Metric::UnusedMembers),
            indices.unused_members.unwrap_or_default(),
            source_set,
            &finding.id,
            finding.message.clone(),
            &finding.path,
            finding.line,
        )
    });
    let export_hygiene = listed.export_hygiene.iter().map(|finding| {
        function_metric_result(
            FunctionMetricRule::Metric(Metric::ExportHygiene),
            indices.export_hygiene.unwrap_or_default(),
            source_set,
            &finding.id,
            finding.message.clone(),
            &finding.path,
            finding.line,
        )
    });
    let test_gap = listed.test_gap.iter().map(|finding| {
        function_metric_result(
            FunctionMetricRule::Metric(Metric::TestGap),
            indices.test_gap.unwrap_or_default(),
            source_set,
            &finding.id,
            test_gap_finding_message(finding),
            &finding.path,
            finding.line,
        )
    });
    let mutation_gap = listed.mutation_gap.iter().map(|finding| {
        function_metric_result(
            FunctionMetricRule::Metric(Metric::MutationGap),
            indices.mutation_gap.unwrap_or_default(),
            source_set,
            &finding.id,
            mutation_gap_finding_message(finding),
            &finding.path,
            finding.line,
        )
    });
    let crap = listed.crap.iter().map(|finding| {
        function_metric_result(
            FunctionMetricRule::Metric(Metric::Crap),
            indices.crap.unwrap_or_default(),
            source_set,
            &finding.id,
            crap_finding_message(finding),
            &finding.path,
            finding.line,
        )
    });
    let file_size = listed.file_size.iter().map(|finding| {
        function_metric_result(
            FunctionMetricRule::Metric(Metric::FileSize),
            indices.file_size.unwrap_or_default(),
            source_set,
            &finding.id,
            format!(
                "Oversized file: {} source lines, {} over the File size limit of {}.",
                finding.source_lines,
                finding.excess_lines,
                finding.source_lines - finding.excess_lines
            ),
            &finding.path,
            1,
        )
    });
    let function_size = listed.function_size.iter().map(|finding| {
        let label = finding.name.as_deref().unwrap_or("<anonymous>");
        function_metric_result(
            FunctionMetricRule::Metric(Metric::FunctionSize),
            indices.function_size.unwrap_or_default(),
            source_set,
            &finding.id,
            format!(
                "Oversized function {label}: {} source lines, {} over the Function size limit of {}.",
                finding.source_lines, finding.excess_lines, finding.max_source_lines
            ),
            &finding.path,
            finding.line,
        )
    });
    let client_server_boundaries = listed.client_server_boundaries.iter().map(|finding| {
        function_metric_result(
            FunctionMetricRule::Metric(Metric::ClientServerBoundaries),
            indices.client_server_boundaries.unwrap_or_default(),
            source_set,
            &finding.id,
            finding.message.clone(),
            &finding.path,
            finding.line().unwrap_or(1),
        )
    });
    let hazards = listed.hazards.iter().map(|finding| {
        let rule_index = indices
            .hazards
            .get(&finding.rule)
            .copied()
            .unwrap_or_default();
        function_metric_result(
            FunctionMetricRule::Hazard(&finding.rule),
            rule_index,
            source_set,
            &finding.id,
            format!("Hazard line: rule {}.", finding.rule),
            &finding.path,
            finding.line,
        )
    });
    let policies = listed.policies.iter().map(|finding| {
        let message = match finding.replacement.as_deref() {
            Some(replacement) => format!(
                "Policy violation ({}) {}: {} (use {}).",
                finding.kind, finding.target, finding.reason, replacement
            ),
            None => format!(
                "Policy violation ({}) {}: {}.",
                finding.kind, finding.target, finding.reason
            ),
        };
        function_metric_result(
            FunctionMetricRule::Metric(Metric::Policies),
            indices.policies.unwrap_or_default(),
            source_set,
            &finding.id,
            message,
            &finding.path,
            finding.line.unwrap_or(1),
        )
    });
    let external_findings = listed.external_metrics.iter().flat_map(|external| {
        let rule_index = indices
            .external
            .get(external.key)
            .copied()
            .unwrap_or_default();
        external.findings.iter().map(move |finding| SarifResult {
            rule_id: external.key.to_owned(),
            rule_index,
            level: "note",
            message: Text {
                text: finding.message.clone(),
            },
            locations: [Location::in_repository(
                &finding.path,
                finding.line,
                finding.end_line,
            )],
            related_locations: Vec::new(),
            partial_fingerprints: PartialFingerprints {
                codeint_finding_id: finding.id.clone(),
            },
            properties: ResultProperties {
                source_set: Some(source_set.key()),
                package: None,
            },
            category: ResultCategory::External,
        })
    });
    eroded_functions
        .chain(cognitive_complexity)
        .chain(clone_families)
        .chain(clone_groups)
        .chain(diverged_clone_siblings)
        .chain(flagged_lines)
        .chain(import_cycles)
        .chain(boundaries)
        .chain(orphan_files)
        .chain(unresolved_imports)
        .chain(unused_exports)
        .chain(unused_members)
        .chain(export_hygiene)
        .chain(test_gap)
        .chain(mutation_gap)
        .chain(crap)
        .chain(file_size)
        .chain(function_size)
        .chain(package_cycles)
        .chain(client_server_boundaries)
        .chain(hazards)
        .chain(policies)
        .chain(external_findings)
        .collect()
}

fn function_metric_result(
    rule: FunctionMetricRule<'_>,
    rule_index: usize,
    source_set: SourceSet,
    finding_id: &str,
    message: String,
    path: &str,
    line: u32,
) -> SarifResult {
    SarifResult {
        rule_id: rule.rule_id().to_owned(),
        rule_index,
        level: "note",
        message: Text { text: message },
        locations: [Location::in_repository(path, line, None)],
        related_locations: Vec::new(),
        partial_fingerprints: PartialFingerprints {
            codeint_finding_id: finding_id.to_owned(),
        },
        properties: ResultProperties {
            source_set: Some(source_set.key()),
            package: None,
        },
        category: rule.category(),
    }
}

fn test_gap_finding_message(finding: &TestGapFindingRow) -> String {
    match finding.name.as_deref() {
        Some(name) => format!(
            "Untested function {name}: Function mass {}; untested share {}.",
            finding.function_mass.0, finding.untested_share.0
        ),
        None => format!(
            "Untested function: Function mass {}; untested share {}.",
            finding.function_mass.0, finding.untested_share.0
        ),
    }
}

fn mutation_gap_finding_message(finding: &MutationGapFindingRow) -> String {
    match finding.name.as_deref() {
        Some(name) => format!(
            "Function {name} has {} surviving of {} mutants ({} killed).",
            finding.surviving_mutants, finding.total_mutants, finding.killed_mutants
        ),
        None => format!(
            "Function has {} surviving of {} mutants ({} killed).",
            finding.surviving_mutants, finding.total_mutants, finding.killed_mutants
        ),
    }
}

fn crap_finding_message(finding: &CrapFindingRow) -> String {
    match finding.name.as_deref() {
        Some(name) => format!(
            "High CRAP function {name}: CRAP {}; cyclomatic complexity {}; coverage {}; Function mass {}.",
            finding.crap.0,
            finding.cyclomatic_complexity,
            finding.coverage.0,
            finding.function_mass.0
        ),
        None => format!(
            "High CRAP function: CRAP {}; cyclomatic complexity {}; coverage {}; Function mass {}.",
            finding.crap.0,
            finding.cyclomatic_complexity,
            finding.coverage.0,
            finding.function_mass.0
        ),
    }
}

fn eroded_function_message(function: &ErodedFunctionFinding) -> String {
    match function.name.as_deref() {
        Some(name) => format!(
            "Eroded function {name}: cyclomatic complexity {}, over 10; {} source lines; Function mass {}.",
            function.cyclomatic_complexity, function.source_lines, function.function_mass.0
        ),
        None => format!(
            "Eroded function: cyclomatic complexity {}, over 10; {} source lines; Function mass {}.",
            function.cyclomatic_complexity, function.source_lines, function.function_mass.0
        ),
    }
}

fn complex_function_message(function: &CognitiveComplexityFinding) -> String {
    match function.name.as_deref() {
        Some(name) => format!(
            "Complex function {name}: cognitive complexity {}, over 15; {} source lines.",
            function.cognitive_complexity, function.source_lines
        ),
        None => format!(
            "Complex function: cognitive complexity {}, over 15; {} source lines.",
            function.cognitive_complexity, function.source_lines
        ),
    }
}

fn diverged_clone_sibling_result(
    source_set: SourceSet,
    rule_index: usize,
    finding: &DivergedCloneSiblingFinding,
) -> Option<SarifResult> {
    let (primary, other_edited) = finding.edited.split_first()?;
    let edited_text = format_sarif_clone_locations(&finding.edited);
    let unchanged_text = format_sarif_clone_locations(&finding.unchanged);
    let related_locations = related(
        other_edited
            .iter()
            .chain(&finding.unchanged)
            .map(clone_sarif_location),
    );
    Some(SarifResult {
        rule_id: "diverged_clone_siblings".to_owned(),
        rule_index,
        level: "note",
        message: Text {
            text: format!(
                "Base clone group {} diverged: edited {edited_text}; unchanged {unchanged_text}.",
                finding.base_clone_group_id
            ),
        },
        locations: [clone_sarif_location(primary)],
        related_locations,
        partial_fingerprints: PartialFingerprints {
            codeint_finding_id: finding.id.clone(),
        },
        properties: ResultProperties {
            source_set: Some(source_set.key()),
            package: None,
        },
        category: ResultCategory::Metric(Metric::Duplication),
    })
}

fn clone_sarif_location(loc: &CloneLocation) -> Location {
    Location::in_repository(&loc.path, loc.start_line, Some(loc.end_line))
}

fn format_sarif_clone_locations(locations: &[CloneLocation]) -> String {
    locations
        .iter()
        .map(|loc| format!("{}:{}-{}", loc.path, loc.start_line, loc.end_line))
        .collect::<Vec<_>>()
        .join(", ")
}

fn clone_family_result(source_set: SourceSet, family: &CloneFamilyFinding) -> Option<SarifResult> {
    let group_noun = if family.clone_group_ids.len() == 1 {
        "Clone group"
    } else {
        "Clone groups"
    };
    let header = format!(
        "Clone family of {} duplicated lines across {} locations ({} {group_noun}); the other locations",
        family.duplicated_lines,
        family.locations.len(),
        family.clone_group_ids.len(),
    );
    duplication_result(source_set, &family.id, &family.locations, &header)
}

fn clone_group_result(source_set: SourceSet, group: &CloneGroupFinding) -> Option<SarifResult> {
    let header = match &group.similarity {
        Some(similarity) => format!(
            "Near-clone group of {} tokens ({} similar) in {} fragments; the other fragments",
            group.tokens,
            crate::markdown::format_similarity_percent(similarity.0),
            group.locations.len(),
        ),
        None => format!(
            "Clone group of {} tokens in {} fragments; the other fragments",
            group.tokens,
            group.locations.len(),
        ),
    };
    duplication_result(source_set, &group.id, &group.locations, &header)
}

fn duplication_result(
    source_set: SourceSet,
    finding_id: &str,
    locations: &[CloneLocation],
    header: &str,
) -> Option<SarifResult> {
    let (first, others) = locations.split_first()?;
    let other_ranges: Vec<String> = others
        .iter()
        .map(|location| {
            format!(
                "{} lines {}-{}",
                location.path, location.start_line, location.end_line
            )
        })
        .collect();
    Some(metric_result(
        Metric::Duplication,
        source_set,
        finding_id,
        format!("{header}: {}.", other_ranges.join(", ")),
        fragment_location(first),
        related(others.iter().map(fragment_location)),
    ))
}

fn fragment_location(fragment: &CloneLocation) -> Location {
    Location::in_repository(&fragment.path, fragment.start_line, Some(fragment.end_line))
}

fn import_cycle_result(source_set: SourceSet, cycle: &ImportCycleFinding) -> Option<SarifResult> {
    let (first, others) = cycle.modules.split_first()?;
    let module_location = |module: &String| Location::in_repository(module, 1, None);
    Some(metric_result(
        Metric::ImportCycles,
        source_set,
        &cycle.id,
        format!(
            "Import cycle of {} modules: {}.",
            cycle.modules.len(),
            cycle.modules.join(", ")
        ),
        module_location(first),
        related(others.iter().map(module_location)),
    ))
}

fn package_cycle_result(
    source_set: SourceSet,
    rule_index: usize,
    cycle: &PackageCycleFinding,
) -> Option<SarifResult> {
    let first_edge = cycle.edges.first()?;
    let primary = Location::in_repository(&first_edge.from_file, 1, None);
    let mut seen = BTreeSet::new();
    seen.insert(first_edge.from_file.as_str());
    let mut other_paths = Vec::new();
    for edge in &cycle.edges {
        for path in [edge.from_file.as_str(), edge.to_file.as_str()] {
            if seen.insert(path) {
                other_paths.push(path);
            }
        }
    }
    Some(SarifResult {
        rule_id: Metric::PackageCycles.key().to_owned(),
        rule_index,
        level: "note",
        message: Text {
            text: format!(
                "Package cycle of {} packages: {}.",
                cycle.packages.len(),
                cycle.packages.join(", ")
            ),
        },
        locations: [primary],
        related_locations: related(
            other_paths
                .into_iter()
                .map(|path| Location::in_repository(path, 1, None)),
        ),
        partial_fingerprints: PartialFingerprints {
            codeint_finding_id: cycle.id.clone(),
        },
        properties: ResultProperties {
            source_set: Some(source_set.key()),
            package: None,
        },
        category: ResultCategory::Metric(Metric::PackageCycles),
    })
}

fn related(locations: impl Iterator<Item = Location>) -> Vec<Location> {
    locations
        .zip(1..)
        .map(|(location, id)| location.related(id))
        .collect()
}

fn relative_uri(path: &str) -> String {
    path.bytes()
        .map(|byte| {
            if is_kept_in_a_uri_path(byte) {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

fn is_kept_in_a_uri_path(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"-._~!$&'()*+,;=@/".contains(&byte)
}

fn diff_check_rule(rule: DiffCheckRule) -> Rule {
    Rule {
        id: rule.key().to_owned(),
        name: rule.label().to_owned(),
        short_description: Text {
            text: rule.description().to_owned(),
        },
        full_description: Text {
            text: rule.description().to_owned(),
        },
        help: Text {
            text: format!(
                "Resolve the {} finding or adjust regression_limits.{} or diff_checks.{} in your codeint configuration.",
                rule.label(),
                rule.key(),
                rule.key()
            ),
        },
    }
}

fn external_warning_result(
    rule_id: &str,
    rule_index: usize,
    message: &str,
    path: &str,
    line: u32,
    finding_id: &str,
) -> SarifResult {
    SarifResult {
        rule_id: rule_id.to_owned(),
        rule_index,
        level: "warning",
        message: Text {
            text: message.to_owned(),
        },
        locations: [Location::in_repository(path, line, None)],
        related_locations: Vec::new(),
        partial_fingerprints: PartialFingerprints {
            codeint_finding_id: finding_id.to_owned(),
        },
        properties: ResultProperties {
            source_set: None,
            package: None,
        },
        category: ResultCategory::External,
    }
}

fn diff_check_result(
    rule: DiffCheckRule,
    finding: &DiffCheckFinding,
    rule_index: usize,
) -> SarifResult {
    external_warning_result(
        rule.key(),
        rule_index,
        &finding.detail,
        &finding.path,
        finding.line,
        &finding.id,
    )
}

fn stale_suppression_rule() -> Rule {
    Rule {
        id: "stale_suppression".to_owned(),
        name: "Stale suppression".to_owned(),
        short_description: Text {
            text: "An inline suppression comment matched no Finding or missed a required reason."
                .to_owned(),
        },
        full_description: Text {
            text: "Inline suppression comments that match no Finding or omit a required reason when suppressions.require_reason is enabled are reported as stale suppressions."
                .to_owned(),
        },
        help: Text {
            text: "Remove unused inline suppression comments or add a reason after -- when suppressions.require_reason is true."
                .to_owned(),
        },
    }
}

fn stale_suppression_result(row: &StaleSuppressionRow, rule_index: usize) -> SarifResult {
    external_warning_result(
        "stale_suppression",
        rule_index,
        &row.message,
        &row.path,
        row.line,
        &row.id,
    )
}
