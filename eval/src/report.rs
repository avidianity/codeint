use std::collections::BTreeSet;
use std::fmt::Write as _;

use crate::audit::AuditCategory;
use crate::corpus::SizeBucket;
use crate::fact_score::{CaseTally, FactScore};
use crate::recall::{LanguageRecall, RecallCount};
use crate::result::OracleStatus;
use crate::review::AuditReview;
use crate::summary::{
    CaseSnapshot, CaseStudyResult, EvaluationSummary, LanguageSummary, PanelSummary,
    RepositoryResult,
};

const MEBIBYTE: f64 = 1024.0 * 1024.0;
const GIBIBYTE: f64 = 1024.0 * MEBIBYTE;

fn or_dash<T: ToString>(value: Option<T>) -> String {
    value.map_or_else(|| "-".to_owned(), |value| value.to_string())
}

fn mebibytes(bytes: Option<u64>) -> String {
    or_dash(bytes.map(|bytes| format!("{:.1} MiB", bytes as f64 / MEBIBYTE)))
}

fn seconds(value: Option<f64>) -> String {
    or_dash(value.map(|seconds| format!("{seconds:.3} s")))
}

fn format_percent(matched: u64, denominator: u64) -> String {
    let hundredths = if denominator == 0 {
        10_000
    } else {
        u128::from(matched) * 10_000 / u128::from(denominator)
    };
    format!(
        "{}.{:02}% ({}/{})",
        hundredths / 100,
        hundredths % 100,
        matched,
        denominator
    )
}

fn recall_percent(count: &RecallCount) -> String {
    if count.total == 0 {
        return "-".to_owned();
    }
    format_percent(count.matched, count.total)
}

fn precision_percent(count: &RecallCount) -> String {
    if count.actual == 0 {
        return "-".to_owned();
    }
    format_percent(count.matched, count.actual)
}

fn bucket_label(bucket: SizeBucket) -> String {
    format!("{bucket:?}").to_lowercase()
}

fn short_commit(commit: &str) -> &str {
    commit.get(..12).unwrap_or(commit)
}

pub(crate) fn render_markdown(summary: &EvaluationSummary) -> String {
    let mut out = String::new();
    write_header(&mut out, summary);
    write_panels(&mut out, summary);
    write_recall(&mut out, summary);
    write_statement_parse(&mut out, &summary.repositories);
    write_performance(&mut out, summary);
    write_case_studies(&mut out, &summary.case_studies);
    write_repositories(&mut out, &summary.repositories);
    write_audit(&mut out, summary);
    out
}

fn format_binary_label(summary: &EvaluationSummary) -> String {
    match &summary.binary_commit {
        Some(commit) => format!("`{}` (commit `{}`)", summary.codeint_version, commit),
        None => format!("`{}`", summary.codeint_version),
    }
}

fn format_metric_versions(summary: &EvaluationSummary) -> String {
    METRIC_TITLES
        .iter()
        .filter(|(key, _)| !summary.metric_calibrations.contains_key(*key))
        .filter_map(|(key, title)| {
            summary
                .metric_versions
                .get(*key)
                .map(|version| format!("{title} v{version}"))
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn write_header(out: &mut String, summary: &EvaluationSummary) {
    let machine = &summary.machine;
    let _ = writeln!(out, "# codeint Evaluation\n");
    let result_scope = if summary.metric_calibrations.is_empty() {
        "Result"
    } else {
        "Original evaluation result"
    };
    let _ = writeln!(out, "{result_scope}: {}.", summary.result.label());
    let _ = writeln!(out, "Corpus measured on {}.", summary.measured_on);
    let _ = writeln!(out, "Binary: {}.", format_binary_label(summary));
    if let Some(dataset) = &summary.dataset {
        let entries = summary.repositories.len();
        let unique = summary
            .repositories
            .iter()
            .map(|repo| repo.url.as_str())
            .collect::<BTreeSet<_>>()
            .len();
        let _ = writeln!(
            out,
            "Manifest: `{dataset}` ({entries} panel entries across {unique} unique repositories)."
        );
        if dataset == "eval/panels.json" {
            let _ = writeln!(
                out,
                "CI corpus workflow `.github/workflows/corpus-eval.yml` validates the separate 55-repository `eval/corpus.json` manifest (5 per covered built-in Language plugin) and does not run `eval/panels.json`."
            );
        }
    }
    let _ = writeln!(out);
    let _ = writeln!(out, "## Machine profile\n");
    let _ = writeln!(
        out,
        "- Operating system: {} on {}",
        machine.os, machine.arch
    );
    let _ = writeln!(out, "- CPU: {}", or_dash(machine.cpu_model.as_deref()));
    let _ = writeln!(out, "- Logical CPUs: {}", machine.logical_cpus);
    let memory = machine
        .memory_bytes
        .map(|bytes| format!("{:.1} GiB", bytes as f64 / GIBIBYTE));
    let _ = writeln!(out, "- Memory: {}", or_dash(memory));
    let _ = writeln!(
        out,
        "- Runs per repository: {}\n",
        summary.runs_per_repository
    );
}

const METRIC_TITLES: [(&str, &str); 5] = [
    ("erosion", "Erosion"),
    ("cognitive_complexity", "Cognitive complexity"),
    ("verbosity", "Verbosity"),
    ("duplication", "Duplication"),
    ("import_cycles", "Import cycles"),
];

fn panel_title(panel: &PanelSummary) -> String {
    match &panel.panel {
        Some(name) => format!("{} ({name} Framework profile)", panel.language),
        None => panel.language.clone(),
    }
}

fn write_panels(out: &mut String, summary: &EvaluationSummary) {
    let panels = &summary.panels;
    if panels.is_empty() {
        return;
    }
    let _ = writeln!(out, "## Reference range panels\n");
    let _ = writeln!(
        out,
        "Each Reference range is the 10th to 90th percentile (linear interpolation) of the Production Source set ratios across the panel.\nThe standard deviation is the population standard deviation."
    );
    let dataset = summary.dataset.as_deref().unwrap_or("eval/panels.json");
    let versions = format_metric_versions(summary);
    if !versions.is_empty() {
        let _ = writeln!(
            out,
            "Calibration provenance: measured on {} with {} on `{dataset}` ({versions}).",
            summary.measured_on,
            format_binary_label(summary)
        );
    }
    for (key, title) in METRIC_TITLES {
        if let Some(calibration) = summary.metric_calibrations.get(key)
            && let Some(version) = summary.metric_versions.get(key)
        {
            let _ = writeln!(
                out,
                "{title} v{version} calibration: measured on {} with `{}` (commit `{}`) on `{dataset}`.",
                calibration.measured_on, calibration.codeint_version, calibration.binary_commit
            );
            if let Some(note) = &calibration.note {
                let _ = writeln!(out, "{note}");
            }
        }
    }
    let _ = writeln!(out);
    for panel in panels {
        write_panel_section(out, panel, dataset);
    }
}

fn write_panel_section(out: &mut String, panel: &PanelSummary, dataset: &str) {
    let title = panel_title(panel);
    let _ = writeln!(
        out,
        "### {title}\n\n{} repositories: {} Small, {} Medium, {} Large.",
        panel.repositories, panel.small, panel.medium, panel.large
    );
    if let Some(calibration) = &panel.calibration {
        let _ = writeln!(
            out,
            "{title} calibration: measured on {} with `{}` (commit `{}`) on `{dataset}`.",
            calibration.measured_on, calibration.codeint_version, calibration.binary_commit
        );
        if let Some(note) = &calibration.note {
            let _ = writeln!(out, "{note}");
        }
    }
    out.push('\n');
    let _ = writeln!(
        out,
        "| Metric | Version | Mean | Median | Standard deviation | 10th percentile | 90th percentile | Lowest | Highest |"
    );
    let _ = writeln!(
        out,
        "| --- | --- | --- | --- | --- | --- | --- | --- | --- |"
    );
    for (key, title) in METRIC_TITLES {
        let Some(metric) = panel.metrics.get(key) else {
            continue;
        };
        let d = &metric.distribution;
        let _ = writeln!(
            out,
            "| {title} | {} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} |",
            metric.version,
            d.mean,
            d.median,
            d.standard_deviation,
            d.p10,
            d.p90,
            d.lowest,
            d.highest
        );
    }
    out.push('\n');
}

fn ratio_cell(snapshot: &CaseSnapshot, key: &str) -> String {
    or_dash(
        snapshot
            .metrics
            .get(key)
            .map(|reading| format!("{:.4}", reading.ratio)),
    )
}

fn write_case_studies(out: &mut String, studies: &[CaseStudyResult]) {
    if studies.is_empty() {
        return;
    }
    let _ = writeln!(out, "## Before-after case studies\n");
    let _ = writeln!(
        out,
        "Each study measures the Production Source set at two pinned commits with the binary above.\nThe report holds commit references and Metric ratios only, never source excerpts.\n"
    );
    for study in studies {
        let _ = writeln!(
            out,
            "### {}\n\n{}\n\nRepository: <{}>\n",
            study.name, study.change, study.url
        );
        if let Some(error) = &study.error {
            let _ = writeln!(out, "FAIL: {}\n", error.replace('\n', " "));
        }
        let (Some(before), Some(after)) = (&study.before, &study.after) else {
            continue;
        };
        let _ = writeln!(
            out,
            "Before: `{}`; after: `{}`.\n",
            before.commit, after.commit
        );
        let _ = writeln!(out, "| Metric | Before | After |");
        let _ = writeln!(out, "| --- | --- | --- |");
        let _ = writeln!(
            out,
            "| Production lines | {} | {} |",
            or_dash(before.production_lines),
            or_dash(after.production_lines)
        );
        for (key, title) in METRIC_TITLES {
            let _ = writeln!(
                out,
                "| {title} | {} | {} |",
                ratio_cell(before, key),
                ratio_cell(after, key)
            );
        }
        out.push('\n');
    }
}

fn file_cells(recall: Option<&LanguageRecall>) -> String {
    recall.map_or_else(
        || "- | - | -".to_owned(),
        |recall| {
            format!(
                "{} | {} | {}",
                recall.oracle_unparsable_files.len(),
                recall.unexpected_unparsable_files.len(),
                recall.unmeasured_files.len()
            )
        },
    )
}

fn count_cells(count: Option<&RecallCount>) -> String {
    count.map_or_else(
        || "- | - | -".to_owned(),
        |count| {
            format!(
                "{} | {} | {}",
                recall_percent(count),
                precision_percent(count),
                count.total
            )
        },
    )
}

fn case_cell(cases: CaseTally) -> String {
    if cases.total == 0 {
        return "-".to_owned();
    }
    format!("{} of {} pass", cases.passed, cases.total)
}

fn fact_result(score: &FactScore) -> String {
    match &score.reason {
        Some(reason) => format!("{}: {}", score.result.label(), table_text(reason)),
        None => score.result.label().to_owned(),
    }
}

fn table_text(text: &str) -> String {
    text.replace('\n', " ").replace('|', "\\|")
}

fn oracle_label(language: &LanguageSummary) -> String {
    match language.oracle_status {
        OracleStatus::Measured => "measured".to_owned(),
        OracleStatus::NotApplicable => "no oracle".to_owned(),
        OracleStatus::Skipped => format!("skipped: {}", or_dash(language.oracle_reason.as_deref())),
    }
}

fn write_recall(out: &mut String, summary: &EvaluationSummary) {
    let _ = writeln!(out, "## Native-parser recall and precision\n");
    let _ = writeln!(
        out,
        "A language fails when one of its facts fails, or when codeint cannot parse a file that the Oracle parses.\nA file that the Oracle parses and codeint did not measure counts as a miss on every fact in it.\n"
    );
    let _ = writeln!(
        out,
        "| Language | Oracle | Oracle-unparsable files | Unexpected unparsable files | Unmeasured files | Result |"
    );
    let _ = writeln!(out, "| --- | --- | --- | --- | --- | --- |");
    for language in &summary.languages {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} |",
            language.title(),
            oracle_label(language),
            file_cells(language.recall.as_ref()),
            language.result.label()
        );
    }
    out.push('\n');
    write_facts(out, summary);
    write_unmeasured(out, &summary.languages);
}

fn write_facts(out: &mut String, summary: &EvaluationSummary) {
    let _ = writeln!(out, "### Facts\n");
    let _ = writeln!(
        out,
        "Each fact has its own bar in every repository: {:.0}% found and {:.0}% correct.\nFound is the share of the Oracle's examples that codeint also reports, and correct is the share of codeint's reports that the Oracle confirms.\nA fact with no example in the pinned repositories passes only through its hand-written cases.\n",
        summary.recall_bar * 100.0,
        summary.precision_bar * 100.0
    );
    let _ = writeln!(
        out,
        "| Language | Fact | Found | Correct | Examples | Hand-written cases | Result |"
    );
    let _ = writeln!(out, "| --- | --- | --- | --- | --- | --- | --- |");
    for language in &summary.languages {
        for (fact, score) in &language.facts {
            let count = language
                .recall
                .as_ref()
                .and_then(|recall| recall.facts.get(fact));
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} | {} |",
                language.title(),
                fact.title(),
                count_cells(count),
                case_cell(score.cases),
                fact_result(score)
            );
        }
    }
    out.push('\n');
}

fn write_unmeasured(out: &mut String, languages: &[LanguageSummary]) {
    for language in languages {
        let Some(recall) = language
            .recall
            .as_ref()
            .filter(|recall| !recall.unmeasured_files.is_empty())
        else {
            continue;
        };
        let _ = writeln!(
            out,
            "Files the {} oracle parses and codeint did not measure count as recall misses:\n",
            language.title()
        );
        for path in &recall.unmeasured_files {
            let _ = writeln!(out, "- `{path}`");
        }
        out.push('\n');
    }
}

fn write_statement_parse(out: &mut String, repositories: &[RepositoryResult]) {
    let entries: Vec<_> = repositories
        .iter()
        .filter_map(|result| Some((result, result.statement_parse?)))
        .collect();
    if entries.is_empty() {
        return;
    }
    let _ = writeln!(out, "## Statement parse coverage\n");
    let _ = writeln!(
        out,
        "| Repository | Dialect | Measured files | Unparsable files | Statements | Parsed | Rejected | Parse rate |"
    );
    let _ = writeln!(out, "| --- | --- | --- | --- | --- | --- | --- | --- |");
    for (result, parse) in entries {
        let dialect = result.dialect.as_deref().unwrap_or("generic");
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} | {} | {} |",
            result.name,
            dialect,
            parse.measured_files,
            parse.unparsable_files,
            parse.total_statements,
            parse.parsed_statements,
            parse.rejected_statements,
            format_percent(parse.parsed_statements, parse.total_statements),
        );
    }
    out.push('\n');
}

fn write_performance(out: &mut String, summary: &EvaluationSummary) {
    let _ = writeln!(out, "## Speed and memory\n");
    let _ = writeln!(
        out,
        "| Repository | Language | Declared bucket | Measured bucket | Production lines | Median wall time | Peak RSS | Production lines per second |"
    );
    let _ = writeln!(out, "| --- | --- | --- | --- | --- | --- | --- | --- |");
    for result in &summary.repositories {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} | {} | {} |",
            result.name,
            result.language,
            bucket_label(result.declared_bucket),
            or_dash(result.measured_bucket.map(bucket_label)),
            or_dash(result.production_lines),
            seconds(result.median_wall_seconds),
            mebibytes(result.peak_rss_bytes),
            or_dash(
                result
                    .production_lines_per_second
                    .map(|rate| format!("{rate:.0}"))
            )
        );
    }
    let performance = &summary.performance;
    let _ = writeln!(
        out,
        "\nLargest repository: {} with {} Production lines, {} median wall time, and {} peak RSS.\n",
        or_dash(performance.largest_repository.as_deref()),
        or_dash(performance.largest_production_lines),
        seconds(performance.largest_median_wall_seconds),
        mebibytes(performance.largest_peak_rss_bytes)
    );
}

fn repository_outcome(repository: &RepositoryResult) -> String {
    match &repository.error {
        Some(error) => format!("FAIL: {}", error.replace('|', "/").replace('\n', " ")),
        None => format!(
            "{} (exit code {})",
            repository.result.label(),
            or_dash(repository.exit_code)
        ),
    }
}

fn write_repositories(out: &mut String, repositories: &[RepositoryResult]) {
    let _ = writeln!(out, "## Repositories\n");
    let _ = writeln!(out, "| Repository | Commit | Result |");
    let _ = writeln!(out, "| --- | --- | --- |");
    for result in repositories {
        let _ = writeln!(
            out,
            "| [{}]({}) | `{}` | {} |",
            result.name,
            result.url,
            short_commit(&result.commit),
            repository_outcome(result)
        );
    }
    out.push('\n');
}

fn category_title(category: AuditCategory) -> &'static str {
    match category {
        AuditCategory::SourceSets => "Source sets",
        AuditCategory::FlaggedLines => "Flagged lines",
        AuditCategory::OrphanFiles => "Orphan files",
    }
}

fn write_audit_review(out: &mut String, review: Option<&AuditReview>) {
    let Some(review) = review else {
        return;
    };
    let _ = writeln!(
        out,
        "\nReviewer: {}. These are agent-reviewed false positive rates; a person can recheck every verdict in the verdicts file.\n",
        review.reviewer
    );
    let _ = writeln!(
        out,
        "| Category | Sampled | Reviewed | False positives | False positive rate |"
    );
    let _ = writeln!(out, "| --- | --- | --- | --- | --- |");
    for category in &review.categories {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {:.2}% |",
            category_title(category.category),
            category.sampled,
            category.reviewed,
            category.false_positives,
            category.false_positive_percent
        );
    }
}

fn write_audit(out: &mut String, summary: &EvaluationSummary) {
    let _ = writeln!(out, "## Audit sample\n");
    let _ = writeln!(
        out,
        "Each sample is deterministically stratified across participating languages and repositories with a per-repository cap, using a seed derived from the pinned commits."
    );
    write_audit_review(out, summary.audit_review.as_ref());
    for sample in &summary.audit {
        let _ = writeln!(
            out,
            "\n### {}\n\nSeed `{}`; {} of {} Findings.",
            category_title(sample.category),
            sample.seed,
            sample.items.len(),
            sample.population
        );
        if !sample.items.is_empty() {
            out.push('\n');
        }
        for item in &sample.items {
            let _ = writeln!(out, "- `{item}`");
        }
    }
}

#[cfg(test)]
mod tests;
