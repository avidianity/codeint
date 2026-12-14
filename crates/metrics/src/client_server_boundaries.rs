use std::collections::{BTreeMap, BTreeSet, VecDeque};

use codeint_model::{
    EnvRead, EnvSource, FileBoundaryFacts, ImportResolution, Metric, Package, RepoPath, SourceFile,
    SourceSetModel, token_text_hash,
};

use crate::FindingId;
use crate::finding_id::{FindingContext, FindingIds, group_by_package};

#[cfg(test)]
mod tests;

const NEXTJS_PROFILE: &str = "nextjs";
const VITE_PROFILES: [&str; 5] = ["react", "vue3", "svelte", "sveltekit", "nuxt"];
const DEFAULT_NEXTJS_PREFIXES: [&str; 1] = ["NEXT_PUBLIC_"];
const DEFAULT_VITE_PREFIXES: [&str; 1] = ["VITE_"];
const DEFAULT_EXPLICIT_PREFIXES: [&str; 2] = ["NEXT_PUBLIC_", "VITE_"];
const PROCESS_ENV_BUILTINS: [&str; 1] = ["NODE_ENV"];
const IMPORT_META_ENV_BUILTINS: [&str; 5] = ["MODE", "BASE_URL", "PROD", "DEV", "SSR"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClientServerBoundaryFindingKind {
    ServerEnvLeak,
    MixedClientServerBarrel,
}

impl ClientServerBoundaryFindingKind {
    pub const fn key(self) -> &'static str {
        match self {
            ClientServerBoundaryFindingKind::ServerEnvLeak => "server-env-leak",
            ClientServerBoundaryFindingKind::MixedClientServerBarrel => {
                "mixed-client-server-barrel"
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClientServerBoundaryDetails {
    ServerEnvLeak {
        reading_file: RepoPath,
        line: Option<u32>,
        env_vars: Vec<String>,
        import_path: Vec<RepoPath>,
    },
    MixedClientServerBarrel {
        client_exports: Vec<RepoPath>,
        server_exports: Vec<RepoPath>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientServerBoundaryFinding {
    pub id: FindingId,
    pub context: FindingContext,
    pub kind: ClientServerBoundaryFindingKind,
    pub path: RepoPath,
    pub message: String,
    pub details: ClientServerBoundaryDetails,
}

#[derive(Clone, Copy, Debug)]
pub struct ClientServerBoundariesOptions<'a> {
    pub explicitly_enabled: bool,
    pub public_env_prefixes: Option<&'a [String]>,
    pub framework_profiles_by_package: &'a BTreeMap<String, Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientServerBoundaries {
    violating_files: usize,
    evaluated_files: usize,
    findings: Vec<ClientServerBoundaryFinding>,
    counts_by_file: BTreeMap<RepoPath, (usize, usize)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PackageMode {
    Disabled,
    NextJs,
    Vite,
    ExplicitDefault,
}

impl PackageMode {
    fn is_enabled(self) -> bool {
        !matches!(self, PackageMode::Disabled)
    }

    fn checks_source(self, source: EnvSource) -> bool {
        match self {
            PackageMode::Disabled => false,
            PackageMode::NextJs | PackageMode::ExplicitDefault => true,
            PackageMode::Vite => matches!(source, EnvSource::ImportMetaEnv),
        }
    }

    fn default_prefixes(self) -> &'static [&'static str] {
        match self {
            PackageMode::Disabled => &[],
            PackageMode::NextJs => &DEFAULT_NEXTJS_PREFIXES,
            PackageMode::Vite => &DEFAULT_VITE_PREFIXES,
            PackageMode::ExplicitDefault => &DEFAULT_EXPLICIT_PREFIXES,
        }
    }
}

struct PendingFinding {
    kind: ClientServerBoundaryFindingKind,
    path: RepoPath,
    message: String,
    details: ClientServerBoundaryDetails,
}

impl PendingFinding {
    fn reading_file(&self) -> Option<&RepoPath> {
        match &self.details {
            ClientServerBoundaryDetails::ServerEnvLeak { reading_file, .. } => Some(reading_file),
            ClientServerBoundaryDetails::MixedClientServerBarrel { .. } => None,
        }
    }
}

impl ClientServerBoundaries {
    pub fn measure(
        model: &SourceSetModel,
        options: ClientServerBoundariesOptions<'_>,
    ) -> Option<ClientServerBoundaries> {
        let mut files: Vec<&SourceFile> = model.files.iter().collect();
        files.sort_by(|left, right| left.path.cmp(&right.path));

        let modes: Vec<PackageMode> = files
            .iter()
            .map(|file| package_mode_for_file(model, &file.path, options))
            .collect();
        let facts: Vec<FileBoundaryFacts> = files
            .iter()
            .map(|file| {
                file.model
                    .scope_artifact
                    .as_deref()
                    .and_then(FileBoundaryFacts::decode)
                    .unwrap_or_default()
            })
            .collect();

        let has_eligible_client = files
            .iter()
            .enumerate()
            .any(|(idx, _)| modes[idx].is_enabled() && facts[idx].is_use_client);
        if !options.explicitly_enabled && !has_eligible_client {
            return None;
        }

        let index_of: BTreeMap<&RepoPath, usize> = files
            .iter()
            .enumerate()
            .map(|(index, file)| (&file.path, index))
            .collect();
        let adjacency =
            crate::build_resolved_import_adjacency(&model.runtime_imports, files.len(), |path| {
                index_of.get(path).copied()
            });
        let graph = BoundaryGraph {
            files: &files,
            modes: &modes,
            facts: &facts,
            index_of: &index_of,
            adjacency: &adjacency,
        };

        let mut pending = Vec::new();
        collect_server_env_leaks(&graph, options, &mut pending);
        collect_mixed_barrels(model, &graph, options, &mut pending);

        let findings = assign_finding_ids(pending);
        let violating_set: BTreeSet<&RepoPath> =
            findings.iter().map(|finding| &finding.path).collect();
        let mut counts_by_file = BTreeMap::new();
        let mut evaluated_files = 0usize;
        for (idx, file) in files.iter().enumerate() {
            if modes[idx].is_enabled() {
                evaluated_files += 1;
                let violated = usize::from(violating_set.contains(&file.path));
                counts_by_file.insert(file.path.clone(), (violated, 1));
            }
        }
        Some(ClientServerBoundaries {
            violating_files: violating_set.len(),
            evaluated_files,
            findings,
            counts_by_file,
        })
    }

    pub fn findings(&self) -> &[ClientServerBoundaryFinding] {
        &self.findings
    }

    pub fn by_package<'model>(
        &self,
        model: &'model SourceSetModel,
    ) -> BTreeMap<Package<'model>, (usize, usize)> {
        group_by_package(model, &self.counts_by_file, |target, delta| {
            target.0 += delta.0;
            target.1 += delta.1;
        })
    }

    pub fn ratio(&self) -> f64 {
        if self.evaluated_files == 0 {
            0.0
        } else {
            self.violating_files as f64 / self.evaluated_files as f64
        }
    }

    pub fn violating_files(&self) -> usize {
        self.violating_files
    }

    pub fn evaluated_files(&self) -> usize {
        self.evaluated_files
    }
}

fn package_mode_for_file(
    model: &SourceSetModel,
    path: &RepoPath,
    options: ClientServerBoundariesOptions<'_>,
) -> PackageMode {
    let profiles = active_profiles_for_package(
        options.framework_profiles_by_package,
        model.package_of_file(path),
    );
    if profiles.iter().any(|profile| profile == NEXTJS_PROFILE) {
        PackageMode::NextJs
    } else if profiles
        .iter()
        .any(|profile| VITE_PROFILES.contains(&profile.as_str()))
    {
        PackageMode::Vite
    } else if options.explicitly_enabled {
        PackageMode::ExplicitDefault
    } else {
        PackageMode::Disabled
    }
}

fn active_profiles_for_package<'a>(
    by_package: &'a BTreeMap<String, Vec<String>>,
    package: Package<'_>,
) -> &'a [String] {
    match package {
        Package::Root => by_package
            .get("")
            .or_else(|| by_package.get("."))
            .map(Vec::as_slice)
            .unwrap_or(&[]),
        Package::Member(root) => by_package
            .get(root.as_str())
            .map(Vec::as_slice)
            .unwrap_or(&[]),
    }
}

fn non_public_env_reads(
    reads: &[EnvRead],
    mode: PackageMode,
    configured_prefixes: Option<&[String]>,
) -> (Option<u32>, Vec<String>) {
    let mut first_line: Option<u32> = None;
    let mut vars = BTreeSet::new();
    for read in reads {
        if !mode.checks_source(read.source) {
            continue;
        }
        if is_public_env_read(read, mode, configured_prefixes) {
            continue;
        }
        first_line = Some(first_line.map_or(read.line, |prev| prev.min(read.line)));
        match &read.variable {
            Some(name) => {
                vars.insert(name.clone());
            }
            None => {
                vars.insert(read.source.label().to_owned());
            }
        }
    }
    (first_line, vars.into_iter().collect())
}

fn is_public_env_read(
    read: &EnvRead,
    mode: PackageMode,
    configured_prefixes: Option<&[String]>,
) -> bool {
    let Some(name) = read.variable.as_deref() else {
        return false;
    };
    let is_builtin = match read.source {
        EnvSource::ProcessEnv => PROCESS_ENV_BUILTINS.contains(&name),
        EnvSource::ImportMetaEnv => IMPORT_META_ENV_BUILTINS.contains(&name),
    };
    if is_builtin {
        return true;
    }
    match configured_prefixes {
        Some(prefixes) => prefixes.iter().any(|prefix| name.starts_with(prefix)),
        None => mode
            .default_prefixes()
            .iter()
            .any(|prefix| name.starts_with(prefix)),
    }
}

struct BoundaryGraph<'a> {
    files: &'a [&'a SourceFile],
    modes: &'a [PackageMode],
    facts: &'a [FileBoundaryFacts],
    index_of: &'a BTreeMap<&'a RepoPath, usize>,
    adjacency: &'a [Vec<usize>],
}

fn collect_server_env_leaks(
    graph: &BoundaryGraph<'_>,
    options: ClientServerBoundariesOptions<'_>,
    pending: &mut Vec<PendingFinding>,
) {
    for (client_idx, client_file) in graph.files.iter().enumerate() {
        let mode = graph.modes[client_idx];
        if !mode.is_enabled() || !graph.facts[client_idx].is_use_client {
            continue;
        }
        let parents = bfs_client_closure(client_idx, graph.facts, graph.adjacency);
        for &target_idx in parents.keys() {
            let (first_line, env_vars) = non_public_env_reads(
                &graph.facts[target_idx].env_reads,
                mode,
                options.public_env_prefixes,
            );
            if env_vars.is_empty() {
                continue;
            }
            let import_path = reconstruct_path(client_idx, target_idx, &parents, graph.files);
            let reading_path = graph.files[target_idx].path.clone();
            let vars_joined = env_vars.join(", ");
            let message = if target_idx == client_idx {
                format!("Client file reads non-public environment variable(s) {vars_joined}")
            } else {
                let chain = import_path
                    .iter()
                    .map(RepoPath::as_str)
                    .collect::<Vec<_>>()
                    .join(" -> ");
                format!(
                    "Client file reaches non-public environment variable(s) {vars_joined} in {reading_path} via {chain}"
                )
            };
            pending.push(PendingFinding {
                kind: ClientServerBoundaryFindingKind::ServerEnvLeak,
                path: client_file.path.clone(),
                message,
                details: ClientServerBoundaryDetails::ServerEnvLeak {
                    reading_file: reading_path,
                    line: first_line,
                    env_vars,
                    import_path,
                },
            });
        }
    }
}

fn bfs_client_closure(
    start: usize,
    facts: &[FileBoundaryFacts],
    adjacency: &[Vec<usize>],
) -> BTreeMap<usize, Option<usize>> {
    let mut parents = BTreeMap::new();
    let mut queue = VecDeque::new();
    parents.insert(start, None);
    queue.push_back(start);
    while let Some(current) = queue.pop_front() {
        for &next in &adjacency[current] {
            if facts[next].is_use_server || parents.contains_key(&next) {
                continue;
            }
            parents.insert(next, Some(current));
            queue.push_back(next);
        }
    }
    parents
}

fn reconstruct_path(
    start: usize,
    target: usize,
    parents: &BTreeMap<usize, Option<usize>>,
    files: &[&SourceFile],
) -> Vec<RepoPath> {
    let mut indices = Vec::new();
    let mut cursor = Some(target);
    while let Some(node) = cursor {
        indices.push(node);
        if node == start {
            break;
        }
        cursor = parents.get(&node).copied().flatten();
    }
    indices.reverse();
    indices
        .into_iter()
        .map(|idx| files[idx].path.clone())
        .collect()
}

fn collect_mixed_barrels(
    model: &SourceSetModel,
    graph: &BoundaryGraph<'_>,
    options: ClientServerBoundariesOptions<'_>,
    pending: &mut Vec<PendingFinding>,
) {
    let server_only = compute_server_only_modules(
        graph.files.len(),
        graph.modes,
        graph.facts,
        graph.adjacency,
        options,
    );
    let re_export_targets = index_re_export_targets(model, graph.facts, graph.index_of);

    for (barrel_idx, barrel_file) in graph.files.iter().enumerate() {
        if !graph.modes[barrel_idx].is_enabled() {
            continue;
        }
        let Some(targets) = re_export_targets.get(&barrel_idx) else {
            continue;
        };
        let mut client_exports = BTreeSet::new();
        let mut server_exports = BTreeSet::new();
        for &target_idx in targets {
            if target_idx == barrel_idx {
                continue;
            }
            if graph.facts[target_idx].is_use_client {
                client_exports.insert(graph.files[target_idx].path.clone());
            } else if server_only[target_idx] {
                server_exports.insert(graph.files[target_idx].path.clone());
            }
        }
        if client_exports.is_empty() || server_exports.is_empty() {
            continue;
        }
        let client_list: Vec<RepoPath> = client_exports.into_iter().collect();
        let server_list: Vec<RepoPath> = server_exports.into_iter().collect();
        let client_joined = client_list
            .iter()
            .map(RepoPath::as_str)
            .collect::<Vec<_>>()
            .join(", ");
        let server_joined = server_list
            .iter()
            .map(RepoPath::as_str)
            .collect::<Vec<_>>()
            .join(", ");
        let message = format!(
            "Barrel file re-exports both client ({client_joined}) and server-only ({server_joined}) modules"
        );
        pending.push(PendingFinding {
            kind: ClientServerBoundaryFindingKind::MixedClientServerBarrel,
            path: barrel_file.path.clone(),
            message,
            details: ClientServerBoundaryDetails::MixedClientServerBarrel {
                client_exports: client_list,
                server_exports: server_list,
            },
        });
    }
}

fn compute_server_only_modules(
    node_count: usize,
    modes: &[PackageMode],
    facts: &[FileBoundaryFacts],
    adjacency: &[Vec<usize>],
    options: ClientServerBoundariesOptions<'_>,
) -> Vec<bool> {
    let reverse = build_reverse_adjacency(node_count, adjacency);
    let mut server_only = vec![false; node_count];
    let mut queue = VecDeque::new();
    for idx in 0..node_count {
        if is_directly_server_only(modes[idx], &facts[idx], options.public_env_prefixes) {
            server_only[idx] = true;
            queue.push_back(idx);
        }
    }
    while let Some(node) = queue.pop_front() {
        for &importer in &reverse[node] {
            if !facts[importer].is_use_client && !server_only[importer] {
                server_only[importer] = true;
                queue.push_back(importer);
            }
        }
    }
    server_only
}

fn build_reverse_adjacency(node_count: usize, adjacency: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let mut reverse = vec![Vec::new(); node_count];
    for (from, neighbors) in adjacency.iter().enumerate() {
        for &to in neighbors {
            reverse[to].push(from);
        }
    }
    reverse
}

fn is_directly_server_only(
    mode: PackageMode,
    facts: &FileBoundaryFacts,
    configured_prefixes: Option<&[String]>,
) -> bool {
    if facts.is_use_client {
        return false;
    }
    if facts.is_use_server || facts.imports_server_only {
        return true;
    }
    mode.is_enabled()
        && !non_public_env_reads(&facts.env_reads, mode, configured_prefixes)
            .1
            .is_empty()
}

fn index_re_export_targets(
    model: &SourceSetModel,
    facts: &[FileBoundaryFacts],
    index_of: &BTreeMap<&RepoPath, usize>,
) -> BTreeMap<usize, BTreeSet<usize>> {
    let mut by_barrel: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    for runtime_import in &model.runtime_imports {
        let ImportResolution::Resolved(targets) = &runtime_import.resolution else {
            continue;
        };
        let Some(&barrel_idx) = index_of.get(&runtime_import.importer) else {
            continue;
        };
        if !facts[barrel_idx]
            .re_export_specifiers
            .iter()
            .any(|spec| spec == &runtime_import.specifier)
        {
            continue;
        }
        let entry = by_barrel.entry(barrel_idx).or_default();
        for target in targets {
            if let Some(&target_idx) = index_of.get(target) {
                entry.insert(target_idx);
            }
        }
    }
    by_barrel
}

fn assign_finding_ids(mut pending: Vec<PendingFinding>) -> Vec<ClientServerBoundaryFinding> {
    pending.sort_by(|left, right| {
        left.path
            .cmp(&right.path)
            .then_with(|| left.kind.cmp(&right.kind))
            .then_with(|| left.reading_file().cmp(&right.reading_file()))
    });
    let mut ids = FindingIds::new(Metric::ClientServerBoundaries);
    pending
        .into_iter()
        .map(|entry| {
            let mut content = vec![token_text_hash(entry.kind.key())];
            if let Some(reading_file) = entry.reading_file() {
                content.push(token_text_hash(reading_file.as_str()));
            }
            let (id, hashes) = ids.next_with_content_hash([&entry.path], content);
            ClientServerBoundaryFinding {
                id,
                context: FindingContext::from_hashes(hashes),
                kind: entry.kind,
                path: entry.path,
                message: entry.message,
                details: entry.details,
            }
        })
        .collect()
}
