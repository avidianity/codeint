use std::collections::{BTreeMap, BTreeSet};

use codeint_model::{
    CodeModel, DeclaredDep, DepKind, ImportResolution, Metric, RepoPath, SourceSet,
    UniversalToolingPaths, token_text_hash,
};

use crate::finding_id::{FindingContext, FindingId, FindingIds};

mod catalog_overrides;
#[cfg(test)]
mod tests;

pub use catalog_overrides::{CatalogOverrideFinding, CatalogOverrideIssueKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UnusedDependencyKind {
    Runtime,
    Dev,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnusedDependencyFinding {
    pub id: FindingId,
    pub context: FindingContext,
    pub package_root: String,
    pub manifest: RepoPath,
    pub dependency: String,
    pub kind: UnusedDependencyKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnlistedDependencyFinding {
    pub id: FindingId,
    pub context: FindingContext,
    pub package_root: String,
    pub manifest: RepoPath,
    pub dependency: String,
    pub importers: Vec<RepoPath>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DevInProductionDependencyFinding {
    pub id: FindingId,
    pub context: FindingContext,
    pub package_root: String,
    pub manifest: RepoPath,
    pub dependency: String,
    pub importers: Vec<RepoPath>,
}

pub const UNUSED_DEPENDENCIES_METRIC_KEY: &str = Metric::UnusedDependencies.key();
pub const UNLISTED_DEPENDENCIES_METRIC_KEY: &str = Metric::UnlistedDependencies.key();
pub const DEV_IN_PRODUCTION_DEPENDENCIES_METRIC_KEY: &str =
    Metric::DevInProductionDependencies.key();
pub const DEPENDENCY_CATALOGS_AND_OVERRIDES_METRIC_KEY: &str =
    Metric::DependencyCatalogsAndOverrides.key();

impl UnusedDependencyKind {
    pub fn key(self) -> &'static str {
        match self {
            UnusedDependencyKind::Runtime => "runtime",
            UnusedDependencyKind::Dev => "dev",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DependencyHygiene {
    has_manifests: bool,
    declared_count: usize,
    imported_count: usize,
    production_imported_count: usize,
    catalog_override_entries: usize,
    unused: Vec<UnusedDependencyFinding>,
    unlisted: Vec<UnlistedDependencyFinding>,
    dev_in_production: Vec<DevInProductionDependencyFinding>,
    catalog_overrides: Vec<CatalogOverrideFinding>,
}

#[derive(Clone, Copy, Default)]
struct DeclaredKinds {
    runtime: bool,
    dev: bool,
    optional: bool,
}

impl DeclaredKinds {
    fn record(&mut self, kind: DepKind) {
        match kind {
            DepKind::Runtime => self.runtime = true,
            DepKind::Dev => self.dev = true,
            DepKind::Optional => self.optional = true,
        }
    }

    fn unused_kind(self) -> Option<UnusedDependencyKind> {
        if self.runtime {
            Some(UnusedDependencyKind::Runtime)
        } else if self.dev {
            Some(UnusedDependencyKind::Dev)
        } else {
            None
        }
    }

    fn is_dev_only(self) -> bool {
        self.dev && !self.runtime && !self.optional
    }
}

#[derive(Default)]
struct PackageImports {
    used: BTreeSet<String>,
    checked: BTreeMap<String, BTreeSet<RepoPath>>,
    production: BTreeMap<String, BTreeSet<RepoPath>>,
}

struct MatchedImportFinding {
    id: FindingId,
    context: FindingContext,
    package_root: String,
    manifest: RepoPath,
    dependency: String,
    importers: Vec<RepoPath>,
}

impl DependencyHygiene {
    pub fn measure(model: &CodeModel, ignored: &BTreeSet<String>) -> DependencyHygiene {
        DependencyHygiene::measure_filtered(model, ignored, |_| true)
    }

    pub fn measure_filtered(
        model: &CodeModel,
        ignored: &BTreeSet<String>,
        include_package: impl Fn(&str) -> bool,
    ) -> DependencyHygiene {
        let manifests = manifest_map(model);
        let has_catalog_or_override =
            catalog_overrides::has_included_catalog_or_override(model, &include_package);
        if !manifests.keys().map(String::as_str).any(&include_package) && !has_catalog_or_override {
            return DependencyHygiene::default();
        }
        let declared = collect_declared(&model.declared_dependencies, ignored);
        let inherited_members = collect_inherited_members(model, &manifests);
        let imports = collect_imports(model, &manifests, &declared, &inherited_members, ignored);
        let tables = DependencyTables {
            inherited_sources: &model.inherited_dependency_sources,
            manifests: &manifests,
            declared: &declared,
            inherited_members: &inherited_members,
            imports: &imports,
        };
        let (declared_count, unused) = tables.build_unused(&include_package);
        let (imported_count, unlisted_raw) = tables.build_imported_findings(
            Metric::UnlistedDependencies,
            &include_package,
            |pkg| &pkg.checked,
            |declared_kinds| declared_kinds.is_none(),
        );
        let (production_imported_count, dev_raw) = tables.build_imported_findings(
            Metric::DevInProductionDependencies,
            &include_package,
            |pkg| &pkg.production,
            |declared_kinds| declared_kinds.is_some_and(DeclaredKinds::is_dev_only),
        );
        let (catalog_override_entries, catalog_overrides) =
            catalog_overrides::build_catalog_override_findings(
                model,
                &declared,
                &imports,
                ignored,
                &include_package,
            );
        DependencyHygiene {
            has_manifests: true,
            declared_count,
            imported_count,
            production_imported_count,
            catalog_override_entries,
            unused,
            unlisted: unlisted_raw
                .into_iter()
                .map(|item| UnlistedDependencyFinding {
                    id: item.id,
                    context: item.context,
                    package_root: item.package_root,
                    manifest: item.manifest,
                    dependency: item.dependency,
                    importers: item.importers,
                })
                .collect(),
            dev_in_production: dev_raw
                .into_iter()
                .map(|item| DevInProductionDependencyFinding {
                    id: item.id,
                    context: item.context,
                    package_root: item.package_root,
                    manifest: item.manifest,
                    dependency: item.dependency,
                    importers: item.importers,
                })
                .collect(),
            catalog_overrides,
        }
    }

    pub fn merge(results: impl IntoIterator<Item = DependencyHygiene>) -> DependencyHygiene {
        let mut merged = DependencyHygiene::default();
        for item in results {
            merged.has_manifests |= item.has_manifests;
            merged.declared_count += item.declared_count;
            merged.imported_count += item.imported_count;
            merged.production_imported_count += item.production_imported_count;
            merged.catalog_override_entries += item.catalog_override_entries;
            merged.unused.extend(item.unused);
            merged.unlisted.extend(item.unlisted);
            merged.dev_in_production.extend(item.dev_in_production);
            merged.catalog_overrides.extend(item.catalog_overrides);
        }
        sort_by_key_triple(&mut merged.unused, |item| {
            (&item.package_root, &item.manifest, &item.dependency)
        });
        sort_by_key_triple(&mut merged.unlisted, |item| {
            (&item.package_root, &item.manifest, &item.dependency)
        });
        sort_by_key_triple(&mut merged.dev_in_production, |item| {
            (&item.package_root, &item.manifest, &item.dependency)
        });
        catalog_overrides::sort_catalog_override_findings(&mut merged.catalog_overrides);
        merged
    }

    pub fn has_manifests(&self) -> bool {
        self.has_manifests
    }

    pub fn has_activity(&self) -> bool {
        self.has_manifests
            && (self.declared_count > 0
                || self.imported_count > 0
                || self.catalog_override_entries > 0
                || !self.unused.is_empty()
                || !self.unlisted.is_empty()
                || !self.dev_in_production.is_empty()
                || !self.catalog_overrides.is_empty())
    }

    pub fn declared_count(&self) -> usize {
        self.declared_count
    }

    pub fn imported_count(&self) -> usize {
        self.imported_count
    }

    pub fn production_imported_count(&self) -> usize {
        self.production_imported_count
    }

    pub fn catalog_override_entries(&self) -> usize {
        self.catalog_override_entries
    }

    pub fn unused(&self) -> &[UnusedDependencyFinding] {
        &self.unused
    }

    pub fn unlisted(&self) -> &[UnlistedDependencyFinding] {
        &self.unlisted
    }

    pub fn dev_in_production(&self) -> &[DevInProductionDependencyFinding] {
        &self.dev_in_production
    }

    pub fn catalog_overrides(&self) -> &[CatalogOverrideFinding] {
        &self.catalog_overrides
    }

    pub fn unused_ratio(&self) -> f64 {
        ratio(self.unused.len(), self.declared_count)
    }

    pub fn unlisted_ratio(&self) -> f64 {
        ratio(self.unlisted.len(), self.imported_count)
    }

    pub fn dev_in_production_ratio(&self) -> f64 {
        ratio(self.dev_in_production.len(), self.production_imported_count)
    }

    pub fn catalog_overrides_ratio(&self) -> f64 {
        ratio(self.catalog_overrides.len(), self.catalog_override_entries)
    }
}

fn sort_by_key_triple<T>(items: &mut [T], key: impl Fn(&T) -> (&String, &RepoPath, &String)) {
    items.sort_by(|left, right| key(left).cmp(&key(right)));
}

fn manifest_map(model: &CodeModel) -> BTreeMap<String, RepoPath> {
    let mut manifests = BTreeMap::new();
    for entry in &model.dependency_manifests {
        manifests
            .entry(entry.package_root.clone())
            .or_insert_with(|| entry.path.clone());
    }
    for dep in &model.declared_dependencies {
        manifests
            .entry(dep.package_root.clone())
            .or_insert_with(|| fallback_manifest_path(&dep.package_root));
    }
    manifests
}

fn fallback_manifest_path(package_root: &str) -> RepoPath {
    let raw = if package_root.is_empty() {
        "manifest".to_owned()
    } else {
        format!("{package_root}/manifest")
    };
    RepoPath::new(raw).expect("validated package root produces a valid fallback path")
}

fn collect_declared(
    declared: &[DeclaredDep],
    ignored: &BTreeSet<String>,
) -> BTreeMap<String, BTreeMap<String, DeclaredKinds>> {
    let mut by_package: BTreeMap<String, BTreeMap<String, DeclaredKinds>> = BTreeMap::new();
    for dep in declared {
        if ignored.contains(&dep.name) {
            continue;
        }
        by_package
            .entry(dep.package_root.clone())
            .or_default()
            .entry(dep.name.clone())
            .or_default()
            .record(dep.kind);
    }
    by_package
}

fn collect_inherited_members(
    model: &CodeModel,
    manifests: &BTreeMap<String, RepoPath>,
) -> BTreeSet<String> {
    if !manifests.contains_key("") {
        return BTreeSet::new();
    }
    model
        .root_dependency_inheritance
        .iter()
        .filter(|owner| !owner.is_empty() && manifests.contains_key(owner.as_str()))
        .cloned()
        .collect()
}

fn is_hoisted_from_root(
    owner: &str,
    package_name: &str,
    declared: &BTreeMap<String, BTreeMap<String, DeclaredKinds>>,
    inherited_members: &BTreeSet<String>,
) -> bool {
    inherited_members.contains(owner)
        && !declared
            .get(owner)
            .is_some_and(|deps| deps.contains_key(package_name))
        && declared
            .get("")
            .is_some_and(|deps| deps.contains_key(package_name))
}

fn collect_imports(
    model: &CodeModel,
    manifests: &BTreeMap<String, RepoPath>,
    declared: &BTreeMap<String, BTreeMap<String, DeclaredKinds>>,
    inherited_members: &BTreeSet<String>,
    ignored: &BTreeSet<String>,
) -> BTreeMap<String, PackageImports> {
    let tooling = UniversalToolingPaths::from_model(model);
    let file_roles: BTreeMap<&RepoPath, (SourceSet, bool)> = model
        .files
        .iter()
        .map(|file| {
            (
                &file.path,
                (file.model.source_set, tooling.is_tooling_file(file)),
            )
        })
        .collect();
    let mut by_package: BTreeMap<String, PackageImports> = BTreeMap::new();
    for import in &model.runtime_imports {
        let ImportResolution::External(package_name) = &import.resolution else {
            continue;
        };
        if ignored.contains(package_name) {
            continue;
        }
        let Some(&(source_set, is_tooling_file)) = file_roles.get(&import.importer) else {
            continue;
        };
        if source_set == SourceSet::Vendored {
            continue;
        }
        let Some(owner) = dependency_owner_of(model, &import.importer, manifests) else {
            continue;
        };
        record_package_import(
            by_package.entry(owner.to_owned()).or_default(),
            source_set,
            is_tooling_file,
            package_name,
            &import.importer,
        );
        if let Some(provider) = model
            .inherited_dependency_sources
            .get(owner)
            .and_then(|packages| packages.get(package_name))
            && !declared
                .get(owner)
                .is_some_and(|deps| deps.contains_key(package_name))
        {
            by_package
                .entry(provider.clone())
                .or_default()
                .used
                .insert(package_name.clone());
        }
        if is_hoisted_from_root(owner, package_name, declared, inherited_members) {
            by_package
                .entry(String::new())
                .or_default()
                .used
                .insert(package_name.to_owned());
        }
    }
    record_manifest_used_dependencies(model, manifests, ignored, &mut by_package);
    by_package
}

fn record_manifest_used_dependencies(
    model: &CodeModel,
    manifests: &BTreeMap<String, RepoPath>,
    ignored: &BTreeSet<String>,
    by_package: &mut BTreeMap<String, PackageImports>,
) {
    for entry in &model.manifest_used_dependencies {
        if ignored.contains(&entry.name) || !manifests.contains_key(&entry.package_root) {
            continue;
        }
        by_package
            .entry(entry.package_root.clone())
            .or_default()
            .used
            .insert(entry.name.clone());
    }
}

fn record_package_import(
    entry: &mut PackageImports,
    source_set: SourceSet,
    is_tooling_file: bool,
    package_name: &str,
    importer: &RepoPath,
) {
    entry.used.insert(package_name.to_owned());
    if matches!(source_set, SourceSet::Production | SourceSet::Test) {
        entry
            .checked
            .entry(package_name.to_owned())
            .or_default()
            .insert(importer.clone());
    }
    if source_set == SourceSet::Production && !is_tooling_file {
        entry
            .production
            .entry(package_name.to_owned())
            .or_default()
            .insert(importer.clone());
    }
}

fn dependency_owner_of<'a>(
    model: &CodeModel,
    importer: &RepoPath,
    manifests: &'a BTreeMap<String, RepoPath>,
) -> Option<&'a str> {
    model
        .file_dependency_owners
        .get(importer)
        .and_then(|root| {
            manifests
                .get_key_value(root.as_str())
                .map(|(key, _)| key.as_str())
        })
        .or_else(|| package_root_of(importer, manifests))
}

fn package_root_of<'a>(
    path: &RepoPath,
    manifests: &'a BTreeMap<String, RepoPath>,
) -> Option<&'a str> {
    let mut folder = path.as_str();
    while let Some((parent, _)) = folder.rsplit_once('/') {
        if let Some((root, _)) = manifests.get_key_value(parent) {
            return Some(root.as_str());
        }
        folder = parent;
    }
    manifests.get_key_value("").map(|(root, _)| root.as_str())
}

fn dependency_finding_identity(
    ids: &mut FindingIds,
    manifest: &RepoPath,
    package_root: &str,
    dependency: &str,
) -> (FindingId, FindingContext) {
    let dependency_hash = token_text_hash(dependency);
    let (id, hashes) = ids.next_with_body_hash(
        [manifest],
        [token_text_hash(package_root), dependency_hash],
        [dependency_hash],
    );
    (id, FindingContext::from_hashes(hashes))
}

struct DependencyTables<'a> {
    inherited_sources: &'a BTreeMap<String, BTreeMap<String, String>>,
    manifests: &'a BTreeMap<String, RepoPath>,
    declared: &'a BTreeMap<String, BTreeMap<String, DeclaredKinds>>,
    inherited_members: &'a BTreeSet<String>,
    imports: &'a BTreeMap<String, PackageImports>,
}

impl DependencyTables<'_> {
    fn effective_declared(&self, package_root: &str, name: &str) -> Option<DeclaredKinds> {
        if let Some(kinds) = self
            .declared
            .get(package_root)
            .and_then(|deps| deps.get(name))
        {
            return Some(*kinds);
        }
        if let Some(kinds) = self
            .inherited_sources
            .get(package_root)
            .and_then(|packages| packages.get(name))
            .and_then(|provider| self.declared.get(provider))
            .and_then(|deps| deps.get(name))
        {
            return Some(*kinds);
        }
        if self.inherited_members.contains(package_root) {
            return self
                .declared
                .get("")
                .and_then(|deps| deps.get(name))
                .copied();
        }
        None
    }

    fn build_unused(
        &self,
        include_package: impl Fn(&str) -> bool,
    ) -> (usize, Vec<UnusedDependencyFinding>) {
        let mut ids = FindingIds::new(Metric::UnusedDependencies);
        let mut declared_count = 0usize;
        let findings = self
            .declared
            .iter()
            .filter(|(root, _)| include_package(root))
            .flat_map(|(root, deps)| deps.iter().map(move |(dep, kinds)| (root, dep, kinds)))
            .filter_map(|(package_root, dependency, kinds)| {
                let kind = kinds.unused_kind()?;
                declared_count += 1;
                let used = self.imports.get(package_root);
                if used.is_some_and(|entry| entry.used.contains(dependency)) {
                    return None;
                }
                let manifest = &self.manifests[package_root];
                let (id, context) =
                    dependency_finding_identity(&mut ids, manifest, package_root, dependency);
                Some(UnusedDependencyFinding {
                    id,
                    context,
                    package_root: package_root.clone(),
                    manifest: manifest.clone(),
                    dependency: dependency.clone(),
                    kind,
                })
            })
            .collect();
        (declared_count, findings)
    }

    fn build_imported_findings(
        &self,
        metric: Metric,
        include_package: impl Fn(&str) -> bool,
        select: impl Fn(&PackageImports) -> &BTreeMap<String, BTreeSet<RepoPath>>,
        should_flag: impl Fn(Option<DeclaredKinds>) -> bool,
    ) -> (usize, Vec<MatchedImportFinding>) {
        let mut ids = FindingIds::new(metric);
        let mut total = 0usize;
        let mut findings = Vec::new();
        for (package_root, package_imports) in self.imports {
            if !include_package(package_root) {
                continue;
            }
            let manifest = &self.manifests[package_root];
            for (dependency, importers) in select(package_imports) {
                total += 1;
                let declared_kinds = self.effective_declared(package_root, dependency);
                if should_flag(declared_kinds) {
                    let (id, context) =
                        dependency_finding_identity(&mut ids, manifest, package_root, dependency);
                    findings.push(MatchedImportFinding {
                        id,
                        context,
                        package_root: package_root.clone(),
                        manifest: manifest.clone(),
                        dependency: dependency.clone(),
                        importers: importers.iter().cloned().collect(),
                    });
                }
            }
        }
        (total, findings)
    }
}

fn ratio(numerator: usize, denominator: usize) -> f64 {
    if denominator == 0 {
        0.0
    } else {
        numerator as f64 / denominator as f64
    }
}
