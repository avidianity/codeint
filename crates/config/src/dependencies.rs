use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::config_error::{ConfigFileKind, ConfigurationFileError, KeyPath, KeySegment};

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct LanguageDependenciesFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "bool",
        description = "When false, Dependency hygiene is turned off for this Language plugin; true by default."
    )]
    enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(
        description = "Canonical external package names excluded from Dependency hygiene Findings for this Language plugin, in addition to top-level dependencies.ignore."
    )]
    ignore: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct DependenciesFile {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(
        description = "Canonical external package names excluded from unused, unlisted, and dev-in-production dependency Findings."
    )]
    ignore: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(
        description = "Script binary names excluded from unlisted binary Findings in addition to shell builtins and common OS tools."
    )]
    ignore_binaries: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[schemars(
        description = "Per-Language-plugin Dependency hygiene settings keyed by Language plugin name, allowing Dependency hygiene to be disabled or given extra ignored packages for one Language plugin."
    )]
    languages: BTreeMap<String, LanguageDependenciesFile>,
}

impl DependenciesFile {
    pub(crate) fn is_unset(&self) -> bool {
        self.ignore.is_empty()
            && self.ignore_binaries.is_empty()
            && self
                .languages
                .values()
                .all(|entry| entry.enabled.is_none() && entry.ignore.is_empty())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageDependenciesConfig {
    enabled: bool,
    ignore: BTreeSet<String>,
}

impl LanguageDependenciesConfig {
    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn ignored(&self) -> &BTreeSet<String> {
        &self.ignore
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DependenciesConfig {
    ignore: BTreeSet<String>,
    ignore_binaries: BTreeSet<String>,
    languages: BTreeMap<String, LanguageDependenciesConfig>,
}

impl DependenciesConfig {
    pub(crate) fn from_file(
        file: DependenciesFile,
    ) -> Result<DependenciesConfig, ConfigurationFileError> {
        let deps_key = KeyPath::default().child(KeySegment::Key("dependencies".to_owned()));
        let ignore = parse_ignore_list(
            file.ignore,
            &deps_key.child(KeySegment::Key("ignore".to_owned())),
        )?;
        let ignore_binaries = parse_ignore_list(
            file.ignore_binaries,
            &deps_key.child(KeySegment::Key("ignore_binaries".to_owned())),
        )?;
        let languages_key = deps_key.child(KeySegment::Key("languages".to_owned()));
        let mut languages = BTreeMap::new();
        for (language, entry) in file.languages {
            let lang_key = languages_key.child(KeySegment::Key(language.clone()));
            if language.trim().is_empty() {
                return Err(ConfigurationFileError::EmptyPluginField {
                    file: ConfigFileKind::Json,
                    key: lang_key,
                });
            }
            let lang_ignore = parse_ignore_list(
                entry.ignore,
                &lang_key.child(KeySegment::Key("ignore".to_owned())),
            )?;
            languages.insert(
                language,
                LanguageDependenciesConfig {
                    enabled: entry.enabled.unwrap_or(true),
                    ignore: lang_ignore,
                },
            );
        }
        Ok(DependenciesConfig {
            ignore,
            ignore_binaries,
            languages,
        })
    }

    pub fn ignored(&self) -> &BTreeSet<String> {
        &self.ignore
    }

    pub fn is_ignored(&self, dependency: &str) -> bool {
        self.ignore.contains(dependency)
    }

    pub fn ignored_binaries(&self) -> &BTreeSet<String> {
        &self.ignore_binaries
    }

    pub fn is_binary_ignored(&self, binary: &str) -> bool {
        self.ignore_binaries.contains(binary)
    }

    pub fn is_enabled_for_language(&self, language: &str) -> bool {
        self.languages
            .get(language)
            .is_none_or(LanguageDependenciesConfig::enabled)
    }

    pub fn is_ignored_for_language(&self, language: &str, dependency: &str) -> bool {
        self.ignore.contains(dependency)
            || self
                .languages
                .get(language)
                .is_some_and(|cfg| cfg.ignore.contains(dependency))
    }

    pub fn ignored_for_language(&self, language: &str) -> BTreeSet<String> {
        let mut combined = self.ignore.clone();
        if let Some(cfg) = self.languages.get(language) {
            combined.extend(cfg.ignore.iter().cloned());
        }
        combined
    }

    pub fn languages(&self) -> &BTreeMap<String, LanguageDependenciesConfig> {
        &self.languages
    }
}

fn parse_ignore_list(
    entries: Vec<String>,
    key: &KeyPath,
) -> Result<BTreeSet<String>, ConfigurationFileError> {
    let mut ignore = BTreeSet::new();
    for (index, entry) in entries.into_iter().enumerate() {
        let trimmed = entry.trim();
        if trimmed.is_empty() {
            return Err(ConfigurationFileError::EmptyDependencyIgnore {
                file: ConfigFileKind::Json,
                key: key.child(KeySegment::Index(index)),
            });
        }
        ignore.insert(trimmed.to_owned());
    }
    Ok(ignore)
}
