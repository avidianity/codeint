use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

use codeint_model::{Metric, StableHasher};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::common::{init_git_repo, run_codeint_text};

const FIXTURE_RELATIVE_PATH: &str = "tests/fixtures/finding-id-stability.json";
const SNAPSHOT_RELATIVE_PATH: &str = "tests/snapshots/finding-id-stability.json";
const CORE_LANGUAGE_SUITES: [&str; 10] = [
    "batch",
    "csharp",
    "dart",
    "go",
    "php",
    "powershell",
    "python",
    "rust",
    "shell",
    "typescript",
];

#[derive(Deserialize)]
struct StabilityFixture {
    schema_version: u32,
    suites: BTreeMap<String, FixtureSuite>,
}

#[derive(Deserialize)]
struct FixtureSuite {
    coverage_report: Option<String>,
    files: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
struct StabilitySnapshot {
    schema_version: u32,
    suites: BTreeMap<String, SuiteSnapshot>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
struct SuiteSnapshot {
    input_hash: String,
    metrics: BTreeMap<String, MetricSnapshot>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
struct MetricSnapshot {
    metric_version: u32,
    finding_ids: Vec<String>,
}

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn hash_suite_inputs(suite: &FixtureSuite) -> String {
    let mut hasher = StableHasher::new();
    let coverage = suite.coverage_report.as_deref().unwrap_or("");
    hasher = hasher
        .write_u64(coverage.len() as u64)
        .write_bytes(coverage.as_bytes())
        .write_u64(suite.files.len() as u64);
    for (path, content) in &suite.files {
        hasher = hasher
            .write_u64(path.len() as u64)
            .write_bytes(path.as_bytes())
            .write_u64(content.len() as u64)
            .write_bytes(content.as_bytes());
    }
    format!("{:016x}", hasher.finish())
}

fn measure_suite(suite: &FixtureSuite) -> SuiteSnapshot {
    let entries: Vec<(&str, &str)> = suite
        .files
        .iter()
        .map(|(path, content)| (path.as_str(), content.as_str()))
        .collect();
    let repo = init_git_repo(&entries);
    let mut args = vec!["check", "--format", "json", "--all"];
    if let Some(coverage) = &suite.coverage_report {
        args.push("--coverage-report");
        args.push(coverage.as_str());
    }
    let (stdout, _) = run_codeint_text(repo.path(), &args, 0);
    let report: Value = serde_json::from_str(&stdout).expect("codeint check prints JSON");
    SuiteSnapshot {
        input_hash: hash_suite_inputs(suite),
        metrics: extract_metric_snapshots(&report),
    }
}

fn extract_metric_snapshots(report: &Value) -> BTreeMap<String, MetricSnapshot> {
    let mut metrics = BTreeMap::new();
    if let Some(source_sets) = report["source_sets"].as_object() {
        for (source_set, section) in source_sets {
            collect_section_metrics(source_set, section, &mut metrics);
        }
    }
    collect_section_metrics("dependencies", &report["dependencies"], &mut metrics);
    metrics
}

fn collect_section_metrics(
    prefix: &str,
    section: &Value,
    out: &mut BTreeMap<String, MetricSnapshot>,
) {
    let Some(object) = section.as_object() else {
        return;
    };
    for (key, value) in object {
        let Some(version) = value
            .get("metric_version")
            .and_then(Value::as_u64)
            .and_then(|raw| u32::try_from(raw).ok())
        else {
            continue;
        };
        let list_key = if key == "duplication" {
            "clone_groups"
        } else {
            "findings"
        };
        let mut ids: Vec<String> = value[list_key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| item.get("id").and_then(Value::as_str).map(str::to_owned))
            .collect();
        ids.sort();
        out.insert(
            format!("{prefix}.{key}"),
            MetricSnapshot {
                metric_version: version,
                finding_ids: ids,
            },
        );
    }
}

fn multiset_diff<'a>(
    expected: &'a [String],
    current: &'a [String],
) -> (Vec<&'a str>, Vec<&'a str>) {
    let mut expected_counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut current_counts: BTreeMap<&str, usize> = BTreeMap::new();
    for id in expected {
        *expected_counts.entry(id.as_str()).or_default() += 1;
    }
    for id in current {
        *current_counts.entry(id.as_str()).or_default() += 1;
    }
    let mut added = Vec::new();
    let mut removed = Vec::new();
    for (&id, &count) in &current_counts {
        let prev = expected_counts.get(id).copied().unwrap_or(0);
        for _ in prev..count {
            added.push(id);
        }
    }
    for (&id, &count) in &expected_counts {
        let now = current_counts.get(id).copied().unwrap_or(0);
        for _ in now..count {
            removed.push(id);
        }
    }
    (added, removed)
}

fn compare_metric_snapshots(
    suite_name: &str,
    recorded: &BTreeMap<String, MetricSnapshot>,
    actual: &BTreeMap<String, MetricSnapshot>,
) -> Vec<String> {
    let mut problems = Vec::new();
    let all_keys: BTreeSet<&str> = recorded
        .keys()
        .chain(actual.keys())
        .map(String::as_str)
        .collect();
    for key in all_keys {
        match (recorded.get(key), actual.get(key)) {
            (Some(expected), Some(current)) => {
                if current.metric_version != expected.metric_version {
                    problems.push(format!(
                        "suite {suite_name:?} Metric {key:?}: metric_version changed from {} to {}; refresh {SNAPSHOT_RELATIVE_PATH}",
                        expected.metric_version, current.metric_version
                    ));
                } else if current.finding_ids != expected.finding_ids {
                    let (added, removed) =
                        multiset_diff(&expected.finding_ids, &current.finding_ids);
                    let detail = if added.is_empty() && removed.is_empty() {
                        "order differs from sorted output".to_owned()
                    } else {
                        format!("added: {added:?}, removed: {removed:?}")
                    };
                    problems.push(format!(
                        "suite {suite_name:?} Metric {key:?}: Finding IDs changed while metric_version stayed {} ({detail}); bump its version in crates/model/src/metric.rs per ADR 0023 before refreshing {SNAPSHOT_RELATIVE_PATH}",
                        current.metric_version
                    ));
                }
            }
            (Some(_), None) => problems.push(format!(
                "suite {suite_name:?} Metric {key:?}: present in snapshot but absent from report"
            )),
            (None, Some(_)) => problems.push(format!(
                "suite {suite_name:?} Metric {key:?}: present in report but missing from snapshot"
            )),
            (None, None) => {}
        }
    }
    problems
}

fn assert_language_and_metric_coverage(
    measured: &BTreeMap<String, SuiteSnapshot>,
    covered_metrics: &BTreeSet<String>,
) {
    let expected_metrics: BTreeSet<String> = Metric::BUILT_IN_KEYS
        .into_iter()
        .map(str::to_owned)
        .collect();
    let uncovered: Vec<&String> = expected_metrics.difference(covered_metrics).collect();
    assert!(
        uncovered.is_empty(),
        "stability fixtures must produce at least one Finding for every built-in Metric; uncovered: {uncovered:?}"
    );
    for suite in CORE_LANGUAGE_SUITES {
        let snapshot = measured
            .get(suite)
            .unwrap_or_else(|| panic!("missing required language suite {suite:?}"));
        for metric in [
            "production.erosion",
            "production.cognitive_complexity",
            "production.duplication",
            "production.verbosity",
        ] {
            let count = snapshot
                .metrics
                .get(metric)
                .map_or(0, |entry| entry.finding_ids.len());
            assert!(
                count > 0,
                "suite {suite:?} must produce at least one Finding for {metric}"
            );
        }
    }
    let sql = measured.get("sql").expect("missing sql suite");
    for metric in [
        "production.duplication",
        "production.verbosity",
        "production.hazards",
    ] {
        let count = sql
            .metrics
            .get(metric)
            .map_or(0, |entry| entry.finding_ids.len());
        assert!(
            count > 0,
            "suite \"sql\" must produce at least one Finding for {metric}"
        );
    }
    let has_test_finding = measured.values().any(|suite| {
        suite
            .metrics
            .iter()
            .any(|(key, entry)| key.starts_with("test.") && !entry.finding_ids.is_empty())
    });
    assert!(
        has_test_finding,
        "stability fixtures must cover at least one Test source-set Finding"
    );
}

#[test]
fn finding_ids_stay_locked_unless_metric_version_bumps() {
    let root = manifest_dir();
    let fixture_text =
        fs::read_to_string(root.join(FIXTURE_RELATIVE_PATH)).expect("read stability fixture");
    let fixture: StabilityFixture =
        serde_json::from_str(&fixture_text).expect("parse stability fixture");
    assert_eq!(fixture.schema_version, 1);

    let snapshot_text =
        fs::read_to_string(root.join(SNAPSHOT_RELATIVE_PATH)).expect("read stability snapshot");
    let snapshot: StabilitySnapshot =
        serde_json::from_str(&snapshot_text).expect("parse stability snapshot");
    assert_eq!(snapshot.schema_version, 1);

    let mut problems = Vec::new();
    let mut covered_metrics = BTreeSet::new();
    let mut measured = BTreeMap::new();
    for (name, suite) in &fixture.suites {
        let actual = measure_suite(suite);
        for (scoped_metric, entry) in &actual.metrics {
            if !entry.finding_ids.is_empty()
                && let Some((_, metric_key)) = scoped_metric.split_once('.')
            {
                covered_metrics.insert(metric_key.to_owned());
            }
        }
        let Some(recorded) = snapshot.suites.get(name) else {
            problems.push(format!(
                "suite {name:?}: missing from {SNAPSHOT_RELATIVE_PATH}"
            ));
            measured.insert(name.clone(), actual);
            continue;
        };
        if recorded.input_hash != actual.input_hash {
            problems.push(format!(
                "suite {name:?}: input_hash mismatch (snapshot {}, fixture {}); refresh {SNAPSHOT_RELATIVE_PATH}",
                recorded.input_hash, actual.input_hash
            ));
        }
        problems.extend(compare_metric_snapshots(
            name,
            &recorded.metrics,
            &actual.metrics,
        ));
        measured.insert(name.clone(), actual);
    }
    for name in snapshot.suites.keys() {
        if !fixture.suites.contains_key(name) {
            problems.push(format!(
                "suite {name:?}: present in {SNAPSHOT_RELATIVE_PATH} but missing from fixture"
            ));
        }
    }
    assert_language_and_metric_coverage(&measured, &covered_metrics);
    assert!(
        problems.is_empty(),
        "Finding ID stability check failed:\n{}",
        problems.join("\n")
    );
}

fn single_metric_snapshot(metric_version: u32, ids: &[&str]) -> BTreeMap<String, MetricSnapshot> {
    BTreeMap::from([(
        "production.duplication".to_owned(),
        MetricSnapshot {
            metric_version,
            finding_ids: ids.iter().map(|id| (*id).to_owned()).collect(),
        },
    )])
}

#[test]
fn compare_metric_snapshots_rejects_finding_id_drift_without_a_version_bump() {
    let recorded = single_metric_snapshot(2, &["aaaaaaaaaaaaaaaa"]);
    let drifted = single_metric_snapshot(2, &["bbbbbbbbbbbbbbbb"]);
    let problems = compare_metric_snapshots("dart", &recorded, &drifted);
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains("Finding IDs changed while metric_version stayed 2"));
    assert!(problems[0].contains("bbbbbbbbbbbbbbbb"));
    assert!(problems[0].contains("aaaaaaaaaaaaaaaa"));

    let duplicated = single_metric_snapshot(2, &["aaaaaaaaaaaaaaaa", "aaaaaaaaaaaaaaaa"]);
    let dup_problems = compare_metric_snapshots("dart", &recorded, &duplicated);
    assert_eq!(dup_problems.len(), 1);
    assert!(dup_problems[0].contains("added: [\"aaaaaaaaaaaaaaaa\"]"));

    let bumped = single_metric_snapshot(3, &["bbbbbbbbbbbbbbbb"]);
    let bump_problems = compare_metric_snapshots("dart", &recorded, &bumped);
    assert_eq!(bump_problems.len(), 1);
    assert!(bump_problems[0].contains("metric_version changed from 2 to 3"));

    assert!(compare_metric_snapshots("dart", &recorded, &recorded).is_empty());
}
