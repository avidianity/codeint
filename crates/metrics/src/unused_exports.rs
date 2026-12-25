use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use codeint_model::{
    CodeModel, ExportKind, ExportSignatures, ExportSymbol, FileExports, ImportedNames, Metric,
    Package, ReExportEdge, ReExportKind, RepoPath, SourceSet, merge_export_resolutions,
    token_text_hash,
};

use crate::finding_id::{FindingContext, FindingId, FindingIds};
use crate::orphan_files::{
    ReachabilityInputs, active_packages_of, collect_reachability_inputs, collect_roots,
    is_evaluated_production_file, traverse_live,
};
use crate::signature_keepers::signature_keepers;

const DEFAULT_EXPORT: &str = "default";
const DEFAULT_KEEP_TAGS: [&str; 4] = ["public", "internal", "alpha", "beta"];

pub trait UnusedExportsPolicy {
    fn keep_tag(&self, tags: &[String]) -> Option<String>;
    fn is_ignored(&self, path: &RepoPath, export_name: &str) -> bool;
    fn ignore_exports_used_in_file(&self) -> bool;
    fn is_public_package(&self, package_root: &str) -> bool;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DefaultUnusedExportsPolicy;

pub(crate) struct ExportReachability<'a> {
    pub(crate) index_of: HashMap<&'a RepoPath, usize>,
    pub(crate) source_sets: Vec<SourceSet>,
    pub(crate) is_tooling: Vec<bool>,
    pub(crate) explicit_roots: HashSet<usize>,
    pub(crate) roots: BTreeSet<usize>,
    pub(crate) live: Vec<bool>,
    pub(crate) resolutions: BTreeMap<(RepoPath, String), Vec<RepoPath>>,
}

impl ExportReachability<'_> {
    pub(crate) fn evaluated_file_exports<'m>(
        &self,
        model: &'m CodeModel,
        active_packages: Option<&HashSet<codeint_model::Package<'_>>>,
        include_in_report: &impl Fn(&RepoPath) -> bool,
    ) -> Vec<(usize, &'m RepoPath, &'m FileExports)> {
        model
            .files
            .iter()
            .enumerate()
            .filter_map(|(index, file)| {
                let excluded_tooling =
                    self.is_tooling[index] && !self.explicit_roots.contains(&index);
                if !self.live[index]
                    || !is_evaluated_production_file(
                        model,
                        file.model.source_set,
                        excluded_tooling,
                        &file.path,
                        active_packages,
                        include_in_report,
                    )
                {
                    return None;
                }
                let fe = model.file_exports.get(&file.path)?;
                Some((index, &file.path, fe))
            })
            .collect()
    }
}

pub(crate) fn build_export_reachability<'a>(
    model: &'a CodeModel,
    entry_points: &[RepoPath],
    explicit_entry_points: &[RepoPath],
) -> Option<ExportReachability<'a>> {
    if model.file_exports.is_empty() {
        return None;
    }
    let ReachabilityInputs {
        index_of,
        source_sets,
        is_tooling,
        explicit_roots,
    } = collect_reachability_inputs(model, explicit_entry_points);
    let mut roots = collect_roots(
        &index_of,
        &source_sets,
        entry_points,
        &explicit_roots,
        &is_tooling,
    );
    add_program_start_roots(model, &source_sets, &is_tooling, &mut roots);
    if roots.is_empty() {
        return None;
    }
    let resolutions = merge_export_resolutions(&model.runtime_imports, &model.type_imports);
    let forward = build_forward_graph(model, &index_of, &source_sets, &resolutions);
    let live = traverse_live(&roots, &forward, &source_sets);
    Some(ExportReachability {
        index_of,
        source_sets,
        is_tooling,
        explicit_roots,
        roots,
        live,
        resolutions,
    })
}

pub(crate) fn merge_measured_findings<T, M>(
    measurements: impl IntoIterator<Item = M>,
    split: fn(M) -> (usize, Vec<T>),
) -> Option<(usize, Vec<T>)> {
    let mut total = 0usize;
    let mut findings = Vec::new();
    for item in measurements {
        let (count, items) = split(item);
        total += count;
        findings.extend(items);
    }
    (total > 0).then_some((total, findings))
}

pub(crate) fn match_default_keep_tag(tags: &[String]) -> Option<String> {
    tags.iter().find_map(|tag| {
        let normalized = tag.trim().trim_start_matches('@').to_ascii_lowercase();
        DEFAULT_KEEP_TAGS
            .contains(&normalized.as_str())
            .then_some(normalized)
    })
}

pub(crate) fn ratio_of(findings: usize, evaluated: usize) -> f64 {
    if evaluated > 0 {
        findings as f64 / evaluated as f64
    } else {
        0.0
    }
}

pub(crate) fn live_production_file_exports<'a>(
    model: &'a CodeModel,
    live: &'a [bool],
    source_sets: &'a [SourceSet],
) -> impl Iterator<Item = (usize, &'a RepoPath, &'a FileExports)> {
    model.files.iter().enumerate().filter_map(|(index, file)| {
        if !live[index] || source_sets[index] != SourceSet::Production {
            return None;
        }
        let fe = model.file_exports.get(&file.path)?;
        Some((index, &file.path, fe))
    })
}

impl UnusedExportsPolicy for DefaultUnusedExportsPolicy {
    fn keep_tag(&self, tags: &[String]) -> Option<String> {
        match_default_keep_tag(tags)
    }

    fn is_ignored(&self, _path: &RepoPath, _export_name: &str) -> bool {
        false
    }

    fn ignore_exports_used_in_file(&self) -> bool {
        false
    }

    fn is_public_package(&self, _package_root: &str) -> bool {
        false
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnusedExportFinding {
    pub id: FindingId,
    pub context: FindingContext,
    pub path: RepoPath,
    pub line: u32,
    pub name: String,
    pub kind: ExportKind,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnusedExports {
    evaluated_exports: usize,
    findings: Vec<UnusedExportFinding>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportTraceStatus {
    Used,
    Kept,
    Unused,
    UnreachableFile,
}

impl ExportTraceStatus {
    pub const fn key(self) -> &'static str {
        match self {
            ExportTraceStatus::Used => "used",
            ExportTraceStatus::Kept => "kept",
            ExportTraceStatus::Unused => "unused",
            ExportTraceStatus::UnreachableFile => "unreachable_file",
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ExportTraceError {
    #[error("file {path} has no extracted export metadata")]
    NoExportData { path: RepoPath },
    #[error("export {export:?} was not found in {path}")]
    UnknownExport { path: RepoPath, export: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportTraceResult {
    pub status: ExportTraceStatus,
    pub path: RepoPath,
    pub line: u32,
    pub export: String,
    pub kind: ExportKind,
    pub importers: Vec<RepoPath>,
    pub reasons: Vec<String>,
}

#[derive(Clone, Default)]
pub(crate) struct FlagBucket {
    pub(crate) active: bool,
    pub(crate) reasons: BTreeSet<String>,
    pub(crate) importers: BTreeSet<usize>,
}

impl FlagBucket {
    pub(crate) fn mark(&mut self, reason: String, importer: Option<usize>) -> bool {
        let mut changed = !self.active;
        self.active = true;
        changed |= self.reasons.insert(reason);
        if let Some(imp) = importer {
            changed |= self.importers.insert(imp);
        }
        changed
    }
}

pub(crate) struct UsageState {
    pub(crate) all: Vec<FlagBucket>,
    pub(crate) non_default: Vec<FlagBucket>,
    pub(crate) by_name: Vec<BTreeMap<String, FlagBucket>>,
}

impl UsageState {
    pub(crate) fn new(count: usize) -> Self {
        Self {
            all: (0..count).map(|_| FlagBucket::default()).collect(),
            non_default: (0..count).map(|_| FlagBucket::default()).collect(),
            by_name: vec![BTreeMap::new(); count],
        }
    }

    pub(crate) fn mark_all(
        &mut self,
        target: usize,
        reason: String,
        importer: Option<usize>,
    ) -> bool {
        self.all[target].mark(reason, importer)
    }

    pub(crate) fn mark_all_non_default(
        &mut self,
        target: usize,
        reason: String,
        importer: Option<usize>,
    ) -> bool {
        self.non_default[target].mark(reason, importer)
    }

    pub(crate) fn mark_name(
        &mut self,
        target: usize,
        name: &str,
        reason: String,
        importer: Option<usize>,
    ) -> bool {
        self.by_name[target]
            .entry(name.to_owned())
            .or_default()
            .mark(reason, importer)
    }

    pub(crate) fn is_used(&self, target: usize, name: &str) -> bool {
        self.all[target].active
            || (name != "default" && self.non_default[target].active)
            || self.by_name[target].contains_key(name)
    }

    pub(crate) fn importers_of(&self, target: usize, name: &str) -> BTreeSet<usize> {
        let mut out = BTreeSet::new();
        if self.all[target].active {
            out.extend(self.all[target].importers.iter().copied());
        }
        if name != "default" && self.non_default[target].active {
            out.extend(self.non_default[target].importers.iter().copied());
        }
        if let Some(bucket) = self.by_name[target].get(name)
            && bucket.active
        {
            out.extend(bucket.importers.iter().copied());
        }
        out
    }
}

pub(crate) struct AnalyzedGraph<'a> {
    pub(crate) index_of: HashMap<&'a RepoPath, usize>,
    pub(crate) source_sets: Vec<SourceSet>,
    pub(crate) is_tooling: Vec<bool>,
    pub(crate) explicit_roots: HashSet<usize>,
    pub(crate) roots: BTreeSet<usize>,
    pub(crate) live: Vec<bool>,
    pub(crate) resolutions: BTreeMap<(RepoPath, String), Vec<RepoPath>>,
    pub(crate) usage: UsageState,
}

impl AnalyzedGraph<'_> {
    pub(crate) fn resolved_production_targets(
        &self,
        importer: &RepoPath,
        specifier: &str,
    ) -> Vec<usize> {
        let Some(targets) = self
            .resolutions
            .get(&(importer.clone(), specifier.to_owned()))
        else {
            return Vec::new();
        };
        targets
            .iter()
            .filter_map(|target| {
                let &idx = self.index_of.get(target)?;
                (self.source_sets[idx] == SourceSet::Production).then_some(idx)
            })
            .collect()
    }
}

pub(crate) fn analyze_graph<'a>(
    model: &'a CodeModel,
    entry_points: &[RepoPath],
    explicit_entry_points: &[RepoPath],
    policy: &dyn UnusedExportsPolicy,
) -> AnalyzedGraph<'a> {
    let ReachabilityInputs {
        index_of,
        source_sets,
        is_tooling,
        explicit_roots,
    } = collect_reachability_inputs(model, explicit_entry_points);
    let mut roots = collect_roots(
        &index_of,
        &source_sets,
        entry_points,
        &explicit_roots,
        &is_tooling,
    );
    add_program_start_roots(model, &source_sets, &is_tooling, &mut roots);
    let resolutions = merge_export_resolutions(&model.runtime_imports, &model.type_imports);
    let forward = build_forward_graph(model, &index_of, &source_sets, &resolutions);
    let live = traverse_live(&roots, &forward, &source_sets);
    let usage = propagate_usage(
        model,
        &index_of,
        &source_sets,
        &roots,
        &live,
        &resolutions,
        policy,
    );

    AnalyzedGraph {
        index_of,
        source_sets,
        is_tooling,
        explicit_roots,
        roots,
        live,
        resolutions,
        usage,
    }
}

pub(crate) fn add_program_start_roots(
    model: &CodeModel,
    source_sets: &[SourceSet],
    is_tooling: &[bool],
    roots: &mut BTreeSet<usize>,
) {
    for (index, file) in model.files.iter().enumerate() {
        if file.model.program_start
            && source_sets[index] == SourceSet::Production
            && !is_tooling[index]
        {
            roots.insert(index);
        }
    }
}

impl UnusedExports {
    pub fn measure(
        model: &CodeModel,
        entry_points: &[RepoPath],
        explicit_entry_points: &[RepoPath],
        policy: &dyn UnusedExportsPolicy,
    ) -> Option<UnusedExports> {
        UnusedExports::measure_filtered(model, entry_points, explicit_entry_points, policy, |_| {
            true
        })
    }

    pub fn measure_filtered(
        model: &CodeModel,
        entry_points: &[RepoPath],
        explicit_entry_points: &[RepoPath],
        policy: &dyn UnusedExportsPolicy,
        include_in_report: impl Fn(&RepoPath) -> bool,
    ) -> Option<UnusedExports> {
        if model.file_exports.is_empty() {
            return None;
        }
        let graph = analyze_graph(model, entry_points, explicit_entry_points, policy);
        if graph.roots.is_empty() {
            return None;
        }
        let active_packages = active_packages_of(model, &graph.live);
        let mut evaluated_exports = 0usize;
        let mut pending = Vec::new();
        for (index, file) in model.files.iter().enumerate() {
            let excluded_tooling =
                graph.is_tooling[index] && !graph.explicit_roots.contains(&index);
            if !graph.live[index]
                || !is_evaluated_production_file(
                    model,
                    file.model.source_set,
                    excluded_tooling,
                    &file.path,
                    active_packages.as_ref(),
                    &include_in_report,
                )
            {
                continue;
            }
            if let Some(file_exports) = model.file_exports.get(&file.path) {
                evaluated_exports += collect_file_unused_exports(
                    index,
                    &file.path,
                    file_exports,
                    model,
                    &graph,
                    policy,
                    &mut pending,
                );
            }
        }
        (evaluated_exports > 0).then(|| UnusedExports {
            evaluated_exports,
            findings: assign_finding_ids(pending),
        })
    }

    pub fn merge(measurements: impl IntoIterator<Item = UnusedExports>) -> Option<UnusedExports> {
        let (evaluated_exports, mut findings) =
            merge_measured_findings(measurements, |item| (item.evaluated_exports, item.findings))?;
        findings.sort_by(|left, right| {
            (&left.path, &left.name, left.line).cmp(&(&right.path, &right.name, right.line))
        });
        findings.dedup_by(|left, right| left.path == right.path && left.name == right.name);
        Some(UnusedExports {
            evaluated_exports,
            findings,
        })
    }

    pub fn ratio(&self) -> f64 {
        ratio_of(self.findings.len(), self.evaluated_exports)
    }

    pub fn evaluated_exports(&self) -> usize {
        self.evaluated_exports
    }

    pub fn findings(&self) -> &[UnusedExportFinding] {
        &self.findings
    }

    pub fn value_count(&self) -> usize {
        self.count_kind(ExportKind::Value)
    }

    pub fn type_count(&self) -> usize {
        self.count_kind(ExportKind::Type)
    }

    fn count_kind(&self, kind: ExportKind) -> usize {
        self.findings
            .iter()
            .filter(|finding| finding.kind == kind)
            .count()
    }
}

fn collect_file_unused_exports(
    index: usize,
    path: &RepoPath,
    file_exports: &FileExports,
    model: &CodeModel,
    graph: &AnalyzedGraph<'_>,
    policy: &dyn UnusedExportsPolicy,
    pending: &mut Vec<(RepoPath, u32, String, ExportKind)>,
) -> usize {
    let file_kept = graph.roots.contains(&index)
        || policy.is_public_package(package_root_str(model.package_of_file(path)));
    if !file_kept {
        let unused = exports_without_a_use(index, path, file_exports, graph, policy);
        let keepers = keepers_of_unused(index, file_exports, graph, &unused);
        pending.extend(
            unused
                .values()
                .filter_map(|export| unused_part(export, &file_exports.signatures, &keepers))
                .map(|(export, line, kind)| (path.clone(), line, export.name.clone(), kind)),
        );
    }
    file_exports.exports.len()
}

fn unused_part<'a>(
    export: &'a ExportSymbol,
    signatures: &ExportSignatures,
    keepers: &BTreeMap<&str, &str>,
) -> Option<(&'a ExportSymbol, u32, ExportKind)> {
    if !keepers.contains_key(export.name.as_str()) {
        return Some((export, export.line, export.kind));
    }
    let value_line = signatures.value_lines_beside_types.get(&export.name)?;
    Some((export, *value_line, ExportKind::Value))
}

fn exports_without_a_use<'a>(
    index: usize,
    path: &RepoPath,
    file_exports: &'a FileExports,
    graph: &AnalyzedGraph<'_>,
    policy: &dyn UnusedExportsPolicy,
) -> BTreeMap<&'a str, &'a ExportSymbol> {
    file_exports
        .exports
        .iter()
        .filter(|export| {
            !graph.usage.is_used(index, &export.name)
                && policy.keep_tag(&export.tags).is_none()
                && !(policy.ignore_exports_used_in_file() && export.used_in_file)
                && !policy.is_ignored(path, &export.name)
        })
        .map(|export| (export.name.as_str(), export))
        .collect()
}

fn keepers_of_unused<'a>(
    index: usize,
    file_exports: &'a FileExports,
    graph: &AnalyzedGraph<'_>,
    unused: &BTreeMap<&str, &ExportSymbol>,
) -> BTreeMap<&'a str, &'a str> {
    let kept: HashSet<&str> = file_exports
        .exports
        .iter()
        .map(|export| export.name.as_str())
        .filter(|name| !unused.contains_key(name))
        .chain(
            graph
                .usage
                .is_used(index, DEFAULT_EXPORT)
                .then_some(DEFAULT_EXPORT),
        )
        .collect();
    signature_keepers(&file_exports.signatures, &kept)
}

pub fn trace_export(
    model: &CodeModel,
    entry_points: &[RepoPath],
    explicit_entry_points: &[RepoPath],
    policy: &dyn UnusedExportsPolicy,
    path: &RepoPath,
    export_name: &str,
) -> Result<ExportTraceResult, ExportTraceError> {
    let file_exports = model
        .file_exports
        .get(path)
        .ok_or_else(|| ExportTraceError::NoExportData { path: path.clone() })?;
    let export = file_exports
        .exports
        .iter()
        .find(|item| item.name == export_name)
        .ok_or_else(|| ExportTraceError::UnknownExport {
            path: path.clone(),
            export: export_name.to_owned(),
        })?;
    let graph = analyze_graph(model, entry_points, explicit_entry_points, policy);
    let Some(&index) = graph.index_of.get(path) else {
        return Err(ExportTraceError::NoExportData { path: path.clone() });
    };
    if !graph.live[index] && !graph.roots.is_empty() {
        return Ok(ExportTraceResult {
            path: path.clone(),
            export: export.name.clone(),
            kind: export.kind,
            line: export.line,
            status: ExportTraceStatus::UnreachableFile,
            reasons: vec!["file is not reachable from any Production entry point".to_owned()],
            importers: Vec::new(),
        });
    }
    let keep_reasons = collect_keep_reasons(model, &graph, policy, index, path, export);
    let (mut used_reasons, importer_indices) =
        collect_usage_reasons(&graph.usage, index, &export.name);
    let (status, reasons) = if !used_reasons.is_empty() {
        used_reasons.extend(keep_reasons);
        (ExportTraceStatus::Used, used_reasons)
    } else if !keep_reasons.is_empty() {
        (ExportTraceStatus::Kept, keep_reasons)
    } else {
        let unused = exports_without_a_use(index, path, file_exports, &graph, policy);
        let keepers = keepers_of_unused(index, file_exports, &graph, &unused);
        trace_without_a_use(export, &file_exports.signatures, &keepers)
    };
    let mut importers: Vec<RepoPath> = importer_indices
        .into_iter()
        .map(|idx| model.files[idx].path.clone())
        .collect();
    importers.sort();
    importers.dedup();
    Ok(ExportTraceResult {
        path: path.clone(),
        export: export.name.clone(),
        kind: export.kind,
        line: export.line,
        status,
        reasons,
        importers,
    })
}

fn trace_without_a_use(
    export: &ExportSymbol,
    signatures: &ExportSignatures,
    keepers: &BTreeMap<&str, &str>,
) -> (ExportTraceStatus, Vec<String>) {
    let no_import = "no reachable Production file imports this export".to_owned();
    let Some(keeper) = keepers.get(export.name.as_str()) else {
        return (ExportTraceStatus::Unused, vec![no_import]);
    };
    let kept_type = format!("named in the signature of export {keeper:?}");
    if signatures
        .value_lines_beside_types
        .contains_key(&export.name)
    {
        let kept_type = format!("only its type is {kept_type}");
        return (ExportTraceStatus::Unused, vec![no_import, kept_type]);
    }
    (ExportTraceStatus::Kept, vec![kept_type])
}

fn collect_keep_reasons(
    model: &CodeModel,
    graph: &AnalyzedGraph<'_>,
    policy: &dyn UnusedExportsPolicy,
    index: usize,
    path: &RepoPath,
    export: &ExportSymbol,
) -> Vec<String> {
    let mut reasons = Vec::new();
    if graph.roots.contains(&index) {
        reasons.push("file is a Production entry point".to_owned());
    }
    let pkg_root = package_root_str(model.package_of_file(path));
    if policy.is_public_package(pkg_root) {
        reasons.push(format!("package {pkg_root:?} is listed in public_packages"));
    }
    if let Some(tag) = policy.keep_tag(&export.tags) {
        reasons.push(format!("kept by JSDoc tag @{tag}"));
    }
    if policy.ignore_exports_used_in_file() && export.used_in_file {
        reasons
            .push("kept by ignore_exports_used_in_file (referenced in declaring file)".to_owned());
    }
    if policy.is_ignored(path, &export.name) {
        reasons.push("kept by unused_exports.ignore".to_owned());
    }
    reasons
}

fn collect_usage_reasons(
    usage: &UsageState,
    index: usize,
    export_name: &str,
) -> (Vec<String>, BTreeSet<usize>) {
    let mut reasons = Vec::new();
    let mut importers = BTreeSet::new();
    let mut extend_from = |bucket: &FlagBucket| {
        if bucket.active {
            reasons.extend(bucket.reasons.iter().cloned());
            importers.extend(bucket.importers.iter().copied());
        }
    };
    extend_from(&usage.all[index]);
    if export_name != "default" {
        extend_from(&usage.non_default[index]);
    }
    if let Some(bucket) = usage.by_name[index].get(export_name) {
        extend_from(bucket);
    }
    (reasons, importers)
}

pub(crate) fn build_forward_graph(
    model: &CodeModel,
    index_of: &HashMap<&RepoPath, usize>,
    source_sets: &[SourceSet],
    resolutions: &BTreeMap<(RepoPath, String), Vec<RepoPath>>,
) -> Vec<Vec<usize>> {
    let mut forward = vec![Vec::new(); model.files.len()];
    for ((importer, _), targets) in resolutions {
        let Some(&from) = index_of.get(importer) else {
            continue;
        };
        if source_sets[from] == SourceSet::Test {
            continue;
        }
        for target in targets {
            if let Some(&to) = index_of.get(target)
                && source_sets[to] != SourceSet::Test
            {
                forward[from].push(to);
            }
        }
    }
    for edges in &mut forward {
        edges.sort_unstable();
        edges.dedup();
    }
    forward
}

fn propagate_usage(
    model: &CodeModel,
    index_of: &HashMap<&RepoPath, usize>,
    source_sets: &[SourceSet],
    roots: &BTreeSet<usize>,
    live: &[bool],
    resolutions: &BTreeMap<(RepoPath, String), Vec<RepoPath>>,
    policy: &dyn UnusedExportsPolicy,
) -> UsageState {
    let mut state = UsageState::new(model.files.len());
    let local_export_names = collect_local_export_names(model);
    let ctx = PropagateContext {
        index_of,
        source_sets,
        resolutions,
        policy,
    };
    for (index, path, fe) in live_production_file_exports(model, live, source_sets) {
        seed_direct_imports(index, path, fe, &ctx, &mut state);
    }
    while run_re_export_pass(
        model,
        source_sets,
        roots,
        live,
        &local_export_names,
        &ctx,
        &mut state,
    ) {}
    state
}

fn run_re_export_pass(
    model: &CodeModel,
    source_sets: &[SourceSet],
    roots: &BTreeSet<usize>,
    live: &[bool],
    local_export_names: &[HashSet<&str>],
    ctx: &PropagateContext<'_>,
    state: &mut UsageState,
) -> bool {
    let mut changed = false;
    for (index, path, fe) in live_production_file_exports(model, live, source_sets) {
        if fe.re_exports.is_empty() {
            continue;
        }
        let file_is_public = roots.contains(&index)
            || ctx
                .policy
                .is_public_package(package_root_str(model.package_of_file(path)));
        changed |= propagate_file_re_exports(
            index,
            path,
            fe,
            file_is_public,
            &local_export_names[index],
            ctx,
            state,
        );
    }
    changed
}

fn seed_direct_imports(
    importer_idx: usize,
    importer_path: &RepoPath,
    file_exports: &FileExports,
    ctx: &PropagateContext<'_>,
    state: &mut UsageState,
) {
    for import in &file_exports.symbol_imports {
        for target_idx in resolved_production_targets(importer_path, &import.specifier, ctx) {
            apply_imported_names(
                importer_idx,
                importer_path,
                target_idx,
                &import.names,
                state,
            );
        }
    }
}

pub(crate) fn apply_imported_names(
    importer_idx: usize,
    importer_path: &RepoPath,
    target_idx: usize,
    names: &ImportedNames,
    state: &mut UsageState,
) {
    match names {
        ImportedNames::All => {
            state.mark_all(
                target_idx,
                format!("imported dynamically or via require by {importer_path}"),
                Some(importer_idx),
            );
        }
        ImportedNames::Named(list) => {
            for name in list {
                state.mark_name(
                    target_idx,
                    name,
                    format!("imported by {importer_path}"),
                    Some(importer_idx),
                );
            }
        }
        ImportedNames::Namespace { members, escapes } => {
            if *escapes {
                state.mark_all(
                    target_idx,
                    format!("imported as escaping namespace by {importer_path}"),
                    Some(importer_idx),
                );
            } else {
                for member in members {
                    state.mark_name(
                        target_idx,
                        member,
                        format!("accessed via namespace import in {importer_path}"),
                        Some(importer_idx),
                    );
                }
            }
        }
    }
}

struct PropagateContext<'a> {
    index_of: &'a HashMap<&'a RepoPath, usize>,
    source_sets: &'a [SourceSet],
    resolutions: &'a BTreeMap<(RepoPath, String), Vec<RepoPath>>,
    policy: &'a dyn UnusedExportsPolicy,
}

fn resolved_production_targets<'a>(
    importer: &RepoPath,
    specifier: &str,
    ctx: &'a PropagateContext<'a>,
) -> Vec<usize> {
    let Some(targets) = ctx
        .resolutions
        .get(&(importer.clone(), specifier.to_owned()))
    else {
        return Vec::new();
    };
    targets
        .iter()
        .filter_map(|target| {
            let &idx = ctx.index_of.get(target)?;
            (ctx.source_sets[idx] == SourceSet::Production).then_some(idx)
        })
        .collect()
}

struct BarrelDemand<'a> {
    idx: usize,
    path: &'a RepoPath,
    all: bool,
    non_default: bool,
    names: Vec<String>,
    local_exports: &'a HashSet<&'a str>,
}

impl BarrelDemand<'_> {
    fn needs(&self, exported_name: &str, tag_kept: bool, policy: &dyn UnusedExportsPolicy) -> bool {
        self.all
            || (exported_name != "default" && self.non_default)
            || self.names.iter().any(|name| name == exported_name)
            || tag_kept
            || policy.is_ignored(self.path, exported_name)
    }
}

fn propagate_file_re_exports(
    barrel_idx: usize,
    barrel_path: &RepoPath,
    file_exports: &FileExports,
    barrel_is_public: bool,
    local_exports: &HashSet<&str>,
    ctx: &PropagateContext<'_>,
    state: &mut UsageState,
) -> bool {
    let barrel_all = barrel_is_public || state.all[barrel_idx].active;
    let demand = BarrelDemand {
        idx: barrel_idx,
        path: barrel_path,
        all: barrel_all,
        non_default: barrel_all || state.non_default[barrel_idx].active,
        names: state.by_name[barrel_idx].keys().cloned().collect(),
        local_exports,
    };
    let mut changed = false;
    for re_export in &file_exports.re_exports {
        changed |= propagate_one_re_export(re_export, &demand, ctx, state);
    }
    changed
}

fn propagate_one_re_export(
    re_export: &ReExportEdge,
    demand: &BarrelDemand<'_>,
    ctx: &PropagateContext<'_>,
    state: &mut UsageState,
) -> bool {
    let targets = resolved_production_targets(demand.path, &re_export.specifier, ctx);
    let tag_kept = ctx.policy.keep_tag(&re_export.tags).is_some();
    let mut changed = false;
    for target_idx in targets {
        changed |= match &re_export.kind {
            ReExportKind::Named {
                source_name,
                exported_name,
                ..
            } => {
                if demand.needs(exported_name, tag_kept, ctx.policy) {
                    state.mark_name(
                        target_idx,
                        source_name,
                        format!("re-exported as {exported_name} by {}", demand.path),
                        Some(demand.idx),
                    )
                } else {
                    false
                }
            }
            ReExportKind::All { .. } => {
                propagate_star_re_export(target_idx, tag_kept, demand, state)
            }
            ReExportKind::Namespace { exported_name, .. } => {
                if demand.needs(exported_name, tag_kept, ctx.policy) {
                    state.mark_all(
                        target_idx,
                        format!(
                            "re-exported as namespace {exported_name} by {}",
                            demand.path
                        ),
                        Some(demand.idx),
                    )
                } else {
                    false
                }
            }
        };
    }
    changed
}

fn propagate_star_re_export(
    target_idx: usize,
    tag_kept: bool,
    demand: &BarrelDemand<'_>,
    state: &mut UsageState,
) -> bool {
    let mut changed = false;
    if demand.non_default || tag_kept {
        changed |= state.mark_all_non_default(
            target_idx,
            format!("re-exported via export * by {}", demand.path),
            Some(demand.idx),
        );
    }
    for name in &demand.names {
        if name != "default" && !demand.local_exports.contains(name.as_str()) {
            changed |= state.mark_name(
                target_idx,
                name,
                format!("re-exported via export * by {}", demand.path),
                Some(demand.idx),
            );
        }
    }
    changed
}

pub(crate) fn collect_local_export_names(model: &CodeModel) -> Vec<HashSet<&str>> {
    model
        .files
        .iter()
        .map(|file| {
            model
                .file_exports
                .get(&file.path)
                .map(|fe| fe.exports.iter().map(|e| e.name.as_str()).collect())
                .unwrap_or_default()
        })
        .collect()
}
pub(crate) fn package_root_str(package: Package<'_>) -> &str {
    match package {
        Package::Root => "",
        Package::Member(root) => root.as_str(),
    }
}

fn assign_finding_ids(
    mut pending: Vec<(RepoPath, u32, String, ExportKind)>,
) -> Vec<UnusedExportFinding> {
    pending.sort_by(|left, right| (&left.0, &left.2, left.1).cmp(&(&right.0, &right.2, right.1)));
    let mut ids = FindingIds::new(Metric::UnusedExports);
    pending
        .into_iter()
        .map(|(path, line, name, kind)| {
            let (id, hashes) = ids.next_with_content_hash([&path], [token_text_hash(&name)]);
            let message = format!("Unused exported {} `{name}` in {path}", kind.key());
            UnusedExportFinding {
                id,
                context: FindingContext::from_hashes(hashes),
                path,
                line,
                name,
                kind,
                message,
            }
        })
        .collect()
}
