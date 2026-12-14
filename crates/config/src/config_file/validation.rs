use std::path::PathBuf;

use codeint_model::{Metric, MetricScope, SourceSet};
use serde_json::Value;

use super::schema::{DuplicationConfigFile, PluginEntry};
use super::types::{
    Budgets, Configuration, DuplicationConfig, MinSimilarity, PluginDeclaration, PluginSource,
    Sha256Digest,
};
use crate::RegressionLimits;
use crate::config_error::{
    ConfigFileKind, ConfigurationFileError, KeyPath, KeySegment, contains_parent_traversal,
    is_absolute_repo_path,
};
use crate::resolved::BudgetOverride;

impl Configuration {
    pub fn validate_cli_budget_metrics(
        &self,
        overrides: &[BudgetOverride],
        external_metric_keys: &[&str],
    ) -> Result<(), ConfigurationFileError> {
        for entry in overrides {
            if let Some(metric) = Metric::from_key(&entry.metric) {
                if is_production_only_outside_production(metric, entry.source_set) {
                    return Err(cli_production_only_budget_error(entry.source_set, metric));
                }
                if metric == Metric::FileSize && self.file_size.max_source_lines.is_none() {
                    return Err(ConfigurationFileError::CliFileSizeBudgetWithoutLimit);
                }
                if metric.scope().applies_to_source_set(entry.source_set) {
                    continue;
                }
            } else if external_metric_keys.contains(&entry.metric.as_str()) {
                continue;
            }
            return Err(ConfigurationFileError::UnknownCliBudgetMetric {
                source_set: entry.source_set,
                metric: entry.metric.clone(),
                allowed: allowed_budget_metric_keys(entry.source_set, external_metric_keys),
            });
        }
        Ok(())
    }

    pub fn validate_metrics(
        &self,
        external_metric_keys: &[&str],
    ) -> Result<(), ConfigurationFileError> {
        validate_source_set_budgets(
            self.config_file,
            "budgets",
            &self.budgets,
            external_metric_keys,
        )?;
        validate_source_set_budgets(
            self.config_file,
            "new_file_budgets",
            &self.new_file_budgets,
            external_metric_keys,
        )?;
        validate_regression_limit_keys(
            self.config_file,
            &self.regression_limits,
            external_metric_keys,
        )?;
        self.validate_file_size_gates_have_a_limit()
    }

    pub fn validate_scoped_languages(
        &self,
        known_plugins: &[&str],
    ) -> Result<(), ConfigurationFileError> {
        let known: Vec<String> = known_plugins
            .iter()
            .map(|name| (*name).to_owned())
            .collect();
        let sections: [(&str, Vec<&str>); 4] = [
            ("budgets", self.budgets.language_names().collect()),
            (
                "new_file_budgets",
                self.new_file_budgets.language_names().collect(),
            ),
            (
                "regression_limits",
                self.regression_limits.language_names().collect(),
            ),
            (
                "dependencies",
                self.dependencies
                    .languages()
                    .keys()
                    .map(String::as_str)
                    .collect(),
            ),
        ];
        for (section, names) in sections {
            for name in names {
                if !known_plugins.contains(&name) {
                    return Err(ConfigurationFileError::UnknownLanguagePlugin {
                        file: self.config_file,
                        key: KeyPath::nested(section, "languages")
                            .child(KeySegment::Key(name.to_owned())),
                        name: name.to_owned(),
                        known,
                    });
                }
            }
        }
        Ok(())
    }

    fn validate_file_size_gates_have_a_limit(&self) -> Result<(), ConfigurationFileError> {
        if self.file_size.max_source_lines.is_some() {
            return Ok(());
        }
        let file_size = Metric::FileSize.key();
        let budget_key =
            find_file_size_budget_key(&self.budgets, "budgets", file_size).or_else(|| {
                find_file_size_budget_key(&self.new_file_budgets, "new_file_budgets", file_size)
            });
        let regression_key = || {
            self.regression_limits
                .metric_keys()
                .find(|(_, metric_key)| *metric_key == file_size)
                .map(|(source_set, _)| regression_limit_key_path(None, source_set, file_size))
                .or_else(|| {
                    self.regression_limits
                        .language_metric_keys()
                        .find(|(_, _, metric_key)| *metric_key == file_size)
                        .map(|(lang, source_set, _)| {
                            regression_limit_key_path(Some(lang), source_set, file_size)
                        })
                })
        };
        match budget_key.or_else(regression_key) {
            Some(key) => Err(ConfigurationFileError::FileSizeGateWithoutLimit {
                file: self.config_file,
                key,
            }),
            None => Ok(()),
        }
    }
}

fn find_file_size_budget_key(budgets: &Budgets, section: &str, file_size: &str) -> Option<KeyPath> {
    if budgets
        .budget_for_key(SourceSet::Production, file_size)
        .is_some()
    {
        return Some(budget_key_path(
            section,
            None,
            SourceSet::Production,
            file_size,
        ));
    }
    budgets
        .languages
        .iter()
        .find(|(_, entry)| {
            entry
                .budget_for_key(SourceSet::Production, file_size)
                .is_some()
        })
        .map(|(language, _)| {
            budget_key_path(section, Some(language), SourceSet::Production, file_size)
        })
}

fn validate_source_set_budgets(
    config_file: ConfigFileKind,
    section: &str,
    budgets: &Budgets,
    external_metric_keys: &[&str],
) -> Result<(), ConfigurationFileError> {
    validate_budget_entries(
        config_file,
        section,
        None,
        &budgets.top.set,
        external_metric_keys,
    )?;
    for (language, entry) in &budgets.languages {
        validate_budget_entries(
            config_file,
            section,
            Some(language.as_str()),
            &entry.set,
            external_metric_keys,
        )?;
    }
    Ok(())
}

fn validate_budget_entries(
    config_file: ConfigFileKind,
    section: &str,
    language: Option<&str>,
    entries: &[(SourceSet, String, super::schema::Budget)],
    external_metric_keys: &[&str],
) -> Result<(), ConfigurationFileError> {
    for (source_set, metric_key, _) in entries {
        if let Some(metric) = Metric::from_key(metric_key) {
            if is_production_only_outside_production(metric, *source_set) {
                return Err(production_only_budget_error(
                    config_file,
                    section,
                    language,
                    *source_set,
                    metric,
                ));
            }
            if metric.scope().applies_to_source_set(*source_set) {
                continue;
            }
        } else if external_metric_keys.contains(&metric_key.as_str()) {
            continue;
        }
        return Err(ConfigurationFileError::UnknownKey {
            file: config_file,
            key: budget_key_path(section, language, *source_set, metric_key),
            allowed: allowed_budget_metric_keys(*source_set, external_metric_keys),
        });
    }
    Ok(())
}

fn is_production_only_outside_production(metric: Metric, source_set: SourceSet) -> bool {
    metric.scope() == MetricScope::ProductionOnly
        && !metric.scope().applies_to_source_set(source_set)
}

fn budget_key_path(
    section: &str,
    language: Option<&str>,
    source_set: SourceSet,
    metric_key: &str,
) -> KeyPath {
    let mut path = KeyPath::default().child(KeySegment::Key(section.to_owned()));
    if let Some(language) = language {
        path = path
            .child(KeySegment::Key("languages".to_owned()))
            .child(KeySegment::Key(language.to_owned()));
    }
    path.child(KeySegment::Key(source_set.key().to_owned()))
        .child(KeySegment::Key(metric_key.to_owned()))
}

fn regression_limit_key_path(
    language: Option<&str>,
    source_set: Option<SourceSet>,
    metric_key: &str,
) -> KeyPath {
    let mut path = KeyPath::default().child(KeySegment::Key("regression_limits".to_owned()));
    if let Some(language) = language {
        path = path
            .child(KeySegment::Key("languages".to_owned()))
            .child(KeySegment::Key(language.to_owned()));
    }
    if let Some(source_set) = source_set {
        path = path.child(KeySegment::Key(source_set.key().to_owned()));
    }
    path.child(KeySegment::Key(metric_key.to_owned()))
}

fn production_only_budget_error(
    file: ConfigFileKind,
    section: &str,
    language: Option<&str>,
    source_set: SourceSet,
    metric: Metric,
) -> ConfigurationFileError {
    let key = budget_key_path(section, language, source_set, metric.key());
    match metric {
        Metric::TestGap => ConfigurationFileError::TestGapBudgetOutsideProduction { file, key },
        other => ConfigurationFileError::MetricBudgetOutsideProduction {
            file,
            key,
            metric: other,
        },
    }
}

fn cli_production_only_budget_error(
    source_set: SourceSet,
    metric: Metric,
) -> ConfigurationFileError {
    match metric {
        Metric::TestGap => ConfigurationFileError::CliTestGapBudgetOutsideProduction { source_set },
        other => ConfigurationFileError::CliMetricBudgetOutsideProduction {
            source_set,
            metric: other,
        },
    }
}

fn validate_regression_limit_keys(
    config_file: ConfigFileKind,
    limits: &RegressionLimits,
    external_metric_keys: &[&str],
) -> Result<(), ConfigurationFileError> {
    for (source_set, metric_key) in limits.metric_keys() {
        validate_regression_limit_key(
            config_file,
            None,
            source_set,
            metric_key,
            external_metric_keys,
        )?;
    }
    for (language, source_set, metric_key) in limits.language_metric_keys() {
        validate_regression_limit_key(
            config_file,
            Some(language),
            source_set,
            metric_key,
            external_metric_keys,
        )?;
    }
    Ok(())
}

fn validate_regression_limit_key(
    config_file: ConfigFileKind,
    language: Option<&str>,
    source_set: Option<SourceSet>,
    metric_key: &str,
    external_metric_keys: &[&str],
) -> Result<(), ConfigurationFileError> {
    if let Some(metric) = Metric::from_key(metric_key) {
        if !metric.supports_diff_regression() {
            return Err(unsupported_regression_limit_error(
                config_file,
                regression_limit_key_path(language, source_set, metric_key),
                metric,
            ));
        }
        let Some(set) = source_set else {
            return Ok(());
        };
        if is_production_only_outside_production(metric, set) {
            return Err(
                ConfigurationFileError::MetricRegressionLimitOutsideProduction {
                    file: config_file,
                    key: regression_limit_key_path(language, Some(set), metric_key),
                    metric,
                },
            );
        }
        if metric.scope().applies_to_source_set(set) {
            return Ok(());
        }
    } else if external_metric_keys.contains(&metric_key) {
        return Ok(());
    }
    Err(ConfigurationFileError::UnknownKey {
        file: config_file,
        key: regression_limit_key_path(language, source_set, metric_key),
        allowed: allowed_regression_limit_metric_keys(source_set, external_metric_keys),
    })
}

pub(super) fn is_repository_wide_diff_metric(metric: Metric) -> bool {
    metric.scope() == MetricScope::RepositoryWide && metric.supports_diff_regression()
}

fn ordered_built_in_metrics(predicate: impl Fn(Metric) -> bool) -> Vec<Metric> {
    let mut built_in: Vec<Metric> = Metric::ALL
        .into_iter()
        .filter(|metric| predicate(*metric))
        .collect();
    move_metric_after(
        &mut built_in,
        Metric::CognitiveComplexity,
        Metric::ImportCycles,
    );
    move_metric_after(&mut built_in, Metric::TestGap, Metric::Hazards);
    move_metric_after(&mut built_in, Metric::MutationGap, Metric::TestGap);
    built_in
}

fn move_metric_after(metrics: &mut Vec<Metric>, target: Metric, anchor: Metric) {
    if let (Some(target_pos), Some(anchor_pos)) = (
        metrics.iter().position(|metric| *metric == target),
        metrics.iter().position(|metric| *metric == anchor),
    ) && target_pos < anchor_pos
    {
        let metric = metrics.remove(target_pos);
        metrics.insert(anchor_pos, metric);
    }
}

fn allowed_budget_metric_keys(source_set: SourceSet, external_metric_keys: &[&str]) -> Vec<String> {
    ordered_built_in_metrics(|metric| metric.scope().applies_to_source_set(source_set))
        .into_iter()
        .map(|metric| metric.key().to_owned())
        .chain(external_metric_keys.iter().map(|key| (*key).to_owned()))
        .collect()
}

pub(super) fn allowed_regression_limit_metric_keys(
    source_set: Option<SourceSet>,
    external_metric_keys: &[&str],
) -> Vec<String> {
    let built_in = match source_set {
        Some(source_set) => ordered_built_in_metrics(|metric| {
            metric.scope().applies_to_source_set(source_set) && metric.supports_diff_regression()
        }),
        None => ordered_built_in_metrics(|metric| {
            metric.scope() != MetricScope::RepositoryWide && metric.supports_diff_regression()
        }),
    };
    let mut allowed: Vec<String> = built_in
        .into_iter()
        .map(|metric| metric.key().to_owned())
        .chain(external_metric_keys.iter().map(|key| (*key).to_owned()))
        .collect();
    if source_set.is_none() {
        allowed.extend(
            Metric::ALL
                .into_iter()
                .filter(|metric| is_repository_wide_diff_metric(*metric))
                .map(|metric| metric.key().to_owned()),
        );
        allowed.extend(SourceSet::ALL.map(|set| set.key().to_owned()));
    }
    allowed
}

pub(super) fn reject_unsupported_metric_keys(root: &Value) -> Result<(), ConfigurationFileError> {
    let Some(root) = root.as_object() else {
        return Ok(());
    };
    if let Some(budgets) = root.get("budgets").and_then(Value::as_object) {
        reject_unsupported_budget_keys("budgets", budgets)?;
    }
    if let Some(new_file_budgets) = root.get("new_file_budgets").and_then(Value::as_object) {
        reject_unsupported_budget_keys("new_file_budgets", new_file_budgets)?;
    }
    if let Some(limits) = root.get("regression_limits").and_then(Value::as_object) {
        reject_unsupported_regression_limit_keys(limits)?;
    }
    Ok(())
}

fn visit_with_scoped_languages(
    map: &serde_json::Map<String, Value>,
    mut check: impl FnMut(
        Option<&str>,
        &serde_json::Map<String, Value>,
    ) -> Result<(), ConfigurationFileError>,
) -> Result<(), ConfigurationFileError> {
    check(None, map)?;
    if let Some(languages) = map.get("languages").and_then(Value::as_object) {
        for (language, entry) in languages {
            if let Some(obj) = entry.as_object() {
                check(Some(language.as_str()), obj)?;
            }
        }
    }
    Ok(())
}

fn reject_unsupported_budget_keys(
    section_name: &str,
    budgets: &serde_json::Map<String, Value>,
) -> Result<(), ConfigurationFileError> {
    visit_with_scoped_languages(budgets, |language, obj| {
        reject_unsupported_budget_object(section_name, language, obj)
    })
}

fn reject_unsupported_budget_object(
    section_name: &str,
    language: Option<&str>,
    budgets: &serde_json::Map<String, Value>,
) -> Result<(), ConfigurationFileError> {
    for source_set in SourceSet::ALL {
        let Some(section) = budgets.get(source_set.key()).and_then(Value::as_object) else {
            continue;
        };
        for metric in Metric::ALL {
            if !section.contains_key(metric.key()) {
                continue;
            }
            if is_production_only_outside_production(metric, source_set) {
                return Err(production_only_budget_error(
                    ConfigFileKind::Json,
                    section_name,
                    language,
                    source_set,
                    metric,
                ));
            }
            if metric.scope() == MetricScope::RepositoryWide {
                return Err(ConfigurationFileError::UnknownKey {
                    file: ConfigFileKind::Json,
                    key: budget_key_path(section_name, language, source_set, metric.key()),
                    allowed: allowed_budget_metric_keys(source_set, &[]),
                });
            }
        }
    }
    Ok(())
}

fn reject_unsupported_regression_limit_keys(
    limits: &serde_json::Map<String, Value>,
) -> Result<(), ConfigurationFileError> {
    visit_with_scoped_languages(limits, reject_unsupported_regression_limit_object)
}

fn reject_unsupported_regression_limit_object(
    language: Option<&str>,
    limits: &serde_json::Map<String, Value>,
) -> Result<(), ConfigurationFileError> {
    for metric in Metric::ALL {
        if !metric.supports_diff_regression() && limits.contains_key(metric.key()) {
            return Err(unsupported_regression_limit_error(
                ConfigFileKind::Json,
                regression_limit_key_path(language, None, metric.key()),
                metric,
            ));
        }
    }
    for source_set in SourceSet::ALL {
        let Some(section) = limits.get(source_set.key()).and_then(Value::as_object) else {
            continue;
        };
        reject_unsupported_source_set_regression_limit_keys(language, source_set, section)?;
    }
    Ok(())
}

fn reject_unsupported_source_set_regression_limit_keys(
    language: Option<&str>,
    source_set: SourceSet,
    section: &serde_json::Map<String, Value>,
) -> Result<(), ConfigurationFileError> {
    for metric in Metric::ALL {
        if !section.contains_key(metric.key()) {
            continue;
        }
        if !metric.supports_diff_regression() {
            return Err(unsupported_regression_limit_error(
                ConfigFileKind::Json,
                regression_limit_key_path(language, Some(source_set), metric.key()),
                metric,
            ));
        }
        if is_production_only_outside_production(metric, source_set) {
            return Err(
                ConfigurationFileError::MetricRegressionLimitOutsideProduction {
                    file: ConfigFileKind::Json,
                    key: regression_limit_key_path(language, Some(source_set), metric.key()),
                    metric,
                },
            );
        }
    }
    Ok(())
}

fn unsupported_regression_limit_error(
    file: ConfigFileKind,
    key: KeyPath,
    metric: Metric,
) -> ConfigurationFileError {
    match metric {
        Metric::TestGap => ConfigurationFileError::TestGapRegressionLimit { file, key },
        other => ConfigurationFileError::MetricRegressionLimitNotSupported {
            file,
            key,
            metric: other,
        },
    }
}

pub(super) fn coverage_reports(reports: &[String]) -> Result<Vec<String>, ConfigurationFileError> {
    validate_report_paths(
        "coverage_reports",
        reports,
        |key| ConfigurationFileError::EmptyCoverageReportPath {
            file: ConfigFileKind::Json,
            key,
        },
        |key, path| ConfigurationFileError::AbsoluteCoverageReportPath {
            file: ConfigFileKind::Json,
            key,
            path,
        },
        |key, path| ConfigurationFileError::ParentTraversalCoverageReportPath {
            file: ConfigFileKind::Json,
            key,
            path,
        },
    )
}

pub(super) fn mutation_reports(reports: &[String]) -> Result<Vec<String>, ConfigurationFileError> {
    validate_report_paths(
        "mutation_reports",
        reports,
        |key| ConfigurationFileError::EmptyMutationReportPath {
            file: ConfigFileKind::Json,
            key,
        },
        |key, path| ConfigurationFileError::AbsoluteMutationReportPath {
            file: ConfigFileKind::Json,
            key,
            path,
        },
        |key, path| ConfigurationFileError::ParentTraversalMutationReportPath {
            file: ConfigFileKind::Json,
            key,
            path,
        },
    )
}

fn validate_report_paths(
    field: &str,
    reports: &[String],
    on_empty: impl Fn(KeyPath) -> ConfigurationFileError,
    on_absolute: impl Fn(KeyPath, String) -> ConfigurationFileError,
    on_traversal: impl Fn(KeyPath, String) -> ConfigurationFileError,
) -> Result<Vec<String>, ConfigurationFileError> {
    let reports_key = KeyPath::default().child(KeySegment::Key(field.to_owned()));
    let mut validated = Vec::with_capacity(reports.len());
    for (index, entry) in reports.iter().enumerate() {
        let entry_key = reports_key.child(KeySegment::Index(index));
        if entry.trim().is_empty() {
            return Err(on_empty(entry_key));
        }
        if is_absolute_repo_path(entry) {
            return Err(on_absolute(entry_key, entry.clone()));
        }
        if contains_parent_traversal(entry) {
            return Err(on_traversal(entry_key, entry.clone()));
        }
        validated.push(entry.clone());
    }
    Ok(validated)
}

pub(super) fn duplication_config(
    file: DuplicationConfigFile,
) -> Result<DuplicationConfig, ConfigurationFileError> {
    let (near_clones, min_similarity, diverged_clone_siblings) = file.into_parts();
    let min_similarity = match min_similarity {
        Some(value) => MinSimilarity::new(value).ok_or_else(|| {
            ConfigurationFileError::OutOfExclusiveMinRange {
                file: ConfigFileKind::Json,
                key: KeyPath::default()
                    .child(KeySegment::Key("duplication".to_owned()))
                    .child(KeySegment::Key("min_similarity".to_owned())),
                exclusive_minimum: 0.0,
                maximum: 1.0,
                found: value,
            }
        })?,
        None => MinSimilarity::DEFAULT,
    };
    Ok(DuplicationConfig {
        near_clones: near_clones.unwrap_or(false),
        min_similarity,
        diverged_clone_siblings: diverged_clone_siblings.unwrap_or(false),
    })
}

pub(super) fn plugins(
    entries: Vec<PluginEntry>,
) -> Result<Vec<PluginDeclaration>, ConfigurationFileError> {
    let plugins_key = KeyPath::default().child(KeySegment::Key("plugins".to_owned()));
    entries
        .into_iter()
        .enumerate()
        .map(|(index, entry)| {
            let entry_key = plugins_key.child(KeySegment::Index(index));
            let (name, kind, path, url, sha256) = entry.into_parts();
            if name.trim().is_empty() {
                return Err(ConfigurationFileError::EmptyPluginField {
                    file: ConfigFileKind::Json,
                    key: entry_key.child(KeySegment::Key("name".to_owned())),
                });
            }
            let source = match (path, url) {
                (Some(path), None) => {
                    if path.trim().is_empty() {
                        return Err(ConfigurationFileError::EmptyPluginField {
                            file: ConfigFileKind::Json,
                            key: entry_key.child(KeySegment::Key("path".to_owned())),
                        });
                    }
                    PluginSource::Path(PathBuf::from(path))
                }
                (None, Some(url)) => {
                    let url_key = entry_key.child(KeySegment::Key("url".to_owned()));
                    if url.trim().is_empty() {
                        return Err(ConfigurationFileError::EmptyPluginField {
                            file: ConfigFileKind::Json,
                            key: url_key,
                        });
                    }
                    let normalized = normalize_https_url(&url).ok_or_else(|| {
                        ConfigurationFileError::NonHttpsPluginUrl {
                            file: ConfigFileKind::Json,
                            key: url_key,
                            name: name.clone(),
                            url,
                        }
                    })?;
                    PluginSource::HttpsUrl(normalized)
                }
                (None, None) => {
                    return Err(ConfigurationFileError::MissingPluginSource {
                        file: ConfigFileKind::Json,
                        key: entry_key,
                        name,
                    });
                }
                (Some(_), Some(_)) => {
                    return Err(ConfigurationFileError::AmbiguousPluginSource {
                        file: ConfigFileKind::Json,
                        key: entry_key,
                        name,
                    });
                }
            };
            let sha256 = Sha256Digest::parse_hex(&sha256).ok_or_else(|| {
                ConfigurationFileError::InvalidSha256 {
                    file: ConfigFileKind::Json,
                    key: entry_key.child(KeySegment::Key("sha256".to_owned())),
                    found: sha256,
                }
            })?;
            Ok(PluginDeclaration {
                name,
                kind,
                source,
                sha256,
            })
        })
        .collect()
}

fn normalize_https_url(url: &str) -> Option<String> {
    let prefix = url.get(..8)?;
    if !prefix.eq_ignore_ascii_case("https://") {
        return None;
    }
    let rest = &url[8..];
    if rest.is_empty() || rest.starts_with('/') || url.chars().any(char::is_whitespace) {
        return None;
    }
    Some(format!("https://{rest}"))
}
