use std::collections::{BTreeMap, BTreeSet};

use codeint_model::{
    CatalogEntry, CatalogReference, CodeModel, DependencyOverride, Metric, OverrideCheckMode,
    RepoPath, token_text_hash,
};

use super::{DeclaredKinds, PackageImports};
use crate::finding_id::{FindingContext, FindingId, FindingIds};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogOverrideFinding {
    pub id: FindingId,
    pub context: FindingContext,
    pub package_root: String,
    pub manifest: RepoPath,
    pub dependency: String,
    pub kind: CatalogOverrideIssueKind,
    pub catalog: Option<String>,
    pub reason: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CatalogOverrideIssueKind {
    UnusedCatalogEntry,
    MissingCatalogEntry,
    UnusedOverride,
    MisconfiguredOverride,
}

impl CatalogOverrideIssueKind {
    pub const fn key(self) -> &'static str {
        match self {
            CatalogOverrideIssueKind::UnusedCatalogEntry => "unused_catalog_entry",
            CatalogOverrideIssueKind::MissingCatalogEntry => "missing_catalog_entry",
            CatalogOverrideIssueKind::UnusedOverride => "unused_override",
            CatalogOverrideIssueKind::MisconfiguredOverride => "misconfigured_override",
        }
    }
}

pub(super) fn has_included_catalog_or_override(
    model: &CodeModel,
    include_package: &impl Fn(&str) -> bool,
) -> bool {
    let facts = &model.catalog_override_facts;
    facts
        .catalog_entries
        .iter()
        .any(|entry| include_package(&entry.package_root))
        || facts
            .catalog_references
            .iter()
            .any(|reference| include_package(&reference.package_root))
        || facts
            .overrides
            .iter()
            .any(|entry| include_package(&entry.package_root))
}

pub(super) fn build_catalog_override_findings(
    model: &CodeModel,
    declared: &BTreeMap<String, BTreeMap<String, DeclaredKinds>>,
    imports: &BTreeMap<String, PackageImports>,
    ignored: &BTreeSet<String>,
    include_package: &impl Fn(&str) -> bool,
) -> (usize, Vec<CatalogOverrideFinding>) {
    let facts = &model.catalog_override_facts;
    if facts.is_empty() {
        return (0, Vec::new());
    }
    let declared_catalog: BTreeSet<(&str, &str)> = facts
        .catalog_entries
        .iter()
        .map(|entry| (entry.catalog.as_str(), entry.dependency.as_str()))
        .collect();
    let referenced_catalog: BTreeSet<(&str, &str)> = facts
        .catalog_references
        .iter()
        .map(|reference| (reference.catalog.as_str(), reference.dependency.as_str()))
        .collect();
    let workspace_active = collect_workspace_active_deps(model, declared, imports);

    let mut ids = FindingIds::new(Metric::DependencyCatalogsAndOverrides);
    let mut entries = 0usize;
    let mut findings = Vec::new();

    collect_unused_catalog_entries(
        &facts.catalog_entries,
        &referenced_catalog,
        ignored,
        include_package,
        &mut ids,
        &mut entries,
        &mut findings,
    );
    collect_missing_catalog_references(
        &facts.catalog_references,
        &declared_catalog,
        ignored,
        include_package,
        &mut ids,
        &mut entries,
        &mut findings,
    );
    let override_context = OverrideContext {
        workspace_active: &workspace_active,
        declared,
        imports,
        ignored,
    };
    collect_override_findings(
        &facts.overrides,
        &override_context,
        include_package,
        &mut ids,
        &mut entries,
        &mut findings,
    );

    sort_catalog_override_findings(&mut findings);
    (entries, findings)
}

pub(super) fn sort_catalog_override_findings(findings: &mut [CatalogOverrideFinding]) {
    findings.sort_by(|left, right| {
        (
            &left.package_root,
            &left.manifest,
            &left.dependency,
            left.kind,
            &left.catalog,
        )
            .cmp(&(
                &right.package_root,
                &right.manifest,
                &right.dependency,
                right.kind,
                &right.catalog,
            ))
    });
}

fn collect_workspace_active_deps<'a>(
    model: &'a CodeModel,
    declared: &'a BTreeMap<String, BTreeMap<String, DeclaredKinds>>,
    imports: &'a BTreeMap<String, PackageImports>,
) -> BTreeSet<&'a str> {
    let mut active = BTreeSet::new();
    for deps in declared.values() {
        for dep in deps.keys() {
            active.insert(dep.as_str());
        }
    }
    for pkg in imports.values() {
        for dep in &pkg.used {
            active.insert(dep.as_str());
        }
    }
    for dep in &model.manifest_used_dependencies {
        active.insert(dep.name.as_str());
    }
    active
}

fn collect_unused_catalog_entries(
    catalog_entries: &[CatalogEntry],
    referenced: &BTreeSet<(&str, &str)>,
    ignored: &BTreeSet<String>,
    include_package: &impl Fn(&str) -> bool,
    ids: &mut FindingIds,
    entries: &mut usize,
    findings: &mut Vec<CatalogOverrideFinding>,
) {
    for entry in catalog_entries {
        if ignored.contains(&entry.dependency) || !include_package(&entry.package_root) {
            continue;
        }
        *entries += 1;
        if referenced.contains(&(entry.catalog.as_str(), entry.dependency.as_str())) {
            continue;
        }
        let kind = CatalogOverrideIssueKind::UnusedCatalogEntry;
        let (id, context) = catalog_override_identity(
            ids,
            &entry.manifest,
            &entry.package_root,
            kind,
            Some(entry.catalog.as_str()),
            &entry.dependency,
        );
        findings.push(CatalogOverrideFinding {
            id,
            context,
            package_root: entry.package_root.clone(),
            manifest: entry.manifest.clone(),
            dependency: entry.dependency.clone(),
            kind,
            catalog: Some(entry.catalog.clone()),
            reason: None,
        });
    }
}

fn collect_missing_catalog_references(
    catalog_references: &[CatalogReference],
    declared: &BTreeSet<(&str, &str)>,
    ignored: &BTreeSet<String>,
    include_package: &impl Fn(&str) -> bool,
    ids: &mut FindingIds,
    entries: &mut usize,
    findings: &mut Vec<CatalogOverrideFinding>,
) {
    for reference in catalog_references {
        if ignored.contains(&reference.dependency) || !include_package(&reference.package_root) {
            continue;
        }
        *entries += 1;
        if declared.contains(&(reference.catalog.as_str(), reference.dependency.as_str())) {
            continue;
        }
        let kind = CatalogOverrideIssueKind::MissingCatalogEntry;
        let (id, context) = catalog_override_identity(
            ids,
            &reference.manifest,
            &reference.package_root,
            kind,
            Some(reference.catalog.as_str()),
            &reference.dependency,
        );
        findings.push(CatalogOverrideFinding {
            id,
            context,
            package_root: reference.package_root.clone(),
            manifest: reference.manifest.clone(),
            dependency: reference.dependency.clone(),
            kind,
            catalog: Some(reference.catalog.clone()),
            reason: None,
        });
    }
}

struct OverrideContext<'a> {
    workspace_active: &'a BTreeSet<&'a str>,
    declared: &'a BTreeMap<String, BTreeMap<String, DeclaredKinds>>,
    imports: &'a BTreeMap<String, PackageImports>,
    ignored: &'a BTreeSet<String>,
}

fn collect_override_findings(
    overrides: &[DependencyOverride],
    context: &OverrideContext<'_>,
    include_package: &impl Fn(&str) -> bool,
    ids: &mut FindingIds,
    entries: &mut usize,
    findings: &mut Vec<CatalogOverrideFinding>,
) {
    for entry in overrides {
        if !include_package(&entry.package_root) {
            continue;
        }
        if entry.invalid_reason.is_none()
            && entry
                .targets
                .iter()
                .any(|target| context.ignored.contains(target.as_str()))
        {
            continue;
        }
        *entries += 1;
        if let Some(reason) = &entry.invalid_reason {
            push_override_finding(
                ids,
                entry,
                CatalogOverrideIssueKind::MisconfiguredOverride,
                Some(reason.clone()),
                findings,
            );
            continue;
        }
        if is_override_used(
            entry,
            context.workspace_active,
            context.declared,
            context.imports,
        ) {
            continue;
        }
        push_override_finding(
            ids,
            entry,
            CatalogOverrideIssueKind::UnusedOverride,
            None,
            findings,
        );
    }
}

fn push_override_finding(
    ids: &mut FindingIds,
    entry: &DependencyOverride,
    kind: CatalogOverrideIssueKind,
    reason: Option<String>,
    findings: &mut Vec<CatalogOverrideFinding>,
) {
    let (id, finding_context) = catalog_override_identity(
        ids,
        &entry.manifest,
        &entry.package_root,
        kind,
        None,
        &entry.key,
    );
    findings.push(CatalogOverrideFinding {
        id,
        context: finding_context,
        package_root: entry.package_root.clone(),
        manifest: entry.manifest.clone(),
        dependency: entry.key.clone(),
        kind,
        catalog: None,
        reason,
    });
}

fn is_override_used(
    entry: &DependencyOverride,
    workspace_active: &BTreeSet<&str>,
    declared: &BTreeMap<String, BTreeMap<String, DeclaredKinds>>,
    imports: &BTreeMap<String, PackageImports>,
) -> bool {
    if entry.used {
        return true;
    }
    match entry.check_mode {
        OverrideCheckMode::ManifestOnly => false,
        OverrideCheckMode::WorkspaceDeclaredOrImported => entry
            .targets
            .iter()
            .any(|target| workspace_active.contains(target.as_str())),
        OverrideCheckMode::ScopeDeclaredOrImported => entry
            .targets
            .iter()
            .any(|target| is_used_in_scopes(target, &entry.scope_roots, declared, imports)),
    }
}

fn is_used_in_scopes(
    target: &str,
    scopes: &[String],
    declared: &BTreeMap<String, BTreeMap<String, DeclaredKinds>>,
    imports: &BTreeMap<String, PackageImports>,
) -> bool {
    scopes.iter().any(|root| {
        declared
            .get(root)
            .is_some_and(|deps| deps.contains_key(target))
            || imports
                .get(root)
                .is_some_and(|pkg| pkg.used.contains(target))
    })
}

fn catalog_override_identity(
    ids: &mut FindingIds,
    manifest: &RepoPath,
    package_root: &str,
    kind: CatalogOverrideIssueKind,
    catalog: Option<&str>,
    dependency: &str,
) -> (FindingId, FindingContext) {
    let dependency_hash = token_text_hash(dependency);
    let (id, hashes) = ids.next_with_body_hash(
        [manifest],
        [
            token_text_hash(package_root),
            token_text_hash(kind.key()),
            token_text_hash(catalog.unwrap_or("")),
            dependency_hash,
        ],
        [dependency_hash],
    );
    (id, FindingContext::from_hashes(hashes))
}
