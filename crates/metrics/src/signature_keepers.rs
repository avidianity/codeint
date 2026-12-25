use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use codeint_model::{ExportSignatures, SignatureNode, SignaturePart};

pub(crate) fn signature_keepers<'a>(
    signatures: &'a ExportSignatures,
    kept: &HashSet<&str>,
) -> BTreeMap<&'a str, &'a str> {
    let exported_names = exported_names_by_node(signatures);
    let mut keepers = BTreeMap::new();
    let mut pending: VecDeque<(&SignatureNode, &str)> = signatures
        .exports
        .iter()
        .filter(|(name, _)| kept.contains(name.as_str()))
        .flat_map(|(name, nodes)| nodes.iter().map(move |node| (node, name.as_str())))
        .collect();
    let mut visited: HashSet<&SignatureNode> = pending.iter().map(|(node, _)| *node).collect();
    while let Some((node, keeper)) = pending.pop_front() {
        for named in signatures.names.get(node).into_iter().flatten() {
            let exported = exported_names.get(named).map_or(&[][..], Vec::as_slice);
            let is_unused_value = !exported.is_empty() && named.part != SignaturePart::Type;
            if is_unused_value {
                continue;
            }
            for name in exported.iter().filter(|name| !kept.contains(**name)) {
                keepers.entry(*name).or_insert(keeper);
            }
            if visited.insert(named) {
                pending.push_back((named, exported.first().copied().unwrap_or(keeper)));
            }
        }
    }
    keepers
}

fn exported_names_by_node(signatures: &ExportSignatures) -> HashMap<&SignatureNode, Vec<&str>> {
    let mut names: HashMap<&SignatureNode, Vec<&str>> = HashMap::new();
    for (name, nodes) in &signatures.exports {
        for node in nodes {
            names.entry(node).or_default().push(name);
        }
    }
    names
}
