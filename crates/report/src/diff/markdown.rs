use super::types::{
    DependenciesChanges, DiffCheckFinding, DiffChecksSection, DiffReport, HeadEntry, MetricChanges,
    Regression, SourceSetChanges,
};
use crate::markdown::{
    BOUNDARY_FINDING_COLUMNS, CLONE_FAMILY, CLONE_GROUP, COMPLEX_FUNCTION,
    COMPLEX_FUNCTION_COLUMNS, DIVERGED_CLONE_SIBLING, ERODED_FUNCTION, ERODED_FUNCTION_COLUMNS,
    EXTERNAL_FINDING_COLUMNS, FINDING, FLAGGED_LINE, FLAGGED_LINE_COLUMNS, HAZARD_LINE,
    HAZARD_LINE_COLUMNS, IMPORT_CYCLE, IMPORTED_DEPENDENCY_COLUMNS, Noun, ORPHAN_FILE,
    ORPHAN_FILE_COLUMNS, OVERSIZED_FILE, OVERSIZED_FILE_COLUMNS, OVERSIZED_FUNCTION,
    OVERSIZED_FUNCTION_COLUMNS, PACKAGE_CYCLE, UNUSED_DEPENDENCY_COLUMNS, boundary_finding_row,
    clone_family_item, clone_group_item, code, complex_function_row, diverged_clone_sibling_item,
    eroded_function_row, external_finding_row, findings_table, flagged_line_row, hazard_line_row,
    import_cycle_item, imported_dependency_row, list, orphan_file_row, oversized_file_row,
    oversized_function_row, package_cycle_item, prose, push_findings, sentence_item, table,
    unused_dependency_row, unused_optional_dependency_row,
};

const TITLE: &str = "# codeint diff";
const METRIC_COLUMNS: [&str; 7] = [
    "Source set",
    "Metric",
    "Base",
    "Head",
    "New",
    "Resolved",
    "Unchanged",
];
const DEPENDENCY_COLUMNS: [&str; 6] = ["Metric", "Base", "Head", "New", "Resolved", "Unchanged"];

fn push_manifest_warnings(blocks: &mut Vec<String>, report: &DiffReport) {
    let warnings = &report.manifest_warnings;
    for (side, side_warnings) in [
        ("Base commit", &warnings.base),
        ("Head commit", &warnings.head),
    ] {
        blocks.extend(
            side_warnings
                .iter()
                .map(|warning| prose(&format!("{side}: {warning}"))),
        );
    }
}

pub(super) fn render(report: &DiffReport) -> String {
    let sections = report.source_sets.named();
    let mut blocks = vec![TITLE.to_string(), comparison_sentence(report)];
    push_notes(&mut blocks, report);
    push_manifest_warnings(&mut blocks, report);
    push_summary_tables(&mut blocks, &sections, report);
    push_failure_blocks(&mut blocks, report);
    push_change_sections(&mut blocks, &sections, report);
    blocks.join("\n\n")
}

fn push_notes(blocks: &mut Vec<String>, report: &DiffReport) {
    if let Some(note) = &report.test_gap_note {
        blocks.push(prose(note));
    }
    if let Some(note) = &report.ratchet_note {
        blocks.push(prose(note));
    }
}

fn push_summary_tables(
    blocks: &mut Vec<String>,
    sections: &[(&str, &SourceSetChanges)],
    report: &DiffReport,
) {
    if !sections.is_empty() {
        blocks.push(table(
            &METRIC_COLUMNS,
            sections
                .iter()
                .flat_map(|(name, changes)| metric_rows(name, changes))
                .collect(),
        ));
    }
    if let Some(dependencies) = &report.dependencies {
        blocks.push("## Dependencies".to_string());
        blocks.push(dependency_table(dependencies));
    }
}

fn push_change_sections(
    blocks: &mut Vec<String>,
    sections: &[(&str, &SourceSetChanges)],
    report: &DiffReport,
) {
    for (name, changes) in sections {
        let findings = findings_blocks(changes);
        if !findings.is_empty() {
            blocks.push(format!("## {name} changes"));
            blocks.extend(findings);
        }
    }
    if let Some(dependencies) = &report.dependencies {
        let findings = dependency_findings_blocks(dependencies);
        if !findings.is_empty() {
            blocks.push("## Dependency changes".to_string());
            blocks.extend(findings);
        }
    }
    if let Some(diff_checks) = &report.diff_checks {
        let findings = diff_checks_blocks(diff_checks);
        if !findings.is_empty() {
            blocks.push("## Diff checks".to_string());
            blocks.extend(findings);
        }
    }
}

fn push_failure_blocks(blocks: &mut Vec<String>, report: &DiffReport) {
    if !report.over_budget.is_empty() {
        blocks.push("## Over Budget".to_string());
        blocks.push(list(report.over_budget.iter().map(sentence_item)));
    }
    if !report.over_new_file_budget.is_empty() {
        blocks.push("## Over New-file Budget".to_string());
        blocks.push(list(report.over_new_file_budget.iter().map(sentence_item)));
    }
    if !report.over_ratchet.is_empty() {
        blocks.push("## Over Ratchet".to_string());
        blocks.push(list(report.over_ratchet.iter().map(sentence_item)));
    }
    if !report.regressions.is_empty() {
        blocks.push("## Regressions".to_string());
        blocks.push(list(
            report.regressions.iter().map(Regression::markdown_item),
        ));
    }
}

fn comparison_sentence(report: &DiffReport) -> String {
    let (head, head_ref) = match &report.head {
        HeadEntry::WorkingTree(label) => (format!("the {label}"), "HEAD".to_owned()),
        HeadEntry::Commit { git_ref, commit } => (
            format!("{} at {}", code(git_ref), code(commit)),
            code(git_ref),
        ),
    };
    format!(
        "codeint compared {head} with {}, the merge-base of {} and {head_ref}.",
        code(&report.base.merge_base),
        code(&report.base.git_ref)
    )
}

fn metric_rows(source_set: &str, changes: &SourceSetChanges) -> Vec<Vec<String>> {
    changes
        .metric_summaries()
        .into_iter()
        .map(|summary| {
            vec![
                source_set.to_string(),
                summary.label.to_owned(),
                summary.base_ratio.0.to_string(),
                summary.head_ratio.0.to_string(),
                summary.new_count.to_string(),
                summary.resolved_count.to_string(),
                summary.unchanged.to_string(),
            ]
        })
        .collect()
}

fn findings_blocks(changes: &SourceSetChanges) -> Vec<String> {
    let mut blocks = Vec::new();
    push_changes(
        &mut blocks,
        "Erosion",
        &changes.erosion,
        &ERODED_FUNCTION,
        |listed| findings_table(&ERODED_FUNCTION_COLUMNS, listed, eroded_function_row),
    );
    push_changes(
        &mut blocks,
        "Cognitive complexity",
        &changes.cognitive_complexity,
        &COMPLEX_FUNCTION,
        |listed| findings_table(&COMPLEX_FUNCTION_COLUMNS, listed, complex_function_row),
    );
    push_changes(
        &mut blocks,
        "Duplication",
        &changes.duplication.groups,
        &CLONE_GROUP,
        |listed| list(listed.iter().map(clone_group_item)),
    );
    if let Some(clone_families) = &changes.duplication.clone_families {
        push_findings(
            &mut blocks,
            "New Clone families",
            &clone_families.new,
            &CLONE_FAMILY,
            |listed| list(listed.iter().map(clone_family_item)),
        );
        push_findings(
            &mut blocks,
            "Resolved Clone families",
            &clone_families.resolved,
            &CLONE_FAMILY,
            |listed| list(listed.iter().map(clone_family_item)),
        );
    }
    push_findings(
        &mut blocks,
        "Diverged clone siblings",
        &changes.duplication.diverged_clone_siblings,
        &DIVERGED_CLONE_SIBLING,
        |listed| list(listed.iter().map(diverged_clone_sibling_item)),
    );
    push_changes(
        &mut blocks,
        "Verbosity",
        &changes.verbosity,
        &FLAGGED_LINE,
        |listed| findings_table(&FLAGGED_LINE_COLUMNS, listed, flagged_line_row),
    );
    if let Some(import_cycles) = &changes.import_cycles {
        push_list_changes(
            &mut blocks,
            "Import cycles",
            import_cycles,
            &IMPORT_CYCLE,
            import_cycle_item,
        );
    }
    if let Some(boundaries) = &changes.boundaries {
        push_changes(&mut blocks, "Boundaries", boundaries, &FINDING, |listed| {
            findings_table(&BOUNDARY_FINDING_COLUMNS, listed, boundary_finding_row)
        });
    }
    if let Some(orphan_files) = &changes.orphan_files {
        push_changes(
            &mut blocks,
            "Orphan files",
            orphan_files,
            &ORPHAN_FILE,
            |listed| findings_table(&ORPHAN_FILE_COLUMNS, listed, orphan_file_row),
        );
    }
    if let Some(file_size) = &changes.file_size {
        push_changes(
            &mut blocks,
            "File size",
            file_size,
            &OVERSIZED_FILE,
            |listed| findings_table(&OVERSIZED_FILE_COLUMNS, listed, oversized_file_row),
        );
    }
    if let Some(function_size) = &changes.function_size {
        push_changes(
            &mut blocks,
            "Function size",
            function_size,
            &OVERSIZED_FUNCTION,
            |listed| findings_table(&OVERSIZED_FUNCTION_COLUMNS, listed, oversized_function_row),
        );
    }
    if let Some(package_cycles) = &changes.package_cycles.package_cycles {
        push_list_changes(
            &mut blocks,
            "Package cycles",
            package_cycles,
            &PACKAGE_CYCLE,
            package_cycle_item,
        );
    }
    if let Some(hazards) = &changes.hazards {
        push_changes(&mut blocks, "Hazards", hazards, &HAZARD_LINE, |listed| {
            findings_table(&HAZARD_LINE_COLUMNS, listed, hazard_line_row)
        });
    }
    for external in changes.external_metrics.values() {
        push_changes(
            &mut blocks,
            &external.name,
            &external.changes,
            &FINDING,
            |listed| findings_table(&EXTERNAL_FINDING_COLUMNS, listed, external_finding_row),
        );
    }
    blocks
}

fn dependency_table(changes: &DependenciesChanges) -> String {
    table(
        &DEPENDENCY_COLUMNS,
        changes
            .metric_summaries()
            .into_iter()
            .map(|summary| {
                vec![
                    summary.label.to_owned(),
                    summary.base_ratio.0.to_string(),
                    summary.head_ratio.0.to_string(),
                    summary.new_count.to_string(),
                    summary.resolved_count.to_string(),
                    summary.unchanged.to_string(),
                ]
            })
            .collect(),
    )
}

fn dependency_findings_blocks(changes: &DependenciesChanges) -> Vec<String> {
    let mut blocks = Vec::new();
    push_dependency_table(
        &mut blocks,
        "Unused dependencies",
        &changes.unused_dependencies,
        &UNUSED_DEPENDENCY_COLUMNS,
        unused_dependency_row,
    );
    for (heading, metric_changes) in [
        ("Unlisted dependencies", &changes.unlisted_dependencies),
        (
            "Dev dependencies in production",
            &changes.dev_in_production_dependencies,
        ),
        ("Type-only dependencies", &changes.type_only_dependencies),
        ("Test-only dependencies", &changes.test_only_dependencies),
    ] {
        push_dependency_table(
            &mut blocks,
            heading,
            metric_changes,
            &IMPORTED_DEPENDENCY_COLUMNS,
            imported_dependency_row,
        );
    }
    push_dependency_table(
        &mut blocks,
        "Unused optional dependencies",
        &changes.unused_optional_dependencies,
        &UNUSED_DEPENDENCY_COLUMNS[..3],
        unused_optional_dependency_row,
    );
    blocks
}

fn push_dependency_table<T: crate::ownership::OwnedFinding>(
    blocks: &mut Vec<String>,
    heading: &str,
    changes: &MetricChanges<T>,
    columns: &[&str],
    row: impl Fn(&T) -> Vec<String>,
) {
    push_changes(blocks, heading, changes, &FINDING, |listed| {
        findings_table(columns, listed, &row)
    });
}

fn diff_checks_blocks(diff_checks: &DiffChecksSection) -> Vec<String> {
    const COLUMNS: [&str; 4] = ["Path", "Line", "Kind", "Detail"];
    let mut blocks = Vec::new();
    for (rule, changes) in diff_checks.iter() {
        push_findings(
            &mut blocks,
            rule.label(),
            &changes.findings,
            &FINDING,
            |listed| findings_table(&COLUMNS, listed, diff_check_finding_row),
        );
    }
    blocks
}

fn diff_check_finding_row(finding: &DiffCheckFinding) -> Vec<String> {
    vec![
        code(&finding.path),
        finding.line.to_string(),
        code(&finding.kind),
        prose(&finding.detail),
    ]
}

fn push_list_changes<T>(
    blocks: &mut Vec<String>,
    heading: &str,
    changes: &MetricChanges<T>,
    noun: &Noun,
    format_item: fn(&T) -> String,
) {
    push_changes(blocks, heading, changes, noun, |listed| {
        list(listed.iter().map(format_item))
    });
}

fn push_changes<T>(
    blocks: &mut Vec<String>,
    metric: &str,
    changes: &MetricChanges<T>,
    noun: &Noun,
    listed_block: impl Fn(&[T]) -> String,
) {
    push_findings(
        blocks,
        &format!("New {metric} Findings"),
        &changes.new,
        noun,
        &listed_block,
    );
    push_findings(
        blocks,
        &format!("Resolved {metric} Findings"),
        &changes.resolved,
        noun,
        &listed_block,
    );
}
