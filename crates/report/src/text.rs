use std::fmt::Write as _;

use codeint_model::{Metric, SourceSet};

use crate::{
    BoundaryFindingRow, BudgetFailure, CatalogOverrideRow, ClientServerBoundaryFindingRow,
    CloneFamilyFinding, CloneGroupFinding, CloneLocation, CognitiveComplexityFinding,
    CrapFindingRow, DependenciesSection, DivergedCloneSiblingFinding, ErodedFunctionFinding,
    ExportHygieneRow, ExternalMetricFinding, FileDiagnosticEntry, Findings, FlaggedLineRow,
    HazardLineRow, ImportCycleFinding, ImportedDependencyRow, MeasuredSection,
    MutationGapFindingRow, OrphanFileRow, OversizedFileRow, OversizedFunctionRow,
    PackageCycleFinding, PackageSection, PolicyFindingRow, RatchetFailure, ReferenceRangeEntry,
    Report, ReportSuppressions, ScopeSummaryEntry, SkippedEntry, SourceSetSection,
    StaleSuppressionRow, SuppressionEntryRow, TestGapFindingRow, ThresholdOverrideRow,
    UnlistedBinaryRow, UnresolvedImportFindingRow, UnusedDependencyRow, UnusedExportRow,
    UnusedMemberRow, UnusedOptionalDependencyRow,
};

#[cfg(test)]
mod tests;

pub(crate) const TEXT_FINDINGS_LIMIT: usize = 5;

pub(crate) fn short_hash(commit: &str) -> &str {
    commit.get(..7).unwrap_or(commit)
}

pub(crate) fn plural<'a>(count: usize, one: &'a str, many: &'a str) -> &'a str {
    if count == 1 { one } else { many }
}

pub(crate) fn plural_u64<'a>(count: u64, one: &'a str, many: &'a str) -> &'a str {
    if count == 1 { one } else { many }
}

pub(crate) fn align_table(
    headers: &[&str],
    rows: &[Vec<String>],
    right_align: &[bool],
) -> Vec<String> {
    let mut widths: Vec<usize> = headers.iter().map(|header| header.len()).collect();
    for row in rows {
        for (index, cell) in row.iter().enumerate() {
            if let Some(width) = widths.get_mut(index) {
                *width = (*width).max(cell.len());
            }
        }
    }
    let mut lines = Vec::with_capacity(rows.len() + 1);
    lines.push(format_aligned_row(headers, &widths, right_align));
    for row in rows {
        let cells: Vec<&str> = row.iter().map(String::as_str).collect();
        lines.push(format_aligned_row(&cells, &widths, right_align));
    }
    lines
}

fn format_aligned_row(cells: &[&str], widths: &[usize], right_align: &[bool]) -> String {
    let mut line = String::from("  ");
    let last = cells.len().saturating_sub(1);
    for (index, cell) in cells.iter().enumerate() {
        if index > 0 {
            line.push_str("  ");
        }
        let width = widths.get(index).copied().unwrap_or(cell.len());
        let align_right = right_align.get(index).copied().unwrap_or(false);
        if align_right {
            let _ = write!(line, "{cell:>width$}");
        } else if index == last {
            line.push_str(cell);
        } else {
            let _ = write!(line, "{cell:<width$}");
        }
    }
    line.trim_end().to_owned()
}

pub(crate) fn push_bullet_block<T: std::fmt::Display>(
    blocks: &mut Vec<String>,
    heading: &str,
    items: &[T],
) {
    if items.is_empty() {
        return;
    }
    let mut lines = vec![format!("{heading}:")];
    lines.extend(items.iter().map(|item| format!("  - {item}")));
    blocks.push(lines.join("\n"));
}

pub(crate) fn push_notes_section(blocks: &mut Vec<String>, notes: Vec<String>) {
    if notes.is_empty() {
        return;
    }
    let mut out = Vec::with_capacity(notes.len() + 1);
    out.push("Notes".to_owned());
    for note in notes {
        out.push(format!("  {note}"));
    }
    blocks.push(out.join("\n"));
}

pub(crate) fn source_set_heading(source_set: SourceSet) -> &'static str {
    match source_set {
        SourceSet::Production => "Production",
        SourceSet::Test => "Test",
        SourceSet::Generated => "Generated",
        SourceSet::Vendored => "Vendored",
    }
}

pub(crate) fn format_eroded_function(finding: &ErodedFunctionFinding) -> String {
    let name = finding.name.as_deref().unwrap_or("<anonymous>");
    format!(
        "{}:{}  {}  cc={}  lines={}  mass={}",
        finding.path,
        finding.line,
        name,
        finding.cyclomatic_complexity,
        finding.source_lines,
        finding.function_mass.0
    )
}

pub(crate) fn format_complex_function(finding: &CognitiveComplexityFinding) -> String {
    let name = finding.name.as_deref().unwrap_or("<anonymous>");
    format!(
        "{}:{}  {}  cognitive={}  lines={}",
        finding.path, finding.line, name, finding.cognitive_complexity, finding.source_lines
    )
}

pub(crate) fn format_clone_group(finding: &CloneGroupFinding) -> String {
    let locations = format_clone_locations(&finding.locations);
    let sim = finding
        .similarity
        .map_or_else(String::new, |s| format!(", sim={:.0}%", s.0 * 100.0));
    format!("{locations}  ({} tokens{sim})", finding.tokens)
}

pub(crate) fn format_clone_family(finding: &CloneFamilyFinding) -> String {
    let locations = format_clone_locations(&finding.locations);
    format!(
        "{} locations ({} duplicated lines): {locations}",
        finding.locations.len(),
        finding.duplicated_lines
    )
}

pub(crate) fn format_diverged_clone_sibling(finding: &DivergedCloneSiblingFinding) -> String {
    let edited = format_clone_locations(&finding.edited);
    let unchanged = format_clone_locations(&finding.unchanged);
    format!(
        "base clone group {} (edited: {edited}; unchanged: {unchanged})",
        finding.base_clone_group_id
    )
}

fn format_clone_locations(locations: &[CloneLocation]) -> String {
    locations
        .iter()
        .map(|loc| format!("{}:{}-{}", loc.path, loc.start_line, loc.end_line))
        .collect::<Vec<_>>()
        .join(", ")
}

fn format_line_detail(path: &str, line: u32, detail: &str) -> String {
    format!("{path}:{line}  {detail}")
}

pub(crate) fn format_flagged_line(finding: &FlaggedLineRow) -> String {
    format_line_detail(&finding.path, finding.line, &finding.rule)
}

pub(crate) fn format_hazard_line(finding: &HazardLineRow) -> String {
    format_line_detail(&finding.path, finding.line, &finding.rule)
}

pub(crate) fn format_import_cycle(finding: &ImportCycleFinding) -> String {
    finding.modules.first().map_or_else(String::new, |first| {
        format!("{} -> {first}", finding.modules.join(" -> "))
    })
}

pub(crate) fn format_package_cycle(finding: &PackageCycleFinding) -> String {
    let packages = finding.packages.first().map_or_else(String::new, |first| {
        format!("{} -> {first}", finding.packages.join(" -> "))
    });
    if finding.edges.is_empty() {
        return packages;
    }
    let edges: Vec<String> = finding
        .edges
        .iter()
        .map(|edge| format!("{} -> {}", edge.from_file, edge.to_file))
        .collect();
    format!("{packages} ({})", edges.join("; "))
}

pub(crate) fn format_boundary_finding(finding: &BoundaryFindingRow) -> String {
    let target = finding
        .target
        .as_deref()
        .or(finding.external_package.as_deref())
        .or(finding.specifier.as_deref());
    match target {
        Some(target) => format!("{} -> {target}  ({})", finding.importer, finding.message),
        None => format!("{}  ({})", finding.importer, finding.message),
    }
}

pub(crate) fn format_orphan_file(finding: &OrphanFileRow) -> String {
    format!("{}  ({})", finding.path, finding.kind)
}

pub(crate) fn format_unresolved_import(finding: &UnresolvedImportFindingRow) -> String {
    format!(
        "{} -> {}  ({})",
        finding.importer, finding.specifier, finding.reason
    )
}

pub(crate) fn format_unused_export(finding: &UnusedExportRow) -> String {
    format!(
        "{}:{}  {} ({})",
        finding.path, finding.line, finding.name, finding.kind
    )
}

pub(crate) fn format_unused_member(finding: &UnusedMemberRow) -> String {
    format!(
        "{}:{}  {}.{} ({})",
        finding.path, finding.line, finding.owner, finding.member, finding.kind
    )
}

pub(crate) fn format_export_hygiene(finding: &ExportHygieneRow) -> String {
    format!(
        "{}:{}  {} ({})  {}",
        finding.path, finding.line, finding.name, finding.kind, finding.message
    )
}

pub(crate) fn format_oversized_file(finding: &OversizedFileRow) -> String {
    format!(
        "{}  source_lines={}  excess={}",
        finding.path, finding.source_lines, finding.excess_lines
    )
}

pub(crate) fn format_oversized_function(finding: &OversizedFunctionRow) -> String {
    let label = finding.name.as_deref().unwrap_or("<anonymous>");
    format!(
        "{}:{}  {label}  source_lines={}  limit={}  excess={}",
        finding.path,
        finding.line,
        finding.source_lines,
        finding.max_source_lines,
        finding.excess_lines
    )
}

pub(crate) fn format_client_server_boundary_finding(
    finding: &ClientServerBoundaryFindingRow,
) -> String {
    format!("{}  [{}]  {}", finding.path, finding.kind, finding.message)
}

pub(crate) fn format_policy_finding(finding: &PolicyFindingRow) -> String {
    let location = match finding.line {
        Some(line) => format!("{}:{line}", finding.path),
        None => finding.path.clone(),
    };
    match finding.replacement.as_deref() {
        Some(replacement) => format!(
            "{location}  {}  {}  ({}; use {replacement})",
            finding.kind, finding.target, finding.reason
        ),
        None => format!(
            "{location}  {}  {}  ({})",
            finding.kind, finding.target, finding.reason
        ),
    }
}

fn format_threshold_override(row: &ThresholdOverrideRow) -> String {
    let scope = match row.function.as_deref() {
        Some(function) => format!("{} :: {function}", row.path),
        None => row.path.clone(),
    };
    let limits = row.format_limits();
    let matched = if row.matched_functions == 1 {
        "1 function".to_owned()
    } else {
        format!("{} functions", row.matched_functions)
    };
    match row.reason.as_deref() {
        Some(reason) => format!("{scope}  {limits}  ({matched}; {reason})"),
        None => format!("{scope}  {limits}  ({matched})"),
    }
}

pub(crate) fn format_test_gap(finding: &TestGapFindingRow) -> String {
    let label = finding.name.as_deref().unwrap_or("<anonymous>");
    let pct = (finding.untested_share.0 * 100.0).round() as u32;
    format!(
        "{}:{}  {label}  untested={pct}%  mass={}",
        finding.path, finding.line, finding.function_mass.0
    )
}

pub(crate) fn format_mutation_gap(finding: &MutationGapFindingRow) -> String {
    let label = finding.name.as_deref().unwrap_or("<anonymous>");
    format!(
        "{}:{}  {label}  surviving={}/{}",
        finding.path, finding.line, finding.surviving_mutants, finding.total_mutants
    )
}

pub(crate) fn format_crap(finding: &CrapFindingRow) -> String {
    let label = finding.name.as_deref().unwrap_or("<anonymous>");
    let cov_pct = (finding.coverage.0 * 100.0).round() as u32;
    format!(
        "{}:{}  {label}  crap={}  cc={}  cov={cov_pct}%  mass={}",
        finding.path,
        finding.line,
        finding.crap.0,
        finding.cyclomatic_complexity,
        finding.function_mass.0
    )
}

pub(crate) fn format_external_finding(finding: &ExternalMetricFinding) -> String {
    format_line_detail(&finding.path, finding.line, &finding.message)
}

pub(crate) fn format_unused_dependency(finding: &UnusedDependencyRow) -> String {
    format!(
        "{}  {}  ({})",
        finding.manifest, finding.dependency, finding.kind
    )
}

pub(crate) fn format_unused_optional_dependency(finding: &UnusedOptionalDependencyRow) -> String {
    format!("{}  {}", finding.manifest, finding.dependency)
}

pub(crate) fn format_catalog_override(finding: &CatalogOverrideRow) -> String {
    let detail = match (&finding.catalog, &finding.reason) {
        (Some(catalog), _) => format!("{}, catalog={catalog}", finding.kind),
        (None, Some(reason)) => format!("{}: {reason}", finding.kind),
        (None, None) => finding.kind.clone(),
    };
    format!("{}  {}  ({detail})", finding.manifest, finding.dependency)
}

pub(crate) fn format_imported_dependency(finding: &ImportedDependencyRow) -> String {
    format_callers_detail(
        &finding.manifest,
        &finding.dependency,
        "imported by",
        &finding.importers,
    )
}

pub(crate) fn format_unlisted_binary(finding: &UnlistedBinaryRow) -> String {
    format_callers_detail(
        &finding.manifest,
        &finding.binary,
        "called by",
        &finding.scripts,
    )
}

fn format_callers_detail(manifest: &str, name: &str, verb: &str, callers: &[String]) -> String {
    if callers.is_empty() {
        return format!("{manifest}  {name}");
    }
    let shown: Vec<&str> = callers.iter().take(3).map(String::as_str).collect();
    let suffix = if callers.len() > 3 {
        format!(", +{} more", callers.len() - 3)
    } else {
        String::new()
    };
    format!("{manifest}  {name}  ({verb} {}{suffix})", shown.join(", "))
}

pub(crate) fn push_findings_lines<T>(
    blocks: &mut Vec<String>,
    heading: &str,
    findings: &Findings<T>,
    show_all: bool,
    format_item: fn(&T) -> String,
) {
    if findings.listed.is_empty() {
        return;
    }
    let total = findings.listed.len().saturating_add(findings.left_out);
    let limit = if show_all {
        findings.listed.len()
    } else {
        TEXT_FINDINGS_LIMIT.min(findings.listed.len())
    };
    let omitted = findings
        .listed
        .len()
        .saturating_sub(limit)
        .saturating_add(findings.left_out);
    let mut lines = Vec::with_capacity(limit + 2);
    lines.push(format!("{heading} ({total}):"));
    for item in findings.listed.iter().take(limit) {
        lines.push(format!("  {}", format_item(item)));
    }
    if omitted > 0 {
        if show_all {
            lines.push(format!("  ... {omitted} more"));
        } else {
            lines.push(format!(
                "  ... {omitted} more (pass --all to list every Finding)"
            ));
        }
    }
    blocks.push(lines.join("\n"));
}

pub(crate) fn render_check(report: &Report) -> String {
    let mut blocks = Vec::new();
    blocks.push(check_header_block(report));
    push_check_failure_blocks(&mut blocks, report);
    let show_reference = report.languages.is_empty();
    for (source_set, section) in report.measured.source_sets.iter() {
        if !should_show_source_set(section, report.show_all) {
            continue;
        }
        blocks.push(source_set_table_block(
            source_set,
            section,
            show_reference,
            &report.over_budget,
            &report.over_ratchet,
        ));
    }
    if let Some(dependencies) = &report.measured.dependencies {
        blocks.push(dependencies_table_block(
            dependencies,
            &report.over_budget,
            &report.over_ratchet,
        ));
    }
    if !report.measured.threshold_overrides.is_empty() {
        let formatted: Vec<String> = report
            .measured
            .threshold_overrides
            .iter()
            .map(format_threshold_override)
            .collect();
        push_bullet_block(&mut blocks, "Threshold overrides", &formatted);
    }
    if let Some(suppressions) = &report.suppressions {
        push_suppressions_blocks(&mut blocks, suppressions);
    }
    if !report.languages.is_empty() {
        blocks.push(languages_summary_block(report));
    }
    if let Some(packages_block) = packages_summary_block(report) {
        blocks.push(packages_block);
    }
    push_check_findings_blocks(&mut blocks, report);
    push_notes_section(&mut blocks, collect_check_notes(report));
    blocks.join("\n\n")
}

fn check_header_block(report: &Report) -> String {
    let passed = report.over_budget.is_empty() && report.over_ratchet.is_empty();
    let status = if passed { "PASS" } else { "FAIL" };
    let mut details = Vec::new();
    if !report.over_budget.is_empty() {
        details.push(format!("{} over Budget", report.over_budget.len()));
    }
    if !report.over_ratchet.is_empty() {
        details.push(format!("{} over Ratchet", report.over_ratchet.len()));
    }
    if let Some(baseline) = &report.baseline {
        details.push(format!("{} hidden by Baseline", baseline.hidden_findings));
    }
    append_suppression_header_details(&mut details, report.suppressions.as_ref());
    let files = report.measured.files;
    let lines = report.measured.source_lines;
    let summary = format!(
        "{files} {}, {lines} {}",
        plural(files, "file", "files"),
        plural_u64(lines, "source line", "source lines")
    );
    let first_line = if details.is_empty() {
        format!("codeint check: {status} ({summary})")
    } else {
        format!(
            "codeint check: {status} ({summary}; {})",
            details.join(", ")
        )
    };
    if report.measured.framework_profiles.is_empty() {
        return first_line;
    }
    format!(
        "{first_line}\nframework profiles: {}",
        report.measured.framework_profiles.join(", ")
    )
}

fn push_check_failure_blocks(blocks: &mut Vec<String>, report: &Report) {
    push_bullet_block(blocks, "Over Budget", &report.over_budget);
    push_bullet_block(blocks, "Over Ratchet", &report.over_ratchet);
}

fn should_show_source_set(section: &SourceSetSection, show_all: bool) -> bool {
    show_all || section.files > 0 || source_set_has_non_zero_metric(section)
}

fn source_set_has_non_zero_metric(section: &SourceSetSection) -> bool {
    section
        .metric_summaries()
        .iter()
        .any(|summary| summary.ratio.0 > 0.0)
}

fn reference_cell(entry: &ReferenceRangeEntry) -> String {
    match entry {
        ReferenceRangeEntry::Published { low, high, .. } => format!("{}-{}", low.0, high.0),
        ReferenceRangeEntry::NotShown(_) => "-".to_owned(),
    }
}

fn metric_status(
    source_set: Option<&str>,
    metric_key: &str,
    baselined_hidden: usize,
    suppressed_count: usize,
    over_budget: &[BudgetFailure],
    over_ratchet: &[RatchetFailure],
) -> String {
    let mut reasons = Vec::new();
    if let Some(failure) = over_budget.iter().find(|item| {
        item.language.is_none()
            && item.source_set.as_deref() == source_set
            && item.metric == metric_key
    }) {
        reasons.push(format!("budget {}", failure.budget));
    }
    if let Some(failure) = over_ratchet
        .iter()
        .find(|item| item.source_set.as_deref() == source_set && item.metric == metric_key)
    {
        reasons.push(format!("ratchet {}", failure.ceiling.0));
    }
    if !reasons.is_empty() {
        return format!("FAIL ({})", reasons.join(", "));
    }
    let mut notes = Vec::new();
    if baselined_hidden > 0 {
        notes.push(format!("{baselined_hidden} baselined"));
    }
    if suppressed_count > 0 {
        notes.push(format!("{suppressed_count} suppressed"));
    }
    if !notes.is_empty() {
        return format!("ok ({})", notes.join(", "));
    }
    "ok".to_owned()
}

fn build_source_set_row(
    source_set_key: &str,
    summary: crate::sections::SourceSetMetricSummary<'_>,
    show_reference: bool,
    over_budget: &[BudgetFailure],
    over_ratchet: &[RatchetFailure],
) -> Vec<String> {
    let status = metric_status(
        Some(source_set_key),
        summary.key,
        summary.baselined_hidden,
        summary.suppressed_count,
        over_budget,
        over_ratchet,
    );
    if show_reference {
        let reference = summary
            .reference_range
            .map_or_else(|| "-".to_owned(), reference_cell);
        vec![
            summary.label.to_owned(),
            summary.ratio.0.to_string(),
            reference,
            status,
        ]
    } else {
        vec![
            summary.label.to_owned(),
            summary.ratio.0.to_string(),
            status,
        ]
    }
}

fn source_set_table_block(
    source_set: SourceSet,
    section: &SourceSetSection,
    show_reference: bool,
    over_budget: &[BudgetFailure],
    over_ratchet: &[RatchetFailure],
) -> String {
    let key = source_set.key();
    let rows: Vec<Vec<String>> = section
        .metric_summaries()
        .into_iter()
        .map(|summary| {
            build_source_set_row(key, summary, show_reference, over_budget, over_ratchet)
        })
        .collect();
    let heading = format!(
        "{} ({} {}, {} {})",
        source_set_heading(source_set),
        section.files,
        plural(section.files, "file", "files"),
        section.source_lines,
        plural_u64(section.source_lines, "line", "lines")
    );
    let table_lines = if show_reference {
        align_table(
            &["Metric", "Ratio", "Reference", "Status"],
            &rows,
            &[false, true, false, false],
        )
    } else {
        align_table(&["Metric", "Ratio", "Status"], &rows, &[false, true, false])
    };
    let mut lines = Vec::with_capacity(table_lines.len() + 1);
    lines.push(heading);
    lines.extend(table_lines);
    lines.join("\n")
}

fn dependencies_table_block(
    dependencies: &DependenciesSection,
    over_budget: &[BudgetFailure],
    over_ratchet: &[RatchetFailure],
) -> String {
    let rows: Vec<Vec<String>> = dependencies
        .metric_summaries()
        .into_iter()
        .map(|summary| {
            vec![
                summary.label.to_owned(),
                summary.ratio.0.to_string(),
                format!("{}/{}", summary.numerator, summary.denominator),
                metric_status(
                    None,
                    summary.key,
                    summary.baselined_hidden,
                    summary.suppressed_count,
                    over_budget,
                    over_ratchet,
                ),
            ]
        })
        .collect();
    let mut lines = vec!["Dependencies".to_owned()];
    lines.extend(align_table(
        &["Metric", "Ratio", "Count", "Status"],
        &rows,
        &[false, true, true, false],
    ));
    lines.join("\n")
}

fn languages_summary_block(report: &Report) -> String {
    let mut lines = vec!["Languages".to_owned()];
    for (plugin, section) in &report.languages {
        lines.push(format!("  {plugin}: {}", compact_language_line(section)));
    }
    lines.join("\n")
}

fn compact_language_line(section: &MeasuredSection) -> String {
    let base = format!(
        "{} {}, {} {}",
        section.files,
        plural(section.files, "file", "files"),
        section.source_lines,
        plural_u64(section.source_lines, "line", "lines")
    );
    let Some(prod) = section.source_sets.production() else {
        return base;
    };
    let mut metrics = vec![
        format!("erosion {}", prod.erosion.header.ratio.0),
        format!("cognitive {}", prod.cognitive_complexity.header.ratio.0),
        format!("duplication {}", prod.duplication.header.ratio.0),
        format!("verbosity {}", prod.verbosity.header.ratio.0),
    ];
    if let Some(cycles) = &prod.import_cycles {
        metrics.push(format!("cycles {}", cycles.header.ratio.0));
    }
    if let Some(hazards) = &prod.hazards {
        metrics.push(format!("hazards {}", hazards.header.ratio.0));
    }
    format!("{base} (production: {})", metrics.join(", "))
}

fn packages_summary_block(report: &Report) -> Option<String> {
    let lines: Vec<String> = report
        .measured
        .source_sets
        .iter()
        .flat_map(|(source_set, section)| {
            section
                .packages
                .iter()
                .filter_map(move |pkg| format_package_summary_line(source_set, pkg, report))
        })
        .collect();
    if lines.is_empty() {
        return None;
    }
    let mut out = vec!["Workspace packages".to_owned()];
    out.extend(lines);
    Some(out.join("\n"))
}

fn format_package_summary_line(
    source_set: SourceSet,
    pkg: &PackageSection,
    report: &Report,
) -> Option<String> {
    let failing_optional = failing_optional_package_metrics(
        source_set,
        pkg,
        &report.over_budget,
        &report.over_ratchet,
    );
    let failing = !failing_optional.is_empty()
        || package_fails_core_limit(source_set, pkg, &report.over_budget, &report.over_ratchet);
    if !report.show_all && !failing {
        return None;
    }
    let badge = if failing { "FAIL" } else { "ok" };
    let mut line = format!(
        "  {} ({}) [{}]: erosion={} cognitive={} duplication={} verbosity={}",
        pkg.path,
        source_set.key(),
        badge,
        pkg.erosion.ratio.0,
        pkg.cognitive_complexity.ratio.0,
        pkg.duplication.ratio.0,
        pkg.verbosity.ratio.0
    );
    for (metric_key, ratio) in failing_optional {
        let _ = write!(line, " {metric_key}={ratio}");
    }
    Some(line)
}

fn package_metric_fails_limit(
    source_set: SourceSet,
    metric_key: &str,
    ratio: f64,
    over_budget: &[BudgetFailure],
    over_ratchet: &[RatchetFailure],
) -> bool {
    let key = source_set.key();
    over_budget.iter().any(|failure| {
        failure.language.is_none()
            && failure.source_set.as_deref() == Some(key)
            && failure.metric == metric_key
            && ratio > failure.budget
    }) || over_ratchet.iter().any(|failure| {
        failure.source_set.as_deref() == Some(key)
            && failure.metric == metric_key
            && ratio > failure.ceiling.0
    })
}

fn package_fails_core_limit(
    source_set: SourceSet,
    pkg: &PackageSection,
    over_budget: &[BudgetFailure],
    over_ratchet: &[RatchetFailure],
) -> bool {
    [
        (Metric::Erosion.key(), pkg.erosion.ratio.0),
        (
            Metric::CognitiveComplexity.key(),
            pkg.cognitive_complexity.ratio.0,
        ),
        (Metric::Duplication.key(), pkg.duplication.ratio.0),
        (Metric::Verbosity.key(), pkg.verbosity.ratio.0),
    ]
    .into_iter()
    .any(|(metric_key, ratio)| {
        package_metric_fails_limit(source_set, metric_key, ratio, over_budget, over_ratchet)
    })
}

fn failing_optional_package_metrics(
    source_set: SourceSet,
    pkg: &PackageSection,
    over_budget: &[BudgetFailure],
    over_ratchet: &[RatchetFailure],
) -> Vec<(&'static str, f64)> {
    [
        (
            Metric::ImportCycles.key(),
            pkg.import_cycles.as_ref().map(|item| item.ratio.0),
        ),
        (
            Metric::TestGap.key(),
            pkg.test_gap.as_ref().map(|item| item.ratio.0),
        ),
        (
            Metric::MutationGap.key(),
            pkg.mutation_gap.as_ref().map(|item| item.ratio.0),
        ),
        (
            Metric::Crap.key(),
            pkg.crap_metric.crap.as_ref().map(|item| item.ratio.0),
        ),
        (
            Metric::Hazards.key(),
            pkg.hazards.as_ref().map(|item| item.ratio.0),
        ),
    ]
    .into_iter()
    .filter_map(|(metric_key, ratio)| {
        let ratio = ratio?;
        package_metric_fails_limit(source_set, metric_key, ratio, over_budget, over_ratchet)
            .then_some((metric_key, ratio))
    })
    .collect()
}

fn push_check_findings_blocks(blocks: &mut Vec<String>, report: &Report) {
    for (source_set, section) in report.measured.source_sets.iter() {
        let name = source_set_heading(source_set);
        push_findings_lines(
            blocks,
            &format!("{name} Erosion findings"),
            &section.erosion.findings,
            report.show_all,
            format_eroded_function,
        );
        push_findings_lines(
            blocks,
            &format!("{name} Cognitive complexity findings"),
            &section.cognitive_complexity.findings,
            report.show_all,
            format_complex_function,
        );
        push_findings_lines(
            blocks,
            &format!("{name} Clone families"),
            &section.duplication.clone_families,
            report.show_all,
            format_clone_family,
        );
        push_findings_lines(
            blocks,
            &format!("{name} Duplication findings"),
            &section.duplication.clone_groups,
            report.show_all,
            format_clone_group,
        );
        push_findings_lines(
            blocks,
            &format!("{name} Verbosity findings"),
            &section.verbosity.findings,
            report.show_all,
            format_flagged_line,
        );
        push_optional_source_set_findings(blocks, name, section, report.show_all);
    }
    if let Some(dependencies) = &report.measured.dependencies {
        push_findings_lines(
            blocks,
            "Unused dependencies findings",
            &dependencies.unused_dependencies.findings,
            report.show_all,
            format_unused_dependency,
        );
        push_findings_lines(
            blocks,
            "Unlisted dependencies findings",
            &dependencies.unlisted_dependencies.findings,
            report.show_all,
            format_imported_dependency,
        );
        push_findings_lines(
            blocks,
            "Dev dependencies in production findings",
            &dependencies.dev_in_production_dependencies.findings,
            report.show_all,
            format_imported_dependency,
        );
        push_findings_lines(
            blocks,
            "Type-only dependencies findings",
            &dependencies.type_only_dependencies.findings,
            report.show_all,
            format_imported_dependency,
        );
        push_findings_lines(
            blocks,
            "Test-only dependencies findings",
            &dependencies.test_only_dependencies.findings,
            report.show_all,
            format_imported_dependency,
        );
        push_findings_lines(
            blocks,
            "Unused optional dependencies findings",
            &dependencies.unused_optional_dependencies.findings,
            report.show_all,
            format_unused_optional_dependency,
        );
        push_findings_lines(
            blocks,
            "Dependency catalogs and overrides findings",
            &dependencies.dependency_catalogs_and_overrides.findings,
            report.show_all,
            format_catalog_override,
        );
        push_findings_lines(
            blocks,
            "Unlisted binaries findings",
            &dependencies.unlisted_binaries.findings,
            report.show_all,
            format_unlisted_binary,
        );
    }
}

fn push_optional_source_set_findings(
    blocks: &mut Vec<String>,
    name: &str,
    section: &SourceSetSection,
    show_all: bool,
) {
    if let Some(cycles) = &section.import_cycles {
        push_findings_lines(
            blocks,
            &format!("{name} Import cycles findings"),
            &cycles.findings,
            show_all,
            format_import_cycle,
        );
    }
    macro_rules! push_metric_findings {
        ($($field:ident: $metric:literal => $format:path),* $(,)?) => {
            $(if let Some(metric_section) = &section.$field {
                push_findings_lines(
                    blocks,
                    &format!("{name} {} findings", $metric),
                    &metric_section.findings,
                    show_all,
                    $format,
                );
            })*
        };
    }
    push_metric_findings! {
        boundaries: "Boundaries" => format_boundary_finding,
        orphan_files: "Orphan files" => format_orphan_file,
        unresolved_imports: "Unresolved imports" => format_unresolved_import,
        unused_exports: "Unused exports" => format_unused_export,
        unused_members: "Unused members" => format_unused_member,
        export_hygiene: "Export hygiene" => format_export_hygiene,
        test_gap: "Test gap" => format_test_gap,
        mutation_gap: "Mutation gap" => format_mutation_gap,
        crap: "CRAP" => format_crap,
        file_size: "File size" => format_oversized_file,
        function_size: "Function size" => format_oversized_function,
        package_cycles: "Package cycles" => format_package_cycle,
        client_server_boundaries: "Client-server boundaries" => format_client_server_boundary_finding,
        hazards: "Hazards" => format_hazard_line,
        policies: "Policies" => format_policy_finding,
    }
    for external in section.external_metrics.values() {
        push_findings_lines(
            blocks,
            &format!("{name} {} findings", external.name),
            &external.findings,
            show_all,
            format_external_finding,
        );
    }
}

fn collect_check_notes(report: &Report) -> Vec<String> {
    let mut lines: Vec<String> = [
        report.measured.reference_range_note.as_deref(),
        report.measured.import_metrics_note.as_deref(),
        report.measured.test_gap_note.as_deref(),
        report.measured.mutation_gap_note.as_deref(),
        report.measured.crap_note.as_deref(),
        report.coverage_unmatched_note.as_deref(),
        report.mutation_unmatched_note.as_deref(),
        report.ratchet_note.as_deref(),
    ]
    .into_iter()
    .flatten()
    .map(str::to_owned)
    .collect();
    for warning in &report.manifest_warnings {
        lines.push(format!("warning: {warning}"));
    }
    push_capped_note(
        &mut lines,
        "skipped",
        &report.skipped,
        report.show_all,
        |e: &SkippedEntry| format!("{} ({})", e.path, e.reason),
    );
    push_capped_note(
        &mut lines,
        "file diagnostics",
        &report.file_diagnostics,
        report.show_all,
        |e: &FileDiagnosticEntry| format!("{}:{} [{}] {}", e.path, e.line, e.kind, e.message),
    );
    push_scope_summary_notes(&mut lines, &report.scope_summaries);
    if !report.declaration_only.is_empty() {
        lines.push(format!(
            "declaration-only: {} {}",
            report.declaration_only.len(),
            plural(report.declaration_only.len(), "file", "files")
        ));
    }
    if !report.submodules.is_empty() {
        lines.push(format!("submodules: {}", report.submodules.join(", ")));
    }
    lines
}

fn push_capped_note<T>(
    lines: &mut Vec<String>,
    label: &str,
    items: &[T],
    show_all: bool,
    format_item: fn(&T) -> String,
) {
    if items.is_empty() {
        return;
    }
    let limit = if show_all {
        items.len()
    } else {
        TEXT_FINDINGS_LIMIT.min(items.len())
    };
    let listed = items
        .iter()
        .take(limit)
        .map(format_item)
        .collect::<Vec<_>>()
        .join(", ");
    let extra = items.len().saturating_sub(limit);
    if extra > 0 {
        lines.push(format!(
            "{label} ({}): {listed}, +{extra} more",
            items.len()
        ));
    } else {
        lines.push(format!("{label} ({}): {listed}", items.len()));
    }
}

fn push_scope_summary_notes(lines: &mut Vec<String>, summaries: &[ScopeSummaryEntry]) {
    if summaries.is_empty() {
        return;
    }
    let listed = summaries
        .iter()
        .map(|summary| {
            let scope = summary.package.as_deref().unwrap_or("root");
            let dialect = summary
                .dialect
                .as_deref()
                .map(|name| format!(" {name}"))
                .unwrap_or_default();
            let details = summary
                .fields
                .iter()
                .map(|(key, value)| format!("{key}={value}"))
                .collect::<Vec<_>>()
                .join(", ");
            if details.is_empty() {
                format!("{} {scope}{dialect} {}", summary.language, summary.kind)
            } else {
                format!(
                    "{} {scope}{dialect} {} ({details})",
                    summary.language, summary.kind
                )
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    lines.push(format!("scope summaries: {listed}"));
}

fn push_suppressions_blocks(blocks: &mut Vec<String>, suppressions: &ReportSuppressions) {
    if !suppressions.entries.is_empty() {
        let formatted: Vec<String> = suppressions
            .entries
            .iter()
            .map(format_suppression_entry)
            .collect();
        push_bullet_block(blocks, "Suppressions", &formatted);
    }
    if !suppressions.stale.is_empty() {
        let formatted: Vec<String> = suppressions
            .stale
            .iter()
            .map(format_stale_suppression)
            .collect();
        push_bullet_block(blocks, "Stale suppressions", &formatted);
    }
}

fn format_suppression_entry(entry: &SuppressionEntryRow) -> String {
    let matched = format!(
        "{} {}",
        entry.matched_findings,
        plural(entry.matched_findings, "Finding", "Findings")
    );
    match entry.reason.as_deref() {
        Some(reason) => format!(
            "{}:{}  {} ({}, {matched}) -- {reason}",
            entry.path,
            entry.line,
            entry.target,
            entry.kind.key()
        ),
        None => format!(
            "{}:{}  {} ({}, {matched})",
            entry.path,
            entry.line,
            entry.target,
            entry.kind.key()
        ),
    }
}

fn format_stale_suppression(row: &StaleSuppressionRow) -> String {
    match row.reason.as_deref() {
        Some(reason) => format!(
            "{}:{}  {} [{}] -- {reason}: {}",
            row.path,
            row.line,
            row.target,
            row.status.key(),
            row.message
        ),
        None => format!(
            "{}:{}  {} [{}]: {}",
            row.path,
            row.line,
            row.target,
            row.status.key(),
            row.message
        ),
    }
}

fn append_suppression_header_details(
    details: &mut Vec<String>,
    suppressions: Option<&ReportSuppressions>,
) {
    let Some(suppressions) = suppressions else {
        return;
    };
    if suppressions.suppressed_findings > 0 {
        details.push(format!("{} suppressed", suppressions.suppressed_findings));
    }
    if !suppressions.stale.is_empty() {
        let count = suppressions.stale.len();
        details.push(format!(
            "{count} stale {}",
            plural(count, "suppression", "suppressions")
        ));
    }
}
