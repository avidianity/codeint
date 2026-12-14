use std::collections::{BTreeMap, HashSet};

use codeint_config::{Codeowners, FindingAnchor};
use codeint_metrics::{
    BoundaryFinding, ClientServerBoundaryDetails, ClientServerBoundaryFinding, CloneFamily,
    CloneGroup, ComplexFunction, ErodedFunction, FlaggedLineFinding, Fragment, HazardLineFinding,
    ImportCycle, OrphanFileFinding, OversizedFile, OversizedFunction, PackageCycle, TestGapFinding,
    UnresolvedImport,
};
use codeint_model::{ExternalFinding, RepoPath, SkippedFile};
use serde::{Deserialize, Serialize};

use crate::baseline::{id_and_anchor, single_path_id_and_anchor};
use crate::dependencies::{ImportedDependencyRow, UnusedDependencyRow};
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
    #[serde(skip)]
    pub(crate) anchor: Option<FindingAnchor>,
}

crate_structs! {
    @finding
    #[derive(Debug, Serialize, Deserialize)]
    struct ErodedFunctionFinding {
        path: String,
        line: u32,
        end_line: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        cyclomatic_complexity: u32,
        cognitive_complexity: u32,
        source_lines: u32,
        function_mass: Decimal,
    }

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
    struct CognitiveComplexityFinding {
        path: String,
        line: u32,
        end_line: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        cognitive_complexity: u32,
        cyclomatic_complexity: u32,
        source_lines: u32,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct FlaggedLineRow {
        path: String,
        line: u32,
        rule: String,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    struct BoundaryFindingRow {
        kind: String,
        importer: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        external_package: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        specifier: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source_zone: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target_zone: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
        message: String,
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
    struct TestGapFindingRow {
        path: String,
        line: u32,
        end_line: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        function_mass: Decimal,
        untested_share: Decimal,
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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct OversizedFunctionRow {
    #[serde(skip)]
    pub(crate) anchor: Option<FindingAnchor>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) owners: Vec<String>,
    pub(crate) id: String,
    pub(crate) path: String,
    pub(crate) line: u32,
    pub(crate) end_line: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<String>,
    pub(crate) source_lines: u32,
    pub(crate) excess_lines: u32,
    pub(crate) max_source_lines: u32,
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
}

impl ThresholdOverrideRow {
    pub(crate) fn format_limits(&self) -> String {
        [
            ("max_source_lines", self.max_source_lines),
            ("max_cyclomatic_complexity", self.max_cyclomatic_complexity),
            ("max_cognitive_complexity", self.max_cognitive_complexity),
        ]
        .into_iter()
        .filter_map(|(key, value)| value.map(|limit| format!("{key}={limit}")))
        .collect::<Vec<_>>()
        .join(", ")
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
    ImportedDependencyRow,
    OrphanFileRow,
    OversizedFileRow,
    OversizedFunctionRow,
    ClientServerBoundaryFindingRow,
    TestGapFindingRow,
    HazardLineRow,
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
impl_single_path_owner!(OversizedFileRow, path);
impl_single_path_owner!(OversizedFunctionRow, path);
impl_single_path_owner!(ClientServerBoundaryFindingRow, path);
impl_single_path_owner!(TestGapFindingRow, path);
impl_single_path_owner!(HazardLineRow, path);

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
    ($from:ty, $to:ident) => {
        impl From<&$from> for $to {
            fn from(finding: &$from) -> $to {
                let path = finding.path.to_string();
                let (id, anchor) = id_and_anchor(finding.id, finding.context, vec![path.clone()]);
                $to {
                    id,
                    path,
                    line: finding.line,
                    rule: finding.rule.clone(),
                    owners: Vec::new(),
                    anchor,
                }
            }
        }
    };
}

impl_line_rule_row!(FlaggedLineFinding, FlaggedLineRow);
impl_line_rule_row!(HazardLineFinding, HazardLineRow);

macro_rules! impl_function_finding {
    ($from:ty, $to:ident, |$arg:ident| { $($extra_field:ident: $extra_expr:expr,)* }) => {
        impl From<&$from> for $to {
            fn from($arg: &$from) -> $to {
                let path = $arg.path.to_string();
                let (id, anchor) = id_and_anchor($arg.id, $arg.context, vec![path.clone()]);
                $to {
                    id,
                    path,
                    line: $arg.line,
                    end_line: $arg.end_line,
                    name: $arg.name.clone(),
                    cyclomatic_complexity: $arg.cyclomatic_complexity,
                    cognitive_complexity: $arg.cognitive_complexity,
                    source_lines: $arg.source_lines,
                    $($extra_field: $extra_expr,)*
                    owners: Vec::new(),
                    anchor,
                }
            }
        }
    };
}

impl_function_finding!(ErodedFunction, ErodedFunctionFinding, |function| {
    function_mass: Decimal::rounded(function.function_mass),
});
impl_function_finding!(ComplexFunction, CognitiveComplexityFinding, |function| {});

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

impl From<&CloneGroup> for CloneGroupFinding {
    fn from(group: &CloneGroup) -> CloneGroupFinding {
        let (id, locations, anchor) =
            clone_locations_and_anchor(group.id, group.context, &group.fragments);
        CloneGroupFinding {
            id,
            tokens: group.tokens,
            similarity: group.similarity.map(Decimal::rounded),
            locations,
            owners: Vec::new(),
            anchor,
        }
    }
}

impl From<&CloneFamily> for CloneFamilyFinding {
    fn from(family: &CloneFamily) -> CloneFamilyFinding {
        let (id, locations, anchor) =
            clone_locations_and_anchor(family.id, family.context, &family.fragments);
        CloneFamilyFinding {
            id,
            duplicated_lines: family.duplicated_lines,
            clone_group_ids: to_strings(&family.clone_group_ids),
            locations,
            owners: Vec::new(),
            anchor,
        }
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

impl From<&TestGapFinding> for TestGapFindingRow {
    fn from(finding: &TestGapFinding) -> TestGapFindingRow {
        let path = finding.path.to_string();
        let (id, anchor) = id_and_anchor(finding.id, finding.context, vec![path.clone()]);
        TestGapFindingRow {
            id,
            path,
            line: finding.line,
            end_line: finding.end_line,
            name: finding.name.clone(),
            function_mass: Decimal::rounded(finding.function_mass),
            untested_share: Decimal::rounded(finding.untested_share),
            owners: Vec::new(),
            anchor,
        }
    }
}

impl From<&ImportCycle> for ImportCycleFinding {
    fn from(cycle: &ImportCycle) -> ImportCycleFinding {
        let modules = repo_path_strings(cycle.modules());
        let (id, anchor) = id_and_anchor(cycle.id(), cycle.context(), modules.clone());
        ImportCycleFinding {
            id,
            modules,
            owners: Vec::new(),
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
        OrphanFileRow {
            id,
            path,
            kind: kind.key().to_owned(),
            test_importers: repo_path_strings(test_importers),
            message: message.clone(),
            owners: Vec::new(),
            anchor,
        }
    }
}

impl From<&OversizedFile> for OversizedFileRow {
    fn from(finding: &OversizedFile) -> OversizedFileRow {
        let (id, path, anchor) =
            single_path_id_and_anchor(finding.id, finding.context, &finding.path);
        OversizedFileRow {
            id,
            path,
            source_lines: finding.source_lines,
            excess_lines: finding.excess_lines,
            owners: Vec::new(),
            anchor,
        }
    }
}

impl From<&OversizedFunction> for OversizedFunctionRow {
    fn from(finding: &OversizedFunction) -> OversizedFunctionRow {
        let (id, path, anchor) =
            single_path_id_and_anchor(finding.id, finding.context, &finding.path);
        OversizedFunctionRow {
            id,
            path,
            line: finding.line,
            end_line: finding.end_line,
            name: finding.name.clone(),
            source_lines: finding.source_lines,
            excess_lines: finding.excess_lines,
            max_source_lines: finding.max_source_lines,
            owners: Vec::new(),
            anchor,
        }
    }
}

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
        ClientServerBoundaryFindingRow {
            id,
            kind: finding.kind.key().to_owned(),
            path,
            details,
            message: finding.message.clone(),
            owners: Vec::new(),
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
        ExternalMetricFinding {
            id: finding.id.clone(),
            path: finding.path.to_string(),
            line: finding.line,
            end_line: finding.end_line,
            message: finding.message.clone(),
            owners: Vec::new(),
            anchor,
        }
    }
}

impl From<&PackageCycle> for PackageCycleFinding {
    fn from(cycle: &PackageCycle) -> PackageCycleFinding {
        let (id, anchor) = id_and_anchor(cycle.id(), cycle.context(), Vec::new());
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
