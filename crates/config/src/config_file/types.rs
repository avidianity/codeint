use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::path::PathBuf;

use codeint_model::{Metric, RepoPath, SourceSet};
use globset::GlobSet;
use serde::Serialize;

use super::schema::{
    Budget, ConfigurationFile, LanguageGlobs, NewFileBudgetsFile, OutputFormat, PluginKind,
    SourceSetBudgets, SourceSetGlobs,
};
use crate::RegressionLimits;
use crate::boundaries::Boundaries;
use crate::config_error::{ConfigFileKind, ConfigurationFileError, KeyPath, KeySegment, glob_set};
use crate::dependencies::DependenciesConfig;
use crate::dialects::DialectRules;
use crate::diff_checks::DiffChecksConfig;
use crate::duplication::DuplicationConfig;
use crate::export_hygiene::ExportHygieneConfig;
use crate::framework_profiles::FrameworkProfilesConfig;
use crate::hazards::HazardsConfig;
use crate::policies::PoliciesConfig;
use crate::ratchet::RatchetConfig;
use crate::suppressions::SuppressionsConfig;
use crate::thresholds::{CrapConfig, FunctionSizeConfig, ThresholdOverrides};
use crate::unresolved_imports::UnresolvedImportsConfig;
use crate::unused_exports::UnusedExportsConfig;
use crate::unused_members::UnusedMembersConfig;

pub use crate::repo_state::DEPENDENCY_METRIC_KEYS;

pub const TEST_GAP_METRIC_KEY: &str = Metric::TestGap.key();
pub const MUTATION_GAP_METRIC_KEY: &str = Metric::MutationGap.key();
pub const CRAP_METRIC_KEY: &str = Metric::Crap.key();
pub const HAZARDS_METRIC_KEY: &str = Metric::Hazards.key();

pub(super) const DEFAULT_PLUGIN_MEMORY_MB: u64 = 64;
pub(super) const DEFAULT_PLUGIN_TIMEOUT_MS: u64 = 5_000;
pub const MIN_PLUGIN_MEMORY_MB: u64 = 1;
pub const MAX_PLUGIN_MEMORY_MB: u64 = 4096;
pub const MIN_PLUGIN_TIMEOUT_MS: u64 = 1;
pub const MAX_PLUGIN_TIMEOUT_MS: u64 = 300_000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FileSizeConfig {
    pub max_source_lines: Option<NonZeroU32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PluginLimits {
    pub memory_mb: u64,
    pub timeout_ms: u64,
}

impl Default for PluginLimits {
    fn default() -> PluginLimits {
        PluginLimits {
            memory_mb: DEFAULT_PLUGIN_MEMORY_MB,
            timeout_ms: DEFAULT_PLUGIN_TIMEOUT_MS,
        }
    }
}

impl PluginLimits {
    pub fn memory_bytes(self) -> usize {
        usize::try_from(self.memory_mb.saturating_mul(1024 * 1024)).unwrap_or(usize::MAX)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ClientServerBoundariesConfig {
    pub enabled: bool,
    pub public_env_prefixes: Option<Vec<String>>,
}

#[derive(Debug, Default)]
pub struct Configuration {
    pub format: OutputFormat,
    pub source_set_overrides: SourceSetOverrides,
    pub budgets: Budgets,
    pub new_file_budgets: Budgets,
    pub languages: Languages,
    pub regression_limits: RegressionLimits,
    pub plugins: Vec<PluginDeclaration>,
    pub plugin_limits: PluginLimits,
    pub boundaries: Option<Boundaries>,
    pub dependencies: DependenciesConfig,
    pub unresolved_imports: UnresolvedImportsConfig,
    pub unused_exports: UnusedExportsConfig,
    pub unused_members: UnusedMembersConfig,
    pub export_hygiene: ExportHygieneConfig,
    pub duplication: DuplicationConfig,
    pub file_size: FileSizeConfig,
    pub function_size: FunctionSizeConfig,
    pub client_server_boundaries: ClientServerBoundariesConfig,
    pub crap: CrapConfig,
    pub threshold_overrides: ThresholdOverrides,
    pub entry_points: EntryPoints,
    pub coverage_reports: Vec<String>,
    pub mutation_reports: Vec<String>,
    pub dialects: BTreeMap<String, DialectRules>,
    pub hazards: HazardsConfig,
    pub policies: PoliciesConfig,
    pub framework_profiles: FrameworkProfilesConfig,
    pub ratchet: RatchetConfig,
    pub suppressions: SuppressionsConfig,
    pub diff_checks: DiffChecksConfig,
    pub(super) config_file: ConfigFileKind,
    pub(super) effective: ConfigurationFile,
}

impl Configuration {
    pub fn config_file(&self) -> ConfigFileKind {
        self.config_file
    }

    pub(crate) fn source_set_globs_for(&self, source_set: SourceSet) -> &[String] {
        self.effective.source_set_globs_for(source_set)
    }

    pub(crate) fn language_exclude_globs(
        &self,
    ) -> BTreeMap<String, std::collections::BTreeSet<String>> {
        self.effective.language_exclude_globs()
    }
}

impl Serialize for Configuration {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.effective.serialize(serializer)
    }
}

#[derive(Debug, Default)]
pub struct EntryPoints {
    globs: Option<GlobSet>,
}

impl EntryPoints {
    pub fn is_empty(&self) -> bool {
        self.globs.is_none()
    }

    pub fn matches(&self, path: &RepoPath) -> bool {
        self.globs
            .as_ref()
            .is_some_and(|globs| globs.is_match(path.as_str()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sha256Digest([u8; 32]);

impl Sha256Digest {
    pub fn parse_hex(hex: &str) -> Option<Sha256Digest> {
        let bytes = hex.as_bytes();
        if bytes.len() != 64 {
            return None;
        }
        let mut digest = [0u8; 32];
        let (pairs, _) = bytes.as_chunks::<2>();
        for (slot, pair) in digest.iter_mut().zip(pairs) {
            let high = hex_nibble(pair[0])?;
            let low = hex_nibble(pair[1])?;
            *slot = (high << 4) | low;
        }
        Some(Sha256Digest(digest))
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    pub fn to_hex(&self) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut out = String::with_capacity(64);
        for &byte in &self.0 {
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 0x0f) as usize] as char);
        }
        out
    }
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginSource {
    Path(PathBuf),
    HttpsUrl(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginDeclaration {
    pub name: String,
    pub kind: PluginKind,
    pub source: PluginSource,
    pub sha256: Sha256Digest,
}

#[derive(Debug, Default)]
pub struct LanguageBudgets {
    pub(super) set: Vec<(SourceSet, String, Budget)>,
    pub(super) dependency_set: Vec<(String, Budget)>,
}

impl LanguageBudgets {
    pub fn is_empty(&self) -> bool {
        self.set.is_empty() && self.dependency_set.is_empty()
    }

    pub fn budget(&self, source_set: SourceSet, metric: Metric) -> Option<Budget> {
        self.budget_for_key(source_set, metric.key())
    }

    pub fn budget_for_key(&self, source_set: SourceSet, metric_key: &str) -> Option<Budget> {
        self.set
            .iter()
            .find(|(set, measured, _)| *set == source_set && measured == metric_key)
            .map(|(_, _, budget)| *budget)
    }

    pub fn dependency_budget(&self, metric_key: &str) -> Option<Budget> {
        self.dependency_set
            .iter()
            .find(|(measured, _)| measured == metric_key)
            .map(|(_, budget)| *budget)
    }

    pub(crate) fn source_set_entries(&self) -> &[(SourceSet, String, Budget)] {
        &self.set
    }

    pub(crate) fn dependency_entries(&self) -> &[(String, Budget)] {
        &self.dependency_set
    }
}

#[derive(Debug, Default)]
pub struct Budgets {
    pub(super) top: LanguageBudgets,
    pub(super) languages: BTreeMap<String, LanguageBudgets>,
}

impl Budgets {
    pub fn is_empty(&self) -> bool {
        self.top.is_empty() && self.languages.values().all(LanguageBudgets::is_empty)
    }

    pub fn has_language_budgets(&self) -> bool {
        self.languages.values().any(|entry| !entry.is_empty())
    }

    pub fn language_names(&self) -> impl Iterator<Item = &str> {
        self.languages.keys().map(String::as_str)
    }

    pub fn language_budgets(&self, language: &str) -> Option<&LanguageBudgets> {
        self.languages.get(language)
    }

    pub fn language_budget(
        &self,
        language: &str,
        source_set: SourceSet,
        metric: Metric,
    ) -> Option<Budget> {
        self.languages.get(language)?.budget(source_set, metric)
    }

    pub fn language_dependency_budget(&self, language: &str, metric_key: &str) -> Option<Budget> {
        self.languages.get(language)?.dependency_budget(metric_key)
    }

    pub fn language_production_test_gap(&self, language: &str) -> Option<f64> {
        self.languages
            .get(language)?
            .budget_for_key(SourceSet::Production, TEST_GAP_METRIC_KEY)
            .map(Budget::ratio)
    }

    pub fn language_production_mutation_gap(&self, language: &str) -> Option<f64> {
        self.languages
            .get(language)?
            .budget_for_key(SourceSet::Production, MUTATION_GAP_METRIC_KEY)
            .map(Budget::ratio)
    }

    pub fn language_production_crap(&self, language: &str) -> Option<f64> {
        self.languages
            .get(language)?
            .budget_for_key(SourceSet::Production, CRAP_METRIC_KEY)
            .map(Budget::ratio)
    }

    pub fn has_any_production_test_gap(&self) -> bool {
        self.production_test_gap().is_some()
            || self.languages.values().any(|entry| {
                entry
                    .budget_for_key(SourceSet::Production, TEST_GAP_METRIC_KEY)
                    .is_some()
            })
    }

    pub fn has_any_production_mutation_gap(&self) -> bool {
        self.production_mutation_gap().is_some()
            || self.languages.values().any(|entry| {
                entry
                    .budget_for_key(SourceSet::Production, MUTATION_GAP_METRIC_KEY)
                    .is_some()
            })
    }

    pub fn has_any_production_crap(&self) -> bool {
        self.production_crap().is_some()
            || self.languages.values().any(|entry| {
                entry
                    .budget_for_key(SourceSet::Production, CRAP_METRIC_KEY)
                    .is_some()
            })
    }

    pub fn has_any_production_function_size(&self) -> bool {
        self.has_any_production_metric(Metric::FunctionSize)
    }

    pub fn has_any_production_metric(&self, metric: Metric) -> bool {
        let key = metric.key();
        self.top
            .budget_for_key(SourceSet::Production, key)
            .is_some()
            || self
                .languages
                .values()
                .any(|entry| entry.budget_for_key(SourceSet::Production, key).is_some())
    }

    pub fn budget(&self, source_set: SourceSet, metric: Metric) -> Option<Budget> {
        self.top.budget(source_set, metric)
    }

    pub fn budget_for_key(&self, source_set: SourceSet, metric_key: &str) -> Option<Budget> {
        self.top.budget_for_key(source_set, metric_key)
    }

    pub fn production_test_gap(&self) -> Option<f64> {
        self.top
            .budget_for_key(SourceSet::Production, TEST_GAP_METRIC_KEY)
            .map(Budget::ratio)
    }

    pub fn production_mutation_gap(&self) -> Option<f64> {
        self.top
            .budget_for_key(SourceSet::Production, MUTATION_GAP_METRIC_KEY)
            .map(Budget::ratio)
    }

    pub fn production_crap(&self) -> Option<f64> {
        self.top
            .budget_for_key(SourceSet::Production, CRAP_METRIC_KEY)
            .map(Budget::ratio)
    }

    pub fn dependency_budget(&self, metric_key: &str) -> Option<Budget> {
        self.top.dependency_budget(metric_key)
    }

    pub(crate) fn source_set_entries(&self) -> &[(SourceSet, String, Budget)] {
        self.top.source_set_entries()
    }

    pub(crate) fn dependency_entries(&self) -> &[(String, Budget)] {
        self.top.dependency_entries()
    }
}

#[derive(Debug, Default)]
pub struct Languages {
    config_file: ConfigFileKind,
    entries: Option<Vec<LanguageEntry>>,
}

#[derive(Debug)]
struct LanguageEntry {
    plugin_key: KeyPath,
    plugin: String,
    include: GlobSet,
    exclude: GlobSet,
}

#[derive(Debug)]
pub struct LanguageCoverage<'languages> {
    entries: Option<Vec<&'languages LanguageEntry>>,
}

impl Languages {
    pub fn retain_plugins(&mut self, plugin_names: &[&str]) -> Vec<String> {
        let Some(entries) = self.entries.as_mut() else {
            return Vec::new();
        };
        let mut dropped = Vec::new();
        entries.retain(|entry| {
            let known = plugin_names.contains(&entry.plugin.as_str());
            if !known && !dropped.contains(&entry.plugin) {
                dropped.push(entry.plugin.clone());
            }
            known
        });
        dropped
    }

    pub fn coverage_of(
        &self,
        plugin_names: &[&str],
    ) -> Result<Vec<LanguageCoverage<'_>>, ConfigurationFileError> {
        let Some(entries) = &self.entries else {
            return Ok(plugin_names
                .iter()
                .map(|_| LanguageCoverage { entries: None })
                .collect());
        };
        if let Some(unknown) = entries
            .iter()
            .find(|entry| !plugin_names.contains(&entry.plugin.as_str()))
        {
            return Err(ConfigurationFileError::UnknownLanguagePlugin {
                file: self.config_file,
                key: unknown.plugin_key.clone(),
                name: unknown.plugin.clone(),
                known: plugin_names.iter().map(|name| (*name).to_owned()).collect(),
            });
        }
        Ok(plugin_names
            .iter()
            .map(|name| LanguageCoverage {
                entries: Some(
                    entries
                        .iter()
                        .filter(|entry| entry.plugin == *name)
                        .collect(),
                ),
            })
            .collect())
    }
}

impl LanguageCoverage<'_> {
    pub fn covers_all(&self) -> bool {
        self.entries.is_none()
    }

    pub fn covers(&self, path: &RepoPath) -> bool {
        let Some(entries) = &self.entries else {
            return true;
        };
        let path_and_folders_above: Vec<&str> = path
            .as_str()
            .match_indices('/')
            .map(|(end, _)| &path.as_str()[..end])
            .chain([path.as_str()])
            .collect();
        let matches_any = |globs: &GlobSet| {
            path_and_folders_above
                .iter()
                .any(|path| globs.is_match(path))
        };
        entries
            .iter()
            .any(|entry| matches_any(&entry.include) && !matches_any(&entry.exclude))
    }
}

#[derive(Debug, Default)]
pub struct SourceSetOverrides {
    by_precedence: Vec<(SourceSet, GlobSet)>,
}

impl SourceSetOverrides {
    pub fn source_set(&self, path: &RepoPath, settled_by_rules: SourceSet) -> SourceSet {
        self.by_precedence
            .iter()
            .find(|(_, globs)| globs.is_match(path.as_str()))
            .map_or(settled_by_rules, |(source_set, _)| *source_set)
    }
}

pub(super) fn entry_points(globs: &[String]) -> Result<EntryPoints, ConfigurationFileError> {
    if globs.is_empty() {
        return Ok(EntryPoints::default());
    }
    let key = KeyPath::default().child(KeySegment::Key("entry_points".to_owned()));
    Ok(EntryPoints {
        globs: Some(glob_set(&key, globs)?),
    })
}

fn budgets_from_entries(entries: super::schema::BudgetEntries) -> Budgets {
    Budgets {
        top: LanguageBudgets {
            set: entries.set,
            dependency_set: entries.dependency_set,
        },
        languages: entries
            .languages
            .into_iter()
            .map(|(language, entry)| {
                (
                    language,
                    LanguageBudgets {
                        set: entry.set,
                        dependency_set: entry.dependency_set,
                    },
                )
            })
            .collect(),
    }
}

pub(super) fn budgets(file: SourceSetBudgets) -> Budgets {
    budgets_from_entries(file.into_entries())
}

pub(super) fn new_file_budgets(file: NewFileBudgetsFile) -> Budgets {
    budgets_from_entries(file.into_entries())
}

pub(super) fn languages(
    config_file: ConfigFileKind,
    entries: Option<Vec<LanguageGlobs>>,
) -> Result<Languages, ConfigurationFileError> {
    let Some(entries) = entries else {
        return Ok(Languages {
            config_file,
            entries: None,
        });
    };
    let languages_key = KeyPath::default().child(KeySegment::Key("languages".to_owned()));
    let entries = entries
        .into_iter()
        .enumerate()
        .map(|(index, entry)| {
            let entry_key = languages_key.child(KeySegment::Index(index));
            let (plugin, include, exclude) = entry.into_parts();
            Ok(LanguageEntry {
                plugin_key: entry_key.child(KeySegment::Key("plugin".to_owned())),
                plugin,
                include: glob_set(
                    &entry_key.child(KeySegment::Key("include".to_owned())),
                    &include,
                )?,
                exclude: glob_set(
                    &entry_key.child(KeySegment::Key("exclude".to_owned())),
                    &exclude,
                )?,
            })
        })
        .collect::<Result<_, ConfigurationFileError>>()?;
    Ok(Languages {
        config_file,
        entries: Some(entries),
    })
}

pub(super) fn source_set_overrides(
    globs: SourceSetGlobs,
) -> Result<SourceSetOverrides, ConfigurationFileError> {
    let by_precedence = globs
        .into_by_precedence()
        .into_iter()
        .filter(|(_, _, globs)| !globs.is_empty())
        .map(|(source_set, key, globs)| {
            let key = KeyPath::default()
                .child(KeySegment::Key("source_sets".to_owned()))
                .child(KeySegment::Key(key.to_owned()));
            Ok((source_set, glob_set(&key, &globs)?))
        })
        .collect::<Result<_, ConfigurationFileError>>()?;
    Ok(SourceSetOverrides { by_precedence })
}
