use std::borrow::Cow;
use std::collections::BTreeMap;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};

use crate::{CodeModel, RepoPath, SourceSet};

#[cfg(test)]
mod tests;

pub const STRUCTURAL_REPORT_KEYS: [&str; 3] = ["files", "source_lines", "packages"];

pub fn is_reserved_report_key(key: &str) -> bool {
    Metric::from_key(key).is_some() || STRUCTURAL_REPORT_KEYS.contains(&key)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MetricKind {
    SoftwareEntropy,
    Hazards,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MetricScope {
    AllSourceSets,
    ProductionOnly,
    RepositoryWide,
}

impl MetricScope {
    pub const fn applies_to_source_set(self, source_set: SourceSet) -> bool {
        match self {
            MetricScope::AllSourceSets => true,
            MetricScope::ProductionOnly => matches!(source_set, SourceSet::Production),
            MetricScope::RepositoryWide => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NewFindingsRule {
    AnyNewFinding,
    #[serde(alias = "numerator_rise_with_new_findings")]
    NumeratorRise,
    Never,
}

impl JsonSchema for NewFindingsRule {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("NewFindingsRule")
    }

    fn schema_id() -> Cow<'static, str> {
        Cow::Borrowed(concat!(module_path!(), "::NewFindingsRule"))
    }

    fn json_schema(_generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "string",
            "enum": [
                "any_new_finding",
                "numerator_rise",
                "numerator_rise_with_new_findings",
                "never"
            ]
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MetricCapability {
    None,
    Imports,
    HazardLines,
    CoverageReport,
    MutationReport,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MetricDescriptor {
    pub key: &'static str,
    pub display_name: &'static str,
    pub version: u32,
    pub kind: MetricKind,
    pub scope: MetricScope,
    pub supports_diff_regression: bool,
    pub default_new_findings_rule: NewFindingsRule,
    pub required_capability: MetricCapability,
    pub numerator_field: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(usize)]
pub enum Metric {
    Erosion = 0,
    CognitiveComplexity = 1,
    Duplication = 2,
    Verbosity = 3,
    ImportCycles = 4,
    Boundaries = 5,
    OrphanFiles = 6,
    TestGap = 7,
    FileSize = 8,
    FunctionSize = 9,
    PackageCycles = 10,
    Hazards = 11,
    UnusedDependencies = 12,
    UnlistedDependencies = 13,
    DevInProductionDependencies = 14,
    UnusedExports = 15,
    Policies = 16,
    ExportHygiene = 17,
    TypeOnlyDependencies = 18,
    TestOnlyDependencies = 19,
    UnusedOptionalDependencies = 20,
    UnusedMembers = 21,
    DependencyCatalogsAndOverrides = 22,
    UnlistedBinaries = 23,
    Crap = 24,
    UnresolvedImports = 25,
    ClientServerBoundaries = 26,
    MutationGap = 27,
}

impl Metric {
    pub const DESCRIPTORS: [(Metric, MetricDescriptor); 28] = [
        (
            Metric::Erosion,
            MetricDescriptor {
                key: "erosion",
                display_name: "Erosion",
                version: 4,
                kind: MetricKind::SoftwareEntropy,
                scope: MetricScope::AllSourceSets,
                supports_diff_regression: true,
                default_new_findings_rule: NewFindingsRule::NumeratorRise,
                required_capability: MetricCapability::None,
                numerator_field: "eroded_function_mass",
            },
        ),
        (
            Metric::CognitiveComplexity,
            MetricDescriptor {
                key: "cognitive_complexity",
                display_name: "Cognitive complexity",
                version: 4,
                kind: MetricKind::SoftwareEntropy,
                scope: MetricScope::AllSourceSets,
                supports_diff_regression: true,
                default_new_findings_rule: NewFindingsRule::NumeratorRise,
                required_capability: MetricCapability::None,
                numerator_field: "complex_cognitive_complexity",
            },
        ),
        (
            Metric::Duplication,
            MetricDescriptor {
                key: "duplication",
                display_name: "Duplication",
                version: 4,
                kind: MetricKind::SoftwareEntropy,
                scope: MetricScope::AllSourceSets,
                supports_diff_regression: true,
                default_new_findings_rule: NewFindingsRule::NumeratorRise,
                required_capability: MetricCapability::None,
                numerator_field: "clone_lines",
            },
        ),
        (
            Metric::Verbosity,
            MetricDescriptor {
                key: "verbosity",
                display_name: "Verbosity",
                version: 5,
                kind: MetricKind::SoftwareEntropy,
                scope: MetricScope::AllSourceSets,
                supports_diff_regression: true,
                default_new_findings_rule: NewFindingsRule::NumeratorRise,
                required_capability: MetricCapability::None,
                numerator_field: "verbose_lines",
            },
        ),
        (
            Metric::ImportCycles,
            MetricDescriptor {
                key: "import_cycles",
                display_name: "Import cycles",
                version: 5,
                kind: MetricKind::SoftwareEntropy,
                scope: MetricScope::AllSourceSets,
                supports_diff_regression: true,
                default_new_findings_rule: NewFindingsRule::AnyNewFinding,
                required_capability: MetricCapability::Imports,
                numerator_field: "modules_in_import_cycles",
            },
        ),
        (
            Metric::Boundaries,
            MetricDescriptor {
                key: "boundaries",
                display_name: "Import boundaries",
                version: 6,
                kind: MetricKind::SoftwareEntropy,
                scope: MetricScope::AllSourceSets,
                supports_diff_regression: true,
                default_new_findings_rule: NewFindingsRule::AnyNewFinding,
                required_capability: MetricCapability::Imports,
                numerator_field: "boundary_findings",
            },
        ),
        (
            Metric::OrphanFiles,
            MetricDescriptor {
                key: "orphan_files",
                display_name: "Orphan files",
                version: 4,
                kind: MetricKind::SoftwareEntropy,
                scope: MetricScope::ProductionOnly,
                supports_diff_regression: true,
                default_new_findings_rule: NewFindingsRule::AnyNewFinding,
                required_capability: MetricCapability::Imports,
                numerator_field: "orphan_files",
            },
        ),
        (
            Metric::TestGap,
            MetricDescriptor {
                key: "test_gap",
                display_name: "Test gap",
                version: 2,
                kind: MetricKind::SoftwareEntropy,
                scope: MetricScope::ProductionOnly,
                supports_diff_regression: false,
                default_new_findings_rule: NewFindingsRule::NumeratorRise,
                required_capability: MetricCapability::CoverageReport,
                numerator_field: "untested_function_mass",
            },
        ),
        (
            Metric::FileSize,
            MetricDescriptor {
                key: "file_size",
                display_name: "File size",
                version: 1,
                kind: MetricKind::SoftwareEntropy,
                scope: MetricScope::ProductionOnly,
                supports_diff_regression: true,
                default_new_findings_rule: NewFindingsRule::NumeratorRise,
                required_capability: MetricCapability::None,
                numerator_field: "excess_lines",
            },
        ),
        (
            Metric::FunctionSize,
            MetricDescriptor {
                key: "function_size",
                display_name: "Function size",
                version: 1,
                kind: MetricKind::SoftwareEntropy,
                scope: MetricScope::ProductionOnly,
                supports_diff_regression: true,
                default_new_findings_rule: NewFindingsRule::NumeratorRise,
                required_capability: MetricCapability::None,
                numerator_field: "excess_lines",
            },
        ),
        (
            Metric::PackageCycles,
            MetricDescriptor {
                key: "package_cycles",
                display_name: "Package cycles",
                version: 1,
                kind: MetricKind::SoftwareEntropy,
                scope: MetricScope::ProductionOnly,
                supports_diff_regression: true,
                default_new_findings_rule: NewFindingsRule::AnyNewFinding,
                required_capability: MetricCapability::Imports,
                numerator_field: "packages_in_package_cycles",
            },
        ),
        (
            Metric::Hazards,
            MetricDescriptor {
                key: "hazards",
                display_name: "Hazards",
                version: 4,
                kind: MetricKind::Hazards,
                scope: MetricScope::AllSourceSets,
                supports_diff_regression: true,
                default_new_findings_rule: NewFindingsRule::AnyNewFinding,
                required_capability: MetricCapability::HazardLines,
                numerator_field: "hazard_lines",
            },
        ),
        (
            Metric::UnusedDependencies,
            MetricDescriptor {
                key: "unused_dependencies",
                display_name: "Unused dependencies",
                version: 4,
                kind: MetricKind::SoftwareEntropy,
                scope: MetricScope::RepositoryWide,
                supports_diff_regression: true,
                default_new_findings_rule: NewFindingsRule::AnyNewFinding,
                required_capability: MetricCapability::Imports,
                numerator_field: "unused",
            },
        ),
        (
            Metric::UnlistedDependencies,
            MetricDescriptor {
                key: "unlisted_dependencies",
                display_name: "Unlisted dependencies",
                version: 4,
                kind: MetricKind::SoftwareEntropy,
                scope: MetricScope::RepositoryWide,
                supports_diff_regression: true,
                default_new_findings_rule: NewFindingsRule::AnyNewFinding,
                required_capability: MetricCapability::Imports,
                numerator_field: "unlisted",
            },
        ),
        (
            Metric::DevInProductionDependencies,
            MetricDescriptor {
                key: "dev_in_production_dependencies",
                display_name: "Dev dependencies in production",
                version: 3,
                kind: MetricKind::SoftwareEntropy,
                scope: MetricScope::RepositoryWide,
                supports_diff_regression: true,
                default_new_findings_rule: NewFindingsRule::AnyNewFinding,
                required_capability: MetricCapability::Imports,
                numerator_field: "dev_in_production",
            },
        ),
        (
            Metric::UnusedExports,
            MetricDescriptor {
                key: "unused_exports",
                display_name: "Unused exports",
                version: 2,
                kind: MetricKind::SoftwareEntropy,
                scope: MetricScope::ProductionOnly,
                supports_diff_regression: true,
                default_new_findings_rule: NewFindingsRule::AnyNewFinding,
                required_capability: MetricCapability::Imports,
                numerator_field: "unused_exports",
            },
        ),
        (
            Metric::Policies,
            MetricDescriptor {
                key: "policies",
                display_name: "Policies",
                version: 1,
                kind: MetricKind::SoftwareEntropy,
                scope: MetricScope::AllSourceSets,
                supports_diff_regression: true,
                default_new_findings_rule: NewFindingsRule::AnyNewFinding,
                required_capability: MetricCapability::None,
                numerator_field: "policy_violations",
            },
        ),
        (
            Metric::ExportHygiene,
            MetricDescriptor {
                key: "export_hygiene",
                display_name: "Export hygiene",
                version: 2,
                kind: MetricKind::SoftwareEntropy,
                scope: MetricScope::ProductionOnly,
                supports_diff_regression: true,
                default_new_findings_rule: NewFindingsRule::AnyNewFinding,
                required_capability: MetricCapability::Imports,
                numerator_field: "export_hygiene_findings",
            },
        ),
        (
            Metric::TypeOnlyDependencies,
            MetricDescriptor {
                key: "type_only_dependencies",
                display_name: "Type-only dependencies",
                version: 1,
                kind: MetricKind::SoftwareEntropy,
                scope: MetricScope::RepositoryWide,
                supports_diff_regression: true,
                default_new_findings_rule: NewFindingsRule::AnyNewFinding,
                required_capability: MetricCapability::Imports,
                numerator_field: "type_only",
            },
        ),
        (
            Metric::TestOnlyDependencies,
            MetricDescriptor {
                key: "test_only_dependencies",
                display_name: "Test-only dependencies",
                version: 1,
                kind: MetricKind::SoftwareEntropy,
                scope: MetricScope::RepositoryWide,
                supports_diff_regression: true,
                default_new_findings_rule: NewFindingsRule::AnyNewFinding,
                required_capability: MetricCapability::Imports,
                numerator_field: "test_only",
            },
        ),
        (
            Metric::UnusedOptionalDependencies,
            MetricDescriptor {
                key: "unused_optional_dependencies",
                display_name: "Unused optional dependencies",
                version: 1,
                kind: MetricKind::SoftwareEntropy,
                scope: MetricScope::RepositoryWide,
                supports_diff_regression: true,
                default_new_findings_rule: NewFindingsRule::AnyNewFinding,
                required_capability: MetricCapability::Imports,
                numerator_field: "unused_optional",
            },
        ),
        (
            Metric::UnusedMembers,
            MetricDescriptor {
                key: "unused_members",
                display_name: "Unused members",
                version: 1,
                kind: MetricKind::SoftwareEntropy,
                scope: MetricScope::ProductionOnly,
                supports_diff_regression: true,
                default_new_findings_rule: NewFindingsRule::AnyNewFinding,
                required_capability: MetricCapability::Imports,
                numerator_field: "unused_members",
            },
        ),
        (
            Metric::DependencyCatalogsAndOverrides,
            MetricDescriptor {
                key: "dependency_catalogs_and_overrides",
                display_name: "Dependency catalogs and overrides",
                version: 1,
                kind: MetricKind::SoftwareEntropy,
                scope: MetricScope::RepositoryWide,
                supports_diff_regression: true,
                default_new_findings_rule: NewFindingsRule::AnyNewFinding,
                required_capability: MetricCapability::Imports,
                numerator_field: "issues",
            },
        ),
        (
            Metric::UnlistedBinaries,
            MetricDescriptor {
                key: "unlisted_binaries",
                display_name: "Unlisted binaries",
                version: 1,
                kind: MetricKind::SoftwareEntropy,
                scope: MetricScope::RepositoryWide,
                supports_diff_regression: true,
                default_new_findings_rule: NewFindingsRule::AnyNewFinding,
                required_capability: MetricCapability::Imports,
                numerator_field: "unlisted",
            },
        ),
        (
            Metric::Crap,
            MetricDescriptor {
                key: "crap",
                display_name: "CRAP",
                version: 1,
                kind: MetricKind::SoftwareEntropy,
                scope: MetricScope::ProductionOnly,
                supports_diff_regression: false,
                default_new_findings_rule: NewFindingsRule::NumeratorRise,
                required_capability: MetricCapability::CoverageReport,
                numerator_field: "crap_function_mass",
            },
        ),
        (
            Metric::UnresolvedImports,
            MetricDescriptor {
                key: "unresolved_imports",
                display_name: "Unresolved imports",
                version: 1,
                kind: MetricKind::SoftwareEntropy,
                scope: MetricScope::AllSourceSets,
                supports_diff_regression: true,
                default_new_findings_rule: NewFindingsRule::AnyNewFinding,
                required_capability: MetricCapability::Imports,
                numerator_field: "unresolved_imports",
            },
        ),
        (
            Metric::ClientServerBoundaries,
            MetricDescriptor {
                key: "client_server_boundaries",
                display_name: "Client-server boundaries",
                version: 1,
                kind: MetricKind::SoftwareEntropy,
                scope: MetricScope::ProductionOnly,
                supports_diff_regression: true,
                default_new_findings_rule: NewFindingsRule::AnyNewFinding,
                required_capability: MetricCapability::Imports,
                numerator_field: "violating_files",
            },
        ),
        (
            Metric::MutationGap,
            MetricDescriptor {
                key: "mutation_gap",
                display_name: "Mutation gap",
                version: 1,
                kind: MetricKind::SoftwareEntropy,
                scope: MetricScope::ProductionOnly,
                supports_diff_regression: false,
                default_new_findings_rule: NewFindingsRule::NumeratorRise,
                required_capability: MetricCapability::MutationReport,
                numerator_field: "surviving_mutants",
            },
        ),
    ];

    pub const ALL: [Metric; 28] = [
        Metric::DESCRIPTORS[0].0,
        Metric::DESCRIPTORS[1].0,
        Metric::DESCRIPTORS[2].0,
        Metric::DESCRIPTORS[3].0,
        Metric::DESCRIPTORS[4].0,
        Metric::DESCRIPTORS[5].0,
        Metric::DESCRIPTORS[6].0,
        Metric::DESCRIPTORS[7].0,
        Metric::DESCRIPTORS[8].0,
        Metric::DESCRIPTORS[9].0,
        Metric::DESCRIPTORS[10].0,
        Metric::DESCRIPTORS[11].0,
        Metric::DESCRIPTORS[12].0,
        Metric::DESCRIPTORS[13].0,
        Metric::DESCRIPTORS[14].0,
        Metric::DESCRIPTORS[15].0,
        Metric::DESCRIPTORS[16].0,
        Metric::DESCRIPTORS[17].0,
        Metric::DESCRIPTORS[18].0,
        Metric::DESCRIPTORS[19].0,
        Metric::DESCRIPTORS[20].0,
        Metric::DESCRIPTORS[21].0,
        Metric::DESCRIPTORS[22].0,
        Metric::DESCRIPTORS[23].0,
        Metric::DESCRIPTORS[24].0,
        Metric::DESCRIPTORS[25].0,
        Metric::DESCRIPTORS[26].0,
        Metric::DESCRIPTORS[27].0,
    ];

    pub const BUILT_IN_KEYS: [&'static str; 28] = [
        Metric::DESCRIPTORS[0].1.key,
        Metric::DESCRIPTORS[1].1.key,
        Metric::DESCRIPTORS[2].1.key,
        Metric::DESCRIPTORS[3].1.key,
        Metric::DESCRIPTORS[4].1.key,
        Metric::DESCRIPTORS[5].1.key,
        Metric::DESCRIPTORS[6].1.key,
        Metric::DESCRIPTORS[7].1.key,
        Metric::DESCRIPTORS[8].1.key,
        Metric::DESCRIPTORS[9].1.key,
        Metric::DESCRIPTORS[10].1.key,
        Metric::DESCRIPTORS[11].1.key,
        Metric::DESCRIPTORS[12].1.key,
        Metric::DESCRIPTORS[13].1.key,
        Metric::DESCRIPTORS[14].1.key,
        Metric::DESCRIPTORS[15].1.key,
        Metric::DESCRIPTORS[16].1.key,
        Metric::DESCRIPTORS[17].1.key,
        Metric::DESCRIPTORS[18].1.key,
        Metric::DESCRIPTORS[19].1.key,
        Metric::DESCRIPTORS[20].1.key,
        Metric::DESCRIPTORS[21].1.key,
        Metric::DESCRIPTORS[22].1.key,
        Metric::DESCRIPTORS[23].1.key,
        Metric::DESCRIPTORS[24].1.key,
        Metric::DESCRIPTORS[25].1.key,
        Metric::DESCRIPTORS[26].1.key,
        Metric::DESCRIPTORS[27].1.key,
    ];

    pub const fn descriptor(self) -> &'static MetricDescriptor {
        &Metric::DESCRIPTORS[self.index()].1
    }

    pub const fn key(self) -> &'static str {
        self.descriptor().key
    }

    pub const fn display_name(self) -> &'static str {
        self.descriptor().display_name
    }

    pub const fn version(self) -> u32 {
        self.descriptor().version
    }

    pub const fn kind(self) -> MetricKind {
        self.descriptor().kind
    }

    pub const fn scope(self) -> MetricScope {
        self.descriptor().scope
    }

    pub const fn supports_diff_regression(self) -> bool {
        self.descriptor().supports_diff_regression
    }

    pub const fn default_new_findings_rule(self) -> NewFindingsRule {
        self.descriptor().default_new_findings_rule
    }

    pub const fn required_capability(self) -> MetricCapability {
        self.descriptor().required_capability
    }

    pub const fn numerator_field(self) -> &'static str {
        self.descriptor().numerator_field
    }

    pub fn from_key(key: &str) -> Option<Metric> {
        Metric::DESCRIPTORS
            .iter()
            .find(|(_, descriptor)| descriptor.key == key)
            .map(|(metric, _)| *metric)
    }

    pub fn built_in_versions() -> BTreeMap<&'static str, u32> {
        Metric::DESCRIPTORS
            .iter()
            .map(|(_, descriptor)| (descriptor.key, descriptor.version))
            .collect()
    }

    pub fn versions_with_plugins(metric_plugins: &[&dyn MetricPlugin]) -> BTreeMap<String, u32> {
        let mut versions: BTreeMap<String, u32> = Metric::DESCRIPTORS
            .iter()
            .map(|(_, descriptor)| (descriptor.key.to_owned(), descriptor.version))
            .collect();
        for plugin in metric_plugins {
            versions.insert(plugin.key().to_owned(), plugin.version());
        }
        versions
    }

    pub const fn index(self) -> usize {
        self as usize
    }
}

impl SourceSet {
    pub const ALL: [SourceSet; 4] = [
        SourceSet::Production,
        SourceSet::Test,
        SourceSet::Generated,
        SourceSet::Vendored,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            SourceSet::Production => "production",
            SourceSet::Test => "test",
            SourceSet::Generated => "generated",
            SourceSet::Vendored => "vendored",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExternalFinding {
    pub id: String,
    pub path: RepoPath,
    pub line: u32,
    pub end_line: Option<u32>,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExternalMetricMeasurement {
    pub ratio: f64,
    pub numerator: f64,
    pub denominator: f64,
    pub findings: Vec<ExternalFinding>,
}

#[derive(Debug, thiserror::Error)]
pub enum MetricPluginError {
    #[error("Metric plugin {plugin:?} returned a Finding with an empty id")]
    EmptyFindingId { plugin: String },
    #[error(
        "Metric plugin {plugin:?} returned an invalid {field} {value}; it must be finite and non-negative"
    )]
    InvalidNumber {
        plugin: String,
        field: &'static str,
        value: f64,
    },
    #[error("Metric plugin {plugin:?} returned a Finding with line 0; lines start at 1")]
    InvalidFindingLine { plugin: String },
    #[error("Metric plugin {plugin:?} failed during measure: {reason}")]
    Call { plugin: String, reason: String },
    #[error("Metric plugin {plugin:?} returned a Finding with an invalid path {path:?}")]
    InvalidFindingPath { plugin: String, path: String },
    #[error("Metric plugin {plugin:?} exceeded its memory cap of {memory_mb} MiB")]
    MemoryLimitExceeded { plugin: String, memory_mb: u64 },
    #[error("Metric plugin {plugin:?} exceeded its time limit of {timeout_ms} ms")]
    TimeLimitExceeded { plugin: String, timeout_ms: u64 },
    #[error(
        "Metric plugin {plugin:?} returned an invalid ratio {ratio}; it must be finite and between 0 and 1"
    )]
    InvalidRatio { plugin: String, ratio: f64 },
}

pub trait MetricPlugin: Sync {
    fn key(&self) -> &str;

    fn name(&self) -> &str;

    fn description(&self) -> &str;

    fn version(&self) -> u32;

    fn measure(&self, model: &CodeModel) -> Result<ExternalMetricMeasurement, MetricPluginError>;
}
