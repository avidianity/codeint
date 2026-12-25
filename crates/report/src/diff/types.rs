use std::collections::{BTreeMap, BTreeSet};

use codeint_config::{
    AcceptedTestRemoval, Baseline, Budgets, DiffCheckRule, FindingsShown, RegressionLimits,
    escape_disguises,
};
use codeint_model::Metric;
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::baseline::BudgetedRatio;
use crate::markdown::{code, prose};
use crate::measurement::CommitMeasurement;
use crate::ownership::OwnershipOptions;
use crate::{
    BoundaryFindingRow, BudgetFailure, CatalogOverrideRow, ClientServerBoundaryFindingRow,
    CloneFamilyFinding, CloneGroupFinding, CognitiveComplexityFinding, Decimal,
    DivergedCloneSiblingFinding, ErodedFunctionFinding, ExportHygieneRow, ExternalMetricFinding,
    Findings, FlaggedLineRow, HazardLineRow, ImportCycleFinding, ImportedDependencyRow,
    OrphanFileRow, OversizedFileRow, OversizedFunctionRow, PackageCycleFinding, PerSourceSet,
    PolicyFindingRow, RatchetFailure, UnlistedBinaryRow, UnresolvedImportFindingRow,
    UnusedDependencyRow, UnusedExportRow, UnusedMemberRow, UnusedOptionalDependencyRow,
};

pub struct BaseCommit {
    pub git_ref: String,
    pub merge_base: String,
}

pub enum Head {
    WorkingTree,
    Commit(HeadCommit),
}

pub struct HeadCommit {
    pub git_ref: String,
    pub commit: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub(super) struct ManifestWarnings {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) base: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) head: Vec<String>,
}

impl ManifestWarnings {
    fn is_empty(&self) -> bool {
        self.base.is_empty() && self.head.is_empty()
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DiffReport {
    pub(super) base: BaseEntry,
    pub(super) head: HeadEntry,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) test_gap_note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) ratchet_note: Option<String>,
    #[serde(default, skip_serializing_if = "ManifestWarnings::is_empty")]
    pub(super) manifest_warnings: ManifestWarnings,
    pub(super) source_sets: SourceSetChangesSections,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) mutation_gap_note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) dependencies: Option<DependenciesChanges>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) diff_checks: Option<DiffChecksSection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) over_budget: Vec<BudgetFailure>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) over_new_file_budget: Vec<NewFileBudgetFailure>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) over_ratchet: Vec<RatchetFailure>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) regressions: Vec<Regression>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) next_steps: Vec<String>,
    #[serde(skip)]
    pub(super) show_all: bool,
    #[serde(flatten)]
    pub(super) test_removals: ReviewedTestRemovals,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ReviewedTestRemovals {
    #[serde(
        rename = "accepted_test_removals",
        default,
        skip_serializing_if = "Vec::is_empty"
    )]
    pub accepted: Vec<AcceptedTestRemoval>,
    #[serde(
        rename = "unmatched_test_removals",
        default,
        skip_serializing_if = "Vec::is_empty"
    )]
    pub unmatched: Vec<AcceptedTestRemoval>,
}

const SHORT_TEXT_MAX_CHARS: usize = 200;

pub(crate) fn with_markdown_texts(removal: &AcceptedTestRemoval) -> AcceptedTestRemoval {
    let mut shortened = removal.clone();
    if let Some((start, _)) = removal
        .path
        .char_indices()
        .rev()
        .nth(SHORT_TEXT_MAX_CHARS - 1)
        .filter(|(start, _)| *start > 0)
    {
        shortened.path = format!("...{}", &removal.path[start..]);
    }
    if let Some((end, _)) = removal.reason.char_indices().nth(SHORT_TEXT_MAX_CHARS) {
        shortened.reason.truncate(end);
        shortened.reason.push_str("...");
    }
    AcceptedTestRemoval {
        path: escape_disguises(&code(&shortened.path)),
        reason: escape_disguises(&prose(&shortened.reason)),
        ..shortened
    }
}

impl ReviewedTestRemovals {
    pub(crate) fn sections(&self) -> [(&'static str, &'static str, &[AcceptedTestRemoval]); 2] {
        [
            (
                "Accepted test removals",
                "accepted_test_removals",
                &self.accepted,
            ),
            (
                "Accepted test removal entries that match no removal",
                "unmatched_test_removals",
                &self.unmatched,
            ),
        ]
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct NewFileBudgetFailure {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) language: Option<String>,
    pub(crate) source_set: String,
    pub(crate) metric: String,
    pub(crate) ratio: Decimal,
    pub(crate) budget: f64,
    pub(crate) files: usize,
}

impl std::fmt::Display for NewFileBudgetFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let language = self
            .language
            .as_deref()
            .map(|language| format!(" {language}"))
            .unwrap_or_default();
        write!(
            formatter,
            "the new-file{language} {} {} ratio {} is over its new-file Budget {}",
            self.source_set, self.metric, self.ratio.0, self.budget
        )
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Regression {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) source_set: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) file: Option<String>,
    pub(crate) metric: String,
    pub(crate) rule: RegressionRule,
    pub(crate) base: Decimal,
    pub(crate) head: Decimal,
    pub(crate) new_findings: usize,
    pub(crate) ratio_rise_limit: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum RegressionRule {
    RatioRise,
    NewFindings,
    #[serde(alias = "numerator_rise_with_new_findings")]
    NumeratorRise,
    PerFileNumeratorRise,
    PerFileNewFindings,
}

impl RegressionRule {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            RegressionRule::RatioRise => "ratio_rise",
            RegressionRule::NewFindings => "new_findings",
            RegressionRule::NumeratorRise => "numerator_rise",
            RegressionRule::PerFileNumeratorRise => "per_file_numerator_rise",
            RegressionRule::PerFileNewFindings => "per_file_new_findings",
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub(super) struct BaseEntry {
    #[serde(rename = "ref")]
    pub(super) git_ref: String,
    pub(super) merge_base: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub(super) enum HeadEntry {
    WorkingTree(String),
    Commit {
        #[serde(rename = "ref")]
        git_ref: String,
        commit: String,
    },
}

pub(crate) type SourceSetChangesSections = PerSourceSet<SourceSetChanges>;

macro_rules! define_source_set_changes {
    ($($opt_field:ident: $opt_ty:ty,)*) => {
        #[derive(Debug, Serialize, Deserialize)]
        pub(crate) struct SourceSetChanges {
            pub(super) erosion: MetricChanges<ErodedFunctionFinding>,
            pub(super) cognitive_complexity: MetricChanges<CognitiveComplexityFinding>,
            pub(super) duplication: DuplicationChanges,
            pub(super) verbosity: MetricChanges<FlaggedLineRow>,
            $(
                #[serde(default, skip_serializing_if = "Option::is_none")]
                pub(crate) $opt_field: Option<MetricChanges<$opt_ty>>,
            )*
            #[serde(default, flatten)]
            pub(super) extra_boundaries: ExtraBoundaryChanges,
            #[serde(default, flatten)]
            pub(super) package_cycles: PackageCyclesChangesSlot,
            #[serde(default, flatten)]
            pub(super) external_metrics: BTreeMap<String, ExternalMetricChanges>,
        }
    };
}

for_optional_source_set_metrics!(define_source_set_changes);

#[derive(Debug, Default, Serialize, Deserialize)]
pub(super) struct ExtraBoundaryChanges {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) client_server_boundaries: Option<MetricChanges<ClientServerBoundaryFindingRow>>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub(super) struct PackageCyclesChangesSlot {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) package_cycles: Option<MetricChanges<PackageCycleFinding>>,
}

#[derive(Debug)]
pub(super) struct DuplicationChanges {
    pub(super) groups: MetricChanges<CloneGroupFinding>,
    pub(super) clone_families: Option<CloneFamilyChanges>,
    pub(super) diverged_clone_siblings: Findings<DivergedCloneSiblingFinding>,
}

#[derive(Debug)]
pub(super) struct CloneFamilyChanges {
    pub(super) new: Findings<CloneFamilyFinding>,
    pub(super) resolved: Findings<CloneFamilyFinding>,
    pub(super) unchanged: usize,
    pub(super) unlisted_clone_family_group_ids: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(super) struct ExternalMetricChanges {
    #[serde(skip)]
    pub(super) name: String,
    #[serde(skip)]
    pub(super) description: String,
    #[serde(flatten)]
    pub(super) changes: MetricChanges<ExternalMetricFinding>,
}

#[derive(Debug)]
pub(crate) struct MetricChanges<T> {
    pub(super) metric_version: u32,
    pub(super) base_ratio: Decimal,
    pub(super) head_ratio: Decimal,
    pub(super) head_budgeted_ratio: BudgetedRatio,
    pub(super) base_numerator: Decimal,
    pub(super) head_numerator: Decimal,
    pub(super) base_file_numerators: BTreeMap<String, Decimal>,
    pub(super) head_file_numerators: BTreeMap<String, Decimal>,
    pub(super) new_findings_by_file: BTreeMap<String, usize>,
    pub(crate) new: Findings<T>,
    pub(super) resolved: Findings<T>,
    pub(super) unchanged: usize,
}

impl<T> Default for MetricChanges<T> {
    fn default() -> MetricChanges<T> {
        MetricChanges {
            metric_version: 1,
            base_ratio: Decimal(0.0),
            head_ratio: Decimal(0.0),
            head_budgeted_ratio: BudgetedRatio::from(0.0),
            base_numerator: Decimal(0.0),
            head_numerator: Decimal(0.0),
            base_file_numerators: BTreeMap::new(),
            head_file_numerators: BTreeMap::new(),
            new_findings_by_file: BTreeMap::new(),
            new: Findings::default(),
            resolved: Findings::default(),
            unchanged: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffCheckFinding {
    pub id: String,
    pub path: String,
    pub line: u32,
    pub kind: String,
    pub detail: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub owners: Vec<String>,
}

impl crate::ownership::OwnedFinding for DiffCheckFinding {
    fn assign_owners(&mut self, codeowners: &codeint_config::Codeowners) {
        self.owners = codeowners.owners_for(&self.path);
    }

    fn owners(&self) -> &[String] {
        &self.owners
    }
}

#[derive(Debug)]
pub struct DiffCheckRuleChanges {
    pub(crate) findings: Findings<DiffCheckFinding>,
}

impl DiffCheckRuleChanges {
    pub fn total_count(&self) -> usize {
        self.findings
            .listed
            .len()
            .saturating_add(self.findings.left_out)
    }
}

impl Serialize for DiffCheckRuleChanges {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("findings", &self.findings.listed)?;
        if self.findings.left_out > 0 {
            map.serialize_entry("left_out", &self.findings.left_out)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for DiffCheckRuleChanges {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct RawDiffCheckRuleChanges {
            findings: Vec<DiffCheckFinding>,
            #[serde(default)]
            left_out: usize,
        }

        let raw = RawDiffCheckRuleChanges::deserialize(deserializer)?;
        Ok(DiffCheckRuleChanges {
            findings: Findings::listing(raw.findings, raw.left_out),
        })
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DiffChecksSection(BTreeMap<DiffCheckRule, DiffCheckRuleChanges>);

impl DiffChecksSection {
    pub fn insert(&mut self, rule: DiffCheckRule, changes: DiffCheckRuleChanges) {
        self.0.insert(rule, changes);
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (DiffCheckRule, &DiffCheckRuleChanges)> {
        self.0.iter().map(|(&rule, changes)| (rule, changes))
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub(super) struct DependenciesChanges {
    pub(super) unused_dependencies: MetricChanges<UnusedDependencyRow>,
    pub(super) unlisted_dependencies: MetricChanges<ImportedDependencyRow>,
    pub(super) dev_in_production_dependencies: MetricChanges<ImportedDependencyRow>,
    pub(super) type_only_dependencies: MetricChanges<ImportedDependencyRow>,
    pub(super) test_only_dependencies: MetricChanges<ImportedDependencyRow>,
    pub(super) unused_optional_dependencies: MetricChanges<UnusedOptionalDependencyRow>,
    #[serde(default)]
    pub(super) dependency_catalogs_and_overrides: MetricChanges<CatalogOverrideRow>,
    #[serde(default)]
    pub(super) unlisted_binaries: MetricChanges<UnlistedBinaryRow>,
}

pub(super) struct DiffMetricSummary<'a> {
    pub(super) key: &'a str,
    pub(super) label: &'a str,
    pub(super) base_ratio: Decimal,
    pub(super) head_ratio: Decimal,
    pub(super) metric_version: u32,
    pub(super) head_budgeted_ratio: BudgetedRatio,
    pub(super) new_count: usize,
    pub(super) resolved_count: usize,
    pub(super) unchanged: usize,
}

impl<T> MetricChanges<T> {
    fn summary<'a>(&'a self, key: &'a str, label: &'a str) -> DiffMetricSummary<'a> {
        DiffMetricSummary {
            key,
            label,
            base_ratio: self.base_ratio,
            head_ratio: self.head_ratio,
            metric_version: self.metric_version,
            head_budgeted_ratio: self.head_budgeted_ratio,
            new_count: self.new.listed.len().saturating_add(self.new.left_out),
            resolved_count: self
                .resolved
                .listed
                .len()
                .saturating_add(self.resolved.left_out),
            unchanged: self.unchanged,
        }
    }
}

impl SourceSetChanges {
    pub(super) fn metric_summaries(&self) -> Vec<DiffMetricSummary<'_>> {
        let mut summaries = vec![
            self.erosion.summary(Metric::Erosion.key(), "Erosion"),
            self.cognitive_complexity
                .summary(Metric::CognitiveComplexity.key(), "Cognitive complexity"),
            self.duplication
                .groups
                .summary(Metric::Duplication.key(), "Duplication"),
            self.verbosity.summary(Metric::Verbosity.key(), "Verbosity"),
        ];
        macro_rules! push_opt_summary {
            ($($field:ident : $metric:expr, $label:literal),+ $(,)?) => {
                $(if let Some(item) = &self.$field {
                    summaries.push(item.summary($metric.key(), $label));
                })+
            };
        }
        push_opt_summary! {
            import_cycles: Metric::ImportCycles, "Import cycles",
            boundaries: Metric::Boundaries, "Boundaries",
            orphan_files: Metric::OrphanFiles, "Orphan files",
            unresolved_imports: Metric::UnresolvedImports, "Unresolved imports",
            unused_exports: Metric::UnusedExports, "Unused exports",
            unused_members: Metric::UnusedMembers, "Unused members",
            export_hygiene: Metric::ExportHygiene, "Export hygiene",
            file_size: Metric::FileSize, "File size",
            function_size: Metric::FunctionSize, "Function size",
            hazards: Metric::Hazards, "Hazards",
            policies: Metric::Policies, "Policies",
        }
        if let Some(package_cycles) = &self.package_cycles.package_cycles {
            summaries.push(package_cycles.summary(Metric::PackageCycles.key(), "Package cycles"));
        }
        if let Some(item) = &self.extra_boundaries.client_server_boundaries {
            summaries.push(item.summary(
                Metric::ClientServerBoundaries.key(),
                "Client-server boundaries",
            ));
        }
        for (key, external) in &self.external_metrics {
            summaries.push(
                external
                    .changes
                    .summary(key.as_str(), external.name.as_str()),
            );
        }
        summaries
    }
}

impl DependenciesChanges {
    pub(super) fn metric_summaries(&self) -> [DiffMetricSummary<'_>; 8] {
        [
            self.unused_dependencies
                .summary(Metric::UnusedDependencies.key(), "Unused dependencies"),
            self.unlisted_dependencies
                .summary(Metric::UnlistedDependencies.key(), "Unlisted dependencies"),
            self.dev_in_production_dependencies.summary(
                Metric::DevInProductionDependencies.key(),
                "Dev dependencies in production",
            ),
            self.type_only_dependencies
                .summary(Metric::TypeOnlyDependencies.key(), "Type-only dependencies"),
            self.test_only_dependencies
                .summary(Metric::TestOnlyDependencies.key(), "Test-only dependencies"),
            self.unused_optional_dependencies.summary(
                Metric::UnusedOptionalDependencies.key(),
                "Unused optional dependencies",
            ),
            self.dependency_catalogs_and_overrides.summary(
                Metric::DependencyCatalogsAndOverrides.key(),
                "Dependency catalogs and overrides",
            ),
            self.unlisted_binaries
                .summary(Metric::UnlistedBinaries.key(), "Unlisted binaries"),
        ]
    }
}

impl_ratchet_metrics_source!(SourceSetChanges => head_ratio, DependenciesChanges => head_ratio);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EditedLineRange {
    pub start: u32,
    pub end: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BaseFileEdits {
    pub changed_lines: Vec<EditedLineRange>,
    pub insertions_after: Vec<u32>,
}

impl BaseFileEdits {
    pub fn overlaps(&self, start_line: u32, end_line: u32) -> bool {
        self.changed_lines
            .iter()
            .any(|range| range.start <= end_line && range.end >= start_line)
            || self
                .insertions_after
                .iter()
                .any(|&line| line >= start_line && line < end_line)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BaseDiffEdits {
    pub edited_files: BTreeMap<String, BaseFileEdits>,
    pub deleted_files: BTreeSet<String>,
}

pub struct DiffReportOptions<'a> {
    pub findings: FindingsShown,
    pub budgets: &'a Budgets,
    pub new_file_budgets: Option<&'a Budgets>,
    pub new_files: Option<CommitMeasurement>,
    pub changed_files: BTreeSet<String>,
    pub renames: BTreeMap<String, String>,
    pub limits: &'a RegressionLimits,
    pub ownership: OwnershipOptions<'a>,
    pub baseline: Option<&'a Baseline>,
    pub include_test_gap_note: bool,
    pub include_mutation_gap_note: bool,
    pub diverged_clone_siblings: bool,
    pub base_edits: BaseDiffEdits,
    pub diff_checks: BTreeMap<DiffCheckRule, Vec<DiffCheckFinding>>,
    pub test_removals: ReviewedTestRemovals,
}

impl<'a> DiffReportOptions<'a> {
    pub fn new(
        findings: FindingsShown,
        budgets: &'a Budgets,
        limits: &'a RegressionLimits,
    ) -> DiffReportOptions<'a> {
        DiffReportOptions {
            findings,
            budgets,
            new_file_budgets: None,
            new_files: None,
            changed_files: BTreeSet::new(),
            renames: BTreeMap::new(),
            limits,
            ownership: OwnershipOptions::default(),
            baseline: None,
            include_test_gap_note: false,
            include_mutation_gap_note: false,
            diverged_clone_siblings: false,
            base_edits: BaseDiffEdits::default(),
            diff_checks: BTreeMap::new(),
            test_removals: ReviewedTestRemovals::default(),
        }
    }
}

impl<T: Serialize> Serialize for MetricChanges<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        serialize_metric_changes_fields(&mut map, self)?;
        map.end()
    }
}

impl Serialize for DuplicationChanges {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        serialize_metric_changes_fields(&mut map, &self.groups)?;
        if let Some(clone_families) = &self.clone_families {
            map.serialize_entry("clone_families", clone_families)?;
        }
        if !self.diverged_clone_siblings.listed.is_empty() {
            map.serialize_entry(
                "diverged_clone_siblings",
                &self.diverged_clone_siblings.listed,
            )?;
            if self.diverged_clone_siblings.left_out > 0 {
                map.serialize_entry(
                    "diverged_clone_siblings_left_out",
                    &self.diverged_clone_siblings.left_out,
                )?;
            }
        }
        map.end()
    }
}

impl Serialize for CloneFamilyChanges {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        serialize_diff_findings(&mut map, &self.new, &self.resolved, self.unchanged)?;
        if !self.unlisted_clone_family_group_ids.is_empty() {
            map.serialize_entry(
                "unlisted_clone_family_group_ids",
                &self.unlisted_clone_family_group_ids,
            )?;
        }
        map.end()
    }
}

fn serialize_metric_changes_fields<M: SerializeMap, T: Serialize>(
    map: &mut M,
    changes: &MetricChanges<T>,
) -> Result<(), M::Error> {
    map.serialize_entry("base_ratio", &changes.base_ratio)?;
    map.serialize_entry("head_ratio", &changes.head_ratio)?;
    map.serialize_entry("metric_version", &changes.metric_version)?;
    serialize_diff_findings(map, &changes.new, &changes.resolved, changes.unchanged)
}

fn serialize_diff_findings<M: SerializeMap, T: Serialize>(
    map: &mut M,
    new: &Findings<T>,
    resolved: &Findings<T>,
    unchanged: usize,
) -> Result<(), M::Error> {
    map.serialize_entry("new", &new.listed)?;
    if new.left_out > 0 {
        map.serialize_entry("new_left_out", &new.left_out)?;
    }
    map.serialize_entry("resolved", &resolved.listed)?;
    if resolved.left_out > 0 {
        map.serialize_entry("resolved_left_out", &resolved.left_out)?;
    }
    map.serialize_entry("unchanged", &unchanged)
}

#[derive(Deserialize)]
struct RawDiffFindings<T> {
    new: Vec<T>,
    #[serde(default)]
    new_left_out: usize,
    resolved: Vec<T>,
    #[serde(default)]
    resolved_left_out: usize,
    unchanged: usize,
}

impl<T> RawDiffFindings<T> {
    fn into_parts(self) -> (Findings<T>, Findings<T>, usize) {
        (
            Findings::listing(self.new, self.new_left_out),
            Findings::listing(self.resolved, self.resolved_left_out),
            self.unchanged,
        )
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for MetricChanges<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct RawMetricChanges<T> {
            #[serde(default = "crate::sections::default_metric_version")]
            metric_version: u32,
            base_ratio: Decimal,
            head_ratio: Decimal,
            #[serde(flatten)]
            findings: RawDiffFindings<T>,
        }

        let raw = RawMetricChanges::<T>::deserialize(deserializer)?;
        let (new, resolved, unchanged) = raw.findings.into_parts();
        Ok(MetricChanges {
            metric_version: raw.metric_version,
            base_ratio: raw.base_ratio,
            head_ratio: raw.head_ratio,
            head_budgeted_ratio: BudgetedRatio::from(raw.head_ratio.0),
            base_numerator: Decimal(0.0),
            head_numerator: Decimal(0.0),
            base_file_numerators: BTreeMap::new(),
            head_file_numerators: BTreeMap::new(),
            new_findings_by_file: BTreeMap::new(),
            new,
            resolved,
            unchanged,
        })
    }
}

impl<'de> Deserialize<'de> for CloneFamilyChanges {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct RawCloneFamilyChanges {
            #[serde(flatten)]
            findings: RawDiffFindings<CloneFamilyFinding>,
            #[serde(default)]
            unlisted_clone_family_group_ids: Vec<String>,
        }

        let raw = RawCloneFamilyChanges::deserialize(deserializer)?;
        let (new, resolved, unchanged) = raw.findings.into_parts();
        Ok(CloneFamilyChanges {
            new,
            resolved,
            unchanged,
            unlisted_clone_family_group_ids: raw.unlisted_clone_family_group_ids,
        })
    }
}

impl<'de> Deserialize<'de> for DuplicationChanges {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct RawDuplicationChanges {
            #[serde(default = "crate::sections::default_metric_version")]
            metric_version: u32,
            base_ratio: Decimal,
            head_ratio: Decimal,
            #[serde(default)]
            clone_families: Option<CloneFamilyChanges>,
            #[serde(default)]
            diverged_clone_siblings: Vec<DivergedCloneSiblingFinding>,
            #[serde(default)]
            diverged_clone_siblings_left_out: usize,
            #[serde(flatten)]
            findings: RawDiffFindings<CloneGroupFinding>,
        }

        let raw = RawDuplicationChanges::deserialize(deserializer)?;
        let (new, resolved, unchanged) = raw.findings.into_parts();
        Ok(DuplicationChanges {
            groups: MetricChanges {
                metric_version: raw.metric_version,
                base_ratio: raw.base_ratio,
                head_ratio: raw.head_ratio,
                head_budgeted_ratio: BudgetedRatio::from(raw.head_ratio.0),
                base_numerator: Decimal(0.0),
                head_numerator: Decimal(0.0),
                base_file_numerators: BTreeMap::new(),
                head_file_numerators: BTreeMap::new(),
                new_findings_by_file: BTreeMap::new(),
                new,
                resolved,
                unchanged,
            },
            clone_families: raw.clone_families,
            diverged_clone_siblings: Findings::listing(
                raw.diverged_clone_siblings,
                raw.diverged_clone_siblings_left_out,
            ),
        })
    }
}
