use std::collections::BTreeSet;

use codeint_model::{RepoPath, SourceChange};

use super::script::Script;
use super::{Proof, is_script_path};

pub(super) struct Arrivals {
    changed: Vec<ChangedScript>,
}

struct ChangedScript {
    path: RepoPath,
    base: Vec<Script>,
    head: Vec<Script>,
    added_names: BTreeSet<String>,
}

impl Arrivals {
    pub(super) fn collect(change: &dyn SourceChange) -> Proof<Arrivals> {
        let paths = change
            .changed_head_files()
            .ok_or("codeint cannot list the changed files")?;
        let changed = paths
            .into_iter()
            .filter(is_script_path)
            .map(|path| ChangedScript::read(change, path))
            .collect::<Proof<_>>()?;
        Ok(Arrivals { changed })
    }

    pub(super) fn file_that_adds_name(&self, name: &str) -> Option<&RepoPath> {
        self.changed
            .iter()
            .find(|script| name != "default" && script.added_names.contains(name))
            .map(|script| &script.path)
    }

    pub(super) fn file_that_adds_code(&self, code: &[u64]) -> Option<&RepoPath> {
        self.changed
            .iter()
            .find(|script| occurrences(&script.head, code) > occurrences(&script.base, code))
            .map(|script| &script.path)
    }
}

impl ChangedScript {
    fn read(change: &dyn SourceChange, path: RepoPath) -> Proof<ChangedScript> {
        let head = change
            .head_text(&path)
            .and_then(|text| Script::read_blocks(&path, &text))
            .ok_or_else(|| format!("codeint cannot parse the changed file `{path}`"))?;
        let base = change
            .base_path(&path)
            .and_then(|base| Script::read_blocks(&base, &change.base_text(&base)?))
            .unwrap_or_default();
        let known: BTreeSet<&String> = base.iter().flat_map(Script::names).collect();
        let added_names = head
            .iter()
            .flat_map(Script::names)
            .filter(|name| !known.contains(name))
            .cloned()
            .collect();
        Ok(ChangedScript {
            path,
            base,
            head,
            added_names,
        })
    }
}

fn occurrences(scripts: &[Script], code: &[u64]) -> usize {
    scripts
        .iter()
        .map(|script| count_code(&script.shape, code))
        .sum()
}

pub(super) fn count_code(shape: &[u64], code: &[u64]) -> usize {
    if code.is_empty() {
        return 0;
    }
    shape
        .windows(code.len())
        .filter(|window| *window == code)
        .count()
}
