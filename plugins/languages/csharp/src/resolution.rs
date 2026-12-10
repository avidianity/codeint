use std::collections::{BTreeSet, HashMap, VecDeque};

use codeint_model::language::{ImportRequest, Resolution};
use codeint_model::{
    Manifest, PackageFrameworkProfiles, RepoPath, SourceSet, has_folder_named,
    is_valid_external_package_name,
};

use crate::manifests::{
    CsprojProject, is_optional_package_ref, owning_project_index, parent_dir, parse_workspace,
};
use crate::source_set;

const BUILD_OUTPUT_FOLDERS: [&str; 4] = ["dist", "build", "out", "coverage"];

const BUILTIN_ROOTS: [&str; 4] = [
    "System",
    "Microsoft.CSharp",
    "Microsoft.VisualBasic",
    "Microsoft.Win32",
];

const ASPNET_FRAMEWORK_REF: &str = "Microsoft.AspNetCore.App";

const WEB_SDK_NAMES: [&str; 3] = [
    "Microsoft.NET.Sdk.Web",
    "Microsoft.NET.Sdk.Razor",
    "Microsoft.NET.Sdk.BlazorWebAssembly",
];

const WEB_SDK_BUILTIN_ROOTS: [&str; 3] = [
    "Microsoft.AspNetCore",
    "Microsoft.Extensions",
    "Microsoft.JSInterop",
];

const WORKER_SDK_BUILTIN_ROOTS: [&str; 7] = [
    "Microsoft.Extensions.Hosting",
    "Microsoft.Extensions.DependencyInjection",
    "Microsoft.Extensions.Logging",
    "Microsoft.Extensions.Configuration",
    "Microsoft.Extensions.Options",
    "Microsoft.Extensions.Primitives",
    "Microsoft.Extensions.FileProviders",
];

const TWO_SEGMENT_EXTERNAL_VENDORS: [&str; 9] = [
    "Microsoft",
    "Azure",
    "Google",
    "Amazon",
    "System",
    "Newtonsoft",
    "StackExchange",
    "OpenTelemetry",
    "Grpc",
];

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

struct FileLookup {
    by_dir: HashMap<String, Vec<String>>,
    by_path: HashMap<String, String>,
}

impl FileLookup {
    fn new() -> Self {
        Self {
            by_dir: HashMap::new(),
            by_path: HashMap::new(),
        }
    }

    fn insert(&mut self, path: &str) {
        let dir_key = parent_dir(path).to_ascii_lowercase();
        self.by_dir
            .entry(dir_key)
            .or_default()
            .push(path.to_owned());
        self.by_path
            .insert(path.to_ascii_lowercase(), path.to_owned());
    }

    fn finalize(&mut self) {
        for files in self.by_dir.values_mut() {
            files.sort();
            files.dedup();
        }
    }
}

struct WorkspaceIndex {
    projects: Vec<CsprojProject>,
    reachable_projects: Vec<Vec<usize>>,
    prod_files: FileLookup,
    all_non_gen_files: FileLookup,
    known_external_packages: Vec<String>,
}

impl WorkspaceIndex {
    fn build(repository_paths: &[RepoPath], manifests: &[Manifest]) -> Self {
        let parsed = parse_workspace(manifests);
        let projects = parsed.projects;
        let reachable_projects = compute_reachable_projects(&projects);
        let (prod_files, all_non_gen_files) = index_files(repository_paths, &projects);
        let known_external_packages =
            collect_known_external_packages(parsed.central_package_names, &projects);

        Self {
            projects,
            reachable_projects,
            prod_files,
            all_non_gen_files,
            known_external_packages,
        }
    }

    fn resolve_one(&self, request: &ImportRequest) -> Resolution {
        let raw = request.specifier.trim();
        let specifier = raw.strip_prefix("global::").unwrap_or(raw).trim();
        if specifier.is_empty() {
            return Resolution::Unresolved("empty using directive".to_owned());
        }

        let importer_path_is_test =
            source_set::classify(&request.importer, "", &[]) == SourceSet::Test;
        let owner_idx =
            owning_project_index(&request.importer, &self.projects, importer_path_is_test);
        let owner = owner_idx.map(|idx| &self.projects[idx]);
        let importer_is_test =
            importer_path_is_test || owner.is_some_and(|proj| proj.is_test_project);

        if let Some(idx) = owner_idx
            && let Some(local_resolution) =
                self.resolve_local(idx, importer_is_test, &request.importer, specifier)
        {
            return local_resolution;
        }
        self.resolve_non_local(specifier, owner)
    }

    fn resolve_non_local(&self, specifier: &str, owner: Option<&CsprojProject>) -> Resolution {
        if let Some(proj) = owner
            && let Some(pkg) = match_declared_package_prefix(specifier, proj)
        {
            return Resolution::External(pkg.to_owned());
        }
        if is_builtin_namespace(specifier, owner) {
            return Resolution::Builtin;
        }
        if let Some(proj) = owner
            && let Some(pkg) = match_declared_direct_sub_package(specifier, proj)
        {
            return Resolution::External(pkg.to_owned());
        }
        let external = self.resolve_unlisted_external(specifier);
        if is_valid_external_package_name(&external) {
            Resolution::External(external)
        } else {
            Resolution::Unresolved(format!("invalid C# namespace specifier {specifier:?}"))
        }
    }

    fn resolve_local(
        &self,
        owner_idx: usize,
        importer_is_test: bool,
        importer: &str,
        specifier: &str,
    ) -> Option<Resolution> {
        let matched_projects =
            self.matching_reachable_projects(owner_idx, importer_is_test, specifier);
        let longest_root_len = matched_projects.first()?.0.root_namespace.len();
        let (targets, saw_self) =
            self.collect_best_local_targets(&matched_projects, importer_is_test, importer);

        if !targets.is_empty() {
            return Some(Resolution::Resolved(targets.into_iter().collect()));
        }
        if saw_self {
            return Some(Resolution::Builtin);
        }
        if let Some(pkg) = match_declared_package_prefix(specifier, &self.projects[owner_idx])
            && pkg.len() > longest_root_len
        {
            return Some(Resolution::External(pkg.to_owned()));
        }

        Some(Resolution::Unresolved(format!(
            "no Production C# files match local namespace {specifier:?}"
        )))
    }

    fn matching_reachable_projects<'a>(
        &'a self,
        owner_idx: usize,
        importer_is_test: bool,
        specifier: &'a str,
    ) -> Vec<(&'a CsprojProject, &'a str)> {
        let mut matched: Vec<(&CsprojProject, &str)> = self.reachable_projects[owner_idx]
            .iter()
            .filter_map(|&idx| {
                let proj = &self.projects[idx];
                if !importer_is_test && proj.is_test_project {
                    return None;
                }
                let remainder =
                    strip_dot_prefix_ignore_ascii_case(specifier, &proj.root_namespace)?;
                Some((proj, remainder))
            })
            .collect();
        matched.sort_by(|(left, _), (right, _)| {
            right.root_namespace.len().cmp(&left.root_namespace.len())
        });
        matched
    }

    fn collect_best_local_targets(
        &self,
        matched_projects: &[(&CsprojProject, &str)],
        importer_is_test: bool,
        importer: &str,
    ) -> (BTreeSet<String>, bool) {
        let mut targets = BTreeSet::new();
        let mut saw_self = false;
        let mut matched_len: Option<usize> = None;

        for &(proj, remainder) in matched_projects {
            if matched_len.is_some_and(|best| proj.root_namespace.len() < best) {
                break;
            }
            let lookup = self.lookup_for_project(importer_is_test, proj);
            let (proj_targets, proj_self) =
                collect_project_targets(proj, remainder, importer, lookup);
            if !proj_targets.is_empty() || proj_self {
                matched_len = Some(proj.root_namespace.len());
                targets.extend(proj_targets);
                saw_self |= proj_self;
            }
        }
        (targets, saw_self)
    }

    fn lookup_for_project(&self, importer_is_test: bool, proj: &CsprojProject) -> &FileLookup {
        if importer_is_test && proj.is_test_project {
            &self.all_non_gen_files
        } else {
            &self.prod_files
        }
    }

    fn resolve_unlisted_external(&self, specifier: &str) -> String {
        if let Some(known) = longest_matching_package(
            specifier,
            self.known_external_packages.iter().map(String::as_str),
        ) {
            return known.to_owned();
        }
        infer_external_package_name(specifier)
    }
}

fn index_files(
    repository_paths: &[RepoPath],
    projects: &[CsprojProject],
) -> (FileLookup, FileLookup) {
    let mut prod_files = FileLookup::new();
    let mut all_non_gen_files = FileLookup::new();
    for repo_path in repository_paths {
        index_single_file(
            repo_path.as_str(),
            projects,
            &mut prod_files,
            &mut all_non_gen_files,
        );
    }
    prod_files.finalize();
    all_non_gen_files.finalize();
    (prod_files, all_non_gen_files)
}

fn index_single_file(
    path: &str,
    projects: &[CsprojProject],
    prod_files: &mut FileLookup,
    all_non_gen_files: &mut FileLookup,
) {
    if !path.ends_with(".cs") || has_folder_named(path, &BUILD_OUTPUT_FOLDERS) {
        return;
    }
    let base_set = source_set::classify(path, "", &[]);
    if matches!(base_set, SourceSet::Generated | SourceSet::Vendored) {
        return;
    }
    all_non_gen_files.insert(path);
    let in_test_project = owning_project_index(path, projects, base_set == SourceSet::Test)
        .is_some_and(|idx| projects[idx].is_test_project);
    if base_set == SourceSet::Production && !in_test_project {
        prod_files.insert(path);
    }
}

fn collect_known_external_packages(
    central_package_names: Vec<String>,
    projects: &[CsprojProject],
) -> Vec<String> {
    central_package_names
        .into_iter()
        .chain(projects.iter().flat_map(|project| {
            project
                .package_references
                .iter()
                .map(|pkg| pkg.name.clone())
        }))
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn collect_project_targets(
    project: &CsprojProject,
    remainder: &str,
    importer: &str,
    lookup: &FileLookup,
) -> (Vec<String>, bool) {
    let sub_dir = remainder.replace('.', "/");
    let target_dir = join_dir(&project.package_root, &sub_dir);
    let mut targets = Vec::new();
    let mut saw_self = false;

    if let Some(files) = lookup.by_dir.get(&target_dir.to_ascii_lowercase()) {
        for path in files {
            if path == importer {
                saw_self = true;
            } else {
                targets.push(path.clone());
            }
        }
        return (targets, saw_self);
    }

    if !remainder.is_empty() {
        let candidate_file = format!("{target_dir}.cs").to_ascii_lowercase();
        if let Some(path) = lookup.by_path.get(&candidate_file) {
            if path == importer {
                saw_self = true;
            } else {
                targets.push(path.clone());
            }
        }
    }

    (targets, saw_self)
}

fn index_projects_by_path(
    projects: &[CsprojProject],
) -> (HashMap<String, usize>, HashMap<String, usize>) {
    let mut by_manifest: HashMap<String, usize> = HashMap::new();
    let mut by_dir: HashMap<String, usize> = HashMap::new();
    for (idx, proj) in projects.iter().enumerate() {
        by_manifest.insert(proj.manifest_path.to_ascii_lowercase(), idx);
        by_dir
            .entry(proj.package_root.to_ascii_lowercase())
            .and_modify(|existing| {
                if projects[*existing].is_test_project && !proj.is_test_project {
                    *existing = idx;
                }
            })
            .or_insert(idx);
    }
    (by_manifest, by_dir)
}

fn compute_reachable_projects(projects: &[CsprojProject]) -> Vec<Vec<usize>> {
    let (by_manifest, by_dir) = index_projects_by_path(projects);

    let mut adjacency: Vec<Vec<usize>> = Vec::with_capacity(projects.len());
    for proj in projects {
        let mut edges = Vec::new();
        for reference in &proj.project_references {
            let key = reference.to_ascii_lowercase();
            let target = by_manifest.get(&key).copied().or_else(|| {
                let dir_key = if key.ends_with(".csproj") {
                    parent_dir(&key).to_owned()
                } else {
                    key
                };
                by_dir.get(&dir_key).copied()
            });
            if let Some(target_idx) = target
                && !edges.contains(&target_idx)
            {
                edges.push(target_idx);
            }
        }
        adjacency.push(edges);
    }

    (0..projects.len())
        .map(|start| bfs_reachable(start, &adjacency))
        .collect()
}

fn bfs_reachable(start: usize, adjacency: &[Vec<usize>]) -> Vec<usize> {
    let mut visited = vec![false; adjacency.len()];
    let mut order = Vec::new();
    let mut queue = VecDeque::new();
    visited[start] = true;
    queue.push_back(start);
    while let Some(node) = queue.pop_front() {
        order.push(node);
        for &next in &adjacency[node] {
            if !visited[next] {
                visited[next] = true;
                queue.push_back(next);
            }
        }
    }
    order
}

fn match_declared_package_prefix<'a>(
    specifier: &str,
    project: &'a CsprojProject,
) -> Option<&'a str> {
    longest_matching_package(
        specifier,
        project
            .package_references
            .iter()
            .map(|pkg| pkg.name.as_str()),
    )
}

fn match_declared_direct_sub_package<'a>(
    specifier: &str,
    project: &'a CsprojProject,
) -> Option<&'a str> {
    if is_bare_two_segment_vendor(specifier) {
        return None;
    }
    project
        .package_references
        .iter()
        .filter(|pkg| is_direct_child_package(&pkg.name, specifier))
        .min_by(|left, right| {
            is_optional_package_ref(left)
                .cmp(&is_optional_package_ref(right))
                .then_with(|| left.name.len().cmp(&right.name.len()))
                .then_with(|| left.name.cmp(&right.name))
        })
        .map(|pkg| pkg.name.as_str())
}

fn is_bare_two_segment_vendor(specifier: &str) -> bool {
    !specifier.contains('.')
        && TWO_SEGMENT_EXTERNAL_VENDORS
            .iter()
            .any(|vendor| specifier.eq_ignore_ascii_case(vendor))
}

fn is_direct_child_package(candidate: &str, specifier: &str) -> bool {
    let Some(remainder) = strip_dot_prefix_ignore_ascii_case(candidate, specifier) else {
        return false;
    };
    !remainder.is_empty() && !remainder.contains('.')
}

fn longest_matching_package<'a>(
    specifier: &str,
    candidates: impl Iterator<Item = &'a str>,
) -> Option<&'a str> {
    candidates
        .filter(|candidate| strip_dot_prefix_ignore_ascii_case(specifier, candidate).is_some())
        .max_by_key(|candidate| candidate.len())
}

fn is_builtin_namespace(specifier: &str, owner: Option<&CsprojProject>) -> bool {
    if matches_any_prefix(specifier, &BUILTIN_ROOTS) {
        return true;
    }
    let Some(project) = owner else {
        return false;
    };
    let has_web_framework = project.sdks.iter().any(|sdk| {
        WEB_SDK_NAMES
            .iter()
            .any(|web| sdk.eq_ignore_ascii_case(web))
    }) || project
        .framework_references
        .iter()
        .any(|framework| framework.eq_ignore_ascii_case(ASPNET_FRAMEWORK_REF));
    if has_web_framework && matches_any_prefix(specifier, &WEB_SDK_BUILTIN_ROOTS) {
        return true;
    }
    let is_worker_sdk = project
        .sdks
        .iter()
        .any(|sdk| sdk.eq_ignore_ascii_case("Microsoft.NET.Sdk.Worker"));
    is_worker_sdk && matches_any_prefix(specifier, &WORKER_SDK_BUILTIN_ROOTS)
}

fn matches_any_prefix(specifier: &str, prefixes: &[&str]) -> bool {
    prefixes
        .iter()
        .any(|prefix| strip_dot_prefix_ignore_ascii_case(specifier, prefix).is_some())
}

fn infer_external_package_name(specifier: &str) -> String {
    let mut parts = specifier.split('.');
    let Some(first) = parts.next() else {
        return specifier.to_owned();
    };
    let is_two_segment = TWO_SEGMENT_EXTERNAL_VENDORS
        .iter()
        .any(|vendor| first.eq_ignore_ascii_case(vendor));
    if is_two_segment && let Some(second) = parts.next() {
        return format!("{first}.{second}");
    }
    first.to_owned()
}

fn strip_dot_prefix_ignore_ascii_case<'a>(specifier: &'a str, prefix: &str) -> Option<&'a str> {
    if prefix.is_empty() {
        return None;
    }
    if specifier.eq_ignore_ascii_case(prefix) {
        return Some("");
    }
    if specifier.len() > prefix.len()
        && specifier.as_bytes()[prefix.len()] == b'.'
        && specifier[..prefix.len()].eq_ignore_ascii_case(prefix)
    {
        return Some(&specifier[prefix.len() + 1..]);
    }
    None
}

fn join_dir(base: &str, sub: &str) -> String {
    match (base.is_empty(), sub.is_empty()) {
        (true, true) => String::new(),
        (true, false) => sub.to_owned(),
        (false, true) => base.to_owned(),
        (false, false) => format!("{base}/{sub}"),
    }
}
