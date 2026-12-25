use std::collections::{BTreeMap, HashSet, VecDeque};

use codeint_model::FileExports;

pub(crate) fn signature_keepers<'a>(
    file_exports: &'a FileExports,
    kept: &HashSet<&str>,
) -> BTreeMap<&'a str, &'a str> {
    let mut keepers = BTreeMap::new();
    let mut pending: VecDeque<&str> = file_exports
        .signature_types
        .keys()
        .map(String::as_str)
        .filter(|owner| kept.contains(owner))
        .collect();
    while let Some(owner) = pending.pop_front() {
        for name in file_exports
            .signature_types
            .get(owner)
            .into_iter()
            .flatten()
        {
            if !kept.contains(name.as_str()) && !keepers.contains_key(name.as_str()) {
                keepers.insert(name.as_str(), owner);
                pending.push_back(name);
            }
        }
    }
    keepers
}
