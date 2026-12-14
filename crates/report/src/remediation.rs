use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use codeint_config::{
    DEFAULT_FUNCTION_SIZE_MAX_SOURCE_LINES, ExplainFormat, NewFindingsRule, RegressionLimit,
};
use codeint_metrics::{BoundaryFindingKind, OrphanFileKind};
use codeint_model::Metric;
use serde::{Deserialize, Serialize};

use crate::diff::{NewFileBudgetFailure, Regression, SourceSetChangesSections};
use crate::schema::built_in_metric_descriptor;
use crate::{BudgetFailure, MeasuredSection, RatchetFailure, ReportError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FindingRemediation {
    pub(crate) actions: &'static [&'static str],
    pub(crate) auto_fixable: bool,
}

impl FindingRemediation {
    pub(crate) fn to_fields(self) -> (Vec<String>, bool) {
        (
            self.actions
                .iter()
                .map(|action| (*action).to_owned())
                .collect(),
            self.auto_fixable,
        )
    }
}

pub(crate) const fn metric_remediation(metric: Metric) -> FindingRemediation {
    match metric {
        Metric::Erosion => FindingRemediation {
            actions: &["extract-function", "simplify-branching"],
            auto_fixable: false,
        },
        Metric::CognitiveComplexity => FindingRemediation {
            actions: &["flatten-control-flow", "extract-function"],
            auto_fixable: false,
        },
        Metric::Duplication => FindingRemediation {
            actions: &["extract-shared-function", "deduplicate-code"],
            auto_fixable: false,
        },
        Metric::Verbosity => FindingRemediation {
            actions: &[
                "collapse-verbose-line",
                "delete-redundant-code",
                "suppress-line",
            ],
            auto_fixable: false,
        },
        Metric::ImportCycles => FindingRemediation {
            actions: &["break-import-cycle", "extract-shared-module"],
            auto_fixable: false,
        },
        Metric::Boundaries => FindingRemediation {
            actions: &[
                "remove-disallowed-import",
                "import-via-public-file",
                "assign-file-to-zone",
            ],
            auto_fixable: false,
        },
        Metric::OrphanFiles => FindingRemediation {
            actions: &[
                "delete-orphan-file",
                "wire-into-entry-point",
                "add-entry-point",
            ],
            auto_fixable: false,
        },
        Metric::TestGap => FindingRemediation {
            actions: &["add-unit-tests", "cover-untested-branches"],
            auto_fixable: false,
        },
        Metric::FileSize => FindingRemediation {
            actions: &["split-file", "extract-module"],
            auto_fixable: false,
        },
        Metric::FunctionSize => FindingRemediation {
            actions: &["extract-function", "split-function"],
            auto_fixable: false,
        },
        Metric::Hazards => FindingRemediation {
            actions: &[
                "rewrite-hazardous-statement",
                "disable-hazard-rule",
                "suppress-line",
            ],
            auto_fixable: false,
        },
        Metric::UnusedDependencies => FindingRemediation {
            actions: &["remove-dependency", "ignore-dependency"],
            auto_fixable: true,
        },
        Metric::UnlistedDependencies => FindingRemediation {
            actions: &["add-dependency", "remove-import"],
            auto_fixable: true,
        },
        Metric::DevInProductionDependencies => FindingRemediation {
            actions: &["move-to-dependencies", "remove-import"],
            auto_fixable: true,
        },
    }
}

pub(crate) const fn clone_family_remediation() -> FindingRemediation {
    FindingRemediation {
        actions: &["extract-shared-module", "deduplicate-code"],
        auto_fixable: false,
    }
}

pub(crate) const fn boundary_remediation(kind: BoundaryFindingKind) -> FindingRemediation {
    match kind {
        BoundaryFindingKind::ZoneRule => FindingRemediation {
            actions: &[
                "remove-disallowed-import",
                "move-file-to-allowed-zone",
                "update-boundary-rules",
            ],
            auto_fixable: false,
        },
        BoundaryFindingKind::ExternalPackage => FindingRemediation {
            actions: &["remove-disallowed-import", "update-boundary-rules"],
            auto_fixable: false,
        },
        BoundaryFindingKind::PublicFiles => FindingRemediation {
            actions: &["import-via-public-file", "remove-disallowed-import"],
            auto_fixable: false,
        },
        BoundaryFindingKind::UnzonedFile => FindingRemediation {
            actions: &["assign-file-to-zone", "update-boundary-zones"],
            auto_fixable: false,
        },
    }
}

pub(crate) const fn orphan_file_remediation(kind: OrphanFileKind) -> FindingRemediation {
    match kind {
        OrphanFileKind::Unreferenced => FindingRemediation {
            actions: &[
                "delete-orphan-file",
                "wire-into-entry-point",
                "add-entry-point",
            ],
            auto_fixable: false,
        },
        OrphanFileKind::TestOnly => FindingRemediation {
            actions: &[
                "delete-orphan-file",
                "move-to-test-source-set",
                "add-entry-point",
            ],
            auto_fixable: false,
        },
    }
}

pub(crate) const fn external_metric_remediation() -> FindingRemediation {
    FindingRemediation {
        actions: &["review-plugin-finding"],
        auto_fixable: false,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExplainReport {
    pub topic: String,
    pub kind: String,
    pub name: String,
    pub meaning: String,
    pub default_limit: String,
    pub actions: Vec<String>,
    pub auto_fixable: bool,
    pub fix_steps: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub languages: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub config_keys: Vec<String>,
}

impl ExplainReport {
    pub fn resolve(
        topic: &str,
        hazard_rules_by_language: &BTreeMap<String, Vec<String>>,
        flagged_line_rules_by_language: &BTreeMap<String, Vec<String>>,
    ) -> Option<ExplainReport> {
        let trimmed = topic.trim();
        if trimmed.is_empty() {
            return None;
        }
        let normalized_snake = trimmed.to_ascii_lowercase().replace('-', "_");
        if let Some(metric) = Metric::from_key(&normalized_snake) {
            return Some(explain_metric(metric));
        }
        if let Some(kind) = boundary_kind_from_key(&normalized_snake) {
            return Some(explain_boundary_rule(kind));
        }
        let normalized_kebab = trimmed.to_ascii_lowercase();
        let hazard_languages = languages_with_rule(hazard_rules_by_language, &normalized_kebab);
        if !hazard_languages.is_empty() {
            return Some(explain_hazard_rule(&normalized_kebab, hazard_languages));
        }
        let verbosity_languages =
            languages_with_rule(flagged_line_rules_by_language, &normalized_kebab);
        if !verbosity_languages.is_empty() {
            return Some(explain_verbosity_rule(
                &normalized_kebab,
                verbosity_languages,
            ));
        }
        None
    }

    pub fn render(&self, format: ExplainFormat) -> Result<String, ReportError> {
        match format {
            ExplainFormat::Text => Ok(render_explain_text(self)),
            ExplainFormat::Json => crate::render_json(self),
            ExplainFormat::Toon => crate::render_toon(self),
        }
    }
}

fn render_explain_text(report: &ExplainReport) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{} ({}) [{}]", report.name, report.topic, report.kind);
    let _ = writeln!(out);
    let _ = writeln!(out, "Meaning:");
    let _ = writeln!(out, "  {}", report.meaning);
    let _ = writeln!(out);
    let _ = writeln!(out, "Default limit:");
    let _ = writeln!(out, "  {}", report.default_limit);
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "Auto-fixable: {}",
        if report.auto_fixable { "yes" } else { "no" }
    );
    let _ = writeln!(out, "Actions: {}", report.actions.join(", "));
    if !report.languages.is_empty() {
        let _ = writeln!(out, "Languages: {}", report.languages.join(", "));
    }
    if !report.config_keys.is_empty() {
        let _ = writeln!(out, "Configuration: {}", report.config_keys.join(", "));
    }
    let _ = writeln!(out);
    let _ = writeln!(out, "Fix steps:");
    for (index, step) in report.fix_steps.iter().enumerate() {
        let _ = writeln!(out, "  {}. {}", index + 1, step);
    }
    out.trim_end().to_owned()
}

fn boundary_kind_from_key(key: &str) -> Option<BoundaryFindingKind> {
    match key {
        "zone_rule" => Some(BoundaryFindingKind::ZoneRule),
        "external_package" => Some(BoundaryFindingKind::ExternalPackage),
        "public_files" => Some(BoundaryFindingKind::PublicFiles),
        "unzoned_file" => Some(BoundaryFindingKind::UnzonedFile),
        _ => None,
    }
}

fn languages_with_rule(
    rules_by_language: &BTreeMap<String, Vec<String>>,
    rule: &str,
) -> Vec<String> {
    rules_by_language
        .iter()
        .filter(|(_, rules)| rules.iter().any(|candidate| candidate == rule))
        .map(|(language, _)| language.clone())
        .collect()
}

fn format_new_findings_rule(rule: NewFindingsRule) -> &'static str {
    match rule {
        NewFindingsRule::AnyNewFinding => "any_new_finding",
        NewFindingsRule::NumeratorRise => "numerator_rise",
        NewFindingsRule::Never => "never",
    }
}

fn format_diff_regression_clause(metric: Metric) -> String {
    if !metric.supports_diff_regression() {
        return "No default diff regression limit; enforce with a Budget in codeint configuration."
            .to_owned();
    }
    let limit = RegressionLimit::default_for(metric);
    format!(
        "Default diff regression limit: ratio rise <= {}, new_findings = {}; no default absolute Budget.",
        limit.ratio_rise.ratio(),
        format_new_findings_rule(limit.new_findings)
    )
}

fn metric_threshold_prefix(metric: Metric) -> Option<String> {
    match metric {
        Metric::Erosion => Some("Flags functions with cyclomatic complexity > 10.".to_owned()),
        Metric::CognitiveComplexity => {
            Some("Flags functions with cognitive complexity > 15.".to_owned())
        }
        Metric::Duplication => {
            Some("Flags token sequences of at least 50 tokens with at least 10 distinct tokens.".to_owned())
        }
        Metric::FileSize => {
            Some("Disabled by default until file_size.max_source_lines is configured.".to_owned())
        }
        Metric::FunctionSize => Some(format!(
            "Flags Production functions with more than {DEFAULT_FUNCTION_SIZE_MAX_SOURCE_LINES} source lines (overridable via function_size.max_source_lines or threshold_overrides)."
        )),
        Metric::Boundaries => {
            Some("Active when boundaries.zones and boundaries.rules are configured.".to_owned())
        }
        Metric::TestGap => {
            Some("Active when coverage_reports or --coverage-report supplies LCOV or Cobertura XML reports.".to_owned())
        }
        _ => None,
    }
}

fn metric_default_limit(metric: Metric) -> String {
    let diff_clause = format_diff_regression_clause(metric);
    match metric_threshold_prefix(metric) {
        Some(prefix) => format!("{prefix} {diff_clause}"),
        None => diff_clause,
    }
}

fn metric_config_keys(metric: Metric) -> Vec<String> {
    let key = metric.key();
    match metric {
        Metric::Erosion => vec![
            format!("budgets.production.{key}"),
            format!("regression_limits.production.{key}"),
            "threshold_overrides".to_owned(),
        ],
        Metric::CognitiveComplexity => vec![
            format!("budgets.production.{key}"),
            format!("regression_limits.production.{key}"),
            "threshold_overrides".to_owned(),
        ],
        Metric::Duplication => vec![
            format!("budgets.production.{key}"),
            format!("regression_limits.production.{key}"),
            "duplication".to_owned(),
        ],
        Metric::Verbosity | Metric::ImportCycles => vec![
            format!("budgets.production.{key}"),
            format!("regression_limits.production.{key}"),
        ],
        Metric::Boundaries => vec![
            "boundaries".to_owned(),
            format!("budgets.production.{key}"),
            format!("regression_limits.production.{key}"),
        ],
        Metric::OrphanFiles => vec![
            "entry_points".to_owned(),
            format!("budgets.production.{key}"),
            format!("regression_limits.production.{key}"),
        ],
        Metric::TestGap => vec![
            "coverage_reports".to_owned(),
            format!("budgets.production.{key}"),
        ],
        Metric::FileSize => vec![
            "file_size.max_source_lines".to_owned(),
            format!("budgets.production.{key}"),
            format!("regression_limits.production.{key}"),
        ],
        Metric::FunctionSize => vec![
            "function_size.max_source_lines".to_owned(),
            "threshold_overrides".to_owned(),
            format!("budgets.production.{key}"),
            format!("regression_limits.production.{key}"),
        ],
        Metric::Hazards => vec![
            "hazards.disabled_rules".to_owned(),
            format!("budgets.production.{key}"),
            format!("regression_limits.production.{key}"),
        ],
        Metric::UnusedDependencies
        | Metric::UnlistedDependencies
        | Metric::DevInProductionDependencies => vec![
            "dependencies.ignore".to_owned(),
            format!("budgets.{key}"),
            format!("regression_limits.{key}"),
        ],
    }
}

fn metric_fix_steps(metric: Metric) -> Vec<String> {
    let steps: &[&str] = match metric {
        Metric::Erosion => &[
            "Inspect the listed functions with cyclomatic complexity above 10.",
            "Extract cohesive helper functions or replace deep branch chains with lookup tables or guard clauses.",
            "Re-run codeint check to confirm each extracted function stays at or below 10.",
        ],
        Metric::CognitiveComplexity => &[
            "Inspect the listed functions with cognitive complexity above 15.",
            "Flatten nested conditionals with early returns and extract inner loops or branches into named helpers.",
            "Re-run codeint check to confirm cognitive complexity stays at or below 15.",
        ],
        Metric::Duplication => &[
            "Inspect the Clone group or Clone family locations listed in the report.",
            "Extract the shared logic into a single reusable function or module and parameterize the differences.",
            "Re-run codeint check to verify the duplicated lines are eliminated.",
        ],
        Metric::Verbosity => &[
            "Open each Flagged line and check its rule name (run codeint explain <rule> for rule details).",
            "Delete redundant code or collapse the verbose construct without changing behavior.",
            "Re-run codeint check to confirm the Flagged line is gone.",
        ],
        Metric::ImportCycles => &[
            "Run codeint trace <from> <to> on two modules in the cycle to inspect the shortest import path.",
            "Move shared types or helpers into a leaf module that imports none of the cycle members, or invert the dependency.",
            "Re-run codeint check to confirm the cycle is broken.",
        ],
        Metric::Boundaries => &[
            "Run codeint guard <importer> to see allowed and denied target zones for the file.",
            "Remove the disallowed import, route it through a target zone public_files entry point, or move the file to the right zone.",
            "Update boundaries.zones or boundaries.rules only when the architectural boundary itself changed.",
        ],
        Metric::OrphanFiles => &[
            "Confirm whether the Production file is genuinely unused or only imported by tests.",
            "Delete unused files (and stale tests), wire active files into an entry point, or add intentional entry-point globs to entry_points.",
            "Re-run codeint check to verify reachability.",
        ],
        Metric::TestGap => &[
            "Start with the highest function_mass untested Production functions in the report.",
            "Add unit or integration tests covering the unexecuted branches and regenerate the LCOV or Cobertura XML report.",
            "Re-run codeint check with the refreshed Coverage report.",
        ],
        Metric::FileSize => &[
            "Identify cohesive groups of types and functions inside the oversized Production file.",
            "Split the file into smaller modules so each file stays at or below file_size.max_source_lines.",
            "Re-run codeint check to verify the file size ratio.",
        ],
        Metric::FunctionSize => &[
            "Identify cohesive steps inside the oversized Production function.",
            "Extract helper functions so each function stays at or below function_size.max_source_lines.",
            "Use threshold_overrides only for documented exceptions that cannot be split cleanly.",
        ],
        Metric::Hazards => &[
            "Inspect the path, line, and rule name of each Hazard line (run codeint explain <rule> for rule details).",
            "Rewrite the statement to eliminate the hazard without altering intended behavior.",
            "Disable a rule under hazards.disabled_rules only when it does not apply to your project.",
        ],
        Metric::UnusedDependencies => &[
            "Verify the declared dependency is not used dynamically, via CLI scripts, or as a build plugin.",
            "Remove the unused dependency from the package manifest, or add it to dependencies.ignore if used outside source imports.",
            "Re-run codeint check to verify the manifest is clean.",
        ],
        Metric::UnlistedDependencies => &[
            "Confirm the imported external package is intended for this Workspace package.",
            "Declare the dependency in the owning package manifest, or remove the accidental import.",
            "Re-run codeint check to verify all external imports are declared.",
        ],
        Metric::DevInProductionDependencies => &[
            "Check whether Production files truly need the imported package at runtime.",
            "Move the package from dev dependencies to runtime dependencies in the manifest, or remove the import from Production files.",
            "Re-run codeint check to confirm no Production file imports dev-only packages.",
        ],
    };
    steps.iter().map(|step| (*step).to_owned()).collect()
}

fn explain_metric(metric: Metric) -> ExplainReport {
    let descriptor = built_in_metric_descriptor(metric);
    let (actions, auto_fixable) = metric_remediation(metric).to_fields();
    ExplainReport {
        topic: metric.key().to_owned(),
        kind: "metric".to_owned(),
        name: descriptor.name.to_owned(),
        meaning: descriptor.full_description.to_owned(),
        default_limit: metric_default_limit(metric),
        actions,
        auto_fixable,
        fix_steps: metric_fix_steps(metric),
        languages: Vec::new(),
        config_keys: metric_config_keys(metric),
    }
}

fn explain_boundary_rule(kind: BoundaryFindingKind) -> ExplainReport {
    let (actions, auto_fixable) = boundary_remediation(kind).to_fields();
    let (name, meaning, fix_steps): (&str, &str, &[&str]) = match kind {
        BoundaryFindingKind::ZoneRule => (
            "Zone rule",
            "An internal runtime import crosses from a source zone to a target zone disallowed by boundaries.rules.",
            &[
                "Run codeint guard <importer> to inspect allowed and denied target zones.",
                "Remove or invert the disallowed import, or move the file into an allowed zone.",
                "Update boundaries.rules only when the architectural dependency direction is intentional.",
            ],
        ),
        BoundaryFindingKind::ExternalPackage => (
            "External package boundary",
            "A file imports an external package disallowed for its zone by allow_external or deny_external in boundaries.rules.",
            &[
                "Run codeint guard <importer> to inspect the external package policy for the zone.",
                "Replace the disallowed external import with an allowed internal adapter or approved package.",
                "Update allow_external or deny_external in boundaries.rules only when the package is approved for that zone.",
            ],
        ),
        BoundaryFindingKind::PublicFiles => (
            "Public files encapsulation",
            "A file imports an internal module of another zone instead of one of that zone's configured public_files entry points.",
            &[
                "Export the needed symbol from one of the target zone's public_files entry points.",
                "Update the importer to import from the target zone's public entry point.",
            ],
        ),
        BoundaryFindingKind::UnzonedFile => (
            "Unzoned file",
            "A file does not match any pattern in boundaries.zones while boundaries.strict_zones is enabled.",
            &[
                "Move the file into a directory covered by an existing zone in boundaries.zones.",
                "Or add a glob pattern for the file under the appropriate zone in boundaries.zones.",
            ],
        ),
    };
    ExplainReport {
        topic: kind.key().to_owned(),
        kind: "boundary_rule".to_owned(),
        name: name.to_owned(),
        meaning: meaning.to_owned(),
        default_limit: "Active when boundaries.zones and boundaries.rules (or strict_zones) are configured; counts toward the boundaries Metric.".to_owned(),
        actions,
        auto_fixable,
        fix_steps: fix_steps.iter().map(|step| (*step).to_owned()).collect(),
        languages: Vec::new(),
        config_keys: vec![
            "boundaries.zones".to_owned(),
            "boundaries.rules".to_owned(),
            "boundaries.strict_zones".to_owned(),
            "budgets.production.boundaries".to_owned(),
        ],
    }
}

fn hazard_rule_details(rule: &str) -> (String, Vec<String>) {
    let pair: Option<(&str, &[&str])> = match rule {
        "select-star" => Some((
            "A SELECT * query reads every column, coupling callers to table layout changes and fetching unnecessary data.",
            &[
                "Replace * with the explicit list of columns the caller needs.",
                "Verify downstream callers only rely on the selected columns.",
            ],
        )),
        "leading-wildcard-like" => Some((
            "A LIKE pattern starting with a wildcard (% or _) prevents standard B-tree index usage and forces a full scan.",
            &[
                "Use a prefix pattern, a full-text search index, or a trigram index instead of a leading wildcard LIKE.",
            ],
        )),
        "large-offset" => Some((
            "A large OFFSET forces the database to scan and discard many rows before returning the requested page.",
            &[
                "Replace OFFSET pagination with keyset (cursor) pagination ordered by an indexed column.",
            ],
        )),
        "update-without-filter" => Some((
            "An UPDATE statement without a WHERE clause modifies every row in the target table.",
            &["Add a specific WHERE predicate to restrict which rows are updated."],
        )),
        "delete-without-filter" => Some((
            "A DELETE statement without a WHERE clause removes every row in the target table.",
            &["Add a specific WHERE predicate to restrict which rows are deleted."],
        )),
        "sql-built-at-run-time" => Some((
            "Dynamic SQL assembled at run time risks SQL injection and bypasses static plan analysis.",
            &[
                "Replace dynamically concatenated SQL with parameterized queries or static statements.",
            ],
        )),
        "plain-text-secret" => Some((
            "A SQL statement embeds a literal credential or secret value in source code.",
            &[
                "Remove the literal secret from SQL source and inject credentials through runtime configuration or a secret manager.",
            ],
        )),
        "unknown-column" => Some((
            "A query references a column that does not exist in the known table schema.",
            &[
                "Correct the column name or update the table schema definition so the query matches the schema.",
            ],
        )),
        "text-compared-to-number" => Some((
            "A predicate compares a text column to a numeric literal, causing implicit casts that can prevent index usage or fail at run time.",
            &[
                "Match the literal type to the column type instead of relying on implicit database coercion.",
            ],
        )),
        "filter-on-unindexed-column" | "order-by-unindexed-column" | "join-on-unindexed-column" => {
            Some((
                "A query filters, orders, or joins on a column with no supporting index in the known schema.",
                &[
                    "Add an index covering the referenced column, or rewrite the query to use an indexed key.",
                ],
            ))
        }
        _ => None,
    };
    match pair {
        Some((meaning, steps)) => (
            meaning.to_owned(),
            steps.iter().map(|step| (*step).to_owned()).collect(),
        ),
        None => (
            format!(
                "Built-in Hazard line rule '{rule}' flags a parsed pattern likely to cause wrong results, slow execution, or a security exposure."
            ),
            vec![
                format!(
                    "Inspect the flagged line and rewrite the statement to remove the '{rule}' hazard."
                ),
                format!(
                    "If '{rule}' does not apply to this project, add it to hazards.disabled_rules in codeint configuration."
                ),
            ],
        ),
    }
}

fn explain_hazard_rule(rule: &str, languages: Vec<String>) -> ExplainReport {
    let (actions, auto_fixable) = metric_remediation(Metric::Hazards).to_fields();
    let (meaning, fix_steps) = hazard_rule_details(rule);
    ExplainReport {
        topic: rule.to_owned(),
        kind: "hazard_rule".to_owned(),
        name: rule.to_owned(),
        meaning,
        default_limit: format!(
            "Enabled by default for languages that declare '{rule}'. {}",
            format_diff_regression_clause(Metric::Hazards)
        ),
        actions,
        auto_fixable,
        fix_steps,
        languages,
        config_keys: vec![
            "hazards.disabled_rules".to_owned(),
            "budgets.production.hazards".to_owned(),
            "regression_limits.production.hazards".to_owned(),
        ],
    }
}

fn explain_verbosity_rule(rule: &str, languages: Vec<String>) -> ExplainReport {
    let (actions, auto_fixable) = metric_remediation(Metric::Verbosity).to_fields();
    ExplainReport {
        topic: rule.to_owned(),
        kind: "verbosity_rule".to_owned(),
        name: rule.to_owned(),
        meaning: format!(
            "Built-in Flagged line rule '{rule}' identifies verbose or redundant code that can be deleted or collapsed without changing behavior."
        ),
        default_limit: format!(
            "Enabled by default for languages that declare '{rule}'. {}",
            format_diff_regression_clause(Metric::Verbosity)
        ),
        actions,
        auto_fixable,
        fix_steps: vec![
            format!(
                "Open the Flagged line reported under '{rule}' and delete or simplify the redundant construct."
            ),
            "Re-run codeint check to confirm the Flagged line is resolved.".to_owned(),
        ],
        languages,
        config_keys: vec![
            "budgets.production.verbosity".to_owned(),
            "regression_limits.production.verbosity".to_owned(),
        ],
    }
}

pub(crate) fn build_check_next_steps(
    measured: &MeasuredSection,
    over_budget: &[BudgetFailure],
    over_ratchet: &[RatchetFailure],
) -> Vec<String> {
    let failing_metrics = over_budget
        .iter()
        .map(|failure| failure.metric.as_str())
        .chain(over_ratchet.iter().map(|failure| failure.metric.as_str()));
    assemble_next_steps(
        failing_metrics,
        first_check_import_cycle_pair(measured),
        first_check_boundary_importer(measured),
        !over_budget.is_empty() || !over_ratchet.is_empty(),
        !over_ratchet.is_empty(),
    )
}

pub(crate) fn build_diff_next_steps(
    source_sets: &SourceSetChangesSections,
    over_budget: &[BudgetFailure],
    over_new_file_budget: &[NewFileBudgetFailure],
    over_ratchet: &[RatchetFailure],
    regressions: &[Regression],
) -> Vec<String> {
    let failing_metrics = regressions
        .iter()
        .map(|regression| regression.metric.as_str())
        .chain(over_budget.iter().map(|failure| failure.metric.as_str()))
        .chain(
            over_new_file_budget
                .iter()
                .map(|failure| failure.metric.as_str()),
        )
        .chain(over_ratchet.iter().map(|failure| failure.metric.as_str()));
    assemble_next_steps(
        failing_metrics,
        first_diff_import_cycle_pair(source_sets),
        first_diff_boundary_importer(source_sets),
        !over_budget.is_empty() || !over_ratchet.is_empty(),
        !over_ratchet.is_empty(),
    )
}

fn assemble_next_steps<'a>(
    failing_metrics: impl Iterator<Item = &'a str>,
    cycle_pair: Option<(&str, &str)>,
    boundary_importer: Option<&str>,
    suggest_baseline_update: bool,
    suggest_ratchet_update: bool,
) -> Vec<String> {
    let mut steps = Vec::new();
    let mut seen = BTreeSet::new();
    let mut push_step = |step: String| {
        if seen.insert(step.clone()) {
            steps.push(step);
        }
    };

    for metric in failing_metrics {
        if Metric::from_key(metric).is_some() {
            push_step(format!("codeint explain {metric}"));
        }
    }
    if let Some((from, to)) = cycle_pair {
        push_step(format!("codeint trace {from} {to}"));
    }
    if let Some(importer) = boundary_importer {
        push_step(format!("codeint guard {importer}"));
    }
    if suggest_baseline_update {
        push_step("codeint baseline update".to_owned());
    }
    if suggest_ratchet_update {
        push_step("codeint ratchet update".to_owned());
    }

    steps
}

fn first_check_import_cycle_pair(measured: &MeasuredSection) -> Option<(&str, &str)> {
    for (_, section) in measured.source_sets.iter() {
        if let Some(cycles) = &section.import_cycles {
            for cycle in &cycles.findings.listed {
                if cycle.modules.len() >= 2 {
                    return Some((cycle.modules[0].as_str(), cycle.modules[1].as_str()));
                }
            }
        }
    }
    None
}

fn first_check_boundary_importer(measured: &MeasuredSection) -> Option<&str> {
    for (_, section) in measured.source_sets.iter() {
        if let Some(boundaries) = &section.boundaries
            && let Some(first) = boundaries.findings.listed.first()
        {
            return Some(first.importer.as_str());
        }
    }
    None
}

fn first_diff_import_cycle_pair(source_sets: &SourceSetChangesSections) -> Option<(&str, &str)> {
    for (_, section) in source_sets.iter() {
        if let Some(cycles) = &section.import_cycles {
            for cycle in &cycles.new.listed {
                if cycle.modules.len() >= 2 {
                    return Some((cycle.modules[0].as_str(), cycle.modules[1].as_str()));
                }
            }
        }
    }
    None
}

fn first_diff_boundary_importer(source_sets: &SourceSetChangesSections) -> Option<&str> {
    for (_, section) in source_sets.iter() {
        if let Some(boundaries) = &section.boundaries
            && let Some(first) = boundaries.new.listed.first()
        {
            return Some(first.importer.as_str());
        }
    }
    None
}
