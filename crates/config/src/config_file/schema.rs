use std::collections::BTreeMap;
use std::num::NonZeroU32;

use codeint_model::{Metric, SourceSet};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::RegressionLimits;
use crate::boundaries::BoundariesFile;
use crate::dependencies::DependenciesFile;
use crate::dialects::DialectEntryFile;
use crate::diff_checks::{DiffCheckRule, DiffChecksConfigFile};
use crate::duplication::DuplicationConfigFile;
use crate::export_hygiene::ExportHygieneFile;
use crate::framework_profiles::{FrameworkProfileRuleFile, PackageConfigFile};
use crate::hazards::HazardsConfigFile;
use crate::policies::PoliciesConfigFile;
use crate::ratchet::RatchetConfigFile;
use crate::regression_limits::{LanguageRegressionLimits, RegressionLimitSetting};
use crate::suppressions::SuppressionsConfigFile;
use crate::thresholds::{DEFAULT_MAX_CRAP, ThresholdOverrideFile};
use crate::unresolved_imports::UnresolvedImportsFile;
use crate::unused_exports::UnusedExportsFile;
use crate::unused_members::UnusedMembersFile;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OutputFormat {
    #[default]
    Toon,
    Text,
    Json,
    Sarif,
    Markdown,
    Codeclimate,
}

impl std::fmt::Display for OutputFormat {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            OutputFormat::Toon => "toon",
            OutputFormat::Text => "text",
            OutputFormat::Json => "json",
            OutputFormat::Sarif => "sarif",
            OutputFormat::Markdown => "markdown",
            OutputFormat::Codeclimate => "codeclimate",
        })
    }
}

#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize, JsonSchema, clap::ValueEnum,
)]
#[serde(rename_all = "snake_case")]
pub enum PluginKind {
    #[default]
    Language,
    Metric,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, JsonSchema)]
#[serde(transparent)]
pub struct Budget(#[schemars(range(min = 0, max = 1))] f64);

impl<'de> Deserialize<'de> for Budget {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Budget, D::Error> {
        let value = f64::deserialize(deserializer)?;
        Ok(Budget(normalize_zero(value)))
    }
}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

impl Budget {
    pub fn new(ratio: f64) -> Option<Budget> {
        (ratio.is_finite() && (0.0..=1.0).contains(&ratio)).then_some(Budget(normalize_zero(ratio)))
    }

    pub fn ratio(self) -> f64 {
        normalize_zero(self.0)
    }

    pub fn admits(self, ratio: f64) -> bool {
        ratio <= self.ratio()
    }
}

pub fn configuration_schema() -> String {
    let schema = schemars::schema_for!(ConfigurationFile);
    format!("{:#}\n", schema.as_value())
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(
    title = "codeint configuration",
    description = "The configuration of codeint, read from codeint.json, codeint.jsonc, codeint.toml, codeint.yaml, codeint.yml, .codeint/config.json, .codeint/config.jsonc, .codeint/config.toml, .codeint/config.yaml, or .codeint/config.yml at the root of the repository."
)]
pub(super) struct ConfigurationFile {
    #[serde(rename = "$schema", default)]
    #[schemars(
        description = "The address of this JSON schema, for editors; when it points to an official codeint release schema, codeint checks major, minor, and patch version compatibility and exits with code 2 if the schema version is newer than the running binary."
    )]
    _schema: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "OutputFormat",
        description = "Default output format for check, diff, trend, report, impact, trace, churn, and coupling: toon, text, json, sarif, markdown, or codeclimate. Omitted defaults to toon. CLI --format always overrides this setting."
    )]
    format: Option<OutputFormat>,
    #[serde(default)]
    #[schemars(
        description = "Globs of repository-relative paths that put files into a Source set, whatever the Source set rules say. When globs of several Source sets match one file, the first of vendored, generated, test, and production wins."
    )]
    source_sets: SourceSetGlobs,
    #[serde(default)]
    #[schemars(
        description = "The highest ratio each Metric may reach in each Source set; a Metric over its Budget fails the run with exit code 1. A ratio equal to its Budget passes. Codeint compares the ratio as the report shows it, rounded to 4 decimal places."
    )]
    budgets: SourceSetBudgets,
    #[serde(default, skip_serializing_if = "NewFileBudgetsFile::is_unset")]
    #[schemars(
        description = "The highest ratio each Metric may reach across newly added files in codeint diff, per Source set; a Metric over its new-file Budget fails codeint diff with exit code 1. A ratio equal to its Budget passes. Codeint compares the ratio as the report shows it, rounded to 4 decimal places."
    )]
    new_file_budgets: NewFileBudgetsFile,
    #[serde(default)]
    #[schemars(
        description = "How much each Metric may get worse from the merge-base to the head side before codeint diff reports a Regression and exits with code 1. A key named after a Metric sets its limit in every Source set; a key named after a Source set sets limits for that Source set only. For each setting, the limit of the Source set wins over the limit of the Metric, and a setting left out keeps the default: a ratio rise of 0.01, and numerator_rise (direct numerator rise), except for Import cycles, Boundaries, Orphan files, Hazards, and Dependency hygiene, where any_new_finding (plus numerator rise) applies."
    )]
    regression_limits: RegressionLimitsFile,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        description = "Which Language plugin measures which folders. Each entry names a Language plugin, the globs of the folders or files it measures, and the globs it leaves out. Several entries may name one Language plugin; it measures what any of them includes. Without this key, every Language plugin measures the whole repository; with it, a Language plugin measures only what its entries include."
    )]
    languages: Option<Vec<LanguageGlobs>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(
        description = "External WebAssembly component Language and Metric plugins to load from local paths or HTTPS URLs. Each entry names the plugin, its optional kind (language by default, or metric), either its local path or its HTTPS url, and its required SHA-256 hex digest."
    )]
    plugins: Vec<PluginEntry>,
    #[serde(default, skip_serializing_if = "PluginLimitsFile::is_unset")]
    #[schemars(
        description = "Memory cap and time limit enforced on each WebAssembly Plugin. Defaults are 64 MiB and 5000 ms."
    )]
    plugin_limits: PluginLimitsFile,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "BoundariesFile",
        description = "Architectural import boundaries defining named zones, optional public_files entry points, directional internal allow, deny, or allow_type_only rules, external package allow_external or deny_external glob rules, and optional strict_zones mode."
    )]
    boundaries: Option<BoundariesFile>,
    #[serde(default, skip_serializing_if = "DependenciesFile::is_unset")]
    #[schemars(
        description = "Dependency hygiene settings, including the allowlist of external package names excluded from unused, unlisted, dev-in-production, type-only, test-only, and unused optional Findings."
    )]
    dependencies: DependenciesFile,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "UnresolvedImportsFile",
        description = "Unresolved imports settings, including glob patterns of import specifiers excluded from Unresolved imports Findings."
    )]
    unresolved_imports: Option<UnresolvedImportsFile>,
    #[serde(default, skip_serializing_if = "UnusedExportsFile::is_unset")]
    #[schemars(
        description = "Settings for the Unused exports Metric, including JSDoc keep tags, ignored exports, same-file usage handling, and public workspace packages."
    )]
    unused_exports: UnusedExportsFile,
    #[serde(default, skip_serializing_if = "UnusedMembersFile::is_unset")]
    #[schemars(
        description = "Settings for the Unused members Metric, including decorator handling, JSDoc keep tags, ignored members, and framework or interface-scoped used class members."
    )]
    unused_members: UnusedMembersFile,
    #[serde(default, skip_serializing_if = "ExportHygieneFile::is_unset")]
    #[schemars(
        description = "On/off switches for Export hygiene Finding kinds: duplicate_exports, duplicate_export_aliases, private_type_leaks, and test_only_exports."
    )]
    export_hygiene: ExportHygieneFile,
    #[serde(default, skip_serializing_if = "DuplicationConfigFile::is_unset")]
    #[schemars(
        description = "Settings for Duplication detection, including minimum clone thresholds, file ignore globs, reviewed accepted Clone groups, token normalization mode, opt-in shingle-based near-clone detection, and opt-in diverged clone sibling detection in codeint diff. Exact Clone groups remain the default when omitted."
    )]
    duplication: DuplicationConfigFile,
    #[serde(default, skip_serializing_if = "FileSizeConfigFile::is_unset")]
    #[schemars(
        description = "Settings for the File size Metric. Codeint measures File size only when max_source_lines is set."
    )]
    file_size: FileSizeConfigFile,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "FunctionSizeConfigFile",
        description = "Settings for the Function size Metric. Codeint measures Function size when this section is present (defaulting max_source_lines to 60) or when a Production function_size Budget or Regression limit is configured."
    )]
    function_size: Option<FunctionSizeConfigFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "ClientServerBoundariesConfigFile",
        description = "Settings for the Client-server boundaries Metric. Codeint measures Client-server boundaries automatically for Next.js and Vite-based Framework profiles with \"use client\" files, or whenever this section or a Production client_server_boundaries Budget or Regression limit is configured."
    )]
    client_server_boundaries: Option<ClientServerBoundariesConfigFile>,
    #[serde(default, skip_serializing_if = "CrapConfigFile::is_unset")]
    #[schemars(
        description = "Settings for the CRAP Metric (Change Risk Anti-Patterns), including the per-function CRAP ceiling (30.0 by default)."
    )]
    crap: CrapConfigFile,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(
        description = "Per-path and optional per-function threshold overrides for Function size (max_source_lines), Erosion (max_cyclomatic_complexity), Cognitive complexity (max_cognitive_complexity), and CRAP (max_crap)."
    )]
    threshold_overrides: Vec<ThresholdOverrideFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(
        description = "Globs of repository-relative paths treated as additional Production entry points for Orphan files detection, combined with manifest-discovered entry points."
    )]
    entry_points: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(
        description = "Paths relative to the repository root of LCOV or Cobertura XML Coverage reports used to measure Test gap."
    )]
    coverage_reports: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(
        description = "Paths relative to the repository root of mutation-testing-report-schema JSON reports used to measure Mutation gap."
    )]
    mutation_reports: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[schemars(
        description = "Per-language Dialect mappings keyed by Language plugin name (such as \"sql\"). Each language maps to a list of Dialect rules pairing a Dialect name with repository-relative include globs."
    )]
    dialects: BTreeMap<String, Vec<DialectEntryFile>>,
    #[serde(default, skip_serializing_if = "crate::hazards::is_hazards_unset")]
    #[schemars(
        description = "Hazards Metric settings, including Hazard line rules turned off across the repository."
    )]
    hazards: HazardsConfigFile,
    #[serde(default, skip_serializing_if = "PoliciesConfigFile::is_unset")]
    #[schemars(
        description = "Rules for C# file structure, banned calls, dependencies, and export patterns."
    )]
    policies: PoliciesConfigFile,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "FrameworkProfileRuleFile",
        description = "Global Framework profile selection: false to disable all, true for auto-detection, a list of profile names (or {\"only\": [...]}), or {\"exclude\": [...]}. Omitted uses automatic detection."
    )]
    framework_profiles: Option<FrameworkProfileRuleFile>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[schemars(
        description = "Per-Workspace-package configuration overrides keyed by repository-relative package root (or \".\" for the repository root)."
    )]
    packages: BTreeMap<String, PackageConfigFile>,
    #[serde(default, skip_serializing_if = "crate::ratchet::is_ratchet_unset")]
    #[schemars(
        description = "Ratchet settings, including an optional repository-relative path for the Ratchet file (.codeint/ratchet.json by default)."
    )]
    ratchet: RatchetConfigFile,
    #[serde(
        default,
        skip_serializing_if = "crate::suppressions::is_suppressions_unset"
    )]
    #[schemars(
        description = "Inline suppression comment settings, including whether a reason after -- is required."
    )]
    suppressions: SuppressionsConfigFile,
    #[serde(
        default,
        skip_serializing_if = "crate::diff_checks::is_diff_checks_unset"
    )]
    #[schemars(
        description = "Per-rule toggles for codeint diff integrity checks: weakened_tests, added_suppressions, loosened_checks, and test_only_branches. Each rule is true by default. Also holds accepted_test_removals."
    )]
    diff_checks: DiffChecksConfigFile,
}

pub(super) struct ConfigurationFileSections {
    pub(super) new_file_budgets: NewFileBudgetsFile,
    pub(super) regression_limits: RegressionLimitsFile,
    pub(super) languages: Option<Vec<LanguageGlobs>>,
    pub(super) plugins: Vec<PluginEntry>,
    pub(super) boundaries: Option<BoundariesFile>,
    pub(super) dependencies: DependenciesFile,
    pub(super) unresolved_imports: Option<UnresolvedImportsFile>,
    pub(super) unused_exports: UnusedExportsFile,
    pub(super) unused_members: UnusedMembersFile,
    pub(super) export_hygiene: ExportHygieneFile,
    pub(super) duplication: DuplicationConfigFile,
    pub(super) file_size: FileSizeConfigFile,
    pub(super) function_size: Option<FunctionSizeConfigFile>,
    pub(super) client_server_boundaries: Option<ClientServerBoundariesConfigFile>,
    pub(super) crap: CrapConfigFile,
    pub(super) threshold_overrides: Vec<ThresholdOverrideFile>,
    pub(super) dialects: BTreeMap<String, Vec<DialectEntryFile>>,
    pub(super) hazards: HazardsConfigFile,
    pub(super) policies: PoliciesConfigFile,
    pub(super) framework_profiles: Option<FrameworkProfileRuleFile>,
    pub(super) packages: BTreeMap<String, PackageConfigFile>,
    pub(super) ratchet: RatchetConfigFile,
    pub(super) suppressions: SuppressionsConfigFile,
    pub(super) diff_checks: DiffChecksConfigFile,
}

impl ConfigurationFile {
    pub(super) fn starter(
        schema_address: String,
        languages: Option<Vec<LanguageGlobs>>,
    ) -> ConfigurationFile {
        ConfigurationFile {
            _schema: Some(schema_address),
            languages,
            ..Default::default()
        }
    }

    pub(super) fn adoption_starter(
        schema_address: String,
        languages: Option<Vec<LanguageGlobs>>,
    ) -> ConfigurationFile {
        let mut starter = ConfigurationFile::starter(schema_address, languages);
        starter.regression_limits.per_file = Some(true);
        starter
    }

    pub(super) fn normalized_for_cache(&self) -> ConfigurationFile {
        let dialects = self
            .dialects
            .iter()
            .filter(|(_, entries)| !entries.is_empty())
            .map(|(language, entries)| (language.clone(), entries.clone()))
            .collect();
        ConfigurationFile {
            _schema: None,
            format: None,
            regression_limits: self.regression_limits.clone().normalized(),
            duplication: self.duplication.clone().normalized(),
            crap: self.crap.normalized(),
            dialects,
            suppressions: self.suppressions.normalized(),
            diff_checks: self.diff_checks.clone().normalized(),
            ..self.clone()
        }
    }

    pub(super) fn format(&self) -> Option<OutputFormat> {
        self.format
    }

    pub(super) fn into_sections(self) -> ConfigurationFileSections {
        ConfigurationFileSections {
            new_file_budgets: self.new_file_budgets,
            regression_limits: self.regression_limits,
            languages: self.languages,
            plugins: self.plugins,
            boundaries: self.boundaries,
            dependencies: self.dependencies,
            unresolved_imports: self.unresolved_imports,
            unused_exports: self.unused_exports,
            unused_members: self.unused_members,
            export_hygiene: self.export_hygiene,
            duplication: self.duplication,
            file_size: self.file_size,
            function_size: self.function_size,
            client_server_boundaries: self.client_server_boundaries,
            crap: self.crap,
            threshold_overrides: self.threshold_overrides,
            dialects: self.dialects,
            hazards: self.hazards,
            policies: self.policies,
            framework_profiles: self.framework_profiles,
            packages: self.packages,
            ratchet: self.ratchet,
            suppressions: self.suppressions,
            diff_checks: self.diff_checks,
        }
    }

    pub(super) fn source_sets_mut(&mut self) -> &mut SourceSetGlobs {
        &mut self.source_sets
    }

    pub(super) fn budgets_mut(&mut self) -> &mut SourceSetBudgets {
        &mut self.budgets
    }

    pub(super) fn languages(&self) -> &Option<Vec<LanguageGlobs>> {
        &self.languages
    }

    pub(super) fn plugins(&self) -> &[PluginEntry] {
        &self.plugins
    }

    pub(super) fn plugin_memory_mb(&self) -> Option<u64> {
        self.plugin_limits.memory_mb
    }

    pub(super) fn plugin_timeout_ms(&self) -> Option<u64> {
        self.plugin_limits.timeout_ms
    }

    pub(super) fn set_plugin_memory_mb(&mut self, value: u64) {
        self.plugin_limits.memory_mb = Some(value);
    }

    pub(super) fn set_plugin_timeout_ms(&mut self, value: u64) {
        self.plugin_limits.timeout_ms = Some(value);
    }

    pub(super) fn entry_points(&self) -> &[String] {
        &self.entry_points
    }

    pub(super) fn coverage_reports(&self) -> &[String] {
        &self.coverage_reports
    }

    pub(super) fn mutation_reports(&self) -> &[String] {
        &self.mutation_reports
    }

    pub(super) fn source_set_globs_for(&self, source_set: SourceSet) -> &[String] {
        match source_set {
            SourceSet::Production => &self.source_sets.production,
            SourceSet::Test => &self.source_sets.test,
            SourceSet::Generated => &self.source_sets.generated,
            SourceSet::Vendored => &self.source_sets.vendored,
        }
    }

    pub(super) fn language_exclude_globs(
        &self,
    ) -> BTreeMap<String, std::collections::BTreeSet<String>> {
        let mut by_plugin: BTreeMap<String, std::collections::BTreeSet<String>> = BTreeMap::new();
        if let Some(entries) = &self.languages {
            for entry in entries {
                if !entry.exclude.is_empty() {
                    by_plugin
                        .entry(entry.plugin.clone())
                        .or_default()
                        .extend(entry.exclude.iter().cloned());
                }
            }
        }
        by_plugin
    }
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct FileSizeConfigFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "u32",
        range(min = 1, max = 1000000),
        description = "The File size limit: the most source lines one Production file may hold before its further lines count toward File size, from 1 to 1000000. File size is not measured when omitted."
    )]
    max_source_lines: Option<NonZeroU32>,
}

impl FileSizeConfigFile {
    fn is_unset(&self) -> bool {
        self.max_source_lines.is_none()
    }

    pub(super) fn max_source_lines(self) -> Option<NonZeroU32> {
        self.max_source_lines
    }
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct FunctionSizeConfigFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "u32",
        range(min = 1, max = 1000000),
        description = "The Function size limit: the most source lines one Production function may hold before its further lines count toward Function size, from 1 to 1000000; 60 by default when Function size is enabled."
    )]
    pub(super) max_source_lines: Option<NonZeroU32>,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct CrapConfigFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(max = 1000000),
        extend("exclusiveMinimum" = 0),
        description = "The CRAP limit: the highest CRAP score a Production function may reach before its Function mass counts toward CRAP, greater than 0 and at most 1000000; 30.0 by default."
    )]
    pub(super) max_crap: Option<f64>,
}

impl CrapConfigFile {
    fn is_unset(&self) -> bool {
        self.max_crap.is_none()
    }

    fn normalized(self) -> CrapConfigFile {
        CrapConfigFile {
            max_crap: self.max_crap.filter(|&limit| limit != DEFAULT_MAX_CRAP),
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct ClientServerBoundariesConfigFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "Vec<String>",
        description = "Environment variable prefixes treated as public in client bundles. Overrides the Framework profile defaults (NEXT_PUBLIC_ for nextjs, VITE_ for Vite-based profiles)."
    )]
    pub(super) public_env_prefixes: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct PluginLimitsFile {
    #[schemars(
        with = "u64",
        range(min = 1, max = 4096),
        description = "Maximum linear memory in MiB that a WebAssembly Plugin may allocate; 64 by default."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    memory_mb: Option<u64>,
    #[schemars(
        with = "u64",
        range(min = 1, max = 300000),
        description = "Maximum wall-clock time in milliseconds for each WebAssembly Plugin call; 5000 by default."
    )]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    timeout_ms: Option<u64>,
}

impl PluginLimitsFile {
    fn is_unset(&self) -> bool {
        self.memory_mb.is_none() && self.timeout_ms.is_none()
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct PluginEntry {
    #[schemars(description = "The name of the external Plugin.")]
    name: String,
    #[serde(default)]
    #[schemars(
        description = "Whether the external Plugin is a Language plugin or a Metric plugin; language by default."
    )]
    kind: PluginKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        description = "Path to the WebAssembly component file, relative to the repository root or absolute. Set either path or url, not both."
    )]
    path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        description = "HTTPS URL of the WebAssembly component file. Set either path or url, not both."
    )]
    url: Option<String>,
    #[schemars(
        description = "The required 64-character hexadecimal SHA-256 digest of the plugin file."
    )]
    sha256: String,
}

impl PluginEntry {
    pub(super) fn into_parts(self) -> (String, PluginKind, Option<String>, Option<String>, String) {
        (self.name, self.kind, self.path, self.url, self.sha256)
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, JsonSchema)]
pub(super) struct RegressionLimitsFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "bool",
        description = "When true, codeint diff compares file-level Metric numerators and Findings for every modified file and reports a Regression if any modified file worsens, even when another file shrank; false by default so moving an unchanged function between files passes."
    )]
    per_file: Option<bool>,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(description = "The Regression limit of Erosion in every Source set.")]
    erosion: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(description = "The Regression limit of Cognitive complexity in every Source set.")]
    cognitive_complexity: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(description = "The Regression limit of Duplication in every Source set.")]
    duplication: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(description = "The Regression limit of Verbosity in every Source set.")]
    verbosity: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(description = "The Regression limit of Import cycles in every Source set.")]
    import_cycles: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(description = "The Regression limit of Boundaries in every Source set.")]
    boundaries: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(description = "The Regression limit of Orphan files in the Production Source set.")]
    orphan_files: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(description = "The Regression limit of Unresolved imports in every Source set.")]
    unresolved_imports: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of Unused exports in the Production Source set."
    )]
    unused_exports: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of Unused members in the Production Source set."
    )]
    unused_members: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of Export hygiene in the Production Source set."
    )]
    export_hygiene: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(description = "The Regression limit of File size in the Production Source set.")]
    file_size: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of Function size in the Production Source set."
    )]
    function_size: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of Package cycles in the Production Source set."
    )]
    package_cycles: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of Client-server boundaries in the Production Source set."
    )]
    client_server_boundaries: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(description = "The Regression limit of Hazards in every Source set.")]
    hazards: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(description = "The Regression limit of Policies in every Source set.")]
    policies: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(description = "The Regression limit of unused declared dependencies.")]
    unused_dependencies: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(description = "The Regression limit of unlisted external dependencies.")]
    unlisted_dependencies: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(description = "The Regression limit of dev dependencies imported in production.")]
    dev_in_production_dependencies: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of runtime dependencies imported only through type-only imports."
    )]
    type_only_dependencies: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of runtime dependencies imported only by Test files."
    )]
    test_only_dependencies: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(description = "The Regression limit of unused optional dependencies.")]
    unused_optional_dependencies: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(description = "The Regression limit of dependency catalog and override issues.")]
    dependency_catalogs_and_overrides: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(description = "The Regression limit of unlisted script binaries.")]
    unlisted_binaries: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(description = "The Regression limit of weakened tests reported by codeint diff.")]
    weakened_tests: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of added suppression comments reported by codeint diff."
    )]
    added_suppressions: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(description = "The Regression limit of loosened checks reported by codeint diff.")]
    loosened_checks: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of added test-only branches reported by codeint diff."
    )]
    test_only_branches: RegressionLimitSetting,
    #[serde(
        default,
        skip_serializing_if = "ProductionMetricRegressionLimits::is_unset"
    )]
    #[schemars(description = "The Regression limits of the Production Source set.")]
    production: ProductionMetricRegressionLimits,
    #[serde(default, skip_serializing_if = "MetricRegressionLimits::is_unset")]
    #[schemars(description = "The Regression limits of the Test Source set.")]
    test: MetricRegressionLimits,
    #[serde(default, skip_serializing_if = "MetricRegressionLimits::is_unset")]
    #[schemars(description = "The Regression limits of the Generated Source set.")]
    generated: MetricRegressionLimits,
    #[serde(default, skip_serializing_if = "MetricRegressionLimits::is_unset")]
    #[schemars(description = "The Regression limits of the Vendored Source set.")]
    vendored: MetricRegressionLimits,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[schemars(
        description = "Per-Language-plugin Regression limits keyed by Language plugin name. Each entry holds Metric, Source set, and Dependency hygiene Regression limits enforced on that Language plugin's diff."
    )]
    languages: BTreeMap<String, LanguageRegressionLimitsFile>,
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    external: BTreeMap<String, RegressionLimitSetting>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, JsonSchema)]
struct LanguageRegressionLimitsFile {
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of Erosion in every Source set for this Language plugin."
    )]
    erosion: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of Cognitive complexity in every Source set for this Language plugin."
    )]
    cognitive_complexity: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of Duplication in every Source set for this Language plugin."
    )]
    duplication: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of Verbosity in every Source set for this Language plugin."
    )]
    verbosity: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of Import cycles in every Source set for this Language plugin."
    )]
    import_cycles: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of Boundaries in every Source set for this Language plugin."
    )]
    boundaries: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of Orphan files in the Production Source set for this Language plugin."
    )]
    orphan_files: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of Unresolved imports in every Source set for this Language plugin."
    )]
    unresolved_imports: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of Unused exports in the Production Source set for this Language plugin."
    )]
    unused_exports: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of Unused members in the Production Source set for this Language plugin."
    )]
    unused_members: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of Export hygiene in the Production Source set for this Language plugin."
    )]
    export_hygiene: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of File size in the Production Source set for this Language plugin."
    )]
    file_size: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of Function size in the Production Source set for this Language plugin."
    )]
    function_size: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of Package cycles in the Production Source set for this Language plugin."
    )]
    package_cycles: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of Client-server boundaries in the Production Source set for this Language plugin."
    )]
    client_server_boundaries: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of Hazards in every Source set for this Language plugin."
    )]
    hazards: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of Policies in every Source set for this Language plugin."
    )]
    policies: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of unused declared dependencies for this Language plugin."
    )]
    unused_dependencies: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of unlisted external dependencies for this Language plugin."
    )]
    unlisted_dependencies: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of dev dependencies imported in production for this Language plugin."
    )]
    dev_in_production_dependencies: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of runtime dependencies imported only through type-only imports for this Language plugin."
    )]
    type_only_dependencies: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of runtime dependencies imported only by Test files for this Language plugin."
    )]
    test_only_dependencies: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of unused optional dependencies for this Language plugin."
    )]
    unused_optional_dependencies: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of dependency catalog and override issues for this Language plugin."
    )]
    dependency_catalogs_and_overrides: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of unlisted script binaries for this Language plugin."
    )]
    unlisted_binaries: RegressionLimitSetting,
    #[serde(
        default,
        skip_serializing_if = "ProductionMetricRegressionLimits::is_unset"
    )]
    #[schemars(
        description = "The Regression limits of the Production Source set for this Language plugin."
    )]
    production: ProductionMetricRegressionLimits,
    #[serde(default, skip_serializing_if = "MetricRegressionLimits::is_unset")]
    #[schemars(
        description = "The Regression limits of the Test Source set for this Language plugin."
    )]
    test: MetricRegressionLimits,
    #[serde(default, skip_serializing_if = "MetricRegressionLimits::is_unset")]
    #[schemars(
        description = "The Regression limits of the Generated Source set for this Language plugin."
    )]
    generated: MetricRegressionLimits,
    #[serde(default, skip_serializing_if = "MetricRegressionLimits::is_unset")]
    #[schemars(
        description = "The Regression limits of the Vendored Source set for this Language plugin."
    )]
    vendored: MetricRegressionLimits,
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    external: BTreeMap<String, RegressionLimitSetting>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, JsonSchema)]
struct ProductionMetricRegressionLimits {
    #[serde(flatten)]
    shared: MetricRegressionLimits,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of Orphan files. Applies to the Production Source set only."
    )]
    orphan_files: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of Unused exports. Applies to the Production Source set only."
    )]
    unused_exports: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of Unused members. Applies to the Production Source set only."
    )]
    unused_members: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of Export hygiene. Applies to the Production Source set only."
    )]
    export_hygiene: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of File size. Applies to the Production Source set only."
    )]
    file_size: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of Function size. Applies to the Production Source set only."
    )]
    function_size: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of Package cycles. Applies to the Production Source set only."
    )]
    package_cycles: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(
        description = "The Regression limit of Client-server boundaries. Applies to the Production Source set only."
    )]
    client_server_boundaries: RegressionLimitSetting,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, JsonSchema)]
struct MetricRegressionLimits {
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(description = "The Regression limit of Erosion in this Source set.")]
    erosion: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(description = "The Regression limit of Cognitive complexity in this Source set.")]
    cognitive_complexity: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(description = "The Regression limit of Duplication in this Source set.")]
    duplication: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(description = "The Regression limit of Verbosity in this Source set.")]
    verbosity: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(description = "The Regression limit of Import cycles in this Source set.")]
    import_cycles: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(description = "The Regression limit of Boundaries in this Source set.")]
    boundaries: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(description = "The Regression limit of Unresolved imports in this Source set.")]
    unresolved_imports: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(description = "The Regression limit of Hazards in this Source set.")]
    hazards: RegressionLimitSetting,
    #[serde(default, skip_serializing_if = "RegressionLimitSetting::is_unset")]
    #[schemars(description = "The Regression limit of Policies in this Source set.")]
    policies: RegressionLimitSetting,
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    external: BTreeMap<String, RegressionLimitSetting>,
}

impl ProductionMetricRegressionLimits {
    fn is_unset(&self) -> bool {
        self.shared.is_unset()
            && self.orphan_files.is_unset()
            && self.unused_exports.is_unset()
            && self.unused_members.is_unset()
            && self.export_hygiene.is_unset()
            && self.file_size.is_unset()
            && self.function_size.is_unset()
            && self.package_cycles.is_unset()
            && self.client_server_boundaries.is_unset()
    }

    fn by_metric(self) -> impl Iterator<Item = (String, RegressionLimitSetting)> {
        let ProductionMetricRegressionLimits {
            shared,
            orphan_files,
            unused_exports,
            unused_members,
            export_hygiene,
            file_size,
            function_size,
            package_cycles,
            client_server_boundaries,
        } = self;
        shared.by_metric().chain(
            [
                (Metric::OrphanFiles.key().to_owned(), orphan_files),
                (Metric::UnusedExports.key().to_owned(), unused_exports),
                (Metric::UnusedMembers.key().to_owned(), unused_members),
                (Metric::ExportHygiene.key().to_owned(), export_hygiene),
                (Metric::FileSize.key().to_owned(), file_size),
                (Metric::FunctionSize.key().to_owned(), function_size),
                (Metric::PackageCycles.key().to_owned(), package_cycles),
                (
                    Metric::ClientServerBoundaries.key().to_owned(),
                    client_server_boundaries,
                ),
            ]
            .into_iter()
            .filter(|(_, setting)| !setting.is_unset()),
        )
    }
}

impl MetricRegressionLimits {
    fn is_unset(&self) -> bool {
        [
            &self.erosion,
            &self.cognitive_complexity,
            &self.duplication,
            &self.verbosity,
            &self.import_cycles,
            &self.boundaries,
            &self.unresolved_imports,
            &self.hazards,
            &self.policies,
        ]
        .into_iter()
        .chain(self.external.values())
        .all(RegressionLimitSetting::is_unset)
    }

    fn by_metric(self) -> impl Iterator<Item = (String, RegressionLimitSetting)> {
        let MetricRegressionLimits {
            erosion,
            cognitive_complexity,
            duplication,
            verbosity,
            import_cycles,
            boundaries,
            unresolved_imports,
            hazards,
            policies,
            external,
        } = self;
        all_source_set_metric_pairs([
            erosion,
            cognitive_complexity,
            duplication,
            verbosity,
            import_cycles,
            boundaries,
            unresolved_imports,
            hazards,
            policies,
        ])
        .chain(external)
        .filter(|(_, setting)| !setting.is_unset())
    }
}

const DEPENDENCY_METRICS: [Metric; 8] = [
    Metric::UnusedDependencies,
    Metric::UnlistedDependencies,
    Metric::DevInProductionDependencies,
    Metric::TypeOnlyDependencies,
    Metric::TestOnlyDependencies,
    Metric::UnusedOptionalDependencies,
    Metric::DependencyCatalogsAndOverrides,
    Metric::UnlistedBinaries,
];

const ALL_SOURCE_SET_METRICS: [Metric; 9] = [
    Metric::Erosion,
    Metric::CognitiveComplexity,
    Metric::Duplication,
    Metric::Verbosity,
    Metric::ImportCycles,
    Metric::Boundaries,
    Metric::UnresolvedImports,
    Metric::Hazards,
    Metric::Policies,
];

fn metric_pairs<T, const N: usize>(
    metrics: [Metric; N],
    values: [T; N],
) -> impl Iterator<Item = (String, T)> {
    metrics
        .into_iter()
        .zip(values)
        .map(|(metric, value)| (metric.key().to_owned(), value))
}

fn dependency_metric_pairs<T>(values: [T; 8]) -> impl Iterator<Item = (String, T)> {
    metric_pairs(DEPENDENCY_METRICS, values)
}

struct RegressionLimitParts {
    every_source_set: Vec<(String, RegressionLimitSetting)>,
    one_source_set: Vec<(SourceSet, String, RegressionLimitSetting)>,
}

impl LanguageRegressionLimitsFile {
    fn into_parts(self) -> RegressionLimitParts {
        let LanguageRegressionLimitsFile {
            erosion,
            cognitive_complexity,
            duplication,
            verbosity,
            import_cycles,
            boundaries,
            orphan_files,
            unresolved_imports,
            unused_exports,
            unused_members,
            export_hygiene,
            file_size,
            function_size,
            package_cycles,
            client_server_boundaries,
            hazards,
            policies,
            unused_dependencies,
            unlisted_dependencies,
            dev_in_production_dependencies,
            type_only_dependencies,
            test_only_dependencies,
            unused_optional_dependencies,
            dependency_catalogs_and_overrides,
            unlisted_binaries,
            production,
            test,
            generated,
            vendored,
            external,
        } = self;
        let dependency_limits = dependency_metric_pairs([
            unused_dependencies,
            unlisted_dependencies,
            dev_in_production_dependencies,
            type_only_dependencies,
            test_only_dependencies,
            unused_optional_dependencies,
            dependency_catalogs_and_overrides,
            unlisted_binaries,
        ])
        .filter(|(_, setting)| !setting.is_unset());
        let every_source_set = ProductionMetricRegressionLimits {
            shared: MetricRegressionLimits {
                erosion,
                cognitive_complexity,
                duplication,
                verbosity,
                import_cycles,
                boundaries,
                unresolved_imports,
                hazards,
                policies,
                external,
            },
            orphan_files,
            unused_exports,
            unused_members,
            export_hygiene,
            file_size,
            function_size,
            package_cycles,
            client_server_boundaries,
        }
        .by_metric()
        .chain(dependency_limits)
        .collect();
        let production_limits = production
            .by_metric()
            .map(|(metric, setting)| (SourceSet::Production, metric, setting));
        let other_limits = [
            (SourceSet::Test, test),
            (SourceSet::Generated, generated),
            (SourceSet::Vendored, vendored),
        ]
        .into_iter()
        .flat_map(|(source_set, limits)| {
            limits
                .by_metric()
                .map(move |(metric, setting)| (source_set, metric, setting))
        });
        RegressionLimitParts {
            every_source_set,
            one_source_set: production_limits.chain(other_limits).collect(),
        }
    }
}

impl RegressionLimitsFile {
    fn normalized(mut self) -> RegressionLimitsFile {
        self.per_file = self.per_file.filter(|&enabled| enabled);
        self
    }

    pub(super) fn into_regression_limits(self) -> RegressionLimits {
        let RegressionLimitsFile {
            per_file,
            erosion,
            cognitive_complexity,
            duplication,
            verbosity,
            import_cycles,
            boundaries,
            orphan_files,
            unresolved_imports,
            unused_exports,
            unused_members,
            export_hygiene,
            file_size,
            function_size,
            package_cycles,
            client_server_boundaries,
            hazards,
            policies,
            unused_dependencies,
            unlisted_dependencies,
            dev_in_production_dependencies,
            type_only_dependencies,
            test_only_dependencies,
            unused_optional_dependencies,
            dependency_catalogs_and_overrides,
            unlisted_binaries,
            weakened_tests,
            added_suppressions,
            loosened_checks,
            test_only_branches,
            production,
            test,
            generated,
            vendored,
            languages,
            external,
        } = self;
        let mut top = LanguageRegressionLimitsFile {
            erosion,
            cognitive_complexity,
            duplication,
            verbosity,
            import_cycles,
            boundaries,
            orphan_files,
            unresolved_imports,
            unused_exports,
            unused_members,
            export_hygiene,
            file_size,
            function_size,
            package_cycles,
            client_server_boundaries,
            hazards,
            policies,
            unused_dependencies,
            unlisted_dependencies,
            dev_in_production_dependencies,
            type_only_dependencies,
            test_only_dependencies,
            unused_optional_dependencies,
            dependency_catalogs_and_overrides,
            unlisted_binaries,
            production,
            test,
            generated,
            vendored,
            external,
        }
        .into_parts();
        top.every_source_set.extend(
            [
                (
                    DiffCheckRule::WeakenedTests.key().to_owned(),
                    weakened_tests,
                ),
                (
                    DiffCheckRule::AddedSuppressions.key().to_owned(),
                    added_suppressions,
                ),
                (
                    DiffCheckRule::LoosenedChecks.key().to_owned(),
                    loosened_checks,
                ),
                (
                    DiffCheckRule::TestOnlyBranches.key().to_owned(),
                    test_only_branches,
                ),
            ]
            .into_iter()
            .filter(|(_, setting)| !setting.is_unset()),
        );
        let language_limits = languages
            .into_iter()
            .map(|(language, file)| {
                let parts = file.into_parts();
                (
                    language,
                    LanguageRegressionLimits::new(parts.every_source_set, parts.one_source_set),
                )
            })
            .collect();
        RegressionLimits::new(
            per_file.unwrap_or(false),
            top.every_source_set,
            top.one_source_set,
            language_limits,
        )
    }
}

fn all_source_set_metric_pairs<T>(values: [T; 9]) -> impl Iterator<Item = (String, T)> {
    metric_pairs(ALL_SOURCE_SET_METRICS, values)
}

macro_rules! source_set_budgets_struct {
    (
        $name:ident,
        $prod_desc:literal,
        $test_desc:literal,
        $gen_desc:literal,
        $vend_desc:literal
        $(, $(#[$extra_meta:meta])* $extra_field:ident : $extra_ty:ty )* $(,)?
    ) => {
        #[derive(Debug, Clone, Default, Deserialize, Serialize, JsonSchema)]
        #[serde(deny_unknown_fields)]
        pub(super) struct $name {
            #[serde(default)]
            #[schemars(description = $prod_desc)]
            production: ProductionMetricBudgets,
            #[serde(default)]
            #[schemars(description = $test_desc)]
            test: MetricBudgets,
            #[serde(default)]
            #[schemars(description = $gen_desc)]
            generated: MetricBudgets,
            #[serde(default)]
            #[schemars(description = $vend_desc)]
            vendored: MetricBudgets,
            $(
                $(#[$extra_meta])*
                $extra_field: $extra_ty,
            )*
        }
    };
}

source_set_budgets_struct!(
    SourceSetBudgets,
    "The Budgets of the Production Source set.",
    "The Budgets of the Test Source set.",
    "The Budgets of the Generated Source set.",
    "The Budgets of the Vendored Source set.",
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest share of declared dependencies that may be unused, from 0 to 1."
    )]
    unused_dependencies: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest share of imported external packages that may be unlisted, from 0 to 1."
    )]
    unlisted_dependencies: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest share of production-imported external packages that may be dev-only, from 0 to 1."
    )]
    dev_in_production_dependencies: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest share of declared runtime dependencies that may be imported only through type-only imports, from 0 to 1."
    )]
    type_only_dependencies: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest share of declared runtime dependencies that may be imported only by Test files, from 0 to 1."
    )]
    test_only_dependencies: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest share of declared optional dependencies that may be unused, from 0 to 1."
    )]
    unused_optional_dependencies: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest share of catalog and override entries that may be unused, missing, or misconfigured, from 0 to 1."
    )]
    dependency_catalogs_and_overrides: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest share of checked script binaries that may be unlisted, from 0 to 1."
    )]
    unlisted_binaries: Option<Budget>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[schemars(
        description = "Per-Language-plugin Budgets keyed by Language plugin name. Each entry holds Source set Budgets and Dependency hygiene Budgets compared with that Language plugin's own ratios."
    )]
    languages: BTreeMap<String, LanguageBudgetsFile>,
);

source_set_budgets_struct!(
    LanguageBudgetsFile,
    "The Budgets of the Production Source set for this Language plugin.",
    "The Budgets of the Test Source set for this Language plugin.",
    "The Budgets of the Generated Source set for this Language plugin.",
    "The Budgets of the Vendored Source set for this Language plugin.",
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest share of declared dependencies that may be unused for this Language plugin, from 0 to 1."
    )]
    unused_dependencies: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest share of imported external packages that may be unlisted for this Language plugin, from 0 to 1."
    )]
    unlisted_dependencies: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest share of production-imported external packages that may be dev-only for this Language plugin, from 0 to 1."
    )]
    dev_in_production_dependencies: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest share of declared runtime dependencies that may be imported only through type-only imports for this Language plugin, from 0 to 1."
    )]
    type_only_dependencies: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest share of declared runtime dependencies that may be imported only by Test files for this Language plugin, from 0 to 1."
    )]
    test_only_dependencies: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest share of declared optional dependencies that may be unused for this Language plugin, from 0 to 1."
    )]
    unused_optional_dependencies: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest share of catalog and override entries that may be unused, missing, or misconfigured for this Language plugin, from 0 to 1."
    )]
    dependency_catalogs_and_overrides: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest share of checked script binaries that may be unlisted for this Language plugin, from 0 to 1."
    )]
    unlisted_binaries: Option<Budget>,
);

source_set_budgets_struct!(
    NewFileBudgetsFile,
    "The new-file Budgets of the Production Source set.",
    "The new-file Budgets of the Test Source set.",
    "The new-file Budgets of the Generated Source set.",
    "The new-file Budgets of the Vendored Source set.",
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[schemars(
        description = "Per-Language-plugin new-file Budgets keyed by Language plugin name. Each entry holds Source set new-file Budgets compared with newly added files of that Language plugin."
    )]
    languages: BTreeMap<String, LanguageNewFileBudgetsFile>,
);

source_set_budgets_struct!(
    LanguageNewFileBudgetsFile,
    "The new-file Budgets of the Production Source set for this Language plugin.",
    "The new-file Budgets of the Test Source set for this Language plugin.",
    "The new-file Budgets of the Generated Source set for this Language plugin.",
    "The new-file Budgets of the Vendored Source set for this Language plugin.",
);

#[derive(Debug, Clone, Default, Deserialize, Serialize, JsonSchema)]
struct ProductionMetricBudgets {
    #[serde(flatten)]
    common: SharedMetricBudgets,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest Orphan files ratio, from 0 to 1. Applies to the Production Source set only."
    )]
    orphan_files: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest Unused exports ratio, from 0 to 1. Applies to the Production Source set only."
    )]
    unused_exports: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest Unused members ratio, from 0 to 1. Applies to the Production Source set only."
    )]
    unused_members: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest Export hygiene ratio, from 0 to 1. Applies to the Production Source set only."
    )]
    export_hygiene: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest Test gap ratio, from 0 to 1. Applies to the Production Source set only."
    )]
    test_gap: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest Mutation gap ratio, from 0 to 1. Applies to the Production Source set only."
    )]
    mutation_gap: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest CRAP ratio, from 0 to 1. Applies to the Production Source set only."
    )]
    crap: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest File size ratio, from 0 to 1. Applies to the Production Source set only."
    )]
    file_size: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest Function size ratio, from 0 to 1. Applies to the Production Source set only."
    )]
    function_size: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest Package cycles ratio, from 0 to 1. Applies to the Production Source set only."
    )]
    package_cycles: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest Client-server boundaries ratio, from 0 to 1. Applies to the Production Source set only."
    )]
    client_server_boundaries: Option<Budget>,
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    external: BTreeMap<String, Budget>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, JsonSchema)]
struct MetricBudgets {
    #[serde(flatten)]
    common: SharedMetricBudgets,
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    external: BTreeMap<String, Budget>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, JsonSchema)]
struct SharedMetricBudgets {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest Erosion ratio, from 0 to 1."
    )]
    erosion: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest Cognitive complexity ratio, from 0 to 1."
    )]
    cognitive_complexity: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest Duplication ratio, from 0 to 1."
    )]
    duplication: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest Verbosity ratio, from 0 to 1."
    )]
    verbosity: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest Import cycles ratio, from 0 to 1."
    )]
    import_cycles: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest Boundaries ratio, from 0 to 1."
    )]
    boundaries: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest Unresolved imports ratio, from 0 to 1."
    )]
    unresolved_imports: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest Hazards ratio, from 0 to 1."
    )]
    hazards: Option<Budget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(min = 0, max = 1),
        description = "The highest Policies ratio, from 0 to 1."
    )]
    policies: Option<Budget>,
}

impl LanguageNewFileBudgetsFile {
    fn is_unset(&self) -> bool {
        self.production.is_unset()
            && self.test.is_unset()
            && self.generated.is_unset()
            && self.vendored.is_unset()
    }

    fn into_entries(self) -> Vec<(SourceSet, String, Budget)> {
        source_set_budget_entries(self.production, self.test, self.generated, self.vendored)
    }
}

impl NewFileBudgetsFile {
    pub(super) fn is_unset(&self) -> bool {
        self.production.is_unset()
            && self.test.is_unset()
            && self.generated.is_unset()
            && self.vendored.is_unset()
            && self
                .languages
                .values()
                .all(LanguageNewFileBudgetsFile::is_unset)
    }

    pub(super) fn into_entries(self) -> BudgetEntries {
        let languages = self
            .languages
            .into_iter()
            .map(|(language, entry)| {
                (
                    language,
                    LanguageBudgetEntries {
                        set: entry.into_entries(),
                        dependency_set: Vec::new(),
                    },
                )
            })
            .collect();
        BudgetEntries {
            set: source_set_budget_entries(
                self.production,
                self.test,
                self.generated,
                self.vendored,
            ),
            dependency_set: Vec::new(),
            languages,
        }
    }
}

pub(super) struct LanguageBudgetEntries {
    pub(super) set: Vec<(SourceSet, String, Budget)>,
    pub(super) dependency_set: Vec<(String, Budget)>,
}

pub(super) struct BudgetEntries {
    pub(super) set: Vec<(SourceSet, String, Budget)>,
    pub(super) dependency_set: Vec<(String, Budget)>,
    pub(super) languages: BTreeMap<String, LanguageBudgetEntries>,
}

fn source_set_budget_entries(
    production: ProductionMetricBudgets,
    test: MetricBudgets,
    generated: MetricBudgets,
    vendored: MetricBudgets,
) -> Vec<(SourceSet, String, Budget)> {
    let production_entries = production
        .common
        .into_pairs()
        .chain(
            production
                .orphan_files
                .map(|ratio| (Metric::OrphanFiles.key().to_owned(), ratio)),
        )
        .chain(
            production
                .unused_exports
                .map(|ratio| (Metric::UnusedExports.key().to_owned(), ratio)),
        )
        .chain(
            production
                .unused_members
                .map(|ratio| (Metric::UnusedMembers.key().to_owned(), ratio)),
        )
        .chain(
            production
                .export_hygiene
                .map(|ratio| (Metric::ExportHygiene.key().to_owned(), ratio)),
        )
        .chain(
            production
                .test_gap
                .map(|ratio| (Metric::TestGap.key().to_owned(), ratio)),
        )
        .chain(
            production
                .mutation_gap
                .map(|ratio| (Metric::MutationGap.key().to_owned(), ratio)),
        )
        .chain(
            production
                .crap
                .map(|ratio| (Metric::Crap.key().to_owned(), ratio)),
        )
        .chain(
            production
                .file_size
                .map(|ratio| (Metric::FileSize.key().to_owned(), ratio)),
        )
        .chain(
            production
                .function_size
                .map(|ratio| (Metric::FunctionSize.key().to_owned(), ratio)),
        )
        .chain(
            production
                .package_cycles
                .map(|ratio| (Metric::PackageCycles.key().to_owned(), ratio)),
        )
        .chain(
            production
                .client_server_boundaries
                .map(|ratio| (Metric::ClientServerBoundaries.key().to_owned(), ratio)),
        )
        .chain(production.external)
        .map(|(metric, ratio)| (SourceSet::Production, metric, ratio));
    let other_entries = [
        (SourceSet::Test, test),
        (SourceSet::Generated, generated),
        (SourceSet::Vendored, vendored),
    ]
    .into_iter()
    .flat_map(|(source_set, metric_budgets)| {
        metric_budgets
            .common
            .into_pairs()
            .chain(metric_budgets.external)
            .map(move |(metric, ratio)| (source_set, metric, ratio))
    });
    production_entries.chain(other_entries).collect()
}

impl SourceSetBudgets {
    pub(super) fn set(&mut self, source_set: SourceSet, metric: &str, budget: Budget) {
        match source_set {
            SourceSet::Production => self.production.set(metric, budget),
            SourceSet::Test => self.test.set(metric, budget),
            SourceSet::Generated => self.generated.set(metric, budget),
            SourceSet::Vendored => self.vendored.set(metric, budget),
        }
    }

    pub(super) fn into_entries(self) -> BudgetEntries {
        let SourceSetBudgets {
            production,
            test,
            generated,
            vendored,
            unused_dependencies,
            unlisted_dependencies,
            dev_in_production_dependencies,
            type_only_dependencies,
            test_only_dependencies,
            unused_optional_dependencies,
            dependency_catalogs_and_overrides,
            unlisted_binaries,
            languages,
        } = self;
        let dependency_set = dependency_metric_pairs([
            unused_dependencies,
            unlisted_dependencies,
            dev_in_production_dependencies,
            type_only_dependencies,
            test_only_dependencies,
            unused_optional_dependencies,
            dependency_catalogs_and_overrides,
            unlisted_binaries,
        ])
        .filter_map(|(metric, ratio)| Some((metric, ratio?)))
        .collect();
        let languages = languages
            .into_iter()
            .map(|(language, entry)| {
                let dep_set = dependency_metric_pairs([
                    entry.unused_dependencies,
                    entry.unlisted_dependencies,
                    entry.dev_in_production_dependencies,
                    entry.type_only_dependencies,
                    entry.test_only_dependencies,
                    entry.unused_optional_dependencies,
                    entry.dependency_catalogs_and_overrides,
                    entry.unlisted_binaries,
                ])
                .filter_map(|(metric, ratio)| Some((metric, ratio?)))
                .collect();
                (
                    language,
                    LanguageBudgetEntries {
                        set: source_set_budget_entries(
                            entry.production,
                            entry.test,
                            entry.generated,
                            entry.vendored,
                        ),
                        dependency_set: dep_set,
                    },
                )
            })
            .collect();
        BudgetEntries {
            set: source_set_budget_entries(production, test, generated, vendored),
            dependency_set,
            languages,
        }
    }
}

impl SharedMetricBudgets {
    fn is_unset(&self) -> bool {
        [
            self.erosion,
            self.cognitive_complexity,
            self.duplication,
            self.verbosity,
            self.import_cycles,
            self.boundaries,
            self.unresolved_imports,
            self.hazards,
            self.policies,
        ]
        .into_iter()
        .all(|entry| entry.is_none())
    }

    fn set_known(&mut self, metric: &str, budget: Budget) -> bool {
        match Metric::from_key(metric) {
            Some(Metric::Erosion) => self.erosion = Some(budget),
            Some(Metric::CognitiveComplexity) => self.cognitive_complexity = Some(budget),
            Some(Metric::Duplication) => self.duplication = Some(budget),
            Some(Metric::Verbosity) => self.verbosity = Some(budget),
            Some(Metric::ImportCycles) => self.import_cycles = Some(budget),
            Some(Metric::Boundaries) => self.boundaries = Some(budget),
            Some(Metric::UnresolvedImports) => self.unresolved_imports = Some(budget),
            Some(Metric::Hazards) => self.hazards = Some(budget),
            Some(Metric::Policies) => self.policies = Some(budget),
            _ => return false,
        }
        true
    }

    fn into_pairs(self) -> impl Iterator<Item = (String, Budget)> {
        all_source_set_metric_pairs([
            self.erosion,
            self.cognitive_complexity,
            self.duplication,
            self.verbosity,
            self.import_cycles,
            self.boundaries,
            self.unresolved_imports,
            self.hazards,
            self.policies,
        ])
        .filter_map(|(metric, ratio)| Some((metric, ratio?)))
    }
}

impl ProductionMetricBudgets {
    fn is_unset(&self) -> bool {
        let slots = [
            self.orphan_files,
            self.unused_exports,
            self.unused_members,
            self.export_hygiene,
            self.test_gap,
            self.mutation_gap,
            self.crap,
            self.file_size,
            self.function_size,
            self.package_cycles,
            self.client_server_boundaries,
        ];
        self.common.is_unset() && self.external.is_empty() && slots.iter().all(Option::is_none)
    }

    fn production_slot_mut(&mut self, metric: Metric) -> Option<&mut Option<Budget>> {
        [
            (Metric::OrphanFiles, &mut self.orphan_files),
            (Metric::UnusedExports, &mut self.unused_exports),
            (Metric::UnusedMembers, &mut self.unused_members),
            (Metric::ExportHygiene, &mut self.export_hygiene),
            (Metric::TestGap, &mut self.test_gap),
            (Metric::MutationGap, &mut self.mutation_gap),
            (Metric::Crap, &mut self.crap),
            (Metric::FileSize, &mut self.file_size),
            (Metric::FunctionSize, &mut self.function_size),
            (Metric::PackageCycles, &mut self.package_cycles),
            (
                Metric::ClientServerBoundaries,
                &mut self.client_server_boundaries,
            ),
        ]
        .into_iter()
        .find_map(|(candidate, slot)| (candidate == metric).then_some(slot))
    }

    fn set(&mut self, metric: &str, budget: Budget) {
        if self.common.set_known(metric, budget) {
            return;
        }
        if let Some(slot) = Metric::from_key(metric).and_then(|m| self.production_slot_mut(m)) {
            *slot = Some(budget);
        } else {
            self.external.insert(metric.to_owned(), budget);
        }
    }
}

impl MetricBudgets {
    fn is_unset(&self) -> bool {
        self.common.is_unset() && self.external.is_empty()
    }

    fn set(&mut self, metric: &str, budget: Budget) {
        if !self.common.set_known(metric, budget) {
            self.external.insert(metric.to_owned(), budget);
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct LanguageGlobs {
    #[schemars(description = "The name of the Language plugin, such as typescript-javascript.")]
    plugin: String,
    #[schemars(
        description = "Globs of repository-relative folders or files that the Language plugin measures; a folder covers every file below it."
    )]
    include: Vec<String>,
    #[serde(default)]
    #[schemars(
        description = "Globs of repository-relative folders or files inside the included ones that the Language plugin leaves out."
    )]
    exclude: Vec<String>,
}

impl LanguageGlobs {
    pub(super) fn new(plugin: String, include: Vec<String>) -> LanguageGlobs {
        LanguageGlobs {
            plugin,
            include,
            exclude: Vec::new(),
        }
    }

    pub(super) fn into_parts(self) -> (String, Vec<String>, Vec<String>) {
        (self.plugin, self.include, self.exclude)
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct SourceSetGlobs {
    #[serde(default)]
    #[schemars(description = "Globs of files that belong to the Production Source set.")]
    production: Vec<String>,
    #[serde(default)]
    #[schemars(description = "Globs of files that belong to the Test Source set.")]
    test: Vec<String>,
    #[serde(default)]
    #[schemars(description = "Globs of files that belong to the Generated Source set.")]
    generated: Vec<String>,
    #[serde(default)]
    #[schemars(description = "Globs of files that belong to the Vendored Source set.")]
    vendored: Vec<String>,
}

impl SourceSetGlobs {
    pub(super) fn slots_mut(&mut self) -> [(SourceSet, &mut Vec<String>); 4] {
        [
            (SourceSet::Production, &mut self.production),
            (SourceSet::Test, &mut self.test),
            (SourceSet::Generated, &mut self.generated),
            (SourceSet::Vendored, &mut self.vendored),
        ]
    }

    pub(super) fn into_by_precedence(self) -> [(SourceSet, &'static str, Vec<String>); 4] {
        [
            (SourceSet::Vendored, "vendored", self.vendored),
            (SourceSet::Generated, "generated", self.generated),
            (SourceSet::Test, "test", self.test),
            (SourceSet::Production, "production", self.production),
        ]
    }
}
