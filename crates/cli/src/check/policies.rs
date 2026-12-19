use std::collections::{BTreeMap, HashSet};

use codeint_config::PoliciesConfig;
use codeint_git::Snapshot;
use codeint_metrics::{BannedCallSpec, Policies, PolicyRuleMatch, PolicyRules};
use codeint_model::{RepoPath, SourceSet};
use codeint_report::MeasuredLanguage;

use super::package_filter::SelectedPackage;
use super::{CheckError, MeasuredSnapshot};

type FileFindings = BTreeMap<RepoPath, Vec<codeint_model::StructuralViolation>>;
pub(super) type StructuralFindings = BTreeMap<String, FileFindings>;

struct ConfigPolicyRules<'a>(&'a PoliciesConfig, Option<&'a FileFindings>);

fn policy_rule_match(target: &str, reason: &str, replacement: Option<&str>) -> PolicyRuleMatch {
    PolicyRuleMatch {
        target: target.to_owned(),
        reason: reason.to_owned(),
        replacement: replacement.map(str::to_owned),
    }
}

impl PolicyRules for ConfigPolicyRules<'_> {
    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn evaluates_source_set(&self, source_set: SourceSet) -> bool {
        self.0.evaluates_source_set(source_set)
            || (self.1.is_some() && matches!(source_set, SourceSet::Production | SourceSet::Test))
    }

    fn structural_violations(&self, path: &RepoPath) -> &[codeint_model::StructuralViolation] {
        self.1
            .and_then(|files| files.get(path))
            .map_or(&[], Vec::as_slice)
    }

    fn banned_calls_for(&self, path: &RepoPath, source_set: SourceSet) -> Vec<BannedCallSpec> {
        self.0
            .banned_calls()
            .iter()
            .filter(|rule| rule.applies_to_source_set(source_set) && rule.matches_path(path))
            .map(|rule| BannedCallSpec {
                callee: rule.callee().to_owned(),
                reason: rule.reason().to_owned(),
                replacement: rule.replacement().map(str::to_owned),
            })
            .collect()
    }

    fn match_banned_dependency_manifest(
        &self,
        manifest_path: &RepoPath,
        package: &str,
    ) -> Vec<PolicyRuleMatch> {
        self.0
            .banned_dependencies()
            .iter()
            .filter(|rule| rule.matches_path(manifest_path) && rule.matches_package(package))
            .map(|rule| policy_rule_match(package, rule.reason(), rule.replacement()))
            .collect()
    }

    fn match_banned_dependency_import(
        &self,
        importer: &RepoPath,
        source_set: SourceSet,
        package: &str,
        is_type_only: bool,
    ) -> Vec<PolicyRuleMatch> {
        self.0
            .banned_dependencies()
            .iter()
            .filter(|rule| {
                rule.applies_to_source_set(source_set)
                    && rule.matches_path(importer)
                    && rule.matches_package(package)
                    && !(is_type_only && rule.ignore_type_only())
            })
            .map(|rule| policy_rule_match(package, rule.reason(), rule.replacement()))
            .collect()
    }

    fn match_banned_export(
        &self,
        path: &RepoPath,
        source_set: SourceSet,
        export_name: &str,
    ) -> Vec<PolicyRuleMatch> {
        self.0
            .banned_exports()
            .iter()
            .filter(|rule| {
                rule.applies_to_source_set(source_set)
                    && rule.matches_path(path)
                    && rule.matches_export(export_name)
            })
            .map(|rule| policy_rule_match(export_name, rule.reason(), rule.replacement()))
            .collect()
    }
}

pub(super) fn read_policy_source_texts(
    tree: &Snapshot,
    languages: &[MeasuredLanguage],
    policies: &PoliciesConfig,
) -> Result<BTreeMap<RepoPath, String>, CheckError> {
    if !policies.has_banned_exports() {
        return Ok(BTreeMap::new());
    }
    let mut texts = BTreeMap::new();
    for language in languages {
        for file in &language.model.files {
            if !policies.needs_source_text(&file.path, file.model.source_set)
                || texts.contains_key(&file.path)
            {
                continue;
            }
            if let Ok(bytes) = tree.read(&file.path)
                && let Ok(text) = String::from_utf8(bytes)
            {
                texts.insert(file.path.clone(), text);
            }
        }
    }
    Ok(texts)
}

pub(crate) type PoliciesBySourceSet = BTreeMap<SourceSet, Policies>;
pub(crate) type ComputedPolicies = (
    Option<PoliciesBySourceSet>,
    BTreeMap<String, PoliciesBySourceSet>,
);

pub(crate) fn compute_policies(
    snapshot: &MeasuredSnapshot,
    policies: &PoliciesConfig,
    selected: Option<&SelectedPackage>,
) -> ComputedPolicies {
    compute_policies_matching(snapshot, policies, selected, None)
}

pub(crate) fn compute_policies_for_subset(
    snapshot: &MeasuredSnapshot,
    policies: &PoliciesConfig,
    selected: Option<&SelectedPackage>,
    subset: &HashSet<RepoPath>,
) -> ComputedPolicies {
    compute_policies_matching(snapshot, policies, selected, Some(subset))
}

fn compute_policies_matching(
    snapshot: &MeasuredSnapshot,
    policies: &PoliciesConfig,
    selected: Option<&SelectedPackage>,
    subset: Option<&HashSet<RepoPath>>,
) -> ComputedPolicies {
    if policies.is_empty() {
        return (None, BTreeMap::new());
    }
    let mut by_language = BTreeMap::new();
    for language in &snapshot.languages {
        let rules = ConfigPolicyRules(policies, snapshot.structural.get(&language.plugin));
        let measured = Policies::measure_filtered(
            &language.model,
            &snapshot.policy_source_texts,
            &rules,
            |path| {
                subset.is_none_or(|paths| paths.contains(path))
                    && selected.is_none_or(|pkg| pkg.matches(language.model.package_of_file(path)))
            },
        );
        if !measured.is_empty() {
            by_language.insert(language.plugin.clone(), measured);
        }
    }
    if by_language.is_empty() {
        return (None, by_language);
    }
    let total = Policies::merge_by_source_set(by_language.values().cloned());
    (Some(total), by_language)
}
