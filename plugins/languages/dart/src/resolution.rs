use std::collections::{HashMap, HashSet};

use codeint_model::language::{ImportRequest, Manifest, PackageFrameworkProfiles, Resolution};
use codeint_model::scan::{RelativeFileResolution, find_manifests, resolve_relative_file};
use serde::Deserialize;

use crate::dependencies::normalize_pub_name;
use crate::frameworks::{fallback_package_import, is_virtual_generated_import};
use crate::workspaces::PUBSPEC_MANIFEST;

#[cfg(test)]
mod tests;

#[derive(Deserialize)]
struct PackageHeader {
    name: Option<String>,
}

pub(crate) fn find_pubspecs<P: AsRef<str>>(repository_paths: &[P]) -> Vec<String> {
    let mut found = find_manifests(repository_paths, PUBSPEC_MANIFEST);
    for path in repository_paths {
        let raw = path.as_ref();
        if crate::tool_configs::is_dart_tool_config(raw) {
            found.push(raw.to_owned());
        }
    }
    found
}

pub(crate) fn resolve_dart_imports<P: AsRef<str>>(
    paths: &[P],
    manifests: &[Manifest],
    requests: &[ImportRequest],
    package_profiles: &[PackageFrameworkProfiles],
) -> Vec<Resolution> {
    let files: HashSet<String> = paths.iter().map(|path| path.as_ref().to_owned()).collect();
    let packages = collect_package_roots(manifests);
    requests
        .iter()
        .map(|req| {
            let active = codeint_model::active_profiles_for_path(package_profiles, &req.importer);
            resolve_one(&files, &packages, req, active)
        })
        .collect()
}

fn collect_package_roots(manifests: &[Manifest]) -> HashMap<String, String> {
    let suffix = format!("/{PUBSPEC_MANIFEST}");
    let mut roots = HashMap::new();
    for manifest in manifests {
        if manifest.path != PUBSPEC_MANIFEST && !manifest.path.ends_with(&suffix) {
            continue;
        }
        let Ok(Some(header)) = serde_saphyr::from_str::<Option<PackageHeader>>(&manifest.text)
        else {
            continue;
        };
        let Some(name) = header.name.map(|n| normalize_pub_name(&n)) else {
            continue;
        };
        if name.is_empty() {
            continue;
        }
        let dir = manifest.path.strip_suffix(&suffix).unwrap_or("").to_owned();
        roots.insert(name, dir);
    }
    roots
}

fn resolve_one(
    files: &HashSet<String>,
    packages: &HashMap<String, String>,
    request: &ImportRequest,
    active_profiles: &[String],
) -> Resolution {
    let spec = request.specifier.as_str();
    if spec.starts_with("dart:") {
        return Resolution::Builtin;
    }
    if let Some(pkg_rest) = spec.strip_prefix("package:") {
        let resolved = resolve_package_uri(files, packages, &request.importer, pkg_rest);
        if matches!(resolved, Resolution::External(_))
            && let Some(fallback) = fallback_package_import(
                active_profiles,
                files,
                packages,
                &request.importer,
                pkg_rest,
            )
        {
            return fallback;
        }
        return resolved;
    }
    match resolve_relative_file(files, &request.importer, spec, false) {
        RelativeFileResolution::Resolved(path) => Resolution::Resolved(vec![path]),
        RelativeFileResolution::Ignored => Resolution::Builtin,
        RelativeFileResolution::Unresolved(_)
            if is_virtual_generated_import(active_profiles, spec) =>
        {
            Resolution::Builtin
        }
        RelativeFileResolution::Unresolved(reason) => Resolution::Unresolved(reason),
    }
}

fn resolve_package_uri(
    files: &HashSet<String>,
    packages: &HashMap<String, String>,
    importer: &str,
    pkg_rest: &str,
) -> Resolution {
    let (raw_pkg, rel_opt) = match pkg_rest.split_once('/') {
        Some((pkg, rel)) => (pkg, Some(rel)),
        None => (pkg_rest, None),
    };
    let pkg_name = normalize_pub_name(raw_pkg);
    if !codeint_model::is_valid_external_package_name(&pkg_name) {
        return Resolution::Unresolved(format!("malformed Dart package URI package:{pkg_rest:?}"));
    }
    let Some(pkg_dir) = packages.get(&pkg_name) else {
        return Resolution::External(pkg_name);
    };
    let Some(rel_path) = rel_opt.filter(|rel| !rel.is_empty()) else {
        return Resolution::Unresolved(format!(
            "no file of the repository matches package:{pkg_rest:?}"
        ));
    };
    let candidate = if pkg_dir.is_empty() {
        format!("lib/{rel_path}")
    } else {
        format!("{pkg_dir}/lib/{rel_path}")
    };
    if files.contains(&candidate) {
        if candidate == importer {
            Resolution::Builtin
        } else {
            Resolution::Resolved(vec![candidate])
        }
    } else {
        Resolution::Unresolved(format!(
            "no file of the repository matches package:{pkg_rest:?}"
        ))
    }
}

#[cfg(test)]
pub(crate) fn resolve_all(
    paths: &[String],
    manifests: &[Manifest],
    requests: &[ImportRequest],
) -> Vec<Resolution> {
    resolve_dart_imports(paths, manifests, requests, &[])
}
