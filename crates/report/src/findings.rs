use std::collections::{BTreeMap, HashSet};

use codeint_config::{Codeowners, FindingAnchor};
use codeint_metrics::{
    BoundaryFinding, ClientServerBoundaryDetails, ClientServerBoundaryFinding, CloneFamily,
    CloneGroup, ComplexFunction, CrapFinding, ErodedFunction, ExportHygieneFinding,
    FlaggedLineFinding, Fragment, HazardLineFinding, ImportCycle, MutationGapFinding,
    OrphanFileFinding, OversizedFile, OversizedFunction, PackageCycle, PolicyFinding,
    TestGapFinding, UnresolvedImport, UnresolvedImportFinding, UnusedExportFinding,
    UnusedMemberFinding,
};
use codeint_model::{ExternalFinding, Metric, RepoPath, SkippedFile};
use serde::{Deserialize, Serialize};

use crate::baseline::{id_and_anchor, single_path_id_and_anchor};
use crate::dependencies::{
    CatalogOverrideRow, ImportedDependencyRow, UnlistedBinaryRow, UnusedDependencyRow,
    UnusedOptionalDependencyRow,
};
use crate::finding_actions::{
    boundary_remediation, clone_family_remediation, external_metric_remediation,
    metric_remediation, orphan_file_remediation, policy_remediation,
};
use crate::ownership::OwnedFinding;
use crate::render::{Decimal, FindingKind};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileDiagnosticEntry {
    pub path: String,
    pub line: u32,
    pub kind: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScopeSummaryEntry {
    pub language: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dialect: Option<String>,
    pub kind: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HazardLineRow {
    pub id: String,
    pub path: String,
    pub line: u32,
    pub rule: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub owners: Vec<String>,
    #[serde(default)]
    pub actions: Vec<String>,
    #[serde(default)]
    pub auto_fixable: bool,
    #[serde(skip)]
    pub(crate) anchor: Option<FindingAnchor>,
}

crate_structs! {
    @function_finding
    #[derive(Debug, Serialize, Deserialize)]
    struct ErodedFunctionFinding {
        cyclomatic_complexity: u32,
        cognitive_complexity: u32,
        source_lines: u32,
        function_mass: Decimal,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct CognitiveComplexityFinding {
        cognitive_complexity: u32,
        cyclomatic_complexity: u32,
        source_lines: u32,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    struct TestGapFindingRow {
        function_mass: Decimal,
        untested_share: Decimal,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    struct CrapFindingRow {
        cyclomatic_complexity: u32,
        coverage: Decimal,
        crap: Decimal,
        function_mass: Decimal,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    struct OversizedFunctionRow {
        source_lines: u32,
        excess_lines: u32,
        max_source_lines: u32,
    }
}

crate_structs! {
    @function_finding
    #[derive(Debug, Clone, Serialize, Deserialize)]
    struct MutationGapFindingRow {
        surviving_mutants: u32,
        killed_mutants: u32,
        total_mutants: u32,
        surviving_ratio: Decimal,
    }
}

crate_structs! {
    @finding
    #[derive(Debug, Serialize, Deserialize)]
    struct CloneGroupFinding {
        tokens: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        similarity: Option<Decimal>,
        locations: Vec<CloneLocation>,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    struct CloneFamilyFinding {
        duplicated_lines: u64,
        clone_group_ids: Vec<String>,
        locations: Vec<CloneLocation>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct FlaggedLineRow {
        path: String,
        line: u32,
        rule: String,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct ImportCycleFinding {
        modules: Vec<String>,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    struct PackageCycleFinding {
        packages: Vec<String>,
        edges: Vec<PackageCycleEdgeRow>,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    struct OrphanFileRow {
        path: String,
        kind: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        test_importers: Vec<String>,
        message: String,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    struct ExternalMetricFinding {
        path: String,
        line: u32,
        #[serde(skip_serializing_if = "Option::is_none")]
        end_line: Option<u32>,
        message: String,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    struct OversizedFileRow {
        path: String,
        source_lines: u32,
        excess_lines: u32,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    struct ClientServerBoundaryFindingRow {
        kind: String,
        path: String,
        #[serde(flatten)]
        details: ClientServerBoundaryRowDetails,
        message: String,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    struct PolicyFindingRow {
        path: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        line: Option<u32>,
        kind: String,
        target: String,
        reason: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        replacement: Option<String>,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    struct UnusedExportRow {
        path: String,
        line: u32,
        name: String,
        kind: String,
        message: String,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    struct UnresolvedImportFindingRow {
        importer: String,
        specifier: String,
        reason: String,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    struct UnusedMemberRow {
        path: String,
        line: u32,
        owner: String,
        member: String,
        kind: String,
        message: String,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    struct ExportHygieneRow {
        path: String,
        line: u32,
        name: String,
        kind: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        related_paths: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        aliases: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        leaked_type: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        test_importers: Vec<String>,
        message: String,
    }
}

crate_structs! {
    @finding_opt_strings
    #[derive(Debug, Clone, Serialize, Deserialize)]
    struct BoundaryFindingRow {
        required {
            kind: String,
            importer: String,
            message: String,
        }
        optional {
            target,
            external_package,
            specifier,
            source_zone,
            target_zone,
            reason,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub(crate) enum ClientServerBoundaryRowDetails {
    EnvLeak {
        reading_file: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        line: Option<u32>,
        env_vars: Vec<String>,
        import_path: Vec<String>,
    },
    MixedBarrel {
        client_exports: Vec<String>,
        server_exports: Vec<String>,
    },
}

impl ClientServerBoundaryFindingRow {
    pub(crate) fn line(&self) -> Option<u32> {
        match &self.details {
            ClientServerBoundaryRowDetails::EnvLeak { line, .. } => *line,
            ClientServerBoundaryRowDetails::MixedBarrel { .. } => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct ThresholdOverrideRow {
    pub(crate) path: String,
    pub(crate) matched_functions: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) function: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) max_source_lines: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) max_cyclomatic_complexity: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) max_cognitive_complexity: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) max_crap: Option<f64>,
}

impl ThresholdOverrideRow {
    pub(crate) fn format_limits(&self) -> String {
        let mut parts: Vec<String> = [
            ("max_source_lines", self.max_source_lines),
            ("max_cyclomatic_complexity", self.max_cyclomatic_complexity),
            ("max_cognitive_complexity", self.max_cognitive_complexity),
        ]
        .into_iter()
        .filter_map(|(key, value)| value.map(|limit| format!("{key}={limit}")))
        .collect();
        if let Some(limit) = self.max_crap {
            parts.push(format!("max_crap={limit}"));
        }
        parts.join(", ")
    }
}

crate_structs! {
    #[derive(Debug, Clone, Serialize, Deserialize)]
    struct PackageCycleEdgeRow {
        from_package: String,
        to_package: String,
        from_file: String,
        to_file: String,
    }

    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
    struct CloneLocation {
        path: String,
        start_line: u32,
        end_line: u32,
    }

    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    struct DivergedCloneSiblingFinding {
        id: String,
        base_clone_group_id: String,
        edited: Vec<CloneLocation>,
        unchanged: Vec<CloneLocation>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        owners: Vec<String>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct UnresolvedImportRow {
        importer: String,
        specifier: String,
        reason: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        owners: Vec<String>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct SkippedEntry {
        path: String,
        reason: String,
    }
}

macro_rules! impl_finding_kind {
    ($($ty:ty),+ $(,)?) => {
        $(
            impl FindingKind for $ty {
                const LIST_KEY: &'static str = "findings";
            }
        )+
    };
}

impl_finding_kind!(
    ErodedFunctionFinding,
    CognitiveComplexityFinding,
    FlaggedLineRow,
    ImportCycleFinding,
    PackageCycleFinding,
    ExternalMetricFinding,
    BoundaryFindingRow,
    UnusedDependencyRow,
    UnusedOptionalDependencyRow,
    ImportedDependencyRow,
    CatalogOverrideRow,
    UnlistedBinaryRow,
    OrphanFileRow,
    UnresolvedImportFindingRow,
    UnusedExportRow,
    UnusedMemberRow,
    ExportHygieneRow,
    OversizedFileRow,
    OversizedFunctionRow,
    ClientServerBoundaryFindingRow,
    TestGapFindingRow,
    MutationGapFindingRow,
    CrapFindingRow,
    HazardLineRow,
    PolicyFindingRow,
);

impl FindingKind for CloneGroupFinding {
    const LIST_KEY: &'static str = "clone_groups";
}

impl FindingKind for CloneFamilyFinding {
    const LIST_KEY: &'static str = "clone_families";
    const LEFT_OUT_KEY: &'static str = "clone_families_left_out";
    const SKIP_WHEN_EMPTY: bool = true;
}

impl FindingKind for UnresolvedImportRow {
    const LIST_KEY: &'static str = "imports";
    const LEFT_OUT_KEY: &'static str = "imports_left_out";
}

macro_rules! impl_single_path_owner {
    ($ty:ty, $field:ident) => {
        impl OwnedFinding for $ty {
            fn assign_owners(&mut self, codeowners: &Codeowners) {
                self.owners = codeowners.owners_for(&self.$field);
            }

            fn owners(&self) -> &[String] {
                &self.owners
            }
        }
    };
}

macro_rules! impl_multi_path_owner {
    ($ty:ty, |$self:ident| $paths:expr) => {
        impl OwnedFinding for $ty {
            fn assign_owners(&mut $self, codeowners: &Codeowners) {
                $self.owners = codeowners.owners_for_many($paths);
            }

            fn owners(&self) -> &[String] {
                &self.owners
            }
        }
    };
}

impl_single_path_owner!(ErodedFunctionFinding, path);
impl_single_path_owner!(CognitiveComplexityFinding, path);
impl_single_path_owner!(FlaggedLineRow, path);
impl_single_path_owner!(UnresolvedImportRow, importer);
impl_single_path_owner!(ExternalMetricFinding, path);
impl_single_path_owner!(BoundaryFindingRow, importer);
impl_single_path_owner!(OrphanFileRow, path);
impl_single_path_owner!(UnresolvedImportFindingRow, importer);
impl_single_path_owner!(UnusedExportRow, path);
impl_single_path_owner!(UnusedMemberRow, path);
impl_single_path_owner!(OversizedFileRow, path);
impl_single_path_owner!(OversizedFunctionRow, path);
impl_single_path_owner!(ClientServerBoundaryFindingRow, path);
impl_single_path_owner!(TestGapFindingRow, path);
impl_single_path_owner!(MutationGapFindingRow, path);
impl_single_path_owner!(CrapFindingRow, path);
impl_single_path_owner!(HazardLineRow, path);
impl_single_path_owner!(PolicyFindingRow, path);
impl_single_path_owner!(ExportHygieneRow, path);

impl_multi_path_owner!(CloneGroupFinding, |self| {
    self.locations.iter().map(|loc| loc.path.as_str())
});
impl_multi_path_owner!(CloneFamilyFinding, |self| {
    self.locations.iter().map(|loc| loc.path.as_str())
});
impl_multi_path_owner!(DivergedCloneSiblingFinding, |self| {
    self.edited
        .iter()
        .chain(&self.unchanged)
        .map(|loc| loc.path.as_str())
});
impl_multi_path_owner!(ImportCycleFinding, |self| {
    self.modules.iter().map(String::as_str)
});
impl_multi_path_owner!(PackageCycleFinding, |self| {
    self.edges
        .iter()
        .flat_map(|edge| [edge.from_file.as_str(), edge.to_file.as_str()])
});

macro_rules! impl_line_rule_row {
    ($from:ty, $to:ident, $metric:expr) => {
        impl From<&$from> for $to {
            fn from(finding: &$from) -> $to {
                let path = finding.path.to_string();
                let (id, anchor) = id_and_anchor(finding.id, finding.context, vec![path.clone()]);
                let (actions, auto_fixable) = metric_remediation($metric).to_fields();
                $to {
                    id,
                    path,
                    line: finding.line,
                    rule: finding.rule.clone(),
                    owners: Vec::new(),
                    actions,
                    auto_fixable,
                    anchor,
                }
            }
        }
    };
}

impl_line_rule_row!(FlaggedLineFinding, FlaggedLineRow, Metric::Verbosity);
impl_line_rule_row!(HazardLineFinding, HazardLineRow, Metric::Hazards);

macro_rules! impl_span_finding {
    ($from:ty, $to:ident, $metric:expr, |$arg:ident| { $($extra_field:ident: $extra_expr:expr,)* }) => {
        impl From<&$from> for $to {
            fn from($arg: &$from) -> $to {
                let path = $arg.path.to_string();
                let (id, anchor) = id_and_anchor($arg.id, $arg.context, vec![path.clone()]);
                let (actions, auto_fixable) = metric_remediation($metric).to_fields();
                $to {
                    id,
                    path,
                    line: $arg.line,
                    end_line: $arg.end_line,
                    name: $arg.name.clone(),
                    $($extra_field: $extra_expr,)*
                    owners: Vec::new(),
                    actions,
                    auto_fixable,
                    anchor,
                }
            }
        }
    };
}

macro_rules! impl_function_finding {
    ($from:ty, $to:ident, $metric:expr, |$arg:ident| { $($extra_field:ident: $extra_expr:expr,)* }) => {
        impl_span_finding!($from, $to, $metric, |$arg| {
            cyclomatic_complexity: $arg.cyclomatic_complexity,
            cognitive_complexity: $arg.cognitive_complexity,
            source_lines: $arg.source_lines,
            $($extra_field: $extra_expr,)*
        });
    };
}

impl_function_finding!(ErodedFunction, ErodedFunctionFinding, Metric::Erosion, |function| {
    function_mass: Decimal::rounded(function.function_mass),
});
impl_function_finding!(
    ComplexFunction,
    CognitiveComplexityFinding,
    Metric::CognitiveComplexity,
    |function| {}
);

fn clone_locations_and_anchor(
    id: codeint_metrics::FindingId,
    context: codeint_metrics::FindingContext,
    fragments: &[Fragment],
) -> (String, Vec<CloneLocation>, Option<FindingAnchor>) {
    let locations: Vec<CloneLocation> = fragments.iter().map(CloneLocation::new).collect();
    let paths = locations.iter().map(|loc| loc.path.clone()).collect();
    let (id, anchor) = id_and_anchor(id, context, paths);
    (id, locations, anchor)
}

fn to_strings<T: ToString>(items: &[T]) -> Vec<String> {
    items.iter().map(ToString::to_string).collect()
}

fn repo_path_strings(paths: &[RepoPath]) -> Vec<String> {
    to_strings(paths)
}

macro_rules! finding_row {
    (@single_path $ty:ident, $finding:expr, $metric:expr, { $($field:ident $(: $val:expr)?),* $(,)? }) => {{
        let (id, path, anchor) =
            single_path_id_and_anchor($finding.id, $finding.context, &$finding.path);
        finding_row!($ty, id, anchor, metric_remediation($metric), {
            path,
            $($field $(: $val)?,)*
        })
    }};
    ($ty:ident, $id:expr, $anchor:expr, $remediation:expr, { $($field:ident $(: $val:expr)?),* $(,)? }) => {{
        let (actions, auto_fixable) = $remediation.to_fields();
        $ty {
            id: $id,
            $($field $(: $val)?,)*
            owners: Vec::new(),
            actions,
            auto_fixable,
            anchor: $anchor,
        }
    }};
}

impl From<&CloneGroup> for CloneGroupFinding {
    fn from(group: &CloneGroup) -> CloneGroupFinding {
        let (id, locations, anchor) =
            clone_locations_and_anchor(group.id, group.context, &group.fragments);
        finding_row!(CloneGroupFinding, id, anchor, metric_remediation(Metric::Duplication), {
            tokens: group.tokens,
            similarity: group.similarity.map(Decimal::rounded),
            locations,
        })
    }
}

impl From<&CloneFamily> for CloneFamilyFinding {
    fn from(family: &CloneFamily) -> CloneFamilyFinding {
        let (id, locations, anchor) =
            clone_locations_and_anchor(family.id, family.context, &family.fragments);
        finding_row!(CloneFamilyFinding, id, anchor, clone_family_remediation(), {
            duplicated_lines: family.duplicated_lines,
            clone_group_ids: to_strings(&family.clone_group_ids),
            locations,
        })
    }
}

impl CloneLocation {
    fn new(fragment: &Fragment) -> CloneLocation {
        CloneLocation {
            path: fragment.path.to_string(),
            start_line: fragment.start_line,
            end_line: fragment.end_line,
        }
    }
}

pub(crate) fn clustered_clone_group_ids(families: &[CloneFamilyFinding]) -> HashSet<String> {
    families
        .iter()
        .flat_map(|family| family.clone_group_ids.iter().cloned())
        .collect()
}

pub(crate) fn unlisted_clone_family_group_ids(
    listed_groups: &[CloneGroupFinding],
    listed_families: &[CloneFamilyFinding],
    all_clustered: &HashSet<String>,
) -> Vec<String> {
    if all_clustered.is_empty() {
        return Vec::new();
    }
    let listed_clustered: HashSet<&str> = listed_families
        .iter()
        .flat_map(|family| family.clone_group_ids.iter().map(String::as_str))
        .collect();
    listed_groups
        .iter()
        .filter(|group| {
            let id = group.id.as_str();
            all_clustered.contains(id) && !listed_clustered.contains(id)
        })
        .map(|group| group.id.clone())
        .collect()
}

impl_span_finding!(TestGapFinding, TestGapFindingRow, Metric::TestGap, |finding| {
    function_mass: Decimal::rounded(finding.function_mass),
    untested_share: Decimal::rounded(finding.untested_share),
});

impl_span_finding!(MutationGapFinding, MutationGapFindingRow, Metric::MutationGap, |finding| {
    surviving_mutants: finding.surviving_mutants,
    killed_mutants: finding.killed_mutants,
    total_mutants: finding.total_mutants,
    surviving_ratio: Decimal::rounded(finding.surviving_ratio),
});

impl From<&CrapFinding> for CrapFindingRow {
    fn from(finding: &CrapFinding) -> CrapFindingRow {
        let (id, path, anchor) =
            single_path_id_and_anchor(finding.id, finding.context, &finding.path);
        let (actions, auto_fixable) = metric_remediation(Metric::Crap).to_fields();
        CrapFindingRow {
            crap: Decimal::rounded(finding.crap),
            cyclomatic_complexity: finding.cyclomatic_complexity,
            coverage: Decimal::rounded(finding.coverage),
            function_mass: Decimal::rounded(finding.function_mass),
            line: finding.line,
            end_line: finding.end_line,
            name: finding.name.clone(),
            path,
            id,
            owners: Vec::new(),
            actions,
            auto_fixable,
            anchor,
        }
    }
}

impl From<&ImportCycle> for ImportCycleFinding {
    fn from(cycle: &ImportCycle) -> ImportCycleFinding {
        let modules = repo_path_strings(cycle.modules());
        let (id, anchor) = id_and_anchor(cycle.id(), cycle.context(), modules.clone());
        let (actions, auto_fixable) = metric_remediation(Metric::ImportCycles).to_fields();
        ImportCycleFinding {
            id,
            modules,
            owners: Vec::new(),
            actions,
            auto_fixable,
            anchor,
        }
    }
}

impl From<&BoundaryFinding> for BoundaryFindingRow {
    fn from(finding: &BoundaryFinding) -> BoundaryFindingRow {
        let importer = finding.importer.to_string();
        let target = finding.target.as_ref().map(RepoPath::to_string);
        let mut paths = vec![importer.clone()];
        if let Some(target_path) = target.as_ref() {
            paths.push(target_path.clone());
        }
        let (id, anchor) = id_and_anchor(finding.id, finding.context, paths);
        let (actions, auto_fixable) = boundary_remediation(finding.kind).to_fields();
        BoundaryFindingRow {
            id,
            kind: finding.kind.key().to_owned(),
            importer,
            target,
            external_package: finding.external_package.clone(),
            specifier: finding.specifier.clone(),
            source_zone: finding.source_zone.clone(),
            target_zone: finding.target_zone.clone(),
            reason: finding.reason.clone(),
            message: finding.message.clone(),
            owners: Vec::new(),
            actions,
            auto_fixable,
            anchor,
        }
    }
}

impl From<&SkippedFile> for SkippedEntry {
    fn from(file: &SkippedFile) -> SkippedEntry {
        SkippedEntry {
            path: file.path.to_string(),
            reason: file.reason.clone(),
        }
    }
}

impl From<&OrphanFileFinding> for OrphanFileRow {
    fn from(
        OrphanFileFinding {
            id,
            context,
            path,
            kind,
            test_importers,
            message,
        }: &OrphanFileFinding,
    ) -> OrphanFileRow {
        let (id, path, anchor) = single_path_id_and_anchor(*id, *context, path);
        let (actions, auto_fixable) = orphan_file_remediation(*kind).to_fields();
        OrphanFileRow {
            id,
            path,
            kind: kind.key().to_owned(),
            test_importers: repo_path_strings(test_importers),
            message: message.clone(),
            owners: Vec::new(),
            actions,
            auto_fixable,
            anchor,
        }
    }
}

macro_rules! impl_single_path_finding {
    ($from:ty, $to:ident, $metric:expr, |$finding:ident| { $($field:ident: $expr:expr,)* }) => {
        impl From<&$from> for $to {
            fn from($finding: &$from) -> $to {
                finding_row!(@single_path $to, $finding, $metric, {
                    $($field: $expr,)*
                })
            }
        }
    };
}

impl From<&UnresolvedImportFinding> for UnresolvedImportFindingRow {
    fn from(
        UnresolvedImportFinding {
            importer,
            specifier,
            reason,
            id,
            context,
        }: &UnresolvedImportFinding,
    ) -> UnresolvedImportFindingRow {
        let (finding_id, path, anchor) = single_path_id_and_anchor(*id, *context, importer);
        let (actions, auto_fixable) = metric_remediation(Metric::UnresolvedImports).to_fields();
        UnresolvedImportFindingRow {
            id: finding_id,
            importer: path,
            specifier: specifier.clone(),
            reason: reason.clone(),
            owners: Vec::new(),
            actions,
            auto_fixable,
            anchor,
        }
    }
}

impl_single_path_finding!(UnusedExportFinding, UnusedExportRow, Metric::UnusedExports, |finding| {
    line: finding.line,
    name: finding.name.clone(),
    kind: finding.kind.key().to_owned(),
    message: finding.message.clone(),
});

impl_single_path_finding!(ExportHygieneFinding, ExportHygieneRow, Metric::ExportHygiene, |finding| {
    line: finding.line,
    name: finding.name.clone(),
    kind: finding.kind.key().to_owned(),
    related_paths: repo_path_strings(&finding.related_paths),
    aliases: finding.aliases.clone(),
    leaked_type: finding.leaked_type.clone(),
    test_importers: repo_path_strings(&finding.test_importers),
    message: finding.message.clone(),
});

impl_single_path_finding!(UnusedMemberFinding, UnusedMemberRow, Metric::UnusedMembers, |finding| {
    line: finding.line,
    owner: finding.owner.clone(),
    member: finding.member.clone(),
    kind: finding.kind.key().to_owned(),
    message: finding.message.clone(),
});

impl_single_path_finding!(OversizedFile, OversizedFileRow, Metric::FileSize, |finding| {
    source_lines: finding.source_lines,
    excess_lines: finding.excess_lines,
});

impl_single_path_finding!(OversizedFunction, OversizedFunctionRow, Metric::FunctionSize, |finding| {
    line: finding.line,
    end_line: finding.end_line,
    name: finding.name.clone(),
    source_lines: finding.source_lines,
    excess_lines: finding.excess_lines,
    max_source_lines: finding.max_source_lines,
});

impl From<&ClientServerBoundaryFinding> for ClientServerBoundaryFindingRow {
    fn from(finding: &ClientServerBoundaryFinding) -> ClientServerBoundaryFindingRow {
        let (id, path, anchor) =
            single_path_id_and_anchor(finding.id, finding.context, &finding.path);
        let details = match &finding.details {
            ClientServerBoundaryDetails::ServerEnvLeak {
                reading_file,
                line,
                env_vars,
                import_path,
            } => ClientServerBoundaryRowDetails::EnvLeak {
                reading_file: reading_file.to_string(),
                line: *line,
                env_vars: env_vars.clone(),
                import_path: import_path.iter().map(ToString::to_string).collect(),
            },
            ClientServerBoundaryDetails::MixedClientServerBarrel {
                client_exports,
                server_exports,
            } => ClientServerBoundaryRowDetails::MixedBarrel {
                client_exports: client_exports.iter().map(ToString::to_string).collect(),
                server_exports: server_exports.iter().map(ToString::to_string).collect(),
            },
        };
        let (actions, auto_fixable) =
            metric_remediation(Metric::ClientServerBoundaries).to_fields();
        ClientServerBoundaryFindingRow {
            id,
            kind: finding.kind.key().to_owned(),
            path,
            details,
            message: finding.message.clone(),
            owners: Vec::new(),
            actions,
            auto_fixable,
            anchor,
        }
    }
}

impl From<&ExternalFinding> for ExternalMetricFinding {
    fn from(finding: &ExternalFinding) -> ExternalMetricFinding {
        let anchor = Some(FindingAnchor {
            id: finding.id.clone(),
            content: None,
            body: None,
            paths: Vec::new(),
            before: None,
            after: None,
            line: Some(finding.line),
            clone_lines: Vec::new(),
        });
        let (actions, auto_fixable) = external_metric_remediation().to_fields();
        ExternalMetricFinding {
            id: finding.id.clone(),
            path: finding.path.to_string(),
            line: finding.line,
            end_line: finding.end_line,
            message: finding.message.clone(),
            owners: Vec::new(),
            actions,
            auto_fixable,
            anchor,
        }
    }
}

impl From<&PackageCycle> for PackageCycleFinding {
    fn from(cycle: &PackageCycle) -> PackageCycleFinding {
        let (id, anchor) = id_and_anchor(cycle.id(), cycle.context(), Vec::new());
        let (actions, auto_fixable) = metric_remediation(Metric::PackageCycles).to_fields();
        let edges = cycle
            .edges()
            .iter()
            .map(|edge| PackageCycleEdgeRow {
                from_package: edge.from_package.clone(),
                to_package: edge.to_package.clone(),
                from_file: edge.from_file.to_string(),
                to_file: edge.to_file.to_string(),
            })
            .collect();
        PackageCycleFinding {
            id,
            packages: cycle.packages().to_vec(),
            edges,
            owners: Vec::new(),
            actions,
            auto_fixable,
            anchor,
        }
    }
}

impl From<&UnresolvedImport> for UnresolvedImportRow {
    fn from(import: &UnresolvedImport) -> UnresolvedImportRow {
        UnresolvedImportRow {
            importer: import.importer.to_string(),
            specifier: import.specifier.clone(),
            reason: import.reason.clone(),
            owners: Vec::new(),
        }
    }
}

impl From<&PolicyFinding> for PolicyFindingRow {
    fn from(finding: &PolicyFinding) -> PolicyFindingRow {
        let (id, path, anchor) =
            single_path_id_and_anchor(finding.id, finding.context, &finding.path);
        finding_row!(PolicyFindingRow, id, anchor, policy_remediation(finding.kind), {
            path,
            line: finding.line,
            kind: finding.kind.key().to_owned(),
            target: finding.target.clone(),
            reason: finding.reason.clone(),
            replacement: finding.replacement.clone(),
        })
    }
}
