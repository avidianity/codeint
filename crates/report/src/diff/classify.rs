use std::collections::{BTreeMap, BTreeSet, HashSet};

use codeint_config::{
    AnchorMatch, Baseline, FindingAnchor, FindingsShown, covered_clone_lines_for, match_anchors,
    remap_anchor_paths,
};
use codeint_model::{Metric, SourceSet, StableHasher};

use super::types::{
    BaseDiffEdits, CloneFamilyChanges, DependenciesChanges, DiffReportOptions, DuplicationChanges,
    ExternalMetricChanges, MetricChanges, SourceSetChanges,
};
use crate::baseline::{BaselineScope, BaselineWeight, BudgetedRatio, Identified};
use crate::measurement::{
    DependenciesMeasurement, MetricMeasurement, SourceSetMeasurement, rehydrate_anchors,
};
use crate::ownership::{OwnedFinding, OwnershipOptions};
use crate::{
    BoundaryFindingRow, CatalogOverrideRow, ClientServerBoundaryFindingRow, CloneFamilyFinding,
    CloneGroupFinding, CloneLocation, CognitiveComplexityFinding, Decimal,
    DivergedCloneSiblingFinding, ErodedFunctionFinding, ExportHygieneRow, ExternalMetricFinding,
    Findings, FlaggedLineRow, HazardLineRow, ImportCycleFinding, ImportedDependencyRow,
    OrphanFileRow, OversizedFileRow, OversizedFunctionRow, PackageCycleFinding, PolicyFindingRow,
    UnlistedBinaryRow, UnresolvedImportFindingRow, UnusedDependencyRow, UnusedExportRow,
    UnusedMemberRow, UnusedOptionalDependencyRow, clustered_clone_group_ids,
    unlisted_clone_family_group_ids,
};

trait FileAttributed {
    fn visit_files(&self, visit: &mut dyn FnMut(&str));
}

trait RenamePaths {
    fn rename_paths(&self) -> Vec<&str>;

    fn sort_rename_paths(&self) -> bool {
        false
    }
}

struct FindingWithBody<T> {
    finding: T,
    body_hash: Option<u64>,
}

impl<T: OwnedFinding> OwnedFinding for FindingWithBody<T> {
    fn owners(&self) -> &[String] {
        self.finding.owners()
    }

    fn assign_owners(&mut self, codeowners: &codeint_config::Codeowners) {
        self.finding.assign_owners(codeowners);
    }
}

fn attach_body_hashes<T: Identified>(
    findings: Vec<T>,
    anchors: Vec<FindingAnchor>,
    body_hashes: Vec<Option<u64>>,
) -> Vec<FindingWithBody<T>> {
    let rehydrated = rehydrate_anchors(findings, anchors);
    let has_hashes = rehydrated.len() == body_hashes.len();
    if has_hashes {
        rehydrated
            .into_iter()
            .zip(body_hashes)
            .map(|(finding, body_hash)| FindingWithBody { finding, body_hash })
            .collect()
    } else {
        rehydrated
            .into_iter()
            .map(|finding| FindingWithBody {
                finding,
                body_hash: None,
            })
            .collect()
    }
}

#[derive(Clone, Copy)]
struct ClassifyContext<'a> {
    shown: FindingsShown,
    ownership: OwnershipOptions<'a>,
    baseline: Option<BaselineScope<'a>>,
    renames: &'a BTreeMap<String, String>,
}

pub(super) fn source_set_changes(
    source_set: SourceSet,
    mut base: SourceSetMeasurement,
    mut head: SourceSetMeasurement,
    options: &DiffReportOptions<'_>,
) -> SourceSetChanges {
    let shown = options.findings;
    let ownership = options.ownership;
    let renames = &options.renames;
    let context = ClassifyContext {
        shown,
        ownership,
        baseline: options.baseline.map(|baseline| BaselineScope {
            baseline,
            source_set: Some(source_set),
        }),
        renames,
    };
    let keys: BTreeSet<String> = base
        .external_metrics
        .keys()
        .chain(head.external_metrics.keys())
        .cloned()
        .collect();
    let mut external_metrics = BTreeMap::new();
    for key in keys {
        let base_entry = base.external_metrics.remove(&key);
        let head_entry = head.external_metrics.remove(&key);
        let (name, description, metric_version) = match (&head_entry, &base_entry) {
            (Some(entry), _) | (None, Some(entry)) => (
                entry.name.clone(),
                entry.description.clone(),
                entry.metric_version,
            ),
            (None, None) => (key.clone(), String::new(), 1),
        };
        let base_measurement =
            base_entry.map_or_else(MetricMeasurement::default, |e| e.measurement);
        let head_measurement =
            head_entry.map_or_else(MetricMeasurement::default, |e| e.measurement);
        let changes = classify(
            &key,
            metric_version,
            base_measurement,
            head_measurement,
            context,
        );
        external_metrics.insert(
            key,
            ExternalMetricChanges {
                name,
                description,
                changes,
            },
        );
    }
    let import_cycles = classify_optional(
        Metric::ImportCycles.key(),
        Metric::ImportCycles.version(),
        base.import_cycles,
        head.import_cycles,
        context,
    );
    let boundaries = classify_optional(
        Metric::Boundaries.key(),
        Metric::Boundaries.version(),
        base.boundaries,
        head.boundaries,
        context,
    );
    let orphan_files = classify_optional(
        Metric::OrphanFiles.key(),
        Metric::OrphanFiles.version(),
        base.orphan_files,
        head.orphan_files,
        context,
    );
    let unresolved_imports = classify_optional(
        Metric::UnresolvedImports.key(),
        Metric::UnresolvedImports.version(),
        base.unresolved_imports,
        head.unresolved_imports,
        context,
    );
    let unused_exports = classify_optional(
        Metric::UnusedExports.key(),
        Metric::UnusedExports.version(),
        base.unused_exports,
        head.unused_exports,
        context,
    );
    let unused_members = classify_optional(
        Metric::UnusedMembers.key(),
        Metric::UnusedMembers.version(),
        base.unused_members,
        head.unused_members,
        context,
    );
    let export_hygiene = classify_optional(
        Metric::ExportHygiene.key(),
        Metric::ExportHygiene.version(),
        base.export_hygiene,
        head.export_hygiene,
        context,
    );
    let file_size = classify_optional(
        Metric::FileSize.key(),
        Metric::FileSize.version(),
        base.file_size,
        head.file_size,
        context,
    );
    let function_size = classify_optional(
        Metric::FunctionSize.key(),
        Metric::FunctionSize.version(),
        base.function_size,
        head.function_size,
        context,
    );
    let package_cycles = classify_optional(
        Metric::PackageCycles.key(),
        Metric::PackageCycles.version(),
        base.package_cycles.package_cycles,
        head.package_cycles.package_cycles,
        context,
    );
    let client_server_boundaries = classify_optional(
        Metric::ClientServerBoundaries.key(),
        Metric::ClientServerBoundaries.version(),
        base.extra_boundaries.client_server_boundaries,
        head.extra_boundaries.client_server_boundaries,
        context,
    );
    let hazards = classify_optional(
        Metric::Hazards.key(),
        Metric::Hazards.version(),
        base.hazards,
        head.hazards,
        context,
    );
    let policies = classify_optional(
        Metric::Policies.key(),
        Metric::Policies.version(),
        base.policies,
        head.policies,
        context,
    );
    let (duplication_groups, diverged_clone_siblings) = classify_duplication(
        base.duplication,
        head.duplication,
        context,
        options.diverged_clone_siblings,
        &options.base_edits,
    );
    let base_families = ownership.apply(attach_body_hashes(
        base.clone_families,
        base.clone_family_anchors,
        base.clone_family_body_hashes,
    ));
    let head_families = ownership.apply(attach_body_hashes(
        head.clone_families,
        head.clone_family_anchors,
        head.clone_family_body_hashes,
    ));
    let clone_families = if base_families.is_empty() && head_families.is_empty() {
        None
    } else {
        let head_family_rows: Vec<CloneFamilyFinding> = head_families
            .iter()
            .map(|item| item.finding.clone())
            .collect();
        let all_clustered = clustered_clone_group_ids(&head_family_rows);
        let (new_items, resolved_items, unchanged) =
            partition_diff("clone_families", base_families, head_families, renames);
        let new = Findings::worst_first(new_items.into_iter(), shown);
        let resolved = Findings::worst_first(resolved_items.into_iter(), shown);
        let unlisted_clone_family_group_ids = unlisted_clone_family_group_ids(
            &duplication_groups.new.listed,
            &new.listed,
            &all_clustered,
        );
        Some(CloneFamilyChanges {
            unchanged,
            new,
            resolved,
            unlisted_clone_family_group_ids,
        })
    };
    SourceSetChanges {
        erosion: classify(
            Metric::Erosion.key(),
            Metric::Erosion.version(),
            base.erosion,
            head.erosion,
            context,
        ),
        cognitive_complexity: classify(
            Metric::CognitiveComplexity.key(),
            Metric::CognitiveComplexity.version(),
            base.cognitive_complexity,
            head.cognitive_complexity,
            context,
        ),
        duplication: DuplicationChanges {
            groups: duplication_groups,
            clone_families,
            diverged_clone_siblings,
        },
        verbosity: classify(
            Metric::Verbosity.key(),
            Metric::Verbosity.version(),
            base.verbosity,
            head.verbosity,
            context,
        ),
        import_cycles,
        boundaries,
        orphan_files,
        unresolved_imports,
        unused_exports,
        unused_members,
        export_hygiene,
        file_size,
        function_size,
        extra_boundaries: super::types::ExtraBoundaryChanges {
            client_server_boundaries,
        },
        hazards,
        policies,
        package_cycles: super::types::PackageCyclesChangesSlot { package_cycles },
        external_metrics,
    }
}

pub(super) fn dependencies_changes(
    base: Option<DependenciesMeasurement>,
    head: Option<DependenciesMeasurement>,
    shown: FindingsShown,
    ownership: OwnershipOptions<'_>,
    baseline: Option<&Baseline>,
    renames: &BTreeMap<String, String>,
) -> Option<DependenciesChanges> {
    if base.is_none() && head.is_none() {
        return None;
    }
    let context = ClassifyContext {
        shown,
        ownership,
        baseline: baseline.map(|baseline| BaselineScope {
            baseline,
            source_set: None,
        }),
        renames,
    };
    let base = base.unwrap_or_default();
    let head = head.unwrap_or_default();
    Some(DependenciesChanges {
        unused_dependencies: classify(
            Metric::UnusedDependencies.key(),
            Metric::UnusedDependencies.version(),
            base.unused_dependencies,
            head.unused_dependencies,
            context,
        ),
        unlisted_dependencies: classify(
            Metric::UnlistedDependencies.key(),
            Metric::UnlistedDependencies.version(),
            base.unlisted_dependencies,
            head.unlisted_dependencies,
            context,
        ),
        dev_in_production_dependencies: classify(
            Metric::DevInProductionDependencies.key(),
            Metric::DevInProductionDependencies.version(),
            base.dev_in_production_dependencies,
            head.dev_in_production_dependencies,
            context,
        ),
        type_only_dependencies: classify(
            Metric::TypeOnlyDependencies.key(),
            Metric::TypeOnlyDependencies.version(),
            base.type_only_dependencies,
            head.type_only_dependencies,
            context,
        ),
        test_only_dependencies: classify(
            Metric::TestOnlyDependencies.key(),
            Metric::TestOnlyDependencies.version(),
            base.test_only_dependencies,
            head.test_only_dependencies,
            context,
        ),
        unused_optional_dependencies: classify(
            Metric::UnusedOptionalDependencies.key(),
            Metric::UnusedOptionalDependencies.version(),
            base.unused_optional_dependencies,
            head.unused_optional_dependencies,
            context,
        ),
        dependency_catalogs_and_overrides: classify(
            Metric::DependencyCatalogsAndOverrides.key(),
            Metric::DependencyCatalogsAndOverrides.version(),
            base.dependency_catalogs_and_overrides,
            head.dependency_catalogs_and_overrides,
            context,
        ),
        unlisted_binaries: classify(
            Metric::UnlistedBinaries.key(),
            Metric::UnlistedBinaries.version(),
            base.unlisted_binaries,
            head.unlisted_binaries,
            context,
        ),
    })
}

struct MetricChangesSummary {
    metric_version: u32,
    base_ratio: Decimal,
    head_ratio: Decimal,
    head_budgeted_ratio: BudgetedRatio,
    base_numerator: Decimal,
    head_numerator: Decimal,
    base_file_numerators: BTreeMap<String, Decimal>,
    head_file_numerators: BTreeMap<String, Decimal>,
    new_findings_by_file: BTreeMap<String, usize>,
    unchanged: usize,
}

fn classify_unbounded<
    T: Identified + OwnedFinding + FileAttributed + RenamePaths + BaselineWeight,
>(
    metric_key: &str,
    metric_version: u32,
    base: MetricMeasurement<T>,
    head: MetricMeasurement<T>,
    context: ClassifyContext<'_>,
) -> (MetricChangesSummary, Vec<T>, Vec<T>) {
    let base_ratio = Decimal::rounded(base.ratio);
    let head_ratio = Decimal::rounded(head.ratio);
    let base_numerator = Decimal::rounded(base.numerator);
    let head_numerator = Decimal::rounded(head.numerator);
    let base_file_numerators = remap_file_numerators(
        rounded_file_numerators(base.file_numerators),
        context.renames,
    );
    let head_file_numerators = rounded_file_numerators(head.file_numerators);
    let base_findings_all = attach_body_hashes(
        base.findings_worst_first,
        base.finding_anchors,
        base.finding_body_hashes,
    );
    let head_findings_all = attach_body_hashes(
        head.findings_worst_first,
        head.finding_anchors,
        head.finding_body_hashes,
    );
    let head_budgeted_ratio = head_budgeted_ratio(
        metric_key,
        head_ratio,
        &base_findings_all,
        &head_findings_all,
        context.baseline,
        context.renames,
    );
    let base_findings = context.ownership.apply(base_findings_all);
    let head_findings = context.ownership.apply(head_findings_all);
    let (new_items, resolved_items, unchanged) =
        partition_diff(metric_key, base_findings, head_findings, context.renames);
    let new_findings_by_file = count_findings_by_file(&new_items);
    let summary = MetricChangesSummary {
        metric_version,
        base_ratio,
        head_ratio,
        head_budgeted_ratio,
        base_numerator,
        head_numerator,
        base_file_numerators,
        head_file_numerators,
        new_findings_by_file,
        unchanged,
    };
    (summary, new_items, resolved_items)
}

fn finish_metric_changes<T>(
    summary: MetricChangesSummary,
    new_items: Vec<T>,
    resolved_items: Vec<T>,
    shown: FindingsShown,
) -> MetricChanges<T> {
    MetricChanges {
        metric_version: summary.metric_version,
        base_ratio: summary.base_ratio,
        head_ratio: summary.head_ratio,
        head_budgeted_ratio: summary.head_budgeted_ratio,
        base_numerator: summary.base_numerator,
        head_numerator: summary.head_numerator,
        base_file_numerators: summary.base_file_numerators,
        head_file_numerators: summary.head_file_numerators,
        new_findings_by_file: summary.new_findings_by_file,
        unchanged: summary.unchanged,
        new: Findings::worst_first(new_items.into_iter(), shown),
        resolved: Findings::worst_first(resolved_items.into_iter(), shown),
    }
}

fn classify<T: Identified + OwnedFinding + FileAttributed + RenamePaths + BaselineWeight>(
    metric_key: &str,
    metric_version: u32,
    base: MetricMeasurement<T>,
    head: MetricMeasurement<T>,
    context: ClassifyContext<'_>,
) -> MetricChanges<T> {
    let (summary, new_items, resolved_items) =
        classify_unbounded(metric_key, metric_version, base, head, context);
    finish_metric_changes(summary, new_items, resolved_items, context.shown)
}

fn classify_duplication(
    base: MetricMeasurement<CloneGroupFinding>,
    head: MetricMeasurement<CloneGroupFinding>,
    context: ClassifyContext<'_>,
    detect_diverged: bool,
    base_edits: &BaseDiffEdits,
) -> (
    MetricChanges<CloneGroupFinding>,
    Findings<DivergedCloneSiblingFinding>,
) {
    let (summary, new_items, resolved_items) = classify_unbounded(
        Metric::Duplication.key(),
        Metric::Duplication.version(),
        base,
        head,
        context,
    );
    let diverged = if detect_diverged {
        detect_diverged_clone_siblings(&resolved_items, context, base_edits)
    } else {
        Findings::listing(Vec::new(), 0)
    };
    (
        finish_metric_changes(summary, new_items, resolved_items, context.shown),
        diverged,
    )
}

fn detect_diverged_clone_siblings(
    resolved_groups: &[CloneGroupFinding],
    context: ClassifyContext<'_>,
    base_edits: &BaseDiffEdits,
) -> Findings<DivergedCloneSiblingFinding> {
    let items: Vec<DivergedCloneSiblingFinding> = resolved_groups
        .iter()
        .filter_map(|group| diverged_finding_for_group(group, context.renames, base_edits))
        .collect();
    let owned = context.ownership.apply(items);
    Findings::worst_first(owned.into_iter(), context.shown)
}

fn diverged_finding_for_group(
    group: &CloneGroupFinding,
    renames: &BTreeMap<String, String>,
    base_edits: &BaseDiffEdits,
) -> Option<DivergedCloneSiblingFinding> {
    let mut edited = Vec::new();
    let mut unchanged = Vec::new();
    for loc in &group.locations {
        if base_edits.deleted_files.contains(&loc.path) {
            continue;
        }
        let head_path = renames
            .get(&loc.path)
            .cloned()
            .unwrap_or_else(|| loc.path.clone());
        let head_location = CloneLocation {
            path: head_path,
            start_line: loc.start_line,
            end_line: loc.end_line,
        };
        let is_edited = base_edits
            .edited_files
            .get(&loc.path)
            .is_some_and(|edits| edits.overlaps(loc.start_line, loc.end_line));
        if is_edited {
            edited.push(head_location);
        } else {
            unchanged.push(head_location);
        }
    }
    if edited.is_empty() || unchanged.is_empty() {
        return None;
    }
    edited.sort();
    unchanged.sort();
    let id = diverged_clone_sibling_id(&group.id, &edited, &unchanged);
    Some(DivergedCloneSiblingFinding {
        id,
        base_clone_group_id: group.id.clone(),
        edited,
        unchanged,
        owners: Vec::new(),
    })
}

fn diverged_clone_sibling_id(
    base_clone_group_id: &str,
    edited: &[CloneLocation],
    unchanged: &[CloneLocation],
) -> String {
    let mut hasher = StableHasher::new()
        .write_bytes(b"codeint.diverged-clone-sibling.v1")
        .write_u64(base_clone_group_id.len() as u64)
        .write_bytes(base_clone_group_id.as_bytes())
        .write_u64(edited.len() as u64);
    for loc in edited {
        hasher = hash_clone_location(hasher, loc);
    }
    hasher = hasher.write_u64(unchanged.len() as u64);
    for loc in unchanged {
        hasher = hash_clone_location(hasher, loc);
    }
    format!("{:016x}", hasher.finish())
}

fn hash_clone_location(hasher: StableHasher, loc: &CloneLocation) -> StableHasher {
    hasher
        .write_u64(loc.path.len() as u64)
        .write_bytes(loc.path.as_bytes())
        .write_u64(u64::from(loc.start_line))
        .write_u64(u64::from(loc.end_line))
}

impl<T: Identified> Identified for FindingWithBody<T> {
    fn id(&self) -> &str {
        self.finding.id()
    }

    fn anchor(&self) -> FindingAnchor {
        self.finding.anchor()
    }

    fn set_anchor(&mut self, anchor: FindingAnchor) {
        self.finding.set_anchor(anchor);
    }
}

impl<T: BaselineWeight> BaselineWeight for FindingWithBody<T> {
    fn weight(rows: &[&Self]) -> f64 {
        let inner: Vec<&T> = rows.iter().map(|row| &row.finding).collect();
        T::weight(&inner)
    }
}

fn head_budgeted_ratio<T: Identified + RenamePaths + BaselineWeight>(
    metric_key: &str,
    head_ratio: Decimal,
    base_findings: &[FindingWithBody<T>],
    head_findings: &[FindingWithBody<T>],
    baseline: Option<BaselineScope<'_>>,
    renames: &BTreeMap<String, String>,
) -> BudgetedRatio {
    let Some(scope) = baseline else {
        return BudgetedRatio::from(head_ratio.0);
    };
    let retained = if renames.is_empty() {
        scope.retained_share(metric_key, head_findings)
    } else {
        let matched =
            match_findings_with_renames(metric_key, base_findings, head_findings, renames);
        let mut aliases: Vec<Option<FindingAnchor>> = vec![None; head_findings.len()];
        for (base_index, head_index) in matched.matched_pairs {
            aliases[head_index] = Some(base_findings[base_index].finding.anchor());
        }
        scope.retained_share_with_renames(metric_key, head_findings, &aliases, renames)
    };
    match retained {
        Some(share) => BudgetedRatio {
            ratio: Decimal::rounded(head_ratio.0 * share).0,
            non_baselined: true,
        },
        None => BudgetedRatio::from(head_ratio.0),
    }
}

fn partition_diff<T: Identified + RenamePaths>(
    metric_key: &str,
    base: Vec<FindingWithBody<T>>,
    head: Vec<FindingWithBody<T>>,
    renames: &BTreeMap<String, String>,
) -> (Vec<T>, Vec<T>, usize) {
    let matched = match_findings_with_renames(metric_key, &base, &head, renames);
    let mut unchanged = matched.matched_pairs.len();
    let base_matched = matched.matched_references(base.len());
    let mut head_matched = matched.matched_candidates(head.len());
    if metric_key == Metric::Duplication.key() && head_matched.iter().any(|&is_matched| !is_matched)
    {
        unchanged += mark_rekeyed_clone_groups(&base, &head, &mut head_matched, renames);
    }
    let new_items: Vec<T> = head
        .into_iter()
        .zip(head_matched)
        .filter_map(|(item, is_matched)| (!is_matched).then_some(item.finding))
        .collect();
    let resolved_items: Vec<T> = base
        .into_iter()
        .zip(base_matched)
        .filter_map(|(item, is_matched)| (!is_matched).then_some(item.finding))
        .collect();
    (new_items, resolved_items, unchanged)
}

fn mark_rekeyed_clone_groups<T: Identified>(
    base: &[FindingWithBody<T>],
    head: &[FindingWithBody<T>],
    head_matched: &mut [bool],
    renames: &BTreeMap<String, String>,
) -> usize {
    let base_anchors: Vec<FindingAnchor> = base.iter().map(|item| item.finding.anchor()).collect();
    if !base_anchors
        .iter()
        .any(|anchor| !anchor.clone_lines.is_empty())
    {
        return 0;
    }
    let head_anchors: Vec<FindingAnchor> = head.iter().map(|item| item.finding.anchor()).collect();
    let covered = covered_clone_lines_for(&base_anchors, &head_anchors, renames);
    let mut rekeyed = 0;
    for (matched, anchor) in head_matched.iter_mut().zip(&head_anchors) {
        if !*matched
            && !anchor.clone_lines.is_empty()
            && anchor.clone_lines.iter().all(|line| covered.contains(line))
        {
            *matched = true;
            rekeyed += 1;
        }
    }
    rekeyed
}

fn match_findings_with_renames<T: Identified + RenamePaths>(
    metric_key: &str,
    base: &[FindingWithBody<T>],
    head: &[FindingWithBody<T>],
    renames: &BTreeMap<String, String>,
) -> AnchorMatch {
    if renames.is_empty() {
        let base_anchors: Vec<FindingAnchor> =
            base.iter().map(|item| item.finding.anchor()).collect();
        let head_anchors: Vec<FindingAnchor> =
            head.iter().map(|item| item.finding.anchor()).collect();
        return match_anchors(&base_anchors, &head_anchors);
    }
    let destinations: HashSet<&str> = renames.values().map(String::as_str).collect();
    let base_anchors: Vec<FindingAnchor> = base
        .iter()
        .map(|item| base_anchor_for_rename(metric_key, item, renames))
        .collect();
    let head_anchors: Vec<FindingAnchor> = head
        .iter()
        .map(|item| head_anchor_for_rename(metric_key, item, &destinations))
        .collect();
    match_anchors(&base_anchors, &head_anchors)
}

fn base_anchor_for_rename<T: Identified + RenamePaths>(
    metric_key: &str,
    item: &FindingWithBody<T>,
    renames: &BTreeMap<String, String>,
) -> FindingAnchor {
    let paths = item.finding.rename_paths();
    let touches_rename = paths.iter().any(|path| renames.contains_key(*path));
    if !touches_rename {
        return item.finding.anchor();
    }
    let mut anchor = item.finding.anchor();
    if let Some(body_hash) = item.body_hash {
        let mut remapped_paths: Vec<String> = paths
            .into_iter()
            .map(|path| {
                renames
                    .get(path)
                    .cloned()
                    .unwrap_or_else(|| path.to_owned())
            })
            .collect();
        if item.finding.sort_rename_paths() {
            remapped_paths.sort();
        }
        anchor.content = Some(rename_matched_content_hash(
            metric_key,
            &remapped_paths,
            body_hash,
        ));
        anchor
    } else {
        remap_anchor_paths(&anchor, renames)
    }
}

fn head_anchor_for_rename<T: Identified + RenamePaths>(
    metric_key: &str,
    item: &FindingWithBody<T>,
    destinations: &HashSet<&str>,
) -> FindingAnchor {
    let paths = item.finding.rename_paths();
    let touches_rename = paths.iter().any(|path| destinations.contains(path));
    if !touches_rename {
        return item.finding.anchor();
    }
    let mut anchor = item.finding.anchor();
    if let Some(body_hash) = item.body_hash {
        let mut head_paths: Vec<String> = paths.into_iter().map(str::to_owned).collect();
        if item.finding.sort_rename_paths() {
            head_paths.sort();
        }
        anchor.content = Some(rename_matched_content_hash(
            metric_key,
            &head_paths,
            body_hash,
        ));
    }
    anchor
}

fn rename_matched_content_hash(metric_key: &str, paths: &[String], body_hash: u64) -> String {
    let mut hasher = StableHasher::new()
        .write_u64(metric_key.len() as u64)
        .write_bytes(metric_key.as_bytes());
    for path in paths {
        hasher = hasher
            .write_u64(path.len() as u64)
            .write_bytes(path.as_bytes());
    }
    let digest = hasher
        .write_u64(paths.len() as u64)
        .write_u64(body_hash)
        .finish();
    format!("renamed:{digest:016x}")
}

fn classify_optional<
    T: Identified + OwnedFinding + FileAttributed + RenamePaths + BaselineWeight,
>(
    metric_key: &str,
    metric_version: u32,
    base: Option<MetricMeasurement<T>>,
    head: Option<MetricMeasurement<T>>,
    context: ClassifyContext<'_>,
) -> Option<MetricChanges<T>> {
    match (base, head) {
        (None, None) => None,
        (base_metric, head_metric) => Some(classify(
            metric_key,
            metric_version,
            base_metric.unwrap_or_default(),
            head_metric.unwrap_or_default(),
            context,
        )),
    }
}

fn rounded_file_numerators(raw: BTreeMap<String, f64>) -> BTreeMap<String, Decimal> {
    raw.into_iter()
        .map(|(path, value)| (path, Decimal::rounded(value)))
        .collect()
}

fn remap_file_numerators(
    numerators: BTreeMap<String, Decimal>,
    renames: &BTreeMap<String, String>,
) -> BTreeMap<String, Decimal> {
    if renames.is_empty() {
        return numerators;
    }
    numerators
        .into_iter()
        .map(|(path, value)| {
            let key = renames.get(&path).cloned().unwrap_or(path);
            (key, value)
        })
        .collect()
}

fn count_findings_by_file<T: FileAttributed>(findings: &[T]) -> BTreeMap<String, usize> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for finding in findings {
        let mut unique: BTreeSet<String> = BTreeSet::new();
        finding.visit_files(&mut |path| {
            unique.insert(path.to_owned());
        });
        for path in unique {
            *counts.entry(path).or_insert(0) += 1;
        }
    }
    counts
}

macro_rules! impl_single_file_attributed {
    ($ty:ty, $field:ident) => {
        impl FileAttributed for $ty {
            fn visit_files(&self, visit: &mut dyn FnMut(&str)) {
                visit(self.$field.as_str());
            }
        }
    };
}

impl_single_file_attributed!(ErodedFunctionFinding, path);
impl_single_file_attributed!(CognitiveComplexityFinding, path);
impl_single_file_attributed!(FlaggedLineRow, path);
impl_single_file_attributed!(ExternalMetricFinding, path);
impl_single_file_attributed!(BoundaryFindingRow, importer);
impl_single_file_attributed!(UnusedDependencyRow, manifest);
impl_single_file_attributed!(UnusedOptionalDependencyRow, manifest);
impl_single_file_attributed!(CatalogOverrideRow, manifest);
impl_single_file_attributed!(OrphanFileRow, path);
impl_single_file_attributed!(UnresolvedImportFindingRow, importer);
impl_single_file_attributed!(UnusedExportRow, path);
impl_single_file_attributed!(UnusedMemberRow, path);
impl_single_file_attributed!(ExportHygieneRow, path);
impl_single_file_attributed!(OversizedFileRow, path);
impl_single_file_attributed!(OversizedFunctionRow, path);
impl_single_file_attributed!(ClientServerBoundaryFindingRow, path);
impl_single_file_attributed!(HazardLineRow, path);
impl_single_file_attributed!(PolicyFindingRow, path);

impl FileAttributed for CloneGroupFinding {
    fn visit_files(&self, visit: &mut dyn FnMut(&str)) {
        for location in &self.locations {
            visit(location.path.as_str());
        }
    }
}

impl FileAttributed for ImportCycleFinding {
    fn visit_files(&self, visit: &mut dyn FnMut(&str)) {
        for module in &self.modules {
            visit(module.as_str());
        }
    }
}

impl FileAttributed for PackageCycleFinding {
    fn visit_files(&self, visit: &mut dyn FnMut(&str)) {
        self.edges.iter().for_each(|edge| visit(&edge.from_file));
    }
}

impl FileAttributed for ImportedDependencyRow {
    fn visit_files(&self, visit: &mut dyn FnMut(&str)) {
        for importer in &self.importers {
            visit(importer.as_str());
        }
    }
}

impl FileAttributed for UnlistedBinaryRow {
    fn visit_files(&self, visit: &mut dyn FnMut(&str)) {
        visit(self.manifest.as_str());
        for script in &self.scripts {
            let path = script
                .split_once('#')
                .map_or(script.as_str(), |(path, _)| path);
            visit(path);
        }
    }
}

macro_rules! impl_single_rename_path {
    ($ty:ty, $field:ident) => {
        impl RenamePaths for $ty {
            fn rename_paths(&self) -> Vec<&str> {
                vec![self.$field.as_str()]
            }
        }
    };
}

impl_single_rename_path!(ErodedFunctionFinding, path);
impl_single_rename_path!(CognitiveComplexityFinding, path);
impl_single_rename_path!(FlaggedLineRow, path);
impl_single_rename_path!(ExternalMetricFinding, path);
impl_single_rename_path!(UnusedDependencyRow, manifest);
impl_single_rename_path!(UnusedOptionalDependencyRow, manifest);
impl_single_rename_path!(CatalogOverrideRow, manifest);
impl_single_rename_path!(ImportedDependencyRow, manifest);
impl_single_rename_path!(UnlistedBinaryRow, manifest);
impl_single_rename_path!(OrphanFileRow, path);
impl_single_rename_path!(UnresolvedImportFindingRow, importer);
impl_single_rename_path!(UnusedExportRow, path);
impl_single_rename_path!(UnusedMemberRow, path);
impl_single_rename_path!(ExportHygieneRow, path);
impl_single_rename_path!(OversizedFileRow, path);
impl_single_rename_path!(OversizedFunctionRow, path);
impl_single_rename_path!(ClientServerBoundaryFindingRow, path);
impl_single_rename_path!(HazardLineRow, path);
impl_single_rename_path!(PolicyFindingRow, path);

impl RenamePaths for CloneGroupFinding {
    fn rename_paths(&self) -> Vec<&str> {
        self.locations
            .iter()
            .map(|location| location.path.as_str())
            .collect()
    }

    fn sort_rename_paths(&self) -> bool {
        true
    }
}

impl RenamePaths for CloneFamilyFinding {
    fn rename_paths(&self) -> Vec<&str> {
        self.locations
            .iter()
            .map(|location| location.path.as_str())
            .collect()
    }

    fn sort_rename_paths(&self) -> bool {
        true
    }
}

impl RenamePaths for ImportCycleFinding {
    fn rename_paths(&self) -> Vec<&str> {
        self.modules.iter().map(String::as_str).collect()
    }

    fn sort_rename_paths(&self) -> bool {
        true
    }
}

impl RenamePaths for PackageCycleFinding {
    fn rename_paths(&self) -> Vec<&str> {
        Vec::new()
    }
}

impl RenamePaths for BoundaryFindingRow {
    fn rename_paths(&self) -> Vec<&str> {
        let mut paths = vec![self.importer.as_str()];
        if let Some(target) = self.target.as_deref() {
            paths.push(target);
        }
        paths
    }
}
