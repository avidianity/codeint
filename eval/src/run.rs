use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use codeint_plugin_host::built_in_language_plugin;
use serde_json::{Value, json};

use crate::audit::AuditPopulation;
use crate::cases::{CaseFolders, run_cases};
use crate::ceilings::{Ceilings, ceiling_violations};
use crate::command::RetryPolicy;
use crate::corpus::{CaseStudy, Corpus, CorpusEntry, FactCase, SizeBucket, load_corpus};
use crate::error::{EvaluationError, io_error};
use crate::fact_score::{LanguageEvidence, score_facts};
use crate::facts::Fact;
use crate::lowering::{LoweredFile, lower_language_files, summarize_statement_parse};
use crate::machine::{codeint_version, machine_profile};
use crate::measure::{CheckMeasurement, measure_check, median};
use crate::oracle::{OracleCommand, PreparedOracle, prepare_oracles, run_oracle};
use crate::recall::{LanguageRecall, PRECISION_BAR, RECALL_BAR};
use crate::report::render_markdown;
use crate::result::{EvaluationResult, OracleStatus};
use crate::review::{load_verdicts, review_samples};
use crate::scratch::{ScratchFolder, clone_at_commit};
use crate::stats::Distribution;
use crate::summary::{
    CaseSnapshot, CaseStudyResult, EvaluationSummary, LanguageSummary, MetricReading, OracleReport,
    PanelMetric, PanelSummary, PerformanceSummary, RepositoryResult,
};

pub(crate) const SUMMARY_FILE: &str = "evaluation-summary.json";
pub(crate) const MARKDOWN_FILE: &str = "evaluation.md";

#[derive(Clone, Debug)]
pub struct EvaluationConfig {
    pub manifest: PathBuf,
    pub codeint: PathBuf,
    pub binary_commit: Option<String>,
    pub output_dir: PathBuf,
    pub protected_repositories: Vec<PathBuf>,
    pub scratch_root: Option<PathBuf>,
    pub languages: Vec<String>,
    pub repositories: Vec<String>,
    pub runs: u32,
    pub jobs: usize,
    pub audit_sample_size: usize,
    pub oracle_overrides: BTreeMap<String, PathBuf>,
    pub audit_verdicts: Option<PathBuf>,
    pub case_studies: bool,
    pub require_oracles: bool,
    pub ceilings: Ceilings,
    pub download_retry: RetryPolicy,
}

fn absolute(path: &Path) -> Result<PathBuf, EvaluationError> {
    path.canonicalize().map_err(io_error(path))
}

fn resolve_programs(config: &EvaluationConfig) -> Result<EvaluationConfig, EvaluationError> {
    let mut resolved = config.clone();
    resolved.codeint = absolute(&config.codeint)?;
    for program in resolved.oracle_overrides.values_mut() {
        *program = absolute(program)?;
    }
    Ok(resolved)
}

pub fn run_evaluation(config: &EvaluationConfig) -> Result<EvaluationSummary, EvaluationError> {
    let config = &resolve_programs(config)?;
    let corpus = load_corpus(&config.manifest)?;
    let selected = select(&corpus, config)?;
    let oracle_workspace = ScratchFolder::outside(
        &config.protected_repositories,
        config.scratch_root.as_deref(),
    )?;
    let codeint_version = codeint_version(&config.codeint)?;
    let languages: BTreeSet<&str> = selected
        .iter()
        .map(|entry| entry.language.as_str())
        .collect();
    let oracles = prepare_oracles(
        languages,
        oracle_workspace.path(),
        &config.oracle_overrides,
        config.download_retry,
    );
    let (repositories, population) = evaluate_repositories(&selected, config, &oracles);
    let languages = summarize_languages(&repositories, &oracles, &corpus.fact_cases, config);
    drop(oracle_workspace);
    let case_studies = if config.case_studies {
        measure_case_studies(&corpus.case_studies, config)
    } else {
        Vec::new()
    };
    let audit = population.draw(config.audit_sample_size);
    let audit_review = match &config.audit_verdicts {
        Some(path) => Some(review_samples(&audit, &load_verdicts(path)?)),
        None => None,
    };
    let panels = summarize_panels(&repositories);
    let metric_versions = panel_metric_versions(&panels);
    let dataset = dataset_label(&config.manifest, &config.protected_repositories);
    let summary = EvaluationSummary {
        schema_version: 5,
        measured_on: corpus.measured_on.clone(),
        codeint_version,
        binary_commit: config.binary_commit.clone(),
        dataset,
        metric_versions,
        metric_calibrations: BTreeMap::new(),
        machine: machine_profile(),
        runs_per_repository: config.runs.max(1),
        recall_bar: RECALL_BAR,
        precision_bar: PRECISION_BAR,
        result: overall_result(&languages, &case_studies),
        languages,
        performance: summarize_performance(&repositories),
        panels,
        repositories,
        case_studies,
        audit,
        audit_review,
    };
    write_outputs(&config.output_dir, &summary)?;
    Ok(summary)
}

fn dataset_label(manifest: &Path, roots: &[PathBuf]) -> Option<String> {
    if let Ok(canonical_manifest) = manifest.canonicalize() {
        for root in roots {
            if let Ok(canonical_root) = root.canonicalize()
                && let Ok(relative) = canonical_manifest.strip_prefix(&canonical_root)
            {
                let text = relative.to_string_lossy().replace('\\', "/");
                if !text.is_empty() {
                    return Some(text);
                }
            }
        }
    }
    let text = manifest.to_string_lossy().replace('\\', "/");
    (!text.is_empty()).then_some(text)
}

fn panel_metric_versions(panels: &[PanelSummary]) -> BTreeMap<String, u32> {
    let mut versions = BTreeMap::new();
    for panel in panels {
        for (metric, data) in &panel.metrics {
            versions.entry(metric.clone()).or_insert(data.version);
        }
    }
    versions
}

fn overall_result(
    languages: &[LanguageSummary],
    case_studies: &[CaseStudyResult],
) -> EvaluationResult {
    if case_studies.iter().any(|study| study.error.is_some()) {
        return EvaluationResult::Fail;
    }
    EvaluationResult::combined(languages.iter().map(|language| language.result))
}

fn select<'corpus>(
    corpus: &'corpus Corpus,
    config: &EvaluationConfig,
) -> Result<Vec<&'corpus CorpusEntry>, EvaluationError> {
    let wanted = |filter: &[String], value: &str| {
        filter.is_empty() || filter.iter().any(|item| item == value)
    };
    let selected: Vec<&CorpusEntry> = corpus
        .repositories
        .iter()
        .filter(|entry| {
            wanted(&config.languages, &entry.language) && wanted(&config.repositories, &entry.name)
        })
        .collect();
    if selected.is_empty() {
        return Err(EvaluationError::EmptySelection {
            path: config.manifest.clone(),
        });
    }
    Ok(selected)
}

pub fn apply_verdicts_to_summary(
    summary_path: &Path,
    verdicts_path: &Path,
    output_dir: &Path,
) -> Result<EvaluationSummary, EvaluationError> {
    let text = std::fs::read_to_string(summary_path).map_err(io_error(summary_path))?;
    let mut summary: EvaluationSummary =
        serde_json::from_str(&text).map_err(|error| EvaluationError::Manifest {
            path: summary_path.to_path_buf(),
            message: error.to_string(),
        })?;
    let verdicts = load_verdicts(verdicts_path)?;
    summary.audit_review = Some(review_samples(&summary.audit, &verdicts));
    write_outputs(output_dir, &summary)?;
    Ok(summary)
}

fn evaluate_repositories(
    selected: &[&CorpusEntry],
    config: &EvaluationConfig,
    oracles: &BTreeMap<String, PreparedOracle>,
) -> (Vec<RepositoryResult>, AuditPopulation) {
    let total = selected.len();
    let workers = config.jobs.max(1).min(total.max(1));
    if workers == 1 {
        let mut population = AuditPopulation::default();
        let repositories = selected
            .iter()
            .enumerate()
            .map(|(index, entry)| {
                let result = evaluate_repository(entry, config, oracles, &mut population);
                log_progress(index + 1, total, &result);
                result
            })
            .collect();
        return (repositories, population);
    }
    let next = AtomicUsize::new(0);
    let completed = AtomicUsize::new(0);
    let slots: Mutex<Vec<Option<(RepositoryResult, AuditPopulation)>>> =
        Mutex::new((0..total).map(|_| None).collect());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(entry) = selected.get(index) else {
                        break;
                    };
                    let mut local = AuditPopulation::default();
                    let result = evaluate_repository(entry, config, oracles, &mut local);
                    let done = completed.fetch_add(1, Ordering::Relaxed) + 1;
                    log_progress(done, total, &result);
                    if let Ok(mut guard) = slots.lock() {
                        guard[index] = Some((result, local));
                    }
                }
            });
        }
    });
    let mut population = AuditPopulation::default();
    let mut repositories = Vec::with_capacity(total);
    let finished = slots.into_inner().unwrap_or_default();
    for slot in finished.into_iter().flatten() {
        repositories.push(slot.0);
        population.absorb(slot.1);
    }
    (repositories, population)
}

fn log_progress(done: usize, total: usize, repository: &RepositoryResult) {
    let label = repository
        .panel
        .as_deref()
        .unwrap_or(repository.language.as_str());
    eprintln!(
        "[{done}/{total}] {} {} ({label}) {}",
        repository.result.label(),
        repository.name,
        repository.error.as_deref().unwrap_or_default()
    );
}

fn evaluate_repository(
    entry: &CorpusEntry,
    config: &EvaluationConfig,
    oracles: &BTreeMap<String, PreparedOracle>,
    population: &mut AuditPopulation,
) -> RepositoryResult {
    let mut repository = RepositoryResult::pending(entry);
    match measure_repository(&mut repository, entry, config, oracles, population) {
        Ok(()) => {
            let violations =
                ceiling_violations(&repository, &config.ceilings, config.require_oracles);
            if !violations.is_empty() {
                repository.error = Some(violations.join("; "));
            }
        }
        Err(error) => repository.error = Some(error.to_string()),
    }
    let succeeded = repository.error.is_none()
        && repository.exit_code == Some(0)
        && repository.oracle.meets_bar();
    repository.result = EvaluationResult::of(succeeded, repository.oracle.status);
    repository
}

fn measure_repository(
    result: &mut RepositoryResult,
    entry: &CorpusEntry,
    config: &EvaluationConfig,
    oracles: &BTreeMap<String, PreparedOracle>,
    population: &mut AuditPopulation,
) -> Result<(), EvaluationError> {
    let scratch = ScratchFolder::outside(
        &config.protected_repositories,
        config.scratch_root.as_deref(),
    )?;
    let checkout = clone_at_commit(&scratch, &entry.url, &entry.commit, config.download_retry)?;
    let _dialect_config = maybe_write_dialect_config(&checkout, entry)?;
    let check = measure_check(&config.codeint, &checkout, scratch.path(), config.runs)?;
    drop(_dialect_config);
    let lowered = lower_language_files(&checkout, &entry.language, entry.dialect.as_deref())?;
    let section = (!lowered.is_empty())
        .then(|| language_section(&check.report, &entry.language))
        .flatten()
        .ok_or_else(|| EvaluationError::MissingLanguage {
            repository: entry.name.clone(),
            language: entry.language.clone(),
        })?;
    record_check(result, &check, section);
    record_statement_parse(result, &entry.language, &lowered);
    result.oracle = oracle_report(
        &entry.language,
        oracles.get(&entry.language),
        &checkout,
        scratch.path(),
        &lowered,
    )?;
    if entry.panel.is_none() {
        record_audit_population(
            population,
            &entry.language,
            &entry.name,
            &entry.commit,
            &check.report,
            &lowered,
        );
    }
    Ok(())
}

fn record_audit_population(
    population: &mut AuditPopulation,
    language: &str,
    repository: &str,
    commit: &str,
    report: &Value,
    lowered: &[LoweredFile],
) {
    if let Some(section) = language_section(report, language) {
        population.add_repository(language, repository, commit, section, lowered);
    }
}

fn language_section<'report>(report: &'report Value, language: &str) -> Option<&'report Value> {
    if let Some(languages) = report["languages"].as_object() {
        languages.get(language)
    } else {
        Some(report)
    }
}

fn production_lines(section: &Value) -> Option<u64> {
    section["source_sets"]["production"]["source_lines"].as_u64()
}

pub(crate) const RANGE_METRICS: [&str; 5] = [
    "erosion",
    "cognitive_complexity",
    "verbosity",
    "duplication",
    "import_cycles",
];

pub(crate) fn metric_readings(production: &Value) -> BTreeMap<String, MetricReading> {
    RANGE_METRICS
        .iter()
        .filter_map(|key| {
            let metric = &production[*key];
            Some((
                (*key).to_owned(),
                MetricReading {
                    ratio: metric["ratio"].as_f64()?,
                    version: u32::try_from(metric["metric_version"].as_u64()?).ok()?,
                },
            ))
        })
        .collect()
}

fn framework_profiles(section: &Value) -> Vec<String> {
    section["framework_profiles"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|name| name.as_str().map(str::to_owned))
        .collect()
}

fn record_check(result: &mut RepositoryResult, check: &CheckMeasurement, section: &Value) {
    result.production_lines = production_lines(section).or(Some(0));
    result.measured_bucket = result
        .production_lines
        .and_then(SizeBucket::for_production_lines);
    result.skipped_files = Some(
        check.report["skipped"]
            .as_array()
            .map_or(0, |skipped| skipped.len() as u64),
    );
    result.metrics = metric_readings(&section["source_sets"]["production"]);
    result.framework_profiles = framework_profiles(section);
    result.exit_code = check.exit_code;
    result.wall_seconds = check.wall_seconds.clone();
    result.median_wall_seconds = median(&check.wall_seconds);
    result.peak_rss_bytes = check.peak_rss_bytes;
    result.production_lines_per_second = result
        .median_wall_seconds
        .filter(|seconds| *seconds > 0.0)
        .zip(result.production_lines)
        .map(|(seconds, lines)| lines as f64 / seconds);
}

fn oracle_report(
    language: &str,
    prepared: Option<&PreparedOracle>,
    checkout: &Path,
    scratch: &Path,
    lowered: &[LoweredFile],
) -> Result<OracleReport, EvaluationError> {
    match prepared {
        None => Ok(OracleReport::not_applicable()),
        Some(PreparedOracle::Unavailable(reason)) => Ok(OracleReport {
            status: OracleStatus::Skipped,
            reason: Some(reason.clone()),
            recall: None,
        }),
        Some(PreparedOracle::Ready(command)) => {
            let paths: Vec<&str> = lowered.iter().map(|file| file.path.as_str()).collect();
            let oracle_files = run_oracle(command, checkout, scratch, &paths)?;
            Ok(OracleReport {
                status: OracleStatus::Measured,
                reason: None,
                recall: Some(LanguageRecall::compare(
                    &oracle_files,
                    lowered,
                    &Fact::reported_by(language),
                )),
            })
        }
    }
}

fn language_status(prepared: Option<&PreparedOracle>) -> (OracleStatus, Option<String>) {
    match prepared {
        None => (OracleStatus::NotApplicable, None),
        Some(PreparedOracle::Unavailable(reason)) => (OracleStatus::Skipped, Some(reason.clone())),
        Some(PreparedOracle::Ready(_)) => (OracleStatus::Measured, None),
    }
}

fn summarize_languages(
    repositories: &[RepositoryResult],
    oracles: &BTreeMap<String, PreparedOracle>,
    fact_cases: &[FactCase],
    config: &EvaluationConfig,
) -> Vec<LanguageSummary> {
    let mut groups: BTreeMap<(&str, Option<&str>), Vec<&RepositoryResult>> = BTreeMap::new();
    for result in repositories {
        groups
            .entry((result.language.as_str(), result.dialect.as_deref()))
            .or_default()
            .push(result);
    }
    groups
        .into_iter()
        .filter_map(|((language, dialect), results)| {
            let cases: Vec<&FactCase> = fact_cases
                .iter()
                .filter(|case| case.language == language && case.dialect.as_deref() == dialect)
                .collect();
            summarize_language(&results, oracles.get(language), &cases, config)
        })
        .collect()
}

fn summarize_language(
    results: &[&RepositoryResult],
    prepared: Option<&PreparedOracle>,
    cases: &[&FactCase],
    config: &EvaluationConfig,
) -> Option<LanguageSummary> {
    let first = results.first()?;
    let (oracle_status, oracle_reason) = language_status(prepared);
    let compared: Vec<(&str, &LanguageRecall)> = results
        .iter()
        .filter_map(|result| Some((result.name.as_str(), result.oracle.recall.as_ref()?)))
        .collect();
    let mut recall: Option<LanguageRecall> = None;
    for (name, measured) in &compared {
        recall.get_or_insert_default().absorb(name, measured);
    }
    let case_folders = CaseFolders {
        protected_repositories: &config.protected_repositories,
        scratch_root: config.scratch_root.as_deref(),
    };
    let facts = score_facts(&LanguageEvidence {
        reported: &Fact::reported_by(&first.language),
        oracle_status,
        recall: recall.as_ref(),
        repositories: compared,
        cases: &run_cases(cases, ready_command(prepared), &case_folders),
    });
    let result = if results.iter().any(|repository| repository.result.failed()) {
        EvaluationResult::Fail
    } else {
        EvaluationResult::combined(facts.values().map(|score| score.result))
    };
    Some(LanguageSummary {
        language: first.language.clone(),
        dialect: first.dialect.clone(),
        repositories: results.len() as u64,
        oracle_status,
        oracle_reason,
        recall,
        facts,
        result,
    })
}

fn ready_command(prepared: Option<&PreparedOracle>) -> Option<&OracleCommand> {
    match prepared {
        Some(PreparedOracle::Ready(command)) => Some(command),
        Some(PreparedOracle::Unavailable(_)) | None => None,
    }
}

fn summarize_performance(repositories: &[RepositoryResult]) -> PerformanceSummary {
    let largest = repositories
        .iter()
        .filter(|result| result.production_lines.is_some())
        .max_by_key(|result| result.production_lines);
    let throughputs: Vec<f64> = repositories
        .iter()
        .filter_map(|result| result.production_lines_per_second)
        .collect();
    PerformanceSummary {
        largest_repository: largest.map(|result| result.name.clone()),
        largest_production_lines: largest.and_then(|result| result.production_lines),
        largest_median_wall_seconds: largest.and_then(|result| result.median_wall_seconds),
        largest_peak_rss_bytes: largest.and_then(|result| result.peak_rss_bytes),
        highest_peak_rss_bytes: repositories
            .iter()
            .filter_map(|result| result.peak_rss_bytes)
            .max(),
        median_production_lines_per_second: median(&throughputs),
    }
}

fn summarize_panels(repositories: &[RepositoryResult]) -> Vec<PanelSummary> {
    let mut groups: BTreeMap<(&str, Option<&str>), Vec<&RepositoryResult>> = BTreeMap::new();
    for result in repositories.iter().filter(|result| result.error.is_none()) {
        groups
            .entry((result.language.as_str(), result.panel.as_deref()))
            .or_default()
            .push(result);
    }
    groups
        .into_iter()
        .map(|((language, panel), results)| {
            let in_bucket = |bucket| {
                results
                    .iter()
                    .filter(|result| result.measured_bucket == Some(bucket))
                    .count() as u64
            };
            let metrics = RANGE_METRICS
                .iter()
                .filter_map(|key| {
                    let readings: Vec<&MetricReading> = results
                        .iter()
                        .filter_map(|result| result.metrics.get(*key))
                        .collect();
                    let ratios: Vec<f64> = readings.iter().map(|reading| reading.ratio).collect();
                    Some((
                        (*key).to_owned(),
                        PanelMetric {
                            version: readings.first()?.version,
                            distribution: Distribution::of(&ratios)?,
                        },
                    ))
                })
                .collect();
            PanelSummary {
                language: language.to_owned(),
                panel: panel.map(str::to_owned),
                repositories: results.len() as u64,
                small: in_bucket(SizeBucket::Small),
                medium: in_bucket(SizeBucket::Medium),
                large: in_bucket(SizeBucket::Large),
                calibration: None,
                metrics,
            }
        })
        .collect()
}

fn snapshot(
    config: &EvaluationConfig,
    url: &str,
    commit: &str,
) -> Result<CaseSnapshot, EvaluationError> {
    let scratch = ScratchFolder::outside(
        &config.protected_repositories,
        config.scratch_root.as_deref(),
    )?;
    let checkout = clone_at_commit(&scratch, url, commit, config.download_retry)?;
    let check = measure_check(&config.codeint, &checkout, scratch.path(), 1)?;
    let production = &check.report["source_sets"]["production"];
    Ok(CaseSnapshot {
        commit: commit.to_owned(),
        production_lines: production["source_lines"].as_u64(),
        metrics: metric_readings(production),
    })
}

fn measure_case_studies(studies: &[CaseStudy], config: &EvaluationConfig) -> Vec<CaseStudyResult> {
    studies
        .iter()
        .map(|study| {
            let before = snapshot(config, &study.url, &study.before);
            let after = snapshot(config, &study.url, &study.after);
            let error = [&before, &after]
                .into_iter()
                .filter_map(|outcome| outcome.as_ref().err())
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ");
            CaseStudyResult {
                name: study.name.clone(),
                url: study.url.clone(),
                change: study.change.clone(),
                before: before.ok(),
                after: after.ok(),
                error: (!error.is_empty()).then_some(error),
            }
        })
        .collect()
}

fn maybe_write_dialect_config(
    checkout: &Path,
    entry: &CorpusEntry,
) -> Result<Option<TemporaryDialectConfig>, EvaluationError> {
    entry
        .dialect
        .as_deref()
        .map(|dialect| TemporaryDialectConfig::write(checkout, &entry.language, dialect))
        .transpose()
}

fn record_statement_parse(result: &mut RepositoryResult, language: &str, lowered: &[LoweredFile]) {
    if language == "sql" {
        result.statement_parse = Some(summarize_statement_parse(lowered));
    }
}

const EXISTING_CONFIG_PATHS: [&str; 10] = [
    "codeint.json",
    "codeint.jsonc",
    "codeint.toml",
    "codeint.yaml",
    "codeint.yml",
    ".codeint/config.json",
    ".codeint/config.jsonc",
    ".codeint/config.toml",
    ".codeint/config.yaml",
    ".codeint/config.yml",
];

struct TemporaryDialectConfig {
    path: PathBuf,
}

impl TemporaryDialectConfig {
    fn write(
        checkout: &Path,
        language: &str,
        dialect: &str,
    ) -> Result<TemporaryDialectConfig, EvaluationError> {
        for existing in EXISTING_CONFIG_PATHS {
            let candidate = checkout.join(existing);
            if std::fs::symlink_metadata(&candidate).is_ok() {
                return Err(EvaluationError::Command {
                    command: format!(
                        "write temporary dialect configuration for {language}:{dialect}"
                    ),
                    detail: format!("checkout already contains {existing}"),
                });
            }
        }
        let extensions = built_in_language_plugin(language)
            .map(|named| named.plugin.extensions())
            .unwrap_or_default();
        let include: Vec<String> = extensions
            .into_iter()
            .map(|extension| format!("**/*.{extension}"))
            .collect();
        let payload = json!({
            "dialects": {
                language: [{
                    "dialect": dialect,
                    "include": include
                }]
            }
        });
        let path = checkout.join("codeint.json");
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(io_error(&path))?;
        file.write_all(payload.to_string().as_bytes())
            .map_err(io_error(&path))?;
        Ok(TemporaryDialectConfig { path })
    }
}

impl Drop for TemporaryDialectConfig {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn write_outputs(output_dir: &Path, summary: &EvaluationSummary) -> Result<(), EvaluationError> {
    std::fs::create_dir_all(output_dir).map_err(io_error(output_dir))?;
    let json_path = output_dir.join(SUMMARY_FILE);
    let mut json = serde_json::to_string_pretty(summary)?;
    json.push('\n');
    std::fs::write(&json_path, json).map_err(io_error(&json_path))?;
    let markdown_path = output_dir.join(MARKDOWN_FILE);
    std::fs::write(&markdown_path, render_markdown(summary)).map_err(io_error(&markdown_path))
}

#[cfg(test)]
mod tests;
