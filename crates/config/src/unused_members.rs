use std::collections::BTreeSet;

use globset::GlobMatcher;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::config_error::{ConfigurationFileError, KeyPath, KeySegment};
use crate::unused_exports::{
    IgnoreRule, compile_matcher_for_key, default_keep_tags, find_matching_keep_tag,
    parse_ignore_entries, parse_tags_and_ignore,
};

fn default_true() -> bool {
    true
}

fn is_true(value: &bool) -> bool {
    *value
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ScopedUsedClassMembers {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        description = "Optional base class name or glob pattern matched against a class's extends clause."
    )]
    pub extends: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        description = "Optional interface name or glob pattern matched against a class's implements clause."
    )]
    pub implements: Option<String>,
    #[schemars(description = "Member names or glob patterns treated as used on matching classes.")]
    pub members: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum UsedClassMemberEntry {
    Name(String),
    Scoped(ScopedUsedClassMembers),
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct UnusedMembersFile {
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    #[schemars(
        description = "When true (default), decorated class members are treated as used because frameworks invoke them reflectively."
    )]
    ignore_decorators: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        description = "JSDoc tags that keep an enum, class, or member from being reported as unused. Defaults to [\"@public\", \"@internal\", \"@alpha\", \"@beta\"]."
    )]
    keep_tags: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(
        description = "Patterns for enum or class members to ignore: path:Owner.member, path:member, Owner.member, path glob, or member name."
    )]
    ignore: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(
        description = "Extra class member names or globs treated as used, optionally scoped by extends or implements."
    )]
    used_class_members: Vec<UsedClassMemberEntry>,
}

impl Default for UnusedMembersFile {
    fn default() -> UnusedMembersFile {
        UnusedMembersFile {
            ignore_decorators: true,
            keep_tags: None,
            ignore: Vec::new(),
            used_class_members: Vec::new(),
        }
    }
}

impl UnusedMembersFile {
    pub(crate) fn is_unset(&self) -> bool {
        self.ignore_decorators
            && self.keep_tags.is_none()
            && self.ignore.is_empty()
            && self.used_class_members.is_empty()
    }
}

#[derive(Debug, Clone)]
struct CompiledUsedClassMembers {
    extends: Option<GlobMatcher>,
    implements: Option<GlobMatcher>,
    members: Vec<GlobMatcher>,
}

impl CompiledUsedClassMembers {
    fn matches(&self, extends: Option<&str>, implements: &[String], member: &str) -> bool {
        if let Some(extends_matcher) = &self.extends {
            let matched = extends.is_some_and(|name| matches_type_name(extends_matcher, name));
            if !matched {
                return false;
            }
        }
        if let Some(implements_matcher) = &self.implements {
            let matched = implements
                .iter()
                .any(|name| matches_type_name(implements_matcher, name));
            if !matched {
                return false;
            }
        }
        self.members.iter().any(|matcher| matcher.is_match(member))
    }
}

fn matches_type_name(matcher: &GlobMatcher, full_name: &str) -> bool {
    if matcher.is_match(full_name) {
        return true;
    }
    full_name
        .rsplit_once('.')
        .is_some_and(|(_, tail)| matcher.is_match(tail))
}

#[derive(Debug, Clone)]
pub struct UnusedMembersConfig {
    ignore_decorators: bool,
    keep_tags: BTreeSet<String>,
    ignore_raw: Vec<String>,
    ignore_rules: Vec<IgnoreRule>,
    used_class_members_raw: Vec<UsedClassMemberEntry>,
    used_class_member_rules: Vec<CompiledUsedClassMembers>,
}

impl UnusedMembersConfig {
    pub(crate) fn from_file(
        file: UnusedMembersFile,
    ) -> Result<UnusedMembersConfig, ConfigurationFileError> {
        let (root_key, keep_tags, ignore_raw, ignore_rules) =
            parse_tags_and_ignore("unused_members", file.keep_tags, file.ignore, false)?;

        let used_key = root_key.child(KeySegment::Key("used_class_members".to_owned()));
        let mut used_class_members_raw = Vec::with_capacity(file.used_class_members.len());
        let mut used_class_member_rules = Vec::with_capacity(file.used_class_members.len());
        for (index, entry) in file.used_class_members.into_iter().enumerate() {
            let entry_key = used_key.child(KeySegment::Index(index));
            if let Some((normalized, compiled)) = compile_used_entry(entry, &entry_key)? {
                used_class_members_raw.push(normalized);
                used_class_member_rules.push(compiled);
            }
        }

        Ok(UnusedMembersConfig {
            ignore_decorators: file.ignore_decorators,
            keep_tags,
            ignore_raw,
            ignore_rules,
            used_class_members_raw,
            used_class_member_rules,
        })
    }

    pub fn ignore_decorators(&self) -> bool {
        self.ignore_decorators
    }

    pub fn keep_tags(&self) -> &BTreeSet<String> {
        &self.keep_tags
    }

    pub fn has_keep_tag(&self, tags: &[String]) -> Option<String> {
        find_matching_keep_tag(&self.keep_tags, tags)
    }

    pub fn is_ignored(&self, path: &str, owner: &str, member: &str) -> bool {
        let qualified = format!("{owner}.{member}");
        self.ignore_rules.iter().any(|rule| match rule {
            IgnoreRule::PathAndName {
                path: path_matcher,
                name: member_matcher,
            } => {
                path_matcher.is_match(path)
                    && (member_matcher.is_match(member) || member_matcher.is_match(&qualified))
            }
            IgnoreRule::PathOnly(path_matcher) => path_matcher.is_match(path),
            IgnoreRule::NameOnly(member_matcher) => {
                member_matcher.is_match(member) || member_matcher.is_match(&qualified)
            }
        })
    }

    pub fn is_used_class_member(
        &self,
        extends: Option<&str>,
        implements: &[String],
        member: &str,
    ) -> bool {
        self.used_class_member_rules
            .iter()
            .any(|rule| rule.matches(extends, implements, member))
    }

    pub fn ignore_patterns(&self) -> &[String] {
        &self.ignore_raw
    }

    pub fn used_class_members(&self) -> &[UsedClassMemberEntry] {
        &self.used_class_members_raw
    }
}

impl Default for UnusedMembersConfig {
    fn default() -> UnusedMembersConfig {
        UnusedMembersConfig {
            ignore_decorators: true,
            keep_tags: default_keep_tags(),
            ignore_raw: Vec::new(),
            ignore_rules: Vec::new(),
            used_class_members_raw: Vec::new(),
            used_class_member_rules: Vec::new(),
        }
    }
}

impl PartialEq for UnusedMembersConfig {
    fn eq(&self, other: &Self) -> bool {
        (
            self.ignore_decorators,
            &self.keep_tags,
            &self.ignore_raw,
            &self.used_class_members_raw,
        ) == (
            other.ignore_decorators,
            &other.keep_tags,
            &other.ignore_raw,
            &other.used_class_members_raw,
        )
    }
}

impl Eq for UnusedMembersConfig {}

fn compile_optional_scope(
    raw: Option<&str>,
    parent_key: &KeyPath,
    field: &str,
) -> Result<Option<(String, GlobMatcher)>, ConfigurationFileError> {
    let Some(trimmed) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let field_key = parent_key.child(KeySegment::Key(field.to_owned()));
    let matcher = compile_matcher_for_key(trimmed, &field_key)?;
    Ok(Some((trimmed.to_owned(), matcher)))
}

fn compile_scoped_used_entry(
    scoped: ScopedUsedClassMembers,
    key: &KeyPath,
) -> Result<Option<(UsedClassMemberEntry, CompiledUsedClassMembers)>, ConfigurationFileError> {
    let extends = compile_optional_scope(scoped.extends.as_deref(), key, "extends")?;
    let implements = compile_optional_scope(scoped.implements.as_deref(), key, "implements")?;
    let members_key = key.child(KeySegment::Key("members".to_owned()));
    let (normalized_members, compiled_members) =
        parse_ignore_entries(scoped.members, &members_key, compile_matcher_for_key)?;
    if compiled_members.is_empty() {
        return Ok(None);
    }
    Ok(Some((
        UsedClassMemberEntry::Scoped(ScopedUsedClassMembers {
            extends: extends.as_ref().map(|(raw, _)| raw.clone()),
            implements: implements.as_ref().map(|(raw, _)| raw.clone()),
            members: normalized_members,
        }),
        CompiledUsedClassMembers {
            extends: extends.map(|(_, matcher)| matcher),
            implements: implements.map(|(_, matcher)| matcher),
            members: compiled_members,
        },
    )))
}

fn compile_used_entry(
    entry: UsedClassMemberEntry,
    key: &KeyPath,
) -> Result<Option<(UsedClassMemberEntry, CompiledUsedClassMembers)>, ConfigurationFileError> {
    match entry {
        UsedClassMemberEntry::Name(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return Ok(None);
            }
            let matcher = compile_matcher_for_key(trimmed, key)?;
            Ok(Some((
                UsedClassMemberEntry::Name(trimmed.to_owned()),
                CompiledUsedClassMembers {
                    extends: None,
                    implements: None,
                    members: vec![matcher],
                },
            )))
        }
        UsedClassMemberEntry::Scoped(scoped) => compile_scoped_used_entry(scoped, key),
    }
}
