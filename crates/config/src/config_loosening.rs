use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use codeint_model::{Metric, MetricScope, RepoPath, SourceSet};

use crate::config_file::{Budget, Budgets, Configuration, LanguageBudgets};
use crate::diff_checks::DiffCheckRule;
use crate::regression_limits::{LanguageRegressionLimits, NewFindingsRule, RegressionLimit};
use crate::thresholds::{DEFAULT_FUNCTION_SIZE_MAX_SOURCE_LINES, ThresholdOverride};

const DEFAULT_MAX_CYCLOMATIC_COMPLEXITY: u32 = 10;
const DEFAULT_MAX_COGNITIVE_COMPLEXITY: u32 = 15;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigLoosening {
    pub path: String,
    pub kind: &'static str,
    pub detail: String,
}

struct BudgetLabels {
    removed_kind: &'static str,
    raised_kind: &'static str,
    label: &'static str,
}

pub fn compare_configuration_loosening(
    config_path: &str,
    base: &Configuration,
    head: &Configuration,
) -> Vec<ConfigLoosening> {
    let mut found = Vec::new();
    compare_budgets(config_path, &base.budgets, &head.budgets, false, &mut found);
    compare_budgets(
        config_path,
        &base.new_file_budgets,
        &head.new_file_budgets,
        true,
        &mut found,
    );
    compare_regression_limits(config_path, base, head, &mut found);
    compare_ignore_lists(config_path, base, head, &mut found);
    compare_check_toggles(config_path, base, head, &mut found);
    compare_global_thresholds(config_path, base, head, &mut found);
    compare_duplication_loosening(config_path, base, head, &mut found);
    compare_threshold_overrides(config_path, base, head, &mut found);
    found
}

fn push_loosening(
    found: &mut Vec<ConfigLoosening>,
    config_path: &str,
    kind: &'static str,
    detail: String,
) {
    found.push(ConfigLoosening {
        path: config_path.to_owned(),
        kind,
        detail,
    });
}

fn compare_budgets(
    config_path: &str,
    base: &Budgets,
    head: &Budgets,
    new_file: bool,
    found: &mut Vec<ConfigLoosening>,
) {
    let labels = if new_file {
        BudgetLabels {
            removed_kind: "new_file_budget_removed",
            raised_kind: "new_file_budget_raised",
            label: "New-file Budget",
        }
    } else {
        BudgetLabels {
            removed_kind: "budget_removed",
            raised_kind: "budget_raised",
            label: "Budget",
        }
    };
    for &(source_set, ref metric, base_budget) in base.source_set_entries() {
        let scope = format!("{}.{metric}", source_set.key());
        check_budget_change(
            config_path,
            &scope,
            base_budget,
            head.budget_for_key(source_set, metric),
            &labels,
            found,
        );
    }
    for &(ref metric, base_budget) in base.dependency_entries() {
        check_budget_change(
            config_path,
            metric,
            base_budget,
            head.dependency_budget(metric),
            &labels,
            found,
        );
    }
    compare_language_budgets(config_path, base, head, &labels, found);
}

struct BudgetCompareContext<'a> {
    config_path: &'a str,
    base: &'a Budgets,
    head: &'a Budgets,
    labels: &'a BudgetLabels,
}

fn compare_language_budgets(
    config_path: &str,
    base: &Budgets,
    head: &Budgets,
    labels: &BudgetLabels,
    found: &mut Vec<ConfigLoosening>,
) {
    let ctx = BudgetCompareContext {
        config_path,
        base,
        head,
        labels,
    };
    let languages: BTreeSet<&str> = base.language_names().chain(head.language_names()).collect();
    for language in languages {
        if let Some(base_entries) = base.language_budgets(language) {
            compare_existing_language_budgets(&ctx, language, base_entries, found);
        }
        if let Some(head_entries) = head.language_budgets(language) {
            compare_added_language_budgets(&ctx, language, head_entries, found);
        }
    }
}

fn compare_existing_language_budgets(
    ctx: &BudgetCompareContext<'_>,
    language: &str,
    base_entries: &LanguageBudgets,
    found: &mut Vec<ConfigLoosening>,
) {
    let head_lang = ctx.head.language_budgets(language);
    for &(source_set, ref metric, base_budget) in base_entries.source_set_entries() {
        let scope = format!("languages.{language}.{}.{metric}", source_set.key());
        let head_effective = head_lang
            .and_then(|lang| lang.budget_for_key(source_set, metric))
            .or_else(|| ctx.head.budget_for_key(source_set, metric));
        check_budget_change(
            ctx.config_path,
            &scope,
            base_budget,
            head_effective,
            ctx.labels,
            found,
        );
    }
    for &(ref metric, base_budget) in base_entries.dependency_entries() {
        let scope = format!("languages.{language}.{metric}");
        let head_effective = head_lang
            .and_then(|lang| lang.dependency_budget(metric))
            .or_else(|| ctx.head.dependency_budget(metric));
        check_budget_change(
            ctx.config_path,
            &scope,
            base_budget,
            head_effective,
            ctx.labels,
            found,
        );
    }
}

fn compare_added_language_budgets(
    ctx: &BudgetCompareContext<'_>,
    language: &str,
    head_entries: &LanguageBudgets,
    found: &mut Vec<ConfigLoosening>,
) {
    let base_lang = ctx.base.language_budgets(language);
    for &(source_set, ref metric, head_budget) in head_entries.source_set_entries() {
        if base_lang
            .and_then(|lang| lang.budget_for_key(source_set, metric))
            .is_some()
        {
            continue;
        }
        if let Some(base_unscoped) = ctx.base.budget_for_key(source_set, metric) {
            let scope = format!("languages.{language}.{}.{metric}", source_set.key());
            check_budget_change(
                ctx.config_path,
                &scope,
                base_unscoped,
                Some(head_budget),
                ctx.labels,
                found,
            );
        }
    }
    for &(ref metric, head_budget) in head_entries.dependency_entries() {
        if base_lang
            .and_then(|lang| lang.dependency_budget(metric))
            .is_some()
        {
            continue;
        }
        if let Some(base_unscoped) = ctx.base.dependency_budget(metric) {
            let scope = format!("languages.{language}.{metric}");
            check_budget_change(
                ctx.config_path,
                &scope,
                base_unscoped,
                Some(head_budget),
                ctx.labels,
                found,
            );
        }
    }
}

fn check_budget_change(
    config_path: &str,
    scope: &str,
    base_budget: Budget,
    head_budget: Option<Budget>,
    labels: &BudgetLabels,
    found: &mut Vec<ConfigLoosening>,
) {
    match head_budget {
        None => push_loosening(
            found,
            config_path,
            labels.removed_kind,
            format!(
                "{} for {scope} ({}) was removed",
                labels.label,
                base_budget.ratio()
            ),
        ),
        Some(head_budget) if head_budget.ratio() > base_budget.ratio() => push_loosening(
            found,
            config_path,
            labels.raised_kind,
            format!(
                "{} for {scope} was raised from {} to {}",
                labels.label,
                base_budget.ratio(),
                head_budget.ratio()
            ),
        ),
        Some(_) => {}
    }
}

fn compare_regression_limits(
    config_path: &str,
    base: &Configuration,
    head: &Configuration,
    found: &mut Vec<ConfigLoosening>,
) {
    if base.regression_limits.per_file() && !head.regression_limits.per_file() {
        push_loosening(
            found,
            config_path,
            "regression_limit_loosened",
            "Regression limit per_file was turned off".to_owned(),
        );
    }
    compare_source_set_regression_limits(config_path, base, head, found);
    compare_repository_wide_regression_limits(config_path, base, head, found);
    compare_diff_check_regression_limits(config_path, base, head, found);
    compare_language_regression_limits(config_path, base, head, found);
}

fn compare_language_regression_limits(
    config_path: &str,
    base: &Configuration,
    head: &Configuration,
    found: &mut Vec<ConfigLoosening>,
) {
    let languages: BTreeSet<&str> = base
        .regression_limits
        .language_names()
        .chain(head.regression_limits.language_names())
        .collect();
    for language in languages {
        compare_language_source_set_regression(config_path, language, base, head, found);
        compare_language_repo_regression(config_path, language, base, head, found);
        compare_language_diff_check_regression(config_path, language, base, head, found);
    }
}

fn compare_language_source_set_regression(
    config_path: &str,
    language: &str,
    base: &Configuration,
    head: &Configuration,
    found: &mut Vec<ConfigLoosening>,
) {
    let base_lang = base.regression_limits.language_limits(language);
    let head_lang = head.regression_limits.language_limits(language);
    for source_set in SourceSet::ALL {
        for metric in Metric::ALL {
            if !is_source_set_diff_metric(metric, source_set) {
                continue;
            }
            let base_scoped =
                base_lang.and_then(|lang| lang.limit_for_key(source_set, metric.key()));
            let head_scoped =
                head_lang.and_then(|lang| lang.limit_for_key(source_set, metric.key()));
            if base_scoped.is_none() && head_scoped.is_none() {
                continue;
            }
            let scope = format!("languages.{language}.{}.{}", source_set.key(), metric.key());
            compare_single_regression_limit(
                config_path,
                &scope,
                base_scoped.unwrap_or_else(|| base.regression_limits.limit(source_set, metric)),
                head_scoped.unwrap_or_else(|| head.regression_limits.limit(source_set, metric)),
                found,
            );
        }
    }
}

fn compare_language_repo_regression(
    config_path: &str,
    language: &str,
    base: &Configuration,
    head: &Configuration,
    found: &mut Vec<ConfigLoosening>,
) {
    let lang_limits = (
        base.regression_limits.language_limits(language),
        head.regression_limits.language_limits(language),
    );
    for metric in Metric::ALL {
        if metric.scope() != MetricScope::RepositoryWide || !metric.supports_diff_regression() {
            continue;
        }
        let key = metric.key();
        compare_language_dependency_regression(
            config_path,
            language,
            key,
            lang_limits,
            (
                base.regression_limits.limit_for_dependency(key),
                head.regression_limits.limit_for_dependency(key),
            ),
            found,
        );
    }
}

fn compare_language_diff_check_regression(
    config_path: &str,
    language: &str,
    base: &Configuration,
    head: &Configuration,
    found: &mut Vec<ConfigLoosening>,
) {
    let lang_limits = (
        base.regression_limits.language_limits(language),
        head.regression_limits.language_limits(language),
    );
    for rule in DiffCheckRule::ALL {
        compare_language_dependency_regression(
            config_path,
            language,
            rule.key(),
            lang_limits,
            (
                base.regression_limits.limit_for_diff_check(rule),
                head.regression_limits.limit_for_diff_check(rule),
            ),
            found,
        );
    }
}

fn compare_language_dependency_regression(
    config_path: &str,
    language: &str,
    key: &str,
    lang_limits: (
        Option<&LanguageRegressionLimits>,
        Option<&LanguageRegressionLimits>,
    ),
    fallbacks: (RegressionLimit, RegressionLimit),
    found: &mut Vec<ConfigLoosening>,
) {
    let base_scoped = lang_limits
        .0
        .and_then(|lang| lang.limit_for_dependency(key));
    let head_scoped = lang_limits
        .1
        .and_then(|lang| lang.limit_for_dependency(key));
    if base_scoped.is_none() && head_scoped.is_none() {
        return;
    }
    let scope = format!("languages.{language}.{key}");
    compare_single_regression_limit(
        config_path,
        &scope,
        base_scoped.unwrap_or(fallbacks.0),
        head_scoped.unwrap_or(fallbacks.1),
        found,
    );
}

fn compare_source_set_regression_limits(
    config_path: &str,
    base: &Configuration,
    head: &Configuration,
    found: &mut Vec<ConfigLoosening>,
) {
    for source_set in SourceSet::ALL {
        for metric in Metric::ALL {
            if !is_source_set_diff_metric(metric, source_set) {
                continue;
            }
            let scope = format!("{}.{}", source_set.key(), metric.key());
            compare_single_regression_limit(
                config_path,
                &scope,
                base.regression_limits.limit(source_set, metric),
                head.regression_limits.limit(source_set, metric),
                found,
            );
        }
    }
}

fn is_source_set_diff_metric(metric: Metric, source_set: SourceSet) -> bool {
    metric.supports_diff_regression()
        && metric.scope() != MetricScope::RepositoryWide
        && metric.scope().applies_to_source_set(source_set)
}

fn compare_repository_wide_regression_limits(
    config_path: &str,
    base: &Configuration,
    head: &Configuration,
    found: &mut Vec<ConfigLoosening>,
) {
    for metric in Metric::ALL {
        if metric.scope() == MetricScope::RepositoryWide && metric.supports_diff_regression() {
            let key = metric.key();
            compare_single_regression_limit(
                config_path,
                key,
                base.regression_limits.limit_for_dependency(key),
                head.regression_limits.limit_for_dependency(key),
                found,
            );
        }
    }
}

fn compare_diff_check_regression_limits(
    config_path: &str,
    base: &Configuration,
    head: &Configuration,
    found: &mut Vec<ConfigLoosening>,
) {
    for rule in DiffCheckRule::ALL {
        compare_single_regression_limit(
            config_path,
            rule.key(),
            base.regression_limits.limit_for_diff_check(rule),
            head.regression_limits.limit_for_diff_check(rule),
            found,
        );
    }
}

fn compare_single_regression_limit(
    config_path: &str,
    scope: &str,
    base: RegressionLimit,
    head: RegressionLimit,
    found: &mut Vec<ConfigLoosening>,
) {
    if head.ratio_rise.ratio() > base.ratio_rise.ratio() {
        push_loosening(
            found,
            config_path,
            "regression_limit_loosened",
            format!(
                "Regression limit ratio_rise for {scope} was raised from {} to {}",
                base.ratio_rise.ratio(),
                head.ratio_rise.ratio()
            ),
        );
    }
    if new_findings_strictness(head.new_findings) < new_findings_strictness(base.new_findings) {
        push_loosening(
            found,
            config_path,
            "regression_limit_loosened",
            format!(
                "Regression limit new_findings for {scope} was loosened from {} to {}",
                new_findings_name(base.new_findings),
                new_findings_name(head.new_findings)
            ),
        );
    }
}

fn new_findings_strictness(rule: NewFindingsRule) -> u8 {
    match rule {
        NewFindingsRule::AnyNewFinding => 2,
        NewFindingsRule::NumeratorRise => 1,
        NewFindingsRule::Never => 0,
    }
}

fn new_findings_name(rule: NewFindingsRule) -> &'static str {
    match rule {
        NewFindingsRule::AnyNewFinding => "any_new_finding",
        NewFindingsRule::NumeratorRise => "numerator_rise",
        NewFindingsRule::Never => "never",
    }
}

fn compare_ignore_lists(
    config_path: &str,
    base: &Configuration,
    head: &Configuration,
    found: &mut Vec<ConfigLoosening>,
) {
    compare_dependency_ignores(config_path, base, head, found);
    compare_hazard_ignores(config_path, base, head, found);
    compare_source_set_ignores(config_path, base, head, found);
    compare_language_excludes(config_path, base, head, found);
}

fn compare_dependency_ignores(
    config_path: &str,
    base: &Configuration,
    head: &Configuration,
    found: &mut Vec<ConfigLoosening>,
) {
    for package in head.dependencies.ignored() {
        if !base.dependencies.ignored().contains(package) {
            push_loosening(
                found,
                config_path,
                "ignore_list_broadened",
                format!("Dependency ignore list added {package:?}"),
            );
        }
    }
}

fn compare_hazard_ignores(
    config_path: &str,
    base: &Configuration,
    head: &Configuration,
    found: &mut Vec<ConfigLoosening>,
) {
    let base_hazards = base.hazards.disabled_rules_set();
    for rule in &head.hazards.disabled_rules {
        if !base_hazards.contains(rule) {
            push_loosening(
                found,
                config_path,
                "ignore_list_broadened",
                format!("Hazards disabled_rules added {rule:?}"),
            );
        }
    }
}

fn compare_source_set_ignores(
    config_path: &str,
    base: &Configuration,
    head: &Configuration,
    found: &mut Vec<ConfigLoosening>,
) {
    for (set_name, source_set) in [
        ("generated", SourceSet::Generated),
        ("vendored", SourceSet::Vendored),
    ] {
        let base_set: BTreeSet<&str> = base
            .source_set_globs_for(source_set)
            .iter()
            .map(String::as_str)
            .collect();
        for glob in head.source_set_globs_for(source_set) {
            if !base_set.contains(glob.as_str()) {
                push_loosening(
                    found,
                    config_path,
                    "ignore_list_broadened",
                    format!("source_sets.{set_name} added glob {glob:?}"),
                );
            }
        }
    }
}

fn compare_language_excludes(
    config_path: &str,
    base: &Configuration,
    head: &Configuration,
    found: &mut Vec<ConfigLoosening>,
) {
    let base_excludes = base.language_exclude_globs();
    for (plugin, globs) in head.language_exclude_globs() {
        let base_set = base_excludes.get(&plugin);
        for glob in globs {
            if !base_set.is_some_and(|set| set.contains(&glob)) {
                push_loosening(
                    found,
                    config_path,
                    "ignore_list_broadened",
                    format!("languages exclude for {plugin} added glob {glob:?}"),
                );
            }
        }
    }
}

fn compare_check_toggles(
    config_path: &str,
    base: &Configuration,
    head: &Configuration,
    found: &mut Vec<ConfigLoosening>,
) {
    if base.suppressions.require_reason && !head.suppressions.require_reason {
        push_loosening(
            found,
            config_path,
            "check_disabled",
            "suppressions.require_reason was turned off".to_owned(),
        );
    }
    for rule in DiffCheckRule::ALL {
        if base.diff_checks.is_enabled(rule) && !head.diff_checks.is_enabled(rule) {
            push_loosening(
                found,
                config_path,
                "check_disabled",
                format!("diff_checks.{} was turned off", rule.key()),
            );
        }
    }
}

fn compare_global_thresholds(
    config_path: &str,
    base: &Configuration,
    head: &Configuration,
    found: &mut Vec<ConfigLoosening>,
) {
    compare_optional_u32_limit(
        config_path,
        "function_size.max_source_lines",
        base.function_size.max_source_lines,
        head.function_size.max_source_lines,
        found,
    );
    compare_optional_u32_limit(
        config_path,
        "file_size.max_source_lines",
        base.file_size.max_source_lines,
        head.file_size.max_source_lines,
        found,
    );
    if head.crap.max_crap > base.crap.max_crap {
        push_loosening(
            found,
            config_path,
            "threshold_loosened",
            format!(
                "crap.max_crap was raised from {} to {}",
                base.crap.max_crap, head.crap.max_crap
            ),
        );
    }
}

fn compare_optional_u32_limit(
    config_path: &str,
    key: &str,
    base_limit: Option<NonZeroU32>,
    head_limit: Option<NonZeroU32>,
    found: &mut Vec<ConfigLoosening>,
) {
    let Some(base_value) = base_limit else {
        return;
    };
    match head_limit {
        None => push_loosening(
            found,
            config_path,
            "threshold_loosened",
            format!("{key} ({}) was removed", base_value.get()),
        ),
        Some(head_value) if head_value > base_value => push_loosening(
            found,
            config_path,
            "threshold_loosened",
            format!(
                "{key} was raised from {} to {}",
                base_value.get(),
                head_value.get()
            ),
        ),
        Some(_) => {}
    }
}

fn compare_duplication_loosening(
    config_path: &str,
    base: &Configuration,
    head: &Configuration,
    found: &mut Vec<ConfigLoosening>,
) {
    let thresholds = [
        (
            "duplication.min_tokens",
            base.duplication.min_tokens.get(),
            head.duplication.min_tokens.get(),
        ),
        (
            "duplication.min_lines",
            base.duplication.min_lines.get(),
            head.duplication.min_lines.get(),
        ),
        (
            "duplication.min_occurrences",
            base.duplication.min_occurrences,
            head.duplication.min_occurrences,
        ),
    ];
    for (key, base_value, head_value) in thresholds {
        if head_value > base_value {
            push_loosening(
                found,
                config_path,
                "threshold_loosened",
                format!("{key} was raised from {base_value} to {head_value}"),
            );
        }
    }
    compare_duplication_ignores(config_path, base, head, found);
    compare_accepted_clones(config_path, base, head, found);
}

fn compare_duplication_ignores(
    config_path: &str,
    base: &Configuration,
    head: &Configuration,
    found: &mut Vec<ConfigLoosening>,
) {
    let base_set: BTreeSet<&str> = base
        .duplication
        .ignore_globs()
        .iter()
        .map(String::as_str)
        .collect();
    for glob in head.duplication.ignore_globs() {
        if !base_set.contains(glob.as_str()) {
            push_loosening(
                found,
                config_path,
                "ignore_list_broadened",
                format!("duplication.ignore added glob {glob:?}"),
            );
        }
    }
}

fn compare_accepted_clones(
    config_path: &str,
    base: &Configuration,
    head: &Configuration,
    found: &mut Vec<ConfigLoosening>,
) {
    let base_map: BTreeMap<&str, u32> = base
        .duplication
        .accepted_clones()
        .iter()
        .map(|entry| (entry.id.as_str(), entry.instances))
        .collect();
    for entry in head.duplication.accepted_clones() {
        match base_map.get(entry.id.as_str()).copied() {
            None => push_loosening(
                found,
                config_path,
                "ignore_list_broadened",
                format!(
                    "duplication.accepted_clones added {} (instances: {})",
                    entry.id, entry.instances
                ),
            ),
            Some(base_instances) if entry.instances > base_instances => push_loosening(
                found,
                config_path,
                "threshold_loosened",
                format!(
                    "duplication.accepted_clones for {} raised instances from {base_instances} to {}",
                    entry.id, entry.instances
                ),
            ),
            Some(_) => {}
        }
    }
}

struct OverrideBaselineContext<'a> {
    base: &'a Configuration,
    previous: Option<&'a ThresholdOverride>,
    path_parent: Option<&'a ThresholdOverride>,
    literal_path: Option<RepoPath>,
}

impl OverrideBaselineContext<'_> {
    fn u32_limit(
        &self,
        entry: &ThresholdOverride,
        pick: fn(&ThresholdOverride) -> Option<NonZeroU32>,
        resolve_in_base: impl FnOnce(&RepoPath, Option<&str>) -> Option<NonZeroU32>,
        default_limit: u32,
    ) -> u32 {
        self.previous
            .and_then(pick)
            .or_else(|| self.path_parent.and_then(pick))
            .or_else(|| {
                self.literal_path
                    .as_ref()
                    .and_then(|path| resolve_in_base(path, entry.function()))
            })
            .map_or(default_limit, NonZeroU32::get)
    }

    fn crap_limit(&self, entry: &ThresholdOverride) -> f64 {
        self.previous
            .and_then(ThresholdOverride::max_crap)
            .or_else(|| self.path_parent.and_then(ThresholdOverride::max_crap))
            .or_else(|| {
                self.literal_path.as_ref().and_then(|path| {
                    self.base
                        .threshold_overrides
                        .max_crap(path, entry.function())
                })
            })
            .unwrap_or(self.base.crap.max_crap)
    }
}

fn compare_threshold_overrides(
    config_path: &str,
    base: &Configuration,
    head: &Configuration,
    found: &mut Vec<ConfigLoosening>,
) {
    let base_map: BTreeMap<(&str, Option<&str>), &ThresholdOverride> = base
        .threshold_overrides
        .entries()
        .iter()
        .map(|entry| ((entry.path(), entry.function()), entry))
        .collect();
    for entry in head.threshold_overrides.entries() {
        let key = (entry.path(), entry.function());
        let label = match entry.function() {
            Some(function) => format!("{} ({function})", entry.path()),
            None => entry.path().to_owned(),
        };
        let baseline = OverrideBaselineContext {
            base,
            previous: base_map.get(&key).copied(),
            path_parent: entry
                .function()
                .and_then(|_| base_map.get(&(entry.path(), None)).copied()),
            literal_path: RepoPath::new(entry.path()).ok(),
        };
        compare_override_limits(config_path, &label, &baseline, entry, found);
    }
}

fn compare_override_limits(
    config_path: &str,
    label: &str,
    baseline: &OverrideBaselineContext<'_>,
    entry: &ThresholdOverride,
    found: &mut Vec<ConfigLoosening>,
) {
    let default_source_lines = baseline
        .base
        .function_size
        .max_source_lines
        .map_or(DEFAULT_FUNCTION_SIZE_MAX_SOURCE_LINES, NonZeroU32::get);
    let checks = [
        (
            "max_source_lines",
            baseline.u32_limit(
                entry,
                ThresholdOverride::max_source_lines,
                |path, function| {
                    baseline
                        .base
                        .threshold_overrides
                        .max_source_lines(path, function)
                },
                default_source_lines,
            ),
            entry.max_source_lines().map(NonZeroU32::get),
        ),
        (
            "max_cyclomatic_complexity",
            baseline.u32_limit(
                entry,
                ThresholdOverride::max_cyclomatic_complexity,
                |path, function| {
                    baseline
                        .base
                        .threshold_overrides
                        .max_cyclomatic_complexity(path, function)
                },
                DEFAULT_MAX_CYCLOMATIC_COMPLEXITY,
            ),
            entry.max_cyclomatic_complexity().map(NonZeroU32::get),
        ),
        (
            "max_cognitive_complexity",
            baseline.u32_limit(
                entry,
                ThresholdOverride::max_cognitive_complexity,
                |path, function| {
                    baseline
                        .base
                        .threshold_overrides
                        .max_cognitive_complexity(path, function)
                },
                DEFAULT_MAX_COGNITIVE_COMPLEXITY,
            ),
            entry.max_cognitive_complexity().map(NonZeroU32::get),
        ),
    ];
    for (name, base_limit, new_val) in checks {
        if let Some(new_limit) = new_val
            && new_limit > base_limit
        {
            push_loosening(
                found,
                config_path,
                "threshold_override_loosened",
                format!(
                    "Threshold override {name} for {label} was raised from {base_limit} to {new_limit}"
                ),
            );
        }
    }
    if let Some(new_crap) = entry.max_crap() {
        let base_crap = baseline.crap_limit(entry);
        if new_crap > base_crap {
            push_loosening(
                found,
                config_path,
                "threshold_override_loosened",
                format!(
                    "Threshold override max_crap for {label} was raised from {base_crap} to {new_crap}"
                ),
            );
        }
    }
}
