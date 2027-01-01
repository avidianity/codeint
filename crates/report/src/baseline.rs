use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{OnceLock, RwLock};

use codeint_config::{BASELINE_PATH, Baseline, FindingAnchor, match_anchors_with_aliases};
use codeint_metrics::{FindingContext, FindingId};
use codeint_model::SourceSet;
use serde::{Deserialize, Serialize};

const MAX_LEGACY_ANCHOR_KEYS: usize = 16_384;

static LEGACY_ANCHORS: OnceLock<RwLock<HashMap<String, Vec<FindingAnchor>>>> = OnceLock::new();

fn legacy_anchors_map() -> &'static RwLock<HashMap<String, Vec<FindingAnchor>>> {
    LEGACY_ANCHORS.get_or_init(|| RwLock::new(HashMap::new()))
}

fn register_legacy_anchor(current_id: &str, legacy_anchor: FindingAnchor) {
    if let Ok(mut map) = legacy_anchors_map().write() {
        if map.len() >= MAX_LEGACY_ANCHOR_KEYS && !map.contains_key(current_id) {
            map.clear();
        }
        let entries = map.entry(current_id.to_owned()).or_default();
        if !entries.contains(&legacy_anchor) {
            entries.push(legacy_anchor);
        }
    }
}

pub(crate) fn legacy_anchor_for(anchor: &FindingAnchor) -> Option<FindingAnchor> {
    let map = legacy_anchors_map().read().ok()?;
    let candidates = map.get(&anchor.id)?;
    candidates
        .iter()
        .find(|candidate| {
            candidate.before == anchor.before
                && candidate.after == anchor.after
                && candidate.line == anchor.line
        })
        .cloned()
}

fn merge_legacy_aliases(
    anchors: &[FindingAnchor],
    aliases: &[Option<FindingAnchor>],
) -> Option<Vec<Option<FindingAnchor>>> {
    let mut merged = Vec::with_capacity(anchors.len());
    let mut added_legacy = false;
    for (index, anchor) in anchors.iter().enumerate() {
        let explicit = aliases.get(index).and_then(Clone::clone);
        if explicit.is_some() {
            merged.push(explicit);
        } else {
            let legacy = legacy_anchor_for(anchor);
            if legacy.is_some() {
                added_legacy = true;
            }
            merged.push(legacy);
        }
    }
    added_legacy.then_some(merged)
}

pub(crate) fn id_and_anchor(
    id: FindingId,
    context: FindingContext,
    paths: Vec<String>,
) -> (String, Option<FindingAnchor>) {
    let rendered = id.to_string();
    if let (Some(legacy_id), Some(legacy_content)) =
        (context.legacy_id, context.legacy_content_hash)
    {
        let legacy_anchor = FindingAnchor::from_hashes(
            legacy_id.to_string(),
            legacy_content,
            context.before,
            context.after,
            context.line,
        )
        .with_body_and_paths(context.legacy_body_hash, paths.clone());
        register_legacy_anchor(&rendered, legacy_anchor);
    }
    let anchor = FindingAnchor::from_hashes(
        rendered.clone(),
        context.content_hash,
        context.before,
        context.after,
        context.line,
    )
    .with_body_and_paths(Some(context.body_hash), paths);
    (rendered, Some(anchor))
}

pub(crate) fn single_path_id_and_anchor(
    id: FindingId,
    context: FindingContext,
    path: &codeint_model::RepoPath,
) -> (String, String, Option<FindingAnchor>) {
    let path_str = path.to_string();
    let (id, anchor) = id_and_anchor(id, context, vec![path_str.clone()]);
    (id, path_str, anchor)
}

pub(crate) trait Identified {
    fn id(&self) -> &str;
    fn anchor(&self) -> FindingAnchor;
    fn set_anchor(&mut self, anchor: FindingAnchor);
}

pub(crate) trait BaselineWeight: Sized {
    fn weight(rows: &[&Self]) -> f64 {
        rows.len() as f64
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Baselined {
    pub(crate) hidden: usize,
    pub(crate) retained_share: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BudgetedRatio {
    pub(crate) ratio: f64,
    pub(crate) non_baselined: bool,
}

impl From<f64> for BudgetedRatio {
    fn from(ratio: f64) -> BudgetedRatio {
        BudgetedRatio {
            ratio,
            non_baselined: false,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct BaselineScope<'a> {
    pub(crate) baseline: &'a Baseline,
    pub(crate) source_set: Option<SourceSet>,
}

impl BaselineScope<'_> {
    fn coverage_anchors(
        &self,
        metric: &str,
        anchors: &[FindingAnchor],
        aliases: &[Option<FindingAnchor>],
        renames: &BTreeMap<String, String>,
    ) -> Option<(Vec<bool>, Option<f64>)> {
        let merged_aliases = merge_legacy_aliases(anchors, aliases);
        let effective_aliases = merged_aliases.as_deref().unwrap_or(aliases);
        if metric == "duplication"
            && let Some((is_hidden, share)) =
                self.clone_coverage(anchors, effective_aliases, renames)
        {
            return Some((is_hidden, Some(share)));
        }
        let matched = self.baseline.match_findings_with_aliases(
            self.source_set,
            metric,
            anchors,
            effective_aliases,
            renames,
        );
        if matched.matched_pairs.is_empty() {
            return None;
        }
        Some((matched.matched_candidates(anchors.len()), None))
    }

    fn coverage<R: Identified + BaselineWeight>(
        &self,
        metric: &str,
        rows: &[R],
        aliases: &[Option<FindingAnchor>],
        renames: &BTreeMap<String, String>,
    ) -> Option<(Vec<bool>, f64)> {
        let anchors: Vec<_> = rows.iter().map(Identified::anchor).collect();
        let (is_hidden, clone_share) = self.coverage_anchors(metric, &anchors, aliases, renames)?;
        let retained_share =
            clone_share.unwrap_or_else(|| retained_share_from_mask(rows, &is_hidden));
        Some((is_hidden, retained_share))
    }

    fn clone_coverage(
        &self,
        anchors: &[FindingAnchor],
        aliases: &[Option<FindingAnchor>],
        renames: &BTreeMap<String, String>,
    ) -> Option<(Vec<bool>, f64)> {
        let entry = self.baseline.entry(self.source_set, "duplication")?;
        if !entry.has_clone_lines() {
            return None;
        }
        let mut covered = entry.covered_clone_lines_for(anchors, renames);
        let legacy: Vec<_> = entry
            .findings
            .iter()
            .filter(|anchor| anchor.clone_lines.is_empty())
            .cloned()
            .collect();
        let legacy_matched = match_anchors_with_aliases(&legacy, anchors, aliases, renames)
            .matched_candidates(anchors.len());
        covered.extend(
            anchors
                .iter()
                .zip(&legacy_matched)
                .filter(|(_, matched)| **matched)
                .flat_map(|(anchor, _)| anchor.clone_lines.iter().copied()),
        );
        let measured: HashSet<_> = anchors
            .iter()
            .flat_map(|anchor| anchor.clone_lines.iter().copied())
            .collect();
        let uncovered = measured
            .iter()
            .filter(|line| !covered.contains(line))
            .count();
        let is_hidden: Vec<_> = anchors
            .iter()
            .zip(legacy_matched)
            .map(|(anchor, legacy_match)| {
                legacy_match
                    || (!anchor.clone_lines.is_empty()
                        && anchor.clone_lines.iter().all(|line| covered.contains(line)))
            })
            .collect();
        let retained_share = if measured.is_empty() {
            1.0
        } else {
            uncovered as f64 / measured.len() as f64
        };
        Some((is_hidden, retained_share))
    }

    pub(crate) fn split<R: Identified + BaselineWeight>(
        &self,
        metric: &str,
        rows: Vec<R>,
    ) -> (Vec<R>, Baselined, HashSet<String>) {
        let Some((is_hidden, retained_share)) = self.coverage(metric, &rows, &[], &BTreeMap::new())
        else {
            return (rows, Baselined::default(), HashSet::new());
        };
        let hidden_count = is_hidden.iter().filter(|&&hide| hide).count();
        let mut visible = Vec::with_capacity(rows.len().saturating_sub(hidden_count));
        let mut hidden_ids = HashSet::with_capacity(hidden_count);
        for (row, hide) in rows.into_iter().zip(is_hidden) {
            if hide {
                hidden_ids.insert(row.id().to_owned());
            } else {
                visible.push(row);
            }
        }
        let baselined = Baselined {
            hidden: hidden_count,
            retained_share: Some(retained_share),
        };
        (visible, baselined, hidden_ids)
    }

    pub(crate) fn retained_share<R: Identified + BaselineWeight>(
        &self,
        metric: &str,
        rows: &[R],
    ) -> Option<f64> {
        self.retained_share_with_renames(metric, rows, &[], &BTreeMap::new())
    }

    pub(crate) fn retained_share_with_renames<R: Identified + BaselineWeight>(
        &self,
        metric: &str,
        rows: &[R],
        aliases: &[Option<FindingAnchor>],
        renames: &BTreeMap<String, String>,
    ) -> Option<f64> {
        self.coverage(metric, rows, aliases, renames)
            .map(|(_, share)| share)
    }
}

fn retained_share_from_mask<R: BaselineWeight>(rows: &[R], is_hidden: &[bool]) -> f64 {
    let (hidden, visible): (Vec<_>, Vec<_>) = rows
        .iter()
        .zip(is_hidden.iter().copied())
        .partition(|(_, hide)| *hide);
    let hidden_rows: Vec<&R> = hidden.into_iter().map(|(row, _)| row).collect();
    let visible_rows: Vec<&R> = visible.into_iter().map(|(row, _)| row).collect();
    retained_weight_share(&visible_rows, &hidden_rows)
}

fn retained_weight_share<R: BaselineWeight>(visible: &[&R], hidden: &[&R]) -> f64 {
    let visible_weight = R::weight(visible);
    let total_weight = visible_weight + R::weight(hidden);
    if total_weight > 0.0 {
        visible_weight / total_weight
    } else {
        1.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ReportBaseline {
    pub(crate) path: String,
    pub(crate) hidden_findings: usize,
}

impl ReportBaseline {
    pub(crate) fn new(hidden_findings: usize) -> ReportBaseline {
        ReportBaseline {
            path: BASELINE_PATH.to_owned(),
            hidden_findings,
        }
    }

    pub(crate) fn sentence(&self) -> String {
        format!(
            "{} hidden by the Baseline in {}; run codeint check --ignore-baseline to show every Finding.",
            counted_findings(self.hidden_findings),
            self.path
        )
    }
}

pub(crate) fn counted_findings(count: usize) -> String {
    let noun = if count == 1 { "Finding" } else { "Findings" };
    format!("{count} {noun}")
}
