use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

use codeint_model::language::{ImportRequest, Resolution};
use codeint_model::{
    Manifest, PackageFrameworkProfiles, RepoPath, SourceSet, has_folder_named,
    is_valid_external_package_name,
};

use crate::manifests::{
    CsprojProject, PackageRef, exports_compile_assets, is_optional_package_ref,
    owning_project_index, owning_project_indices, parent_dir, parse_workspace, path_in_dir,
    project_owns_file,
};
use crate::namespace_facts::NamespaceFacts;
use crate::source_set;

const TEST_FRAMEWORK_NAMESPACES: [&str; 4] = [
    "Xunit",
    "NUnit",
    "Microsoft.VisualStudio.TestTools.UnitTesting",
    "TUnit",
];

const BUILD_OUTPUT_FOLDERS: [&str; 4] = ["dist", "build", "out", "coverage"];

const BUILTIN_ROOTS: [&str; 4] = [
    "System",
    "Microsoft.CSharp",
    "Microsoft.VisualBasic",
    "Microsoft.Win32",
];

const NON_BCL_SYSTEM_DIRECT_PARENTS: [&str; 13] = [
    "System.IO.Abstractions",
    "System.Reactive",
    "System.CommandLine",
    "System.Linq.Dynamic",
    "System.Linq.Async",
    "System.IdentityModel.Tokens",
    "System.ServiceModel",
    "System.Speech",
    "System.Drawing.Common",
    "System.Management",
    "System.DirectoryServices",
    "System.Configuration.ConfigurationManager",
    "System.Interactive",
];

const ASPNET_FRAMEWORK_REF: &str = "Microsoft.AspNetCore.App";

const WEB_SDK_NAMES: [&str; 3] = [
    "Microsoft.NET.Sdk.Web",
    "Microsoft.NET.Sdk.Razor",
    "Microsoft.NET.Sdk.BlazorWebAssembly",
];

const WEB_SDK_BUILTIN_ROOTS: [&str; 4] = [
    "Microsoft.AspNetCore",
    "Microsoft.Extensions",
    "Microsoft.JSInterop",
    "Microsoft.Net.Http.Headers",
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
    package_profiles: &[PackageFrameworkProfiles],
) -> Vec<Resolution> {
    resolve_imports_with_test_files(
        repository_paths,
        manifests,
        requests,
        package_profiles,
        None,
    )
}

pub fn resolve_imports_with_test_files(
    repository_paths: &[RepoPath],
    manifests: &[Manifest],
    requests: &[ImportRequest],
    _package_profiles: &[PackageFrameworkProfiles],
    known_test_files: Option<&BTreeSet<String>>,
) -> Vec<Resolution> {
    resolve_indexed(
        repository_paths,
        manifests,
        requests,
        known_test_files,
        &HashMap::new(),
    )
}

pub(crate) fn resolve_indexed(
    repository_paths: &[RepoPath],
    manifests: &[Manifest],
    requests: &[ImportRequest],
    known_test_files: Option<&BTreeSet<String>>,
    namespaces: &HashMap<String, String>,
) -> Vec<Resolution> {
    let index = WorkspaceIndex::build(
        repository_paths,
        manifests,
        requests,
        known_test_files,
        namespaces,
    );
    requests
        .iter()
        .map(|request| index.resolve_one(request))
        .collect()
}

struct FileLookup {
    declared: HashMap<String, Vec<String>>,
    type_files: HashMap<String, Vec<String>>,
    by_dir: HashMap<String, Vec<String>>,
    by_path: HashMap<String, String>,
}

impl FileLookup {
    fn new() -> Self {
        Self {
            declared: HashMap::new(),
            type_files: HashMap::new(),
            by_dir: HashMap::new(),
            by_path: HashMap::new(),
        }
    }

    fn insert(&mut self, path: &str, facts: Option<&NamespaceFacts>) {
        if let Some(facts) = facts {
            for name in &facts.declared_types {
                self.type_files
                    .entry(name.to_owned())
                    .or_default()
                    .push(path.to_owned());
            }
            for name in &facts.declared_namespaces {
                self.declared
                    .entry(name.to_owned())
                    .or_default()
                    .push(path.to_owned());
            }
            return;
        }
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

enum TestFileSet {
    Known(HashSet<String>),
    Inferred(HashSet<String>),
}

impl TestFileSet {
    fn is_test_file(&self, path: &str) -> bool {
        match self {
            Self::Known(set) => set.contains(&path.to_ascii_lowercase()),
            Self::Inferred(set) => {
                source_set::classify(path, "", &[]) == SourceSet::Test
                    || set.contains(&path.to_ascii_lowercase())
            }
        }
    }
}

struct VisiblePackage<'index> {
    package: &'index PackageRef,
    declared_by_importer: bool,
}

struct WorkspaceIndex {
    projects: Vec<CsprojProject>,
    reachable_projects: Vec<Vec<usize>>,
    test_files: TestFileSet,
    prod_files: FileLookup,
    all_non_gen_files: FileLookup,
    known_external_packages: Vec<String>,
    namespace_facts: HashMap<String, NamespaceFacts>,
}

impl WorkspaceIndex {
    fn build(
        repository_paths: &[RepoPath],
        manifests: &[Manifest],
        requests: &[ImportRequest],
        known_test_files: Option<&BTreeSet<String>>,
        namespaces: &HashMap<String, String>,
    ) -> Self {
        let parsed = parse_workspace(manifests);
        let projects = parsed.projects;
        let reachable_projects = compute_reachable_projects(&projects);
        let test_files = match known_test_files {
            Some(known) => {
                TestFileSet::Known(known.iter().map(|path| path.to_ascii_lowercase()).collect())
            }
            None => TestFileSet::Inferred(infer_shared_dir_test_files(
                repository_paths,
                requests,
                &projects,
                &reachable_projects,
            )),
        };
        let namespace_facts: HashMap<String, NamespaceFacts> = namespaces
            .iter()
            .map(|(path, text)| (path.clone(), NamespaceFacts::decode(text)))
            .collect();
        let (prod_files, all_non_gen_files) =
            index_files(repository_paths, &projects, &test_files, &namespace_facts);
        let known_external_packages =
            collect_known_external_packages(parsed.central_package_names, &projects);

        Self {
            projects,
            reachable_projects,
            test_files,
            prod_files,
            all_non_gen_files,
            known_external_packages,
            namespace_facts,
        }
    }

    fn resolve_one(&self, request: &ImportRequest) -> Resolution {
        let specifier = clean_specifier(&request.specifier);
        if specifier.is_empty() {
            return Resolution::Unresolved("empty using directive".to_owned());
        }

        let importer_prefers_test = self.test_files.is_test_file(&request.importer);
        let owner_indices =
            owning_project_indices(&request.importer, &self.projects, importer_prefers_test);
        let importer_is_test = importer_prefers_test
            || owner_indices
                .first()
                .is_some_and(|&idx| self.projects[idx].is_test_project);

        if !owner_indices.is_empty()
            && let Some(relative) = self.resolve_relative(
                &owner_indices,
                importer_is_test,
                &request.importer,
                specifier,
            )
        {
            return relative;
        }
        if !owner_indices.is_empty()
            && let Some(local_resolution) = self.resolve_local(
                &owner_indices,
                importer_is_test,
                &request.importer,
                specifier,
            )
        {
            return local_resolution;
        }
        self.resolve_non_local(specifier, &owner_indices)
    }

    fn resolve_relative(
        &self,
        owner_indices: &[usize],
        importer_is_test: bool,
        importer: &str,
        specifier: &str,
    ) -> Option<Resolution> {
        let chains = self
            .namespace_facts
            .get(importer)?
            .relative_candidate_chains(specifier);
        let mut targets = BTreeSet::new();
        let mut matched_importer_only = false;
        for chain in chains {
            let local_match = chain.iter().find_map(|candidate| {
                self.resolve_local(owner_indices, importer_is_test, importer, candidate)
                    .filter(|found| matches!(found, Resolution::Resolved(_) | Resolution::Builtin))
            });
            match local_match {
                Some(Resolution::Resolved(files)) => targets.extend(files),
                Some(_) => matched_importer_only = true,
                None => {}
            }
        }
        if !targets.is_empty() {
            Some(Resolution::Resolved(targets.into_iter().collect()))
        } else {
            matched_importer_only.then_some(Resolution::Builtin)
        }
    }

    fn resolve_non_local(&self, specifier: &str, owner_indices: &[usize]) -> Resolution {
        if let Some(pkg) = self.match_owners_package_prefix(specifier, owner_indices) {
            return Resolution::External(pkg.to_owned());
        }
        if let Some(pkg) = self.match_owners_companion_package(specifier, owner_indices) {
            return Resolution::External(pkg.to_owned());
        }
        if is_non_core_system_specifier(specifier)
            && let Some(pkg) = self.match_owners_direct_sub_package(specifier, owner_indices)
        {
            return Resolution::External(pkg.to_owned());
        }
        if self.is_builtin_for_owners(specifier, owner_indices) {
            return Resolution::Builtin;
        }
        if let Some(pkg) = self.match_owners_direct_sub_package(specifier, owner_indices) {
            return Resolution::External(pkg.to_owned());
        }
        let external = self.resolve_unlisted_external(specifier);
        if is_valid_external_package_name(&external) {
            Resolution::External(external)
        } else {
            Resolution::Unresolved(format!("invalid C# namespace specifier {specifier:?}"))
        }
    }

    fn match_owners_package_prefix(
        &self,
        specifier: &str,
        owner_indices: &[usize],
    ) -> Option<&str> {
        longest_matching_package(
            specifier,
            self.visible_package_references(owner_indices)
                .map(|visible| visible.package.name.as_str()),
        )
    }

    fn match_owners_companion_package(
        &self,
        specifier: &str,
        owner_indices: &[usize],
    ) -> Option<&str> {
        if strip_dot_prefix_ignore_ascii_case(specifier, "Microsoft.AspNetCore.TestHost").is_none()
        {
            return None;
        }
        self.visible_package_references(owner_indices)
            .filter(|visible| {
                visible
                    .package
                    .name
                    .eq_ignore_ascii_case("Microsoft.AspNetCore.Mvc.Testing")
            })
            .min_by(|left, right| {
                right
                    .declared_by_importer
                    .cmp(&left.declared_by_importer)
                    .then_with(|| {
                        is_optional_package_ref(left.package)
                            .cmp(&is_optional_package_ref(right.package))
                    })
            })
            .map(|visible| visible.package.name.as_str())
    }

    fn visible_package_references<'index>(
        &'index self,
        owner_indices: &[usize],
    ) -> impl Iterator<Item = VisiblePackage<'index>> {
        owner_indices.iter().flat_map(move |&idx| {
            self.reachable_projects[idx]
                .iter()
                .flat_map(move |&target| {
                    self.projects[target]
                        .package_references
                        .iter()
                        .filter(move |pkg| target == idx || exports_compile_assets(pkg))
                        .map(move |package| VisiblePackage {
                            package,
                            declared_by_importer: target == idx,
                        })
                })
        })
    }

    fn match_owners_direct_sub_package(
        &self,
        specifier: &str,
        owner_indices: &[usize],
    ) -> Option<&str> {
        if is_bare_two_segment_vendor(specifier) {
            return None;
        }
        self.visible_package_references(owner_indices)
            .filter(|visible| is_direct_child_package(&visible.package.name, specifier))
            .min_by(|left, right| {
                right
                    .declared_by_importer
                    .cmp(&left.declared_by_importer)
                    .then_with(|| {
                        is_optional_package_ref(left.package)
                            .cmp(&is_optional_package_ref(right.package))
                    })
                    .then_with(|| left.package.name.len().cmp(&right.package.name.len()))
                    .then_with(|| left.package.name.cmp(&right.package.name))
            })
            .map(|visible| visible.package.name.as_str())
    }

    fn is_builtin_for_owners(&self, specifier: &str, owner_indices: &[usize]) -> bool {
        if matches_any_prefix(specifier, &BUILTIN_ROOTS) {
            return true;
        }
        owner_indices.iter().any(|&idx| {
            let project = &self.projects[idx];
            (project_has_web_framework(project)
                && matches_any_prefix(specifier, &WEB_SDK_BUILTIN_ROOTS))
                || (project_is_worker_sdk(project)
                    && matches_any_prefix(specifier, &WORKER_SDK_BUILTIN_ROOTS))
        })
    }

    fn is_reachable_file(&self, owners: &[usize], path: &str) -> bool {
        owners.iter().any(|&owner| {
            self.reachable_projects[owner]
                .iter()
                .any(|&idx| self.file_belongs_to_project(path, idx))
        })
    }

    fn resolve_declared(
        &self,
        owner_indices: &[usize],
        importer_is_test: bool,
        importer: &str,
        specifier: &str,
    ) -> Option<Resolution> {
        let lookup = if importer_is_test {
            &self.all_non_gen_files
        } else {
            &self.prod_files
        };
        for files in [
            lookup.declared.get(specifier),
            lookup.type_files.get(specifier),
        ]
        .into_iter()
        .flatten()
        {
            let mut targets: BTreeSet<_> = files
                .iter()
                .filter(|path| self.is_reachable_file(owner_indices, path))
                .cloned()
                .collect();
            let saw_self = targets.remove(importer);
            if !targets.is_empty() {
                return Some(Resolution::Resolved(targets.into_iter().collect()));
            }
            if saw_self {
                return Some(Resolution::Builtin);
            }
        }
        None
    }

    fn resolve_local(
        &self,
        owner_indices: &[usize],
        importer_is_test: bool,
        importer: &str,
        specifier: &str,
    ) -> Option<Resolution> {
        if let Some(found) =
            self.resolve_declared(owner_indices, importer_is_test, importer, specifier)
        {
            return Some(found);
        }
        let matched_projects =
            self.matching_reachable_projects(owner_indices, importer_is_test, specifier);
        let longest_root_len = matched_projects.first()?.1.root_namespace.len();
        let (targets, saw_self) = self.collect_best_local_targets(
            &matched_projects,
            owner_indices,
            importer_is_test,
            importer,
        );

        if !targets.is_empty() {
            return Some(Resolution::Resolved(targets.into_iter().collect()));
        }
        if saw_self {
            return Some(Resolution::Builtin);
        }
        if let Some(pkg) = self.match_owners_package_prefix(specifier, owner_indices)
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
        owner_indices: &[usize],
        importer_is_test: bool,
        specifier: &'a str,
    ) -> Vec<(usize, &'a CsprojProject, &'a str)> {
        let reachable: BTreeSet<usize> = owner_indices
            .iter()
            .flat_map(|&owner_idx| self.reachable_projects[owner_idx].iter().copied())
            .collect();
        let mut matched: Vec<(usize, &CsprojProject, &str)> = reachable
            .into_iter()
            .filter_map(|idx| {
                let proj = &self.projects[idx];
                if !importer_is_test && proj.is_test_project {
                    return None;
                }
                let remainder =
                    strip_dot_prefix_ignore_ascii_case(specifier, &proj.root_namespace)?;
                Some((idx, proj, remainder))
            })
            .collect();
        matched.sort_by(|(_, left, _), (_, right, _)| {
            right.root_namespace.len().cmp(&left.root_namespace.len())
        });
        matched
    }

    fn collect_best_local_targets(
        &self,
        matched_projects: &[(usize, &CsprojProject, &str)],
        owner_indices: &[usize],
        importer_is_test: bool,
        importer: &str,
    ) -> (BTreeSet<String>, bool) {
        let mut targets = BTreeSet::new();
        let mut saw_self = false;
        let mut matched_len: Option<usize> = None;

        for &(proj_idx, proj, remainder) in matched_projects {
            if matched_len.is_some_and(|best| proj.root_namespace.len() < best) {
                break;
            }
            let (proj_targets, proj_self) = self.collect_project_targets_for_importer(
                proj_idx,
                remainder,
                importer,
                importer_is_test,
                owner_indices,
            );
            if !proj_targets.is_empty() || proj_self {
                matched_len = Some(proj.root_namespace.len());
                targets.extend(proj_targets);
                saw_self |= proj_self;
            }
        }
        (targets, saw_self)
    }

    fn collect_project_targets_for_importer(
        &self,
        proj_idx: usize,
        remainder: &str,
        importer: &str,
        importer_is_test: bool,
        owner_indices: &[usize],
    ) -> (Vec<String>, bool) {
        let proj = &self.projects[proj_idx];
        if importer_is_test && (proj.is_test_project || owner_indices.contains(&proj_idx)) {
            return self.collect_project_targets(
                proj_idx,
                proj,
                remainder,
                importer,
                &self.all_non_gen_files,
            );
        }
        let result =
            self.collect_project_targets(proj_idx, proj, remainder, importer, &self.prod_files);
        if !result.0.is_empty() || result.1 || !importer_is_test {
            return result;
        }
        self.collect_project_targets(proj_idx, proj, remainder, importer, &self.all_non_gen_files)
    }

    fn collect_project_targets(
        &self,
        project_idx: usize,
        project: &CsprojProject,
        remainder: &str,
        importer: &str,
        lookup: &FileLookup,
    ) -> (Vec<String>, bool) {
        let sub_dir = remainder.replace('.', "/");
        let target_dir = join_dir(&project.package_root, &sub_dir);
        let dir_result = self.collect_dir_targets(project_idx, &target_dir, importer, lookup);
        if !dir_result.0.is_empty() || dir_result.1 || remainder.is_empty() {
            return dir_result;
        }
        self.collect_file_target(project_idx, &target_dir, importer, lookup)
    }

    fn collect_dir_targets(
        &self,
        project_idx: usize,
        target_dir: &str,
        importer: &str,
        lookup: &FileLookup,
    ) -> (Vec<String>, bool) {
        let Some(files) = lookup.by_dir.get(&target_dir.to_ascii_lowercase()) else {
            return (Vec::new(), false);
        };
        let mut targets = Vec::new();
        let mut saw_self = false;
        for path in files {
            self.record_owned_target(project_idx, path, importer, &mut targets, &mut saw_self);
        }
        (targets, saw_self)
    }

    fn collect_file_target(
        &self,
        project_idx: usize,
        target_dir: &str,
        importer: &str,
        lookup: &FileLookup,
    ) -> (Vec<String>, bool) {
        let candidate_file = format!("{target_dir}.cs").to_ascii_lowercase();
        let mut targets = Vec::new();
        let mut saw_self = false;
        if let Some(path) = lookup.by_path.get(&candidate_file) {
            self.record_owned_target(project_idx, path, importer, &mut targets, &mut saw_self);
        }
        (targets, saw_self)
    }

    fn record_owned_target(
        &self,
        project_idx: usize,
        path: &str,
        importer: &str,
        targets: &mut Vec<String>,
        saw_self: &mut bool,
    ) {
        if !self.file_belongs_to_project(path, project_idx) {
            return;
        }
        if path == importer {
            *saw_self = true;
        } else {
            targets.push(path.to_owned());
        }
    }

    fn file_belongs_to_project(&self, path: &str, project_idx: usize) -> bool {
        let prefer_test = self.test_files.is_test_file(path);
        project_owns_file(path, &self.projects, project_idx, prefer_test)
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
    test_files: &TestFileSet,
    namespace_facts: &HashMap<String, NamespaceFacts>,
) -> (FileLookup, FileLookup) {
    let mut prod_files = FileLookup::new();
    let mut all_non_gen_files = FileLookup::new();
    for repo_path in repository_paths {
        index_single_file(
            repo_path.as_str(),
            namespace_facts.get(repo_path.as_str()),
            projects,
            test_files,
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
    facts: Option<&NamespaceFacts>,
    projects: &[CsprojProject],
    test_files: &TestFileSet,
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
    all_non_gen_files.insert(path, facts);
    if test_files.is_test_file(path) {
        return;
    }
    let in_test_project = owning_project_index(path, projects, false)
        .is_some_and(|idx| projects[idx].is_test_project);
    if !in_test_project {
        prod_files.insert(path, facts);
    }
}

struct ProjectDirGroup {
    root: String,
    prod_indices: Vec<usize>,
    test_indices: Vec<usize>,
}

impl ProjectDirGroup {
    fn is_shared(&self) -> bool {
        !self.prod_indices.is_empty() && !self.test_indices.is_empty()
    }
}

fn group_projects_by_dir(projects: &[CsprojProject]) -> Vec<ProjectDirGroup> {
    let mut by_key: HashMap<String, usize> = HashMap::new();
    let mut groups: Vec<ProjectDirGroup> = Vec::new();
    for (idx, project) in projects.iter().enumerate() {
        let key = project.package_root.to_ascii_lowercase();
        let group_idx = *by_key.entry(key).or_insert_with(|| {
            let next = groups.len();
            groups.push(ProjectDirGroup {
                root: project.package_root.clone(),
                prod_indices: Vec::new(),
                test_indices: Vec::new(),
            });
            next
        });
        if project.is_test_project {
            groups[group_idx].test_indices.push(idx);
        } else {
            groups[group_idx].prod_indices.push(idx);
        }
    }
    groups
}

fn infer_shared_dir_test_files(
    repository_paths: &[RepoPath],
    requests: &[ImportRequest],
    projects: &[CsprojProject],
    reachable_projects: &[Vec<usize>],
) -> HashSet<String> {
    let dir_groups = group_projects_by_dir(projects);
    if !dir_groups.iter().any(ProjectDirGroup::is_shared) {
        return HashSet::new();
    }
    let requests_by_importer = group_requests_by_importer(requests);
    let mut test_files = HashSet::new();
    let candidate_paths = repository_paths
        .iter()
        .map(RepoPath::as_str)
        .filter(|path| path.ends_with(".cs"))
        .chain(requests.iter().map(|req| req.importer.as_str()));
    for path in candidate_paths {
        let key = path.to_ascii_lowercase();
        if test_files.contains(&key) {
            continue;
        }
        let Some(group) = deepest_compiling_project_dir(path, &dir_groups, projects) else {
            continue;
        };
        if group.is_shared()
            && is_shared_dir_test_file(
                path,
                &key,
                group,
                &requests_by_importer,
                projects,
                reachable_projects,
            )
        {
            test_files.insert(key);
        }
    }
    test_files
}

fn group_requests_by_importer<'a>(requests: &'a [ImportRequest]) -> HashMap<String, Vec<&'a str>> {
    let mut grouped: HashMap<String, Vec<&'a str>> = HashMap::new();
    for request in requests {
        let specifier = clean_specifier(&request.specifier);
        if !specifier.is_empty() {
            grouped
                .entry(request.importer.to_ascii_lowercase())
                .or_default()
                .push(specifier);
        }
    }
    grouped
}

fn deepest_compiling_project_dir<'a>(
    path: &str,
    dir_groups: &'a [ProjectDirGroup],
    projects: &[CsprojProject],
) -> Option<&'a ProjectDirGroup> {
    dir_groups
        .iter()
        .filter(|group| path_in_dir(path, &group.root))
        .max_by_key(|group| {
            let compiles = any_project_compiles(path, &group.prod_indices, projects)
                || any_project_compiles(path, &group.test_indices, projects);
            (compiles, group.root.len())
        })
}

fn is_shared_dir_test_file(
    path: &str,
    path_key: &str,
    group: &ProjectDirGroup,
    requests_by_importer: &HashMap<String, Vec<&str>>,
    projects: &[CsprojProject],
    reachable_projects: &[Vec<usize>],
) -> bool {
    let prod_compiles = any_project_compiles(path, &group.prod_indices, projects);
    let test_compiles = any_project_compiles(path, &group.test_indices, projects);
    if test_compiles != prod_compiles {
        return test_compiles;
    }
    if source_set::classify(path, "", &[]) == SourceSet::Test {
        return true;
    }
    let Some(specifiers) = requests_by_importer.get(path_key) else {
        return false;
    };
    specifiers.iter().any(|specifier| {
        is_test_exclusive_import(
            specifier,
            &group.prod_indices,
            &group.test_indices,
            projects,
            reachable_projects,
        )
    })
}

fn any_project_compiles(path: &str, indices: &[usize], projects: &[CsprojProject]) -> bool {
    indices.iter().any(|&idx| projects[idx].compiles_file(path))
}

fn is_test_exclusive_import(
    specifier: &str,
    prod_indices: &[usize],
    test_indices: &[usize],
    projects: &[CsprojProject],
    reachable_projects: &[Vec<usize>],
) -> bool {
    if matches_any_prefix(specifier, &TEST_FRAMEWORK_NAMESPACES) {
        return true;
    }
    let prod_root_len =
        longest_reachable_root_len(specifier, prod_indices, false, projects, reachable_projects);
    let test_root_len =
        longest_reachable_root_len(specifier, test_indices, true, projects, reachable_projects);
    test_root_len > prod_root_len
}

fn longest_reachable_root_len(
    specifier: &str,
    owner_indices: &[usize],
    include_test_projects: bool,
    projects: &[CsprojProject],
    reachable_projects: &[Vec<usize>],
) -> usize {
    owner_indices
        .iter()
        .flat_map(|&owner| reachable_projects[owner].iter().copied())
        .filter(|&idx| include_test_projects || !projects[idx].is_test_project)
        .filter(|&idx| {
            strip_dot_prefix_ignore_ascii_case(specifier, &projects[idx].root_namespace).is_some()
        })
        .map(|idx| projects[idx].root_namespace.len())
        .max()
        .unwrap_or(0)
}

fn clean_specifier(raw: &str) -> &str {
    let trimmed = raw.trim();
    trimmed.strip_prefix("global::").unwrap_or(trimmed).trim()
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

pub(crate) fn compute_reachable_projects(projects: &[CsprojProject]) -> Vec<Vec<usize>> {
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

fn is_non_core_system_specifier(specifier: &str) -> bool {
    matches_any_prefix(specifier, &NON_BCL_SYSTEM_DIRECT_PARENTS)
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

fn project_has_web_framework(project: &CsprojProject) -> bool {
    project.sdks.iter().any(|sdk| {
        WEB_SDK_NAMES
            .iter()
            .any(|web| sdk.eq_ignore_ascii_case(web))
    }) || project
        .framework_references
        .iter()
        .any(|framework| framework.eq_ignore_ascii_case(ASPNET_FRAMEWORK_REF))
}

fn project_is_worker_sdk(project: &CsprojProject) -> bool {
    project
        .sdks
        .iter()
        .any(|sdk| sdk.eq_ignore_ascii_case("Microsoft.NET.Sdk.Worker"))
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
