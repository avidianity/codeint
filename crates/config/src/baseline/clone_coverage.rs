use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use codeint_model::StableHasher;

use crate::finding_anchor::{CloneLineAnchor, FindingAnchor, clone_line_renames, match_anchors};

struct CloneGroup {
    anchor: FindingAnchor,
    lines: Vec<CloneLineAnchor>,
}

impl CloneGroup {
    fn from_anchor(finding: &FindingAnchor, renames: &HashMap<u64, u64>) -> Self {
        let mut lines: Vec<_> = finding
            .clone_lines
            .iter()
            .map(|line| line.with_rename(renames))
            .collect();
        lines.sort_unstable_by_key(|line| (line.path_and_content(), *line));
        lines.dedup();
        let content = finding
            .body
            .as_ref()
            .filter(|_| !lines.is_empty())
            .map(|body| {
                let hash = lines.iter().fold(
                    StableHasher::new().write_bytes(body.as_bytes()),
                    |hash, line| {
                        let (path, content) = line.path_and_content();
                        hash.write_u64(path).write_u64(content)
                    },
                );
                format!("{:016x}", hash.finish())
            });
        let anchor = FindingAnchor {
            id: finding.id.clone(),
            content,
            before: finding.before.clone(),
            after: finding.after.clone(),
            line: finding.line,
            ..FindingAnchor::default()
        };
        Self { anchor, lines }
    }
}

pub(super) struct CloneCoverage {
    pub(super) covered_lines: BTreeSet<CloneLineAnchor>,
    pub(super) claimed_stored: BTreeSet<CloneLineAnchor>,
}

impl CloneCoverage {
    pub(super) fn measure(
        stored: &[FindingAnchor],
        current: &[FindingAnchor],
        renames: &BTreeMap<String, String>,
    ) -> Self {
        let rename_digests = clone_line_renames(renames);
        let stored = to_clone_groups(stored, &rename_digests);
        let no_renames = HashMap::new();
        let current = to_clone_groups(current, &no_renames);
        let stored_unique = unique_lines(&stored);
        let current_unique = unique_lines(&current);
        let mut covered_lines = BTreeSet::new();
        let mut claimed_stored = BTreeSet::new();

        claim_matched_groups(&stored, &current, &mut claimed_stored, &mut covered_lines);
        claim_exact_lines(
            &stored_unique,
            &current_unique,
            &mut claimed_stored,
            &mut covered_lines,
        );
        claim_rekeyed_groups(
            &stored_unique,
            &current,
            &mut claimed_stored,
            &mut covered_lines,
        );

        Self {
            covered_lines,
            claimed_stored,
        }
    }
}

fn to_clone_groups(findings: &[FindingAnchor], renames: &HashMap<u64, u64>) -> Vec<CloneGroup> {
    findings
        .iter()
        .map(|finding| CloneGroup::from_anchor(finding, renames))
        .collect()
}

fn unique_lines(groups: &[CloneGroup]) -> BTreeSet<CloneLineAnchor> {
    groups
        .iter()
        .flat_map(|group| group.lines.iter().copied())
        .collect()
}

fn claim_matched_groups(
    stored: &[CloneGroup],
    current: &[CloneGroup],
    claimed_stored: &mut BTreeSet<CloneLineAnchor>,
    covered_lines: &mut BTreeSet<CloneLineAnchor>,
) {
    let (stored_indices, stored_anchors) = matchable_anchors(stored);
    let (current_indices, current_anchors) = matchable_anchors(current);
    let matched = match_anchors(&stored_anchors, &current_anchors);
    for (old, new) in matched.matched_pairs {
        let old = stored_indices[old];
        let new = current_indices[new];
        for (&old_line, &new_line) in stored[old].lines.iter().zip(&current[new].lines) {
            claimed_stored.insert(old_line);
            covered_lines.insert(new_line);
        }
    }
}

fn claim_exact_lines(
    stored_unique: &BTreeSet<CloneLineAnchor>,
    current_unique: &BTreeSet<CloneLineAnchor>,
    claimed_stored: &mut BTreeSet<CloneLineAnchor>,
    covered_lines: &mut BTreeSet<CloneLineAnchor>,
) {
    for &line in stored_unique {
        if !claimed_stored.contains(&line)
            && current_unique.contains(&line)
            && !covered_lines.contains(&line)
        {
            claimed_stored.insert(line);
            covered_lines.insert(line);
        }
    }
}

fn claim_rekeyed_groups(
    stored_unique: &BTreeSet<CloneLineAnchor>,
    current: &[CloneGroup],
    claimed_stored: &mut BTreeSet<CloneLineAnchor>,
    covered_lines: &mut BTreeSet<CloneLineAnchor>,
) {
    let mut remaining: HashMap<(u64, u64), VecDeque<CloneLineAnchor>> = HashMap::new();
    for &line in stored_unique {
        if !claimed_stored.contains(&line) {
            remaining
                .entry(line.path_and_content())
                .or_default()
                .push_back(line);
        }
    }
    for group in current {
        claim_rekeyed_group(group, &mut remaining, claimed_stored, covered_lines);
    }
}

fn claim_rekeyed_group(
    group: &CloneGroup,
    remaining: &mut HashMap<(u64, u64), VecDeque<CloneLineAnchor>>,
    claimed_stored: &mut BTreeSet<CloneLineAnchor>,
    covered_lines: &mut BTreeSet<CloneLineAnchor>,
) {
    let uncovered: Vec<CloneLineAnchor> = group
        .lines
        .iter()
        .copied()
        .filter(|line| !covered_lines.contains(line))
        .collect();
    if uncovered.is_empty() {
        return;
    }
    let mut needed: HashMap<(u64, u64), usize> = HashMap::new();
    for &line in &uncovered {
        *needed.entry(line.path_and_content()).or_default() += 1;
    }
    let can_cover = needed
        .iter()
        .all(|(key, &count)| remaining.get(key).is_some_and(|pool| pool.len() >= count));
    if !can_cover {
        return;
    }
    for line in uncovered {
        if let Some(pool) = remaining.get_mut(&line.path_and_content())
            && let Some(stored_line) = pool.pop_front()
        {
            claimed_stored.insert(stored_line);
            covered_lines.insert(line);
        }
    }
}

fn matchable_anchors(groups: &[CloneGroup]) -> (Vec<usize>, Vec<FindingAnchor>) {
    groups
        .iter()
        .enumerate()
        .filter(|(_, group)| group.anchor.content.is_some())
        .map(|(index, group)| (index, group.anchor.clone()))
        .unzip()
}
