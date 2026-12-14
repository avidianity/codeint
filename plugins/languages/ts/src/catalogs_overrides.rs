use std::collections::HashSet;

use codeint_model::language::Manifest;
use codeint_model::{
    CatalogEntry, CatalogOverrideFacts, CatalogReference, DependencyOverride, OverrideCheckMode,
    RepoPath,
};
use serde_json::Value;

use crate::package_links::PACKAGE_MANIFEST;
use crate::workspaces::{PNPM_WORKSPACE_MANIFEST, package_manifest_root};

pub(crate) const LOCKFILE_PATHS: [&str; 3] = ["package-lock.json", "pnpm-lock.yaml", "bun.lock"];

const DEP_SECTIONS: [&str; 4] = [
    "dependencies",
    "devDependencies",
    "optionalDependencies",
    "peerDependencies",
];

pub(crate) fn extract_catalog_override_facts(manifests: &[Manifest]) -> CatalogOverrideFacts {
    let mut facts = CatalogOverrideFacts::default();
    let lockfile_packages = collect_lockfile_packages(manifests);
    let parsed_packages: Vec<(&str, &str, Value)> = manifests
        .iter()
        .filter_map(|manifest| {
            let root = package_manifest_root(&manifest.path)?;
            let doc = serde_json::from_str::<Value>(&manifest.text).ok()?;
            Some((root, manifest.path.as_str(), doc))
        })
        .collect();
    let mut known_packages = lockfile_packages;
    for (_, _, doc) in &parsed_packages {
        if let Some(name) = doc.get("name").and_then(Value::as_str).map(str::trim)
            && !name.is_empty()
        {
            known_packages.insert(name.to_owned());
        }
    }

    if let Some(pnpm) = manifests
        .iter()
        .find(|manifest| manifest.path == PNPM_WORKSPACE_MANIFEST)
    {
        collect_pnpm_workspace_facts(&pnpm.text, &known_packages, &mut facts);
    }

    if let Some((_, _, root_doc)) = parsed_packages
        .iter()
        .find(|(_, path, _)| *path == PACKAGE_MANIFEST)
    {
        collect_root_package_facts(root_doc, &known_packages, &mut facts);
    }

    for (root, path, doc) in &parsed_packages {
        collect_catalog_references(root, path, doc, &mut facts.catalog_references);
    }

    facts.normalize();
    facts
}

fn collect_pnpm_workspace_facts(
    text: &str,
    known_packages: &HashSet<String>,
    facts: &mut CatalogOverrideFacts,
) {
    let Ok(doc) = serde_saphyr::from_str::<Value>(text) else {
        return;
    };
    let Some(table) = doc.as_object() else {
        return;
    };
    let Ok(manifest) = RepoPath::new(PNPM_WORKSPACE_MANIFEST) else {
        return;
    };
    if let Some(catalog) = table.get("catalog") {
        collect_catalog_map(&manifest, "default", catalog, &mut facts.catalog_entries);
    }
    if let Some(catalogs) = table.get("catalogs") {
        collect_named_catalogs(&manifest, catalogs, &mut facts.catalog_entries);
    }
    if let Some(overrides) = table.get("overrides") {
        collect_flat_overrides(
            &manifest,
            overrides,
            false,
            known_packages,
            &mut facts.overrides,
        );
    }
}

fn collect_root_package_facts(
    doc: &Value,
    known_packages: &HashSet<String>,
    facts: &mut CatalogOverrideFacts,
) {
    let Ok(manifest) = RepoPath::new(PACKAGE_MANIFEST) else {
        return;
    };
    collect_bun_catalogs(&manifest, doc, &mut facts.catalog_entries);
    if let Some(workspaces) = doc.get("workspaces") {
        collect_bun_catalogs(&manifest, workspaces, &mut facts.catalog_entries);
    }
    if let Some(overrides) = doc.get("overrides") {
        collect_nested_overrides(
            &manifest,
            overrides,
            &[],
            known_packages,
            &mut facts.overrides,
        );
    }
    if let Some(resolutions) = doc.get("resolutions") {
        collect_flat_overrides(
            &manifest,
            resolutions,
            true,
            known_packages,
            &mut facts.overrides,
        );
    }
    if let Some(pnpm_overrides) = doc.get("pnpm").and_then(|pnpm| pnpm.get("overrides")) {
        collect_flat_overrides(
            &manifest,
            pnpm_overrides,
            false,
            known_packages,
            &mut facts.overrides,
        );
    }
}

fn collect_bun_catalogs(manifest: &RepoPath, container: &Value, out: &mut Vec<CatalogEntry>) {
    if let Some(catalog) = container.get("catalog") {
        collect_catalog_map(manifest, "default", catalog, out);
    }
    if let Some(catalogs) = container.get("catalogs") {
        collect_named_catalogs(manifest, catalogs, out);
    }
}

fn collect_named_catalogs(manifest: &RepoPath, value: &Value, out: &mut Vec<CatalogEntry>) {
    let Some(map) = value.as_object() else {
        return;
    };
    for (catalog_name, entries) in map {
        let name = catalog_name.trim();
        if !name.is_empty() {
            collect_catalog_map(manifest, name, entries, out);
        }
    }
}

fn collect_catalog_map(
    manifest: &RepoPath,
    catalog_name: &str,
    value: &Value,
    out: &mut Vec<CatalogEntry>,
) {
    let Some(entries) = value.as_object() else {
        return;
    };
    for (raw_dep, _) in entries {
        let dep = raw_dep.trim();
        if dep.is_empty() {
            continue;
        }
        out.push(CatalogEntry {
            package_root: String::new(),
            manifest: manifest.clone(),
            catalog: catalog_name.to_owned(),
            dependency: dep.to_owned(),
        });
    }
}

fn collect_catalog_references(
    root: &str,
    manifest_path: &str,
    doc: &Value,
    out: &mut Vec<CatalogReference>,
) {
    let Ok(manifest) = RepoPath::new(manifest_path) else {
        return;
    };
    for section in DEP_SECTIONS {
        let Some(entries) = doc.get(section).and_then(Value::as_object) else {
            continue;
        };
        for (raw_name, spec) in entries {
            let Some(version) = spec.as_str() else {
                continue;
            };
            let Some(rest) = version.trim().strip_prefix("catalog:") else {
                continue;
            };
            let name = raw_name.trim();
            if name.is_empty() {
                continue;
            }
            let catalog_name = rest.trim();
            let catalog = if catalog_name.is_empty() {
                "default".to_owned()
            } else {
                catalog_name.to_owned()
            };
            out.push(CatalogReference {
                package_root: root.to_owned(),
                manifest: manifest.clone(),
                catalog,
                dependency: name.to_owned(),
            });
        }
    }
}

fn collect_flat_overrides(
    manifest: &RepoPath,
    value: &Value,
    allow_slash_and_glob: bool,
    known_packages: &HashSet<String>,
    out: &mut Vec<DependencyOverride>,
) {
    let Some(map) = value.as_object() else {
        return;
    };
    for (raw_key, spec) in map {
        let value_error = validate_override_string(spec);
        let parsed = parse_override_key(raw_key, allow_slash_and_glob);
        push_override(manifest, raw_key, parsed, value_error, known_packages, out);
    }
}

fn collect_nested_overrides(
    manifest: &RepoPath,
    value: &Value,
    prefix: &[String],
    known_packages: &HashSet<String>,
    out: &mut Vec<DependencyOverride>,
) {
    let Some(map) = value.as_object() else {
        return;
    };
    for (raw_key, spec) in map {
        let display_key = join_nested_key(prefix, raw_key);
        if raw_key == "." && !prefix.is_empty() {
            let value_error = validate_override_string(spec);
            let parsed = parse_nested_prefix(prefix);
            push_override(
                manifest,
                &display_key,
                parsed,
                value_error,
                known_packages,
                out,
            );
            continue;
        }
        let mut next_prefix = prefix.to_vec();
        next_prefix.push(raw_key.clone());
        match spec {
            Value::Object(nested) if nested.is_empty() => {
                push_override(
                    manifest,
                    &display_key,
                    Err("override object is empty".to_owned()),
                    None,
                    known_packages,
                    out,
                );
            }
            Value::Object(_) => {
                collect_nested_overrides(manifest, spec, &next_prefix, known_packages, out);
            }
            _ => {
                let value_error = validate_override_string(spec);
                let parsed = parse_nested_prefix(&next_prefix);
                push_override(
                    manifest,
                    &display_key,
                    parsed,
                    value_error,
                    known_packages,
                    out,
                );
            }
        }
    }
}

fn join_nested_key(prefix: &[String], key: &str) -> String {
    if prefix.is_empty() {
        key.to_owned()
    } else if key == "." {
        prefix.join(">")
    } else {
        format!("{}>{key}", prefix.join(">"))
    }
}

fn parse_nested_prefix(segments: &[String]) -> Result<Vec<String>, String> {
    let mut targets = Vec::new();
    for segment in segments {
        let parsed = parse_override_key(segment, false)?;
        targets.extend(parsed);
    }
    Ok(targets)
}

fn validate_override_string(spec: &Value) -> Option<String> {
    match spec.as_str() {
        Some(text) if !text.trim().is_empty() => None,
        Some(_) => Some("override version cannot be empty".to_owned()),
        None => Some("override value must be a version string".to_owned()),
    }
}

fn push_override(
    manifest: &RepoPath,
    key: &str,
    parsed: Result<Vec<String>, String>,
    value_error: Option<String>,
    known_packages: &HashSet<String>,
    out: &mut Vec<DependencyOverride>,
) {
    let (targets, invalid_reason) = match (parsed, value_error) {
        (Err(reason), _) => (Vec::new(), Some(reason)),
        (Ok(_), Some(reason)) => (Vec::new(), Some(reason)),
        (Ok(targets), None) => (targets, None),
    };
    let used = invalid_reason.is_none()
        && targets
            .iter()
            .any(|target| known_packages.contains(target.as_str()));
    out.push(DependencyOverride {
        package_root: String::new(),
        manifest: manifest.clone(),
        key: key.to_owned(),
        targets,
        scope_roots: Vec::new(),
        check_mode: OverrideCheckMode::WorkspaceDeclaredOrImported,
        used,
        invalid_reason,
    });
}

fn parse_override_key(raw: &str, allow_slash_and_glob: bool) -> Result<Vec<String>, String> {
    if raw.is_empty() || raw.trim() != raw {
        return Err("override key must not be empty or have surrounding whitespace".to_owned());
    }
    let mut targets = Vec::new();
    for part in raw.split('>') {
        let segment = part.trim();
        if segment.is_empty() {
            return Err("empty selector segment".to_owned());
        }
        if allow_slash_and_glob {
            parse_resolution_segment(segment, &mut targets)?;
        } else {
            targets.push(parse_package_selector(segment)?);
        }
    }
    if targets.is_empty() {
        return Err("override key names no package".to_owned());
    }
    Ok(targets)
}

fn parse_resolution_segment(segment: &str, targets: &mut Vec<String>) -> Result<(), String> {
    let pieces: Vec<&str> = segment.split('/').collect();
    let mut index = 0;
    while index < pieces.len() {
        let piece = pieces[index];
        if piece.is_empty() {
            return Err("empty path segment in resolution key".to_owned());
        }
        if piece == "**" {
            index += 1;
            continue;
        }
        if piece.starts_with('@') {
            let Some(next) = pieces.get(index + 1) else {
                return Err("scoped package selector is missing its package name".to_owned());
            };
            let combined = format!("{piece}/{next}");
            targets.push(parse_package_selector(&combined)?);
            index += 2;
            continue;
        }
        targets.push(parse_package_selector(piece)?);
        index += 1;
    }
    Ok(())
}

fn parse_package_selector(selector: &str) -> Result<String, String> {
    let (name, version) = split_package_and_version(selector)?;
    if let Some(ver) = version
        && (ver.is_empty() || ver.contains('@'))
    {
        return Err("invalid version specifier in override key".to_owned());
    }
    validate_package_name(name)?;
    Ok(name.to_owned())
}

fn split_package_and_version(selector: &str) -> Result<(&str, Option<&str>), String> {
    if let Some(after_at) = selector.strip_prefix('@') {
        let Some(slash) = after_at.find('/') else {
            return Err("scoped package selector must include '/'".to_owned());
        };
        let rest_start = 1 + slash + 1;
        let rest = &selector[rest_start..];
        if let Some(at_pos) = rest.find('@') {
            let name = &selector[..rest_start + at_pos];
            let version = &rest[at_pos + 1..];
            return Ok((name, Some(version)));
        }
        return Ok((selector, None));
    }
    if let Some((name, version)) = selector.split_once('@') {
        return Ok((name, Some(version)));
    }
    Ok((selector, None))
}

fn validate_package_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("package name in override key is empty".to_owned());
    }
    if let Some(rest) = name.strip_prefix('@') {
        let Some((scope, pkg)) = rest.split_once('/') else {
            return Err("scoped package name must have scope and name".to_owned());
        };
        if !is_valid_name_part(scope) || !is_valid_name_part(pkg) {
            return Err(format!("invalid package name {name:?}"));
        }
        return Ok(());
    }
    if !is_valid_name_part(name) {
        return Err(format!("invalid package name {name:?}"));
    }
    Ok(())
}

fn is_valid_name_part(part: &str) -> bool {
    !part.is_empty()
        && !part.starts_with('.')
        && !part.starts_with('_')
        && part
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~'))
}

fn collect_lockfile_packages(manifests: &[Manifest]) -> HashSet<String> {
    let mut packages = HashSet::new();
    for manifest in manifests {
        match manifest.path.as_str() {
            "package-lock.json" => collect_npm_lock_packages(&manifest.text, &mut packages),
            "pnpm-lock.yaml" => collect_pnpm_lock_packages(&manifest.text, &mut packages),
            "bun.lock" => collect_bun_lock_packages(&manifest.text, &mut packages),
            _ => {}
        }
    }
    packages
}

fn collect_npm_lock_packages(text: &str, out: &mut HashSet<String>) {
    let Ok(doc) = serde_json::from_str::<Value>(text) else {
        return;
    };
    if let Some(packages) = doc.get("packages").and_then(Value::as_object) {
        for key in packages.keys() {
            if let Some((_, name)) = key.rsplit_once("node_modules/")
                && !name.is_empty()
            {
                out.insert(name.to_owned());
            }
        }
    }
    if let Some(deps) = doc.get("dependencies").and_then(Value::as_object) {
        collect_npm_v1_deps(deps, out);
    }
}

fn collect_npm_v1_deps(deps: &serde_json::Map<String, Value>, out: &mut HashSet<String>) {
    for (name, entry) in deps {
        if !name.is_empty() {
            out.insert(name.clone());
        }
        if let Some(nested) = entry.get("dependencies").and_then(Value::as_object) {
            collect_npm_v1_deps(nested, out);
        }
    }
}

fn collect_pnpm_lock_packages(text: &str, out: &mut HashSet<String>) {
    let mut in_packages = false;
    for line in text.lines() {
        if !line.starts_with(' ') && !line.starts_with('\t') && !line.is_empty() {
            in_packages = line.trim_end() == "packages:";
            continue;
        }
        if !in_packages {
            continue;
        }
        let Some(rest) = line.strip_prefix("  ") else {
            continue;
        };
        if rest.starts_with(' ') || rest.starts_with('#') {
            continue;
        }
        let Some(raw_key) = rest.strip_suffix(':') else {
            continue;
        };
        let key = raw_key
            .trim()
            .trim_matches('\'')
            .trim_matches('"')
            .trim_start_matches('/');
        if let Ok((name, _)) = split_package_and_version(key)
            && !name.is_empty()
        {
            out.insert(name.to_owned());
        }
    }
}

fn collect_bun_lock_packages(text: &str, out: &mut HashSet<String>) {
    let cleaned = strip_json_trailing_commas(text);
    let Ok(doc) = serde_json::from_str::<Value>(&cleaned) else {
        return;
    };
    let Some(packages) = doc.get("packages").and_then(Value::as_object) else {
        return;
    };
    for key in packages.keys() {
        if let Ok((name, _)) = split_package_and_version(key)
            && !name.is_empty()
        {
            out.insert(name.to_owned());
        }
    }
}

fn strip_json_trailing_commas(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut in_string = false;
    let mut escaped = false;
    for (index, ch) in text.char_indices() {
        if in_string {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        if ch == '"' {
            in_string = true;
            out.push(ch);
            continue;
        }
        if ch == ',' && next_non_ws_is_closer(bytes, index + 1) {
            continue;
        }
        out.push(ch);
    }
    out
}

fn next_non_ws_is_closer(bytes: &[u8], mut index: usize) -> bool {
    while index < bytes.len() {
        let byte = bytes[index];
        if !byte.is_ascii_whitespace() {
            return matches!(byte, b'}' | b']');
        }
        index += 1;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::{extract_catalog_override_facts, parse_override_key};
    use codeint_model::language::Manifest;

    #[test]
    fn parse_override_key_accepts_valid_and_rejects_broken_selectors() {
        assert_eq!(
            parse_override_key("lodash", false),
            Ok(vec!["lodash".to_owned()])
        );
        assert_eq!(
            parse_override_key("@scope/pkg@^1.2.3", false),
            Ok(vec!["@scope/pkg".to_owned()])
        );
        assert_eq!(
            parse_override_key("foo@^1.0.0>@bar/baz@2.0.0", false),
            Ok(vec!["foo".to_owned(), "@bar/baz".to_owned()])
        );
        assert_eq!(
            parse_override_key("parent/**/@scope/child@^1.0.0", true),
            Ok(vec!["parent".to_owned(), "@scope/child".to_owned()])
        );
        assert!(parse_override_key("", false).is_err());
        assert!(parse_override_key("foo>>bar", false).is_err());
        assert!(parse_override_key("foo@", false).is_err());
        assert!(parse_override_key("@scope", false).is_err());
        assert!(parse_override_key("bad name", false).is_err());
    }

    #[test]
    fn extracts_pnpm_and_bun_catalogs_and_overrides() {
        let manifests = vec![
            Manifest {
                path: "pnpm-workspace.yaml".to_owned(),
                text: "packages:\n  - packages/*\ncatalog:\n  zod: '^3.0.0'\ncatalogs:\n  ui:\n    clsx: '^2.0.0'\noverrides:\n  'bad>>key': '1.0.0'\n".to_owned(),
            },
            Manifest {
                path: "packages/app/package.json".to_owned(),
                text: r#"{"name":"app","dependencies":{"zod":"catalog:","clsx":"catalog:ui"}}"#.to_owned(),
            },
        ];
        let facts = extract_catalog_override_facts(&manifests);
        assert_eq!(facts.catalog_entries.len(), 2);
        assert_eq!(facts.catalog_references.len(), 2);
        assert_eq!(facts.overrides.len(), 1);
        assert!(facts.overrides[0].invalid_reason.is_some());
    }
}
