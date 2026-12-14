use std::collections::BTreeSet;

use codeint_config::{
    Budgets, LanguageBudgets, LanguageRegressionLimits, NewFindingsRule, RegressionLimit,
    RegressionLimits,
};
use codeint_model::{Metric, SourceSet};

use super::types::{
    DependenciesChanges, DiffChecksSection, MetricChanges, NewFileBudgetFailure, Regression,
    RegressionRule, SourceSetChanges, SourceSetChangesSections,
};
use crate::measurement::{CommitMeasurement, SourceSetMeasurement};
use crate::{
    BudgetFailure, Decimal, dependency_over_budget, language_dependency_over_budget,
    over_language_budget as report_over_language_budget,
};

const REGRESSION_RULES: [RegressionRule; 3] = [
    RegressionRule::RatioRise,
    RegressionRule::NewFindings,
    RegressionRule::NumeratorRise,
];

pub(super) fn over_budget(
    source_sets: &SourceSetChangesSections,
    budgets: &Budgets,
) -> Vec<BudgetFailure> {
    crate::over_budget(
        budgets,
        source_sets.iter().flat_map(|(source_set, changes)| {
            changes
                .metric_summaries()
                .into_iter()
                .map(move |summary| (source_set, summary.key, summary.head_budgeted_ratio))
        }),
    )
}

pub(super) fn over_language_budget(
    language: &str,
    source_sets: &SourceSetChangesSections,
    budgets: &LanguageBudgets,
) -> Vec<BudgetFailure> {
    report_over_language_budget(
        language,
        budgets,
        source_sets.iter().flat_map(|(source_set, changes)| {
            changes
                .metric_summaries()
                .into_iter()
                .map(move |summary| (source_set, summary.key, summary.head_budgeted_ratio))
        }),
    )
}

pub(super) fn over_new_file_budget(
    new_files: Option<CommitMeasurement>,
    budgets: &Budgets,
) -> Vec<NewFileBudgetFailure> {
    let Some(mut measurement) = new_files else {
        return Vec::new();
    };
    if budgets.is_empty() {
        return Vec::new();
    }
    let test_gap = measurement.new_file_test_gap.as_ref().map(|gap| gap.ratio);
    let mutation_gap = measurement
        .new_file_mutation_gap
        .as_ref()
        .map(|gap| gap.ratio);
    let crap = measurement.new_file_crap.as_ref().map(|gap| gap.ratio);
    let test_gap_by_language = std::mem::take(&mut measurement.new_file_test_gap_by_language);
    let mutation_gap_by_language =
        std::mem::take(&mut measurement.new_file_mutation_gap_by_language);
    let crap_by_language = std::mem::take(&mut measurement.new_file_crap_by_language);
    let only_language = measurement.only_language.clone();
    let mut language_measurements = std::mem::take(&mut measurement.languages);
    let source_sets = measurement.into_source_sets();
    let mut failures = Vec::new();
    collect_new_file_budget_failures(
        None,
        &source_sets,
        [
            test_gap.map(|ratio| (Metric::TestGap.key(), ratio)),
            mutation_gap.map(|ratio| (Metric::MutationGap.key(), ratio)),
            crap.map(|ratio| (Metric::Crap.key(), ratio)),
        ],
        |source_set, metric| budgets.budget_for_key(source_set, metric),
        &mut failures,
    );
    for language in budgets.language_names() {
        let Some(lang_budgets) = budgets.language_budgets(language) else {
            continue;
        };
        let lang_test_gap = test_gap_by_language.get(language).copied();
        let lang_mutation_gap = mutation_gap_by_language.get(language).copied();
        let lang_crap = crap_by_language.get(language).copied();
        if let Some(lang_measurement) = language_measurements.remove(language) {
            let lang_sets = lang_measurement.into_source_sets();
            collect_new_file_budget_failures(
                Some(language),
                &lang_sets,
                [
                    lang_test_gap.map(|ratio| (Metric::TestGap.key(), ratio)),
                    lang_mutation_gap.map(|ratio| (Metric::MutationGap.key(), ratio)),
                    lang_crap.map(|ratio| (Metric::Crap.key(), ratio)),
                ],
                |source_set, metric| lang_budgets.budget_for_key(source_set, metric),
                &mut failures,
            );
        } else if only_language.as_deref() == Some(language) {
            collect_new_file_budget_failures(
                Some(language),
                &source_sets,
                [
                    lang_test_gap
                        .or(test_gap)
                        .map(|ratio| (Metric::TestGap.key(), ratio)),
                    lang_mutation_gap
                        .or(mutation_gap)
                        .map(|ratio| (Metric::MutationGap.key(), ratio)),
                    lang_crap.or(crap).map(|ratio| (Metric::Crap.key(), ratio)),
                ],
                |source_set, metric| lang_budgets.budget_for_key(source_set, metric),
                &mut failures,
            );
        }
    }
    failures
}

fn collect_new_file_budget_failures(
    language: Option<&str>,
    source_sets: &[(SourceSet, SourceSetMeasurement); 4],
    production_gaps: [Option<(&str, f64)>; 3],
    lookup: impl Fn(SourceSet, &str) -> Option<codeint_config::Budget>,
    failures: &mut Vec<NewFileBudgetFailure>,
) {
    for (source_set, set_measurement) in source_sets {
        if set_measurement.files == 0 {
            continue;
        }
        let mut ratios = source_set_measurement_ratios(set_measurement);
        if *source_set == SourceSet::Production {
            ratios.extend(production_gaps.into_iter().flatten());
        }
        for (metric, ratio) in ratios {
            let rounded = Decimal::rounded(ratio);
            if let Some(budget) = lookup(*source_set, metric)
                && !budget.admits(rounded.0)
            {
                failures.push(NewFileBudgetFailure {
                    language: language.map(str::to_owned),
                    source_set: source_set.key().to_owned(),
                    metric: metric.to_owned(),
                    ratio: rounded,
                    budget: budget.ratio(),
                    files: set_measurement.files,
                });
            }
        }
    }
}

fn source_set_measurement_ratios(measurement: &SourceSetMeasurement) -> Vec<(&str, f64)> {
    let optional = [
        (
            Metric::ImportCycles,
            measurement
                .import_cycles
                .as_ref()
                .map(|metric| metric.ratio),
        ),
        (
            Metric::Boundaries,
            measurement.boundaries.as_ref().map(|metric| metric.ratio),
        ),
        (
            Metric::OrphanFiles,
            measurement.orphan_files.as_ref().map(|metric| metric.ratio),
        ),
        (
            Metric::UnusedExports,
            measurement
                .unused_exports
                .as_ref()
                .map(|metric| metric.ratio),
        ),
        (
            Metric::FileSize,
            measurement.file_size.as_ref().map(|metric| metric.ratio),
        ),
        (
            Metric::FunctionSize,
            measurement
                .function_size
                .as_ref()
                .map(|metric| metric.ratio),
        ),
        (
            Metric::PackageCycles,
            measurement
                .package_cycles
                .package_cycles
                .as_ref()
                .map(|metric| metric.ratio),
        ),
        (
            Metric::Hazards,
            measurement.hazards.as_ref().map(|metric| metric.ratio),
        ),
        (
            Metric::Policies,
            measurement.policies.as_ref().map(|metric| metric.ratio),
        ),
        (
            Metric::ExportHygiene,
            measurement
                .export_hygiene
                .as_ref()
                .map(|metric| metric.ratio),
        ),
        (
            Metric::UnusedMembers,
            measurement
                .unused_members
                .as_ref()
                .map(|metric| metric.ratio),
        ),
        (
            Metric::UnresolvedImports,
            measurement
                .unresolved_imports
                .as_ref()
                .map(|metric| metric.ratio),
        ),
        (
            Metric::ClientServerBoundaries,
            measurement
                .extra_boundaries
                .client_server_boundaries
                .as_ref()
                .map(|metric| metric.ratio),
        ),
    ];
    let mut ratios = vec![
        (Metric::Erosion.key(), measurement.erosion.ratio),
        (
            Metric::CognitiveComplexity.key(),
            measurement.cognitive_complexity.ratio,
        ),
        (Metric::Duplication.key(), measurement.duplication.ratio),
        (Metric::Verbosity.key(), measurement.verbosity.ratio),
    ];
    ratios.extend(
        optional
            .into_iter()
            .filter_map(|(metric, ratio)| ratio.map(|value| (metric.key(), value))),
    );
    ratios.extend(
        measurement
            .external_metrics
            .iter()
            .map(|(key, external)| (key.as_str(), external.measurement.ratio)),
    );
    ratios
}

pub(super) fn regressions(
    source_sets: &SourceSetChangesSections,
    limits: &RegressionLimits,
    changed_files: &BTreeSet<String>,
) -> Vec<Regression> {
    source_sets
        .iter()
        .flat_map(|(source_set, changes)| {
            changes.regressions_with(None, source_set, changed_files, |key| {
                Some(limits.limit_for_key(source_set, key))
            })
        })
        .collect()
}

pub(super) fn language_regressions(
    language: &str,
    source_sets: &SourceSetChangesSections,
    limits: &LanguageRegressionLimits,
    changed_files: &BTreeSet<String>,
) -> Vec<Regression> {
    source_sets
        .iter()
        .flat_map(|(source_set, changes)| {
            changes.regressions_with(Some(language), source_set, changed_files, |key| {
                limits.limit_for_key(source_set, key)
            })
        })
        .collect()
}

pub(super) fn diff_check_regressions(
    diff_checks: &DiffChecksSection,
    limits: &RegressionLimits,
) -> Vec<Regression> {
    let mut found = Vec::new();
    for (rule, changes) in diff_checks.iter() {
        let count = changes.total_count();
        if count == 0 {
            continue;
        }
        let limit = limits.limit_for_diff_check(rule);
        if limit.new_findings != NewFindingsRule::Never {
            found.push(Regression {
                language: None,
                source_set: None,
                file: None,
                metric: rule.key().to_owned(),
                rule: RegressionRule::NewFindings,
                base: Decimal(0.0),
                head: Decimal(count as f64),
                new_findings: count,
                ratio_rise_limit: limit.ratio_rise.ratio(),
            });
        }
    }
    found
}

impl SourceSetChanges {
    fn regressions_with(
        &self,
        language: Option<&str>,
        source_set: SourceSet,
        changed_files: &BTreeSet<String>,
        lookup: impl Fn(&str) -> Option<RegressionLimit>,
    ) -> Vec<Regression> {
        let mut found = Vec::new();
        let ctx = (language, source_set, changed_files, &lookup);
        push_metric(&mut found, &self.erosion, Metric::Erosion.key(), ctx);
        push_metric(
            &mut found,
            &self.cognitive_complexity,
            Metric::CognitiveComplexity.key(),
            ctx,
        );
        push_metric(
            &mut found,
            &self.duplication.groups,
            Metric::Duplication.key(),
            ctx,
        );
        push_metric(&mut found, &self.verbosity, Metric::Verbosity.key(), ctx);
        push_opt_metric(
            &mut found,
            self.import_cycles.as_ref(),
            Metric::ImportCycles.key(),
            ctx,
        );
        push_opt_metric(
            &mut found,
            self.boundaries.as_ref(),
            Metric::Boundaries.key(),
            ctx,
        );
        push_opt_metric(
            &mut found,
            self.orphan_files.as_ref(),
            Metric::OrphanFiles.key(),
            ctx,
        );
        push_opt_metric(
            &mut found,
            self.unresolved_imports.as_ref(),
            Metric::UnresolvedImports.key(),
            ctx,
        );
        push_opt_metric(
            &mut found,
            self.unused_exports.as_ref(),
            Metric::UnusedExports.key(),
            ctx,
        );
        push_opt_metric(
            &mut found,
            self.unused_members.as_ref(),
            Metric::UnusedMembers.key(),
            ctx,
        );
        push_opt_metric(
            &mut found,
            self.export_hygiene.as_ref(),
            Metric::ExportHygiene.key(),
            ctx,
        );
        push_opt_metric(
            &mut found,
            self.file_size.as_ref(),
            Metric::FileSize.key(),
            ctx,
        );
        push_opt_metric(
            &mut found,
            self.function_size.as_ref(),
            Metric::FunctionSize.key(),
            ctx,
        );
        push_opt_metric(
            &mut found,
            self.package_cycles.package_cycles.as_ref(),
            Metric::PackageCycles.key(),
            ctx,
        );
        push_opt_metric(
            &mut found,
            self.extra_boundaries.client_server_boundaries.as_ref(),
            Metric::ClientServerBoundaries.key(),
            ctx,
        );
        push_opt_metric(
            &mut found,
            self.hazards.as_ref(),
            Metric::Hazards.key(),
            ctx,
        );
        push_opt_metric(
            &mut found,
            self.policies.as_ref(),
            Metric::Policies.key(),
            ctx,
        );
        for (key, external) in &self.external_metrics {
            push_metric(&mut found, &external.changes, key, ctx);
        }
        found
    }
}

fn push_metric<T, F: Fn(&str) -> Option<RegressionLimit>>(
    found: &mut Vec<Regression>,
    changes: &MetricChanges<T>,
    metric_key: &str,
    (language, source_set, changed_files, lookup): (Option<&str>, SourceSet, &BTreeSet<String>, &F),
) {
    if let Some(limit) = lookup(metric_key) {
        found.extend(changes.regressions_with_limit(
            language,
            Some(source_set.key()),
            metric_key,
            limit,
            changed_files,
        ));
    }
}

fn push_opt_metric<T, F: Fn(&str) -> Option<RegressionLimit>>(
    found: &mut Vec<Regression>,
    changes: Option<&MetricChanges<T>>,
    metric_key: &str,
    ctx: (Option<&str>, SourceSet, &BTreeSet<String>, &F),
) {
    if let Some(changes) = changes {
        push_metric(found, changes, metric_key, ctx);
    }
}

impl DependenciesChanges {
    fn head_budgeted_ratios(&self) -> [(Metric, crate::baseline::BudgetedRatio); 8] {
        [
            (
                Metric::UnusedDependencies,
                self.unused_dependencies.head_budgeted_ratio,
            ),
            (
                Metric::UnlistedDependencies,
                self.unlisted_dependencies.head_budgeted_ratio,
            ),
            (
                Metric::DevInProductionDependencies,
                self.dev_in_production_dependencies.head_budgeted_ratio,
            ),
            (
                Metric::TypeOnlyDependencies,
                self.type_only_dependencies.head_budgeted_ratio,
            ),
            (
                Metric::TestOnlyDependencies,
                self.test_only_dependencies.head_budgeted_ratio,
            ),
            (
                Metric::UnusedOptionalDependencies,
                self.unused_optional_dependencies.head_budgeted_ratio,
            ),
            (
                Metric::DependencyCatalogsAndOverrides,
                self.dependency_catalogs_and_overrides.head_budgeted_ratio,
            ),
            (
                Metric::UnlistedBinaries,
                self.unlisted_binaries.head_budgeted_ratio,
            ),
        ]
    }

    pub(super) fn over_budget(&self, budgets: &Budgets) -> Vec<BudgetFailure> {
        dependency_over_budget(budgets, self.head_budgeted_ratios())
    }

    pub(super) fn over_language_budget(
        &self,
        language: &str,
        budgets: &LanguageBudgets,
    ) -> Vec<BudgetFailure> {
        language_dependency_over_budget(language, budgets, self.head_budgeted_ratios())
    }

    pub(super) fn regressions(
        &self,
        limits: &RegressionLimits,
        changed_files: &BTreeSet<String>,
    ) -> Vec<Regression> {
        let mut found = Vec::new();
        found.extend(self.unused_dependencies.regressions_with_limit(
            None,
            None,
            Metric::UnusedDependencies.key(),
            limits.limit_for_dependency(Metric::UnusedDependencies.key()),
            changed_files,
        ));
        found.extend(self.unlisted_dependencies.regressions_with_limit(
            None,
            None,
            Metric::UnlistedDependencies.key(),
            limits.limit_for_dependency(Metric::UnlistedDependencies.key()),
            changed_files,
        ));
        found.extend(self.dev_in_production_dependencies.regressions_with_limit(
            None,
            None,
            Metric::DevInProductionDependencies.key(),
            limits.limit_for_dependency(Metric::DevInProductionDependencies.key()),
            changed_files,
        ));
        found.extend(self.type_only_dependencies.regressions_with_limit(
            None,
            None,
            Metric::TypeOnlyDependencies.key(),
            limits.limit_for_dependency(Metric::TypeOnlyDependencies.key()),
            changed_files,
        ));
        found.extend(self.test_only_dependencies.regressions_with_limit(
            None,
            None,
            Metric::TestOnlyDependencies.key(),
            limits.limit_for_dependency(Metric::TestOnlyDependencies.key()),
            changed_files,
        ));
        found.extend(self.unused_optional_dependencies.regressions_with_limit(
            None,
            None,
            Metric::UnusedOptionalDependencies.key(),
            limits.limit_for_dependency(Metric::UnusedOptionalDependencies.key()),
            changed_files,
        ));
        found.extend(
            self.dependency_catalogs_and_overrides
                .regressions_with_limit(
                    None,
                    None,
                    Metric::DependencyCatalogsAndOverrides.key(),
                    limits.limit_for_dependency(Metric::DependencyCatalogsAndOverrides.key()),
                    changed_files,
                ),
        );
        found.extend(self.unlisted_binaries.regressions_with_limit(
            None,
            None,
            Metric::UnlistedBinaries.key(),
            limits.limit_for_dependency(Metric::UnlistedBinaries.key()),
            changed_files,
        ));
        found
    }

    pub(super) fn language_regressions(
        &self,
        language: &str,
        limits: &LanguageRegressionLimits,
        changed_files: &BTreeSet<String>,
    ) -> Vec<Regression> {
        let mut found = Vec::new();
        if let Some(limit) = limits.limit_for_dependency(Metric::UnusedDependencies.key()) {
            found.extend(self.unused_dependencies.regressions_with_limit(
                Some(language),
                None,
                Metric::UnusedDependencies.key(),
                limit,
                changed_files,
            ));
        }
        if let Some(limit) = limits.limit_for_dependency(Metric::UnlistedDependencies.key()) {
            found.extend(self.unlisted_dependencies.regressions_with_limit(
                Some(language),
                None,
                Metric::UnlistedDependencies.key(),
                limit,
                changed_files,
            ));
        }
        if let Some(limit) = limits.limit_for_dependency(Metric::DevInProductionDependencies.key())
        {
            found.extend(self.dev_in_production_dependencies.regressions_with_limit(
                Some(language),
                None,
                Metric::DevInProductionDependencies.key(),
                limit,
                changed_files,
            ));
        }
        if let Some(limit) = limits.limit_for_dependency(Metric::TypeOnlyDependencies.key()) {
            found.extend(self.type_only_dependencies.regressions_with_limit(
                Some(language),
                None,
                Metric::TypeOnlyDependencies.key(),
                limit,
                changed_files,
            ));
        }
        if let Some(limit) = limits.limit_for_dependency(Metric::TestOnlyDependencies.key()) {
            found.extend(self.test_only_dependencies.regressions_with_limit(
                Some(language),
                None,
                Metric::TestOnlyDependencies.key(),
                limit,
                changed_files,
            ));
        }
        if let Some(limit) = limits.limit_for_dependency(Metric::UnusedOptionalDependencies.key()) {
            found.extend(self.unused_optional_dependencies.regressions_with_limit(
                Some(language),
                None,
                Metric::UnusedOptionalDependencies.key(),
                limit,
                changed_files,
            ));
        }
        if let Some(limit) =
            limits.limit_for_dependency(Metric::DependencyCatalogsAndOverrides.key())
        {
            found.extend(
                self.dependency_catalogs_and_overrides
                    .regressions_with_limit(
                        Some(language),
                        None,
                        Metric::DependencyCatalogsAndOverrides.key(),
                        limit,
                        changed_files,
                    ),
            );
        }
        if let Some(limit) = limits.limit_for_dependency(Metric::UnlistedBinaries.key()) {
            found.extend(self.unlisted_binaries.regressions_with_limit(
                Some(language),
                None,
                Metric::UnlistedBinaries.key(),
                limit,
                changed_files,
            ));
        }
        found
    }
}

impl<T> MetricChanges<T> {
    fn regressions_with_limit(
        &self,
        language: Option<&str>,
        source_set: Option<&'static str>,
        metric_key: &str,
        limit: RegressionLimit,
        changed_files: &BTreeSet<String>,
    ) -> Vec<Regression> {
        let mut found: Vec<Regression> = REGRESSION_RULES
            .into_iter()
            .filter(|rule| self.breaks(*rule, limit))
            .map(|rule| {
                let (base, head) = self.compared_values(rule);
                Regression {
                    language: language.map(str::to_owned),
                    source_set: source_set.map(str::to_owned),
                    file: None,
                    metric: metric_key.to_owned(),
                    rule,
                    base,
                    head,
                    new_findings: self.new_findings(),
                    ratio_rise_limit: limit.ratio_rise.ratio(),
                }
            })
            .collect();
        found.extend(self.per_file_regressions_with_limit(
            language,
            source_set,
            metric_key,
            limit,
            changed_files,
        ));
        found
    }

    fn per_file_regressions_with_limit(
        &self,
        language: Option<&str>,
        source_set: Option<&'static str>,
        metric_key: &str,
        limit: RegressionLimit,
        changed_files: &BTreeSet<String>,
    ) -> Vec<Regression> {
        if limit.new_findings == NewFindingsRule::Never || changed_files.is_empty() {
            return Vec::new();
        }
        let mut found = Vec::new();
        for file in changed_files {
            let base = self
                .base_file_numerators
                .get(file)
                .copied()
                .unwrap_or(Decimal(0.0));
            let head = self
                .head_file_numerators
                .get(file)
                .copied()
                .unwrap_or(Decimal(0.0));
            let new_findings = self.new_findings_by_file.get(file).copied().unwrap_or(0);
            let rule = per_file_regression_rule(base, head, new_findings, limit.new_findings);
            if let Some(rule) = rule {
                found.push(Regression {
                    language: language.map(str::to_owned),
                    source_set: source_set.map(str::to_owned),
                    file: Some(file.clone()),
                    metric: metric_key.to_owned(),
                    rule,
                    base,
                    head,
                    new_findings,
                    ratio_rise_limit: limit.ratio_rise.ratio(),
                });
            }
        }
        found
    }

    pub(super) fn breaks(&self, rule: RegressionRule, limit: RegressionLimit) -> bool {
        let adds_findings = self.new_findings() > 0;
        let numerator_rises =
            Decimal::rounded(self.head_numerator.0).0 > Decimal::rounded(self.base_numerator.0).0;
        match rule {
            RegressionRule::RatioRise => !limit
                .ratio_rise
                .admits(Decimal::rounded(self.head_ratio.0 - self.base_ratio.0).0),
            RegressionRule::NewFindings => {
                adds_findings && limit.new_findings == NewFindingsRule::AnyNewFinding
            }
            RegressionRule::NumeratorRise => {
                numerator_rises
                    && matches!(
                        limit.new_findings,
                        NewFindingsRule::NumeratorRise | NewFindingsRule::AnyNewFinding
                    )
            }
            RegressionRule::PerFileNumeratorRise | RegressionRule::PerFileNewFindings => false,
        }
    }

    pub(super) fn new_findings(&self) -> usize {
        self.new.listed.len().saturating_add(self.new.left_out)
    }

    fn compared_values(&self, rule: RegressionRule) -> (Decimal, Decimal) {
        match rule {
            RegressionRule::RatioRise | RegressionRule::NewFindings => {
                (Decimal(self.base_ratio.0), Decimal(self.head_ratio.0))
            }
            RegressionRule::NumeratorRise
            | RegressionRule::PerFileNumeratorRise
            | RegressionRule::PerFileNewFindings => (
                Decimal::rounded(self.base_numerator.0),
                Decimal::rounded(self.head_numerator.0),
            ),
        }
    }
}

fn per_file_regression_rule(
    base: Decimal,
    head: Decimal,
    new_findings: usize,
    rule: NewFindingsRule,
) -> Option<RegressionRule> {
    if head.0 > base.0 {
        Some(RegressionRule::PerFileNumeratorRise)
    } else if rule == NewFindingsRule::AnyNewFinding && new_findings > 0 {
        Some(RegressionRule::PerFileNewFindings)
    } else {
        None
    }
}

impl Regression {
    pub(super) fn markdown_item(&self) -> String {
        match self.rule {
            RegressionRule::RatioRise | RegressionRule::NewFindings => {
                crate::markdown::sentence_item(self)
            }
            RegressionRule::NumeratorRise => format!(
                "The {} numerator {} rose from {} to {}.",
                self.scope_prose(),
                crate::markdown::code(numerator_key(&self.metric)),
                self.base.0,
                self.head.0
            ),
            RegressionRule::PerFileNumeratorRise => format!(
                "File {} regressed in {}: {} rose from {} to {}.",
                crate::markdown::code(self.file.as_deref().unwrap_or("")),
                self.scope_prose(),
                crate::markdown::code(numerator_key(&self.metric)),
                self.base.0,
                self.head.0
            ),
            RegressionRule::PerFileNewFindings => format!(
                "File {} regressed in {}: {} ({} from {} to {}).",
                crate::markdown::code(self.file.as_deref().unwrap_or("")),
                self.scope_prose(),
                new_findings_phrase(self.new_findings),
                crate::markdown::code(numerator_key(&self.metric)),
                self.base.0,
                self.head.0
            ),
        }
    }

    fn scope_prose(&self) -> String {
        let mut parts = Vec::new();
        if let Some(language) = self.language.as_deref() {
            parts.push(language.to_owned());
        }
        if let Some(source_set) = self.source_set.as_deref() {
            parts.push(crate::markdown::prose(source_set));
        }
        parts.push(crate::markdown::prose(&self.metric));
        parts.join(" ")
    }

    fn scope_plain(&self) -> String {
        let mut parts = Vec::new();
        if let Some(language) = self.language.as_deref() {
            parts.push(language);
        }
        if let Some(source_set) = self.source_set.as_deref() {
            parts.push(source_set);
        }
        parts.push(&self.metric);
        parts.join(" ")
    }
}

impl std::fmt::Display for Regression {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let scope = self.scope_plain();
        match self.rule {
            RegressionRule::RatioRise => write!(
                formatter,
                "the {scope} ratio rose from {} to {}, more than its Regression limit {}",
                self.base.0, self.head.0, self.ratio_rise_limit
            ),
            RegressionRule::NewFindings => write!(
                formatter,
                "the {scope} Metric has {}, and its Regression limit allows none",
                new_findings_phrase(self.new_findings)
            ),
            RegressionRule::NumeratorRise => write!(
                formatter,
                "the {scope} numerator {} rose from {} to {}",
                numerator_key(&self.metric),
                self.base.0,
                self.head.0
            ),
            RegressionRule::PerFileNumeratorRise => write!(
                formatter,
                "file {} regressed in {scope}: {} rose from {} to {}",
                self.file.as_deref().unwrap_or(""),
                numerator_key(&self.metric),
                self.base.0,
                self.head.0
            ),
            RegressionRule::PerFileNewFindings => write!(
                formatter,
                "file {} regressed in {scope}: {} with {} from {} to {}",
                self.file.as_deref().unwrap_or(""),
                new_findings_phrase(self.new_findings),
                numerator_key(&self.metric),
                self.base.0,
                self.head.0
            ),
        }
    }
}

fn numerator_key(metric_key: &str) -> &'static str {
    Metric::from_key(metric_key).map_or("numerator", Metric::numerator_field)
}

fn new_findings_phrase(count: usize) -> String {
    if count == 1 {
        "1 new Finding".to_owned()
    } else {
        format!("{count} new Findings")
    }
}
