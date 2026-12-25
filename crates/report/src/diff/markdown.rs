use super::types::{
    DependenciesChanges, DiffCheckFinding, DiffChecksSection, DiffReport, ExcusedTestRemoval,
    HeadEntry, MetricChanges, Regression, SourceSetChanges,
};
use crate::markdown::{
    BOUNDARY_FINDING_COLUMNS, CATALOG_OVERRIDE_COLUMNS, CLIENT_SERVER_BOUNDARY_COLUMNS,
    CLONE_FAMILY, CLONE_GROUP, COMPLEX_FUNCTION, COMPLEX_FUNCTION_COLUMNS, DIVERGED_CLONE_SIBLING,
    ERODED_FUNCTION, ERODED_FUNCTION_COLUMNS, EXPORT_HYGIENE_COLUMNS, EXPORT_HYGIENE_FINDING,
    EXTERNAL_FINDING_COLUMNS, FINDING, FLAGGED_LINE, FLAGGED_LINE_COLUMNS, HAZARD_LINE,
    HAZARD_LINE_COLUMNS, IMPORT_CYCLE, IMPORTED_DEPENDENCY_COLUMNS, Noun, ORPHAN_FILE,
    ORPHAN_FILE_COLUMNS, OVERSIZED_FILE, OVERSIZED_FILE_COLUMNS, OVERSIZED_FUNCTION,
    OVERSIZED_FUNCTION_COLUMNS, PACKAGE_CYCLE, POLICY_FINDING_COLUMNS, UNLISTED_BINARY_COLUMNS,
    UNRESOLVED_IMPORT, UNRESOLVED_IMPORT_COLUMNS, UNUSED_DEPENDENCY_COLUMNS, UNUSED_EXPORT,
    UNUSED_EXPORT_COLUMNS, UNUSED_MEMBER, UNUSED_MEMBER_COLUMNS, boundary_finding_row,
    catalog_override_row, client_server_boundary_row, clone_family_item, clone_group_item, code,
    complex_function_row, diverged_clone_sibling_item, eroded_function_row, export_hygiene_row,
    external_finding_row, findings_table, flagged_line_row, hazard_line_row, import_cycle_item,
    imported_dependency_row, list, orphan_file_row, oversized_file_row, oversized_function_row,
    package_cycle_item, policy_finding_row, prose, push_findings, sentence_item, table,
    unlisted_binary_row, unresolved_import_finding_row, unused_dependency_row, unused_export_row,
    unused_member_row, unused_optional_dependency_row,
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
const EXCUSED_TEST_REMOVAL_COLUMNS: [&str; 4] = ["Path", "Kind", "Removed", "Deleted exports"];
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
    if let Some(note) = &report.mutation_gap_note {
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
    if !report.excused_test_removals.is_empty() {
        blocks.push("## Excused test removals".to_string());
        blocks.push(table(
            &EXCUSED_TEST_REMOVAL_COLUMNS,
            report
                .excused_test_removals
                .iter()
                .map(excused_test_removal_row)
                .collect(),
        ));
    }
    if !report.code_added_elsewhere.is_empty() {
        blocks.push("### Code added elsewhere".to_string());
        blocks.push("Check that these files do not replace the deleted exports.".to_string());
        blocks.push(list(
            report
                .code_added_elsewhere
                .iter()
                .map(String::as_str)
                .map(code),
        ));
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
    push_optional_findings_blocks(&mut blocks, changes);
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

fn push_optional_findings_blocks(blocks: &mut Vec<String>, changes: &SourceSetChanges) {
    push_optional_list_changes(
        blocks,
        "Import cycles",
        changes.import_cycles.as_ref(),
        &IMPORT_CYCLE,
        import_cycle_item,
    );
    push_optional_table_changes(
        blocks,
        "Boundaries",
        changes.boundaries.as_ref(),
        &FINDING,
        &BOUNDARY_FINDING_COLUMNS,
        boundary_finding_row,
    );
    push_optional_table_changes(
        blocks,
        "Orphan files",
        changes.orphan_files.as_ref(),
        &ORPHAN_FILE,
        &ORPHAN_FILE_COLUMNS,
        orphan_file_row,
    );
    push_optional_table_changes(
        blocks,
        "Unresolved imports",
        changes.unresolved_imports.as_ref(),
        &UNRESOLVED_IMPORT,
        &UNRESOLVED_IMPORT_COLUMNS,
        unresolved_import_finding_row,
    );
    push_optional_table_changes(
        blocks,
        "Unused exports",
        changes.unused_exports.as_ref(),
        &UNUSED_EXPORT,
        &UNUSED_EXPORT_COLUMNS,
        unused_export_row,
    );
    push_optional_table_changes(
        blocks,
        "Unused members",
        changes.unused_members.as_ref(),
        &UNUSED_MEMBER,
        &UNUSED_MEMBER_COLUMNS,
        unused_member_row,
    );
    push_optional_table_changes(
        blocks,
        "Export hygiene",
        changes.export_hygiene.as_ref(),
        &EXPORT_HYGIENE_FINDING,
        &EXPORT_HYGIENE_COLUMNS,
        export_hygiene_row,
    );
    push_optional_table_changes(
        blocks,
        "File size",
        changes.file_size.as_ref(),
        &OVERSIZED_FILE,
        &OVERSIZED_FILE_COLUMNS,
        oversized_file_row,
    );
    push_optional_table_changes(
        blocks,
        "Function size",
        changes.function_size.as_ref(),
        &OVERSIZED_FUNCTION,
        &OVERSIZED_FUNCTION_COLUMNS,
        oversized_function_row,
    );
    push_optional_list_changes(
        blocks,
        "Package cycles",
        changes.package_cycles.package_cycles.as_ref(),
        &PACKAGE_CYCLE,
        package_cycle_item,
    );
    push_optional_table_changes(
        blocks,
        "Client-server boundaries",
        changes.extra_boundaries.client_server_boundaries.as_ref(),
        &FINDING,
        &CLIENT_SERVER_BOUNDARY_COLUMNS,
        client_server_boundary_row,
    );
    push_optional_table_changes(
        blocks,
        "Hazards",
        changes.hazards.as_ref(),
        &HAZARD_LINE,
        &HAZARD_LINE_COLUMNS,
        hazard_line_row,
    );
    push_optional_table_changes(
        blocks,
        "Policies",
        changes.policies.as_ref(),
        &FINDING,
        &POLICY_FINDING_COLUMNS,
        policy_finding_row,
    );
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
    push_dependency_table(
        &mut blocks,
        "Dependency catalogs and overrides",
        &changes.dependency_catalogs_and_overrides,
        &CATALOG_OVERRIDE_COLUMNS,
        catalog_override_row,
    );
    push_dependency_table(
        &mut blocks,
        "Unlisted binaries",
        &changes.unlisted_binaries,
        &UNLISTED_BINARY_COLUMNS,
        unlisted_binary_row,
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

fn excused_test_removal_row(removal: &ExcusedTestRemoval) -> Vec<String> {
    vec![
        code(&removal.path),
        code(&removal.kind),
        removal.removed.to_string(),
        removal
            .deleted_exports
            .iter()
            .map(|export| code(export))
            .collect::<Vec<_>>()
            .join(", "),
    ]
}

fn push_optional_list_changes<T>(
    blocks: &mut Vec<String>,
    heading: &str,
    changes: Option<&MetricChanges<T>>,
    noun: &Noun,
    format_item: fn(&T) -> String,
) {
    if let Some(changes) = changes {
        push_changes(blocks, heading, changes, noun, |listed| {
            list(listed.iter().map(format_item))
        });
    }
}

fn push_optional_table_changes<T: crate::ownership::OwnedFinding>(
    blocks: &mut Vec<String>,
    heading: &str,
    changes: Option<&MetricChanges<T>>,
    noun: &Noun,
    columns: &[&str],
    row: fn(&T) -> Vec<String>,
) {
    if let Some(changes) = changes {
        push_changes(blocks, heading, changes, noun, |listed| {
            findings_table(columns, listed, row)
        });
    }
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
