use std::collections::{HashMap, HashSet};

use serde_json::Value;

pub(crate) const PACKAGE_MANIFEST: &str = "package.json";

pub(crate) struct PackageLink {
    pub(crate) name: String,
    pub(crate) folder: String,
}

pub(crate) fn links_for_members<'manifest, T>(
    mut manifests: impl Iterator<Item = (&'manifest str, T)> + Clone,
    members: &[String],
    package_name: impl Fn(T) -> Option<String>,
) -> Vec<PackageLink> {
    let members: HashSet<&str> = members.iter().map(String::as_str).collect();
    let mut folders_by_name: HashMap<String, Vec<&str>> = HashMap::new();
    for (path, manifest) in manifests.clone() {
        let Some(folder) = path
            .strip_suffix(PACKAGE_MANIFEST)
            .and_then(|folder| folder.strip_suffix('/'))
        else {
            continue;
        };
        if !members.contains(folder) {
            continue;
        }
        if let Some(name) = package_name(manifest) {
            folders_by_name.entry(name).or_default().push(folder);
        }
    }
    let mut links: Vec<PackageLink> = folders_by_name
        .iter()
        .filter_map(|(name, folders)| match folders.as_slice() {
            [folder] => Some(PackageLink {
                name: name.clone(),
                folder: (*folder).to_owned(),
            }),
            _ => None,
        })
        .collect();
    if let Some((_, root)) = manifests.find(|(path, _)| *path == PACKAGE_MANIFEST)
        && let Some(name) = package_name(root)
        && !folders_by_name.contains_key(&name)
    {
        links.push(PackageLink {
            name,
            folder: String::new(),
        });
    }
    links.sort_by(|left, right| left.name.cmp(&right.name));
    links
}

pub(crate) fn name_from_text(text: &str) -> Option<String> {
    name_from_doc(&serde_json::from_str(text).ok()?)
}

pub(crate) fn name_from_doc(manifest: &Value) -> Option<String> {
    let name = manifest.get("name")?.as_str()?;
    is_package_name(name).then(|| name.to_owned())
}

pub(super) fn is_package_name(name: &str) -> bool {
    let valid = |segment: &str| !segment.is_empty() && segment != "." && segment != "..";
    match name.split_once('/') {
        Some((scope, package)) => {
            !package.contains('/') && scope.starts_with('@') && valid(&scope[1..]) && valid(package)
        }
        None => !name.starts_with('@') && valid(name),
    }
}
