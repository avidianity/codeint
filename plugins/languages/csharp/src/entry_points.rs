use codeint_model::{Manifest, RepoPath, path_file_name};

use crate::source_set;

pub(crate) fn discover(repository_paths: &[RepoPath], _manifests: &[Manifest]) -> Vec<String> {
    let mut entries: Vec<String> = repository_paths
        .iter()
        .map(RepoPath::as_str)
        .filter(|path| {
            path_file_name(path) == "Program.cs" && !source_set::is_non_production_path(path)
        })
        .map(str::to_owned)
        .collect();
    entries.sort();
    entries
}
