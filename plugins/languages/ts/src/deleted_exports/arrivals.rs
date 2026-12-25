use std::collections::BTreeSet;

use codeint_model::{RepoPath, SourceChange};

use super::fingerprint::{Fingerprint, FingerprintIndex};
use super::module_facts::ModuleFacts;
use super::{file_stem, is_script_path};

#[derive(Default)]
pub(super) struct Arrivals {
    names: BTreeSet<String>,
    new_file_stems: BTreeSet<String>,
    units: FingerprintIndex,
    whole_files: FingerprintIndex,
}

impl Arrivals {
    pub(super) fn collect(change: &dyn SourceChange) -> Option<Arrivals> {
        let mut arrivals = Arrivals::default();
        for head_path in change.changed_head_files()? {
            if is_script_path(&head_path) {
                arrivals.add_file(change, &head_path)?;
            }
        }
        Some(arrivals)
    }

    fn add_file(&mut self, change: &dyn SourceChange, head_path: &RepoPath) -> Option<()> {
        let head = ModuleFacts::read(head_path, &change.head_text(head_path)?)?;
        let base = change
            .base_path(head_path)
            .and_then(|path| ModuleFacts::read(&path, &change.base_text(&path)?));
        if base.is_none() {
            self.new_file_stems.insert(file_stem(head_path));
        }
        let base = base.unwrap_or_default();
        let mut known = base.units;
        for unit in &head.units {
            match known.iter().position(|other| other == unit) {
                Some(index) => {
                    known.swap_remove(index);
                }
                None => self.units.insert(unit),
            }
        }
        if let Some(whole) = &head.whole {
            self.whole_files.insert(whole);
        }
        self.names.extend(
            head.declared
                .into_keys()
                .filter(|name| !base.declared.contains_key(name)),
        );
        self.names.extend(
            head.exports
                .into_keys()
                .filter(|name| !base.exports.contains_key(name)),
        );
        Some(())
    }

    pub(super) fn introduces_name(&self, name: &str) -> bool {
        name != "default" && self.names.contains(name)
    }

    pub(super) fn introduces_file_like(&self, path: &RepoPath) -> bool {
        self.new_file_stems.contains(&file_stem(path))
    }

    pub(super) fn introduces_unit_like(&self, unit: &Fingerprint) -> bool {
        self.units.has_match(unit)
    }

    pub(super) fn introduces_whole_file_like(&self, whole: &Fingerprint) -> bool {
        self.whole_files.has_match(whole)
    }
}
