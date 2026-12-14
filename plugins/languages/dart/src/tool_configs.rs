#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap, HashSet};

use codeint_model::language::{DeclaredDep, DependencyManifestOwner, Manifest, PackageDependency};
use codeint_model::scan::{
    filter_declared_used_dependencies, manifest_root_excluding, owning_package_root,
    sort_package_roots,
};
use serde::Deserialize;
use serde::de::IgnoredAny;

use crate::dependencies::normalize_pub_name;

pub(crate) const ANALYSIS_OPTIONS_MANIFEST: &str = "analysis_options.yaml";
pub(crate) const BUILD_YAML_MANIFEST: &str = "build.yaml";
const EXCLUDED_DIRS: [&str; 2] = ["vendor", ".dart_tool"];

#[derive(Deserialize)]
#[serde(untagged)]
enum StringOrVec {
    One(String),
    Many(Vec<String>),
}

impl StringOrVec {
    fn as_slice(&self) -> Vec<&str> {
        match self {
            Self::One(item) => vec![item.as_str()],
            Self::Many(items) => items.iter().map(String::as_str).collect(),
        }
    }
}

#[derive(Deserialize)]
struct AnalysisOptionsManifest {
    include: Option<StringOrVec>,
    analyzer: Option<AnalyzerSection>,
}

#[derive(Deserialize)]
struct AnalyzerSection {
    plugins: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct BuildYamlManifest {
    targets: Option<BTreeMap<String, BuildTarget>>,
    global_options: Option<BTreeMap<String, IgnoredAny>>,
    builders: Option<BTreeMap<String, BuilderDef>>,
}

#[derive(Deserialize)]
struct BuildTarget {
    builders: Option<BTreeMap<String, IgnoredAny>>,
}

#[derive(Deserialize)]
struct BuilderDef {
    runs_before: Option<Vec<String>>,
}

pub(crate) fn is_dart_tool_config(path: &str) -> bool {
    is_config(path, ANALYSIS_OPTIONS_MANIFEST) || is_config(path, BUILD_YAML_MANIFEST)
}

fn is_config(path: &str, name: &str) -> bool {
    manifest_root_excluding(path, name, &EXCLUDED_DIRS).is_some()
}

pub(crate) fn extract_manifest_used_dependencies(
    manifests: &[Manifest],
    dependency_manifests: &[DependencyManifestOwner],
    declared: &[DeclaredDep],
) -> Vec<PackageDependency> {
    if dependency_manifests.is_empty() || declared.is_empty() {
        return Vec::new();
    }
    let sorted_roots = sort_package_roots(
        dependency_manifests
            .iter()
            .map(|owner| owner.package_root.as_str()),
    );
    let mut candidates_by_root: HashMap<&str, HashSet<String>> = HashMap::new();
    for manifest in manifests {
        let Some(owner) = owning_package_root(&manifest.path, &sorted_roots) else {
            continue;
        };
        if is_config(&manifest.path, ANALYSIS_OPTIONS_MANIFEST) {
            collect_analysis_options(&manifest.text, candidates_by_root.entry(owner).or_default());
        } else if is_config(&manifest.path, BUILD_YAML_MANIFEST) {
            collect_build_yaml(&manifest.text, candidates_by_root.entry(owner).or_default());
        }
    }
    filter_declared_used_dependencies(declared, &candidates_by_root)
}

fn collect_analysis_options(text: &str, out: &mut HashSet<String>) {
    let Ok(Some(doc)) = serde_saphyr::from_str::<Option<AnalysisOptionsManifest>>(text) else {
        return;
    };
    let includes = doc
        .include
        .as_ref()
        .map(StringOrVec::as_slice)
        .unwrap_or_default();
    for pkg in includes.into_iter().filter_map(extract_package_include) {
        insert_non_empty_pub_name(pkg, out);
    }
    let plugins = doc
        .analyzer
        .and_then(|section| section.plugins)
        .unwrap_or_default();
    for plugin in plugins {
        insert_non_empty_pub_name(&plugin, out);
    }
}

fn extract_package_include(raw: &str) -> Option<&str> {
    raw.trim().strip_prefix("package:")?.split('/').next()
}

fn insert_non_empty_pub_name(raw: &str, out: &mut HashSet<String>) {
    let name = normalize_pub_name(raw);
    if !name.is_empty() {
        out.insert(name);
    }
}

fn collect_build_yaml(text: &str, out: &mut HashSet<String>) {
    out.insert("build_runner".to_owned());
    let Ok(Some(doc)) = serde_saphyr::from_str::<Option<BuildYamlManifest>>(text) else {
        return;
    };
    let target_keys = doc
        .targets
        .into_iter()
        .flat_map(BTreeMap::into_values)
        .filter_map(|target| target.builders)
        .flat_map(BTreeMap::into_keys);
    let global_keys = doc.global_options.into_iter().flat_map(BTreeMap::into_keys);
    let runs_before_keys = doc
        .builders
        .into_iter()
        .flat_map(BTreeMap::into_values)
        .filter_map(|builder| builder.runs_before)
        .flatten();
    for key in target_keys.chain(global_keys).chain(runs_before_keys) {
        insert_builder_package(&key, out);
    }
}

fn insert_builder_package(raw: &str, out: &mut HashSet<String>) {
    let pkg = raw.split([':', '|']).next().unwrap_or(raw);
    insert_non_empty_pub_name(pkg, out);
}
