use std::collections::BTreeSet;

use crate::measurement::CommitMeasurement;
use crate::sarif::{ListedExternalMetric, ListedFindings, SarifLog};
use crate::{RatchetFailure, ReportError, TEST_GAP_DIFF_NOTE};
use codeint_config::{
    Budgets, DiffCheckRule, FindingsShown, MeasuredBaselineMetric, MeasuredRatchetMetric, Ratchet,
    RatchetVersionMismatch, RegressionLimits, ReportFormat,
};

mod classify;
mod markdown;
mod regressions;
#[cfg(test)]
mod tests;
mod text;
mod types;

pub use types::{
    BaseCommit, BaseDiffEdits, BaseFileEdits, DiffCheckFinding, DiffCheckRuleChanges,
    DiffChecksSection, DiffReport, DiffReportOptions, EditedLineRange, ExcusedTestRemoval, Head,
    HeadCommit, NewFileBudgetFailure,
};
pub(crate) use types::{Regression, SourceSetChangesSections};

use types::{BaseEntry, HeadEntry, ManifestWarnings};
#[cfg(test)]
use types::{MetricChanges, RegressionRule};

const WORKING_TREE: &str = "working tree";

impl DiffReport {
    pub fn compare(
        base: BaseCommit,
        head: Head,
        base_measurement: CommitMeasurement,
        head_measurement: CommitMeasurement,
        findings: FindingsShown,
        budgets: &Budgets,
        limits: &RegressionLimits,
    ) -> DiffReport {
        DiffReport::compare_with_options(
            base,
            head,
            base_measurement,
            head_measurement,
            DiffReportOptions::new(findings, budgets, limits),
        )
    }

    pub fn compare_with_options(
        base: BaseCommit,
        head: Head,
        base_measurement: CommitMeasurement,
        head_measurement: CommitMeasurement,
        options: DiffReportOptions<'_>,
    ) -> DiffReport {
        let mut source_sets = SourceSetChangesSections::default();
        let manifest_warnings = ManifestWarnings {
            base: base_measurement.manifest_warnings().to_vec(),
            head: head_measurement.manifest_warnings().to_vec(),
        };
        let mut base_parts = base_measurement.into_diff_parts();
        let mut head_parts = head_measurement.into_diff_parts();
        for ((source_set, base), (_, head)) in base_parts
            .source_sets
            .into_iter()
            .zip(head_parts.source_sets)
        {
            if base.files > 0 || head.files > 0 {
                *source_sets.slot(source_set) = Some(classify::source_set_changes(
                    source_set, base, head, &options,
                ));
            }
        }
        let dependencies = classify::dependencies_changes(
            base_parts.dependencies,
            head_parts.dependencies,
            options.findings,
            options.ownership,
            options.baseline,
            &options.renames,
        );
        let diff_checks =
            build_diff_checks_section(options.diff_checks, options.findings, options.ownership);
        let mut excused_test_removals = options.excused_test_removals;
        excused_test_removals.sort();
        let mut over_budget_failures = regressions::over_budget(&source_sets, options.budgets);
        if let Some(deps) = &dependencies {
            over_budget_failures.extend(deps.over_budget(options.budgets));
        }
        let coverage_unmatched_note = options
            .new_files
            .as_ref()
            .and_then(|measurement| {
                measurement
                    .new_file_test_gap
                    .as_ref()
                    .or(measurement.new_file_crap.as_ref())
            })
            .and_then(|gap| crate::format_unmatched_coverage_note(&gap.unmatched_coverage_paths));
        let mutation_unmatched_note = options
            .new_files
            .as_ref()
            .and_then(|measurement| measurement.new_file_mutation_gap.as_ref())
            .and_then(|gap| crate::format_unmatched_mutation_note(&gap.unmatched_mutation_paths));
        let mutation_gap_note =
            options
                .include_mutation_gap_note
                .then(|| match mutation_unmatched_note {
                    Some(note) => format!("{}\n{note}", crate::MUTATION_GAP_DIFF_NOTE),
                    None => crate::MUTATION_GAP_DIFF_NOTE.to_owned(),
                });
        let test_gap_note = options
            .include_test_gap_note
            .then(|| match coverage_unmatched_note {
                Some(note) => format!("{TEST_GAP_DIFF_NOTE}\n{note}"),
                None => TEST_GAP_DIFF_NOTE.to_owned(),
            });
        let over_new_file_budget_failures =
            options.new_file_budgets.map_or_else(Vec::new, |budgets| {
                regressions::over_new_file_budget(options.new_files, budgets)
            });
        let empty_changed_files = BTreeSet::new();
        let per_file_targets = if options.limits.per_file() {
            &options.changed_files
        } else {
            &empty_changed_files
        };
        let mut regression_failures =
            regressions::regressions(&source_sets, options.limits, per_file_targets);
        if let Some(deps) = &dependencies {
            regression_failures.extend(deps.regressions(options.limits, per_file_targets));
        }
        if let Some(checks) = &diff_checks {
            regression_failures.extend(regressions::diff_check_regressions(checks, options.limits));
        }
        collect_language_diff_gates(
            LanguageDiffGateInputs {
                top_source_sets: &source_sets,
                top_dependencies: dependencies.as_ref(),
                base_only_language: base_parts.only_language.as_deref(),
                head_only_language: head_parts.only_language.as_deref(),
                base_languages: &mut base_parts.languages,
                head_languages: &mut head_parts.languages,
                budgets: options.budgets,
                limits: options.limits,
                findings: options.findings,
                ownership: options.ownership,
                baseline: options.baseline,
                renames: &options.renames,
                per_file_targets,
            },
            &mut over_budget_failures,
            &mut regression_failures,
        );
        let next_steps = diff_next_steps(
            &source_sets,
            &over_budget_failures,
            &over_new_file_budget_failures,
            &[],
            &regression_failures,
        );
        DiffReport {
            base: BaseEntry {
                git_ref: base.git_ref,
                merge_base: base.merge_base,
            },
            head: head_entry(head),
            over_budget: over_budget_failures,
            over_new_file_budget: over_new_file_budget_failures,
            over_ratchet: Vec::new(),
            regressions: regression_failures,
            next_steps,
            source_sets,
            test_gap_note,
            mutation_gap_note,
            ratchet_note: None,
            manifest_warnings,
            dependencies,
            diff_checks,
            excused_test_removals,
            code_added_elsewhere: options.code_added_elsewhere,
            show_all: options.findings == FindingsShown::All,
        }
    }

    pub fn base_merge_base(&self) -> &str {
        &self.base.merge_base
    }

    pub fn head_commit(&self) -> Option<&str> {
        match &self.head {
            HeadEntry::WorkingTree(_) => None,
            HeadEntry::Commit { commit, .. } => Some(commit.as_str()),
        }
    }

    pub fn over_new_file_budget(&self) -> &[NewFileBudgetFailure] {
        &self.over_new_file_budget
    }

    pub fn over_ratchet(&self) -> &[RatchetFailure] {
        &self.over_ratchet
    }

    pub fn set_ratchet_note(&mut self, note: impl Into<String>) {
        self.ratchet_note = Some(note.into());
    }

    pub fn head_ratchet_metrics(&self) -> Vec<MeasuredRatchetMetric> {
        crate::ratchet::collect_ratchet_metrics(&self.source_sets, self.dependencies.as_ref())
    }

    pub fn head_baseline_metrics(&self) -> Vec<MeasuredBaselineMetric> {
        self.head_ratchet_metrics()
            .into_iter()
            .map(|item| MeasuredBaselineMetric {
                source_set: item.source_set,
                metric: item.metric,
                metric_version: item.metric_version,
                findings: Vec::new(),
            })
            .collect()
    }

    pub fn apply_ratchet(&mut self, ratchet: &Ratchet) -> Result<(), Vec<RatchetVersionMismatch>> {
        self.over_ratchet =
            crate::ratchet::evaluate_ratchet(ratchet, &self.head_ratchet_metrics())?;
        self.next_steps = diff_next_steps(
            &self.source_sets,
            &self.over_budget,
            &self.over_new_file_budget,
            &self.over_ratchet,
            &self.regressions,
        );
        Ok(())
    }

    pub fn failure_messages(&self) -> Vec<String> {
        self.over_budget
            .iter()
            .map(ToString::to_string)
            .chain(self.over_new_file_budget.iter().map(ToString::to_string))
            .chain(self.over_ratchet.iter().map(ToString::to_string))
            .chain(self.regressions.iter().map(ToString::to_string))
            .collect()
    }

    pub(crate) fn set_show_all(&mut self, show_all: bool) {
        self.show_all = show_all;
    }

    pub fn render(&self, format: ReportFormat) -> Result<String, ReportError> {
        match format {
            ReportFormat::Toon => crate::render_toon(self),
            ReportFormat::Text => Ok(text::render(self)),
            ReportFormat::Json => crate::render_json(self),
            ReportFormat::Sarif => serde_json::to_string_pretty(&self.new_findings_as_sarif())
                .map_err(ReportError::Sarif),
            ReportFormat::Markdown => Ok(markdown::render(self)),
            ReportFormat::Codeclimate => crate::codeclimate::render_diff(self),
        }
    }

    pub(crate) fn populate_external_metric_names(&mut self) {
        for slot in self.source_sets.iter_mut() {
            for (key, external) in &mut slot.external_metrics {
                if external.name.is_empty() {
                    external.name = key.clone();
                }
            }
        }
    }

    pub(crate) fn new_findings_as_sarif(&self) -> SarifLog {
        let dependencies = listed_dependencies_from!(&self.dependencies, new);
        SarifLog::listing(
            self.source_sets.iter().map(|(source_set, changes)| {
                (
                    source_set,
                    ListedFindings {
                        eroded_functions: &changes.erosion.new.listed,
                        cognitive_complexity: &changes.cognitive_complexity.new.listed,
                        clone_groups: &changes.duplication.groups.new.listed,
                        clone_families: changes
                            .duplication
                            .clone_families
                            .as_ref()
                            .map_or(&[], |families| families.new.listed.as_slice()),
                        clustered_clone_group_ids: changes
                            .duplication
                            .clone_families
                            .as_ref()
                            .map_or(&[], |families| {
                                families.unlisted_clone_family_group_ids.as_slice()
                            }),
                        diverged_clone_siblings: &changes
                            .duplication
                            .diverged_clone_siblings
                            .listed,
                        flagged_lines: &changes.verbosity.new.listed,
                        import_cycles: changes
                            .import_cycles
                            .as_ref()
                            .map_or(&[], |cycles| cycles.new.listed.as_slice()),
                        boundaries: changes
                            .boundaries
                            .as_ref()
                            .map_or(&[], |boundaries| boundaries.new.listed.as_slice()),
                        orphan_files: changes
                            .orphan_files
                            .as_ref()
                            .map_or(&[], |orphans| orphans.new.listed.as_slice()),
                        unresolved_imports: changes
                            .unresolved_imports
                            .as_ref()
                            .map_or(&[], |unresolved| unresolved.new.listed.as_slice()),
                        unused_exports: changes
                            .unused_exports
                            .as_ref()
                            .map_or(&[], |unused| unused.new.listed.as_slice()),
                        unused_members: changes
                            .unused_members
                            .as_ref()
                            .map_or(&[], |unused| unused.new.listed.as_slice()),
                        export_hygiene: changes
                            .export_hygiene
                            .as_ref()
                            .map_or(&[], |hygiene| hygiene.new.listed.as_slice()),
                        file_size: changes
                            .file_size
                            .as_ref()
                            .map_or(&[], |file_size| file_size.new.listed.as_slice()),
                        function_size: changes
                            .function_size
                            .as_ref()
                            .map_or(&[], |function_size| function_size.new.listed.as_slice()),
                        package_cycles: changes
                            .package_cycles
                            .package_cycles
                            .as_ref()
                            .map_or(&[], |package_cycles| package_cycles.new.listed.as_slice()),
                        client_server_boundaries: changes
                            .extra_boundaries
                            .client_server_boundaries
                            .as_ref()
                            .map_or(&[], |boundaries| boundaries.new.listed.as_slice()),
                        test_gap: &[],
                        mutation_gap: &[],
                        crap: &[],
                        hazards: changes
                            .hazards
                            .as_ref()
                            .map_or(&[], |hazards| hazards.new.listed.as_slice()),
                        policies: changes
                            .policies
                            .as_ref()
                            .map_or(&[], |policies| policies.new.listed.as_slice()),
                        external_metrics: changes
                            .external_metrics
                            .iter()
                            .map(|(key, external)| ListedExternalMetric {
                                key: key.as_str(),
                                name: external.name.as_str(),
                                description: external.description.as_str(),
                                findings: &external.changes.new.listed,
                            })
                            .collect(),
                    },
                )
            }),
            dependencies,
        )
        .with_new_file_budget_failures(&self.over_new_file_budget)
        .with_ratchet_failures(&self.over_ratchet)
        .with_per_file_regressions(&self.regressions)
        .with_diff_checks(self.diff_checks.as_ref())
        .with_excused_test_removals(&self.excused_test_removals, &self.code_added_elsewhere)
    }
}

fn build_diff_checks_section(
    raw: std::collections::BTreeMap<DiffCheckRule, Vec<DiffCheckFinding>>,
    findings_shown: FindingsShown,
    ownership: crate::ownership::OwnershipOptions<'_>,
) -> Option<DiffChecksSection> {
    let mut section = DiffChecksSection::default();
    for (rule, mut items) in raw {
        items.sort_by(|left, right| {
            left.path
                .cmp(&right.path)
                .then(left.line.cmp(&right.line))
                .then(left.kind.cmp(&right.kind))
                .then(left.detail.cmp(&right.detail))
        });
        let findings =
            crate::Findings::worst_first_owned(items.into_iter(), ownership, findings_shown);
        if findings.listed.is_empty() && findings.left_out == 0 {
            continue;
        }
        section.insert(rule, DiffCheckRuleChanges { findings });
    }
    (!section.is_empty()).then_some(section)
}

fn head_entry(head: Head) -> HeadEntry {
    match head {
        Head::WorkingTree => HeadEntry::WorkingTree(WORKING_TREE.to_owned()),
        Head::Commit(HeadCommit { git_ref, commit }) => HeadEntry::Commit { git_ref, commit },
    }
}

fn diff_next_steps(
    source_sets: &SourceSetChangesSections,
    over_budget: &[crate::BudgetFailure],
    over_new_file_budget: &[NewFileBudgetFailure],
    over_ratchet: &[RatchetFailure],
    regressions: &[Regression],
) -> Vec<String> {
    let failing_metrics = regressions
        .iter()
        .map(|item| item.metric.as_str())
        .chain(over_budget.iter().map(|item| item.metric.as_str()))
        .chain(over_new_file_budget.iter().map(|item| item.metric.as_str()))
        .chain(over_ratchet.iter().map(|item| item.metric.as_str()));
    let cycle_pair = crate::remediation::first_import_cycle_pair(
        source_sets
            .iter()
            .filter_map(|(_, section)| section.import_cycles.as_ref())
            .flat_map(|cycles| cycles.new.listed.iter())
            .map(|cycle| cycle.modules.as_slice()),
    );
    let boundary_importer = source_sets
        .iter()
        .filter_map(|(_, section)| section.boundaries.as_ref())
        .find_map(|boundaries| boundaries.new.listed.first())
        .map(|finding| finding.importer.as_str());
    crate::remediation::assemble_next_steps(
        failing_metrics,
        cycle_pair,
        boundary_importer,
        false,
        !over_ratchet.is_empty(),
    )
}

struct LanguageDiffGateInputs<'a> {
    top_source_sets: &'a SourceSetChangesSections,
    top_dependencies: Option<&'a types::DependenciesChanges>,
    base_only_language: Option<&'a str>,
    head_only_language: Option<&'a str>,
    base_languages:
        &'a mut std::collections::BTreeMap<String, crate::measurement::LanguageCommitMeasurement>,
    head_languages:
        &'a mut std::collections::BTreeMap<String, crate::measurement::LanguageCommitMeasurement>,
    budgets: &'a Budgets,
    limits: &'a RegressionLimits,
    findings: FindingsShown,
    ownership: crate::OwnershipOptions<'a>,
    baseline: Option<&'a codeint_config::Baseline>,
    renames: &'a std::collections::BTreeMap<String, String>,
    per_file_targets: &'a BTreeSet<String>,
}

fn collect_language_diff_gates(
    inputs: LanguageDiffGateInputs<'_>,
    over_budget_failures: &mut Vec<crate::BudgetFailure>,
    regression_failures: &mut Vec<Regression>,
) {
    let scoped_languages: BTreeSet<&str> = inputs
        .budgets
        .language_names()
        .chain(inputs.limits.language_names())
        .collect();
    let gate_context = LanguageGateContext {
        budgets: inputs.budgets,
        limits: inputs.limits,
        per_file_targets: inputs.per_file_targets,
    };
    for language in scoped_languages {
        let base_entry = inputs.base_languages.remove(language);
        let head_entry = inputs.head_languages.remove(language);
        if base_entry.is_none() && head_entry.is_none() {
            if inputs.base_only_language == Some(language)
                && inputs.head_only_language == Some(language)
            {
                evaluate_language_gates_on_changes(
                    language,
                    inputs.top_source_sets,
                    inputs.top_dependencies,
                    gate_context,
                    over_budget_failures,
                    regression_failures,
                );
            }
            continue;
        }
        let (base_sets, base_deps) = base_entry.unwrap_or_default().into_parts();
        let (head_sets, head_deps) = head_entry.unwrap_or_default().into_parts();
        let mut lang_source_sets = SourceSetChangesSections::default();
        let mut lang_options =
            DiffReportOptions::new(inputs.findings, inputs.budgets, inputs.limits);
        lang_options.ownership = inputs.ownership;
        lang_options.baseline = inputs.baseline;
        lang_options.renames = inputs.renames.clone();
        for ((source_set, base), (_, head)) in base_sets.into_iter().zip(head_sets) {
            if base.files > 0 || head.files > 0 {
                *lang_source_sets.slot(source_set) = Some(classify::source_set_changes(
                    source_set,
                    base,
                    head,
                    &lang_options,
                ));
            }
        }
        let lang_deps = classify::dependencies_changes(
            base_deps,
            head_deps,
            inputs.findings,
            inputs.ownership,
            inputs.baseline,
            inputs.renames,
        );
        evaluate_language_gates_on_changes(
            language,
            &lang_source_sets,
            lang_deps.as_ref(),
            gate_context,
            over_budget_failures,
            regression_failures,
        );
    }
}

#[derive(Clone, Copy)]
struct LanguageGateContext<'a> {
    budgets: &'a Budgets,
    limits: &'a RegressionLimits,
    per_file_targets: &'a BTreeSet<String>,
}

fn evaluate_language_gates_on_changes(
    language: &str,
    source_sets: &SourceSetChangesSections,
    dependencies: Option<&types::DependenciesChanges>,
    context: LanguageGateContext<'_>,
    over_budget_failures: &mut Vec<crate::BudgetFailure>,
    regression_failures: &mut Vec<Regression>,
) {
    if let Some(lang_budgets) = context.budgets.language_budgets(language) {
        over_budget_failures.extend(regressions::over_language_budget(
            language,
            source_sets,
            lang_budgets,
        ));
        if let Some(deps) = dependencies {
            over_budget_failures.extend(deps.over_language_budget(language, lang_budgets));
        }
    }
    if let Some(lang_limits) = context.limits.language_limits(language) {
        regression_failures.extend(regressions::language_regressions(
            language,
            source_sets,
            lang_limits,
            context.per_file_targets,
        ));
        if let Some(deps) = dependencies {
            regression_failures.extend(deps.language_regressions(
                language,
                lang_limits,
                context.per_file_targets,
            ));
        }
    }
}
