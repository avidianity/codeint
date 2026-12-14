use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::config_error::{ConfigFileKind, ConfigurationFileError, KeyPath, KeySegment};

#[cfg(test)]
mod tests;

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
}

impl DependenciesFile {
    pub(crate) fn is_unset(&self) -> bool {
        self.ignore.is_empty() && self.ignore_binaries.is_empty()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DependenciesConfig {
    ignore: BTreeSet<String>,
    ignore_binaries: BTreeSet<String>,
}

impl DependenciesConfig {
    pub(crate) fn from_file(
        file: DependenciesFile,
    ) -> Result<DependenciesConfig, ConfigurationFileError> {
        let ignore = parse_ignore_list(file.ignore, "ignore")?;
        let ignore_binaries = parse_ignore_list(file.ignore_binaries, "ignore_binaries")?;
        Ok(DependenciesConfig {
            ignore,
            ignore_binaries,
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
}

fn parse_ignore_list(
    entries: Vec<String>,
    field: &str,
) -> Result<BTreeSet<String>, ConfigurationFileError> {
    let list_key = KeyPath::default()
        .child(KeySegment::Key("dependencies".to_owned()))
        .child(KeySegment::Key(field.to_owned()));
    let mut parsed = BTreeSet::new();
    for (index, entry) in entries.into_iter().enumerate() {
        let trimmed = entry.trim();
        if trimmed.is_empty() {
            return Err(ConfigurationFileError::EmptyDependencyIgnore {
                file: ConfigFileKind::Json,
                key: list_key.child(KeySegment::Index(index)),
            });
        }
        parsed.insert(trimmed.to_owned());
    }
    Ok(parsed)
}
