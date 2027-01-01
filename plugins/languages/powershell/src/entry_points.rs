#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use codeint_model::{Manifest, RepoPath, path_file_name};

use crate::manifest::{has_ignored_folder, parse_workspace};
use crate::resolution::WorkspaceIndex;
use crate::source_set;

const INTERNAL_MODULE_DIRS: &[&str] = &[
    "private", "internal", "lib", "helpers", "classes", "build", "dist", "out",
];

pub(crate) fn discover(repository_paths: &[RepoPath], manifests: &[Manifest]) -> Vec<String> {
    let index = WorkspaceIndex::build(repository_paths, manifests);
    let parsed = parse_workspace(manifests);
    let mut entries = BTreeSet::new();
    let mut manifested_roots = BTreeSet::new();

    for module in &parsed.modules {
        manifested_roots.insert(module.package_root.to_ascii_lowercase());
        for entry in index.resolve_module_entry_files(module) {
            entries.insert(entry);
        }
    }

    for repo_path in repository_paths {
        let path = repo_path.as_str();
        if !is_eligible_standalone_psm1(path) {
            continue;
        }
        if is_covered_by_manifested_root(path, &manifested_roots) {
            continue;
        }
        entries.insert(path.to_owned());
    }

    entries.into_iter().collect()
}

fn is_eligible_standalone_psm1(path: &str) -> bool {
    let file_name = path_file_name(path);
    let is_psm1 = matches!(
        file_name.rsplit_once('.'),
        Some((stem, ext)) if !stem.is_empty() && ext.eq_ignore_ascii_case("psm1")
    );
    is_psm1
        && !has_ignored_folder(path)
        && !source_set::is_non_production_path(path)
        && !source_set::is_tooling_file(path)
        && !has_internal_module_dir(path)
}

fn has_internal_module_dir(path: &str) -> bool {
    let Some((folders, _)) = path.rsplit_once('/') else {
        return false;
    };
    folders.split('/').any(|segment| {
        INTERNAL_MODULE_DIRS
            .iter()
            .any(|dir| segment.eq_ignore_ascii_case(dir))
    })
}

fn is_covered_by_manifested_root(path: &str, manifested_roots: &BTreeSet<String>) -> bool {
    let lower_path = path.to_ascii_lowercase();
    for root in manifested_roots {
        if root.is_empty() {
            return true;
        }
        if lower_path.len() > root.len()
            && lower_path.as_bytes()[root.len()] == b'/'
            && &lower_path[..root.len()] == root.as_str()
        {
            return true;
        }
    }
    false
}
