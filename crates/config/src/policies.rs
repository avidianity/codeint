use std::collections::BTreeSet;

use codeint_model::{RepoPath, SourceSet};
use globset::{GlobBuilder, GlobMatcher, GlobSet};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::boundaries::BoundarySourceSet;
use crate::config_error::{ConfigFileKind, ConfigurationFileError, KeyPath, KeySegment, glob_set};

#[derive(Debug, Clone, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct PoliciesConfigFile {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(
        description = "Structural rules for C# production and test files. No rules run by default."
    )]
    pub(crate) structural: Vec<codeint_model::StructuralRule>,
    #[schemars(
        description = "Banned function or method calls (such as eval, console.log, or child_process.exec) checked across measured files."
    )]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) banned_calls: Vec<BannedCallRuleFile>,
    #[schemars(
        description = "Banned external package names or globs checked against both manifest declarations and source imports."
    )]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) banned_dependencies: Vec<BannedDependencyRuleFile>,
    #[schemars(
        description = "Banned export names or glob patterns (such as default, legacy*, or *_internal) checked across measured files."
    )]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) banned_exports: Vec<BannedExportRuleFile>,
}

impl PoliciesConfigFile {
    pub(crate) fn is_unset(&self) -> bool {
        self.structural.is_empty()
            && self.banned_calls.is_empty()
            && self.banned_dependencies.is_empty()
            && self.banned_exports.is_empty()
    }
}

macro_rules! define_policy_rule_file {
    (
        $name:ident,
        primary_field: $primary:ident,
        primary_doc: $primary_doc:expr,
        files_doc: $files_doc:expr,
        source_sets_doc: $source_sets_doc:expr,
        replacement_doc: $replacement_doc:expr
        $(, extra_fields: { $($extra:tt)* })?
    ) => {
        #[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
        #[serde(deny_unknown_fields)]
        pub(crate) struct $name {
            #[schemars(description = $primary_doc)]
            pub(crate) $primary: String,
            #[serde(default, skip_serializing_if = "Vec::is_empty")]
            #[schemars(description = $files_doc)]
            pub(crate) files: Vec<String>,
            #[serde(default, skip_serializing_if = "Vec::is_empty")]
            #[schemars(
                description = "Optional repository-relative file globs excluded from this rule."
            )]
            pub(crate) exclude: Vec<String>,
            #[serde(default, skip_serializing_if = "Vec::is_empty")]
            #[schemars(description = $source_sets_doc)]
            pub(crate) source_sets: Vec<BoundarySourceSet>,
            $($($extra)*)?
            #[schemars(description = "Human-readable explanation shown in Policy Findings.")]
            pub(crate) reason: String,
            #[serde(default, skip_serializing_if = "Option::is_none")]
            #[schemars(with = "String", description = $replacement_doc)]
            pub(crate) replacement: Option<String>,
        }

        impl $name {
            fn compile_scope(
                &self,
                rule_key: &KeyPath,
            ) -> Result<PolicyRuleScope, ConfigurationFileError> {
                PolicyRuleScope::compile(
                    rule_key,
                    &self.files,
                    &self.exclude,
                    &self.source_sets,
                    &self.reason,
                    self.replacement.clone(),
                )
            }
        }
    };
}

define_policy_rule_file!(
    BannedCallRuleFile,
    primary_field: callee,
    primary_doc: "Callee identifier or member path to forbid, such as eval, console.log, or child_process.exec.",
    files_doc: "Optional repository-relative file globs limiting where this rule applies; applies to all files when omitted.",
    source_sets_doc: "Source sets evaluated by this rule; defaults to [\"production\"] when omitted or empty.",
    replacement_doc: "Optional recommended replacement shown in Policy Findings."
);

define_policy_rule_file!(
    BannedDependencyRuleFile,
    primary_field: package,
    primary_doc: "External package name or glob pattern to forbid, such as moment or lodash*.",
    files_doc: "Optional repository-relative file globs limiting which manifests or source files this rule checks; checks all when omitted.",
    source_sets_doc: "Source sets evaluated for source-file imports by this rule; defaults to [\"production\"] when omitted or empty.",
    replacement_doc: "Optional recommended replacement package shown in Policy Findings.",
    extra_fields: {
        #[serde(default, skip_serializing_if = "is_false")]
        #[schemars(
            description = "When true, ignore type-only imports of this package while still checking runtime imports and manifest declarations; false by default."
        )]
        pub(crate) ignore_type_only: bool,
    }
);

define_policy_rule_file!(
    BannedExportRuleFile,
    primary_field: pattern,
    primary_doc: "Export name or glob pattern to forbid, such as default, legacy*, or *_internal.",
    files_doc: "Optional repository-relative file globs limiting where this rule applies; applies to all files when omitted.",
    source_sets_doc: "Source sets evaluated by this rule; defaults to [\"production\"] when omitted or empty.",
    replacement_doc: "Optional recommended replacement shown in Policy Findings."
);

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Debug, Clone)]
struct PathFilter {
    include: Option<GlobSet>,
    exclude: Option<GlobSet>,
}

impl PathFilter {
    fn compile(
        rule_key: &KeyPath,
        files: &[String],
        exclude: &[String],
    ) -> Result<PathFilter, ConfigurationFileError> {
        let include = if files.is_empty() {
            None
        } else {
            Some(glob_set(
                &rule_key.child(KeySegment::Key("files".to_owned())),
                files,
            )?)
        };
        let exclude = if exclude.is_empty() {
            None
        } else {
            Some(glob_set(
                &rule_key.child(KeySegment::Key("exclude".to_owned())),
                exclude,
            )?)
        };
        Ok(PathFilter { include, exclude })
    }

    fn matches(&self, path: &RepoPath) -> bool {
        let text = path.as_str();
        let included = self
            .include
            .as_ref()
            .is_none_or(|globs| globs.is_match(text));
        let excluded = self
            .exclude
            .as_ref()
            .is_some_and(|globs| globs.is_match(text));
        included && !excluded
    }
}

#[derive(Debug, Clone)]
struct PolicyRuleScope {
    path_filter: PathFilter,
    source_sets: BTreeSet<SourceSet>,
    reason: String,
    replacement: Option<String>,
}

impl PolicyRuleScope {
    fn compile(
        rule_key: &KeyPath,
        files: &[String],
        exclude: &[String],
        source_sets: &[BoundarySourceSet],
        reason: &str,
        replacement: Option<String>,
    ) -> Result<PolicyRuleScope, ConfigurationFileError> {
        Ok(PolicyRuleScope {
            path_filter: PathFilter::compile(rule_key, files, exclude)?,
            source_sets: compile_source_sets(source_sets),
            reason: require_non_empty(rule_key, "reason", reason)?,
            replacement: validate_optional_replacement(rule_key, replacement)?,
        })
    }
}

macro_rules! impl_policy_rule_scope {
    ($rule_type:ident) => {
        impl $rule_type {
            pub fn matches_path(&self, path: &RepoPath) -> bool {
                self.scope.path_filter.matches(path)
            }

            pub fn applies_to_source_set(&self, source_set: SourceSet) -> bool {
                self.scope.source_sets.contains(&source_set)
            }

            pub fn reason(&self) -> &str {
                &self.scope.reason
            }

            pub fn replacement(&self) -> Option<&str> {
                self.scope.replacement.as_deref()
            }
        }
    };
}

#[derive(Debug, Clone)]
pub struct BannedCallRule {
    callee: String,
    scope: PolicyRuleScope,
}

impl_policy_rule_scope!(BannedCallRule);

impl BannedCallRule {
    pub fn callee(&self) -> &str {
        &self.callee
    }
}

#[derive(Debug, Clone)]
pub struct BannedDependencyRule {
    package: String,
    matcher: GlobMatcher,
    ignore_type_only: bool,
    scope: PolicyRuleScope,
}

impl_policy_rule_scope!(BannedDependencyRule);

impl BannedDependencyRule {
    pub fn package_pattern(&self) -> &str {
        &self.package
    }

    pub fn matches_package(&self, name: &str) -> bool {
        self.matcher.is_match(name)
    }

    pub fn ignore_type_only(&self) -> bool {
        self.ignore_type_only
    }
}

#[derive(Debug, Clone)]
pub struct BannedExportRule {
    pattern: String,
    matcher: GlobMatcher,
    scope: PolicyRuleScope,
}

impl_policy_rule_scope!(BannedExportRule);

impl BannedExportRule {
    pub fn pattern(&self) -> &str {
        &self.pattern
    }

    pub fn matches_export(&self, name: &str) -> bool {
        self.matcher.is_match(name)
    }
}

#[derive(Debug, Clone, Default)]
pub struct PoliciesConfig {
    pub structural: Vec<codeint_model::StructuralRule>,
    banned_calls: Vec<BannedCallRule>,
    banned_dependencies: Vec<BannedDependencyRule>,
    banned_exports: Vec<BannedExportRule>,
}

impl PoliciesConfig {
    pub(crate) fn from_file(
        file: PoliciesConfigFile,
    ) -> Result<PoliciesConfig, ConfigurationFileError> {
        let base = KeyPath::default().child(KeySegment::Key("policies".to_owned()));
        let banned_calls =
            compile_rule_list(&base, "banned_calls", file.banned_calls, |rule_key, raw| {
                Ok(BannedCallRule {
                    callee: require_non_empty(rule_key, "callee", &raw.callee)?,
                    scope: raw.compile_scope(rule_key)?,
                })
            })?;
        let banned_dependencies = compile_rule_list(
            &base,
            "banned_dependencies",
            file.banned_dependencies,
            |rule_key, raw| {
                let (package, matcher) =
                    compile_pattern_and_matcher(rule_key, "package", &raw.package)?;
                Ok(BannedDependencyRule {
                    package,
                    matcher,
                    ignore_type_only: raw.ignore_type_only,
                    scope: raw.compile_scope(rule_key)?,
                })
            },
        )?;
        let banned_exports = compile_rule_list(
            &base,
            "banned_exports",
            file.banned_exports,
            |rule_key, raw| {
                let (pattern, matcher) =
                    compile_pattern_and_matcher(rule_key, "pattern", &raw.pattern)?;
                Ok(BannedExportRule {
                    pattern,
                    matcher,
                    scope: raw.compile_scope(rule_key)?,
                })
            },
        )?;
        Ok(PoliciesConfig {
            structural: file.structural,
            banned_calls,
            banned_dependencies,
            banned_exports,
        })
    }

    pub fn is_empty(&self) -> bool {
        self.structural.is_empty()
            && self.banned_calls.is_empty()
            && self.banned_dependencies.is_empty()
            && self.banned_exports.is_empty()
    }

    pub fn has_banned_exports(&self) -> bool {
        !self.banned_exports.is_empty()
    }

    pub fn banned_calls(&self) -> &[BannedCallRule] {
        &self.banned_calls
    }

    pub fn banned_dependencies(&self) -> &[BannedDependencyRule] {
        &self.banned_dependencies
    }

    pub fn banned_exports(&self) -> &[BannedExportRule] {
        &self.banned_exports
    }

    pub fn evaluates_source_set(&self, source_set: SourceSet) -> bool {
        if source_set == SourceSet::Production && !self.banned_dependencies.is_empty() {
            return true;
        }
        self.banned_calls
            .iter()
            .any(|rule| rule.applies_to_source_set(source_set))
            || self
                .banned_dependencies
                .iter()
                .any(|rule| rule.applies_to_source_set(source_set))
            || self
                .banned_exports
                .iter()
                .any(|rule| rule.applies_to_source_set(source_set))
    }

    pub fn needs_source_text(&self, path: &RepoPath, source_set: SourceSet) -> bool {
        self.banned_exports
            .iter()
            .any(|rule| rule.applies_to_source_set(source_set) && rule.matches_path(path))
    }
}

fn compile_source_sets(raw: &[BoundarySourceSet]) -> BTreeSet<SourceSet> {
    if raw.is_empty() {
        return BTreeSet::from([SourceSet::Production]);
    }
    raw.iter().copied().map(SourceSet::from).collect()
}

fn require_non_empty(
    key: &KeyPath,
    field: &str,
    value: &str,
) -> Result<String, ConfigurationFileError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(ConfigurationFileError::EmptyPolicyField {
            file: ConfigFileKind::Json,
            key: key.child(KeySegment::Key(field.to_owned())),
        });
    }
    Ok(trimmed.to_owned())
}

fn validate_optional_replacement(
    key: &KeyPath,
    replacement: Option<String>,
) -> Result<Option<String>, ConfigurationFileError> {
    replacement
        .map(|value| require_non_empty(key, "replacement", &value))
        .transpose()
}

fn compile_name_glob(key: &KeyPath, pattern: &str) -> Result<GlobMatcher, ConfigurationFileError> {
    GlobBuilder::new(pattern)
        .literal_separator(false)
        .build()
        .map(|glob| glob.compile_matcher())
        .map_err(|source| ConfigurationFileError::InvalidGlob {
            file: ConfigFileKind::Json,
            key: key.clone(),
            source,
        })
}

fn compile_rule_list<Raw, Compiled>(
    base: &KeyPath,
    section: &str,
    raw_rules: Vec<Raw>,
    mut build: impl FnMut(&KeyPath, Raw) -> Result<Compiled, ConfigurationFileError>,
) -> Result<Vec<Compiled>, ConfigurationFileError> {
    let list_key = base.child(KeySegment::Key(section.to_owned()));
    raw_rules
        .into_iter()
        .enumerate()
        .map(|(index, raw)| build(&list_key.child(KeySegment::Index(index)), raw))
        .collect()
}

fn compile_pattern_and_matcher(
    rule_key: &KeyPath,
    field: &str,
    raw_pattern: &str,
) -> Result<(String, GlobMatcher), ConfigurationFileError> {
    let pattern = require_non_empty(rule_key, field, raw_pattern)?;
    let matcher = compile_name_glob(&rule_key.child(KeySegment::Key(field.to_owned())), &pattern)?;
    Ok((pattern, matcher))
}
