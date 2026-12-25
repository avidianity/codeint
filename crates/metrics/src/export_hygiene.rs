use std::collections::{BTreeMap, BTreeSet, HashSet};

use codeint_model::{
    CodeModel, FileExports, Metric, ReExportEdge, ReExportKind, RepoPath, SourceSet,
    token_text_hash,
};

use crate::finding_id::{FindingContext, FindingId, FindingIds};
use crate::orphan_files::{active_packages_of, is_evaluated_production_file};
use crate::unused_exports::{
    AnalyzedGraph, UnusedExportsPolicy, UsageState, analyze_graph, apply_imported_names,
    package_root_str,
};

pub use codeint_model::ExportHygieneRules;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExportHygieneKind {
    DuplicateExports,
    DuplicateExportAliases,
    PrivateTypeLeaks,
    TestOnlyExports,
}

impl ExportHygieneKind {
    pub const fn key(self) -> &'static str {
        use ExportHygieneKind::*;
        match self {
            DuplicateExports => "duplicate_exports",
            DuplicateExportAliases => "duplicate_export_aliases",
            PrivateTypeLeaks => "private_type_leaks",
            TestOnlyExports => "test_only_exports",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportHygieneFinding {
    pub id: FindingId,
    pub context: FindingContext,
    pub path: RepoPath,
    pub line: u32,
    pub name: String,
    pub kind: ExportHygieneKind,
    pub related_paths: Vec<RepoPath>,
    pub aliases: Vec<String>,
    pub leaked_type: Option<String>,
    pub test_importers: Vec<RepoPath>,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportHygiene {
    evaluated_exports: usize,
    findings: Vec<ExportHygieneFinding>,
}

struct PendingFinding {
    path: RepoPath,
    line: u32,
    name: String,
    kind: ExportHygieneKind,
    related_paths: Vec<RepoPath>,
    aliases: Vec<String>,
    leaked_type: Option<String>,
    test_importers: Vec<RepoPath>,
    message: String,
}

impl ExportHygiene {
    pub fn measure(
        model: &CodeModel,
        entry_points: &[RepoPath],
        explicit_entry_points: &[RepoPath],
        policy: &dyn UnusedExportsPolicy,
        rules: ExportHygieneRules,
    ) -> Option<ExportHygiene> {
        ExportHygiene::measure_filtered(
            model,
            entry_points,
            explicit_entry_points,
            policy,
            rules,
            |_| true,
        )
    }

    pub fn measure_filtered(
        model: &CodeModel,
        entry_points: &[RepoPath],
        explicit_entry_points: &[RepoPath],
        policy: &dyn UnusedExportsPolicy,
        rules: ExportHygieneRules,
        include_in_report: impl Fn(&RepoPath) -> bool,
    ) -> Option<ExportHygiene> {
        if !rules.any_enabled() || model.file_exports.is_empty() {
            return None;
        }
        let graph = analyze_graph(model, entry_points, explicit_entry_points, policy);
        if graph.roots.is_empty() {
            return None;
        }
        let (all_prod_indices, evaluated_indices, evaluated_exports) =
            collect_evaluated_files(model, &graph, &include_in_report);

        let mut pending = Vec::new();
        run_enabled_rules(
            RuleEvalContext {
                model,
                graph: &graph,
                all_prod_indices: &all_prod_indices,
                evaluated_indices: &evaluated_indices,
                policy,
                rules,
            },
            &include_in_report,
            &mut pending,
        );

        let denominator = evaluated_exports.max(pending.len());
        (denominator > 0).then(|| ExportHygiene {
            evaluated_exports: denominator,
            findings: assign_finding_ids(pending),
        })
    }

    pub fn merge(measurements: impl IntoIterator<Item = ExportHygiene>) -> Option<ExportHygiene> {
        let mut evaluated_exports = 0usize;
        let mut unique = BTreeMap::new();
        for item in measurements {
            evaluated_exports += item.evaluated_exports;
            for finding in item.findings {
                let key = (
                    finding.path.clone(),
                    finding.kind,
                    finding.name.clone(),
                    finding.leaked_type.clone(),
                );
                unique.entry(key).or_insert(finding);
            }
        }
        (evaluated_exports > 0).then(|| ExportHygiene {
            evaluated_exports,
            findings: unique.into_values().collect(),
        })
    }

    pub fn evaluated_exports(&self) -> usize {
        self.evaluated_exports
    }

    pub fn findings(&self) -> &[ExportHygieneFinding] {
        &self.findings
    }

    pub fn count_kind(&self, kind: ExportHygieneKind) -> usize {
        self.findings.iter().filter(|row| row.kind == kind).count()
    }

    pub fn ratio(&self) -> f64 {
        match self.evaluated_exports {
            0 => 0.0,
            total => (self.findings.len() as f64 / total as f64).min(1.0),
        }
    }
}

fn collect_evaluated_files(
    model: &CodeModel,
    graph: &AnalyzedGraph<'_>,
    include_in_report: &impl Fn(&RepoPath) -> bool,
) -> (Vec<usize>, Vec<usize>, usize) {
    let active_packages = active_packages_of(model, &graph.live);
    let mut all_prod = Vec::new();
    let mut evaluated = Vec::new();
    let mut evaluated_exports = 0usize;
    for (index, file) in model.files.iter().enumerate() {
        let Some(fe) = model.file_exports.get(&file.path) else {
            continue;
        };
        let excluded_tooling = graph.is_tooling[index] && !graph.explicit_roots.contains(&index);
        if !is_evaluated_production_file(
            model,
            file.model.source_set,
            excluded_tooling,
            &file.path,
            active_packages.as_ref(),
            &|_| true,
        ) {
            continue;
        }
        all_prod.push(index);
        if include_in_report(&file.path) {
            evaluated.push(index);
            evaluated_exports += fe.exports.len();
        }
    }
    (all_prod, evaluated, evaluated_exports)
}

struct RuleEvalContext<'a> {
    model: &'a CodeModel,
    graph: &'a AnalyzedGraph<'a>,
    all_prod_indices: &'a [usize],
    evaluated_indices: &'a [usize],
    policy: &'a dyn UnusedExportsPolicy,
    rules: ExportHygieneRules,
}

fn run_enabled_rules(
    ctx: RuleEvalContext<'_>,
    include_in_report: &impl Fn(&RepoPath) -> bool,
    pending: &mut Vec<PendingFinding>,
) {
    if ctx.rules.duplicate_exports {
        collect_duplicate_exports(ctx.model, ctx.all_prod_indices, include_in_report, pending);
    }
    if ctx.rules.duplicate_export_aliases || ctx.rules.private_type_leaks {
        collect_file_level_hygiene(
            ctx.model,
            ctx.evaluated_indices,
            ctx.rules.duplicate_export_aliases,
            ctx.rules.private_type_leaks,
            pending,
        );
    }
    if ctx.rules.test_only_exports {
        collect_test_only_exports(
            ctx.model,
            ctx.graph,
            ctx.evaluated_indices,
            ctx.policy,
            pending,
        );
    }
}

fn collect_duplicate_exports(
    model: &CodeModel,
    all_prod_indices: &[usize],
    include_in_report: &impl Fn(&RepoPath) -> bool,
    pending: &mut Vec<PendingFinding>,
) {
    let mut by_pkg_name: BTreeMap<(String, String), Vec<(RepoPath, u32)>> = BTreeMap::new();
    for &index in all_prod_indices {
        let path = &model.files[index].path;
        let Some(fe) = model.file_exports.get(path) else {
            continue;
        };
        let pkg = package_root_str(model.package_of_file(path)).to_owned();
        for export in &fe.exports {
            if !export.is_local_definition || export.name == "default" {
                continue;
            }
            by_pkg_name
                .entry((pkg.clone(), export.name.clone()))
                .or_default()
                .push((path.clone(), export.line));
        }
    }

    for ((_, name), mut sites) in by_pkg_name {
        sites.sort_by(|left, right| (&left.0, left.1).cmp(&(&right.0, right.1)));
        sites.dedup_by(|left, right| left.0 == right.0);
        if sites.len() < 2 {
            continue;
        }
        let reported_sites = sites.iter().filter(|(path, _)| {
            include_in_report(path) && !framework_reads_export(model, path, &name)
        });
        for (path, line) in reported_sites {
            let related_paths: Vec<RepoPath> = sites
                .iter()
                .filter(|(other, _)| other != path)
                .map(|(other, _)| other.clone())
                .collect();
            let others = related_paths
                .iter()
                .map(RepoPath::as_str)
                .collect::<Vec<_>>()
                .join(", ");
            pending.push(PendingFinding {
                path: path.clone(),
                line: *line,
                name: name.clone(),
                kind: ExportHygieneKind::DuplicateExports,
                related_paths,
                aliases: Vec::new(),
                leaked_type: None,
                test_importers: Vec::new(),
                message: format!("Duplicate export `{name}` in {path} (also defined in {others})"),
            });
        }
    }
}

fn framework_reads_export(model: &CodeModel, path: &RepoPath, name: &str) -> bool {
    model
        .framework_read_exports
        .get(path)
        .is_some_and(|names| names.contains(name))
}

fn collect_file_level_hygiene(
    model: &CodeModel,
    evaluated_indices: &[usize],
    check_aliases: bool,
    check_leaks: bool,
    pending: &mut Vec<PendingFinding>,
) {
    for &index in evaluated_indices {
        let path = &model.files[index].path;
        let Some(fe) = model.file_exports.get(path) else {
            continue;
        };
        if check_aliases {
            for alias in &fe.duplicate_export_aliases {
                let names = alias.aliases.join(", ");
                pending.push(PendingFinding {
                    path: path.clone(),
                    line: alias.line,
                    name: alias.binding.clone(),
                    kind: ExportHygieneKind::DuplicateExportAliases,
                    related_paths: Vec::new(),
                    aliases: alias.aliases.clone(),
                    leaked_type: None,
                    test_importers: Vec::new(),
                    message: format!(
                        "Binding `{}` in {path} is exported under multiple names: {names}",
                        alias.binding
                    ),
                });
            }
        }
        if check_leaks {
            for leak in &fe.private_type_leaks {
                pending.push(PendingFinding {
                    path: path.clone(),
                    line: leak.line,
                    name: leak.export_name.clone(),
                    kind: ExportHygieneKind::PrivateTypeLeaks,
                    related_paths: Vec::new(),
                    aliases: Vec::new(),
                    leaked_type: Some(leak.leaked_type.clone()),
                    test_importers: Vec::new(),
                    message: format!(
                        "Exported `{}` in {path} references unexported type `{}`",
                        leak.export_name, leak.leaked_type
                    ),
                });
            }
        }
    }
}

fn collect_test_only_exports(
    model: &CodeModel,
    graph: &AnalyzedGraph<'_>,
    evaluated_indices: &[usize],
    policy: &dyn UnusedExportsPolicy,
    pending: &mut Vec<PendingFinding>,
) {
    let fallback_prod_usage = graph
        .roots
        .is_empty()
        .then(|| propagate_source_set_usage(model, graph, SourceSet::Production, false));
    let test_usage = propagate_source_set_usage(model, graph, SourceSet::Test, true);

    let test_only_ctx = TestOnlyContext {
        model,
        graph,
        policy,
        fallback_prod_usage: fallback_prod_usage.as_ref(),
        test_usage: &test_usage,
    };

    for &index in evaluated_indices {
        let path = &model.files[index].path;
        let Some(fe) = model.file_exports.get(path) else {
            continue;
        };
        let file_kept = graph.roots.contains(&index)
            || policy.is_public_package(package_root_str(model.package_of_file(path)));
        if file_kept {
            continue;
        }
        for export in &fe.exports {
            if let Some(finding) = test_only_finding_for_export(&test_only_ctx, index, path, export)
            {
                pending.push(finding);
            }
        }
    }
}

struct TestOnlyContext<'a> {
    model: &'a CodeModel,
    graph: &'a AnalyzedGraph<'a>,
    policy: &'a dyn UnusedExportsPolicy,
    fallback_prod_usage: Option<&'a UsageState>,
    test_usage: &'a UsageState,
}

fn test_only_finding_for_export(
    ctx: &TestOnlyContext<'_>,
    index: usize,
    path: &RepoPath,
    export: &codeint_model::ExportSymbol,
) -> Option<PendingFinding> {
    let kept = ctx.policy.keep_tag(&export.tags).is_some()
        || (ctx.policy.ignore_exports_used_in_file() && export.used_in_file)
        || ctx.policy.is_ignored(path, &export.name);
    let used_in_prod = match ctx.fallback_prod_usage {
        Some(fallback) => fallback.is_used(index, &export.name),
        None => ctx.graph.live[index] && ctx.graph.usage.is_used(index, &export.name),
    };
    if kept || used_in_prod {
        return None;
    }
    let mut test_importers: Vec<RepoPath> = ctx
        .test_usage
        .importers_of(index, &export.name)
        .into_iter()
        .filter(|&imp| ctx.graph.source_sets[imp] == SourceSet::Test)
        .map(|imp| ctx.model.files[imp].path.clone())
        .collect();
    test_importers.sort();
    test_importers.dedup();
    if test_importers.is_empty() {
        return None;
    }
    let importer_list = test_importers
        .iter()
        .map(RepoPath::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    Some(PendingFinding {
        path: path.clone(),
        line: export.line,
        name: export.name.clone(),
        kind: ExportHygieneKind::TestOnlyExports,
        related_paths: Vec::new(),
        aliases: Vec::new(),
        leaked_type: None,
        test_importers,
        message: format!(
            "Exported `{}` in {path} is only imported by tests ({importer_list})",
            export.name
        ),
    })
}

fn propagate_source_set_usage(
    model: &CodeModel,
    graph: &AnalyzedGraph<'_>,
    seed_set: SourceSet,
    forward_original_importers: bool,
) -> UsageState {
    let mut state = UsageState::new(model.files.len());
    for (index, file) in model.files.iter().enumerate() {
        if graph.source_sets[index] != seed_set {
            continue;
        }
        let Some(fe) = model.file_exports.get(&file.path) else {
            continue;
        };
        for import in &fe.symbol_imports {
            for target_idx in graph.resolved_production_targets(&file.path, &import.specifier) {
                apply_imported_names(index, &file.path, target_idx, &import.names, &mut state);
            }
        }
    }
    let local_names = local_export_names(model);
    while propagate_re_exports_step(
        model,
        graph,
        &local_names,
        &mut state,
        forward_original_importers,
    ) {}
    state
}

fn local_export_names(model: &CodeModel) -> Vec<HashSet<&str>> {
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

fn propagate_re_exports_step(
    model: &CodeModel,
    graph: &AnalyzedGraph<'_>,
    local_names: &[HashSet<&str>],
    state: &mut UsageState,
    forward_original_importers: bool,
) -> bool {
    let mut changed = false;
    for (index, file) in model.files.iter().enumerate() {
        if graph.source_sets[index] != SourceSet::Production {
            continue;
        }
        let Some(fe) = model.file_exports.get(&file.path) else {
            continue;
        };
        if fe.re_exports.is_empty() {
            continue;
        }
        changed |= propagate_file_re_exports(
            index,
            &file.path,
            fe,
            &local_names[index],
            graph,
            state,
            forward_original_importers,
        );
    }
    changed
}

struct BarrelDemandSnapshot<'a> {
    barrel_idx: usize,
    barrel_path: &'a RepoPath,
    all_active: bool,
    non_default_active: bool,
    all_importers: BTreeSet<usize>,
    non_default_importers: BTreeSet<usize>,
    demanded_names: Vec<(String, BTreeSet<usize>)>,
    local_exports: &'a HashSet<&'a str>,
    forward_original_importers: bool,
}

impl BarrelDemandSnapshot<'_> {
    fn matching_importers(&self, exported_name: &str) -> Option<BTreeSet<usize>> {
        let mut importers = BTreeSet::new();
        let mut active = false;
        if self.all_active {
            active = true;
            importers.extend(self.all_importers.iter().copied());
        }
        if exported_name != "default" && self.non_default_active {
            active = true;
            importers.extend(self.non_default_importers.iter().copied());
        }
        if let Some((_, name_importers)) = self
            .demanded_names
            .iter()
            .find(|(name, _)| name == exported_name)
        {
            active = true;
            importers.extend(name_importers.iter().copied());
        }
        active.then_some(importers)
    }
}

fn propagate_file_re_exports(
    barrel_idx: usize,
    barrel_path: &RepoPath,
    fe: &FileExports,
    local_exports: &HashSet<&str>,
    graph: &AnalyzedGraph<'_>,
    state: &mut UsageState,
    forward_original_importers: bool,
) -> bool {
    let all_active = state.all[barrel_idx].active;
    let all_importers = state.all[barrel_idx].importers.clone();
    let mut non_default_importers = all_importers.clone();
    non_default_importers.extend(state.non_default[barrel_idx].importers.iter().copied());
    let demanded_names = state.by_name[barrel_idx]
        .iter()
        .filter(|(_, bucket)| bucket.active)
        .map(|(name, bucket)| (name.clone(), bucket.importers.clone()))
        .collect();
    let demand = BarrelDemandSnapshot {
        barrel_idx,
        barrel_path,
        all_active,
        non_default_active: all_active || state.non_default[barrel_idx].active,
        all_importers,
        non_default_importers,
        demanded_names,
        local_exports,
        forward_original_importers,
    };

    let mut changed = false;
    for re_export in &fe.re_exports {
        let targets = graph.resolved_production_targets(barrel_path, &re_export.specifier);
        for target_idx in targets {
            changed |= propagate_edge(re_export, target_idx, &demand, state);
        }
    }
    changed
}

fn propagate_edge(
    re_export: &ReExportEdge,
    target_idx: usize,
    demand: &BarrelDemandSnapshot<'_>,
    state: &mut UsageState,
) -> bool {
    match &re_export.kind {
        ReExportKind::Named {
            source_name,
            exported_name,
            ..
        } => {
            let Some(importers) = demand.matching_importers(exported_name) else {
                return false;
            };
            let reason = format!("re-exported as {exported_name} by {}", demand.barrel_path);
            mark_with_importers(
                &importers,
                demand.barrel_idx,
                demand.forward_original_importers,
                |imp| state.mark_name(target_idx, source_name, reason.clone(), Some(imp)),
            )
        }
        ReExportKind::All { .. } => {
            let mut changed = false;
            let reason = format!("re-exported via export * by {}", demand.barrel_path);
            if demand.non_default_active {
                changed |= mark_with_importers(
                    &demand.non_default_importers,
                    demand.barrel_idx,
                    demand.forward_original_importers,
                    |imp| state.mark_all_non_default(target_idx, reason.clone(), Some(imp)),
                );
            }
            for (name, importers) in &demand.demanded_names {
                if name != "default" && !demand.local_exports.contains(name.as_str()) {
                    changed |= mark_with_importers(
                        importers,
                        demand.barrel_idx,
                        demand.forward_original_importers,
                        |imp| state.mark_name(target_idx, name, reason.clone(), Some(imp)),
                    );
                }
            }
            changed
        }
        ReExportKind::Namespace { exported_name, .. } => {
            let Some(importers) = demand.matching_importers(exported_name) else {
                return false;
            };
            let reason = format!(
                "re-exported as namespace {exported_name} by {}",
                demand.barrel_path
            );
            mark_with_importers(
                &importers,
                demand.barrel_idx,
                demand.forward_original_importers,
                |imp| state.mark_all(target_idx, reason.clone(), Some(imp)),
            )
        }
    }
}

fn mark_with_importers(
    importers: &BTreeSet<usize>,
    barrel_idx: usize,
    forward_original: bool,
    mut mark_one: impl FnMut(usize) -> bool,
) -> bool {
    if !forward_original || importers.is_empty() {
        return mark_one(barrel_idx);
    }
    let mut changed = false;
    for &imp in importers {
        changed |= mark_one(imp);
    }
    changed
}

fn assign_finding_ids(mut pending: Vec<PendingFinding>) -> Vec<ExportHygieneFinding> {
    pending.sort_by(|left, right| {
        (
            &left.path,
            left.kind,
            &left.name,
            &left.leaked_type,
            left.line,
        )
            .cmp(&(
                &right.path,
                right.kind,
                &right.name,
                &right.leaked_type,
                right.line,
            ))
    });
    let mut ids = FindingIds::new(Metric::ExportHygiene);
    pending
        .into_iter()
        .map(|item| {
            let identity = match &item.leaked_type {
                Some(leaked) => format!("{}:{}:{leaked}", item.kind.key(), item.name),
                None => format!("{}:{}", item.kind.key(), item.name),
            };
            let (id, hashes) =
                ids.next_with_content_hash([&item.path], [token_text_hash(&identity)]);
            ExportHygieneFinding {
                id,
                context: FindingContext::from_hashes(hashes),
                path: item.path,
                line: item.line,
                name: item.name,
                kind: item.kind,
                related_paths: item.related_paths,
                aliases: item.aliases,
                leaked_type: item.leaked_type,
                test_importers: item.test_importers,
                message: item.message,
            }
        })
        .collect()
}
