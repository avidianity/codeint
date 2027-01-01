use codeint_model::Metric;

use crate::ownership::OwnedFinding;
use crate::sections::{
    BoundariesSection, ClientServerBoundariesSection, CrapSection, DependencyMetricSummary,
    ExportHygieneSection, FileSizeSection, FunctionSizeSection, MutationGapSection,
    OrphanFilesSection, PackageCyclesSection, PoliciesSection, SourceSetMetricSummary,
    TestGapSection, UnresolvedImportsMetricSection, UnusedExportsSection, UnusedMembersSection,
};
use crate::{
    BoundaryFindingRow, CatalogOverrideRow, ClientServerBoundaryFindingRow, CloneFamilyFinding,
    CloneGroupFinding, CloneLocation, CognitiveComplexityFinding, CrapFindingRow,
    DependenciesSection, DivergedCloneSiblingFinding, ErodedFunctionFinding, ExportHygieneRow,
    ExternalMetricFinding, FileDiagnosticEntry, Findings, FlaggedLineRow, HazardLineRow,
    HazardsSection, ImportCycleFinding, ImportCyclesSection, ImportedDependencyRow,
    MeasuredSection, MutationGapFindingRow, OrphanFileRow, OversizedFileRow, OversizedFunctionRow,
    PackageCycleFinding, PackageSection, PolicyFindingRow, ReferenceRangeEntry, Report,
    ReportSuppressions, ScopeSummaryEntry, SourceSetSection, StaleSuppressionRow,
    SuppressionEntryRow, TestGapFindingRow, ThresholdOverrideRow, UnlistedBinaryRow,
    UnresolvedImportFindingRow, UnresolvedImportRow, UnusedDependencyRow, UnusedExportRow,
    UnusedMemberRow, UnusedOptionalDependencyRow,
};

#[cfg(test)]
mod tests;

const TITLE: &str = "# codeint report";
const METRIC_COLUMNS: [&str; 5] = [
    "Source set",
    "Metric",
    "Value",
    "Behind the value",
    "Reference range",
];
pub(crate) const ERODED_FUNCTION_COLUMNS: [&str; 4] = [
    "Function",
    "Cyclomatic complexity",
    "Source lines",
    "Function mass",
];
pub(crate) const COMPLEX_FUNCTION_COLUMNS: [&str; 3] =
    ["Function", "Cognitive complexity", "Source lines"];
const PACKAGE_COLUMNS: [&str; 8] = [
    "Source set",
    "Package",
    "Files",
    "Source lines",
    "Erosion",
    "Cognitive complexity",
    "Duplication",
    "Verbosity",
];
pub(crate) const FLAGGED_LINE_COLUMNS: [&str; 2] = ["Flagged line", "Rule"];
pub(crate) const HAZARD_LINE_COLUMNS: [&str; 3] = ["Path", "Line", "Rule"];
const SCOPE_SUMMARY_COLUMNS: [&str; 5] = ["Language", "Scope", "Dialect", "Kind", "Details"];
pub(crate) const EXTERNAL_FINDING_COLUMNS: [&str; 2] = ["Location", "Message"];
pub(crate) const BOUNDARY_FINDING_COLUMNS: [&str; 6] = [
    "Importer",
    "Target",
    "Source zone",
    "Target zone",
    "Rule",
    "Reason",
];
const DEPENDENCY_SUMMARY_COLUMNS: [&str; 3] = ["Metric", "Value", "Behind the value"];
pub(crate) const ORPHAN_FILE_COLUMNS: [&str; 3] = ["File", "Kind", "Details"];
const TEST_GAP_COLUMNS: [&str; 3] = ["Function", "Function mass", "Untested share"];
const MUTATION_GAP_COLUMNS: [&str; 4] = ["Function", "Surviving", "Killed", "Total"];
const MUTATION_GAP_FUNCTION: Noun = Noun {
    one: "function with surviving mutants",
    many: "functions with surviving mutants",
};
pub(crate) const UNRESOLVED_IMPORT_COLUMNS: [&str; 3] = ["Importer", "Specifier", "Reason"];

pub(crate) struct Noun {
    one: &'static str,
    many: &'static str,
}

const FILE: Noun = Noun {
    one: "file",
    many: "files",
};
const SOURCE_LINE: Noun = Noun {
    one: "source line",
    many: "source lines",
};
const CLONE_LINE: Noun = Noun {
    one: "clone line",
    many: "clone lines",
};
pub(crate) const FLAGGED_LINE: Noun = Noun {
    one: "Flagged line",
    many: "Flagged lines",
};
pub(crate) const HAZARD_LINE: Noun = Noun {
    one: "Hazard line",
    many: "Hazard lines",
};
const MODULE: Noun = Noun {
    one: "module",
    many: "modules",
};
pub(crate) const ERODED_FUNCTION: Noun = Noun {
    one: "eroded function",
    many: "eroded functions",
};
pub(crate) const COMPLEX_FUNCTION: Noun = Noun {
    one: "complex function",
    many: "complex functions",
};
pub(crate) const CLONE_GROUP: Noun = Noun {
    one: "Clone group",
    many: "Clone groups",
};
pub(crate) const DIVERGED_CLONE_SIBLING: Noun = Noun {
    one: "diverged clone sibling",
    many: "diverged clone siblings",
};
pub(crate) const CLONE_FAMILY: Noun = Noun {
    one: "Clone family",
    many: "Clone families",
};
const DUPLICATED_LINE: Noun = Noun {
    one: "duplicated line",
    many: "duplicated lines",
};
const LOCATION: Noun = Noun {
    one: "location",
    many: "locations",
};
pub(crate) const IMPORT_CYCLE: Noun = Noun {
    one: "Import cycle",
    many: "Import cycles",
};
pub(crate) const PACKAGE_CYCLE: Noun = Noun {
    one: "Package cycle",
    many: "Package cycles",
};
const WORKSPACE_PACKAGE: Noun = Noun {
    one: "Workspace package",
    many: "Workspace packages",
};
pub(crate) const FINDING: Noun = Noun {
    one: "Finding",
    many: "Findings",
};
pub(crate) const ORPHAN_FILE: Noun = Noun {
    one: "orphan file",
    many: "orphan files",
};
pub(crate) const UNUSED_EXPORT: Noun = Noun {
    one: "unused export",
    many: "unused exports",
};
pub(crate) const UNUSED_EXPORT_COLUMNS: [&str; 4] = ["Location", "Export", "Kind", "Details"];
pub(crate) const UNUSED_MEMBER: Noun = Noun {
    one: "unused member",
    many: "unused members",
};
pub(crate) const UNUSED_MEMBER_COLUMNS: [&str; 4] = ["Location", "Member", "Kind", "Details"];
pub(crate) const EXPORT_HYGIENE_FINDING: Noun = Noun {
    one: "export hygiene finding",
    many: "export hygiene findings",
};
pub(crate) const EXPORT_HYGIENE_COLUMNS: [&str; 4] = ["Location", "Symbol", "Kind", "Details"];
pub(crate) const OVERSIZED_FILE: Noun = Noun {
    one: "Oversized file",
    many: "Oversized files",
};
const EXCESS_LINE: Noun = Noun {
    one: "excess line",
    many: "excess lines",
};
pub(crate) const UNRESOLVED_IMPORT: Noun = Noun {
    one: "unresolved import",
    many: "unresolved imports",
};
const MEASURED_FUNCTION: Noun = Noun {
    one: "measured function",
    many: "measured functions",
};
const UNTESTED_FUNCTION: Noun = Noun {
    one: "untested function",
    many: "untested functions",
};

impl Noun {
    fn counted(&self, count: impl Into<u64>) -> String {
        let count = count.into();
        format!("{count} {}", self.for_count(count))
    }

    fn for_count(&self, count: u64) -> &'static str {
        if count == 1 { self.one } else { self.many }
    }
}

pub(crate) fn render(report: &Report) -> String {
    let sections = report.measured.source_sets.named();
    let mut blocks = vec![TITLE.to_string(), measured_summary(&report.measured)];
    push_header_notes(&mut blocks, report);
    blocks.extend(metric_table(&sections));
    push_dependencies_summary(&mut blocks, report.measured.dependencies.as_ref());
    push_threshold_overrides(&mut blocks, &report.measured.threshold_overrides);
    push_suppressions(&mut blocks, report.suppressions.as_ref());
    if !report.over_budget.is_empty() {
        blocks.push("## Over Budget".to_string());
        blocks.push(list(report.over_budget.iter().map(sentence_item)));
    }
    if !report.over_ratchet.is_empty() {
        blocks.push("## Over Ratchet".to_string());
        blocks.push(list(report.over_ratchet.iter().map(sentence_item)));
    }
    if let Some(packages) = package_table(&sections) {
        blocks.push("## Workspace packages".to_string());
        blocks.push(packages);
    }
    push_language_sections(&mut blocks, &report.languages);
    push_scope_summaries(&mut blocks, &report.scope_summaries);
    push_source_set_findings(&mut blocks, &sections);
    push_dependency_findings(&mut blocks, report.measured.dependencies.as_ref());
    push_file_diagnostics(&mut blocks, &report.file_diagnostics);
    let not_measured = files_not_measured(report);
    if !not_measured.is_empty() {
        blocks.push("## Files not measured".to_string());
        blocks.push(not_measured.join("\n"));
    }
    blocks.join("\n\n")
}

fn push_header_notes(blocks: &mut Vec<String>, report: &Report) {
    if !report.measured.framework_profiles.is_empty() {
        blocks.push(framework_profiles_line(&report.measured.framework_profiles));
    }
    for note in [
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
    {
        blocks.push(prose(note));
    }
    for warning in &report.manifest_warnings {
        blocks.push(manifest_warning(warning));
    }
    if let Some(baseline) = &report.baseline {
        blocks.push(prose(&baseline.sentence()));
    }
}

fn push_scope_summaries(blocks: &mut Vec<String>, summaries: &[ScopeSummaryEntry]) {
    if summaries.is_empty() {
        return;
    }
    blocks.push("## Scope summaries".to_string());
    blocks.push(table(
        &SCOPE_SUMMARY_COLUMNS,
        summaries.iter().map(scope_summary_row).collect(),
    ));
}

fn scope_summary_row(summary: &ScopeSummaryEntry) -> Vec<String> {
    let scope = match summary.package.as_deref() {
        Some(package) => code(package),
        None => "root".to_string(),
    };
    let dialect = match summary.dialect.as_deref() {
        Some(name) => code(name),
        None => "-".to_string(),
    };
    let details = if summary.fields.is_empty() {
        "-".to_string()
    } else {
        summary
            .fields
            .iter()
            .map(|(key, value)| format!("{}={}", code(key), prose(value)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    vec![
        code(&summary.language),
        scope,
        dialect,
        code(&summary.kind),
        details,
    ]
}

fn push_file_diagnostics(blocks: &mut Vec<String>, diagnostics: &[FileDiagnosticEntry]) {
    if diagnostics.is_empty() {
        return;
    }
    blocks.push("## File diagnostics".to_string());
    blocks.push(list(diagnostics.iter().map(|entry| {
        format!(
            "{} ({}): {}",
            code(&format!("{}:{}", entry.path, entry.line)),
            code(&entry.kind),
            prose(&entry.message)
        )
    })));
}

fn push_dependencies_summary(blocks: &mut Vec<String>, dependencies: Option<&DependenciesSection>) {
    if let Some(dependencies) = dependencies {
        blocks.push("## Dependencies".to_string());
        blocks.push(dependencies_summary_table(dependencies));
    }
}

fn push_language_sections(
    blocks: &mut Vec<String>,
    languages: &std::collections::BTreeMap<String, MeasuredSection>,
) {
    for (plugin, language) in languages {
        let language_sections = language.source_sets.named();
        blocks.push(format!("## Language plugin {}", code(plugin)));
        blocks.push(measured_summary(language));
        if !language.framework_profiles.is_empty() {
            blocks.push(framework_profiles_line(&language.framework_profiles));
        }
        if let Some(note) = &language.reference_range_note {
            blocks.push(prose(note));
        }
        if let Some(note) = &language.import_metrics_note {
            blocks.push(prose(note));
        }
        if let Some(note) = &language.test_gap_note {
            blocks.push(prose(note));
        }
        if let Some(note) = &language.mutation_gap_note {
            blocks.push(prose(note));
        }
        if let Some(note) = &language.crap_note {
            blocks.push(prose(note));
        }
        blocks.extend(metric_table(&language_sections));
        if let Some(dependencies) = &language.dependencies {
            blocks.push(dependencies_summary_table(dependencies));
        }
        blocks.extend(package_table(&language_sections));
    }
}

fn push_source_set_findings(blocks: &mut Vec<String>, sections: &[(&str, &SourceSetSection)]) {
    for (name, section) in sections {
        let findings = findings_blocks(section);
        if !findings.is_empty() {
            blocks.push(format!("## {name} Findings"));
            blocks.extend(findings);
        }
    }
}

fn push_dependency_findings(blocks: &mut Vec<String>, dependencies: Option<&DependenciesSection>) {
    if let Some(dependencies) = dependencies {
        let dep_findings = dependency_findings_blocks(dependencies);
        if !dep_findings.is_empty() {
            blocks.push("## Dependency Findings".to_string());
            blocks.extend(dep_findings);
        }
    }
}

fn metric_table(sections: &[(&str, &SourceSetSection)]) -> Option<String> {
    if sections.is_empty() {
        return None;
    }
    Some(table(
        &METRIC_COLUMNS,
        sections
            .iter()
            .flat_map(|(name, section)| metric_rows(name, section))
            .collect(),
    ))
}

struct OptionalPackageColumns {
    framework_profiles: bool,
    import_cycles: bool,
    test_gap: bool,
    mutation_gap: bool,
    crap: bool,
    hazards: bool,
}

fn package_table(sections: &[(&str, &SourceSetSection)]) -> Option<String> {
    let optional = OptionalPackageColumns {
        framework_profiles: sections.iter().any(|(_, section)| {
            section
                .packages
                .iter()
                .any(|package| !package.framework_profiles.is_empty())
        }),
        import_cycles: sections.iter().any(|(_, section)| {
            section
                .packages
                .iter()
                .any(|package| package.import_cycles.is_some())
        }),
        test_gap: sections.iter().any(|(_, section)| {
            section
                .packages
                .iter()
                .any(|package| package.test_gap.is_some())
        }),
        mutation_gap: sections.iter().any(|(_, section)| {
            section
                .packages
                .iter()
                .any(|package| package.mutation_gap.is_some())
        }),
        crap: sections.iter().any(|(_, section)| {
            section
                .packages
                .iter()
                .any(|package| package.crap_metric.crap.is_some())
        }),
        hazards: sections.iter().any(|(_, section)| {
            section
                .packages
                .iter()
                .any(|package| package.hazards.is_some())
        }),
    };
    let package_rows: Vec<Vec<String>> = sections
        .iter()
        .flat_map(|(name, section)| {
            section
                .packages
                .iter()
                .map(|package| package_row(name, package, &optional))
        })
        .collect();
    if package_rows.is_empty() {
        return None;
    }
    let mut columns: Vec<&str> = PACKAGE_COLUMNS.to_vec();
    if optional.framework_profiles {
        columns.push("Framework profiles");
    }
    if optional.import_cycles {
        columns.push("Import cycles");
    }
    if optional.test_gap {
        columns.push("Test gap");
    }
    if optional.mutation_gap {
        columns.push("Mutation gap");
    }
    if optional.crap {
        columns.push("CRAP");
    }
    if optional.hazards {
        columns.push("Hazards");
    }
    Some(table(&columns, package_rows))
}

fn framework_profiles_line(profiles: &[String]) -> String {
    format!("Framework profiles: {}.", format_code_list(profiles))
}

fn format_code_list(items: &[String]) -> String {
    if items.is_empty() {
        "-".to_owned()
    } else {
        items
            .iter()
            .map(String::as_str)
            .map(code)
            .collect::<Vec<_>>()
            .join(", ")
    }
}

pub(crate) fn sentence_item(failure: &impl std::fmt::Display) -> String {
    let sentence = failure.to_string();
    let mut characters = sentence.chars();
    let capitalized: String = characters
        .next()
        .map(|first| first.to_uppercase().chain(characters).collect())
        .unwrap_or_default();
    format!("{}.", prose(&capitalized))
}

fn package_row(
    source_set: &str,
    package: &PackageSection,
    optional: &OptionalPackageColumns,
) -> Vec<String> {
    let mut cells = vec![
        source_set.to_string(),
        code(&package.path),
        package.files.to_string(),
        package.source_lines.to_string(),
        package.erosion.ratio.0.to_string(),
        package.cognitive_complexity.ratio.0.to_string(),
        package.duplication.ratio.0.to_string(),
        package.verbosity.ratio.0.to_string(),
    ];
    if optional.framework_profiles {
        cells.push(format_code_list(&package.framework_profiles));
    }
    if optional.import_cycles {
        cells.push(package.import_cycles.as_ref().map_or_else(
            || "not measured".to_string(),
            |cycles| cycles.ratio.0.to_string(),
        ));
    }
    if optional.test_gap {
        cells.push(
            package
                .test_gap
                .as_ref()
                .map_or_else(|| "not measured".to_string(), |gap| gap.ratio.0.to_string()),
        );
    }
    if optional.mutation_gap {
        cells.push(
            package
                .mutation_gap
                .as_ref()
                .map_or_else(|| "not measured".to_string(), |gap| gap.ratio.0.to_string()),
        );
    }
    if optional.crap {
        cells.push(package.crap_metric.crap.as_ref().map_or_else(
            || "not measured".to_string(),
            |crap| crap.ratio.0.to_string(),
        ));
    }
    if optional.hazards {
        cells.push(package.hazards.as_ref().map_or_else(
            || "not measured".to_string(),
            |hazards| hazards.ratio.0.to_string(),
        ));
    }
    cells
}

fn measured_summary(measured: &MeasuredSection) -> String {
    let sections = measured.source_sets.named();
    let total = files_and_lines(measured.files, measured.source_lines);
    if sections.len() < 2 {
        return format!("codeint measured {total}.");
    }
    let per_source_set: Vec<String> = sections
        .iter()
        .map(|(name, section)| {
            format!(
                "{name} has {}",
                files_and_lines(section.files, section.source_lines)
            )
        })
        .collect();
    format!("codeint measured {total}: {}.", per_source_set.join(", "))
}

fn files_and_lines(files: usize, source_lines: u64) -> String {
    format!(
        "{} with {}",
        FILE.counted(files as u64),
        SOURCE_LINE.counted(source_lines)
    )
}

fn metric_rows(source_set: &str, section: &SourceSetSection) -> Vec<Vec<String>> {
    section
        .metric_summaries()
        .into_iter()
        .map(|summary| {
            vec![
                source_set.to_string(),
                prose(summary.label),
                summary.ratio.0.to_string(),
                metric_behind_the_value(section, summary.key),
                metric_reference_range(&summary),
            ]
        })
        .collect()
}

fn metric_reference_range(summary: &SourceSetMetricSummary<'_>) -> String {
    match summary.reference_range {
        Some(range) => reference_range(range),
        None if summary.key == Metric::TestGap.key()
            || summary.key == Metric::MutationGap.key()
            || summary.key == Metric::Crap.key() =>
        {
            "no published Reference range".to_string()
        }
        None => "not applicable".to_string(),
    }
}

fn metric_behind_the_value(section: &SourceSetSection, key: &str) -> String {
    match Metric::from_key(key) {
        Some(Metric::Erosion) => format!(
            "{} of {} Function mass in eroded functions",
            section.erosion.totals.eroded_function_mass.0,
            section.erosion.totals.total_function_mass.0
        ),
        Some(Metric::CognitiveComplexity) => format!(
            "{} of {} cognitive complexity in functions over 15",
            section
                .cognitive_complexity
                .totals
                .complex_cognitive_complexity,
            section
                .cognitive_complexity
                .totals
                .total_cognitive_complexity
        ),
        Some(Metric::Duplication) => duplication_behind_the_value(section),
        Some(Metric::Verbosity) => format!(
            "{} of {}",
            FLAGGED_LINE.counted(section.verbosity.totals.flagged_lines),
            SOURCE_LINE.counted(section.source_lines),
        ),
        Some(metric) => optional_metric_behind_the_value(section, metric),
        None => section
            .external_metrics
            .get(key)
            .map_or_else(String::new, |external| {
                format!("{} of {}", external.numerator.0, external.denominator.0)
            }),
    }
}

type BehindTheValueFormatter = fn(&SourceSetSection) -> Option<String>;

const OPTIONAL_BEHIND_THE_VALUE: &[(Metric, BehindTheValueFormatter)] = &[
    (Metric::ImportCycles, |section| {
        section
            .import_cycles
            .as_ref()
            .map(import_cycles_behind_the_value)
    }),
    (Metric::Boundaries, |section| {
        section.boundaries.as_ref().map(boundaries_behind_the_value)
    }),
    (Metric::OrphanFiles, |section| {
        section
            .orphan_files
            .as_ref()
            .map(orphan_files_behind_the_value)
    }),
    (Metric::UnusedExports, |section| {
        section
            .unused_exports
            .as_ref()
            .map(unused_exports_behind_the_value)
    }),
    (Metric::UnusedMembers, |section| {
        section
            .unused_members
            .as_ref()
            .map(unused_members_behind_the_value)
    }),
    (Metric::ExportHygiene, |section| {
        section
            .export_hygiene
            .as_ref()
            .map(export_hygiene_behind_the_value)
    }),
    (Metric::TestGap, |section| {
        section.test_gap.as_ref().map(test_gap_behind_the_value)
    }),
    (Metric::MutationGap, |section| {
        section
            .mutation_gap
            .as_ref()
            .map(mutation_gap_behind_the_value)
    }),
    (Metric::Crap, |section| {
        section.crap.as_ref().map(crap_behind_the_value)
    }),
    (Metric::FileSize, |section| {
        section.file_size.as_ref().map(file_size_behind_the_value)
    }),
    (Metric::FunctionSize, |section| {
        section
            .function_size
            .as_ref()
            .map(function_size_behind_the_value)
    }),
    (Metric::PackageCycles, |section| {
        section
            .package_cycles
            .as_ref()
            .map(package_cycles_behind_the_value)
    }),
    (Metric::ClientServerBoundaries, |section| {
        section
            .client_server_boundaries
            .as_ref()
            .map(client_server_boundaries_behind_the_value)
    }),
    (Metric::Hazards, |section| {
        section.hazards.as_ref().map(hazards_behind_the_value)
    }),
    (Metric::Policies, |section| {
        section.policies.as_ref().map(policies_behind_the_value)
    }),
    (Metric::UnresolvedImports, |section| {
        section
            .unresolved_imports
            .as_ref()
            .map(unresolved_imports_behind_the_value)
    }),
];

fn optional_metric_behind_the_value(section: &SourceSetSection, metric: Metric) -> String {
    OPTIONAL_BEHIND_THE_VALUE
        .iter()
        .find_map(|(candidate, format)| (*candidate == metric).then(|| format(section)))
        .flatten()
        .unwrap_or_default()
}

fn duplication_behind_the_value(section: &SourceSetSection) -> String {
    let duplication = &section.duplication;
    match &duplication.near_clones {
        Some(mode) => format!(
            "{} of {} (near-clones >= {})",
            CLONE_LINE.counted(duplication.clone_lines),
            SOURCE_LINE.counted(section.source_lines),
            format_similarity_percent(mode.min_similarity),
        ),
        None => format!(
            "{} of {}",
            CLONE_LINE.counted(duplication.clone_lines),
            SOURCE_LINE.counted(section.source_lines)
        ),
    }
}

fn boundaries_behind_the_value(boundaries: &BoundariesSection) -> String {
    let total_findings = boundaries
        .findings
        .listed
        .len()
        .saturating_add(boundaries.findings.left_out);
    format!(
        "{} across {} resolved imports",
        FINDING.counted(total_findings as u64),
        boundaries.resolved_imports
    )
}

fn orphan_files_behind_the_value(orphan_files: &OrphanFilesSection) -> String {
    format!(
        "{} of {} evaluated files unreachable ({} unreferenced, {} test-only)",
        orphan_files.orphan_files,
        orphan_files.evaluated_files,
        orphan_files.unreferenced,
        orphan_files.test_only
    )
}

fn unresolved_imports_behind_the_value(unresolved: &UnresolvedImportsMetricSection) -> String {
    format!(
        "{} of {} runtime imports unresolved",
        unresolved.unresolved_imports, unresolved.runtime_imports
    )
}

fn unused_exports_behind_the_value(unused_exports: &UnusedExportsSection) -> String {
    format!(
        "{} of {} evaluated exports unused ({} value, {} type)",
        unused_exports.unused_exports,
        unused_exports.evaluated_exports,
        unused_exports.values,
        unused_exports.types
    )
}

fn unused_members_behind_the_value(unused_members: &UnusedMembersSection) -> String {
    format!(
        "{} of {} evaluated members unused ({} enum, {} class)",
        unused_members.unused_members,
        unused_members.evaluated_members,
        unused_members.enum_members,
        unused_members.class_members
    )
}

fn export_hygiene_behind_the_value(export_hygiene: &ExportHygieneSection) -> String {
    format!(
        "{} of {} evaluated exports ({} duplicate, {} alias, {} private leak, {} test-only)",
        export_hygiene.export_hygiene_findings,
        export_hygiene.evaluated_exports,
        export_hygiene.duplicate_exports,
        export_hygiene.duplicate_export_aliases,
        export_hygiene.private_type_leaks,
        export_hygiene.test_only_exports
    )
}

fn file_size_behind_the_value(file_size: &FileSizeSection) -> String {
    format!(
        "{} of {} over {} per file",
        EXCESS_LINE.counted(file_size.excess_lines),
        SOURCE_LINE.counted(file_size.source_lines),
        file_size.max_source_lines
    )
}

fn function_size_behind_the_value(function_size: &FunctionSizeSection) -> String {
    format!(
        "{} of {} over {} per function",
        EXCESS_LINE.counted(function_size.excess_lines),
        SOURCE_LINE.counted(function_size.source_lines),
        function_size.max_source_lines
    )
}

fn package_cycles_behind_the_value(package_cycles: &PackageCyclesSection) -> String {
    format!(
        "{} of {} in a Package cycle",
        package_cycles.packages_in_package_cycles,
        WORKSPACE_PACKAGE.counted(package_cycles.packages as u64)
    )
}

fn client_server_boundaries_behind_the_value(boundaries: &ClientServerBoundariesSection) -> String {
    format!(
        "{} of {} files with boundary violations",
        boundaries.violating_files, boundaries.files
    )
}

fn policies_behind_the_value(policies: &PoliciesSection) -> String {
    format!(
        "{} across {} evaluated files",
        FINDING.counted(policies.policy_violations as u64),
        policies.evaluated_files
    )
}

fn push_threshold_overrides(blocks: &mut Vec<String>, overrides: &[ThresholdOverrideRow]) {
    if overrides.is_empty() {
        return;
    }
    blocks.push("## Threshold overrides".to_owned());
    let rows: Vec<Vec<String>> = overrides
        .iter()
        .map(|row| {
            vec![
                code(&row.path),
                row.function.as_deref().map_or_else(|| "-".to_owned(), code),
                row.format_limits(),
                row.matched_functions.to_string(),
                row.reason.as_deref().map_or_else(|| "-".to_owned(), prose),
            ]
        })
        .collect();
    blocks.push(table(
        &[
            "Path",
            "Function",
            "Overrides",
            "Matched functions",
            "Reason",
        ],
        rows,
    ));
}

fn test_gap_behind_the_value(test_gap: &TestGapSection) -> String {
    format!(
        "{} of {} Function mass untested across {}",
        test_gap.untested_function_mass.0,
        test_gap.total_function_mass.0,
        MEASURED_FUNCTION.counted(test_gap.measured_functions as u64)
    )
}

fn mutation_gap_behind_the_value(mutation_gap: &MutationGapSection) -> String {
    format!(
        "{} of {} mutants survived across {}",
        mutation_gap.surviving_mutants,
        mutation_gap.total_mutants,
        MEASURED_FUNCTION.counted(mutation_gap.measured_functions as u64)
    )
}

fn crap_behind_the_value(crap: &CrapSection) -> String {
    format!(
        "{} of {} Function mass over CRAP limit {} across {}",
        crap.crap_function_mass.0,
        crap.total_function_mass.0,
        crap.max_crap.0,
        MEASURED_FUNCTION.counted(crap.measured_functions as u64)
    )
}

fn hazards_behind_the_value(hazards: &HazardsSection) -> String {
    format!(
        "{} of {} Hazard lines",
        hazards.hazard_lines, hazards.source_lines
    )
}

fn import_cycles_behind_the_value(section: &ImportCyclesSection) -> String {
    let modules = section.modules as u64;
    let in_cycles = format!(
        "{} of {modules} {} in an Import cycle",
        section.modules_in_import_cycles,
        MODULE.for_count(modules)
    );
    match section.unresolved_imports.count {
        0 => in_cycles,
        unresolved => format!(
            "{in_cycles}, {}",
            UNRESOLVED_IMPORT.counted(unresolved as u64)
        ),
    }
}

fn reference_range(range: &ReferenceRangeEntry) -> String {
    match range {
        ReferenceRangeEntry::Published { low, high, source } => {
            format!("{} to {}, source: {}", low.0, high.0, prose(source))
        }
        ReferenceRangeEntry::NotShown(reason) => prose(reason),
    }
}

fn findings_blocks(section: &SourceSetSection) -> Vec<String> {
    let mut blocks = Vec::new();
    push_findings(
        &mut blocks,
        "Erosion",
        &section.erosion.findings,
        &ERODED_FUNCTION,
        |listed| findings_table(&ERODED_FUNCTION_COLUMNS, listed, eroded_function_row),
    );
    push_findings(
        &mut blocks,
        "Cognitive complexity",
        &section.cognitive_complexity.findings,
        &COMPLEX_FUNCTION,
        |listed| findings_table(&COMPLEX_FUNCTION_COLUMNS, listed, complex_function_row),
    );
    push_findings(
        &mut blocks,
        "Duplication",
        &section.duplication.clone_groups,
        &CLONE_GROUP,
        |listed| list(listed.iter().map(clone_group_item)),
    );
    push_findings(
        &mut blocks,
        "Clone families",
        &section.duplication.clone_families,
        &CLONE_FAMILY,
        |listed| list(listed.iter().map(clone_family_item)),
    );
    push_findings(
        &mut blocks,
        "Verbosity",
        &section.verbosity.findings,
        &FLAGGED_LINE,
        |listed| findings_table(&FLAGGED_LINE_COLUMNS, listed, flagged_line_row),
    );
    if let Some(import_cycles) = &section.import_cycles {
        push_findings(
            &mut blocks,
            "Import cycles",
            &import_cycles.findings,
            &IMPORT_CYCLE,
            |listed| list(listed.iter().map(import_cycle_item)),
        );
        if section.unresolved_imports.is_none() {
            push_findings(
                &mut blocks,
                "Unresolved imports",
                &import_cycles.unresolved_imports.imports,
                &UNRESOLVED_IMPORT,
                |listed| findings_table(&UNRESOLVED_IMPORT_COLUMNS, listed, unresolved_import_row),
            );
        }
    }
    if let Some(package_cycles) = &section.package_cycles {
        push_findings(
            &mut blocks,
            "Package cycles",
            &package_cycles.findings,
            &PACKAGE_CYCLE,
            |listed| list(listed.iter().map(package_cycle_item)),
        );
    }
    macro_rules! push_metric_findings {
        ($($field:ident: $heading:literal, $noun:ident, $columns:ident => $row:path),* $(,)?) => {
            $(if let Some(metric_section) = &section.$field {
                push_findings(
                    &mut blocks,
                    $heading,
                    &metric_section.findings,
                    &$noun,
                    |listed| findings_table(&$columns, listed, $row),
                );
            })*
        };
    }
    push_metric_findings! {
        boundaries: "Boundaries", FINDING, BOUNDARY_FINDING_COLUMNS => boundary_finding_row,
        orphan_files: "Orphan files", ORPHAN_FILE, ORPHAN_FILE_COLUMNS => orphan_file_row,
        unresolved_imports: "Unresolved imports", UNRESOLVED_IMPORT, UNRESOLVED_IMPORT_COLUMNS => unresolved_import_finding_row,
        unused_exports: "Unused exports", UNUSED_EXPORT, UNUSED_EXPORT_COLUMNS => unused_export_row,
        unused_members: "Unused members", UNUSED_MEMBER, UNUSED_MEMBER_COLUMNS => unused_member_row,
        export_hygiene: "Export hygiene", EXPORT_HYGIENE_FINDING, EXPORT_HYGIENE_COLUMNS => export_hygiene_row,
        test_gap: "Test gap", UNTESTED_FUNCTION, TEST_GAP_COLUMNS => test_gap_row,
        mutation_gap: "Mutation gap", MUTATION_GAP_FUNCTION, MUTATION_GAP_COLUMNS => mutation_gap_row,
        crap: "CRAP", CRAP_FUNCTION, CRAP_COLUMNS => crap_row,
        file_size: "File size", OVERSIZED_FILE, OVERSIZED_FILE_COLUMNS => oversized_file_row,
        function_size: "Function size", OVERSIZED_FUNCTION, OVERSIZED_FUNCTION_COLUMNS => oversized_function_row,
        client_server_boundaries: "Client-server boundaries", FINDING, CLIENT_SERVER_BOUNDARY_COLUMNS => client_server_boundary_row,
        hazards: "Hazards", HAZARD_LINE, HAZARD_LINE_COLUMNS => hazard_line_row,
        policies: "Policies", FINDING, POLICY_FINDING_COLUMNS => policy_finding_row,
    }
    for external in section.external_metrics.values() {
        push_findings(
            &mut blocks,
            &external.name,
            &external.findings,
            &FINDING,
            |listed| findings_table(&EXTERNAL_FINDING_COLUMNS, listed, external_finding_row),
        );
    }
    blocks
}

pub(crate) fn push_findings<T>(
    blocks: &mut Vec<String>,
    heading: &str,
    findings: &Findings<T>,
    noun: &Noun,
    listed_block: impl Fn(&[T]) -> String,
) {
    if findings.listed.is_empty() && findings.left_out == 0 {
        return;
    }
    blocks.push(format!("### {}", prose(heading)));
    if !findings.listed.is_empty() {
        blocks.push(listed_block(&findings.listed));
    }
    if findings.left_out > 0 {
        let left_out = findings.left_out as u64;
        blocks.push(format!(
            "{left_out} more {} not listed. Pass `--all` to list every one.",
            noun.for_count(left_out)
        ));
    }
}

fn function_label(name: Option<&str>, path: &str, line: u32) -> String {
    let location = code(&format!("{path}:{line}"));
    match name {
        Some(name) => format!("{} ({location})", code(name)),
        None => location,
    }
}

pub(crate) fn findings_table<T: OwnedFinding>(
    columns: &[&str],
    listed: &[T],
    row: impl Fn(&T) -> Vec<String>,
) -> String {
    let show_owners = listed.iter().any(|item| !item.owners().is_empty());
    let mut headers: Vec<&str> = columns.to_vec();
    if show_owners {
        headers.push("Owners");
    }
    let rows = listed
        .iter()
        .map(|item| {
            let mut cells = row(item);
            if show_owners {
                cells.push(format_owners(item.owners()));
            }
            cells
        })
        .collect();
    table(&headers, rows)
}

fn format_owners(owners: &[String]) -> String {
    if owners.is_empty() {
        "-".to_owned()
    } else {
        owners
            .iter()
            .map(String::as_str)
            .map(code)
            .collect::<Vec<_>>()
            .join(", ")
    }
}

fn with_owners_suffix(text: String, owners: &[String]) -> String {
    if owners.is_empty() {
        text
    } else {
        format!("{text} (owners: {})", format_owners(owners))
    }
}

pub(crate) fn eroded_function_row(function: &ErodedFunctionFinding) -> Vec<String> {
    vec![
        function_label(function.name.as_deref(), &function.path, function.line),
        function.cyclomatic_complexity.to_string(),
        function.source_lines.to_string(),
        function.function_mass.0.to_string(),
    ]
}

pub(crate) fn complex_function_row(function: &CognitiveComplexityFinding) -> Vec<String> {
    vec![
        function_label(function.name.as_deref(), &function.path, function.line),
        function.cognitive_complexity.to_string(),
        function.source_lines.to_string(),
    ]
}

pub(crate) fn clone_group_item(group: &CloneGroupFinding) -> String {
    let locations: Vec<String> = group.locations.iter().map(clone_location).collect();
    let summary = match &group.similarity {
        Some(similarity) => format!(
            "{} tokens ({} similar): {}",
            group.tokens,
            format_similarity_percent(similarity.0),
            locations.join(", "),
        ),
        None => format!("{} tokens: {}", group.tokens, locations.join(", ")),
    };
    with_owners_suffix(summary, &group.owners)
}

pub(crate) fn diverged_clone_sibling_item(finding: &DivergedCloneSiblingFinding) -> String {
    let edited: Vec<String> = finding.edited.iter().map(clone_location).collect();
    let unchanged: Vec<String> = finding.unchanged.iter().map(clone_location).collect();
    let summary = format!(
        "base clone group {}: edited {}; unchanged {}",
        code(&finding.base_clone_group_id),
        edited.join(", "),
        unchanged.join(", "),
    );
    with_owners_suffix(summary, &finding.owners)
}

pub(crate) fn format_similarity_percent(ratio: f64) -> String {
    if ratio > 0.0 && ratio < 0.005 {
        "<1%".to_owned()
    } else {
        format!("{}%", (ratio * 100.0).round() as u64)
    }
}

pub(crate) fn clone_family_item(family: &CloneFamilyFinding) -> String {
    let locations: Vec<String> = family.locations.iter().map(clone_location).collect();
    with_owners_suffix(
        format!(
            "{} across {} ({}): {}",
            DUPLICATED_LINE.counted(family.duplicated_lines),
            LOCATION.counted(family.locations.len() as u64),
            CLONE_GROUP.counted(family.clone_group_ids.len() as u64),
            locations.join(", "),
        ),
        &family.owners,
    )
}

fn clone_location(location: &CloneLocation) -> String {
    if location.start_line == location.end_line {
        code(&format!("{}:{}", location.path, location.start_line))
    } else {
        code(&format!(
            "{}:{}-{}",
            location.path, location.start_line, location.end_line
        ))
    }
}

pub(crate) fn flagged_line_row(row: &FlaggedLineRow) -> Vec<String> {
    vec![
        code(&format!("{}:{}", row.path, row.line)),
        prose(&row.rule),
    ]
}

pub(crate) fn hazard_line_row(row: &HazardLineRow) -> Vec<String> {
    vec![code(&row.path), row.line.to_string(), prose(&row.rule)]
}

pub(crate) const POLICY_FINDING_COLUMNS: [&str; 5] =
    ["Location", "Kind", "Target", "Reason", "Replacement"];

pub(crate) fn policy_finding_row(row: &PolicyFindingRow) -> Vec<String> {
    let location = match row.line {
        Some(line) => format!("{}:{line}", row.path),
        None => row.path.clone(),
    };
    vec![
        code(&location),
        prose(&row.kind),
        code(&row.target),
        prose(&row.reason),
        row.replacement
            .as_deref()
            .map_or_else(|| "-".to_owned(), code),
    ]
}

pub(crate) fn external_finding_row(finding: &ExternalMetricFinding) -> Vec<String> {
    let location = match finding.end_line {
        Some(end_line) if end_line != finding.line => {
            format!("{}:{}-{}", finding.path, finding.line, end_line)
        }
        _ => format!("{}:{}", finding.path, finding.line),
    };
    vec![code(&location), prose(&finding.message)]
}

pub(crate) fn import_cycle_item(cycle: &ImportCycleFinding) -> String {
    let modules: Vec<String> = cycle.modules.iter().map(|module| code(module)).collect();
    with_owners_suffix(modules.join(", "), &cycle.owners)
}

pub(crate) fn package_cycle_item(cycle: &PackageCycleFinding) -> String {
    let packages: Vec<String> = cycle
        .packages
        .iter()
        .map(String::as_str)
        .map(code)
        .collect();
    let edges: Vec<String> = cycle
        .edges
        .iter()
        .map(|edge| format!("{} -> {}", code(&edge.from_file), code(&edge.to_file)))
        .collect();
    let summary = if edges.is_empty() {
        packages.join(", ")
    } else {
        format!("{} ({})", packages.join(", "), edges.join("; "))
    };
    with_owners_suffix(summary, &cycle.owners)
}

fn unresolved_import_row(row: &UnresolvedImportRow) -> Vec<String> {
    vec![
        code(&row.importer),
        code(&row.specifier),
        prose(&row.reason),
    ]
}

pub(crate) fn boundary_finding_row(row: &BoundaryFindingRow) -> Vec<String> {
    vec![
        code(&row.importer),
        row.target
            .as_deref()
            .or(row.external_package.as_deref())
            .map_or_else(|| "-".to_owned(), code),
        row.source_zone
            .as_deref()
            .map_or_else(|| "-".to_owned(), prose),
        row.target_zone
            .as_deref()
            .map_or_else(|| "-".to_owned(), prose),
        prose(&row.kind),
        prose(row.reason.as_deref().unwrap_or(&row.message)),
    ]
}

fn dependencies_summary_table(dependencies: &DependenciesSection) -> String {
    let rows = dependencies
        .metric_summaries()
        .into_iter()
        .map(|summary| {
            vec![
                summary.label.to_string(),
                summary.ratio.0.to_string(),
                dependency_behind_the_value(&summary),
            ]
        })
        .collect();
    table(&DEPENDENCY_SUMMARY_COLUMNS, rows)
}

fn dependency_behind_the_value(summary: &DependencyMetricSummary) -> String {
    let suffix = match Metric::from_key(summary.key) {
        Some(Metric::UnusedDependencies) => "declared dependencies unused",
        Some(Metric::UnlistedDependencies) => "imported external packages unlisted",
        Some(Metric::DevInProductionDependencies) => {
            "production-imported external packages dev-only"
        }
        Some(Metric::TypeOnlyDependencies) => {
            "declared runtime dependencies imported only as types"
        }
        Some(Metric::TestOnlyDependencies) => {
            "declared runtime dependencies imported only by tests"
        }
        Some(Metric::UnusedOptionalDependencies) => "declared optional dependencies unused",
        Some(Metric::UnlistedBinaries) => "checked script binaries unlisted",
        _ => "catalog or override entries with issues",
    };
    format!("{} of {} {suffix}", summary.numerator, summary.denominator)
}

fn dependency_findings_blocks(dependencies: &DependenciesSection) -> Vec<String> {
    let mut blocks = Vec::new();
    push_findings(
        &mut blocks,
        "Unused dependencies",
        &dependencies.unused_dependencies.findings,
        &FINDING,
        |listed| findings_table(&UNUSED_DEPENDENCY_COLUMNS, listed, unused_dependency_row),
    );
    for (heading, findings) in [
        (
            "Unlisted dependencies",
            &dependencies.unlisted_dependencies.findings,
        ),
        (
            "Dev dependencies in production",
            &dependencies.dev_in_production_dependencies.findings,
        ),
        (
            "Type-only dependencies",
            &dependencies.type_only_dependencies.findings,
        ),
        (
            "Test-only dependencies",
            &dependencies.test_only_dependencies.findings,
        ),
    ] {
        push_findings(&mut blocks, heading, findings, &FINDING, |listed| {
            findings_table(
                &IMPORTED_DEPENDENCY_COLUMNS,
                listed,
                imported_dependency_row,
            )
        });
    }
    push_findings(
        &mut blocks,
        "Unused optional dependencies",
        &dependencies.unused_optional_dependencies.findings,
        &FINDING,
        |listed| {
            findings_table(
                &UNUSED_DEPENDENCY_COLUMNS[..3],
                listed,
                unused_optional_dependency_row,
            )
        },
    );
    push_findings(
        &mut blocks,
        "Dependency catalogs and overrides",
        &dependencies.dependency_catalogs_and_overrides.findings,
        &FINDING,
        |listed| findings_table(&CATALOG_OVERRIDE_COLUMNS, listed, catalog_override_row),
    );
    push_findings(
        &mut blocks,
        "Unlisted binaries",
        &dependencies.unlisted_binaries.findings,
        &FINDING,
        |listed| findings_table(&UNLISTED_BINARY_COLUMNS, listed, unlisted_binary_row),
    );
    blocks
}

pub(crate) const UNUSED_DEPENDENCY_COLUMNS: [&str; 4] =
    ["Package", "Manifest", "Dependency", "Kind"];

pub(crate) const IMPORTED_DEPENDENCY_COLUMNS: [&str; 4] =
    ["Package", "Manifest", "Dependency", "Importers"];

pub(crate) const UNLISTED_BINARY_COLUMNS: [&str; 4] = ["Package", "Manifest", "Binary", "Scripts"];

pub(crate) const CATALOG_OVERRIDE_COLUMNS: [&str; 5] =
    ["Package", "Manifest", "Entry", "Kind", "Detail"];

pub(crate) fn catalog_override_row(row: &CatalogOverrideRow) -> Vec<String> {
    let detail = match (&row.catalog, &row.reason) {
        (Some(catalog), _) => format!("catalog {}", code(catalog)),
        (None, Some(reason)) => prose(reason),
        (None, None) => String::new(),
    };
    vec![
        code(&row.package),
        code(&row.manifest),
        code(&row.dependency),
        prose(&row.kind),
        detail,
    ]
}

pub(crate) fn unused_dependency_row(row: &UnusedDependencyRow) -> Vec<String> {
    vec![
        code(&row.package),
        code(&row.manifest),
        code(&row.dependency),
        prose(&row.kind),
    ]
}

pub(crate) fn unused_optional_dependency_row(row: &UnusedOptionalDependencyRow) -> Vec<String> {
    vec![
        code(&row.package),
        code(&row.manifest),
        code(&row.dependency),
    ]
}

pub(crate) fn imported_dependency_row(row: &ImportedDependencyRow) -> Vec<String> {
    let importers: Vec<String> = row.importers.iter().map(String::as_str).map(code).collect();
    vec![
        code(&row.package),
        code(&row.manifest),
        code(&row.dependency),
        importers.join(", "),
    ]
}

pub(crate) fn unlisted_binary_row(row: &UnlistedBinaryRow) -> Vec<String> {
    let scripts: Vec<String> = row.scripts.iter().map(String::as_str).map(code).collect();
    vec![
        code(&row.package),
        code(&row.manifest),
        code(&row.binary),
        scripts.join(", "),
    ]
}

pub(crate) const OVERSIZED_FILE_COLUMNS: [&str; 3] = ["File", "Source lines", "Excess lines"];

pub(crate) fn oversized_file_row(row: &OversizedFileRow) -> Vec<String> {
    vec![
        code(&row.path),
        row.source_lines.to_string(),
        row.excess_lines.to_string(),
    ]
}

pub(crate) const OVERSIZED_FUNCTION: Noun = Noun {
    one: "Oversized function",
    many: "Oversized functions",
};

pub(crate) const OVERSIZED_FUNCTION_COLUMNS: [&str; 4] =
    ["Function", "Source lines", "Limit", "Excess lines"];

pub(crate) fn oversized_function_row(row: &OversizedFunctionRow) -> Vec<String> {
    vec![
        function_label(row.name.as_deref(), &row.path, row.line),
        row.source_lines.to_string(),
        row.max_source_lines.to_string(),
        row.excess_lines.to_string(),
    ]
}

pub(crate) const CLIENT_SERVER_BOUNDARY_COLUMNS: [&str; 3] = ["File", "Kind", "Details"];

pub(crate) fn client_server_boundary_row(row: &ClientServerBoundaryFindingRow) -> Vec<String> {
    vec![code(&row.path), code(&row.kind), prose(&row.message)]
}

pub(crate) fn orphan_file_row(row: &OrphanFileRow) -> Vec<String> {
    let details = if row.test_importers.is_empty() {
        prose(&row.message)
    } else {
        let importers: Vec<String> = row
            .test_importers
            .iter()
            .map(String::as_str)
            .map(code)
            .collect();
        format!("only imported by tests: {}", importers.join(", "))
    };
    vec![code(&row.path), prose(&row.kind), details]
}

pub(crate) fn unresolved_import_finding_row(row: &UnresolvedImportFindingRow) -> Vec<String> {
    vec![
        code(&row.importer),
        code(&row.specifier),
        prose(&row.reason),
    ]
}

fn symbol_finding_row(
    path: &str,
    line: u32,
    symbol: &str,
    kind: &str,
    message: &str,
) -> Vec<String> {
    vec![
        code(&format!("{path}:{line}")),
        code(symbol),
        prose(kind),
        prose(message),
    ]
}

pub(crate) fn unused_export_row(row: &UnusedExportRow) -> Vec<String> {
    symbol_finding_row(&row.path, row.line, &row.name, &row.kind, &row.message)
}

pub(crate) fn unused_member_row(row: &UnusedMemberRow) -> Vec<String> {
    let symbol = format!("{}.{}", row.owner, row.member);
    symbol_finding_row(&row.path, row.line, &symbol, &row.kind, &row.message)
}

pub(crate) fn export_hygiene_row(row: &ExportHygieneRow) -> Vec<String> {
    symbol_finding_row(&row.path, row.line, &row.name, &row.kind, &row.message)
}

fn test_gap_row(row: &TestGapFindingRow) -> Vec<String> {
    vec![
        function_label(row.name.as_deref(), &row.path, row.line),
        row.function_mass.0.to_string(),
        row.untested_share.0.to_string(),
    ]
}

fn mutation_gap_row(row: &MutationGapFindingRow) -> Vec<String> {
    vec![
        function_label(row.name.as_deref(), &row.path, row.line),
        row.surviving_mutants.to_string(),
        row.killed_mutants.to_string(),
        row.total_mutants.to_string(),
    ]
}

const CRAP_FUNCTION: Noun = Noun {
    one: "high-CRAP function",
    many: "high-CRAP functions",
};
const CRAP_COLUMNS: [&str; 5] = [
    "Function",
    "CRAP",
    "Complexity",
    "Coverage",
    "Function mass",
];

fn crap_row(row: &CrapFindingRow) -> Vec<String> {
    vec![
        function_label(row.name.as_deref(), &row.path, row.line),
        row.crap.0.to_string(),
        row.cyclomatic_complexity.to_string(),
        row.coverage.0.to_string(),
        row.function_mass.0.to_string(),
    ]
}

fn files_not_measured(report: &Report) -> Vec<String> {
    let skipped = report
        .skipped
        .iter()
        .map(|entry| (entry.path.as_str(), prose(&entry.reason)));
    let declaration_only = report
        .declaration_only
        .iter()
        .map(|path| (path.as_str(), "declaration only".to_string()));
    let submodules = report
        .submodules
        .iter()
        .map(|path| (path.as_str(), "Git submodule".to_string()));
    skipped
        .chain(declaration_only)
        .chain(submodules)
        .map(|(path, why)| format!("- {}: {why}", code(path)))
        .collect()
}

pub(crate) fn list(items: impl Iterator<Item = String>) -> String {
    items
        .map(|item| format!("- {item}"))
        .collect::<Vec<_>>()
        .join("\n")
}

pub(crate) fn table(columns: &[&str], rows: Vec<Vec<String>>) -> String {
    let header = table_row(columns.iter().map(|column| column.to_string()));
    let delimiter = table_row(columns.iter().map(|column| "-".repeat(column.len())));
    let body = rows.into_iter().map(table_row);
    [header, delimiter]
        .into_iter()
        .chain(body)
        .collect::<Vec<_>>()
        .join("\n")
}

fn table_row(cells: impl IntoIterator<Item = String>) -> String {
    let cells: Vec<String> = cells
        .into_iter()
        .map(|cell| cell.replace('|', "\\|"))
        .collect();
    format!("| {} |", cells.join(" | "))
}

const GITHUB_CODE_FENCE_MAX_BACKTICKS: usize = 80;

pub(crate) fn code(text: &str) -> String {
    let mut text = on_one_line(text);
    let mut longest_backtick_run = text
        .split(|character| character != '`')
        .map(str::len)
        .max()
        .unwrap_or(0);
    if longest_backtick_run >= GITHUB_CODE_FENCE_MAX_BACKTICKS {
        text = text.replace('`', "\\u{60}");
        longest_backtick_run = 0;
    }
    let fence = "`".repeat(longest_backtick_run + 1);
    let padding = if text.starts_with('`') || text.ends_with('`') {
        " "
    } else {
        ""
    };
    format!("{fence}{padding}{text}{padding}{fence}")
}

pub(crate) fn prose(text: &str) -> String {
    on_one_line(text)
        .chars()
        .fold(String::new(), |mut escaped, character| {
            if character.is_control() {
                escaped.extend(character.escape_default());
                return escaped;
            }
            if matches!(
                character,
                '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '&' | '~'
            ) {
                escaped.push('\\');
            }
            escaped.push(character);
            escaped
        })
}

const WARNING_START_MAX_CHARS: usize = 300;
const WARNING_END_MAX_CHARS: usize = 200;

pub(crate) fn manifest_warning(warning: &str) -> String {
    let start_end = warning.char_indices().nth(WARNING_START_MAX_CHARS);
    let end_start = warning.char_indices().nth_back(WARNING_END_MAX_CHARS - 1);
    match (start_end, end_start) {
        (Some((start_end, _)), Some((end_start, _))) if start_end < end_start => prose(&format!(
            "{} ... {}",
            &warning[..start_end],
            &warning[end_start..]
        )),
        _ => prose(warning),
    }
}

fn on_one_line(text: &str) -> String {
    text.split(|character: char| {
        matches!(
            character,
            '\r' | '\n' | '\u{0085}' | '\u{2028}' | '\u{2029}'
        )
    })
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(" ")
}

fn push_suppressions(blocks: &mut Vec<String>, suppressions: Option<&ReportSuppressions>) {
    let Some(suppressions) = suppressions else {
        return;
    };
    if !suppressions.entries.is_empty() {
        blocks.push("## Suppressions".to_string());
        blocks.push(table(
            &["Location", "Kind", "Target", "Matched", "Reason"],
            suppressions
                .entries
                .iter()
                .map(suppression_entry_row)
                .collect(),
        ));
    }
    if !suppressions.stale.is_empty() {
        blocks.push("## Stale suppressions".to_string());
        blocks.push(table(
            &["Location", "Kind", "Target", "Status", "Message", "Reason"],
            suppressions
                .stale
                .iter()
                .map(stale_suppression_row)
                .collect(),
        ));
    }
}

fn suppression_entry_row(entry: &SuppressionEntryRow) -> Vec<String> {
    vec![
        code(&format!("{}:{}", entry.path, entry.line)),
        code(entry.kind.key()),
        code(&entry.target),
        entry.matched_findings.to_string(),
        entry
            .reason
            .as_deref()
            .map_or_else(|| "-".to_string(), prose),
    ]
}

fn stale_suppression_row(row: &StaleSuppressionRow) -> Vec<String> {
    vec![
        code(&format!("{}:{}", row.path, row.line)),
        code(row.kind.key()),
        code(&row.target),
        code(row.status.key()),
        prose(&row.message),
        row.reason.as_deref().map_or_else(|| "-".to_string(), prose),
    ]
}
