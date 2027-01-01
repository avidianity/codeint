use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use codeint_eval::{AuditCategory, EvaluationSummary, PanelSummary, load_corpus};
use codeint_plugin_host::built_in_language_plugins;

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("eval crate lives inside workspace root")
        .to_path_buf()
}

fn load_published_summary() -> EvaluationSummary {
    let path = workspace_root().join("docs/evaluation-summary.json");
    let text = fs::read_to_string(&path).expect("read docs/evaluation-summary.json");
    serde_json::from_str(&text).expect("parse docs/evaluation-summary.json")
}

fn audited_version_tag(summary: &EvaluationSummary) -> String {
    if let Some(commit) = &summary.binary_commit {
        return commit.clone();
    }
    let version = summary
        .codeint_version
        .strip_prefix("codeint ")
        .unwrap_or(&summary.codeint_version);
    format!("v{version}")
}

#[test]
fn verbosity_docs_qualify_accuracy_claims_against_published_audit() {
    let summary = load_published_summary();
    let review = summary
        .audit_review
        .as_ref()
        .expect("published summary includes audit_review");
    let flagged_lines = review
        .categories
        .iter()
        .find(|category| category.category == AuditCategory::FlaggedLines)
        .expect("audit_review includes flagged_lines");

    if flagged_lines.false_positives > 0 {
        for relative in [
            "README.md",
            "docs/guide/philosophy-and-architecture.md",
            "docs/guide/go.md",
        ] {
            let content = fs::read_to_string(workspace_root().join(relative))
                .unwrap_or_else(|error| panic!("read {relative}: {error}"));
            let lower = content.to_ascii_lowercase();
            assert!(
                !lower.contains("zero-false-positive") && !lower.contains("zero false positive"),
                "{relative} makes an unqualified zero-false-positive claim, but docs/evaluation-summary.json records {} false positives in {} reviewed Flagged lines",
                flagged_lines.false_positives,
                flagged_lines.reviewed,
            );
        }
    }

    let readme = fs::read_to_string(workspace_root().join("README.md")).expect("read README.md");
    let version_tag = audited_version_tag(&summary);
    let expected_counts = format!(
        "{} false positives in {} reviewed Flagged lines",
        flagged_lines.false_positives, flagged_lines.reviewed
    );
    assert!(
        readme.contains(&expected_counts),
        "README.md must cite `{expected_counts}` from docs/evaluation-summary.json"
    );
    assert!(
        readme.contains(&version_tag),
        "README.md must name the audited version `{version_tag}` alongside the Verbosity accuracy note"
    );
    assert!(
        readme.contains("./docs/evaluation.md#audit-sample"),
        "README.md must link to `./docs/evaluation.md#audit-sample` alongside the Verbosity accuracy note"
    );
}

#[test]
fn corpus_and_calibration_docs_match_manifests_and_workflow() {
    let root = workspace_root();
    let corpus = load_corpus(&root.join("eval/corpus.json")).expect("load eval/corpus.json");
    let panels = load_corpus(&root.join("eval/panels.json")).expect("load eval/panels.json");

    let corpus_count = corpus.repositories.len();
    let panel_entries = panels.repositories.len();
    let panel_unique_urls: BTreeSet<&str> = panels
        .repositories
        .iter()
        .map(|entry| entry.url.as_str())
        .collect();
    let unique_count = panel_unique_urls.len();

    let workflow = fs::read_to_string(root.join(".github/workflows/corpus-eval.yml"))
        .expect("read .github/workflows/corpus-eval.yml");
    assert!(
        workflow.contains("eval/corpus.json"),
        ".github/workflows/corpus-eval.yml must read eval/corpus.json"
    );
    assert!(
        !workflow.contains("eval/panels.json"),
        ".github/workflows/corpus-eval.yml unexpectedly references eval/panels.json"
    );

    let entries_text = format!("{panel_entries} panel entries");
    let unique_text = format!("{unique_count} unique repositories");
    let corpus_count_text = format!("{corpus_count}");
    let conflated = format!("{panel_entries}-repository");

    for relative in [
        "README.md",
        "llms.txt",
        "eval/HOW-TO.md",
        "docs/evaluation.md",
    ] {
        let content = fs::read_to_string(root.join(relative))
            .unwrap_or_else(|error| panic!("read {relative}: {error}"));
        assert!(
            !content.contains(&conflated),
            "{relative} conflates {panel_entries} panel entries with unique repositories (`{conflated}`)"
        );
        assert!(
            content.contains("eval/panels.json"),
            "{relative} must name `eval/panels.json` for calibration results"
        );
        assert!(
            content.contains(&entries_text) && content.contains(&unique_text),
            "{relative} must distinguish `{entries_text}` from `{unique_text}`"
        );
        assert!(
            content.contains("eval/corpus.json") && content.contains(&corpus_count_text),
            "{relative} must name `eval/corpus.json` and its count `{corpus_count_text}`"
        );
        assert!(
            content.contains("corpus-eval"),
            "{relative} must identify the `corpus-eval` CI workflow"
        );
    }
}

fn round3(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

fn format_percent_range(low: f64, high: f64) -> String {
    format!(
        "{:.1}% to {:.1}%",
        round3(low) * 100.0,
        round3(high) * 100.0
    )
}

fn parse_table_row(line: &str) -> Option<(String, Vec<String>)> {
    if !line.starts_with('|') {
        return None;
    }
    let cells: Vec<String> = line
        .trim()
        .trim_matches('|')
        .split('|')
        .map(|cell| cell.trim().to_owned())
        .collect();
    let is_data_row = cells.len() >= 6
        && cells[0] != "Language"
        && !cells[0].chars().all(|ch| ch == '-' || ch == ' ');
    is_data_row.then(|| (cells[0].clone(), cells[1..6].to_vec()))
}

fn parse_reference_range_table(markdown: &str) -> BTreeMap<String, Vec<String>> {
    let mut rows = BTreeMap::new();
    let mut in_section = false;
    for line in markdown.lines() {
        if line.starts_with("## Calibrated Reference ranges") {
            in_section = true;
            continue;
        }
        if in_section && line.starts_with("## ") {
            break;
        }
        if in_section && let Some((label, cells)) = parse_table_row(line) {
            rows.insert(label, cells);
        }
    }
    rows
}

const PANEL_ROW_LABELS: &[(&str, Option<&str>, &str)] = &[
    ("typescript-javascript", None, "TypeScript / JavaScript"),
    (
        "typescript-javascript",
        Some("react"),
        "React (`.jsx` / `.tsx`)",
    ),
    ("typescript-javascript", Some("vue2"), "Vue 2 (`.vue`)"),
    ("typescript-javascript", Some("vue3"), "Vue 3 (`.vue`)"),
    ("rust", None, "Rust"),
    ("php", None, "PHP"),
    ("dart", None, "Dart"),
    ("python", None, "Python"),
    ("go", None, "Go"),
    ("sql", None, "SQL"),
    ("shell", None, "Shell"),
    ("csharp", None, "C#"),
    ("powershell", None, "PowerShell"),
];

fn panel_row_label(panel: &PanelSummary) -> &'static str {
    PANEL_ROW_LABELS
        .iter()
        .find(|(language, profile, _)| {
            *language == panel.language.as_str() && *profile == panel.panel.as_deref()
        })
        .map(|(_, _, label)| *label)
        .unwrap_or_else(|| {
            panic!(
                "unmapped calibration panel: {:?}",
                (&panel.language, &panel.panel)
            )
        })
}

fn assert_panel_metric_versions(
    summary: &EvaluationSummary,
) -> BTreeMap<(String, Option<String>), &PanelSummary> {
    let mut panel_by_key = BTreeMap::new();
    for panel in &summary.panels {
        for (metric, data) in &panel.metrics {
            assert_eq!(
                summary.metric_versions.get(metric).copied(),
                Some(data.version),
                "panel ({}, {:?}) metric `{metric}` version {} disagrees with top-level metric_versions",
                panel.language,
                panel.panel,
                data.version
            );
        }
        panel_by_key.insert((panel.language.clone(), panel.panel.clone()), panel);
    }
    panel_by_key
}

fn assert_built_in_ranges_match_summary(
    summary: &EvaluationSummary,
    panel_by_key: &BTreeMap<(String, Option<String>), &PanelSummary>,
    dataset: &str,
    binary_token: &str,
) {
    for entry in built_in_language_plugins() {
        let ranges = entry
            .plugin
            .reference_ranges()
            .unwrap_or_else(|error| panic!("load `{}` reference ranges: {error}", entry.name));
        let range_list: Vec<_> = ranges.iter().collect();
        let Some(panel) = panel_by_key.get(&(entry.name.to_owned(), None)) else {
            assert!(
                range_list.is_empty(),
                "built-in `{}` publishes Reference ranges without a calibrated base panel in docs/evaluation-summary.json",
                entry.name
            );
            continue;
        };
        assert_eq!(
            range_list.len(),
            panel.metrics.len(),
            "built-in `{}` range count differs from docs/evaluation-summary.json",
            entry.name
        );
        for range in range_list {
            let panel_metric = panel.metrics.get(&range.metric).unwrap_or_else(|| {
                panic!(
                    "built-in `{}` range `{}` missing from docs/evaluation-summary.json",
                    entry.name, range.metric
                )
            });
            assert_eq!(
                range.metric_version, panel_metric.version,
                "built-in `{}` range `{}` metric_version {} disagrees with docs/evaluation-summary.json {}",
                entry.name, range.metric, range.metric_version, panel_metric.version
            );
            let expected_low = round3(panel_metric.distribution.p10);
            let expected_high = round3(panel_metric.distribution.p90);
            assert_eq!(
                (range.low, range.high),
                (expected_low, expected_high),
                "built-in `{}` range `{}` ({}, {}) disagrees with docs/evaluation-summary.json ({}, {})",
                entry.name,
                range.metric,
                range.low,
                range.high,
                expected_low,
                expected_high
            );
            let (measured_on, binary_token) = if let Some(calibration) = &panel.calibration {
                (
                    calibration.measured_on.as_str(),
                    calibration.binary_commit.as_str(),
                )
            } else {
                summary.metric_calibrations.get(&range.metric).map_or(
                    (summary.measured_on.as_str(), binary_token),
                    |calibration| {
                        (
                            calibration.measured_on.as_str(),
                            calibration.binary_commit.as_str(),
                        )
                    },
                )
            };
            assert!(
                range.source.contains(dataset)
                    && range.source.contains(measured_on)
                    && range.source.contains(binary_token),
                "built-in `{}` range `{}` source `{}` must include dataset `{dataset}`, date `{}`, and binary `{binary_token}`",
                entry.name,
                range.metric,
                range.source,
                measured_on
            );
        }
    }
}

fn assert_published_table_matches_summary(
    relative: &str,
    content: &str,
    summary: &EvaluationSummary,
) {
    let table = parse_reference_range_table(content);
    let metric_order = [
        "erosion",
        "cognitive_complexity",
        "duplication",
        "verbosity",
        "import_cycles",
    ];
    for panel in &summary.panels {
        let label = panel_row_label(panel);
        let cells = table
            .get(label)
            .unwrap_or_else(|| panic!("{relative} missing Reference range row `{label}`"));
        for (index, key) in metric_order.iter().enumerate() {
            let expected = match panel.metrics.get(*key) {
                Some(metric) => {
                    format_percent_range(metric.distribution.p10, metric.distribution.p90)
                }
                None => "N/A".to_owned(),
            };
            assert_eq!(
                cells[index], expected,
                "{relative} row `{label}` column `{key}` is `{}` but docs/evaluation-summary.json gives `{expected}`",
                cells[index]
            );
        }
    }
}

fn assert_published_calibration_provenance(
    report: &str,
    summary: &EvaluationSummary,
    dataset: &str,
    binary_token: &str,
) {
    if summary.metric_versions.len() > summary.metric_calibrations.len() {
        assert!(
            report.lines().any(|line| {
                line.starts_with("Calibration provenance:")
                    && line.contains(&summary.measured_on)
                    && line.contains(binary_token)
                    && line.contains(dataset)
            }),
            "docs/evaluation.md must record the original calibration provenance"
        );
    }
    for (key, calibration) in &summary.metric_calibrations {
        let version = summary.metric_versions[key];
        let heading = format!("{} v{version} calibration:", key.replace('_', " "));
        assert!(
            report.lines().any(|line| {
                line.to_ascii_lowercase().starts_with(&heading)
                    && line.contains(&calibration.measured_on)
                    && line.contains(&calibration.codeint_version)
                    && line.contains(&calibration.binary_commit)
                    && line.contains(dataset)
            }),
            "docs/evaluation.md must record the calibration provenance for {key} v{version}"
        );
    }
    for panel in &summary.panels {
        let Some(calibration) = &panel.calibration else {
            continue;
        };
        let heading = match &panel.panel {
            Some(name) => format!("{} ({name} Framework profile) calibration:", panel.language),
            None => format!("{} calibration:", panel.language),
        };
        assert!(
            report.lines().any(|line| {
                line.starts_with(&heading)
                    && line.contains(&calibration.measured_on)
                    && line.contains(&calibration.codeint_version)
                    && line.contains(&calibration.binary_commit)
                    && line.contains(dataset)
            }),
            "docs/evaluation.md must record the calibration provenance for panel {}",
            panel.language
        );
    }
}

#[test]
fn reference_ranges_and_published_tables_match_summary_provenance() {
    let root = workspace_root();
    let summary = load_published_summary();
    let dataset = summary
        .dataset
        .as_deref()
        .expect("docs/evaluation-summary.json must record calibration `dataset` provenance");
    assert_eq!(dataset, "eval/panels.json");
    assert!(
        !summary.measured_on.is_empty(),
        "docs/evaluation-summary.json must record non-empty `measured_on`"
    );
    assert!(
        !summary.metric_versions.is_empty(),
        "docs/evaluation-summary.json must record top-level `metric_versions`"
    );

    let binary_token = summary
        .binary_commit
        .as_deref()
        .unwrap_or(&summary.codeint_version);
    let panel_by_key = assert_panel_metric_versions(&summary);
    assert_built_in_ranges_match_summary(&summary, &panel_by_key, dataset, binary_token);

    let evaluation =
        fs::read_to_string(root.join("docs/evaluation.md")).expect("read evaluation report");
    assert_published_calibration_provenance(&evaluation, &summary, dataset, binary_token);

    for (relative, link) in [
        ("README.md", "./docs/evaluation.md#reference-range-panels"),
        (
            "docs/guide/languages.md",
            "../evaluation.md#reference-range-panels",
        ),
    ] {
        let content = fs::read_to_string(root.join(relative))
            .unwrap_or_else(|error| panic!("read {relative}: {error}"));
        assert_published_table_matches_summary(relative, &content, &summary);
        assert!(
            content.contains(link),
            "{relative} must link to calibration provenance"
        );
    }
}

fn parse_csv_f64(value: &str, row: usize, column: &str) -> f64 {
    value
        .parse::<f64>()
        .unwrap_or_else(|error| panic!("row {row} column `{column}` (`{value}`): {error}"))
}

#[test]
fn powershell_adr_csv_matches_published_summary() {
    let root = workspace_root();
    let summary = load_published_summary();
    let expected_repos: BTreeMap<&str, _> = summary
        .repositories
        .iter()
        .filter(|repo| repo.language == "powershell")
        .map(|repo| (repo.name.as_str(), repo))
        .collect();
    assert_eq!(expected_repos.len(), 100);

    let csv_path = root.join("docs/adr/data/0061-powershell-reference-ranges.csv");
    let content = fs::read_to_string(&csv_path).expect("read PowerShell ADR CSV");
    let mut lines = content.lines();
    let header = lines
        .next()
        .expect("PowerShell ADR CSV must include a header row");
    assert_eq!(
        header,
        "stars_band,repository,stars,pinned_commit,committer_date,status,bucket,topology,role,production_lines,production_files,erosion,cognitive_complexity,duplication,verbosity,import_cycles,median_wall_seconds,peak_rss_bytes"
    );

    let mut seen = BTreeSet::new();
    for (index, line) in lines.enumerate() {
        let row_num = index + 2;
        let fields: Vec<&str> = line.split(',').collect();
        assert_eq!(
            fields.len(),
            18,
            "row {row_num} must have 18 comma-separated columns"
        );
        let name = fields[1];
        assert!(seen.insert(name), "duplicate repository `{name}` in CSV");
        let expected = expected_repos
            .get(name)
            .unwrap_or_else(|| panic!("CSV repository `{name}` missing from summary"));
        assert_eq!(fields[3], expected.commit, "commit mismatch for `{name}`");
        assert_eq!(fields[5], "panel", "status mismatch for `{name}`");
        assert_eq!(
            Some(fields[9].parse::<u64>().expect("parse production_lines")),
            expected.production_lines,
            "production_lines mismatch for `{name}`"
        );
        for (column, metric_key, idx) in [
            ("erosion", "erosion", 11),
            ("cognitive_complexity", "cognitive_complexity", 12),
            ("duplication", "duplication", 13),
            ("verbosity", "verbosity", 14),
            ("import_cycles", "import_cycles", 15),
        ] {
            let actual = parse_csv_f64(fields[idx], row_num, column);
            let want = expected.metrics[metric_key].ratio;
            assert!(
                (actual - want).abs() <= 1e-4,
                "{name} {column}: CSV {actual} disagrees with summary {want}"
            );
        }
    }
    assert_eq!(
        seen.len(),
        expected_repos.len(),
        "PowerShell ADR CSV must contain all 100 panel repositories"
    );
}
