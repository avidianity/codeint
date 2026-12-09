use std::collections::BTreeSet;

use codeint_model::language::WorkspaceError;
use codeint_model::{Manifest, ManifestAnalysis, RepoPath, has_folder_named, path_file_name};

const IGNORED_DIRS: [&str; 4] = ["bin", "obj", "vendor", "third_party"];

pub(crate) struct CsprojProject {
    pub(crate) package_root: String,
    pub(crate) root_namespace: String,
}

pub(crate) fn manifest_paths(repository_paths: &[RepoPath]) -> Vec<String> {
    let mut paths: Vec<String> = repository_paths
        .iter()
        .map(RepoPath::as_str)
        .filter(|path| path.ends_with(".csproj") && !has_folder_named(path, &IGNORED_DIRS))
        .map(str::to_owned)
        .collect();
    paths.sort();
    paths
}

pub(crate) fn analyze_manifests(manifests: &[Manifest]) -> ManifestAnalysis {
    let mut workspace_packages = BTreeSet::new();
    let mut invalid_manifests = Vec::new();
    for manifest in manifests {
        if !manifest.path.ends_with(".csproj") {
            continue;
        }
        match parse_csproj(manifest) {
            Ok(project) => {
                if !project.package_root.is_empty() {
                    workspace_packages.insert(project.package_root);
                }
            }
            Err(error) => invalid_manifests.push(error),
        }
    }
    ManifestAnalysis {
        workspace_packages: workspace_packages.into_iter().collect(),
        invalid_manifests,
        ..codeint_model::empty_manifest_analysis()
    }
}

pub(crate) fn parse_csproj(manifest: &Manifest) -> Result<CsprojProject, WorkspaceError> {
    let body = manifest
        .text
        .strip_prefix('\u{feff}')
        .unwrap_or(&manifest.text);
    if !has_closed_project_element(body) {
        return Err(WorkspaceError {
            path: manifest.path.clone(),
            message: "malformed .csproj XML: missing closed <Project> element".to_owned(),
        });
    }
    let package_root = manifest
        .path
        .rsplit_once('/')
        .map_or_else(String::new, |(dir, _)| dir.to_owned());
    let default_namespace = path_file_name(&manifest.path)
        .strip_suffix(".csproj")
        .unwrap_or_default()
        .to_owned();
    let root_namespace = extract_element_text(body, "RootNamespace")
        .filter(|value| !value.is_empty())
        .unwrap_or(default_namespace);
    Ok(CsprojProject {
        package_root,
        root_namespace,
    })
}

fn has_closed_project_element(body: &str) -> bool {
    let Some(open_idx) = body.find("<Project") else {
        return false;
    };
    let after_open = &body[open_idx..];
    if after_open.contains("</Project>") {
        return true;
    }
    after_open
        .find('>')
        .is_some_and(|gt| gt > 0 && after_open.as_bytes()[gt - 1] == b'/')
}

fn extract_element_text(body: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = body.find(&open)? + open.len();
    let rest = &body[start..];
    let end = rest.find(&close)?;
    Some(rest[..end].trim().to_owned())
}
