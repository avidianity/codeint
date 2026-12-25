use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use codeint_model::{ExportSignatures, SignatureNode, SignaturePart};

#[cfg(test)]
mod tests;

type NamesByNode<'a> = HashMap<&'a SignatureNode, Vec<&'a str>>;

pub(crate) fn signature_keepers<'a>(
    signatures: &'a ExportSignatures,
    kept: &HashSet<&str>,
) -> BTreeMap<&'a str, &'a str> {
    let exported_names = exported_names_by_node(signatures);
    let mut keepers = BTreeMap::new();
    for (node, keeper) in named_nodes(signatures, &exported_names, kept) {
        let names = exported_names.get(node).into_iter().flatten();
        for name in names.filter(|name| !kept.contains(**name)) {
            keepers.entry(*name).or_insert(keeper);
        }
    }
    keepers
}

fn named_nodes<'a>(
    signatures: &'a ExportSignatures,
    exported_names: &NamesByNode<'a>,
    kept: &HashSet<&str>,
) -> Vec<(&'a SignatureNode, &'a str)> {
    let mut visited: HashSet<&SignatureNode> = HashSet::new();
    let mut pending: VecDeque<(&SignatureNode, &str)> = signatures
        .exports
        .iter()
        .filter(|(name, _)| kept.contains(name.as_str()))
        .flat_map(|(name, nodes)| nodes.iter().map(move |node| (node, name.as_str())))
        .collect();
    let mut named_before: HashSet<&SignatureNode> = HashSet::new();
    let mut found = Vec::new();
    while let Some((node, keeper)) = pending.pop_front() {
        if !visited.insert(node) {
            continue;
        }
        for named in signatures.names.get(node).into_iter().flatten() {
            let exported = exported_names.get(named);
            let is_unused_value = exported.is_some() && named.part != SignaturePart::Type;
            if is_unused_value || !named_before.insert(named) {
                continue;
            }
            found.push((named, keeper));
            let next_keeper = exported.and_then(|names| names.first()).unwrap_or(&keeper);
            pending.push_back((named, next_keeper));
        }
    }
    found
}

fn exported_names_by_node(signatures: &ExportSignatures) -> NamesByNode<'_> {
    let mut names: NamesByNode<'_> = HashMap::new();
    for (name, nodes) in &signatures.exports {
        for node in nodes {
            names.entry(node).or_default().push(name);
        }
    }
    names
}
