use std::collections::{BTreeMap, BTreeSet};

use codeint_model::{Metric, MetricScope, SourceSet};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::config_file::{Budgets, Configuration};
use crate::regression_limits::{NewFindingsRule, RegressionLimit};
use crate::thresholds::ThresholdOverride;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffCheckRule {
    WeakenedTests,
    AddedSuppressions,
    LoosenedChecks,
    TestOnlyBranches,
}

impl DiffCheckRule {
    pub const ALL: [DiffCheckRule; 4] = [
        DiffCheckRule::WeakenedTests,
        DiffCheckRule::AddedSuppressions,
        DiffCheckRule::LoosenedChecks,
        DiffCheckRule::TestOnlyBranches,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            DiffCheckRule::WeakenedTests => "weakened_tests",
            DiffCheckRule::AddedSuppressions => "added_suppressions",
            DiffCheckRule::LoosenedChecks => "loosened_checks",
            DiffCheckRule::TestOnlyBranches => "test_only_branches",
        }
    }

    pub fn from_key(key: &str) -> Option<DiffCheckRule> {
        match key {
            "weakened_tests" => Some(DiffCheckRule::WeakenedTests),
            "added_suppressions" => Some(DiffCheckRule::AddedSuppressions),
            "loosened_checks" => Some(DiffCheckRule::LoosenedChecks),
            "test_only_branches" => Some(DiffCheckRule::TestOnlyBranches),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            DiffCheckRule::WeakenedTests => "Weakened tests",
            DiffCheckRule::AddedSuppressions => "Added suppressions",
            DiffCheckRule::LoosenedChecks => "Loosened checks",
            DiffCheckRule::TestOnlyBranches => "Test-only branches",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            DiffCheckRule::WeakenedTests => {
                "Added skip or focus markers, or removed test cases or assertions in Test files."
            }
            DiffCheckRule::AddedSuppressions => {
                "Added lint, type-check, compiler, or codeint inline suppression comments."
            }
            DiffCheckRule::LoosenedChecks => {
                "Loosened codeint Budgets, Regression limits, ignore lists, Ratchet ceilings, or Baseline entries."
            }
            DiffCheckRule::TestOnlyBranches => {
                "Added test-environment runtime branches in Production files."
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiffChecksConfig {
    pub weakened_tests: bool,
    pub added_suppressions: bool,
    pub loosened_checks: bool,
    pub test_only_branches: bool,
}

impl Default for DiffChecksConfig {
    fn default() -> DiffChecksConfig {
        DiffChecksConfig {
            weakened_tests: true,
            added_suppressions: true,
            loosened_checks: true,
            test_only_branches: true,
        }
    }
}

impl DiffChecksConfig {
    pub(crate) fn from_file(file: DiffChecksConfigFile) -> DiffChecksConfig {
        DiffChecksConfig {
            weakened_tests: file.weakened_tests.unwrap_or(true),
            added_suppressions: file.added_suppressions.unwrap_or(true),
            loosened_checks: file.loosened_checks.unwrap_or(true),
            test_only_branches: file.test_only_branches.unwrap_or(true),
        }
    }

    pub fn is_enabled(&self, rule: DiffCheckRule) -> bool {
        match rule {
            DiffCheckRule::WeakenedTests => self.weakened_tests,
            DiffCheckRule::AddedSuppressions => self.added_suppressions,
            DiffCheckRule::LoosenedChecks => self.loosened_checks,
            DiffCheckRule::TestOnlyBranches => self.test_only_branches,
        }
    }

    pub fn any_enabled(&self) -> bool {
        self.weakened_tests
            || self.added_suppressions
            || self.loosened_checks
            || self.test_only_branches
    }
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct DiffChecksConfigFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "bool",
        description = "When true, codeint diff reports added skip or focus markers and removed test cases or assertions in Test files. True by default."
    )]
    pub(crate) weakened_tests: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "bool",
        description = "When true, codeint diff reports newly added lint, type-check, compiler, and codeint inline suppression comments. True by default."
    )]
    pub(crate) added_suppressions: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "bool",
        description = "When true, codeint diff reports loosened Budgets, Regression limits, ignore lists, Ratchet ceilings, and Baseline growth. True by default."
    )]
    pub(crate) loosened_checks: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "bool",
        description = "When true, codeint diff reports added test-environment branches (such as NODE_ENV === 'test') in Production files. True by default."
    )]
    pub(crate) test_only_branches: Option<bool>,
}

impl DiffChecksConfigFile {
    pub(crate) fn normalized(self) -> DiffChecksConfigFile {
        DiffChecksConfigFile {
            weakened_tests: self.weakened_tests.filter(|&enabled| !enabled),
            added_suppressions: self.added_suppressions.filter(|&enabled| !enabled),
            loosened_checks: self.loosened_checks.filter(|&enabled| !enabled),
            test_only_branches: self.test_only_branches.filter(|&enabled| !enabled),
        }
    }
}

pub(crate) fn is_diff_checks_unset(file: &DiffChecksConfigFile) -> bool {
    file.weakened_tests.is_none()
        && file.added_suppressions.is_none()
        && file.loosened_checks.is_none()
        && file.test_only_branches.is_none()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigLoosening {
    pub path: String,
    pub kind: &'static str,
    pub detail: String,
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
    compare_threshold_overrides(config_path, base, head, &mut found);
    found
}

fn compare_budgets(
    config_path: &str,
    base: &Budgets,
    head: &Budgets,
    new_file: bool,
    found: &mut Vec<ConfigLoosening>,
) {
    let (removed_kind, raised_kind, label) = if new_file {
        (
            "new_file_budget_removed",
            "new_file_budget_raised",
            "New-file Budget",
        )
    } else {
        ("budget_removed", "budget_raised", "Budget")
    };
    for &(source_set, ref metric, base_budget) in base.source_set_entries() {
        let scope = format!("{}.{metric}", source_set.key());
        match head.budget_for_key(source_set, metric) {
            None => found.push(ConfigLoosening {
                path: config_path.to_owned(),
                kind: removed_kind,
                detail: format!("{label} for {scope} ({}) was removed", base_budget.ratio()),
            }),
            Some(head_budget) if head_budget.ratio() > base_budget.ratio() => {
                found.push(ConfigLoosening {
                    path: config_path.to_owned(),
                    kind: raised_kind,
                    detail: format!(
                        "{label} for {scope} was raised from {} to {}",
                        base_budget.ratio(),
                        head_budget.ratio()
                    ),
                });
            }
            Some(_) => {}
        }
    }
    for &(ref metric, base_budget) in base.dependency_entries() {
        match head.dependency_budget(metric) {
            None => found.push(ConfigLoosening {
                path: config_path.to_owned(),
                kind: removed_kind,
                detail: format!("{label} for {metric} ({}) was removed", base_budget.ratio()),
            }),
            Some(head_budget) if head_budget.ratio() > base_budget.ratio() => {
                found.push(ConfigLoosening {
                    path: config_path.to_owned(),
                    kind: raised_kind,
                    detail: format!(
                        "{label} for {metric} was raised from {} to {}",
                        base_budget.ratio(),
                        head_budget.ratio()
                    ),
                });
            }
            Some(_) => {}
        }
    }
}

fn compare_regression_limits(
    config_path: &str,
    base: &Configuration,
    head: &Configuration,
    found: &mut Vec<ConfigLoosening>,
) {
    if base.regression_limits.per_file() && !head.regression_limits.per_file() {
        found.push(ConfigLoosening {
            path: config_path.to_owned(),
            kind: "regression_limit_loosened",
            detail: "Regression limit per_file was turned off".to_owned(),
        });
    }
    for source_set in SourceSet::ALL {
        for metric in Metric::ALL {
            if !metric.supports_diff_regression()
                || metric.scope() == MetricScope::RepositoryWide
                || !metric.scope().applies_to_source_set(source_set)
            {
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
    for rule in DiffCheckRule::ALL {
        let key = rule.key();
        compare_single_regression_limit(
            config_path,
            key,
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
        found.push(ConfigLoosening {
            path: config_path.to_owned(),
            kind: "regression_limit_loosened",
            detail: format!(
                "Regression limit ratio_rise for {scope} was raised from {} to {}",
                base.ratio_rise.ratio(),
                head.ratio_rise.ratio()
            ),
        });
    }
    if new_findings_strictness(head.new_findings) < new_findings_strictness(base.new_findings) {
        found.push(ConfigLoosening {
            path: config_path.to_owned(),
            kind: "regression_limit_loosened",
            detail: format!(
                "Regression limit new_findings for {scope} was loosened from {} to {}",
                new_findings_name(base.new_findings),
                new_findings_name(head.new_findings)
            ),
        });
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
    for package in head.dependencies.ignored() {
        if !base.dependencies.ignored().contains(package) {
            found.push(ConfigLoosening {
                path: config_path.to_owned(),
                kind: "ignore_list_broadened",
                detail: format!("Dependency ignore list added {package:?}"),
            });
        }
    }
    let base_hazards = base.hazards.disabled_rules_set();
    for rule in &head.hazards.disabled_rules {
        if !base_hazards.contains(rule) {
            found.push(ConfigLoosening {
                path: config_path.to_owned(),
                kind: "ignore_list_broadened",
                detail: format!("Hazards disabled_rules added {rule:?}"),
            });
        }
    }
    for (set_name, base_globs, head_globs) in [
        (
            "generated",
            base.source_set_globs_for(SourceSet::Generated),
            head.source_set_globs_for(SourceSet::Generated),
        ),
        (
            "vendored",
            base.source_set_globs_for(SourceSet::Vendored),
            head.source_set_globs_for(SourceSet::Vendored),
        ),
    ] {
        let base_set: BTreeSet<&str> = base_globs.iter().map(String::as_str).collect();
        for glob in head_globs {
            if !base_set.contains(glob.as_str()) {
                found.push(ConfigLoosening {
                    path: config_path.to_owned(),
                    kind: "ignore_list_broadened",
                    detail: format!("source_sets.{set_name} added glob {glob:?}"),
                });
            }
        }
    }
    let base_excludes = base.language_exclude_globs();
    let head_excludes = head.language_exclude_globs();
    for (plugin, globs) in head_excludes {
        let base_set = base_excludes.get(&plugin);
        for glob in globs {
            if !base_set.is_some_and(|set| set.contains(&glob)) {
                found.push(ConfigLoosening {
                    path: config_path.to_owned(),
                    kind: "ignore_list_broadened",
                    detail: format!("languages exclude for {plugin} added glob {glob:?}"),
                });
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
        found.push(ConfigLoosening {
            path: config_path.to_owned(),
            kind: "check_disabled",
            detail: "suppressions.require_reason was turned off".to_owned(),
        });
    }
    for rule in DiffCheckRule::ALL {
        if base.diff_checks.is_enabled(rule) && !head.diff_checks.is_enabled(rule) {
            found.push(ConfigLoosening {
                path: config_path.to_owned(),
                kind: "check_disabled",
                detail: format!("diff_checks.{} was turned off", rule.key()),
            });
        }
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
        match base_map.get(&key) {
            None => found.push(ConfigLoosening {
                path: config_path.to_owned(),
                kind: "threshold_override_loosened",
                detail: format!("Added threshold_overrides entry for {label}"),
            }),
            Some(previous) => {
                for (name, old_val, new_val) in [
                    (
                        "max_source_lines",
                        previous.max_source_lines().map(|v| v.get()),
                        entry.max_source_lines().map(|v| v.get()),
                    ),
                    (
                        "max_cyclomatic_complexity",
                        previous.max_cyclomatic_complexity().map(|v| v.get()),
                        entry.max_cyclomatic_complexity().map(|v| v.get()),
                    ),
                    (
                        "max_cognitive_complexity",
                        previous.max_cognitive_complexity().map(|v| v.get()),
                        entry.max_cognitive_complexity().map(|v| v.get()),
                    ),
                ] {
                    if let Some(new_limit) = new_val
                        && old_val.is_none_or(|old_limit| new_limit > old_limit)
                    {
                        found.push(ConfigLoosening {
                            path: config_path.to_owned(),
                            kind: "threshold_override_loosened",
                            detail: format!(
                                "Threshold override {name} for {label} was raised to {new_limit}"
                            ),
                        });
                    }
                }
            }
        }
    }
}
