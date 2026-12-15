use std::collections::{BTreeSet, HashSet};

use codeint_model::language::{
    ImportRequest, Manifest, ManifestAnalysis, PackageFrameworkProfiles, Resolution, WorkspaceError,
};
use codeint_model::scan::{find_manifests, normalize_relative_path};
use codeint_model::{RepoPath, path_file_name};
use serde_json::Value;

const STYLE_EXTENSIONS: &[&str] = &["scss", "css", "less"];
const ENTRY_STEMS: &[&str] = &[
    "index",
    "main",
    "app",
    "style",
    "styles",
    "global",
    "globals",
    "application",
];

pub(crate) fn manifest_paths(repository_paths: &[RepoPath]) -> Vec<String> {
    find_manifests(repository_paths, "package.json")
}

pub(crate) fn analyze_manifests(manifests: &[Manifest]) -> ManifestAnalysis {
    let mut invalid_manifests = Vec::new();
    for manifest in manifests {
        match serde_json::from_str::<Value>(&manifest.text) {
            Ok(Value::Object(_)) => {}
            Ok(_) => invalid_manifests.push(WorkspaceError {
                path: manifest.path.clone(),
                message: "package.json root must be a JSON object".to_owned(),
            }),
            Err(error) => invalid_manifests.push(WorkspaceError {
                path: manifest.path.clone(),
                message: error.to_string(),
            }),
        }
    }
    ManifestAnalysis {
        workspace_packages: Vec::new(),
        invalid_manifests,
        declared_dependencies: Vec::new(),
        dependency_manifests: Vec::new(),
        manifest_used_dependencies: Vec::new(),
        root_dependency_inheritance: Vec::new(),
    }
}

pub(crate) fn resolve_imports(
    repository_paths: &[RepoPath],
    _manifests: &[Manifest],
    requests: &[ImportRequest],
    _package_profiles: &[PackageFrameworkProfiles],
) -> Vec<Resolution> {
    let repo_set: HashSet<&str> = repository_paths.iter().map(RepoPath::as_str).collect();
    requests
        .iter()
        .map(|request| resolve_single(&request.importer, &request.specifier, &repo_set))
        .collect()
}

pub(crate) fn entry_points(repository_paths: &[RepoPath], manifests: &[Manifest]) -> Vec<String> {
    let repo_set: HashSet<&str> = repository_paths.iter().map(RepoPath::as_str).collect();
    let mut entries = BTreeSet::new();
    for path in repository_paths {
        if !is_stylesheet_path(path.as_str()) {
            continue;
        }
        let file_name = path_file_name(path.as_str());
        if file_name.starts_with('_') {
            continue;
        }
        let stem = file_name
            .rsplit_once('.')
            .map_or(file_name, |(stem, _)| stem);
        if ENTRY_STEMS
            .iter()
            .any(|candidate| stem.eq_ignore_ascii_case(candidate))
        {
            entries.insert(path.as_str().to_owned());
        }
    }
    for manifest in manifests {
        let Ok(Value::Object(map)) = serde_json::from_str::<Value>(&manifest.text) else {
            continue;
        };
        let base_dir = parent_dir(&manifest.path);
        for key in ["style", "sass", "main"] {
            if let Some(target) = map.get(key).and_then(Value::as_str)
                && let Some(resolved) = resolve_local_candidates(base_dir, target, &repo_set)
            {
                entries.insert(resolved);
            }
        }
    }
    entries.into_iter().collect()
}

fn resolve_single(importer: &str, raw_specifier: &str, repo_set: &HashSet<&str>) -> Resolution {
    let specifier = raw_specifier.trim();
    if let Some(resolution) = classify_non_local(specifier, repo_set) {
        return resolution;
    }
    let clean = strip_query_and_fragment(specifier);
    if clean.starts_with('/') {
        return resolve_rooted(clean, specifier, repo_set);
    }
    let base_dir = parent_dir(importer);
    if let Some(found) = resolve_local_candidates(base_dir, clean, repo_set) {
        return Resolution::Resolved(vec![found]);
    }
    if clean.starts_with("./") || clean.starts_with("../") {
        return unresolved_stylesheet(specifier);
    }
    if let Some(found) = resolve_local_candidates("", clean, repo_set) {
        return Resolution::Resolved(vec![found]);
    }
    if looks_like_external_package(clean)
        && let Some(package) = extract_package_name(clean)
    {
        return Resolution::External(package);
    }
    unresolved_stylesheet(specifier)
}

fn classify_non_local(specifier: &str, repo_set: &HashSet<&str>) -> Option<Resolution> {
    if specifier.is_empty() {
        return Some(Resolution::Unresolved(
            "empty stylesheet import specifier".to_owned(),
        ));
    }
    if specifier.starts_with("sass:") {
        return Some(Resolution::Builtin);
    }
    if is_remote_url(specifier) {
        return Some(Resolution::External(specifier.to_owned()));
    }
    let tilde_rest = specifier.strip_prefix('~')?;
    let clean = strip_query_and_fragment(tilde_rest).trim_start_matches('/');
    if clean.is_empty() {
        return Some(unresolved_stylesheet(specifier));
    }
    if tilde_rest.starts_with('/')
        && let Some(found) = resolve_local_candidates("", clean, repo_set)
    {
        return Some(Resolution::Resolved(vec![found]));
    }
    Some(match extract_package_name(clean) {
        Some(package) => Resolution::External(package),
        None => unresolved_stylesheet(specifier),
    })
}

fn resolve_rooted(clean: &str, specifier: &str, repo_set: &HashSet<&str>) -> Resolution {
    let rooted = clean.trim_start_matches('/');
    match resolve_local_candidates("", rooted, repo_set) {
        Some(found) => Resolution::Resolved(vec![found]),
        None => unresolved_stylesheet(specifier),
    }
}

fn unresolved_stylesheet(specifier: &str) -> Resolution {
    Resolution::Unresolved(format!("cannot resolve stylesheet import {specifier:?}"))
}

fn resolve_local_candidates(base_dir: &str, rel: &str, repo_set: &HashSet<&str>) -> Option<String> {
    let normalized = normalize_relative_path(base_dir, rel)?;
    if normalized.is_empty() {
        return None;
    }
    if repo_set.contains(normalized.as_str()) {
        return Some(normalized);
    }
    let (dir, leaf) = split_dir_leaf(&normalized);
    try_partial_match(dir, leaf, repo_set)
        .or_else(|| try_extension_candidates(&normalized, dir, leaf, repo_set))
        .or_else(|| try_index_candidates(&normalized, repo_set))
}

fn try_partial_match(dir: &str, leaf: &str, repo_set: &HashSet<&str>) -> Option<String> {
    if leaf.starts_with('_') {
        return None;
    }
    let partial = join_dir_leaf(dir, &format!("_{leaf}"));
    repo_set.contains(partial.as_str()).then_some(partial)
}

fn try_extension_candidates(
    normalized: &str,
    dir: &str,
    leaf: &str,
    repo_set: &HashSet<&str>,
) -> Option<String> {
    let allow_partial = !leaf.starts_with('_');
    for ext in STYLE_EXTENSIONS {
        let with_ext = format!("{normalized}.{ext}");
        if repo_set.contains(with_ext.as_str()) {
            return Some(with_ext);
        }
        if allow_partial {
            let partial_ext = join_dir_leaf(dir, &format!("_{leaf}.{ext}"));
            if repo_set.contains(partial_ext.as_str()) {
                return Some(partial_ext);
            }
        }
    }
    None
}

const INDEX_CANDIDATES: &[&str] = &[
    "_index.scss",
    "index.scss",
    "index.css",
    "_index.less",
    "index.less",
];

fn try_index_candidates(normalized: &str, repo_set: &HashSet<&str>) -> Option<String> {
    for index_name in INDEX_CANDIDATES {
        let index_path = format!("{normalized}/{index_name}");
        if repo_set.contains(index_path.as_str()) {
            return Some(index_path);
        }
    }
    None
}

fn is_remote_url(specifier: &str) -> bool {
    specifier.starts_with("http://")
        || specifier.starts_with("https://")
        || specifier.starts_with("//")
        || specifier.starts_with("data:")
}

fn strip_query_and_fragment(specifier: &str) -> &str {
    let end = specifier.find(['?', '#']).unwrap_or(specifier.len());
    &specifier[..end]
}

fn looks_like_external_package(specifier: &str) -> bool {
    if specifier.starts_with('@') {
        return specifier.contains('/');
    }
    !specifier.is_empty()
        && !specifier.starts_with('.')
        && !specifier.starts_with('/')
        && specifier
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_alphanumeric())
}

fn extract_package_name(specifier: &str) -> Option<String> {
    let mut parts = specifier.split('/');
    match (parts.next(), parts.next()) {
        (Some(scope), Some(name)) if scope.starts_with('@') => {
            (scope.len() > 1 && !name.is_empty()).then(|| format!("{scope}/{name}"))
        }
        (Some(scope), None) if scope.starts_with('@') => None,
        (Some(name), _) if !name.is_empty() => Some(name.to_owned()),
        _ => None,
    }
}

fn parent_dir(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

fn split_dir_leaf(path: &str) -> (&str, &str) {
    path.rsplit_once('/').unwrap_or(("", path))
}

fn join_dir_leaf(dir: &str, leaf: &str) -> String {
    if dir.is_empty() {
        leaf.to_owned()
    } else {
        format!("{dir}/{leaf}")
    }
}

fn is_stylesheet_path(path: &str) -> bool {
    matches!(
        path_file_name(path).rsplit_once('.'),
        Some((stem, "css" | "scss" | "less")) if !stem.is_empty()
    )
}
