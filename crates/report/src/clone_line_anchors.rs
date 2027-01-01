use std::collections::{BTreeMap, HashMap, HashSet};

use codeint_config::CloneLineAnchor;
use codeint_metrics::{CloneGroup, Duplication};
use codeint_model::{RepoPath, SourceSetModel, StableHasher};

use crate::findings::CloneGroupFinding;

pub(crate) struct CloneLineAnchors<'a>(HashMap<&'a RepoPath, BTreeMap<u32, CloneLineAnchor>>);

impl<'a> CloneLineAnchors<'a> {
    pub(crate) fn new(model: &'a SourceSetModel, duplication: &Duplication) -> Self {
        let clone_paths: HashSet<_> = duplication
            .clone_lines
            .count_by_file()
            .map(|(path, _)| path)
            .collect();
        let hashes = model
            .files
            .iter()
            .filter(|file| clone_paths.contains(&file.path))
            .map(|file| {
                let path = file.path.as_str();
                let hash_start = StableHasher::new().write_bytes(b"codeint.clone-line.v1");
                let mut occurrences = HashMap::<u64, u32>::new();
                let lines = file
                    .model
                    .tokens
                    .chunk_by(|left, right| left.line == right.line)
                    .filter_map(|tokens| {
                        let line = tokens[0].line;
                        let content = tokens
                            .iter()
                            .fold(hash_start, |hash, token| hash.write_u64(token.text_hash))
                            .finish();
                        let occurrence = occurrences.entry(content).or_default();
                        *occurrence += 1;
                        duplication
                            .clone_lines
                            .contains(&file.path, line)
                            .then(|| (line, CloneLineAnchor::new(path, *occurrence, content)))
                    })
                    .collect();
                (&file.path, lines)
            })
            .collect();
        Self(hashes)
    }

    pub(crate) fn finding(&self, group: &CloneGroup) -> CloneGroupFinding {
        let mut finding = CloneGroupFinding::from(group);
        if let Some(anchor) = &mut finding.anchor {
            anchor.clone_lines = group
                .fragments
                .iter()
                .filter(|fragment| fragment.start_line <= fragment.end_line)
                .flat_map(|fragment| {
                    self.0.get(&fragment.path).into_iter().flat_map(|lines| {
                        lines
                            .range(fragment.start_line..=fragment.end_line)
                            .map(|(_, &hash)| hash)
                    })
                })
                .collect();
            anchor.clone_lines.sort_unstable();
            anchor.clone_lines.dedup();
        }
        finding
    }
}
