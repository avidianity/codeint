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
pub(crate) enum IgnoreRule {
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
            keep_export_tags: default_keep_tags(),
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
        let (root_key, keep_export_tags, ignore_raw, ignore_rules) =
            parse_tags_and_ignore("unused_exports", file.keep_export_tags, file.ignore, true)?;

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
        find_matching_keep_tag(&self.keep_export_tags, tags)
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

pub(crate) fn default_keep_tags() -> BTreeSet<String> {
    DEFAULT_KEEP_EXPORT_TAGS
        .iter()
        .map(|tag| (*tag).to_owned())
        .collect()
}

pub(crate) fn find_matching_keep_tag(
    keep_tags: &BTreeSet<String>,
    tags: &[String],
) -> Option<String> {
    tags.iter().find_map(|tag| {
        let normalized = normalize_tag(tag);
        keep_tags.contains(&normalized).then_some(normalized)
    })
}

pub(crate) fn compile_matcher_for_key(
    pattern: &str,
    key: &KeyPath,
) -> Result<GlobMatcher, ConfigurationFileError> {
    compile_glob(pattern)
        .map(|glob| glob.compile_matcher())
        .map_err(|source| ConfigurationFileError::InvalidGlob {
            file: ConfigFileKind::Json,
            key: key.clone(),
            source,
        })
}

pub(crate) fn parse_keep_tags(tags: Option<Vec<String>>) -> BTreeSet<String> {
    match tags {
        Some(tags) => tags
            .into_iter()
            .map(|tag| normalize_tag(&tag))
            .filter(|tag| !tag.is_empty())
            .collect(),
        None => default_keep_tags(),
    }
}

pub(crate) fn parse_ignore_entries<T>(
    entries: Vec<String>,
    key: &KeyPath,
    parse: fn(&str, &KeyPath) -> Result<T, ConfigurationFileError>,
) -> Result<(Vec<String>, Vec<T>), ConfigurationFileError> {
    let mut raw = Vec::with_capacity(entries.len());
    let mut rules = Vec::with_capacity(entries.len());
    for (index, entry) in entries.into_iter().enumerate() {
        let trimmed = entry.trim();
        if trimmed.is_empty() {
            continue;
        }
        let rule = parse(trimmed, &key.child(KeySegment::Index(index)))?;
        raw.push(trimmed.to_owned());
        rules.push(rule);
    }
    Ok((raw, rules))
}

pub(crate) fn normalize_tag(tag: &str) -> String {
    tag.trim().trim_start_matches('@').to_ascii_lowercase()
}

pub(crate) fn parse_path_or_name_rule(
    raw: &str,
    key: &KeyPath,
    dot_means_path: bool,
) -> Result<IgnoreRule, ConfigurationFileError> {
    if let Some((path_part, name_part)) = raw.rsplit_once(':')
        && !path_part.is_empty()
        && !name_part.is_empty()
    {
        return Ok(IgnoreRule::PathAndName {
            path: compile_matcher_for_key(path_part, key)?,
            name: compile_matcher_for_key(name_part, key)?,
        });
    }
    let matcher = compile_matcher_for_key(raw, key)?;
    if raw.contains('/') || (dot_means_path && raw.contains('.')) {
        Ok(IgnoreRule::PathOnly(matcher))
    } else {
        Ok(IgnoreRule::NameOnly(matcher))
    }
}

pub(crate) type ParsedTagsAndIgnore = (KeyPath, BTreeSet<String>, Vec<String>, Vec<IgnoreRule>);

pub(crate) fn parse_tags_and_ignore(
    section: &str,
    keep_tags: Option<Vec<String>>,
    ignore: Vec<String>,
    dot_means_path: bool,
) -> Result<ParsedTagsAndIgnore, ConfigurationFileError> {
    let root_key = KeyPath::default().child(KeySegment::Key(section.to_owned()));
    let tags = parse_keep_tags(keep_tags);
    let ignore_key = root_key.child(KeySegment::Key("ignore".to_owned()));
    let parse_rule = if dot_means_path {
        parse_export_ignore_rule
    } else {
        parse_member_ignore_rule
    };
    let (ignore_raw, ignore_rules) = parse_ignore_entries(ignore, &ignore_key, parse_rule)?;
    Ok((root_key, tags, ignore_raw, ignore_rules))
}

fn parse_export_ignore_rule(
    raw: &str,
    key: &KeyPath,
) -> Result<IgnoreRule, ConfigurationFileError> {
    parse_path_or_name_rule(raw, key, true)
}

fn parse_member_ignore_rule(
    raw: &str,
    key: &KeyPath,
) -> Result<IgnoreRule, ConfigurationFileError> {
    parse_path_or_name_rule(raw, key, false)
}
