use codeint_model::SourceSet;

use super::types::{
    DependenciesChanges, DiffCheckFinding, DiffChecksSection, DiffReport, HeadEntry, MetricChanges,
    RegressionRule, SourceSetChanges,
};
use crate::text::{
    align_table, format_boundary_finding, format_catalog_override,
    format_client_server_boundary_finding, format_clone_family, format_clone_group,
    format_complex_function, format_diverged_clone_sibling, format_eroded_function,
    format_export_hygiene, format_external_finding, format_flagged_line, format_hazard_line,
    format_import_cycle, format_imported_dependency, format_orphan_file, format_oversized_file,
    format_oversized_function, format_package_cycle, format_policy_finding, format_unlisted_binary,
    format_unresolved_import, format_unused_dependency, format_unused_export, format_unused_member,
    format_unused_optional_dependency, plural, push_bullet_block, push_findings_lines,
    push_notes_section, short_hash, source_set_heading,
};

pub(super) fn render(report: &DiffReport) -> String {
    let mut blocks = vec![diff_header(report)];
    push_diff_failure_blocks(&mut blocks, report);
    for (source_set, changes) in report.source_sets.iter() {
        blocks.push(source_set_diff_table(source_set, changes, report));
    }
    if let Some(dependencies) = &report.dependencies {
        blocks.push(dependencies_diff_table(dependencies, report));
    }
    if let Some(diff_checks) = &report.diff_checks {
        blocks.push(diff_checks_table(diff_checks, report));
    }
    push_diff_findings(&mut blocks, report);
    push_bullet_block(
        &mut blocks,
        "Excused test removals",
        &report.excused_test_removals,
    );
    push_bullet_block(
        &mut blocks,
        "Code added elsewhere, check that it does not replace the deleted exports",
        &report.code_added_elsewhere,
    );
    push_notes_section(&mut blocks, collect_diff_notes(report));
    blocks.join("\n\n")
}

fn diff_header(report: &DiffReport) -> String {
    let passed = report.over_budget.is_empty()
        && report.over_new_file_budget.is_empty()
        && report.over_ratchet.is_empty()
        && report.regressions.is_empty();
    let status = if passed { "PASS" } else { "FAIL" };
    let target = match &report.head {
        HeadEntry::WorkingTree(_) => format!(
            "against {} ({})",
            report.base.git_ref,
            short_hash(&report.base.merge_base)
        ),
        HeadEntry::Commit { git_ref, commit } => format!(
            "{git_ref} ({}) against {} ({})",
            short_hash(commit),
            report.base.git_ref,
            short_hash(&report.base.merge_base)
        ),
    };
    let counts = diff_failure_summary(report);
    if counts.is_empty() {
        return format!("codeint diff: {status} {target}");
    }
    format!("codeint diff: {status} {target} ({})", counts.join(", "))
}

fn diff_failure_summary(report: &DiffReport) -> Vec<String> {
    let mut parts = Vec::new();
    if !report.regressions.is_empty() {
        let per_file = report
            .regressions
            .iter()
            .filter(|item| is_per_file_rule(item.rule))
            .count();
        let total = report.regressions.len();
        let label = plural(total, "Regression", "Regressions");
        if per_file > 0 {
            parts.push(format!("{total} {label} ({per_file} per-file)"));
        } else {
            parts.push(format!("{total} {label}"));
        }
    }
    if !report.over_budget.is_empty() {
        parts.push(format!("{} over Budget", report.over_budget.len()));
    }
    if !report.over_new_file_budget.is_empty() {
        parts.push(format!(
            "{} over new-file Budget",
            report.over_new_file_budget.len()
        ));
    }
    if !report.over_ratchet.is_empty() {
        parts.push(format!("{} over Ratchet", report.over_ratchet.len()));
    }
    parts
}

fn is_per_file_rule(rule: RegressionRule) -> bool {
    matches!(
        rule,
        RegressionRule::PerFileNumeratorRise | RegressionRule::PerFileNewFindings
    )
}

fn push_diff_failure_blocks(blocks: &mut Vec<String>, report: &DiffReport) {
    push_bullet_block(blocks, "Over Budget", &report.over_budget);
    push_bullet_block(blocks, "Over New-file Budget", &report.over_new_file_budget);
    push_bullet_block(blocks, "Over Ratchet", &report.over_ratchet);
    push_bullet_block(blocks, "Regressions", &report.regressions);
}

fn push_regression_reasons(
    reasons: &mut Vec<&'static str>,
    source_set: Option<&str>,
    metric_key: &str,
    report: &DiffReport,
) {
    let matching = report.regressions.iter().filter(|item| {
        item.language.is_none()
            && item.source_set.as_deref() == source_set
            && item.metric == metric_key
    });
    let (mut repo, mut per_file) = (false, false);
    for item in matching {
        if is_per_file_rule(item.rule) {
            per_file = true;
        } else {
            repo = true;
        }
    }
    if repo {
        reasons.push("regression");
    }
    if per_file {
        reasons.push("per-file");
    }
}

fn push_limit_reasons(
    reasons: &mut Vec<&'static str>,
    source_set: Option<&str>,
    metric_key: &str,
    report: &DiffReport,
) {
    if report.over_budget.iter().any(|item| {
        item.language.is_none()
            && item.source_set.as_deref() == source_set
            && item.metric == metric_key
    }) {
        reasons.push("budget");
    }
    if source_set.is_some_and(|ss| {
        report.over_new_file_budget.iter().any(|item| {
            item.language.is_none() && item.source_set == ss && item.metric == metric_key
        })
    }) {
        reasons.push("new-file budget");
    }
    if report
        .over_ratchet
        .iter()
        .any(|item| item.source_set.as_deref() == source_set && item.metric == metric_key)
    {
        reasons.push("ratchet");
    }
}

fn diff_metric_status(source_set: Option<&str>, metric_key: &str, report: &DiffReport) -> String {
    let mut reasons = Vec::new();
    push_regression_reasons(&mut reasons, source_set, metric_key, report);
    push_limit_reasons(&mut reasons, source_set, metric_key, report);
    if reasons.is_empty() {
        return "ok".to_owned();
    }
    format!("FAIL ({})", reasons.join(", "))
}

fn diff_summary_row(
    source_set: Option<&str>,
    summary: super::types::DiffMetricSummary<'_>,
    report: &DiffReport,
) -> Vec<String> {
    vec![
        summary.label.to_owned(),
        summary.base_ratio.0.to_string(),
        summary.head_ratio.0.to_string(),
        summary.new_count.to_string(),
        summary.resolved_count.to_string(),
        diff_metric_status(source_set, summary.key, report),
    ]
}

fn render_metric_diff_table(heading: &str, rows: &[Vec<String>]) -> String {
    let mut lines = vec![heading.to_owned()];
    lines.extend(align_table(
        &["Metric", "Base", "Head", "New", "Resolved", "Status"],
        rows,
        &[false, true, true, true, true, false],
    ));
    lines.join("\n")
}

fn source_set_diff_table(
    source_set: SourceSet,
    changes: &SourceSetChanges,
    report: &DiffReport,
) -> String {
    let key = Some(source_set.key());
    let rows: Vec<Vec<String>> = changes
        .metric_summaries()
        .into_iter()
        .map(|summary| diff_summary_row(key, summary, report))
        .collect();
    render_metric_diff_table(source_set_heading(source_set), &rows)
}

fn dependencies_diff_table(dependencies: &DependenciesChanges, report: &DiffReport) -> String {
    let rows: Vec<Vec<String>> = dependencies
        .metric_summaries()
        .into_iter()
        .map(|summary| diff_summary_row(None, summary, report))
        .collect();
    render_metric_diff_table("Dependencies", &rows)
}

fn diff_checks_table(diff_checks: &DiffChecksSection, report: &DiffReport) -> String {
    let rows: Vec<Vec<String>> = diff_checks
        .iter()
        .map(|(rule, changes)| {
            vec![
                rule.label().to_owned(),
                changes.total_count().to_string(),
                diff_metric_status(None, rule.key(), report),
            ]
        })
        .collect();
    let mut lines = vec!["Diff checks".to_owned()];
    lines.extend(align_table(
        &["Rule", "Findings", "Status"],
        &rows,
        &[false, true, false],
    ));
    lines.join("\n")
}

fn format_diff_check_finding(finding: &DiffCheckFinding) -> String {
    format!("{}:{}  {}", finding.path, finding.line, finding.detail)
}

fn push_change_findings<T>(
    blocks: &mut Vec<String>,
    label: &str,
    changes: &MetricChanges<T>,
    show_all: bool,
    format_item: fn(&T) -> String,
) {
    push_findings_lines(
        blocks,
        &format!("New {label} findings"),
        &changes.new,
        show_all,
        format_item,
    );
    if show_all {
        push_findings_lines(
            blocks,
            &format!("Resolved {label} findings"),
            &changes.resolved,
            true,
            format_item,
        );
    }
}

fn push_diff_findings(blocks: &mut Vec<String>, report: &DiffReport) {
    for (source_set, changes) in report.source_sets.iter() {
        let name = source_set_heading(source_set);
        push_change_findings(
            blocks,
            &format!("{name} Erosion"),
            &changes.erosion,
            report.show_all,
            format_eroded_function,
        );
        push_change_findings(
            blocks,
            &format!("{name} Cognitive complexity"),
            &changes.cognitive_complexity,
            report.show_all,
            format_complex_function,
        );
        if let Some(families) = &changes.duplication.clone_families {
            push_findings_lines(
                blocks,
                &format!("New {name} Clone families"),
                &families.new,
                report.show_all,
                format_clone_family,
            );
            if report.show_all {
                push_findings_lines(
                    blocks,
                    &format!("Resolved {name} Clone families"),
                    &families.resolved,
                    true,
                    format_clone_family,
                );
            }
        }
        push_change_findings(
            blocks,
            &format!("{name} Duplication"),
            &changes.duplication.groups,
            report.show_all,
            format_clone_group,
        );
        push_findings_lines(
            blocks,
            &format!("{name} Diverged clone siblings"),
            &changes.duplication.diverged_clone_siblings,
            report.show_all,
            format_diverged_clone_sibling,
        );
        push_change_findings(
            blocks,
            &format!("{name} Verbosity"),
            &changes.verbosity,
            report.show_all,
            format_flagged_line,
        );
        push_optional_diff_findings(blocks, name, changes, report.show_all);
    }
    if let Some(dependencies) = &report.dependencies {
        push_change_findings(
            blocks,
            "Unused dependencies",
            &dependencies.unused_dependencies,
            report.show_all,
            format_unused_dependency,
        );
        push_change_findings(
            blocks,
            "Unlisted dependencies",
            &dependencies.unlisted_dependencies,
            report.show_all,
            format_imported_dependency,
        );
        push_change_findings(
            blocks,
            "Dev dependencies in production",
            &dependencies.dev_in_production_dependencies,
            report.show_all,
            format_imported_dependency,
        );
        push_change_findings(
            blocks,
            "Type-only dependencies",
            &dependencies.type_only_dependencies,
            report.show_all,
            format_imported_dependency,
        );
        push_change_findings(
            blocks,
            "Test-only dependencies",
            &dependencies.test_only_dependencies,
            report.show_all,
            format_imported_dependency,
        );
        push_change_findings(
            blocks,
            "Unused optional dependencies",
            &dependencies.unused_optional_dependencies,
            report.show_all,
            format_unused_optional_dependency,
        );
        push_change_findings(
            blocks,
            "Dependency catalogs and overrides",
            &dependencies.dependency_catalogs_and_overrides,
            report.show_all,
            format_catalog_override,
        );
        push_change_findings(
            blocks,
            "Unlisted binaries",
            &dependencies.unlisted_binaries,
            report.show_all,
            format_unlisted_binary,
        );
    }
    if let Some(diff_checks) = &report.diff_checks {
        for (rule, changes) in diff_checks.iter() {
            push_findings_lines(
                blocks,
                &format!("New {} findings", rule.label()),
                &changes.findings,
                report.show_all,
                format_diff_check_finding,
            );
        }
    }
}

fn push_optional_diff_findings(
    blocks: &mut Vec<String>,
    name: &str,
    changes: &SourceSetChanges,
    show_all: bool,
) {
    macro_rules! push_opt_changes {
        ($($field:ident : $label:literal => $format:ident),+ $(,)?) => {
            $(if let Some(item) = &changes.$field {
                push_change_findings(blocks, &format!("{name} {}", $label), item, show_all, $format);
            })+
        };
    }
    push_opt_changes! {
        import_cycles: "Import cycles" => format_import_cycle,
        boundaries: "Boundaries" => format_boundary_finding,
        orphan_files: "Orphan files" => format_orphan_file,
        unresolved_imports: "Unresolved imports" => format_unresolved_import,
        unused_exports: "Unused exports" => format_unused_export,
        unused_members: "Unused members" => format_unused_member,
        export_hygiene: "Export hygiene" => format_export_hygiene,
        file_size: "File size" => format_oversized_file,
        function_size: "Function size" => format_oversized_function,
        hazards: "Hazards" => format_hazard_line,
        policies: "Policies" => format_policy_finding,
    }
    if let Some(package_cycles) = &changes.package_cycles.package_cycles {
        push_change_findings(
            blocks,
            &format!("{name} Package cycles"),
            package_cycles,
            show_all,
            format_package_cycle,
        );
    }
    if let Some(boundaries) = &changes.extra_boundaries.client_server_boundaries {
        push_findings_lines(
            blocks,
            &format!("{name} Client-server boundaries new findings"),
            &boundaries.new,
            show_all,
            format_client_server_boundary_finding,
        );
    }
    for external in changes.external_metrics.values() {
        let heading = format!("{name} {}", external.name);
        push_change_findings(
            blocks,
            &heading,
            &external.changes,
            show_all,
            format_external_finding,
        );
    }
}

fn collect_diff_notes(report: &DiffReport) -> Vec<String> {
    let mut notes = Vec::new();
    if let Some(note) = &report.test_gap_note {
        notes.push(note.clone());
    }
    if let Some(note) = &report.mutation_gap_note {
        notes.push(note.clone());
    }
    if let Some(note) = &report.ratchet_note {
        notes.push(note.clone());
    }
    for warning in &report.manifest_warnings.base {
        notes.push(format!("base warning: {warning}"));
    }
    for warning in &report.manifest_warnings.head {
        notes.push(format!("head warning: {warning}"));
    }
    notes
}
