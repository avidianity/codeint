use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use codeint_config::{
    DEFAULT_FUNCTION_SIZE_MAX_SOURCE_LINES, ExplainFormat, NewFindingsRule, RegressionLimit,
};
use codeint_metrics::BoundaryFindingKind;
use codeint_model::Metric;
use serde::{Deserialize, Serialize};

use crate::ReportError;
use crate::finding_actions::{boundary_remediation, metric_remediation};
use crate::schema::built_in_metric_descriptor;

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

const METRIC_THRESHOLD_PREFIXES: &[(Metric, &str)] = &[
    (
        Metric::Erosion,
        "Flags functions with cyclomatic complexity > 10.",
    ),
    (
        Metric::CognitiveComplexity,
        "Flags functions with cognitive complexity > 15.",
    ),
    (
        Metric::Duplication,
        "Flags token sequences of at least 50 tokens with at least 10 distinct tokens.",
    ),
    (
        Metric::FileSize,
        "Disabled by default until file_size.max_source_lines is configured.",
    ),
    (
        Metric::Boundaries,
        "Active when boundaries.zones and boundaries.rules are configured.",
    ),
    (
        Metric::ClientServerBoundaries,
        "Active when client_server_boundaries is enabled or framework client/server signals are detected.",
    ),
    (
        Metric::TestGap,
        "Active when coverage_reports or --coverage-report supplies LCOV or Cobertura XML reports.",
    ),
    (
        Metric::MutationGap,
        "Active when mutation_reports or --mutation-report supplies mutation-testing-report-schema JSON reports.",
    ),
    (
        Metric::Crap,
        "Flags Production functions with CRAP score above 30.0 (overridable via crap.max_crap or threshold_overrides) when coverage_reports or --coverage-report supplies LCOV or Cobertura XML reports.",
    ),
    (
        Metric::Policies,
        "Active when policies.banned_calls, policies.banned_dependencies, or policies.banned_exports are configured.",
    ),
];

fn metric_threshold_prefix(metric: Metric) -> Option<String> {
    if metric == Metric::FunctionSize {
        return Some(format!(
            "Flags Production functions with more than {DEFAULT_FUNCTION_SIZE_MAX_SOURCE_LINES} source lines (overridable via function_size.max_source_lines or threshold_overrides)."
        ));
    }
    METRIC_THRESHOLD_PREFIXES
        .iter()
        .find_map(|(candidate, prefix)| (*candidate == metric).then(|| (*prefix).to_owned()))
}

fn metric_default_limit(metric: Metric) -> String {
    let diff_clause = format_diff_regression_clause(metric);
    match metric_threshold_prefix(metric) {
        Some(prefix) => format!("{prefix} {diff_clause}"),
        None => diff_clause,
    }
}

const METRIC_EXTRA_CONFIG_KEYS: &[(Metric, &[&str])] = &[
    (Metric::Erosion, &["threshold_overrides"]),
    (Metric::CognitiveComplexity, &["threshold_overrides"]),
    (Metric::Duplication, &["duplication"]),
    (Metric::Boundaries, &["boundaries"]),
    (Metric::OrphanFiles, &["entry_points"]),
    (Metric::UnusedExports, &["unused_exports", "entry_points"]),
    (Metric::UnusedMembers, &["unused_members", "entry_points"]),
    (
        Metric::ExportHygiene,
        &["export_hygiene", "unused_exports", "entry_points"],
    ),
    (Metric::FileSize, &["file_size.max_source_lines"]),
    (
        Metric::FunctionSize,
        &["function_size.max_source_lines", "threshold_overrides"],
    ),
    (Metric::Hazards, &["hazards.disabled_rules"]),
    (
        Metric::Policies,
        &[
            "policies.banned_calls",
            "policies.banned_dependencies",
            "policies.banned_exports",
        ],
    ),
    (Metric::UnresolvedImports, &["unresolved_imports.ignore"]),
    (
        Metric::ClientServerBoundaries,
        &["client_server_boundaries"],
    ),
];

fn metric_extra_config_keys(metric: Metric) -> &'static [&'static str] {
    METRIC_EXTRA_CONFIG_KEYS
        .iter()
        .find_map(|(candidate, keys)| (*candidate == metric).then_some(*keys))
        .unwrap_or(&[])
}

fn metric_config_keys(metric: Metric) -> Vec<String> {
    let key = metric.key();
    if matches!(
        metric,
        Metric::UnusedDependencies
            | Metric::UnlistedDependencies
            | Metric::DevInProductionDependencies
            | Metric::TypeOnlyDependencies
            | Metric::TestOnlyDependencies
            | Metric::UnusedOptionalDependencies
            | Metric::DependencyCatalogsAndOverrides
    ) {
        return vec![
            "dependencies.ignore".to_owned(),
            format!("budgets.{key}"),
            format!("regression_limits.{key}"),
        ];
    }
    if metric == Metric::UnlistedBinaries {
        return vec![
            "dependencies.ignore_binaries".to_owned(),
            format!("budgets.{key}"),
            format!("regression_limits.{key}"),
        ];
    }
    if metric == Metric::TestGap {
        return vec![
            "coverage_reports".to_owned(),
            format!("budgets.production.{key}"),
        ];
    }
    if metric == Metric::MutationGap {
        return vec![
            "mutation_reports".to_owned(),
            format!("budgets.production.{key}"),
        ];
    }
    if metric == Metric::Crap {
        return vec![
            "coverage_reports".to_owned(),
            "crap.max_crap".to_owned(),
            "threshold_overrides".to_owned(),
            format!("budgets.production.{key}"),
        ];
    }
    let mut keys: Vec<String> = metric_extra_config_keys(metric)
        .iter()
        .map(|entry| (*entry).to_owned())
        .collect();
    keys.push(format!("budgets.production.{key}"));
    keys.push(format!("regression_limits.production.{key}"));
    keys
}

const METRIC_FIX_STEPS: [(Metric, &[&str]); 28] = [
    (
        Metric::Erosion,
        &[
            "Inspect the listed functions with cyclomatic complexity above 10.",
            "Extract cohesive helper functions or replace deep branch chains with lookup tables or guard clauses.",
            "Re-run codeint check to confirm each extracted function stays at or below 10.",
        ],
    ),
    (
        Metric::CognitiveComplexity,
        &[
            "Inspect the listed functions with cognitive complexity above 15.",
            "Flatten nested conditionals with early returns and extract inner loops or branches into named helpers.",
            "Re-run codeint check to confirm cognitive complexity stays at or below 15.",
        ],
    ),
    (
        Metric::Duplication,
        &[
            "Inspect the Clone group or Clone family locations listed in the report.",
            "Extract the shared logic into a single reusable function or module and parameterize the differences.",
            "Re-run codeint check to verify the duplicated lines are eliminated.",
        ],
    ),
    (
        Metric::Verbosity,
        &[
            "Open each Flagged line and check its rule name (run codeint explain <rule> for rule details).",
            "Delete redundant code or collapse the verbose construct without changing behavior.",
            "Re-run codeint check to confirm the Flagged line is gone.",
        ],
    ),
    (
        Metric::ImportCycles,
        &[
            "Run codeint trace <from> <to> on two modules in the cycle to inspect the shortest import path.",
            "Move shared types or helpers into a leaf module that imports none of the cycle members, or invert the dependency.",
            "Re-run codeint check to confirm the cycle is broken.",
        ],
    ),
    (
        Metric::PackageCycles,
        &[
            "Inspect the cross-package edges listed in the Package cycle finding.",
            "Move shared types or utilities into a leaf package with no dependency on the cycle, or invert the cross-package import.",
            "Re-run codeint check to confirm the package cycle is broken.",
        ],
    ),
    (
        Metric::Boundaries,
        &[
            "Run codeint guard <importer> to see allowed and denied target zones for the file.",
            "Remove the disallowed import, route it through a target zone public_files entry point, or move the file to the right zone.",
            "Update boundaries.zones or boundaries.rules only when the architectural boundary itself changed.",
        ],
    ),
    (
        Metric::OrphanFiles,
        &[
            "Confirm whether the Production file is genuinely unused or only imported by tests.",
            "Delete unused files (and stale tests), wire active files into an entry point, or add intentional entry-point globs to entry_points.",
            "Re-run codeint check to verify reachability.",
        ],
    ),
    (
        Metric::UnresolvedImports,
        &[
            "Inspect the importer path, line, and unresolved import specifier in the report.",
            "Fix the typo or moved target path, remove the dead import, or configure path aliases.",
            "Add intentional virtual or ambient specifiers to unresolved_imports.ignore in codeint configuration.",
        ],
    ),
    (
        Metric::UnusedExports,
        &[
            "Run codeint trace --export <path>:<name> to confirm no internal module or entry point references the export.",
            "Remove the export keyword (or delete the symbol if unused inside the file), or keep intentional public APIs via entry_points, JSDoc keep_export_tags, or unused_exports.ignore.",
            "Re-run codeint check to confirm the unused export is resolved.",
        ],
    ),
    (
        Metric::UnusedMembers,
        &[
            "Confirm no reachable Production code reads the enum or class member.",
            "Delete the unused member, or keep intentional framework or public API members via JSDoc keep_tags, unused_members.ignore, or unused_members.used_class_members.",
            "Re-run codeint check to confirm the unused member is resolved.",
        ],
    ),
    (
        Metric::ExportHygiene,
        &[
            "Inspect the finding kind (duplicate_exports, duplicate_export_aliases, private_type_leaks, or test_only_exports) and related paths.",
            "Consolidate duplicate export names, remove redundant aliases, export referenced private types, or move test-only helpers into the Test Source set.",
            "Re-run codeint check to confirm export hygiene findings are resolved.",
        ],
    ),
    (
        Metric::TestGap,
        &[
            "Start with the highest function_mass untested Production functions in the report.",
            "Add unit or integration tests covering the unexecuted branches and regenerate the LCOV or Cobertura XML report.",
            "Re-run codeint check with the refreshed Coverage report.",
        ],
    ),
    (
        Metric::MutationGap,
        &[
            "Start with the Production functions that have the most surviving mutants in the report.",
            "Strengthen assertions in tests covering each function so every surviving mutant causes a test failure, then regenerate the mutation-testing-report-schema JSON report.",
            "Re-run codeint check with the refreshed mutation report.",
        ],
    ),
    (
        Metric::Crap,
        &[
            "Start with the highest-CRAP Production functions in the report.",
            "Add tests covering the unexecuted branches to raise coverage, or extract helper functions to lower cyclomatic complexity.",
            "Regenerate the LCOV or Cobertura XML report and re-run codeint check.",
        ],
    ),
    (
        Metric::FileSize,
        &[
            "Identify cohesive groups of types and functions inside the oversized Production file.",
            "Split the file into smaller modules so each file stays at or below file_size.max_source_lines.",
            "Re-run codeint check to verify the file size ratio.",
        ],
    ),
    (
        Metric::FunctionSize,
        &[
            "Identify cohesive steps inside the oversized Production function.",
            "Extract helper functions so each function stays at or below function_size.max_source_lines.",
            "Use threshold_overrides only for documented exceptions that cannot be split cleanly.",
        ],
    ),
    (
        Metric::Hazards,
        &[
            "Inspect the path, line, and rule name of each Hazard line (run codeint explain <rule> for rule details).",
            "Rewrite the statement to eliminate the hazard without altering intended behavior.",
            "Disable a rule under hazards.disabled_rules only when it does not apply to your project.",
        ],
    ),
    (
        Metric::UnusedDependencies,
        &[
            "Verify the declared dependency is not used dynamically, via CLI scripts, or as a build plugin.",
            "Remove the unused dependency from the package manifest, or add it to dependencies.ignore if used outside source imports.",
            "Re-run codeint check to verify the manifest is clean.",
        ],
    ),
    (
        Metric::UnlistedDependencies,
        &[
            "Confirm the imported external package is intended for this Workspace package.",
            "Declare the dependency in the owning package manifest, or remove the accidental import.",
            "Re-run codeint check to verify all external imports are declared.",
        ],
    ),
    (
        Metric::DevInProductionDependencies,
        &[
            "Check whether Production files truly need the imported package at runtime.",
            "Move the package from dev dependencies to runtime dependencies in the manifest, or remove the import from Production files.",
            "Re-run codeint check to confirm no Production file imports dev-only packages.",
        ],
    ),
    (
        Metric::TypeOnlyDependencies,
        &[
            "Confirm the package is only referenced via type-only imports and is not needed at runtime.",
            "Move the dependency from runtime dependencies to devDependencies, or add it to dependencies.ignore if loaded dynamically at runtime.",
            "Re-run codeint check to confirm no runtime dependency is type-only.",
        ],
    ),
    (
        Metric::TestOnlyDependencies,
        &[
            "Confirm the package is only imported from test files and is not required by Production code.",
            "Move the dependency from runtime dependencies to dev dependencies in the package manifest, or add it to dependencies.ignore if used at runtime outside source imports.",
            "Re-run codeint check to confirm runtime dependencies are used by Production code.",
        ],
    ),
    (
        Metric::UnusedOptionalDependencies,
        &[
            "Verify the declared optional dependency is not loaded dynamically or required by a platform-specific plugin.",
            "Remove the unused optional dependency from the package manifest, or add it to dependencies.ignore if used outside source imports.",
            "Re-run codeint check to verify optional dependencies are clean.",
        ],
    ),
    (
        Metric::DependencyCatalogsAndOverrides,
        &[
            "Inspect each catalog or override finding to see whether it is unused, missing, or misconfigured.",
            "Remove unused catalog entries and overrides, declare missing catalog entries in the workspace manifest, or fix misconfigured override keys.",
            "Re-run codeint check to confirm catalog and override definitions are clean.",
        ],
    ),
    (
        Metric::UnlistedBinaries,
        &[
            "Identify which package provides the invoked script binary.",
            "Declare that package in the owning package.json (or workspace root package.json), or add the binary to dependencies.ignore_binaries if it is an intentional system tool.",
            "Re-run codeint check to confirm all checked script binaries are backed by declared packages.",
        ],
    ),
    (
        Metric::Policies,
        &[
            "Inspect the policy finding target, reason, and suggested replacement.",
            "Replace or remove the banned call, dependency, or export in the flagged file.",
            "Re-run codeint check to confirm no policy violations remain.",
        ],
    ),
    (
        Metric::ClientServerBoundaries,
        &[
            "For server_env_leak findings, trace the import_path from the client module to the file reading server-only env_vars and move that read behind a server boundary or API.",
            "For mixed_client_server_barrel findings, split the barrel file into separate client and server entry points so client code does not pull in server modules.",
            "Re-run codeint check to confirm the client-server boundary violation is resolved.",
        ],
    ),
];

fn metric_fix_steps(metric: Metric) -> Vec<String> {
    let steps = METRIC_FIX_STEPS
        .iter()
        .find_map(|(candidate, steps)| (*candidate == metric).then_some(*steps))
        .expect("every Metric variant has fix steps");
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

const HAZARD_RULE_DETAILS: &[(&[&str], &str, &[&str])] = &[
    (
        &["select-star"],
        "A SELECT * query reads every column, coupling callers to table layout changes and fetching unnecessary data.",
        &[
            "Replace * with the explicit list of columns the caller needs.",
            "Verify downstream callers only rely on the selected columns.",
        ],
    ),
    (
        &["leading-wildcard-like"],
        "A LIKE pattern starting with a wildcard (% or _) prevents standard B-tree index usage and forces a full scan.",
        &[
            "Use a prefix pattern, a full-text search index, or a trigram index instead of a leading wildcard LIKE.",
        ],
    ),
    (
        &["large-offset"],
        "A large OFFSET forces the database to scan and discard many rows before returning the requested page.",
        &[
            "Replace OFFSET pagination with keyset (cursor) pagination ordered by an indexed column.",
        ],
    ),
    (
        &["update-without-filter"],
        "An UPDATE statement without a WHERE clause modifies every row in the target table.",
        &["Add a specific WHERE predicate to restrict which rows are updated."],
    ),
    (
        &["delete-without-filter"],
        "A DELETE statement without a WHERE clause removes every row in the target table.",
        &["Add a specific WHERE predicate to restrict which rows are deleted."],
    ),
    (
        &["sql-built-at-run-time"],
        "Dynamic SQL assembled at run time risks SQL injection and bypasses static plan analysis.",
        &["Replace dynamically concatenated SQL with parameterized queries or static statements."],
    ),
    (
        &["plain-text-secret"],
        "A SQL statement embeds a literal credential or secret value in source code.",
        &[
            "Remove the literal secret from SQL source and inject credentials through runtime configuration or a secret manager.",
        ],
    ),
    (
        &["unknown-column"],
        "A query references a column that does not exist in the known table schema.",
        &[
            "Correct the column name or update the table schema definition so the query matches the schema.",
        ],
    ),
    (
        &["text-compared-to-number"],
        "A predicate compares a text column to a numeric literal, causing implicit casts that can prevent index usage or fail at run time.",
        &[
            "Match the literal type to the column type instead of relying on implicit database coercion.",
        ],
    ),
    (
        &[
            "filter-on-unindexed-column",
            "order-by-unindexed-column",
            "join-on-unindexed-column",
        ],
        "A query filters, orders, or joins on a column with no supporting index in the known schema.",
        &[
            "Add an index covering the referenced column, or rewrite the query to use an indexed key.",
        ],
    ),
];

fn hazard_rule_details(rule: &str) -> (String, Vec<String>) {
    if let Some((_, meaning, steps)) = HAZARD_RULE_DETAILS
        .iter()
        .find(|(rules, _, _)| rules.contains(&rule))
    {
        return (
            (*meaning).to_owned(),
            steps.iter().map(|step| (*step).to_owned()).collect(),
        );
    }
    (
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
    )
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

pub(crate) fn first_import_cycle_pair<'a>(
    mut cycles: impl Iterator<Item = &'a [String]>,
) -> Option<(&'a str, &'a str)> {
    cycles
        .find(|modules| modules.len() >= 2)
        .map(|modules| (modules[0].as_str(), modules[1].as_str()))
}

pub(crate) fn assemble_next_steps<'a>(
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_metric_has_fix_steps_and_explain_report() {
        for metric in Metric::ALL {
            let report = explain_metric(metric);
            assert!(!report.fix_steps.is_empty());
            assert!(!report.actions.is_empty());
        }
    }
}
