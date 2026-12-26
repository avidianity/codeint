use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::path::PathBuf;

use codeint_model::{Metric, SourceSet};
use serde_json::{Value, json};

use super::schema::{
    Budget, ClientServerBoundariesConfigFile, ConfigurationFile, CrapConfigFile,
    FileSizeConfigFile, FunctionSizeConfigFile, LanguageGlobs, OutputFormat, PluginEntry,
    SourceSetBudgets, SourceSetGlobs,
};
use super::shape;
use super::types::{
    Budgets, ClientServerBoundariesConfig, Configuration, DEFAULT_PLUGIN_MEMORY_MB,
    DEFAULT_PLUGIN_TIMEOUT_MS, EntryPoints, FileSizeConfig, PluginLimits, SourceSetOverrides,
    budgets, entry_points, languages, new_file_budgets, source_set_overrides,
};
use super::validation::{
    allowed_regression_limit_metric_keys, coverage_reports, is_repository_wide_diff_metric,
    mutation_reports, plugins, reject_unsupported_metric_keys,
};
use crate::RegressionLimits;
use crate::boundaries::{Boundaries, BoundariesFile};
use crate::config_error::{
    ConfigFileKind, ConfigurationFileError, KeyPath, KeySegment, compile_glob,
};
use crate::dependencies::{DependenciesConfig, DependenciesFile};
use crate::dialects::{DialectEntryFile, DialectRules, parse_dialects_map};
use crate::diff_checks::{DiffCheckRule, DiffChecksConfig, DiffChecksConfigFile};
use crate::duplication::{DuplicationConfig, DuplicationConfigFile};
use crate::export_hygiene::{ExportHygieneConfig, ExportHygieneFile};
use crate::framework_profiles::{
    FrameworkProfileRuleFile, FrameworkProfilesConfig, PackageConfigFile,
};
use crate::hazards::{HazardsConfig, HazardsConfigFile};
use crate::policies::{PoliciesConfig, PoliciesConfigFile};
use crate::ratchet::{RatchetConfig, RatchetConfigFile};
use crate::regression_limits::ResolvedRegressionLimit;
use crate::resolved::{
    BudgetOverride, ConfigOverrides, ConfigProvenance, ResolvedConfiguration, ResolvedSetting,
    SourceSetOverride, resolve_with_provenance,
};
use crate::suppressions::{SuppressionsConfig, SuppressionsConfigFile};
use crate::thresholds::{
    CrapConfig, DEFAULT_FUNCTION_SIZE_MAX_SOURCE_LINES, DEFAULT_MAX_CRAP, FunctionSizeConfig,
    ThresholdOverrideFile, ThresholdOverrides, validate_crap_limit,
};
use crate::unresolved_imports::{UnresolvedImportsConfig, UnresolvedImportsFile};
use crate::unused_exports::{UnusedExportsConfig, UnusedExportsFile};
use crate::unused_members::{UnusedMembersConfig, UnusedMembersFile};

fn parse_configuration_file(
    config_file_kind: ConfigFileKind,
    raw: Option<&Value>,
) -> Result<ConfigurationFile, ConfigurationFileError> {
    let Some(value) = raw else {
        return Ok(ConfigurationFile::default());
    };
    reject_unsupported_metric_keys(value)?;
    let schema = schemars::schema_for!(ConfigurationFile);
    shape::check_shape(value, schema.as_value())?;
    serde_json::from_value(value.clone()).map_err(|source| ConfigurationFileError::NotJson {
        file: config_file_kind,
        source,
    })
}

struct ParsedFeatureSections {
    boundaries: Option<Boundaries>,
    dependencies: DependenciesConfig,
    unresolved_imports: UnresolvedImportsConfig,
    unused_exports: UnusedExportsConfig,
    unused_members: UnusedMembersConfig,
    export_hygiene: ExportHygieneConfig,
    duplication: DuplicationConfig,
    file_size: FileSizeConfig,
    function_size: FunctionSizeConfig,
    client_server_boundaries: ClientServerBoundariesConfig,
    crap: CrapConfig,
    threshold_overrides: ThresholdOverrides,
    entry_points: EntryPoints,
    coverage_reports: Vec<String>,
    mutation_reports: Vec<String>,
}

struct FeatureSectionFiles {
    boundaries: Option<BoundariesFile>,
    dependencies: DependenciesFile,
    unresolved_imports: Option<UnresolvedImportsFile>,
    unused_exports: UnusedExportsFile,
    unused_members: UnusedMembersFile,
    export_hygiene: ExportHygieneFile,
    duplication: DuplicationConfigFile,
    file_size: FileSizeConfigFile,
    function_size: Option<FunctionSizeConfigFile>,
    function_size_gated: bool,
    client_server_boundaries: Option<ClientServerBoundariesConfigFile>,
    client_server_boundaries_gated: bool,
    crap: CrapConfigFile,
    threshold_overrides: Vec<ThresholdOverrideFile>,
}

struct ParsedImportSections {
    boundaries: Option<Boundaries>,
    dependencies: DependenciesConfig,
    unresolved_imports: UnresolvedImportsConfig,
    unused_exports: UnusedExportsConfig,
    unused_members: UnusedMembersConfig,
    export_hygiene: ExportHygieneConfig,
}

fn parse_import_sections(
    raw: Option<&Value>,
    files: &mut FeatureSectionFiles,
    settings: &mut Vec<ResolvedSetting>,
) -> Result<ParsedImportSections, ConfigurationFileError> {
    let boundaries = files
        .boundaries
        .take()
        .map(Boundaries::from_file)
        .transpose()?;
    append_boundaries_settings(raw, boundaries.as_ref(), settings);
    let dependencies = DependenciesConfig::from_file(std::mem::take(&mut files.dependencies))?;
    append_dependencies_settings(raw, &dependencies, settings);
    let unresolved_imports =
        UnresolvedImportsConfig::from_file(files.unresolved_imports.take().unwrap_or_default())?;
    append_unresolved_imports_settings(raw, &unresolved_imports, settings);
    let unused_exports = UnusedExportsConfig::from_file(std::mem::take(&mut files.unused_exports))?;
    let unused_members = UnusedMembersConfig::from_file(std::mem::take(&mut files.unused_members))?;
    append_unused_analysis_settings(raw, &unused_exports, &unused_members, settings);
    let export_hygiene = std::mem::take(&mut files.export_hygiene).into_config();
    append_export_hygiene_settings(raw, export_hygiene, settings);
    Ok(ParsedImportSections {
        boundaries,
        dependencies,
        unresolved_imports,
        unused_exports,
        unused_members,
        export_hygiene,
    })
}

fn parse_feature_sections(
    config_file_kind: ConfigFileKind,
    raw: Option<&Value>,
    mut files: FeatureSectionFiles,
    entry_points_globs: &[String],
    coverage_report_paths: &[String],
    mutation_report_paths: &[String],
    settings: &mut Vec<ResolvedSetting>,
) -> Result<ParsedFeatureSections, ConfigurationFileError> {
    let imports = parse_import_sections(raw, &mut files, settings)?;
    let duplication = DuplicationConfig::from_file(files.duplication)?;
    append_duplication_settings(raw, &duplication, settings);
    let file_size = file_size_config(files.file_size);
    append_file_size_settings(file_size, settings);
    let function_size = function_size_config(files.function_size, files.function_size_gated);
    append_function_size_settings(raw, function_size, settings);
    let client_server_boundaries = client_server_boundaries_config(
        config_file_kind,
        files.client_server_boundaries,
        files.client_server_boundaries_gated,
    )?;
    append_client_server_boundaries_settings(raw, &client_server_boundaries, settings);
    let crap = crap_config(files.crap)?;
    append_crap_settings(raw, crap, settings);
    let threshold_overrides = ThresholdOverrides::from_files(files.threshold_overrides)?;
    append_threshold_overrides_settings(raw, &threshold_overrides, settings);
    let entry_points = entry_points(entry_points_globs)?;
    append_string_list_setting(raw, "entry_points", entry_points_globs, settings);
    let coverage_reports = coverage_reports(coverage_report_paths)?;
    append_string_list_setting(raw, "coverage_reports", &coverage_reports, settings);
    let mutation_reports = mutation_reports(mutation_report_paths)?;
    append_string_list_setting(raw, "mutation_reports", &mutation_reports, settings);
    Ok(ParsedFeatureSections {
        boundaries: imports.boundaries,
        dependencies: imports.dependencies,
        unresolved_imports: imports.unresolved_imports,
        unused_exports: imports.unused_exports,
        unused_members: imports.unused_members,
        export_hygiene: imports.export_hygiene,
        duplication,
        file_size,
        function_size,
        client_server_boundaries,
        crap,
        threshold_overrides,
        entry_points,
        coverage_reports,
        mutation_reports,
    })
}

pub(super) fn parse_value_with_overrides(
    config_file_kind: ConfigFileKind,
    config_file: PathBuf,
    config_file_present: bool,
    raw: Option<Value>,
    overrides: &ConfigOverrides,
) -> Result<ResolvedConfiguration, ConfigurationFileError> {
    let file = parse_configuration_file(config_file_kind, raw.as_ref())?;
    let mut effective = file.normalized_for_cache();
    let configured_format = file.format();
    let sections = file.into_sections();
    let mut settings = Vec::new();
    let (format, format_source) =
        resolve_with_provenance(OutputFormat::Toon, configured_format, None);
    push_setting(&mut settings, "format", json!(format), format_source);
    let source_set_overrides = merge_source_sets(
        raw.as_ref(),
        effective.source_sets_mut(),
        &overrides.source_sets,
        &mut settings,
    )?;
    let budgets = merge_budgets(effective.budgets_mut(), &overrides.budgets, &mut settings);
    let new_file_budgets = new_file_budgets(sections.new_file_budgets);
    append_new_file_budget_settings(&new_file_budgets, &mut settings);
    let regression_limits = sections.regression_limits.into_regression_limits();
    append_regression_limit_settings(raw.as_ref(), &regression_limits, &mut settings);
    append_languages_setting(effective.languages(), &mut settings);
    let languages = languages(config_file_kind, sections.languages)?;
    append_plugins_setting(raw.as_ref(), effective.plugins(), &mut settings);
    let plugins = plugins(sections.plugins)?;
    let plugin_limits = merge_plugin_limits(&mut effective, overrides, &mut settings);
    let function_size_gated = is_production_metric_gated(
        &budgets,
        &new_file_budgets,
        &regression_limits,
        Metric::FunctionSize,
    );
    let client_server_boundaries_gated = is_production_metric_gated(
        &budgets,
        &new_file_budgets,
        &regression_limits,
        Metric::ClientServerBoundaries,
    );
    let features = parse_feature_sections(
        config_file_kind,
        raw.as_ref(),
        FeatureSectionFiles {
            boundaries: sections.boundaries,
            dependencies: sections.dependencies,
            unresolved_imports: sections.unresolved_imports,
            unused_exports: sections.unused_exports,
            unused_members: sections.unused_members,
            export_hygiene: sections.export_hygiene,
            duplication: sections.duplication,
            file_size: sections.file_size,
            function_size: sections.function_size,
            function_size_gated,
            client_server_boundaries: sections.client_server_boundaries,
            client_server_boundaries_gated,
            crap: sections.crap,
            threshold_overrides: sections.threshold_overrides,
        },
        effective.entry_points(),
        effective.coverage_reports(),
        effective.mutation_reports(),
        &mut settings,
    )?;
    let (dialects, hazards, ratchet) = parse_dialects_hazards_and_ratchet(
        raw.as_ref(),
        sections.dialects,
        sections.hazards,
        sections.ratchet,
        &mut settings,
    )?;
    let policies = parse_policies_section(raw.as_ref(), sections.policies, &mut settings)?;
    let framework_profiles = parse_framework_profiles(
        raw.as_ref(),
        sections.framework_profiles,
        sections.packages,
        &mut settings,
    )?;
    let suppressions = parse_suppressions(raw.as_ref(), sections.suppressions, &mut settings);
    let diff_checks = parse_diff_checks(raw.as_ref(), sections.diff_checks, &mut settings)?;
    let configuration = Configuration {
        format,
        config_file: config_file_kind,
        effective,
        source_set_overrides,
        budgets,
        new_file_budgets,
        languages,
        regression_limits,
        plugins,
        plugin_limits,
        boundaries: features.boundaries,
        dependencies: features.dependencies,
        unresolved_imports: features.unresolved_imports,
        unused_exports: features.unused_exports,
        unused_members: features.unused_members,
        export_hygiene: features.export_hygiene,
        duplication: features.duplication,
        file_size: features.file_size,
        function_size: features.function_size,
        client_server_boundaries: features.client_server_boundaries,
        crap: features.crap,
        threshold_overrides: features.threshold_overrides,
        entry_points: features.entry_points,
        coverage_reports: features.coverage_reports,
        mutation_reports: features.mutation_reports,
        dialects,
        hazards,
        policies,
        framework_profiles,
        ratchet,
        suppressions,
        diff_checks,
    };
    Ok(ResolvedConfiguration {
        config_file,
        config_file_present,
        configuration,
        settings,
    })
}

fn parse_dialects_hazards_and_ratchet(
    raw: Option<&Value>,
    dialects_file: BTreeMap<String, Vec<DialectEntryFile>>,
    hazards_file: HazardsConfigFile,
    ratchet_file: RatchetConfigFile,
    settings: &mut Vec<ResolvedSetting>,
) -> Result<(BTreeMap<String, DialectRules>, HazardsConfig, RatchetConfig), ConfigurationFileError>
{
    let dialects_snapshot = dialects_file.clone();
    let dialects = parse_dialects_map(dialects_file)?;
    if dialects_snapshot.is_empty() {
        push_setting(settings, "dialects", json!({}), ConfigProvenance::Default);
    } else {
        for (language, entries) in dialects_snapshot {
            let source = if has_json_path(raw, &["dialects", language.as_str()]) {
                ConfigProvenance::File
            } else {
                ConfigProvenance::Default
            };
            push_setting(
                settings,
                format!("dialects.{language}"),
                serde_json::to_value(&entries).unwrap_or_else(|_| json!([])),
                source,
            );
        }
    }

    let hazards = HazardsConfig::from_file(hazards_file)?;
    let hazards_source = if has_json_path(raw, &["hazards", "disabled_rules"]) {
        ConfigProvenance::File
    } else {
        ConfigProvenance::Default
    };
    push_setting(
        settings,
        "hazards.disabled_rules",
        json!(hazards.disabled_rules),
        hazards_source,
    );

    let ratchet = RatchetConfig::from_file(ratchet_file)?;
    let ratchet_source = if has_json_path(raw, &["ratchet", "path"]) {
        ConfigProvenance::File
    } else {
        ConfigProvenance::Default
    };
    push_setting(
        settings,
        "ratchet.path",
        json!(ratchet.path),
        ratchet_source,
    );
    Ok((dialects, hazards, ratchet))
}

fn parse_policies_section(
    raw: Option<&Value>,
    policies_file: PoliciesConfigFile,
    settings: &mut Vec<ResolvedSetting>,
) -> Result<PoliciesConfig, ConfigurationFileError> {
    let snapshot = serde_json::to_value(&policies_file).unwrap_or_else(|_| json!({}));
    let policies = PoliciesConfig::from_file(policies_file)?;
    let source = if has_json_path(raw, &["policies"]) {
        ConfigProvenance::File
    } else {
        ConfigProvenance::Default
    };
    push_setting(settings, "policies", snapshot, source);
    Ok(policies)
}

fn parse_suppressions(
    raw: Option<&Value>,
    suppressions_file: SuppressionsConfigFile,
    settings: &mut Vec<ResolvedSetting>,
) -> SuppressionsConfig {
    let suppressions = SuppressionsConfig::from_file(suppressions_file);
    let source = if has_json_path(raw, &["suppressions", "require_reason"]) {
        ConfigProvenance::File
    } else {
        ConfigProvenance::Default
    };
    push_setting(
        settings,
        "suppressions.require_reason",
        json!(suppressions.require_reason),
        source,
    );
    suppressions
}

fn parse_diff_checks(
    raw: Option<&Value>,
    diff_checks_file: DiffChecksConfigFile,
    settings: &mut Vec<ResolvedSetting>,
) -> Result<DiffChecksConfig, ConfigurationFileError> {
    let diff_checks = DiffChecksConfig::from_file(diff_checks_file)?;
    for rule in DiffCheckRule::ALL {
        let key = rule.key();
        let source = if has_json_path(raw, &["diff_checks", key]) {
            ConfigProvenance::File
        } else {
            ConfigProvenance::Default
        };
        push_setting(
            settings,
            format!("diff_checks.{key}"),
            json!(diff_checks.is_enabled(rule)),
            source,
        );
    }
    let key = "accepted_test_removals";
    let source = if has_json_path(raw, &["diff_checks", key]) {
        ConfigProvenance::File
    } else {
        ConfigProvenance::Default
    };
    push_setting(
        settings,
        format!("diff_checks.{key}"),
        json!(diff_checks.accepted_test_removals),
        source,
    );
    Ok(diff_checks)
}

fn parse_framework_profiles(
    raw: Option<&Value>,
    global: Option<FrameworkProfileRuleFile>,
    packages: BTreeMap<String, PackageConfigFile>,
    settings: &mut Vec<ResolvedSetting>,
) -> Result<FrameworkProfilesConfig, ConfigurationFileError> {
    let config = FrameworkProfilesConfig::from_files(global, packages)?;
    let global_source = if has_json_path(raw, &["framework_profiles"]) {
        ConfigProvenance::File
    } else {
        ConfigProvenance::Default
    };
    push_setting(
        settings,
        "framework_profiles",
        config.resolved_global_value(),
        global_source,
    );
    let package_settings = config.resolved_package_settings();
    if package_settings.is_empty() {
        push_setting(settings, "packages", json!({}), ConfigProvenance::Default);
    } else {
        for (key, value) in package_settings {
            push_setting(settings, key, value, ConfigProvenance::File);
        }
    }
    Ok(config)
}

fn append_dependencies_settings(
    raw: Option<&Value>,
    dependencies: &DependenciesConfig,
    settings: &mut Vec<ResolvedSetting>,
) {
    let ignored: Vec<&str> = dependencies.ignored().iter().map(String::as_str).collect();
    append_nested_setting(raw, &["dependencies", "ignore"], json!(ignored), settings);
    for (language, lang_cfg) in dependencies.languages() {
        append_nested_setting(
            raw,
            &["dependencies", "languages", language, "enabled"],
            json!(lang_cfg.enabled()),
            settings,
        );
        let lang_ignored: Vec<&str> = lang_cfg.ignored().iter().map(String::as_str).collect();
        append_nested_setting(
            raw,
            &["dependencies", "languages", language, "ignore"],
            json!(lang_ignored),
            settings,
        );
    }
}

fn append_unresolved_imports_settings(
    raw: Option<&Value>,
    unresolved_imports: &UnresolvedImportsConfig,
    settings: &mut Vec<ResolvedSetting>,
) {
    append_nested_setting(
        raw,
        &["unresolved_imports", "ignore"],
        json!(unresolved_imports.ignored()),
        settings,
    );
}

fn append_nested_setting(
    raw: Option<&Value>,
    path: &[&str],
    value: Value,
    settings: &mut Vec<ResolvedSetting>,
) {
    let source = if has_json_path(raw, path) {
        ConfigProvenance::File
    } else {
        ConfigProvenance::Default
    };
    push_setting(settings, path.join("."), value, source);
}

fn format_jsdoc_tags(tags: &std::collections::BTreeSet<String>) -> Vec<String> {
    tags.iter().map(|tag| format!("@{tag}")).collect()
}

fn append_unused_analysis_settings(
    raw: Option<&Value>,
    unused_exports: &UnusedExportsConfig,
    unused_members: &UnusedMembersConfig,
    settings: &mut Vec<ResolvedSetting>,
) {
    let entries = [
        (
            "unused_exports",
            "keep_export_tags",
            json!(format_jsdoc_tags(unused_exports.keep_export_tags())),
        ),
        (
            "unused_exports",
            "ignore",
            json!(unused_exports.ignore_patterns()),
        ),
        (
            "unused_exports",
            "ignore_exports_used_in_file",
            json!(unused_exports.ignore_exports_used_in_file()),
        ),
        (
            "unused_exports",
            "public_packages",
            json!(unused_exports.public_packages()),
        ),
        (
            "unused_members",
            "ignore_decorators",
            json!(unused_members.ignore_decorators()),
        ),
        (
            "unused_members",
            "keep_tags",
            json!(format_jsdoc_tags(unused_members.keep_tags())),
        ),
        (
            "unused_members",
            "ignore",
            json!(unused_members.ignore_patterns()),
        ),
        (
            "unused_members",
            "used_class_members",
            json!(unused_members.used_class_members()),
        ),
    ];
    for (section, field, value) in entries {
        let source = if has_json_path(raw, &[section, field]) {
            ConfigProvenance::File
        } else {
            ConfigProvenance::Default
        };
        push_setting(settings, format!("{section}.{field}"), value, source);
    }
}

fn append_export_hygiene_settings(
    raw: Option<&Value>,
    export_hygiene: ExportHygieneConfig,
    settings: &mut Vec<ResolvedSetting>,
) {
    let entries = [
        ("duplicate_exports", export_hygiene.duplicate_exports),
        (
            "duplicate_export_aliases",
            export_hygiene.duplicate_export_aliases,
        ),
        ("private_type_leaks", export_hygiene.private_type_leaks),
        ("test_only_exports", export_hygiene.test_only_exports),
    ];
    for (field, value) in entries {
        let source = if has_json_path(raw, &["export_hygiene", field]) {
            ConfigProvenance::File
        } else {
            ConfigProvenance::Default
        };
        push_setting(
            settings,
            format!("export_hygiene.{field}"),
            json!(value),
            source,
        );
    }
}

fn append_string_list_setting(
    raw: Option<&Value>,
    key: &str,
    entries: &[String],
    settings: &mut Vec<ResolvedSetting>,
) {
    let source = if has_json_path(raw, &[key]) {
        ConfigProvenance::File
    } else {
        ConfigProvenance::Default
    };
    push_setting(settings, key, json!(entries), source);
}

fn append_duplication_settings(
    raw: Option<&Value>,
    duplication: &DuplicationConfig,
    settings: &mut Vec<ResolvedSetting>,
) {
    let source = |key: &str| {
        if has_json_path(raw, &["duplication", key]) {
            ConfigProvenance::File
        } else {
            ConfigProvenance::Default
        }
    };
    push_setting(
        settings,
        "duplication.near_clones",
        json!(duplication.near_clones),
        source("near_clones"),
    );
    push_setting(
        settings,
        "duplication.min_similarity",
        json!(duplication.min_similarity.ratio()),
        source("min_similarity"),
    );
    push_setting(
        settings,
        "duplication.min_tokens",
        json!(duplication.min_tokens.get()),
        source("min_tokens"),
    );
    push_setting(
        settings,
        "duplication.min_lines",
        json!(duplication.min_lines.get()),
        source("min_lines"),
    );
    push_setting(
        settings,
        "duplication.min_occurrences",
        json!(duplication.min_occurrences),
        source("min_occurrences"),
    );
    push_setting(
        settings,
        "duplication.normalization",
        json!(duplication.normalization),
        source("normalization"),
    );
    push_setting(
        settings,
        "duplication.ignore",
        json!(duplication.ignore_globs()),
        source("ignore"),
    );
    push_setting(
        settings,
        "duplication.accepted_clones",
        json!(duplication.accepted_clones()),
        source("accepted_clones"),
    );
    let diverged_source = if has_json_path(raw, &["duplication", "diverged_clone_siblings"]) {
        ConfigProvenance::File
    } else {
        ConfigProvenance::Default
    };
    push_setting(
        settings,
        "duplication.diverged_clone_siblings",
        json!(duplication.diverged_clone_siblings),
        diverged_source,
    );
}

fn file_size_config(file: FileSizeConfigFile) -> FileSizeConfig {
    FileSizeConfig {
        max_source_lines: file.max_source_lines(),
    }
}

fn append_file_size_settings(file_size: FileSizeConfig, settings: &mut Vec<ResolvedSetting>) {
    if let Some(limit) = file_size.max_source_lines {
        push_setting(
            settings,
            "file_size.max_source_lines",
            json!(limit.get()),
            ConfigProvenance::File,
        );
    }
}

fn is_production_metric_gated(
    budgets: &Budgets,
    new_file_budgets: &Budgets,
    regression_limits: &RegressionLimits,
    metric: Metric,
) -> bool {
    let key = metric.key();
    budgets.has_any_production_metric(metric)
        || new_file_budgets.has_any_production_metric(metric)
        || regression_limits
            .metric_keys()
            .any(|(_, metric_key)| metric_key == key)
        || regression_limits
            .language_metric_keys()
            .any(|(_, _, metric_key)| metric_key == key)
}

fn function_size_config(file: Option<FunctionSizeConfigFile>, gated: bool) -> FunctionSizeConfig {
    let default_limit = NonZeroU32::new(DEFAULT_FUNCTION_SIZE_MAX_SOURCE_LINES);
    let max_source_lines = match file {
        Some(section) => section.max_source_lines.or(default_limit),
        None if gated => default_limit,
        None => None,
    };
    FunctionSizeConfig { max_source_lines }
}

fn append_function_size_settings(
    raw: Option<&Value>,
    function_size: FunctionSizeConfig,
    settings: &mut Vec<ResolvedSetting>,
) {
    if let Some(limit) = function_size.max_source_lines {
        let provenance = if has_json_path(raw, &["function_size", "max_source_lines"]) {
            ConfigProvenance::File
        } else {
            ConfigProvenance::Default
        };
        push_setting(
            settings,
            "function_size.max_source_lines",
            json!(limit.get()),
            provenance,
        );
    }
}

fn client_server_boundaries_config(
    file: ConfigFileKind,
    section: Option<ClientServerBoundariesConfigFile>,
    gated: bool,
) -> Result<ClientServerBoundariesConfig, ConfigurationFileError> {
    let enabled = section.is_some() || gated;
    let public_env_prefixes = match section.and_then(|value| value.public_env_prefixes) {
        Some(prefixes) => {
            for (index, prefix) in prefixes.iter().enumerate() {
                if prefix.is_empty() {
                    return Err(ConfigurationFileError::EmptyClientServerBoundaryPrefix {
                        file,
                        key: crate::config_error::KeyPath::nested(
                            "client_server_boundaries",
                            "public_env_prefixes",
                        )
                        .child(crate::config_error::KeySegment::Index(index)),
                    });
                }
            }
            Some(prefixes)
        }
        None => None,
    };
    Ok(ClientServerBoundariesConfig {
        enabled,
        public_env_prefixes,
    })
}

fn append_client_server_boundaries_settings(
    raw: Option<&Value>,
    config: &ClientServerBoundariesConfig,
    settings: &mut Vec<ResolvedSetting>,
) {
    if let Some(prefixes) = &config.public_env_prefixes {
        let provenance = if has_json_path(raw, &["client_server_boundaries", "public_env_prefixes"])
        {
            ConfigProvenance::File
        } else {
            ConfigProvenance::Default
        };
        push_setting(
            settings,
            "client_server_boundaries.public_env_prefixes",
            json!(prefixes),
            provenance,
        );
    }
}

fn crap_config(file: CrapConfigFile) -> Result<CrapConfig, ConfigurationFileError> {
    let max_crap = match file.max_crap {
        Some(value) => {
            let key = KeyPath::default()
                .child(KeySegment::Key("crap".to_owned()))
                .child(KeySegment::Key("max_crap".to_owned()));
            validate_crap_limit(&key, value)?
        }
        None => DEFAULT_MAX_CRAP,
    };
    Ok(CrapConfig { max_crap })
}

fn append_crap_settings(
    raw: Option<&Value>,
    crap: CrapConfig,
    settings: &mut Vec<ResolvedSetting>,
) {
    if has_json_path(raw, &["crap", "max_crap"]) {
        push_setting(
            settings,
            "crap.max_crap",
            json!(crap.max_crap),
            ConfigProvenance::File,
        );
    }
}

fn append_threshold_overrides_settings(
    raw: Option<&Value>,
    overrides: &ThresholdOverrides,
    settings: &mut Vec<ResolvedSetting>,
) {
    if overrides.is_empty() {
        return;
    }
    let provenance = if has_json_path(raw, &["threshold_overrides"]) {
        ConfigProvenance::File
    } else {
        ConfigProvenance::Default
    };
    let entries: Vec<Value> = overrides
        .entries()
        .iter()
        .map(|entry| {
            let mut map = serde_json::Map::new();
            map.insert("path".to_owned(), json!(entry.path()));
            if let Some(function) = entry.function() {
                map.insert("function".to_owned(), json!(function));
            }
            if let Some(limit) = entry.max_source_lines() {
                map.insert("max_source_lines".to_owned(), json!(limit.get()));
            }
            if let Some(limit) = entry.max_cyclomatic_complexity() {
                map.insert("max_cyclomatic_complexity".to_owned(), json!(limit.get()));
            }
            if let Some(limit) = entry.max_cognitive_complexity() {
                map.insert("max_cognitive_complexity".to_owned(), json!(limit.get()));
            }
            if let Some(limit) = entry.max_crap() {
                map.insert("max_crap".to_owned(), json!(limit));
            }
            if let Some(reason) = entry.reason() {
                map.insert("reason".to_owned(), json!(reason));
            }
            Value::Object(map)
        })
        .collect();
    push_setting(
        settings,
        "threshold_overrides",
        Value::Array(entries),
        provenance,
    );
}

fn has_json_path(raw: Option<&Value>, path: &[&str]) -> bool {
    let mut current = match raw {
        Some(value) => value,
        None => return false,
    };
    for segment in path {
        match current.get(*segment) {
            Some(next) => current = next,
            None => return false,
        }
    }
    true
}

fn push_setting(
    settings: &mut Vec<ResolvedSetting>,
    key: impl Into<String>,
    value: Value,
    source: ConfigProvenance,
) {
    settings.push(ResolvedSetting {
        key: key.into(),
        value,
        source,
    });
}

fn merge_source_sets(
    raw: Option<&Value>,
    globs: &mut SourceSetGlobs,
    overrides: &[SourceSetOverride],
    settings: &mut Vec<ResolvedSetting>,
) -> Result<SourceSetOverrides, ConfigurationFileError> {
    for entry in overrides {
        compile_glob(&entry.glob).map_err(|source| ConfigurationFileError::InvalidCliGlob {
            source_set: entry.source_set,
            glob: entry.glob.clone(),
            source,
        })?;
    }
    let cli_by_set = group_source_set_overrides(overrides);
    for (source_set, slot) in globs.slots_mut() {
        let source = if let Some(cli_globs) = cli_by_set.get(&source_set) {
            *slot = cli_globs.clone();
            ConfigProvenance::Cli
        } else if has_json_path(raw, &["source_sets", source_set.key()]) {
            ConfigProvenance::File
        } else {
            ConfigProvenance::Default
        };
        push_setting(
            settings,
            format!("source_sets.{}", source_set.key()),
            json!(slot),
            source,
        );
    }
    source_set_overrides(globs.clone())
}

fn group_source_set_overrides(overrides: &[SourceSetOverride]) -> BTreeMap<SourceSet, Vec<String>> {
    let mut grouped: BTreeMap<SourceSet, Vec<String>> = BTreeMap::new();
    for entry in overrides {
        grouped
            .entry(entry.source_set)
            .or_default()
            .push(entry.glob.clone());
    }
    grouped
}

fn merge_budgets(
    file_budgets: &mut SourceSetBudgets,
    overrides: &[BudgetOverride],
    settings: &mut Vec<ResolvedSetting>,
) -> Budgets {
    let parsed_file = budgets(file_budgets.clone());
    let mut resolved: BTreeMap<(SourceSet, String), (Budget, ConfigProvenance)> = BTreeMap::new();
    for (source_set, metric, budget) in parsed_file.top.set {
        resolved.insert((source_set, metric), (budget, ConfigProvenance::File));
    }
    for entry in overrides {
        file_budgets.set(entry.source_set, &entry.metric, entry.budget);
        resolved.insert(
            (entry.source_set, entry.metric.clone()),
            (entry.budget, ConfigProvenance::Cli),
        );
    }
    append_budget_settings(
        &resolved,
        &parsed_file.top.dependency_set,
        &parsed_file.languages,
        settings,
    );
    Budgets {
        top: super::types::LanguageBudgets {
            set: resolved
                .into_iter()
                .map(|((source_set, metric), (budget, _))| (source_set, metric, budget))
                .collect(),
            dependency_set: parsed_file.top.dependency_set,
        },
        languages: parsed_file.languages,
    }
}

fn append_budget_settings(
    resolved: &BTreeMap<(SourceSet, String), (Budget, ConfigProvenance)>,
    dependency_set: &[(String, Budget)],
    languages: &BTreeMap<String, super::types::LanguageBudgets>,
    settings: &mut Vec<ResolvedSetting>,
) {
    if resolved.is_empty()
        && dependency_set.is_empty()
        && languages
            .values()
            .all(super::types::LanguageBudgets::is_empty)
    {
        push_setting(settings, "budgets", json!({}), ConfigProvenance::Default);
        return;
    }
    for source_set in SourceSet::ALL {
        for ((_, metric), (budget, source)) in
            resolved.iter().filter(|((set, _), _)| *set == source_set)
        {
            push_setting(
                settings,
                format!("budgets.{}.{metric}", source_set.key()),
                json!(budget.ratio()),
                *source,
            );
        }
    }
    for (metric, budget) in dependency_set {
        push_setting(
            settings,
            format!("budgets.{metric}"),
            json!(budget.ratio()),
            ConfigProvenance::File,
        );
    }
    append_language_budget_settings("budgets", languages, settings);
}

fn append_language_budget_settings(
    section: &str,
    languages: &BTreeMap<String, super::types::LanguageBudgets>,
    settings: &mut Vec<ResolvedSetting>,
) {
    for (language, entry) in languages {
        for source_set in SourceSet::ALL {
            for (set, metric, budget) in &entry.set {
                if *set == source_set {
                    push_setting(
                        settings,
                        format!(
                            "{section}.languages.{language}.{}.{metric}",
                            source_set.key()
                        ),
                        json!(budget.ratio()),
                        ConfigProvenance::File,
                    );
                }
            }
        }
        for (metric, budget) in &entry.dependency_set {
            push_setting(
                settings,
                format!("{section}.languages.{language}.{metric}"),
                json!(budget.ratio()),
                ConfigProvenance::File,
            );
        }
    }
}

fn append_new_file_budget_settings(budgets: &Budgets, settings: &mut Vec<ResolvedSetting>) {
    if budgets.is_empty() {
        push_setting(
            settings,
            "new_file_budgets",
            json!({}),
            ConfigProvenance::Default,
        );
        return;
    }
    let resolved: BTreeMap<(SourceSet, &str), Budget> = budgets
        .top
        .set
        .iter()
        .map(|(source_set, metric, budget)| ((*source_set, metric.as_str()), *budget))
        .collect();
    for source_set in SourceSet::ALL {
        for ((_, metric), budget) in resolved.iter().filter(|((set, _), _)| *set == source_set) {
            push_setting(
                settings,
                format!("new_file_budgets.{}.{metric}", source_set.key()),
                json!(budget.ratio()),
                ConfigProvenance::File,
            );
        }
    }
    append_language_budget_settings("new_file_budgets", &budgets.languages, settings);
}

fn push_resolved_regression_limit(
    settings: &mut Vec<ResolvedSetting>,
    prefix: &str,
    resolved: ResolvedRegressionLimit,
) {
    let ratio_rise_source = if resolved.ratio_rise_from_file {
        ConfigProvenance::File
    } else {
        ConfigProvenance::Default
    };
    let new_findings_source = if resolved.new_findings_from_file {
        ConfigProvenance::File
    } else {
        ConfigProvenance::Default
    };
    push_setting(
        settings,
        format!("{prefix}.ratio_rise"),
        json!(resolved.limit.ratio_rise.ratio()),
        ratio_rise_source,
    );
    push_setting(
        settings,
        format!("{prefix}.new_findings"),
        json!(resolved.limit.new_findings),
        new_findings_source,
    );
}

fn append_regression_limit_settings(
    raw: Option<&Value>,
    limits: &RegressionLimits,
    settings: &mut Vec<ResolvedSetting>,
) {
    let per_file_source = if has_json_path(raw, &["regression_limits", "per_file"]) {
        ConfigProvenance::File
    } else {
        ConfigProvenance::Default
    };
    push_setting(
        settings,
        "regression_limits.per_file",
        json!(limits.per_file()),
        per_file_source,
    );
    let extra_metric_keys = limits.extra_metric_keys();
    for source_set in SourceSet::ALL {
        let metric_keys = allowed_regression_limit_metric_keys(Some(source_set), &[]);
        for metric_key in metric_keys.iter().chain(&extra_metric_keys) {
            let resolved = limits.resolved_limit_for_key(source_set, metric_key);
            let prefix = format!("regression_limits.{}.{metric_key}", source_set.key());
            push_resolved_regression_limit(settings, &prefix, resolved);
        }
    }
    for metric in Metric::ALL
        .into_iter()
        .filter(|metric| is_repository_wide_diff_metric(*metric))
    {
        let metric_key = metric.key();
        let resolved = limits.resolved_limit_for_dependency(metric_key);
        let prefix = format!("regression_limits.{metric_key}");
        push_resolved_regression_limit(settings, &prefix, resolved);
    }
    for rule in DiffCheckRule::ALL {
        let rule_key = rule.key();
        let resolved = limits.resolved_limit_for_dependency(rule_key);
        let prefix = format!("regression_limits.{rule_key}");
        push_resolved_regression_limit(settings, &prefix, resolved);
    }
    append_language_regression_limit_settings(limits, &extra_metric_keys, settings);
}

fn append_language_regression_limit_settings(
    limits: &RegressionLimits,
    extra_metric_keys: &[String],
    settings: &mut Vec<ResolvedSetting>,
) {
    for (language, lang_limits) in limits.languages() {
        append_one_language_regression_limits(language, lang_limits, extra_metric_keys, settings);
    }
}

fn append_one_language_regression_limits(
    language: &str,
    lang_limits: &crate::LanguageRegressionLimits,
    extra_metric_keys: &[String],
    settings: &mut Vec<ResolvedSetting>,
) {
    for source_set in SourceSet::ALL {
        let metric_keys = allowed_regression_limit_metric_keys(Some(source_set), &[]);
        for metric_key in metric_keys.iter().chain(extra_metric_keys) {
            if let Some(resolved) = lang_limits.resolved_limit_for_key(source_set, metric_key) {
                let prefix = format!(
                    "regression_limits.languages.{language}.{}.{metric_key}",
                    source_set.key()
                );
                push_resolved_regression_limit(settings, &prefix, resolved);
            }
        }
    }
    for metric in Metric::ALL
        .into_iter()
        .filter(|metric| is_repository_wide_diff_metric(*metric))
    {
        let metric_key = metric.key();
        if let Some(resolved) = lang_limits.resolved_limit_for_dependency(metric_key) {
            let prefix = format!("regression_limits.languages.{language}.{metric_key}");
            push_resolved_regression_limit(settings, &prefix, resolved);
        }
    }
}

fn append_languages_setting(
    entries: &Option<Vec<LanguageGlobs>>,
    settings: &mut Vec<ResolvedSetting>,
) {
    match entries {
        Some(entries) => push_setting(
            settings,
            "languages",
            serde_json::to_value(entries).unwrap_or(Value::Null),
            ConfigProvenance::File,
        ),
        None => push_setting(
            settings,
            "languages",
            Value::Null,
            ConfigProvenance::Default,
        ),
    }
}

fn append_plugins_setting(
    raw: Option<&Value>,
    entries: &[PluginEntry],
    settings: &mut Vec<ResolvedSetting>,
) {
    let source = if has_json_path(raw, &["plugins"]) {
        ConfigProvenance::File
    } else {
        ConfigProvenance::Default
    };
    push_setting(
        settings,
        "plugins",
        serde_json::to_value(entries).unwrap_or_else(|_| json!([])),
        source,
    );
}

fn merge_plugin_limits(
    file: &mut ConfigurationFile,
    overrides: &ConfigOverrides,
    settings: &mut Vec<ResolvedSetting>,
) -> PluginLimits {
    let (memory_mb, memory_source) = resolve_with_provenance(
        DEFAULT_PLUGIN_MEMORY_MB,
        file.plugin_memory_mb(),
        overrides.plugin_memory_mb,
    );
    let (timeout_ms, timeout_source) = resolve_with_provenance(
        DEFAULT_PLUGIN_TIMEOUT_MS,
        file.plugin_timeout_ms(),
        overrides.plugin_timeout_ms,
    );
    if let Some(value) = overrides.plugin_memory_mb {
        file.set_plugin_memory_mb(value);
    }
    if let Some(value) = overrides.plugin_timeout_ms {
        file.set_plugin_timeout_ms(value);
    }
    push_setting(
        settings,
        "plugin_limits.memory_mb",
        json!(memory_mb),
        memory_source,
    );
    push_setting(
        settings,
        "plugin_limits.timeout_ms",
        json!(timeout_ms),
        timeout_source,
    );
    PluginLimits {
        memory_mb,
        timeout_ms,
    }
}

fn append_boundaries_settings(
    raw: Option<&Value>,
    boundaries: Option<&Boundaries>,
    settings: &mut Vec<ResolvedSetting>,
) {
    let Some(boundaries) = boundaries else {
        push_setting(
            settings,
            "boundaries",
            Value::Null,
            ConfigProvenance::Default,
        );
        return;
    };
    let preset_source = if boundaries.preset().is_some() {
        ConfigProvenance::File
    } else {
        ConfigProvenance::Default
    };
    push_setting(
        settings,
        "boundaries.preset",
        serde_json::to_value(boundaries.preset()).unwrap_or(Value::Null),
        preset_source,
    );
    let strict_source = if has_json_path(raw, &["boundaries", "strict_zones"]) {
        ConfigProvenance::File
    } else {
        ConfigProvenance::Default
    };
    push_setting(
        settings,
        "boundaries.strict_zones",
        json!(boundaries.strict_zones()),
        strict_source,
    );
    let has_non_empty_source_sets = raw
        .and_then(|value| value.get("boundaries"))
        .and_then(|value| value.get("source_sets"))
        .and_then(Value::as_array)
        .is_some_and(|items| !items.is_empty());
    let source_sets_source = if has_non_empty_source_sets {
        ConfigProvenance::File
    } else {
        ConfigProvenance::Default
    };
    push_setting(
        settings,
        "boundaries.source_sets",
        json!(boundaries.source_set_keys()),
        source_sets_source,
    );
    let zones_source = if has_json_path(raw, &["boundaries", "zones"]) {
        ConfigProvenance::File
    } else {
        ConfigProvenance::Default
    };
    push_setting(
        settings,
        "boundaries.zones",
        boundaries.resolved_zones_json(),
        zones_source,
    );
    let rules_source = if has_json_path(raw, &["boundaries", "rules"]) {
        ConfigProvenance::File
    } else {
        ConfigProvenance::Default
    };
    push_setting(
        settings,
        "boundaries.rules",
        boundaries.resolved_rules_json(),
        rules_source,
    );
}
