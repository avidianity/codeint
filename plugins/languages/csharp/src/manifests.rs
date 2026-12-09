use std::collections::{BTreeMap, BTreeSet};

use codeint_model::frameworks::strip_package_root;
use codeint_model::language::{DeclaredDep, DepKind, DependencyManifestOwner, WorkspaceError};
use codeint_model::{Manifest, ManifestAnalysis, RepoPath, path_file_name};

mod csproj;
mod sln;
mod xml;

pub(crate) use csproj::CsprojProject;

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
    let mut build_props = Vec::new();
    let mut raw_csprojs = Vec::new();
    let mut central_package_names = Vec::new();
    let mut invalid_manifests = Vec::new();
    let mut seen_invalid = BTreeSet::new();

    for manifest in manifests {
        if has_ignored_folder(&manifest.path) {
            continue;
        }
        let Some(kind) = classify_manifest(&manifest.path) else {
            continue;
        };
        match kind {
            ManifestKind::Csproj => {
                match csproj::parse_project_xml(&manifest.path, &manifest.text, ".csproj") {
                    Ok(fragment) => raw_csprojs.push((manifest.path.as_str(), fragment)),
                    Err(error) => push_invalid(&mut invalid_manifests, &mut seen_invalid, error),
                }
            }
            ManifestKind::BuildProps => match csproj::parse_project_xml(
                &manifest.path,
                &manifest.text,
                "Directory.Build.props",
            ) {
                Ok(fragment) => build_props.push(fragment),
                Err(error) => push_invalid(&mut invalid_manifests, &mut seen_invalid, error),
            },
            ManifestKind::PackagesProps => {
                match csproj::parse_packages_props(&manifest.path, &manifest.text) {
                    Ok(names) => central_package_names.extend(names),
                    Err(error) => push_invalid(&mut invalid_manifests, &mut seen_invalid, error),
                }
            }
            ManifestKind::Sln => {
                if let Err(error) = sln::validate_sln(&manifest.path, &manifest.text) {
                    push_invalid(&mut invalid_manifests, &mut seen_invalid, error);
                }
            }
            ManifestKind::Slnx => {
                if let Err(error) = sln::validate_slnx(&manifest.path, &manifest.text) {
                    push_invalid(&mut invalid_manifests, &mut seen_invalid, error);
                }
            }
        }
    }

    build_props.sort_by(|left, right| {
        left.dir
            .len()
            .cmp(&right.dir.len())
            .then_with(|| left.dir.cmp(&right.dir))
    });
    raw_csprojs.sort_by(|left, right| left.0.cmp(right.0));

    let projects = raw_csprojs
        .iter()
        .map(|(path, fragment)| {
            let ancestors: Vec<&csproj::MsbuildFragment> = build_props
                .iter()
                .filter(|props| is_ancestor_dir(&props.dir, &fragment.dir))
                .collect();
            csproj::build_csproj_project(path, fragment, &ancestors)
        })
        .collect();

    WorkspaceManifests {
        projects,
        central_package_names,
        invalid_manifests,
    }
}

pub(crate) fn parse_package_projects(
    package_root: &str,
    manifests: &[Manifest],
) -> Vec<CsprojProject> {
    let mut local_build_props = Vec::new();
    let mut raw_csprojs = Vec::new();

    for manifest in manifests {
        if has_ignored_folder(&manifest.path) {
            continue;
        }
        let Some(rel) = strip_package_root(package_root, &manifest.path) else {
            continue;
        };
        if rel.contains('/') {
            continue;
        }
        match classify_manifest(&manifest.path) {
            Some(ManifestKind::Csproj) => {
                if let Ok(fragment) =
                    csproj::parse_project_xml(&manifest.path, &manifest.text, ".csproj")
                {
                    raw_csprojs.push((manifest.path.as_str(), fragment));
                }
            }
            Some(ManifestKind::BuildProps) => {
                if let Ok(fragment) = csproj::parse_project_xml(
                    &manifest.path,
                    &manifest.text,
                    "Directory.Build.props",
                ) {
                    local_build_props.push(fragment);
                }
            }
            _ => {}
        }
    }

    raw_csprojs.sort_by(|left, right| left.0.cmp(right.0));
    let prop_refs: Vec<&csproj::MsbuildFragment> = local_build_props.iter().collect();
    raw_csprojs
        .iter()
        .map(|(path, fragment)| csproj::build_csproj_project(path, fragment, &prop_refs))
        .collect()
}

pub(crate) fn owning_project_index(path: &str, projects: &[CsprojProject]) -> Option<usize> {
    projects
        .iter()
        .enumerate()
        .filter(|(_, project)| path_in_dir(path, &project.package_root))
        .max_by_key(|(_, project)| project.package_root.len())
        .map(|(index, _)| index)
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
