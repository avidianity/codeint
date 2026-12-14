use std::collections::BTreeSet;

use globset::{GlobMatcher, GlobSet, GlobSetBuilder};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::config_error::{
    ConfigFileKind, ConfigurationFileError, KeyPath, KeySegment, compile_glob,
};

pub const DEFAULT_KEEP_EXPORT_TAGS: [&str; 4] = ["public", "internal", "alpha", "beta"];

#[derive(Debug, Clone, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct UnusedExportsFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        description = "JSDoc tags that keep an export from being reported as unused. Defaults to [\"@public\", \"@internal\", \"@alpha\", \"@beta\"]."
    )]
    keep_export_tags: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(
        description = "Patterns for exports to ignore: path:exportName, path glob, or export name."
    )]
    ignore: Vec<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    #[schemars(
        description = "When true, exports referenced inside their own declaring file are not reported as unused."
    )]
    ignore_exports_used_in_file: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(
        description = "Workspace package roots or globs whose exports are treated as public API and kept."
    )]
    public_packages: Vec<String>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

impl UnusedExportsFile {
    pub(crate) fn is_unset(&self) -> bool {
        self.keep_export_tags.is_none()
            && self.ignore.is_empty()
            && !self.ignore_exports_used_in_file
            && self.public_packages.is_empty()
    }
}

#[derive(Debug, Clone)]
enum IgnoreRule {
    PathAndName {
        path: GlobMatcher,
        name: GlobMatcher,
    },
    PathOnly(GlobMatcher),
    NameOnly(GlobMatcher),
}

#[derive(Debug, Clone)]
pub struct UnusedExportsConfig {
    keep_export_tags: BTreeSet<String>,
    ignore_raw: Vec<String>,
    ignore_rules: Vec<IgnoreRule>,
    ignore_exports_used_in_file: bool,
    public_packages_raw: Vec<String>,
    public_packages: GlobSet,
}

impl Default for UnusedExportsConfig {
    fn default() -> UnusedExportsConfig {
        UnusedExportsConfig {
            keep_export_tags: DEFAULT_KEEP_EXPORT_TAGS
                .iter()
                .map(|tag| (*tag).to_owned())
                .collect(),
            ignore_raw: Vec::new(),
            ignore_rules: Vec::new(),
            ignore_exports_used_in_file: false,
            public_packages_raw: Vec::new(),
            public_packages: GlobSet::empty(),
        }
    }
}

impl PartialEq for UnusedExportsConfig {
    fn eq(&self, other: &Self) -> bool {
        self.keep_export_tags == other.keep_export_tags
            && self.ignore_raw == other.ignore_raw
            && self.ignore_exports_used_in_file == other.ignore_exports_used_in_file
            && self.public_packages_raw == other.public_packages_raw
    }
}

impl Eq for UnusedExportsConfig {}

impl UnusedExportsConfig {
    pub(crate) fn from_file(
        file: UnusedExportsFile,
    ) -> Result<UnusedExportsConfig, ConfigurationFileError> {
        let root_key = KeyPath::default().child(KeySegment::Key("unused_exports".to_owned()));
        let keep_export_tags = match file.keep_export_tags {
            Some(tags) => tags
                .into_iter()
                .map(|tag| normalize_tag(&tag))
                .filter(|tag| !tag.is_empty())
                .collect(),
            None => DEFAULT_KEEP_EXPORT_TAGS
                .iter()
                .map(|tag| (*tag).to_owned())
                .collect(),
        };

        let ignore_key = root_key.child(KeySegment::Key("ignore".to_owned()));
        let mut ignore_raw = Vec::with_capacity(file.ignore.len());
        let mut ignore_rules = Vec::with_capacity(file.ignore.len());
        for (index, entry) in file.ignore.into_iter().enumerate() {
            let trimmed = entry.trim();
            if trimmed.is_empty() {
                continue;
            }
            let rule = parse_ignore_rule(trimmed, &ignore_key.child(KeySegment::Index(index)))?;
            ignore_raw.push(trimmed.to_owned());
            ignore_rules.push(rule);
        }

        let public_key = root_key.child(KeySegment::Key("public_packages".to_owned()));
        let mut public_packages_raw = Vec::with_capacity(file.public_packages.len());
        let mut builder = GlobSetBuilder::new();
        for (index, entry) in file.public_packages.into_iter().enumerate() {
            let trimmed = entry.trim().trim_end_matches('/');
            if trimmed.is_empty() {
                continue;
            }
            let normalized = if trimmed == "." { "" } else { trimmed };
            let compiled =
                compile_glob(normalized).map_err(|source| ConfigurationFileError::InvalidGlob {
                    file: ConfigFileKind::Json,
                    key: public_key.child(KeySegment::Index(index)),
                    source,
                })?;
            builder.add(compiled);
            public_packages_raw.push(trimmed.to_owned());
        }
        let public_packages = builder.build().unwrap_or_else(|_| GlobSet::empty());

        Ok(UnusedExportsConfig {
            keep_export_tags,
            ignore_raw,
            ignore_rules,
            ignore_exports_used_in_file: file.ignore_exports_used_in_file,
            public_packages_raw,
            public_packages,
        })
    }

    pub fn keep_export_tags(&self) -> &BTreeSet<String> {
        &self.keep_export_tags
    }

    pub fn has_keep_tag(&self, tags: &[String]) -> Option<String> {
        tags.iter().find_map(|tag| {
            let normalized = normalize_tag(tag);
            self.keep_export_tags
                .contains(&normalized)
                .then_some(normalized)
        })
    }

    pub fn ignore_exports_used_in_file(&self) -> bool {
        self.ignore_exports_used_in_file
    }

    pub fn is_ignored(&self, path: &str, export_name: &str) -> bool {
        self.ignore_rules.iter().any(|rule| match rule {
            IgnoreRule::PathAndName {
                path: path_matcher,
                name: name_matcher,
            } => path_matcher.is_match(path) && name_matcher.is_match(export_name),
            IgnoreRule::PathOnly(path_matcher) => path_matcher.is_match(path),
            IgnoreRule::NameOnly(name_matcher) => name_matcher.is_match(export_name),
        })
    }

    pub fn is_public_package(&self, package_root: &str) -> bool {
        self.public_packages.is_match(package_root)
    }

    pub fn ignore_patterns(&self) -> &[String] {
        &self.ignore_raw
    }

    pub fn public_packages(&self) -> &[String] {
        &self.public_packages_raw
    }
}

fn normalize_tag(tag: &str) -> String {
    tag.trim().trim_start_matches('@').to_ascii_lowercase()
}

fn parse_ignore_rule(raw: &str, key: &KeyPath) -> Result<IgnoreRule, ConfigurationFileError> {
    if let Some((path_part, name_part)) = raw.rsplit_once(':')
        && !path_part.is_empty()
        && !name_part.is_empty()
    {
        let path =
            compile_glob(path_part).map_err(|source| ConfigurationFileError::InvalidGlob {
                file: ConfigFileKind::Json,
                key: key.clone(),
                source,
            })?;
        let name =
            compile_glob(name_part).map_err(|source| ConfigurationFileError::InvalidGlob {
                file: ConfigFileKind::Json,
                key: key.clone(),
                source,
            })?;
        return Ok(IgnoreRule::PathAndName {
            path: path.compile_matcher(),
            name: name.compile_matcher(),
        });
    }
    let compiled = compile_glob(raw).map_err(|source| ConfigurationFileError::InvalidGlob {
        file: ConfigFileKind::Json,
        key: key.clone(),
        source,
    })?;
    if raw.contains('/') || raw.contains('.') {
        Ok(IgnoreRule::PathOnly(compiled.compile_matcher()))
    } else {
        Ok(IgnoreRule::NameOnly(compiled.compile_matcher()))
    }
}
