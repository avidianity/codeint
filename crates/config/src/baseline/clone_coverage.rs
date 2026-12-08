use std::collections::{BTreeMap, BTreeSet, HashMap};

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
    pub(super) matched_stored: Vec<bool>,
}

impl CloneCoverage {
    pub(super) fn measure(
        stored: &[FindingAnchor],
        current: &[FindingAnchor],
        renames: &BTreeMap<String, String>,
    ) -> Self {
        let rename_digests = clone_line_renames(renames);
        let stored: Vec<_> = stored
            .iter()
            .map(|finding| CloneGroup::from_anchor(finding, &rename_digests))
            .collect();
        let no_renames = HashMap::new();
        let current: Vec<_> = current
            .iter()
            .map(|finding| CloneGroup::from_anchor(finding, &no_renames))
            .collect();
        let (stored_indices, stored_anchors) = matchable_anchors(&stored);
        let (current_indices, current_anchors) = matchable_anchors(&current);
        let matched = match_anchors(&stored_anchors, &current_anchors);
        let mut relocated = BTreeMap::new();
        let mut matched_stored = vec![false; stored.len()];
        for (old, new) in matched.matched_pairs {
            let old = stored_indices[old];
            let new = current_indices[new];
            matched_stored[old] = true;
            for (&old_line, &new_line) in stored[old].lines.iter().zip(&current[new].lines) {
                relocated.entry(old_line).or_insert(new_line);
            }
        }
        let covered_lines = stored
            .into_iter()
            .flat_map(|group| group.lines)
            .map(|line| relocated.get(&line).copied().unwrap_or(line))
            .collect();
        Self {
            covered_lines,
            matched_stored,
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
