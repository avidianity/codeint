use std::collections::{BTreeMap, BTreeSet, HashMap};

use codeint_model::{
    CodeModel, ImportResolution, Metric, RepoPath, SourceFile, SourceSet, Token, token_text_hash,
};

use crate::finding_id::{FindingContext, FindingId, FindingIds};

mod calls;
mod exports;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PolicyKind {
    BannedCall,
    BannedDependency,
    BannedExport,
    Structural(codeint_model::StructuralRule),
}

impl PolicyKind {
    pub fn key(self) -> &'static str {
        match self {
            Self::Structural(rule) => rule.key(),
            PolicyKind::BannedCall => "banned-call",
            PolicyKind::BannedDependency => "banned-dependency",
            PolicyKind::BannedExport => "banned-export",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PolicyRuleMatch {
    pub target: String,
    pub reason: String,
    pub replacement: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BannedCallSpec {
    pub callee: String,
    pub reason: String,
    pub replacement: Option<String>,
}

pub trait PolicyRules {
    fn structural_violations(&self, _path: &RepoPath) -> &[codeint_model::StructuralViolation] {
        &[]
    }

    fn is_empty(&self) -> bool;

    fn evaluates_source_set(&self, source_set: SourceSet) -> bool;

    fn banned_calls_for(&self, path: &RepoPath, source_set: SourceSet) -> Vec<BannedCallSpec>;

    fn match_banned_dependency_manifest(
        &self,
        manifest_path: &RepoPath,
        package: &str,
    ) -> Vec<PolicyRuleMatch>;

    fn match_banned_dependency_import(
        &self,
        importer: &RepoPath,
        source_set: SourceSet,
        package: &str,
        is_type_only: bool,
    ) -> Vec<PolicyRuleMatch>;

    fn match_banned_export(
        &self,
        path: &RepoPath,
        source_set: SourceSet,
        export_name: &str,
    ) -> Vec<PolicyRuleMatch>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PolicyFinding {
    pub id: FindingId,
    pub context: FindingContext,
    pub path: RepoPath,
    pub line: Option<u32>,
    pub kind: PolicyKind,
    pub target: String,
    pub reason: String,
    pub replacement: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Policies {
    evaluated_files: usize,
    findings: Vec<PolicyFinding>,
}

struct PendingPolicyFinding {
    path: RepoPath,
    line: Option<u32>,
    kind: PolicyKind,
    target: String,
    reason: String,
    replacement: Option<String>,
}

impl Policies {
    pub fn measure(
        model: &CodeModel,
        source_texts: &BTreeMap<RepoPath, String>,
        rules: &dyn PolicyRules,
    ) -> BTreeMap<SourceSet, Policies> {
        Policies::measure_filtered(model, source_texts, rules, |_| true)
    }

    pub fn measure_filtered(
        model: &CodeModel,
        source_texts: &BTreeMap<RepoPath, String>,
        rules: &dyn PolicyRules,
        include_path: impl Fn(&RepoPath) -> bool,
    ) -> BTreeMap<SourceSet, Policies> {
        if rules.is_empty() {
            return BTreeMap::new();
        }
        let mut by_source_set: BTreeMap<
            SourceSet,
            (BTreeSet<RepoPath>, Vec<PendingPolicyFinding>),
        > = BTreeMap::new();
        for source_set in SourceSet::ALL {
            if rules.evaluates_source_set(source_set) {
                by_source_set.insert(source_set, (BTreeSet::new(), Vec::new()));
            }
        }
        let mut tokens_by_path: HashMap<&RepoPath, &[Token]> = HashMap::new();
        let mut source_set_by_path: HashMap<&RepoPath, SourceSet> = HashMap::new();
        for file in &model.files {
            if !include_path(&file.path) {
                continue;
            }
            tokens_by_path.insert(&file.path, &file.model.tokens);
            source_set_by_path.insert(&file.path, file.model.source_set);
            let Some((evaluated, pending)) = by_source_set.get_mut(&file.model.source_set) else {
                continue;
            };
            evaluated.insert(file.path.clone());
            pending.extend(rules.structural_violations(&file.path).iter().map(|hit| {
                PendingPolicyFinding {
                    path: file.path.clone(),
                    line: Some(hit.line),
                    kind: PolicyKind::Structural(hit.rule),
                    target: hit.target.clone(),
                    reason: hit.reason.clone(),
                    replacement: hit.replacement.clone(),
                }
            }));
            collect_file_call_findings(file, rules, pending);
            collect_file_export_findings(file, source_texts, rules, pending);
        }
        collect_manifest_dependency_findings(model, rules, &include_path, &mut by_source_set);
        collect_import_dependency_findings(
            model,
            rules,
            &source_set_by_path,
            &include_path,
            &mut by_source_set,
        );
        by_source_set
            .into_iter()
            .map(|(source_set, (evaluated, pending))| {
                let findings = assign_policy_finding_ids(pending, &tokens_by_path);
                (
                    source_set,
                    Policies {
                        evaluated_files: evaluated.len(),
                        findings,
                    },
                )
            })
            .collect()
    }

    pub fn merge(parts: impl IntoIterator<Item = Policies>) -> Policies {
        let mut evaluated_files = 0usize;
        let mut findings = Vec::new();
        for part in parts {
            evaluated_files += part.evaluated_files;
            findings.extend(part.findings);
        }
        findings.sort_by(|left, right| {
            (&left.path, left.line, left.kind, &left.target, &left.reason).cmp(&(
                &right.path,
                right.line,
                right.kind,
                &right.target,
                &right.reason,
            ))
        });
        Policies {
            evaluated_files,
            findings,
        }
    }

    pub fn merge_by_source_set(
        maps: impl IntoIterator<Item = BTreeMap<SourceSet, Policies>>,
    ) -> BTreeMap<SourceSet, Policies> {
        let mut grouped: BTreeMap<SourceSet, Vec<Policies>> = BTreeMap::new();
        for map in maps {
            for (source_set, policies) in map {
                grouped.entry(source_set).or_default().push(policies);
            }
        }
        grouped
            .into_iter()
            .map(|(source_set, parts)| (source_set, Policies::merge(parts)))
            .collect()
    }

    pub fn ratio(&self) -> f64 {
        if self.findings.is_empty() {
            0.0
        } else if self.evaluated_files == 0 {
            1.0
        } else {
            (self.findings.len() as f64 / self.evaluated_files as f64).min(1.0)
        }
    }

    pub fn evaluated_files(&self) -> usize {
        self.evaluated_files
    }

    pub fn policy_violations(&self) -> usize {
        self.findings.len()
    }

    pub fn findings(&self) -> &[PolicyFinding] {
        &self.findings
    }
}

fn collect_file_call_findings(
    file: &SourceFile,
    rules: &dyn PolicyRules,
    pending: &mut Vec<PendingPolicyFinding>,
) {
    let call_rules = rules.banned_calls_for(&file.path, file.model.source_set);
    for rule in call_rules {
        for line in calls::find_banned_call_lines(&file.model.tokens, &rule.callee) {
            pending.push(PendingPolicyFinding {
                path: file.path.clone(),
                line: Some(line),
                kind: PolicyKind::BannedCall,
                target: rule.callee.clone(),
                reason: rule.reason.clone(),
                replacement: rule.replacement.clone(),
            });
        }
    }
}

fn collect_file_export_findings(
    file: &SourceFile,
    source_texts: &BTreeMap<RepoPath, String>,
    rules: &dyn PolicyRules,
    pending: &mut Vec<PendingPolicyFinding>,
) {
    let Some(source) = source_texts.get(&file.path) else {
        return;
    };
    for symbol in exports::extract_exports(&file.path, source) {
        let matches = rules.match_banned_export(&file.path, file.model.source_set, &symbol.name);
        for matched in matches {
            pending.push(PendingPolicyFinding {
                path: file.path.clone(),
                line: Some(symbol.line),
                kind: PolicyKind::BannedExport,
                target: matched.target,
                reason: matched.reason,
                replacement: matched.replacement,
            });
        }
    }
}

fn collect_manifest_dependency_findings(
    model: &CodeModel,
    rules: &dyn PolicyRules,
    include_path: &impl Fn(&RepoPath) -> bool,
    by_source_set: &mut BTreeMap<SourceSet, (BTreeSet<RepoPath>, Vec<PendingPolicyFinding>)>,
) {
    let Some((evaluated, pending)) = by_source_set.get_mut(&SourceSet::Production) else {
        return;
    };
    let mut manifests_by_root: HashMap<&str, Vec<&RepoPath>> = HashMap::new();
    for manifest in &model.dependency_manifests {
        manifests_by_root
            .entry(manifest.package_root.as_str())
            .or_default()
            .push(&manifest.path);
    }
    let mut seen: BTreeSet<(RepoPath, String, String)> = BTreeSet::new();
    for dep in &model.declared_dependencies {
        let Some(manifests) = manifests_by_root.get(dep.package_root.as_str()) else {
            continue;
        };
        for manifest_path in manifests {
            if !include_path(manifest_path) {
                continue;
            }
            for matched in rules.match_banned_dependency_manifest(manifest_path, &dep.name) {
                let dedup_key = (
                    (*manifest_path).clone(),
                    matched.target.clone(),
                    matched.reason.clone(),
                );
                if seen.insert(dedup_key) {
                    evaluated.insert((*manifest_path).clone());
                    pending.push(PendingPolicyFinding {
                        path: (*manifest_path).clone(),
                        line: None,
                        kind: PolicyKind::BannedDependency,
                        target: matched.target,
                        reason: matched.reason,
                        replacement: matched.replacement,
                    });
                }
            }
        }
    }
}

fn collect_import_dependency_findings(
    model: &CodeModel,
    rules: &dyn PolicyRules,
    source_set_by_path: &HashMap<&RepoPath, SourceSet>,
    include_path: &impl Fn(&RepoPath) -> bool,
    by_source_set: &mut BTreeMap<SourceSet, (BTreeSet<RepoPath>, Vec<PendingPolicyFinding>)>,
) {
    let mut seen: BTreeSet<(SourceSet, RepoPath, String, String)> = BTreeSet::new();
    let all_imports = model
        .runtime_imports
        .iter()
        .map(|item| (item, false))
        .chain(model.type_only_imports.iter().map(|item| (item, true)));
    for (import, is_type_only) in all_imports {
        let ImportResolution::External(package) = &import.resolution else {
            continue;
        };
        if !include_path(&import.importer) {
            continue;
        }
        let Some(&source_set) = source_set_by_path.get(&import.importer) else {
            continue;
        };
        let Some((_, pending)) = by_source_set.get_mut(&source_set) else {
            continue;
        };
        for matched in rules.match_banned_dependency_import(
            &import.importer,
            source_set,
            package,
            is_type_only,
        ) {
            let dedup_key = (
                source_set,
                import.importer.clone(),
                matched.target.clone(),
                matched.reason.clone(),
            );
            if seen.insert(dedup_key) {
                pending.push(PendingPolicyFinding {
                    path: import.importer.clone(),
                    line: None,
                    kind: PolicyKind::BannedDependency,
                    target: matched.target,
                    reason: matched.reason,
                    replacement: matched.replacement,
                });
            }
        }
    }
}

fn assign_policy_finding_ids(
    mut pending: Vec<PendingPolicyFinding>,
    tokens_by_path: &HashMap<&RepoPath, &[Token]>,
) -> Vec<PolicyFinding> {
    pending.sort_by(|left, right| {
        (&left.path, left.line, left.kind, &left.target, &left.reason).cmp(&(
            &right.path,
            right.line,
            right.kind,
            &right.target,
            &right.reason,
        ))
    });
    let mut ids = FindingIds::new(Metric::Policies);
    pending
        .into_iter()
        .map(|item| {
            let content = [
                token_text_hash(item.kind.key()),
                token_text_hash(&item.target),
            ];
            let (id, hashes) = ids.next_with_content_hash([&item.path], content);
            let context = match (item.line, tokens_by_path.get(&item.path)) {
                (Some(line), Some(tokens)) => FindingContext::for_span(hashes, tokens, line, line),
                _ => FindingContext::from_hashes(hashes),
            };
            PolicyFinding {
                id,
                context,
                path: item.path,
                line: item.line,
                kind: item.kind,
                target: item.target,
                reason: item.reason,
                replacement: item.replacement,
            }
        })
        .collect()
}
