use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, VecDeque};

use codeint_model::language::Manifest;
use codeint_model::scan::manifest_root_excluding;
use globset::GlobSet;
use serde_json::Value;

use super::join_dir;
use crate::dependencies::normalize_composer_name;
use crate::workspaces::{COMPOSER_MANIFEST, local_path_repositories};

pub(super) struct Psr4Rule {
    pub(super) prefix: String,
    pub(super) dirs: Vec<String>,
}

pub(super) struct ComposerAutoload {
    rules_by_root: HashMap<String, Vec<Psr4Rule>>,
    consumers_by_package: HashMap<String, Vec<String>>,
}

impl ComposerAutoload {
    pub(super) fn new(manifests: &[Manifest]) -> Self {
        let packages: BTreeMap<&str, Value> = manifests
            .iter()
            .filter_map(|manifest| {
                let root = manifest_root_excluding(&manifest.path, COMPOSER_MANIFEST, &["vendor"])?;
                let document = serde_json::from_str(&manifest.text).ok()?;
                Some((root, document))
            })
            .collect();
        let path_repositories: HashMap<&str, GlobSet> = packages
            .iter()
            .filter_map(
                |(&root, document)| match local_path_repositories(document, root) {
                    Ok(Some(repositories)) => Some((root, repositories)),
                    Ok(None) | Err(_) => None,
                },
            )
            .collect();
        let mut rules_by_root = HashMap::new();
        let mut consumers_by_package: HashMap<String, Vec<String>> = HashMap::new();
        for (&root, document) in &packages {
            let mut rules = Vec::new();
            collect_rules(root, document, "autoload", &mut rules);
            collect_rules(root, document, "autoload-dev", &mut rules);
            let repositories = path_repositories
                .get(root)
                .into_iter()
                .chain(workspace_repositories(root, &path_repositories));
            for (path, package) in path_dependencies(root, document, &packages, repositories) {
                collect_rules(path, package, "autoload", &mut rules);
                consumers_by_package
                    .entry(path.to_owned())
                    .or_default()
                    .push(root.to_owned());
            }
            rules.sort_by_key(|rule| Reverse(rule.prefix.len()));
            rules_by_root.insert(root.to_owned(), rules);
        }
        Self {
            rules_by_root,
            consumers_by_package,
        }
    }

    pub(super) fn importer_root<'a>(&self, mut importer: &'a str) -> &'a str {
        while let Some((parent, _)) = importer.rsplit_once('/') {
            if self.rules_by_root.contains_key(parent) {
                return parent;
            }
            importer = parent;
        }
        ""
    }

    pub(super) fn rules_for_package<'a>(
        &'a self,
        root: &'a str,
    ) -> impl Iterator<Item = &'a [Psr4Rule]> {
        let consumers = self.consumers_by_package.get(root).into_iter().flatten();
        std::iter::once(root)
            .chain(consumers.map(String::as_str))
            .filter_map(|root| self.rules_by_root.get(root).map(Vec::as_slice))
    }
}

fn workspace_repositories<'a>(
    root: &str,
    repositories: &'a HashMap<&str, GlobSet>,
) -> Option<&'a GlobSet> {
    let mut directory = root;
    while !directory.is_empty() {
        directory = directory.rsplit_once('/').map_or("", |(parent, _)| parent);
        if let Some(repositories) = repositories.get(directory)
            && repositories.is_match(root)
        {
            return Some(repositories);
        }
    }
    None
}

fn path_dependencies<'a>(
    root: &str,
    document: &Value,
    packages: &'a BTreeMap<&str, Value>,
    repositories: impl Iterator<Item = &'a GlobSet>,
) -> Vec<(&'a str, &'a Value)> {
    let mut available = HashMap::new();
    let mut matches = Vec::new();
    for (repository_group, repositories) in repositories.enumerate() {
        for (&path, package) in packages {
            repositories.matches_into(path, &mut matches);
            if path != root
                && let Some(&repository) = matches.first()
                && let Some(name) = package.get("name").and_then(Value::as_str)
                && let Some(name) = normalize_composer_name(name)
            {
                let rank = (repository_group, repository);
                let selected = available.entry(name).or_insert((rank, path, package));
                if rank < selected.0 {
                    *selected = (rank, path, package);
                }
            }
        }
    }

    let mut pending: VecDeque<_> = dependency_names(document, "require")
        .chain(dependency_names(document, "require-dev"))
        .collect();
    let mut dependencies = Vec::new();
    while let Some(name) = pending.pop_front() {
        if let Some((_, path, package)) = available.remove(&name) {
            dependencies.push((path, package));
            pending.extend(dependency_names(package, "require"));
        }
    }
    dependencies
}

fn dependency_names<'a>(document: &'a Value, section: &str) -> impl Iterator<Item = String> + 'a {
    document
        .get(section)
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|entries| entries.keys())
        .map(String::as_str)
        .filter_map(normalize_composer_name)
}

fn collect_rules(root: &str, document: &Value, section: &str, rules: &mut Vec<Psr4Rule>) {
    let Some(map) = document
        .get(section)
        .and_then(|value| value.get("psr-4"))
        .and_then(Value::as_object)
    else {
        return;
    };
    for (ns, target) in map {
        let prefix = ns.trim_start_matches('\\').to_owned();
        let dirs = match target {
            Value::String(dir) => vec![join_dir(root, dir)],
            Value::Array(dirs) => dirs
                .iter()
                .filter_map(Value::as_str)
                .map(|dir| join_dir(root, dir))
                .collect(),
            _ => Vec::new(),
        };
        if !prefix.is_empty() && !dirs.is_empty() {
            rules.push(Psr4Rule { prefix, dirs });
        }
    }
}
