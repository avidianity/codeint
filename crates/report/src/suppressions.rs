use std::cell::Cell;
use std::collections::{BTreeMap, HashSet};

use codeint_config::Codeowners;
use codeint_model::{InlineSuppression, RepoPath, StableHasher, SuppressionKind};
use serde::{Deserialize, Serialize};

use crate::baseline::{BaselineWeight, Identified};
use crate::ownership::{OwnedFinding, OwnershipOptions};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuppressionEntryRow {
    pub path: String,
    pub line: u32,
    pub kind: SuppressionKind,
    pub target: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub matched_findings: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub owners: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StaleSuppressionRow {
    pub id: String,
    pub path: String,
    pub line: u32,
    pub kind: SuppressionKind,
    pub target: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub status: StaleSuppressionStatus,
    pub message: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub owners: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportSuppressions {
    pub suppressed_findings: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entries: Vec<SuppressionEntryRow>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stale: Vec<StaleSuppressionRow>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StaleSuppressionStatus {
    Unused,
    MissingReason,
}

impl StaleSuppressionStatus {
    pub const fn key(self) -> &'static str {
        if matches!(self, StaleSuppressionStatus::Unused) {
            "unused"
        } else {
            "missing_reason"
        }
    }
}

impl OwnedFinding for SuppressionEntryRow {
    fn assign_owners(&mut self, codeowners: &Codeowners) {
        self.owners = codeowners.owners_for(&self.path);
    }

    fn owners(&self) -> &[String] {
        &self.owners
    }
}

impl OwnedFinding for StaleSuppressionRow {
    fn assign_owners(&mut self, codeowners: &Codeowners) {
        self.owners = codeowners.owners_for(&self.path);
    }

    fn owners(&self) -> &[String] {
        &self.owners
    }
}

pub(crate) trait Suppressible {
    fn suppression_paths(&self) -> Vec<&str>;
    fn matches_suppression(
        &self,
        metric: &str,
        path: &str,
        suppression: &InlineSuppression,
    ) -> bool;
}

pub(crate) fn matches_path_and_line(
    finding_path: &str,
    finding_line: Option<u32>,
    metric: &str,
    rule: Option<&str>,
    suppression_path: &str,
    suppression: &InlineSuppression,
) -> bool {
    let target_ok = suppression.target == metric
        || rule.is_some_and(|rule_name| suppression.target == rule_name);
    if finding_path != suppression_path || !target_ok {
        return false;
    }
    match suppression.kind {
        SuppressionKind::File => true,
        SuppressionKind::NextLine => {
            finding_line.is_some_and(|line| suppression.target_line == Some(line))
        }
    }
}

struct TrackedSuppression {
    entry: InlineSuppression,
    matched_findings: Cell<usize>,
    missing_reason: bool,
}

pub(crate) struct SuppressionOutcome<R> {
    pub(crate) visible: Vec<R>,
    pub(crate) suppressed_count: usize,
    pub(crate) retained_share: Option<f64>,
    pub(crate) suppressed_ids: HashSet<String>,
}

pub(crate) struct SuppressionTracker {
    by_path: BTreeMap<String, Vec<TrackedSuppression>>,
    suppressed_findings: Cell<usize>,
}

impl SuppressionTracker {
    pub(crate) fn new(
        suppressions: &BTreeMap<RepoPath, Vec<InlineSuppression>>,
        require_reason: bool,
    ) -> SuppressionTracker {
        let mut by_path = BTreeMap::new();
        for (path, entries) in suppressions {
            if entries.is_empty() {
                continue;
            }
            let tracked = entries
                .iter()
                .map(|entry| TrackedSuppression {
                    missing_reason: require_reason && entry.reason.is_none(),
                    entry: entry.clone(),
                    matched_findings: Cell::new(0),
                })
                .collect();
            by_path.insert(path.to_string(), tracked);
        }
        SuppressionTracker {
            by_path,
            suppressed_findings: Cell::new(0),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.by_path.is_empty()
    }

    pub(crate) fn apply<R: Suppressible + Identified + BaselineWeight>(
        &self,
        metric: &str,
        rows: Vec<R>,
    ) -> SuppressionOutcome<R> {
        if self.by_path.is_empty() || rows.is_empty() {
            return SuppressionOutcome {
                visible: rows,
                suppressed_count: 0,
                retained_share: None,
                suppressed_ids: HashSet::new(),
            };
        }
        let is_suppressed: Vec<bool> = rows.iter().map(|row| self.match_row(metric, row)).collect();
        let suppressed_count = is_suppressed.iter().filter(|&&flag| flag).count();
        if suppressed_count == 0 {
            return SuppressionOutcome {
                visible: rows,
                suppressed_count: 0,
                retained_share: None,
                suppressed_ids: HashSet::new(),
            };
        }
        let retained_share = compute_retained_share(&rows, &is_suppressed);
        let (suppressed_rows, visible_rows): (Vec<_>, Vec<_>) = rows
            .into_iter()
            .zip(is_suppressed)
            .partition(|(_, flag)| *flag);
        let suppressed_ids = suppressed_rows
            .into_iter()
            .map(|(row, _)| row.id().to_owned())
            .collect();
        let visible = visible_rows.into_iter().map(|(row, _)| row).collect();
        self.suppressed_findings
            .set(self.suppressed_findings.get() + suppressed_count);
        SuppressionOutcome {
            visible,
            suppressed_count,
            retained_share: Some(retained_share),
            suppressed_ids,
        }
    }

    fn match_row<R: Suppressible>(&self, metric: &str, row: &R) -> bool {
        let mut matched_any = false;
        for path in row.suppression_paths() {
            let Some(entries) = self.by_path.get(path) else {
                continue;
            };
            for tracked in entries {
                if tracked.missing_reason {
                    continue;
                }
                if row.matches_suppression(metric, path, &tracked.entry) {
                    tracked
                        .matched_findings
                        .set(tracked.matched_findings.get() + 1);
                    matched_any = true;
                }
            }
        }
        matched_any
    }

    pub(crate) fn into_report(self, ownership: OwnershipOptions<'_>) -> Option<ReportSuppressions> {
        if self.by_path.is_empty() {
            return None;
        }
        let mut entries = Vec::new();
        let mut stale = Vec::new();
        for (path, tracked_list) in self.by_path {
            for tracked in tracked_list {
                let matched = tracked.matched_findings.get();
                if tracked.missing_reason {
                    stale.push(build_stale_row(
                        path.clone(),
                        tracked.entry,
                        StaleSuppressionStatus::MissingReason,
                    ));
                } else if matched == 0 {
                    stale.push(build_stale_row(
                        path.clone(),
                        tracked.entry,
                        StaleSuppressionStatus::Unused,
                    ));
                } else {
                    entries.push(SuppressionEntryRow {
                        path: path.clone(),
                        line: tracked.entry.line,
                        kind: tracked.entry.kind,
                        target: tracked.entry.target,
                        reason: tracked.entry.reason,
                        matched_findings: matched,
                        owners: Vec::new(),
                    });
                }
            }
        }
        entries.sort_by(|left, right| {
            (
                left.path.as_str(),
                left.line,
                left.target.as_str(),
                left.kind,
            )
                .cmp(&(
                    right.path.as_str(),
                    right.line,
                    right.target.as_str(),
                    right.kind,
                ))
        });
        stale.sort_by(|left, right| {
            (
                left.path.as_str(),
                left.line,
                left.target.as_str(),
                left.kind,
            )
                .cmp(&(
                    right.path.as_str(),
                    right.line,
                    right.target.as_str(),
                    right.kind,
                ))
        });
        let entries = ownership.apply(entries);
        let stale = ownership.apply(stale);
        Some(ReportSuppressions {
            suppressed_findings: self.suppressed_findings.get(),
            entries,
            stale,
        })
    }
}

fn compute_retained_share<R: BaselineWeight>(rows: &[R], is_suppressed: &[bool]) -> f64 {
    let all_refs: Vec<&R> = rows.iter().collect();
    let total_weight = R::weight(&all_refs);
    if total_weight <= 0.0 {
        return 0.0;
    }
    let visible_refs: Vec<&R> = rows
        .iter()
        .zip(is_suppressed)
        .filter(|(_, suppressed)| !**suppressed)
        .map(|(row, _)| row)
        .collect();
    (R::weight(&visible_refs) / total_weight).clamp(0.0, 1.0)
}

fn build_stale_row(
    path: String,
    entry: InlineSuppression,
    status: StaleSuppressionStatus,
) -> StaleSuppressionRow {
    let message = match status {
        StaleSuppressionStatus::MissingReason => format!(
            "suppression for {:?} requires a reason (-- <reason>)",
            entry.target
        ),
        StaleSuppressionStatus::Unused => {
            format!("suppression for {:?} matched no Finding", entry.target)
        }
    };
    let id = stale_suppression_id(&path, entry.line, entry.kind, &entry.target, status);
    StaleSuppressionRow {
        id,
        path,
        line: entry.line,
        kind: entry.kind,
        target: entry.target,
        reason: entry.reason,
        status,
        message,
        owners: Vec::new(),
    }
}

fn stale_suppression_id(
    path: &str,
    line: u32,
    kind: SuppressionKind,
    target: &str,
    status: StaleSuppressionStatus,
) -> String {
    let hash = StableHasher::new()
        .write_bytes(b"stale_suppression\0")
        .write_bytes(path.as_bytes())
        .write_bytes(b"\0")
        .write_u64(u64::from(line))
        .write_bytes(kind.key().as_bytes())
        .write_bytes(b"\0")
        .write_bytes(target.as_bytes())
        .write_bytes(b"\0")
        .write_bytes(status.key().as_bytes())
        .finish();
    format!("{hash:016x}")
}

pub(crate) fn apply_retained_share(raw_ratio: f64, retained_share: Option<f64>) -> f64 {
    match retained_share {
        Some(share) => raw_ratio * share,
        None => raw_ratio,
    }
}
