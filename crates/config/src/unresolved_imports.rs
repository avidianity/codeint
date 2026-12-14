use globset::{GlobSet, GlobSetBuilder};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::config_error::{
    ConfigFileKind, ConfigurationFileError, KeyPath, KeySegment, compile_specifier_glob,
};

#[cfg(test)]
mod tests;

#[derive(Debug, Clone)]
pub struct UnresolvedImportsConfig {
    ignore: GlobSet,
    patterns: Vec<String>,
}

impl Default for UnresolvedImportsConfig {
    fn default() -> UnresolvedImportsConfig {
        UnresolvedImportsConfig {
            ignore: GlobSet::empty(),
            patterns: Vec::new(),
        }
    }
}

impl PartialEq for UnresolvedImportsConfig {
    fn eq(&self, other: &Self) -> bool {
        self.patterns == other.patterns
    }
}

impl Eq for UnresolvedImportsConfig {}

impl UnresolvedImportsConfig {
    pub(crate) fn from_file(
        file: UnresolvedImportsFile,
    ) -> Result<UnresolvedImportsConfig, ConfigurationFileError> {
        let ignore_key = KeyPath::nested("unresolved_imports", "ignore");
        let mut patterns = Vec::with_capacity(file.ignore.len());
        let mut builder = GlobSetBuilder::new();
        for (index, raw_entry) in file.ignore.into_iter().enumerate() {
            let trimmed = raw_entry.trim();
            let entry_key = ignore_key.child(KeySegment::Index(index));
            if trimmed.is_empty() {
                return Err(ConfigurationFileError::EmptyUnresolvedImportIgnore {
                    file: ConfigFileKind::Json,
                    key: entry_key,
                });
            }
            let glob = compile_specifier_glob(trimmed).map_err(|source| {
                ConfigurationFileError::InvalidGlob {
                    file: ConfigFileKind::Json,
                    key: entry_key,
                    source,
                }
            })?;
            builder.add(glob);
            patterns.push(trimmed.to_owned());
        }
        let ignore = builder
            .build()
            .map_err(|source| ConfigurationFileError::InvalidGlob {
                file: ConfigFileKind::Json,
                key: ignore_key,
                source,
            })?;
        Ok(UnresolvedImportsConfig { ignore, patterns })
    }

    pub fn ignored(&self) -> &[String] {
        &self.patterns
    }

    pub fn is_ignored(&self, specifier: &str) -> bool {
        self.ignore.is_match(specifier)
    }
}

#[derive(Clone, Debug, Default, Deserialize, JsonSchema, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct UnresolvedImportsFile {
    #[schemars(
        description = "Glob patterns of import specifiers excluded from Unresolved imports Findings."
    )]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    ignore: Vec<String>,
}
