use std::collections::{BTreeSet, HashSet};

use codeint_model::language::{DeclaredDep, DepKind, Manifest};
use codeint_model::{CatalogOverrideFacts, DependencyOverride, OverrideCheckMode, RepoPath};
use toml::Value;

#[cfg(test)]
mod tests;

pub(crate) fn normalize_crate_name(raw: &str) -> String {
    let trimmed = raw.trim();
    let stripped = trimmed.strip_prefix("r#").unwrap_or(trimmed);
    stripped.replace('-', "_")
}

#[cfg(test)]
pub(crate) fn extract_declared(manifests: &[Manifest]) -> Vec<DeclaredDep> {
    let docs = load_active_manifests(manifests);
    extract_declared_from_docs(&docs)
}

pub(crate) fn extract_declared_from_docs(docs: &[(String, String, Value)]) -> Vec<DeclaredDep> {
    let local_crates = collect_local_crates(docs);

    let mut collected: BTreeSet<(String, u8, String)> = BTreeSet::new();
    for (root, _, doc) in docs {
        if doc.get("package").is_some() {
            collect_manifest_tables(root, doc, &local_crates, &mut collected);
        }
    }

    collected
        .into_iter()
        .map(|(package_root, rank, name)| DeclaredDep {
            package_root,
            name,
            kind: match rank {
                0 => DepKind::Runtime,
                1 => DepKind::Dev,
                _ => DepKind::Optional,
            },
        })
        .collect()
}

#[cfg(test)]
fn load_active_manifests(manifests: &[Manifest]) -> Vec<(String, String, Value)> {
    let mut docs = Vec::new();
    for manifest in manifests {
        let Some(root) = crate::workspaces::cargo_manifest_root(&manifest.path) else {
            continue;
        };
        if let Ok(doc) = toml::from_str::<Value>(&manifest.text) {
            docs.push((root.to_owned(), manifest.path.clone(), doc));
        }
    }
    docs
}

fn collect_local_crates(docs: &[(String, String, Value)]) -> HashSet<String> {
    let mut local = HashSet::new();
    for (_, _, doc) in docs {
        for (section, key) in [("package", "name"), ("lib", "name")] {
            if let Some(name) = table_str(doc, section, key) {
                insert_normalized(&mut local, name);
            }
        }
        collect_workspace_path_crates(doc, &mut local);
    }
    local
}

fn collect_workspace_path_crates(doc: &Value, local: &mut HashSet<String>) {
    let Some(ws_deps) = doc
        .get("workspace")
        .and_then(|ws| ws.get("dependencies"))
        .and_then(Value::as_table)
    else {
        return;
    };
    for (dep_key, spec) in ws_deps {
        let Some(table) = spec.as_table().filter(|t| t.contains_key("path")) else {
            continue;
        };
        insert_normalized(local, dep_key);
        if let Some(pkg) = table.get("package").and_then(Value::as_str) {
            insert_normalized(local, pkg);
        }
    }
}

fn table_str<'a>(doc: &'a Value, section: &str, key: &str) -> Option<&'a str> {
    doc.get(section)
        .and_then(|s| s.get(key))
        .and_then(Value::as_str)
}

fn insert_normalized(set: &mut HashSet<String>, raw: &str) {
    let normalized = normalize_crate_name(raw);
    if !normalized.is_empty() {
        set.insert(normalized);
    }
}

fn collect_manifest_tables(
    root: &str,
    doc: &Value,
    local_crates: &HashSet<String>,
    out: &mut BTreeSet<(String, u8, String)>,
) {
    collect_dep_table(root, doc.get("dependencies"), false, local_crates, out);
    collect_dep_table(root, doc.get("dev-dependencies"), true, local_crates, out);
    collect_dep_table(
        root,
        doc.get("build-dependencies"),
        false,
        local_crates,
        out,
    );

    if let Some(targets) = doc.get("target").and_then(Value::as_table) {
        for cfg_table in targets.values() {
            collect_dep_table(
                root,
                cfg_table.get("dependencies"),
                false,
                local_crates,
                out,
            );
            collect_dep_table(
                root,
                cfg_table.get("dev-dependencies"),
                true,
                local_crates,
                out,
            );
            collect_dep_table(
                root,
                cfg_table.get("build-dependencies"),
                false,
                local_crates,
                out,
            );
        }
    }
}

fn collect_dep_table(
    root: &str,
    section: Option<&Value>,
    is_dev_section: bool,
    local_crates: &HashSet<String>,
    out: &mut BTreeSet<(String, u8, String)>,
) {
    let Some(table) = section.and_then(Value::as_table) else {
        return;
    };
    for (raw_key, spec) in table {
        if is_local_dependency(raw_key, spec, local_crates) {
            continue;
        }
        let name = normalize_crate_name(raw_key);
        if name.is_empty() {
            continue;
        }
        let rank = if is_dev_section {
            1
        } else if spec
            .as_table()
            .and_then(|t| t.get("optional"))
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            2
        } else {
            0
        };
        out.insert((root.to_owned(), rank, name));
    }
}

fn is_local_dependency(raw_key: &str, spec: &Value, local_crates: &HashSet<String>) -> bool {
    if spec.as_table().is_some_and(|t| t.contains_key("path")) {
        return true;
    }
    let normalized_key = normalize_crate_name(raw_key);
    if local_crates.contains(&normalized_key) {
        return true;
    }
    spec.as_table()
        .and_then(|t| t.get("package"))
        .and_then(Value::as_str)
        .is_some_and(|pkg| local_crates.contains(&normalize_crate_name(pkg)))
}

pub(crate) fn extract_catalog_override_facts(manifests: &[Manifest]) -> CatalogOverrideFacts {
    let mut facts = CatalogOverrideFacts::default();
    let parsed: Vec<(String, &str, &str, Value)> = manifests
        .iter()
        .filter_map(|manifest| {
            let root = crate::workspaces::cargo_manifest_root(&manifest.path)?;
            let doc = toml::from_str::<Value>(&manifest.text).ok()?;
            Some((
                root.to_owned(),
                manifest.path.as_str(),
                manifest.text.as_str(),
                doc,
            ))
        })
        .collect();
    let manifest_roots: Vec<String> = parsed.iter().map(|(root, _, _, _)| root.clone()).collect();

    for (ws_root, ws_path, ws_text, ws_doc) in &parsed {
        let Some(ws_deps) = ws_doc
            .get("workspace")
            .and_then(|ws| ws.get("dependencies"))
            .and_then(Value::as_table)
        else {
            continue;
        };
        let Ok(manifest_repo_path) = RepoPath::new(*ws_path) else {
            continue;
        };
        let mut member_roots =
            crate::workspaces::workspace_members_under(ws_root, ws_text, &manifest_roots);
        if ws_doc.get("package").is_some() {
            member_roots.push(ws_root.clone());
        }
        let member_set: HashSet<&str> = member_roots.iter().map(String::as_str).collect();
        let mut inherited = HashSet::new();
        for (root, _, _, doc) in &parsed {
            if member_set.contains(root.as_str()) {
                collect_workspace_inherited_keys(doc, &mut inherited);
            }
        }
        for dep_key in ws_deps.keys() {
            let normalized = normalize_crate_name(dep_key);
            let used = inherited.contains(dep_key) || inherited.contains(&normalized);
            let mut targets = vec![dep_key.clone()];
            if normalized != *dep_key {
                targets.push(normalized);
            }
            facts.overrides.push(DependencyOverride {
                package_root: ws_root.clone(),
                manifest: manifest_repo_path.clone(),
                key: dep_key.clone(),
                targets,
                scope_roots: member_roots.clone(),
                check_mode: OverrideCheckMode::ManifestOnly,
                used,
                invalid_reason: None,
            });
        }
    }

    facts.normalize();
    facts
}

fn collect_workspace_inherited_keys(doc: &Value, out: &mut HashSet<String>) {
    for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
        collect_workspace_keys_from_table(doc.get(section), out);
    }
    if let Some(targets) = doc.get("target").and_then(Value::as_table) {
        for cfg_table in targets.values() {
            for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
                collect_workspace_keys_from_table(cfg_table.get(section), out);
            }
        }
    }
}

fn collect_workspace_keys_from_table(section: Option<&Value>, out: &mut HashSet<String>) {
    let Some(table) = section.and_then(Value::as_table) else {
        return;
    };
    for (raw_key, spec) in table {
        let Some(spec_table) = spec.as_table() else {
            continue;
        };
        if spec_table
            .get("workspace")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            out.insert(raw_key.clone());
            out.insert(normalize_crate_name(raw_key));
            if let Some(pkg) = spec_table.get("package").and_then(Value::as_str) {
                out.insert(pkg.to_owned());
                out.insert(normalize_crate_name(pkg));
            }
        }
    }
}
