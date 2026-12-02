#[cfg(test)]
mod tests;

use std::collections::{BTreeSet, HashSet};

#[cfg(test)]
use codeint_model::language::Manifest;
use codeint_model::language::{DeclaredDep, DepKind};
use serde_json::Value;

const RUNTIME_ORDER: u8 = 0;
const DEV_ORDER: u8 = 1;
const OPTIONAL_ORDER: u8 = 2;

const DEP_SECTIONS: [(&str, u8); 4] = [
    ("dependencies", RUNTIME_ORDER),
    ("devDependencies", DEV_ORDER),
    ("optionalDependencies", OPTIONAL_ORDER),
    ("peerDependencies", OPTIONAL_ORDER),
];

#[cfg(test)]
pub(crate) fn extract_declared(manifests: &[Manifest]) -> Vec<DeclaredDep> {
    let active: Vec<(&str, &str, Value)> =
        manifests.iter().filter_map(parse_active_package).collect();
    let members = crate::workspaces::workspace_packages(manifests).unwrap_or_default();
    let local_names = crate::workspaces::linked_package_names(manifests, &active, &members);
    extract_declared_from_active(&active, &local_names)
}

pub(crate) fn extract_declared_from_active(
    active: &[(&str, &str, Value)],
    local_names: &HashSet<String>,
) -> Vec<DeclaredDep> {
    let mut collected = BTreeSet::new();
    for (root, _, doc) in active {
        collect_package_deps(root, doc, local_names, &mut collected);
    }

    collected
        .into_iter()
        .map(|(package_root, order, name)| DeclaredDep {
            package_root,
            name,
            kind: dep_kind_from_order(order),
        })
        .collect()
}

fn is_ambient_types_package(name: &str) -> bool {
    name.starts_with("@types/")
}

#[cfg(test)]
fn parse_active_package(manifest: &Manifest) -> Option<(&str, &str, Value)> {
    let root = crate::workspaces::package_manifest_root(&manifest.path)?;
    let doc = serde_json::from_str::<Value>(&manifest.text).ok()?;
    Some((root, manifest.path.as_str(), doc))
}

fn collect_package_deps(
    root: &str,
    doc: &Value,
    local_names: &HashSet<String>,
    out: &mut BTreeSet<(String, u8, String)>,
) {
    for &(field, order) in &DEP_SECTIONS {
        let Some(entries) = doc.get(field).and_then(Value::as_object) else {
            continue;
        };
        for (raw_name, spec) in entries {
            if is_workspace_spec(spec) {
                continue;
            }
            let name = raw_name.trim();
            if name.is_empty() || local_names.contains(name) {
                continue;
            }
            let effective_order = if is_ambient_types_package(name) {
                OPTIONAL_ORDER
            } else {
                order
            };
            out.insert((root.to_owned(), effective_order, name.to_owned()));
        }
    }
}

fn is_workspace_spec(spec: &Value) -> bool {
    spec.as_str()
        .is_some_and(|version| version.trim().starts_with("workspace:"))
}

fn dep_kind_from_order(order: u8) -> DepKind {
    match order {
        RUNTIME_ORDER => DepKind::Runtime,
        DEV_ORDER => DepKind::Dev,
        _ => DepKind::Optional,
    }
}
