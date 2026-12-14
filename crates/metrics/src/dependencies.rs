use std::collections::{BTreeMap, BTreeSet};

use codeint_model::{
    CodeModel, DeclaredDep, DepKind, ImportResolution, Metric, RepoPath, SourceSet,
    UniversalToolingPaths, is_builtin_or_os_binary, package_provides_binary, token_text_hash,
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

macro_rules! imported_dependency_finding {
    ($($name:ident),+ $(,)?) => {
        $(
            #[derive(Clone, Debug, PartialEq, Eq)]
            pub struct $name {
                pub id: FindingId,
                pub context: FindingContext,
                pub package_root: String,
                pub manifest: RepoPath,
                pub dependency: String,
                pub importers: Vec<RepoPath>,
            }

            impl From<MatchedImportFinding> for $name {
                fn from(item: MatchedImportFinding) -> $name {
                    $name {
                        id: item.id,
                        context: item.context,
                        package_root: item.package_root,
                        manifest: item.manifest,
                        dependency: item.dependency,
                        importers: item.importers,
                    }
                }
            }
        )+
    };
}

imported_dependency_finding!(
    UnlistedDependencyFinding,
    DevInProductionDependencyFinding,
    TypeOnlyDependencyFinding,
    TestOnlyDependencyFinding,
);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnusedOptionalDependencyFinding {
    pub id: FindingId,
    pub context: FindingContext,
    pub package_root: String,
    pub manifest: RepoPath,
    pub dependency: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnlistedBinaryFinding {
    pub id: FindingId,
    pub context: FindingContext,
    pub package_root: String,
    pub manifest: RepoPath,
    pub binary: String,
    pub scripts: Vec<String>,
}

pub const UNUSED_DEPENDENCIES_METRIC_KEY: &str = Metric::UnusedDependencies.key();
pub const UNLISTED_DEPENDENCIES_METRIC_KEY: &str = Metric::UnlistedDependencies.key();
pub const DEV_IN_PRODUCTION_DEPENDENCIES_METRIC_KEY: &str =
    Metric::DevInProductionDependencies.key();
pub const TYPE_ONLY_DEPENDENCIES_METRIC_KEY: &str = Metric::TypeOnlyDependencies.key();
pub const TEST_ONLY_DEPENDENCIES_METRIC_KEY: &str = Metric::TestOnlyDependencies.key();
pub const UNUSED_OPTIONAL_DEPENDENCIES_METRIC_KEY: &str = Metric::UnusedOptionalDependencies.key();
pub const DEPENDENCY_CATALOGS_AND_OVERRIDES_METRIC_KEY: &str =
    Metric::DependencyCatalogsAndOverrides.key();
pub const UNLISTED_BINARIES_METRIC_KEY: &str = Metric::UnlistedBinaries.key();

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
    runtime_declared_count: usize,
    optional_declared_count: usize,
    catalog_override_entries: usize,
    checked_binary_count: usize,
    unused: Vec<UnusedDependencyFinding>,
    unlisted: Vec<UnlistedDependencyFinding>,
    dev_in_production: Vec<DevInProductionDependencyFinding>,
    type_only: Vec<TypeOnlyDependencyFinding>,
    test_only: Vec<TestOnlyDependencyFinding>,
    unused_optional: Vec<UnusedOptionalDependencyFinding>,
    catalog_overrides: Vec<CatalogOverrideFinding>,
    unlisted_binaries: Vec<UnlistedBinaryFinding>,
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

    fn is_optional_only(self) -> bool {
        self.optional && !self.runtime && !self.dev
    }
}

#[derive(Default)]
struct PackageImports {
    used: BTreeSet<String>,
    runtime_used: BTreeSet<String>,
    non_test_used: BTreeSet<String>,
    checked: BTreeMap<String, BTreeSet<RepoPath>>,
    production: BTreeMap<String, BTreeSet<RepoPath>>,
    type_only: BTreeMap<String, BTreeSet<RepoPath>>,
    test_runtime: BTreeMap<String, BTreeSet<RepoPath>>,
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
        DependencyHygiene::measure_with_ignored_binaries(model, ignored, &BTreeSet::new())
    }

    pub fn measure_with_ignored_binaries(
        model: &CodeModel,
        ignored: &BTreeSet<String>,
        ignored_binaries: &BTreeSet<String>,
    ) -> DependencyHygiene {
        DependencyHygiene::measure_filtered_with_ignored_binaries(
            model,
            ignored,
            ignored_binaries,
            |_| true,
        )
    }

    pub fn measure_filtered(
        model: &CodeModel,
        ignored: &BTreeSet<String>,
        include_package: impl Fn(&str) -> bool,
    ) -> DependencyHygiene {
        DependencyHygiene::measure_filtered_with_ignored_binaries(
            model,
            ignored,
            &BTreeSet::new(),
            include_package,
        )
    }

    pub fn measure_filtered_with_ignored_binaries(
        model: &CodeModel,
        ignored: &BTreeSet<String>,
        ignored_binaries: &BTreeSet<String>,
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
        let (runtime_declared_count, type_only, test_only) =
            tables.build_type_only_and_test_only(&include_package);
        let (optional_declared_count, unused_optional) =
            tables.build_unused_optional(&include_package);
        let (catalog_override_entries, catalog_overrides) =
            catalog_overrides::build_catalog_override_findings(
                model,
                &declared,
                &imports,
                ignored,
                &include_package,
            );
        let (checked_binary_count, unlisted_binaries) = build_unlisted_binaries(
            model,
            &manifests,
            &inherited_members,
            ignored_binaries,
            &include_package,
        );
        DependencyHygiene {
            has_manifests: true,
            declared_count,
            imported_count,
            production_imported_count,
            runtime_declared_count,
            optional_declared_count,
            catalog_override_entries,
            checked_binary_count,
            unused,
            unlisted: unlisted_raw.into_iter().map(Into::into).collect(),
            dev_in_production: dev_raw.into_iter().map(Into::into).collect(),
            type_only,
            test_only,
            unused_optional,
            catalog_overrides,
            unlisted_binaries,
        }
    }

    pub fn merge(results: impl IntoIterator<Item = DependencyHygiene>) -> DependencyHygiene {
        let mut merged = DependencyHygiene::default();
        for item in results {
            merged.has_manifests |= item.has_manifests;
            merged.declared_count += item.declared_count;
            merged.imported_count += item.imported_count;
            merged.production_imported_count += item.production_imported_count;
            merged.runtime_declared_count += item.runtime_declared_count;
            merged.optional_declared_count += item.optional_declared_count;
            merged.catalog_override_entries += item.catalog_override_entries;
            merged.checked_binary_count += item.checked_binary_count;
            merged.unused.extend(item.unused);
            merged.unlisted.extend(item.unlisted);
            merged.dev_in_production.extend(item.dev_in_production);
            merged.type_only.extend(item.type_only);
            merged.test_only.extend(item.test_only);
            merged.unused_optional.extend(item.unused_optional);
            merged.catalog_overrides.extend(item.catalog_overrides);
            merged.unlisted_binaries.extend(item.unlisted_binaries);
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
        sort_by_key_triple(&mut merged.type_only, |item| {
            (&item.package_root, &item.manifest, &item.dependency)
        });
        sort_by_key_triple(&mut merged.test_only, |item| {
            (&item.package_root, &item.manifest, &item.dependency)
        });
        sort_by_key_triple(&mut merged.unused_optional, |item| {
            (&item.package_root, &item.manifest, &item.dependency)
        });
        catalog_overrides::sort_catalog_override_findings(&mut merged.catalog_overrides);
        sort_by_key_triple(&mut merged.unlisted_binaries, |item| {
            (&item.package_root, &item.manifest, &item.binary)
        });
        merged
    }

    pub fn has_manifests(&self) -> bool {
        self.has_manifests
    }

    pub fn has_activity(&self) -> bool {
        self.has_manifests && (self.has_counts() || self.has_findings())
    }

    fn has_counts(&self) -> bool {
        [
            self.declared_count,
            self.imported_count,
            self.optional_declared_count,
            self.catalog_override_entries,
            self.checked_binary_count,
        ]
        .into_iter()
        .any(|count| count > 0)
    }

    fn has_findings(&self) -> bool {
        [
            self.unused.len(),
            self.unlisted.len(),
            self.dev_in_production.len(),
            self.type_only.len(),
            self.test_only.len(),
            self.unused_optional.len(),
            self.catalog_overrides.len(),
            self.unlisted_binaries.len(),
        ]
        .into_iter()
        .any(|count| count > 0)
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

    pub fn runtime_declared_count(&self) -> usize {
        self.runtime_declared_count
    }

    pub fn optional_declared_count(&self) -> usize {
        self.optional_declared_count
    }

    pub fn catalog_override_entries(&self) -> usize {
        self.catalog_override_entries
    }

    pub fn checked_binary_count(&self) -> usize {
        self.checked_binary_count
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

    pub fn type_only(&self) -> &[TypeOnlyDependencyFinding] {
        &self.type_only
    }

    pub fn test_only(&self) -> &[TestOnlyDependencyFinding] {
        &self.test_only
    }

    pub fn unused_optional(&self) -> &[UnusedOptionalDependencyFinding] {
        &self.unused_optional
    }

    pub fn catalog_overrides(&self) -> &[CatalogOverrideFinding] {
        &self.catalog_overrides
    }

    pub fn unlisted_binaries(&self) -> &[UnlistedBinaryFinding] {
        &self.unlisted_binaries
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

    pub fn type_only_ratio(&self) -> f64 {
        ratio(self.type_only.len(), self.runtime_declared_count)
    }

    pub fn test_only_ratio(&self) -> f64 {
        ratio(self.test_only.len(), self.runtime_declared_count)
    }

    pub fn unused_optional_ratio(&self) -> f64 {
        ratio(self.unused_optional.len(), self.optional_declared_count)
    }

    pub fn catalog_overrides_ratio(&self) -> f64 {
        ratio(self.catalog_overrides.len(), self.catalog_override_entries)
    }

    pub fn unlisted_binaries_ratio(&self) -> f64 {
        ratio(self.unlisted_binaries.len(), self.checked_binary_count)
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
    for (import, is_type_only) in model
        .runtime_imports
        .iter()
        .map(|edge| (edge, false))
        .chain(model.type_only_imports.iter().map(|edge| (edge, true)))
    {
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
            is_type_only,
            package_name,
            &import.importer,
        );
        if let Some(provider) = inherited_provider_of(model, owner, package_name, declared) {
            record_propagated_import(
                by_package.entry(provider.to_owned()).or_default(),
                source_set,
                is_type_only,
                package_name,
                &import.importer,
            );
        }
        if is_hoisted_from_root(owner, package_name, declared, inherited_members) {
            record_propagated_import(
                by_package.entry(String::new()).or_default(),
                source_set,
                is_type_only,
                package_name,
                &import.importer,
            );
        }
    }
    record_manifest_used_dependencies(model, manifests, ignored, &mut by_package);
    by_package
}

fn inherited_provider_of<'a>(
    model: &'a CodeModel,
    owner: &str,
    package_name: &str,
    declared: &BTreeMap<String, BTreeMap<String, DeclaredKinds>>,
) -> Option<&'a str> {
    if declared
        .get(owner)
        .is_some_and(|deps| deps.contains_key(package_name))
    {
        return None;
    }
    model
        .inherited_dependency_sources
        .get(owner)
        .and_then(|packages| packages.get(package_name))
        .map(String::as_str)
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
        let pkg = by_package.entry(entry.package_root.clone()).or_default();
        pkg.used.insert(entry.name.clone());
        pkg.runtime_used.insert(entry.name.clone());
        pkg.non_test_used.insert(entry.name.clone());
    }
}

fn record_package_import(
    entry: &mut PackageImports,
    source_set: SourceSet,
    is_tooling_file: bool,
    is_type_only: bool,
    package_name: &str,
    importer: &RepoPath,
) {
    record_propagated_import(entry, source_set, is_type_only, package_name, importer);
    if is_type_only {
        return;
    }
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

fn record_propagated_import(
    entry: &mut PackageImports,
    source_set: SourceSet,
    is_type_only: bool,
    package_name: &str,
    importer: &RepoPath,
) {
    entry.used.insert(package_name.to_owned());
    if source_set != SourceSet::Test {
        entry.non_test_used.insert(package_name.to_owned());
    }
    if is_type_only {
        entry
            .type_only
            .entry(package_name.to_owned())
            .or_default()
            .insert(importer.clone());
        return;
    }
    entry.runtime_used.insert(package_name.to_owned());
    if source_set == SourceSet::Test {
        entry
            .test_runtime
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

    fn build_unused_entries<K, T>(
        &self,
        metric: Metric,
        include_package: impl Fn(&str) -> bool,
        classify: impl Fn(&str, DeclaredKinds) -> Option<K>,
        build: impl Fn(FindingId, FindingContext, String, RepoPath, String, K) -> T,
    ) -> (usize, Vec<T>) {
        let mut ids = FindingIds::new(metric);
        let mut declared_count = 0usize;
        let findings = self
            .declared
            .iter()
            .filter(|(root, _)| include_package(root))
            .flat_map(|(root, deps)| deps.iter().map(move |(dep, kinds)| (root, dep, kinds)))
            .filter_map(|(package_root, dependency, kinds)| {
                let tag = classify(dependency, *kinds)?;
                declared_count += 1;
                if self
                    .imports
                    .get(package_root)
                    .is_some_and(|entry| entry.used.contains(dependency))
                {
                    return None;
                }
                let manifest = &self.manifests[package_root];
                let (id, context) =
                    dependency_finding_identity(&mut ids, manifest, package_root, dependency);
                Some(build(
                    id,
                    context,
                    package_root.clone(),
                    manifest.clone(),
                    dependency.clone(),
                    tag,
                ))
            })
            .collect();
        (declared_count, findings)
    }

    fn build_unused(
        &self,
        include_package: impl Fn(&str) -> bool,
    ) -> (usize, Vec<UnusedDependencyFinding>) {
        self.build_unused_entries(
            Metric::UnusedDependencies,
            include_package,
            |_, kinds| kinds.unused_kind(),
            |id, context, package_root, manifest, dependency, kind| UnusedDependencyFinding {
                id,
                context,
                package_root,
                manifest,
                dependency,
                kind,
            },
        )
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

    fn build_type_only_and_test_only(
        &self,
        include_package: impl Fn(&str) -> bool,
    ) -> (
        usize,
        Vec<TypeOnlyDependencyFinding>,
        Vec<TestOnlyDependencyFinding>,
    ) {
        let mut type_only_ids = FindingIds::new(Metric::TypeOnlyDependencies);
        let mut test_only_ids = FindingIds::new(Metric::TestOnlyDependencies);
        let mut runtime_declared = 0usize;
        let mut type_only = Vec::new();
        let mut test_only = Vec::new();
        for (package_root, deps) in self.declared {
            if !include_package(package_root) {
                continue;
            }
            let manifest = &self.manifests[package_root];
            let imports = self.imports.get(package_root);
            for (dependency, kinds) in deps {
                if !kinds.runtime {
                    continue;
                }
                runtime_declared += 1;
                let Some(imports) = imports else {
                    continue;
                };
                if !imports.runtime_used.contains(dependency)
                    && let Some(importers) = imports.type_only.get(dependency)
                {
                    type_only.push(
                        matched_import(
                            &mut type_only_ids,
                            manifest,
                            package_root,
                            dependency,
                            importers,
                        )
                        .into(),
                    );
                } else if !imports.non_test_used.contains(dependency)
                    && let Some(importers) = imports.test_runtime.get(dependency)
                {
                    test_only.push(
                        matched_import(
                            &mut test_only_ids,
                            manifest,
                            package_root,
                            dependency,
                            importers,
                        )
                        .into(),
                    );
                }
            }
        }
        (runtime_declared, type_only, test_only)
    }

    fn build_unused_optional(
        &self,
        include_package: impl Fn(&str) -> bool,
    ) -> (usize, Vec<UnusedOptionalDependencyFinding>) {
        self.build_unused_entries(
            Metric::UnusedOptionalDependencies,
            include_package,
            |dependency, kinds| {
                (kinds.is_optional_only() && !is_ambient_types_package(dependency)).then_some(())
            },
            |id, context, package_root, manifest, dependency, ()| UnusedOptionalDependencyFinding {
                id,
                context,
                package_root,
                manifest,
                dependency,
            },
        )
    }
}

fn matched_import(
    ids: &mut FindingIds,
    manifest: &RepoPath,
    package_root: &str,
    dependency: &str,
    importers: &BTreeSet<RepoPath>,
) -> MatchedImportFinding {
    let (id, context) = dependency_finding_identity(ids, manifest, package_root, dependency);
    MatchedImportFinding {
        id,
        context,
        package_root: package_root.to_owned(),
        manifest: manifest.clone(),
        dependency: dependency.to_owned(),
        importers: importers.iter().cloned().collect(),
    }
}

fn is_ambient_types_package(name: &str) -> bool {
    name.starts_with("@types/")
}

fn build_unlisted_binaries(
    model: &CodeModel,
    manifests: &BTreeMap<String, RepoPath>,
    inherited_members: &BTreeSet<String>,
    ignored_binaries: &BTreeSet<String>,
    include_package: impl Fn(&str) -> bool,
) -> (usize, Vec<UnlistedBinaryFinding>) {
    if model.script_binaries.is_empty() {
        return (0, Vec::new());
    }
    let all_declared = group_package_names(&model.declared_dependencies, |dep| {
        (&dep.package_root, &dep.name)
    });
    let provided = group_package_names(&model.provided_binaries, |entry| {
        (&entry.package_root, &entry.name)
    });
    let invocations = collect_script_binary_invocations(model, manifests, ignored_binaries);
    let mut ids = FindingIds::new(Metric::UnlistedBinaries);
    let mut checked = 0usize;
    let mut findings = Vec::new();
    for (package_root, binaries) in invocations {
        if !include_package(&package_root) {
            continue;
        }
        let manifest = &manifests[&package_root];
        for (binary, scripts) in binaries {
            checked += 1;
            if is_binary_provided(
                &package_root,
                &binary,
                &all_declared,
                &provided,
                inherited_members,
            ) {
                continue;
            }
            let (id, context) =
                dependency_finding_identity(&mut ids, manifest, &package_root, &binary);
            findings.push(UnlistedBinaryFinding {
                id,
                context,
                package_root: package_root.clone(),
                manifest: manifest.clone(),
                binary,
                scripts: scripts.into_iter().collect(),
            });
        }
    }
    (checked, findings)
}

fn group_package_names<T>(
    items: &[T],
    extract: impl Fn(&T) -> (&str, &str),
) -> BTreeMap<String, BTreeSet<String>> {
    items.iter().fold(BTreeMap::new(), |mut by_package, item| {
        let (root, name) = extract(item);
        by_package
            .entry(root.to_owned())
            .or_default()
            .insert(name.to_owned());
        by_package
    })
}

fn collect_script_binary_invocations(
    model: &CodeModel,
    manifests: &BTreeMap<String, RepoPath>,
    ignored_binaries: &BTreeSet<String>,
) -> BTreeMap<String, BTreeMap<String, BTreeSet<String>>> {
    let mut by_package: BTreeMap<String, BTreeMap<String, BTreeSet<String>>> = BTreeMap::new();
    for invocation in &model.script_binaries {
        if ignored_binaries.contains(&invocation.binary)
            || is_builtin_or_os_binary(&invocation.binary)
        {
            continue;
        }
        let owner = match &invocation.package_root {
            Some(root) => manifests
                .get_key_value(root.as_str())
                .map(|(key, _)| key.as_str()),
            None => package_root_of(&invocation.source, manifests),
        };
        let Some(owner) = owner else {
            continue;
        };
        let caller = match &invocation.script_name {
            Some(name) => format!("{}#{name}", invocation.source),
            None => invocation.source.to_string(),
        };
        by_package
            .entry(owner.to_owned())
            .or_default()
            .entry(invocation.binary.clone())
            .or_default()
            .insert(caller);
    }
    by_package
}

fn is_binary_provided(
    package_root: &str,
    binary: &str,
    all_declared: &BTreeMap<String, BTreeSet<String>>,
    provided: &BTreeMap<String, BTreeSet<String>>,
    inherited_members: &BTreeSet<String>,
) -> bool {
    let provides_in = |root: &str| {
        provided.get(root).is_some_and(|bins| bins.contains(binary))
            || all_declared
                .get(root)
                .is_some_and(|deps| deps.iter().any(|dep| package_provides_binary(dep, binary)))
    };
    provides_in(package_root) || (inherited_members.contains(package_root) && provides_in(""))
}

fn ratio(numerator: usize, denominator: usize) -> f64 {
    if denominator == 0 {
        0.0
    } else {
        numerator as f64 / denominator as f64
    }
}
