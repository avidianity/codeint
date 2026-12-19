use std::collections::{BTreeMap, BTreeSet};

use codeint_model::frameworks::strip_package_root;
use codeint_model::language::{DeclaredDep, DepKind, DependencyManifestOwner, WorkspaceError};
use codeint_model::{
    CatalogOverrideFacts, DependencyOverride, Manifest, ManifestAnalysis, OverrideCheckMode,
    RepoPath, path_file_name,
};

mod csproj;
mod sln;
mod xml;

pub(crate) use csproj::{
    CsprojProject, PackageRef, exports_compile_assets, is_optional_package_ref,
};

const IGNORED_DIRS: [&str; 6] = [
    "bin",
    "obj",
    "vendor",
    "third_party",
    "node_modules",
    ".git",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum ManifestKind {
    Csproj,
    Sln,
    Slnx,
    BuildProps,
    PackagesProps,
}

pub(crate) struct WorkspaceManifests {
    pub(crate) projects: Vec<CsprojProject>,
    pub(crate) central_package_names: Vec<String>,
    pub(crate) invalid_manifests: Vec<WorkspaceError>,
}

pub(crate) fn manifest_paths(repository_paths: &[RepoPath]) -> Vec<String> {
    let mut paths: Vec<String> = repository_paths
        .iter()
        .map(RepoPath::as_str)
        .filter(|path| !has_ignored_folder(path) && classify_manifest(path).is_some())
        .map(str::to_owned)
        .collect();
    paths.sort();
    paths.dedup();
    paths
}

pub(crate) fn analyze_manifests(manifests: &[Manifest]) -> ManifestAnalysis {
    let parsed = parse_workspace(manifests);
    let mut workspace_packages = BTreeSet::new();
    let mut dependency_manifests = Vec::new();
    let mut deps_by_key: BTreeMap<(String, String), (String, DepKind)> = BTreeMap::new();

    for project in &parsed.projects {
        if !project.package_root.is_empty() {
            workspace_packages.insert(project.package_root.clone());
        }
        dependency_manifests.push(DependencyManifestOwner {
            package_root: project.package_root.clone(),
            path: project.manifest_path.clone(),
        });
        for pkg in &project.package_references {
            let trimmed = pkg.name.trim();
            if trimmed.is_empty() {
                continue;
            }
            let kind = csproj::classify_package_ref(pkg, project.is_test_project);
            let key = (project.package_root.clone(), trimmed.to_ascii_lowercase());
            deps_by_key
                .entry(key)
                .and_modify(|(_, existing_kind)| {
                    if dep_kind_rank(kind) < dep_kind_rank(*existing_kind) {
                        *existing_kind = kind;
                    }
                })
                .or_insert_with(|| (trimmed.to_owned(), kind));
        }
    }

    dependency_manifests.sort_by(|left, right| {
        left.package_root
            .cmp(&right.package_root)
            .then_with(|| left.path.cmp(&right.path))
    });
    dependency_manifests.dedup();

    let mut declared_dependencies: Vec<DeclaredDep> = deps_by_key
        .into_iter()
        .map(|((package_root, _), (name, kind))| DeclaredDep {
            package_root,
            name,
            kind,
        })
        .collect();
    declared_dependencies.sort_by(|left, right| {
        left.package_root
            .cmp(&right.package_root)
            .then_with(|| dep_kind_rank(left.kind).cmp(&dep_kind_rank(right.kind)))
            .then_with(|| left.name.cmp(&right.name))
    });

    ManifestAnalysis {
        workspace_packages: workspace_packages.into_iter().collect(),
        invalid_manifests: parsed.invalid_manifests,
        dependency_manifests,
        declared_dependencies,
        manifest_used_dependencies: Vec::new(),
        root_dependency_inheritance: Vec::new(),
    }
}

pub(crate) fn parse_workspace(manifests: &[Manifest]) -> WorkspaceManifests {
    let mut acc = WorkspaceAccumulator::default();
    for manifest in manifests {
        acc.ingest(manifest);
    }
    acc.finish()
}

pub struct CSharpProjectOwnership {
    projects: Vec<CsprojProject>,
}

impl CSharpProjectOwnership {
    pub(crate) fn from_manifests(manifests: &[Manifest]) -> Self {
        Self {
            projects: parse_workspace(manifests).projects,
        }
    }

    pub fn inherited_dependency_sources(&self) -> BTreeMap<String, BTreeMap<String, String>> {
        let reachable = crate::resolution::compute_reachable_projects(&self.projects);
        let mut sources = BTreeMap::new();
        for (project, targets) in self.projects.iter().zip(reachable) {
            for target in targets.into_iter().skip(1) {
                let provider = &self.projects[target];
                for package in &provider.package_references {
                    if exports_compile_assets(package) {
                        sources
                            .entry(project.package_root.clone())
                            .or_insert_with(BTreeMap::new)
                            .entry(package.name.clone())
                            .or_insert_with(|| provider.package_root.clone());
                    }
                }
            }
        }
        sources
    }

    pub fn is_test_project_file(&self, path: &str) -> bool {
        owning_project_index(path, &self.projects, false)
            .is_some_and(|idx| self.projects[idx].is_test_project)
    }

    pub fn owning_package_root(&self, path: &str, prefer_test: bool) -> Option<&str> {
        owning_project_index(path, &self.projects, prefer_test)
            .map(|idx| self.projects[idx].package_root.as_str())
    }
}

impl codeint_model::ProjectOwnership for CSharpProjectOwnership {
    fn supports_structural_rules(&self) -> bool {
        true
    }

    fn structural_violations(
        &self,
        file: &codeint_model::SourceFile,
        rules: &[codeint_model::StructuralRule],
    ) -> Vec<codeint_model::StructuralViolation> {
        crate::structural::evaluate(file, rules, &self.projects)
    }

    fn owning_package_root(&self, path: &str, prefer_test: bool) -> Option<&str> {
        CSharpProjectOwnership::owning_package_root(self, path, prefer_test)
    }

    fn is_test_project_file(&self, path: &str) -> bool {
        CSharpProjectOwnership::is_test_project_file(self, path)
    }

    fn inherited_dependency_sources(&self) -> BTreeMap<String, BTreeMap<String, String>> {
        CSharpProjectOwnership::inherited_dependency_sources(self)
    }
}

pub(crate) fn is_ancestor_build_props(package_root: &str, manifest_path: &str) -> bool {
    !package_root.is_empty()
        && path_file_name(manifest_path).eq_ignore_ascii_case("Directory.Build.props")
        && path_in_dir(package_root, parent_dir(manifest_path))
}

pub(crate) fn extract_catalog_override_facts(manifests: &[Manifest]) -> CatalogOverrideFacts {
    let mut facts = CatalogOverrideFacts::default();
    let workspace = parse_workspace(manifests);
    for manifest in manifests {
        if has_ignored_folder(&manifest.path)
            || classify_manifest(&manifest.path) != Some(ManifestKind::PackagesProps)
        {
            continue;
        }
        let Ok(package_names) = csproj::parse_packages_props(&manifest.path, &manifest.text) else {
            continue;
        };
        let Ok(manifest_path) = RepoPath::new(&manifest.path) else {
            continue;
        };
        let props_dir = parent_dir(&manifest.path);
        let referenced: BTreeSet<String> = workspace
            .projects
            .iter()
            .filter(|project| is_ancestor_dir(props_dir, &project.package_root))
            .flat_map(|project| project.package_references.iter())
            .map(|pkg| pkg.name.trim().to_ascii_lowercase())
            .collect();
        for name in package_names {
            let trimmed = name.trim();
            if trimmed.is_empty() {
                continue;
            }
            let used = referenced.contains(&trimmed.to_ascii_lowercase());
            facts.overrides.push(DependencyOverride {
                package_root: props_dir.to_owned(),
                manifest: manifest_path.clone(),
                key: trimmed.to_owned(),
                targets: vec![trimmed.to_owned()],
                scope_roots: Vec::new(),
                check_mode: OverrideCheckMode::ManifestOnly,
                used,
                invalid_reason: None,
            });
        }
    }
    facts.normalize();
    facts
}

#[derive(Default)]
struct WorkspaceAccumulator<'a> {
    build_props: Vec<csproj::MsbuildFragment>,
    raw_csprojs: Vec<(&'a str, csproj::MsbuildFragment)>,
    central_package_names: Vec<String>,
    invalid_manifests: Vec<WorkspaceError>,
    seen_invalid: BTreeSet<String>,
}

impl<'a> WorkspaceAccumulator<'a> {
    fn ingest(&mut self, manifest: &'a Manifest) {
        if has_ignored_folder(&manifest.path) {
            return;
        }
        let Some(kind) = classify_manifest(&manifest.path) else {
            return;
        };
        let path = manifest.path.as_str();
        let text = manifest.text.as_str();
        let error = match kind {
            ManifestKind::Csproj => csproj::parse_project_xml(path, text, ".csproj")
                .map(|fragment| self.raw_csprojs.push((path, fragment)))
                .err(),
            ManifestKind::BuildProps => {
                csproj::parse_project_xml(path, text, "Directory.Build.props")
                    .map(|fragment| self.build_props.push(fragment))
                    .err()
            }
            ManifestKind::PackagesProps => csproj::parse_packages_props(path, text)
                .map(|names| self.central_package_names.extend(names))
                .err(),
            ManifestKind::Sln => sln::validate_sln(path, text).err(),
            ManifestKind::Slnx => sln::validate_slnx(path, text).err(),
        };
        if let Some(error) = error {
            push_invalid(&mut self.invalid_manifests, &mut self.seen_invalid, error);
        }
    }

    fn finish(mut self) -> WorkspaceManifests {
        sort_build_props(&mut self.build_props);
        self.raw_csprojs.sort_by(|left, right| left.0.cmp(right.0));

        let projects = self
            .raw_csprojs
            .iter()
            .map(|(path, fragment)| {
                let ancestors: Vec<&csproj::MsbuildFragment> = self
                    .build_props
                    .iter()
                    .filter(|props| is_ancestor_dir(&props.dir, &fragment.dir))
                    .collect();
                csproj::build_csproj_project(path, fragment, &ancestors)
            })
            .collect();

        WorkspaceManifests {
            projects,
            central_package_names: self.central_package_names,
            invalid_manifests: self.invalid_manifests,
        }
    }
}

pub(crate) fn parse_package_projects(
    package_root: &str,
    manifests: &[Manifest],
) -> Vec<CsprojProject> {
    let mut build_props = Vec::new();
    let mut raw_csprojs = Vec::new();

    for manifest in manifests {
        if has_ignored_folder(&manifest.path) {
            continue;
        }
        match classify_manifest(&manifest.path) {
            Some(ManifestKind::Csproj) => {
                if let Some(rel) = strip_package_root(package_root, &manifest.path)
                    && !rel.contains('/')
                    && let Ok(fragment) =
                        csproj::parse_project_xml(&manifest.path, &manifest.text, ".csproj")
                {
                    raw_csprojs.push((manifest.path.as_str(), fragment));
                }
            }
            Some(ManifestKind::BuildProps) => {
                if is_ancestor_dir(parent_dir(&manifest.path), package_root)
                    && let Ok(fragment) = csproj::parse_project_xml(
                        &manifest.path,
                        &manifest.text,
                        "Directory.Build.props",
                    )
                {
                    build_props.push(fragment);
                }
            }
            _ => {}
        }
    }

    sort_build_props(&mut build_props);
    raw_csprojs.sort_by(|left, right| left.0.cmp(right.0));
    let prop_refs: Vec<&csproj::MsbuildFragment> = build_props.iter().collect();
    raw_csprojs
        .iter()
        .map(|(path, fragment)| csproj::build_csproj_project(path, fragment, &prop_refs))
        .collect()
}

fn sort_build_props(props: &mut [csproj::MsbuildFragment]) {
    props.sort_by(|left, right| {
        left.dir
            .len()
            .cmp(&right.dir.len())
            .then_with(|| left.dir.cmp(&right.dir))
    });
}

pub(crate) fn owning_project_index(
    path: &str,
    projects: &[CsprojProject],
    prefer_test: bool,
) -> Option<usize> {
    projects
        .iter()
        .enumerate()
        .filter_map(|(index, project)| Some((ownership_key(path, project, prefer_test)?, index)))
        .max()
        .map(|(_, index)| index)
}

pub(crate) fn owning_project_indices(
    path: &str,
    projects: &[CsprojProject],
    prefer_test: bool,
) -> Vec<usize> {
    let Some(best_key) = best_ownership_key(path, projects, prefer_test) else {
        return Vec::new();
    };
    projects
        .iter()
        .enumerate()
        .filter(|(_, project)| ownership_key(path, project, prefer_test) == Some(best_key))
        .map(|(index, _)| index)
        .collect()
}

pub(crate) fn project_owns_file(
    path: &str,
    projects: &[CsprojProject],
    project_idx: usize,
    prefer_test: bool,
) -> bool {
    let Some(key) = projects
        .get(project_idx)
        .and_then(|project| ownership_key(path, project, prefer_test))
    else {
        return false;
    };
    best_ownership_key(path, projects, prefer_test) == Some(key)
}

fn best_ownership_key(
    path: &str,
    projects: &[CsprojProject],
    prefer_test: bool,
) -> Option<(bool, usize, bool)> {
    projects
        .iter()
        .filter_map(|project| ownership_key(path, project, prefer_test))
        .max()
}

fn ownership_key(
    path: &str,
    project: &CsprojProject,
    prefer_test: bool,
) -> Option<(bool, usize, bool)> {
    let compiles = project.compiles_file(path);
    (compiles || path_in_dir(path, &project.package_root)).then_some((
        compiles,
        project.package_root.len(),
        project.is_test_project == prefer_test,
    ))
}

pub(crate) fn path_in_dir(path: &str, dir: &str) -> bool {
    if dir.is_empty() {
        return true;
    }
    path.len() > dir.len()
        && path.as_bytes()[dir.len()] == b'/'
        && path[..dir.len()].eq_ignore_ascii_case(dir)
}

pub(crate) fn parent_dir(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

pub(crate) fn starts_with_ascii_ignore_case(value: &str, prefix: &str) -> bool {
    value
        .as_bytes()
        .get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix.as_bytes()))
}

pub(crate) fn ends_with_ascii_ignore_case(value: &str, suffix: &str) -> bool {
    value
        .len()
        .checked_sub(suffix.len())
        .and_then(|start| value.get(start..))
        .is_some_and(|tail| tail.eq_ignore_ascii_case(suffix))
}

fn classify_manifest(path: &str) -> Option<ManifestKind> {
    let file_name = path_file_name(path);
    if file_name.eq_ignore_ascii_case("Directory.Build.props") {
        return Some(ManifestKind::BuildProps);
    }
    if file_name.eq_ignore_ascii_case("Directory.Packages.props") {
        return Some(ManifestKind::PackagesProps);
    }
    if file_name.len() > ".csproj".len() && ends_with_ascii_ignore_case(file_name, ".csproj") {
        return Some(ManifestKind::Csproj);
    }
    if file_name.len() > ".slnx".len() && ends_with_ascii_ignore_case(file_name, ".slnx") {
        return Some(ManifestKind::Slnx);
    }
    if file_name.len() > ".sln".len() && ends_with_ascii_ignore_case(file_name, ".sln") {
        return Some(ManifestKind::Sln);
    }
    None
}

fn has_ignored_folder(path: &str) -> bool {
    let Some((folders, _)) = path.rsplit_once('/') else {
        return false;
    };
    folders.split('/').any(|segment| {
        IGNORED_DIRS
            .iter()
            .any(|ignored| segment.eq_ignore_ascii_case(ignored))
    })
}

fn is_ancestor_dir(ancestor: &str, child: &str) -> bool {
    if ancestor.is_empty() {
        return true;
    }
    child.eq_ignore_ascii_case(ancestor) || path_in_dir(child, ancestor)
}

fn dep_kind_rank(kind: DepKind) -> u8 {
    match kind {
        DepKind::Runtime => 0,
        DepKind::Dev => 1,
        DepKind::Optional => 2,
    }
}

fn push_invalid(out: &mut Vec<WorkspaceError>, seen: &mut BTreeSet<String>, error: WorkspaceError) {
    if seen.insert(error.path.clone()) {
        out.push(error);
    }
}
