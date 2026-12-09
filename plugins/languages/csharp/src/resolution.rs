use codeint_model::language::{ImportRequest, Resolution};
use codeint_model::{Manifest, PackageFrameworkProfiles, RepoPath};

use crate::manifests::{CsprojProject, parse_csproj};
use crate::source_set;

const BUILTIN_ROOTS: [&str; 4] = [
    "System",
    "Microsoft.CSharp",
    "Microsoft.VisualBasic",
    "Microsoft.Win32",
];

pub(crate) fn resolve_imports(
    repository_paths: &[RepoPath],
    manifests: &[Manifest],
    requests: &[ImportRequest],
    _package_profiles: &[PackageFrameworkProfiles],
) -> Vec<Resolution> {
    let projects: Vec<CsprojProject> = manifests
        .iter()
        .filter(|manifest| manifest.path.ends_with(".csproj"))
        .filter_map(|manifest| parse_csproj(manifest).ok())
        .collect();
    let production_cs: Vec<&str> = repository_paths
        .iter()
        .map(RepoPath::as_str)
        .filter(|path| path.ends_with(".cs") && !source_set::is_non_production_path(path))
        .collect();

    requests
        .iter()
        .map(|request| resolve_one(request, &projects, &production_cs))
        .collect()
}

fn resolve_one(
    request: &ImportRequest,
    projects: &[CsprojProject],
    production_cs: &[&str],
) -> Resolution {
    let specifier = request.specifier.trim();
    if specifier.is_empty() {
        return Resolution::Unresolved("empty using directive".to_owned());
    }
    if let Some(target_dir) = local_namespace_folder(&request.importer, specifier, projects) {
        let mut targets: Vec<String> = production_cs
            .iter()
            .copied()
            .filter(|&path| path != request.importer && folder_of(path) == target_dir)
            .map(str::to_owned)
            .collect();
        targets.sort();
        return if targets.is_empty() {
            Resolution::Unresolved(format!(
                "no Production C# files match local namespace {specifier:?}"
            ))
        } else {
            Resolution::Resolved(targets)
        };
    }
    if is_builtin_namespace(specifier) {
        return Resolution::Builtin;
    }
    let root = specifier.split('.').next().unwrap_or(specifier);
    Resolution::External(root.to_owned())
}

fn local_namespace_folder(
    importer: &str,
    specifier: &str,
    projects: &[CsprojProject],
) -> Option<String> {
    let project = projects
        .iter()
        .filter(|proj| {
            proj.package_root.is_empty()
                || importer
                    .strip_prefix(&proj.package_root)
                    .is_some_and(|rest| rest.starts_with('/'))
        })
        .max_by_key(|proj| proj.package_root.len())?;
    let relative = match_local_namespace(specifier, &project.root_namespace)?;
    Some(match (project.package_root.as_str(), relative.as_str()) {
        ("", "") => String::new(),
        ("", sub) => sub.to_owned(),
        (root, "") => root.to_owned(),
        (root, sub) => format!("{root}/{sub}"),
    })
}

fn match_local_namespace(specifier: &str, root_namespace: &str) -> Option<String> {
    if root_namespace.is_empty() {
        return None;
    }
    if specifier == root_namespace {
        return Some(String::new());
    }
    specifier
        .strip_prefix(root_namespace)
        .and_then(|rest| rest.strip_prefix('.'))
        .map(|rest| rest.replace('.', "/"))
}

fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

fn is_builtin_namespace(specifier: &str) -> bool {
    BUILTIN_ROOTS.iter().any(|root| {
        specifier == *root
            || specifier
                .strip_prefix(root)
                .is_some_and(|rest| rest.starts_with('.'))
    })
}
