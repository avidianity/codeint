#[cfg(test)]
mod tests;

use std::collections::{BTreeSet, HashMap};

use codeint_model::language::{ImportRequest, Resolution};
use codeint_model::scan::normalize_relative_path;
use codeint_model::{
    Manifest, PackageFrameworkProfiles, RepoPath, is_valid_external_package_name, path_file_name,
};

use crate::manifest::{
    Psd1Manifest, has_ignored_folder, is_builtin_module, is_psd1_path, looks_like_file_path,
    parent_dir, parse_workspace,
};
use crate::source_set;

pub(crate) fn resolve_imports(
    repository_paths: &[RepoPath],
    manifests: &[Manifest],
    requests: &[ImportRequest],
    _package_profiles: &[PackageFrameworkProfiles],
) -> Vec<Resolution> {
    let index = WorkspaceIndex::build(repository_paths, manifests);
    requests
        .iter()
        .map(|request| index.resolve_one(request))
        .collect()
}

pub(crate) struct WorkspaceIndex {
    exact_paths: BTreeSet<String>,
    paths_ci: HashMap<String, String>,
    modules: Vec<Psd1Manifest>,
    module_by_manifest_ci: HashMap<String, usize>,
    module_by_name_ci: HashMap<String, Vec<usize>>,
    psm1_by_stem_ci: HashMap<String, Vec<String>>,
}

impl WorkspaceIndex {
    pub(crate) fn build(repository_paths: &[RepoPath], manifests: &[Manifest]) -> Self {
        let mut exact_paths = BTreeSet::new();
        let mut paths_ci = HashMap::new();
        let mut psm1_by_stem_ci: HashMap<String, Vec<String>> = HashMap::new();

        for repo_path in repository_paths {
            let path = repo_path.as_str();
            exact_paths.insert(path.to_owned());
            paths_ci
                .entry(path.to_ascii_lowercase())
                .or_insert_with(|| path.to_owned());
            if !has_ignored_folder(path)
                && !source_set::is_non_production_path(path)
                && let Some(stem) = psm1_stem(path)
            {
                psm1_by_stem_ci
                    .entry(stem.to_ascii_lowercase())
                    .or_default()
                    .push(path.to_owned());
            }
        }
        for files in psm1_by_stem_ci.values_mut() {
            files.sort();
            files.dedup();
        }

        let parsed = parse_workspace(manifests);
        let mut module_by_manifest_ci = HashMap::new();
        let mut module_by_name_ci: HashMap<String, Vec<usize>> = HashMap::new();
        for (idx, module) in parsed.modules.iter().enumerate() {
            module_by_manifest_ci.insert(module.manifest_path.to_ascii_lowercase(), idx);
            module_by_name_ci
                .entry(module.module_name.to_ascii_lowercase())
                .or_default()
                .push(idx);
        }

        Self {
            exact_paths,
            paths_ci,
            modules: parsed.modules,
            module_by_manifest_ci,
            module_by_name_ci,
            psm1_by_stem_ci,
        }
    }

    pub(crate) fn resolve_one(&self, request: &ImportRequest) -> Resolution {
        let specifier = request.specifier.trim();
        if specifier.is_empty() {
            return Resolution::Unresolved("empty PowerShell import specifier".to_owned());
        }
        if let Some(glob_body) = specifier.strip_prefix("glob:") {
            return self.resolve_glob(&request.importer, glob_body);
        }
        if specifier.starts_with("./")
            || specifier.starts_with("../")
            || looks_like_file_path(specifier)
        {
            return self.resolve_path_specifier(&request.importer, specifier);
        }
        self.resolve_bare_module_name(&request.importer, specifier)
    }

    pub(crate) fn lookup_repo_path(&self, candidate: &str) -> Option<String> {
        if self.exact_paths.contains(candidate) {
            return Some(candidate.to_owned());
        }
        self.paths_ci.get(&candidate.to_ascii_lowercase()).cloned()
    }

    pub(crate) fn resolve_module_entry_files(&self, module: &Psd1Manifest) -> Vec<String> {
        let mut targets = BTreeSet::new();
        if let Some(root_mod) = &module.root_module
            && let Some(resolved) =
                self.resolve_manifest_member_path(&module.package_root, root_mod)
        {
            targets.insert(resolved);
        }
        for nested in &module.nested_modules {
            if let Some(resolved) =
                self.resolve_manifest_member_path(&module.package_root, &nested.name)
            {
                targets.insert(resolved);
            }
        }
        for script in &module.scripts_to_process {
            if let Some(resolved) = self.resolve_manifest_member_path(&module.package_root, script)
            {
                targets.insert(resolved);
            }
        }
        targets.into_iter().collect()
    }

    pub(crate) fn resolve_manifest_member_path(&self, base_dir: &str, raw: &str) -> Option<String> {
        let normalized = raw.trim().replace('\\', "/");
        if normalized.is_empty()
            || normalized.starts_with('/')
            || is_windows_drive_path(&normalized)
        {
            return None;
        }
        let joined = normalize_relative_path(base_dir, &normalized)?;
        if joined.is_empty() {
            return None;
        }
        if let Some(found) = self.lookup_repo_path(&joined)
            && !is_psd1_path(&found)
        {
            return Some(found);
        }
        let leaf = joined.rsplit('/').next().unwrap_or(joined.as_str());
        for candidate in [
            format!("{joined}.psm1"),
            format!("{joined}.ps1"),
            format!("{joined}/{leaf}.psm1"),
            format!("{joined}/{leaf}.ps1"),
        ] {
            if let Some(found) = self.lookup_repo_path(&candidate) {
                return Some(found);
            }
        }
        None
    }

    fn resolve_glob(&self, importer: &str, glob_body: &str) -> Resolution {
        let Some((raw_dir, recursive, suffix)) = parse_glob_body(glob_body) else {
            return Resolution::Builtin;
        };
        let Some(target_dir) = normalize_relative_path(parent_dir(importer), raw_dir) else {
            return Resolution::Builtin;
        };
        let prefix = if target_dir.is_empty() {
            String::new()
        } else {
            format!("{target_dir}/")
        };
        let matched: BTreeSet<String> = self
            .exact_paths
            .iter()
            .filter(|path| matches_glob_candidate(path, importer, &prefix, recursive, &suffix))
            .cloned()
            .collect();
        if matched.is_empty() {
            Resolution::Builtin
        } else {
            Resolution::Resolved(matched.into_iter().collect())
        }
    }

    fn resolve_path_specifier(&self, importer: &str, specifier: &str) -> Resolution {
        let normalized = specifier.replace('\\', "/");
        if normalized.starts_with('/') || is_windows_drive_path(&normalized) {
            return Resolution::Unresolved(format!(
                "{specifier:?} is an absolute path, which depends on the machine"
            ));
        }
        let importer_dir = parent_dir(importer);
        let Some(joined) = normalize_relative_path(importer_dir, &normalized) else {
            return Resolution::Unresolved(format!("{specifier:?} leads outside the repository"));
        };
        if let Some(found) = self.lookup_repo_path(&joined) {
            return self.resolve_matched_file(found);
        }
        let leaf = joined.rsplit('/').next().unwrap_or(joined.as_str());
        for candidate in [
            format!("{joined}.psm1"),
            format!("{joined}.ps1"),
            format!("{joined}.psd1"),
            format!("{joined}/{leaf}.psd1"),
            format!("{joined}/{leaf}.psm1"),
            format!("{joined}/{leaf}.ps1"),
        ] {
            if let Some(found) = self.lookup_repo_path(&candidate) {
                return self.resolve_matched_file(found);
            }
        }
        Resolution::Unresolved(format!(
            "no PowerShell file or module matches {specifier:?}"
        ))
    }

    fn resolve_matched_file(&self, found: String) -> Resolution {
        if is_psd1_path(&found)
            && let Some(&module_idx) = self.module_by_manifest_ci.get(&found.to_ascii_lowercase())
        {
            let targets = self.resolve_module_entry_files(&self.modules[module_idx]);
            if !targets.is_empty() {
                return Resolution::Resolved(targets);
            }
        }
        Resolution::Resolved(vec![found])
    }

    fn resolve_bare_module_name(&self, importer: &str, specifier: &str) -> Resolution {
        let lower = specifier.to_ascii_lowercase();
        if let Some(targets) = self.resolve_local_module_targets(&lower) {
            return Resolution::Resolved(targets);
        }
        if let Some(psm1_files) = self.psm1_by_stem_ci.get(&lower)
            && !psm1_files.is_empty()
        {
            return Resolution::Resolved(psm1_files.clone());
        }
        if is_builtin_module(specifier) {
            return Resolution::Builtin;
        }
        if let Some(declared_name) = self.match_declared_dependency_name(importer, &lower) {
            return Resolution::External(declared_name);
        }
        if is_valid_external_package_name(specifier) {
            Resolution::External(specifier.to_owned())
        } else {
            Resolution::Unresolved(format!("invalid PowerShell module specifier {specifier:?}"))
        }
    }

    fn resolve_local_module_targets(&self, lower_name: &str) -> Option<Vec<String>> {
        let module_indices = self.module_by_name_ci.get(lower_name)?;
        let mut targets = BTreeSet::new();
        for &idx in module_indices {
            let entry_files = self.resolve_module_entry_files(&self.modules[idx]);
            if entry_files.is_empty() {
                if let Some(manifest) = self.lookup_repo_path(&self.modules[idx].manifest_path) {
                    targets.insert(manifest);
                }
            } else {
                targets.extend(entry_files);
            }
        }
        (!targets.is_empty()).then(|| targets.into_iter().collect())
    }

    fn match_declared_dependency_name(&self, importer: &str, lower_name: &str) -> Option<String> {
        let mut best_owner: Option<(usize, &Psd1Manifest)> = None;
        for module in &self.modules {
            if path_in_dir(importer, &module.package_root) {
                let depth = module.package_root.len();
                if best_owner.is_none_or(|(best_depth, _)| depth >= best_depth) {
                    best_owner = Some((depth, module));
                }
            }
        }
        if let Some((_, owner)) = best_owner
            && let Some(found) = owner
                .required_modules
                .iter()
                .find(|req| req.name.eq_ignore_ascii_case(lower_name))
        {
            return Some(found.name.clone());
        }
        for module in &self.modules {
            if let Some(found) = module
                .required_modules
                .iter()
                .find(|req| req.name.eq_ignore_ascii_case(lower_name))
            {
                return Some(found.name.clone());
            }
        }
        None
    }
}

fn parse_glob_body(glob_body: &str) -> Option<(&str, bool, String)> {
    if let Some((dir, ext)) = glob_body.split_once("/**/*.") {
        return Some((dir, true, format!(".{ext}")));
    }
    let (dir, ext) = glob_body.split_once("/*.")?;
    Some((dir, false, format!(".{ext}")))
}

fn matches_glob_candidate(
    path: &str,
    importer: &str,
    prefix: &str,
    recursive: bool,
    suffix: &str,
) -> bool {
    if path == importer || has_ignored_folder(path) || source_set::is_non_production_path(path) {
        return false;
    }
    let Some(rest) = strip_prefix_ci(path, prefix) else {
        return false;
    };
    (recursive || !rest.contains('/')) && ends_with_ci(rest, suffix)
}

fn psm1_stem(path: &str) -> Option<&str> {
    let file_name = path_file_name(path);
    let (stem, ext) = file_name.rsplit_once('.')?;
    (!stem.is_empty() && ext.eq_ignore_ascii_case("psm1")).then_some(stem)
}

fn path_in_dir(path: &str, dir: &str) -> bool {
    if dir.is_empty() {
        return true;
    }
    let dir_bytes = dir.as_bytes();
    path.as_bytes().get(dir_bytes.len()) == Some(&b'/')
        && path
            .as_bytes()
            .get(..dir_bytes.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(dir_bytes))
}

fn strip_prefix_ci<'a>(value: &'a str, prefix: &str) -> Option<&'a str> {
    let prefix_bytes = prefix.as_bytes();
    let head = value.as_bytes().get(..prefix_bytes.len())?;
    if head.eq_ignore_ascii_case(prefix_bytes) {
        value.get(prefix_bytes.len()..)
    } else {
        None
    }
}

fn ends_with_ci(value: &str, suffix: &str) -> bool {
    let suffix_bytes = suffix.as_bytes();
    value
        .len()
        .checked_sub(suffix_bytes.len())
        .and_then(|start| value.as_bytes().get(start..))
        .is_some_and(|tail| tail.eq_ignore_ascii_case(suffix_bytes))
}

fn is_windows_drive_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'/'
}
