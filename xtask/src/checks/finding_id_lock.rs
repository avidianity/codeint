use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

use super::Violations;
use crate::git::{self, DiffSource};

#[cfg(test)]
mod tests;

pub(crate) const FINDING_ID_SNAPSHOT_PATH: &str =
    "crates/cli/tests/snapshots/finding-id-stability.json";

struct MetricEntry {
    metric_version: u64,
    finding_ids: Vec<String>,
}

struct SuiteEntry {
    input_hash: String,
    metrics: BTreeMap<String, MetricEntry>,
}

pub(crate) fn finding_id_lock(root: &Path, source: &DiffSource) -> Result<Violations, String> {
    let changed = git::changed_files(root, source)?;
    let Some(entry) = changed
        .iter()
        .find(|change| change.path == FINDING_ID_SNAPSHOT_PATH)
    else {
        return Ok(Vec::new());
    };
    if entry.is_deleted() {
        return Ok(vec![format!(
            "{FINDING_ID_SNAPSHOT_PATH} was deleted. Keep the Finding ID stability snapshot; see docs/checks/finding-id-lock.md."
        )]);
    }
    if entry.status == 'A' {
        return Ok(Vec::new());
    }
    let base_text = git::base_content(root, source, FINDING_ID_SNAPSHOT_PATH).ok_or_else(|| {
        format!(
            "cannot read base copy of {FINDING_ID_SNAPSHOT_PATH} for change status {}",
            entry.status
        )
    })?;
    let head_text = git::new_content(root, source, FINDING_ID_SNAPSHOT_PATH)?;
    finding_id_lock_problems(&base_text, &head_text)
}

pub(crate) fn finding_id_lock_problems(
    base_text: &str,
    head_text: &str,
) -> Result<Violations, String> {
    let base_suites = parse_suites(base_text, "base")?;
    let head_suites = parse_suites(head_text, "head")?;
    let mut violations = Violations::new();
    for (suite_name, base_suite) in &base_suites {
        let Some(head_suite) = head_suites.get(suite_name) else {
            violations.push(format!(
                "{FINDING_ID_SNAPSHOT_PATH} removed suite {suite_name:?}; keep existing stability suites or add a new suite instead (see docs/checks/finding-id-lock.md)."
            ));
            continue;
        };
        if head_suite.input_hash != base_suite.input_hash {
            violations.push(format!(
                "{FINDING_ID_SNAPSHOT_PATH} changed input_hash of existing suite {suite_name:?} ({} -> {}); existing stability suites are append-only, so add a new suite to extend fixture coverage without disabling the lock.",
                base_suite.input_hash, head_suite.input_hash
            ));
        }
        compare_suite_entries(suite_name, base_suite, head_suite, &mut violations);
    }
    Ok(violations)
}

fn compare_suite_entries(
    suite_name: &str,
    base_suite: &SuiteEntry,
    head_suite: &SuiteEntry,
    violations: &mut Violations,
) {
    let input_unchanged = head_suite.input_hash == base_suite.input_hash;
    for (metric, base_entry) in &base_suite.metrics {
        let Some(head_entry) = head_suite.metrics.get(metric) else {
            violations.push(format!(
                "{FINDING_ID_SNAPSHOT_PATH} removed Metric {suite_name}/{metric}; keep every locked Metric entry in existing suites."
            ));
            continue;
        };
        if head_entry.metric_version < base_entry.metric_version {
            violations.push(format!(
                "{FINDING_ID_SNAPSHOT_PATH} lowered metric_version for {suite_name}/{metric} from {} to {}; Metric versions only increment (ADR 0023).",
                base_entry.metric_version, head_entry.metric_version
            ));
        } else if input_unchanged
            && head_entry.finding_ids != base_entry.finding_ids
            && head_entry.metric_version == base_entry.metric_version
        {
            violations.push(format!(
                "{FINDING_ID_SNAPSHOT_PATH} changed Finding IDs for {suite_name}/{metric} on an unchanged fixture without bumping metric_version (still {}); bump its version in crates/model/src/metric.rs per ADR 0023.",
                head_entry.metric_version
            ));
        }
    }
}

fn parse_suites(text: &str, label: &str) -> Result<BTreeMap<String, SuiteEntry>, String> {
    let root: Value = serde_json::from_str(text)
        .map_err(|error| format!("cannot parse {label} {FINDING_ID_SNAPSHOT_PATH}: {error}"))?;
    let suites_obj = root
        .get("suites")
        .and_then(Value::as_object)
        .ok_or_else(|| format!("{label} {FINDING_ID_SNAPSHOT_PATH} lacks suites object"))?;
    let mut suites = BTreeMap::new();
    for (name, value) in suites_obj {
        suites.insert(name.clone(), parse_suite(name, value, label)?);
    }
    Ok(suites)
}

fn parse_suite(name: &str, value: &Value, label: &str) -> Result<SuiteEntry, String> {
    let input_hash = value
        .get("input_hash")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{label} suite {name:?} lacks input_hash"))?
        .to_string();
    let metrics_obj = value
        .get("metrics")
        .and_then(Value::as_object)
        .ok_or_else(|| format!("{label} suite {name:?} lacks metrics object"))?;
    let mut metrics = BTreeMap::new();
    for (metric, entry) in metrics_obj {
        let metric_version = entry
            .get("metric_version")
            .and_then(Value::as_u64)
            .ok_or_else(|| {
                format!("{label} suite {name:?} Metric {metric:?} lacks metric_version")
            })?;
        let finding_ids = entry
            .get("finding_ids")
            .and_then(Value::as_array)
            .ok_or_else(|| format!("{label} suite {name:?} Metric {metric:?} lacks finding_ids"))?
            .iter()
            .map(|item| {
                item.as_str().map(str::to_string).ok_or_else(|| {
                    format!(
                        "{label} suite {name:?} Metric {metric:?} has non-string entry in finding_ids"
                    )
                })
            })
            .collect::<Result<Vec<String>, String>>()?;
        metrics.insert(
            metric.clone(),
            MetricEntry {
                metric_version,
                finding_ids,
            },
        );
    }
    Ok(SuiteEntry {
        input_hash,
        metrics,
    })
}
