use std::collections::{HashMap, HashSet};

use codeint_model::RepoPath;
use codeint_model::language::{ImportRequest, Manifest, PackageFrameworkProfiles, Resolution};

use crate::dependencies::{is_requirements_file, normalize_pep503};
use crate::frameworks::{fallback_import_roots, has_ignored_dir};
use crate::imports::split_from_specifier;
use crate::stdlib::is_stdlib_module;

#[cfg(test)]
mod tests;

#[derive(Default)]
struct ModuleIndex {
    modules: HashMap<String, String>,
    roots: Vec<String>,
}

pub(crate) fn find_python_manifests<P: AsRef<str>>(repository_paths: &[P]) -> Vec<String> {
    repository_paths
        .iter()
        .map(AsRef::as_ref)
        .filter(|path| {
            if has_ignored_dir(path) {
                return false;
            }
            let file_name = path.rsplit_once('/').map_or(*path, |(_, name)| name);
            file_name == "pyproject.toml"
                || file_name == "setup.cfg"
                || file_name == "Pipfile"
                || is_requirements_file(file_name)
        })
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
pub(crate) fn resolve_all(
    repository_paths: &[String],
    manifests: &[Manifest],
    requests: &[ImportRequest],
) -> Vec<Resolution> {
    let paths: Vec<RepoPath> = repository_paths
        .iter()
        .map(|path| RepoPath::new(path).expect("valid test repo path"))
        .collect();
    resolve_with_profiles(&paths, manifests, requests, &[])
}

pub(crate) fn resolve_with_profiles(
    repository_paths: &[RepoPath],
    manifests: &[Manifest],
    requests: &[ImportRequest],
    package_profiles: &[PackageFrameworkProfiles],
) -> Vec<Resolution> {
    let py_files: HashSet<String> = repository_paths
        .iter()
        .map(RepoPath::as_str)
        .filter(|path| path.ends_with(".py"))
        .map(str::to_owned)
        .collect();
    let module_index = build_module_index(&py_files, manifests);
    let empty_fallback = ModuleIndex::default();
    let mut fallback_cache: HashMap<&[String], ModuleIndex> = HashMap::new();
    requests
        .iter()
        .map(|req| {
            let active = codeint_model::active_profiles_for_path(package_profiles, &req.importer);
            let fallback_index = if active.is_empty() {
                &empty_fallback
            } else {
                fallback_cache.entry(active).or_insert_with(|| {
                    let extra_roots = fallback_import_roots(active, repository_paths, manifests);
                    build_module_index_for_roots(&py_files, extra_roots)
                })
            };
            resolve_one(
                &py_files,
                &module_index,
                fallback_index,
                &req.importer,
                &req.specifier,
            )
        })
        .collect()
}

fn build_module_index(py_files: &HashSet<String>, manifests: &[Manifest]) -> ModuleIndex {
    let mut roots = vec![String::new(), "src".to_owned()];
    for manifest in manifests {
        if let Some(dir) = manifest.path.strip_suffix("/pyproject.toml") {
            roots.push(dir.to_owned());
            roots.push(format!("{dir}/src"));
        }
    }
    build_module_index_for_roots(py_files, roots)
}

fn build_module_index_for_roots(py_files: &HashSet<String>, roots: Vec<String>) -> ModuleIndex {
    let mut sorted_files: Vec<&String> = py_files.iter().collect();
    sorted_files.sort();
    let mut modules = HashMap::new();
    for root in &roots {
        let prefix = if root.is_empty() {
            String::new()
        } else {
            format!("{root}/")
        };
        for file in &sorted_files {
            let Some(rel) = file.strip_prefix(&prefix) else {
                continue;
            };
            if let Some(module) = path_to_module(rel) {
                modules.entry(module).or_insert_with(|| (*file).clone());
            }
        }
    }
    ModuleIndex { modules, roots }
}

fn path_to_module(rel: &str) -> Option<String> {
    if rel == "__init__.py" {
        return None;
    }
    if let Some(pkg) = rel.strip_suffix("/__init__.py") {
        return Some(pkg.replace('/', "."));
    }
    rel.strip_suffix(".py").map(|stem| stem.replace('/', "."))
}

fn resolve_one(
    py_files: &HashSet<String>,
    module_index: &ModuleIndex,
    fallback_index: &ModuleIndex,
    importer: &str,
    specifier: &str,
) -> Resolution {
    let (module, names) = split_from_specifier(specifier)
        .map_or((specifier, None), |(module, names)| (module, Some(names)));
    if module.starts_with('.') {
        return resolve_relative(py_files, importer, module, names);
    }
    if let Some(names) = names {
        return resolve_absolute_from(
            py_files,
            module_index
                .roots
                .iter()
                .chain(&fallback_index.roots)
                .cloned()
                .collect(),
            importer,
            module,
            names,
            classify_external(module, specifier),
        );
    }
    if let Some(target) = module_index
        .modules
        .get(module)
        .or_else(|| fallback_index.modules.get(module))
    {
        return resolve_target(target.clone(), importer);
    }
    classify_external(module, specifier)
}

fn resolve_absolute_from(
    py_files: &HashSet<String>,
    mut roots: Vec<String>,
    importer: &str,
    module: &str,
    names: &str,
    fallback: Resolution,
) -> Resolution {
    let (parents, name) = module.rsplit_once('.').unwrap_or(("", module));
    for parent in parents.split('.').filter(|p| !p.is_empty()) {
        if !descend_into_package(py_files, &mut roots, parent) {
            return fallback;
        }
    }
    if let Some(target) = first_concrete_module(py_files, &roots, name) {
        return match target {
            ConcreteModule::Package(directory) => {
                let resolution = resolve_target(init_path_for(&directory), importer);
                add_child_targets(py_files, importer, resolution, &directory, names)
            }
            ConcreteModule::File(path) => resolve_target(path, importer),
        };
    }
    let directories = roots
        .into_iter()
        .map(|root| module_path(&root, name))
        .collect();
    resolve_namespace_children(py_files, directories, importer, names, fallback)
}

fn descend_into_package(py_files: &HashSet<String>, roots: &mut Vec<String>, name: &str) -> bool {
    match first_concrete_module(py_files, roots, name) {
        Some(ConcreteModule::Package(directory)) => {
            *roots = vec![directory];
            true
        }
        Some(ConcreteModule::File(_)) => false,
        None => {
            for root in roots {
                *root = module_path(root, name);
            }
            true
        }
    }
}

enum ConcreteModule {
    Package(String),
    File(String),
}

fn first_concrete_module(
    py_files: &HashSet<String>,
    roots: &[String],
    name: &str,
) -> Option<ConcreteModule> {
    roots.iter().find_map(|root| {
        let directory = module_path(root, name);
        if py_files.contains(&init_path_for(&directory)) {
            return Some(ConcreteModule::Package(directory));
        }
        let file = format!("{directory}.py");
        py_files
            .contains(&file)
            .then_some(ConcreteModule::File(file))
    })
}

fn module_path(root: &str, name: &str) -> String {
    if root.is_empty() {
        name.to_owned()
    } else {
        format!("{root}/{name}")
    }
}

fn resolve_namespace_children(
    py_files: &HashSet<String>,
    directories: Vec<String>,
    importer: &str,
    names: &str,
    fallback: Resolution,
) -> Resolution {
    let mut children: Vec<_> = names
        .split(',')
        .flat_map(|name| {
            directories
                .iter()
                .filter_map(move |directory| find_child_module(py_files, directory, name))
        })
        .collect();
    if children.is_empty() {
        return fallback;
    }
    children.sort_unstable();
    children.dedup();
    children.retain(|target| target != importer);
    if children.is_empty() {
        Resolution::Builtin
    } else {
        Resolution::Resolved(children)
    }
}

fn classify_external(module: &str, specifier: &str) -> Resolution {
    let top = module.split('.').next().unwrap_or("");
    if top.is_empty() {
        return Resolution::Unresolved(format!("empty Python import specifier {specifier:?}"));
    }
    if is_stdlib_module(top) {
        return Resolution::Builtin;
    }
    Resolution::External(normalize_pep503(top))
}

fn resolve_relative(
    py_files: &HashSet<String>,
    importer: &str,
    specifier: &str,
    names: Option<&str>,
) -> Resolution {
    let dots = specifier.bytes().take_while(|&b| b == b'.').count();
    let remainder = &specifier[dots..];
    let parent = importer.rsplit_once('/').map_or("", |(dir, _)| dir);
    let mut segments: Vec<&str> = if parent.is_empty() {
        Vec::new()
    } else {
        parent.split('/').collect()
    };
    let climbs = dots.saturating_sub(1);
    if climbs > segments.len() {
        return Resolution::Unresolved(format!("{specifier:?} climbs outside the repository"));
    }
    segments.truncate(segments.len() - climbs);
    let base_dir = segments.join("/");
    let remainder_segments: Vec<&str> = remainder.split('.').filter(|s| !s.is_empty()).collect();
    segments.extend(remainder_segments.iter().copied());
    let target_base = segments.join("/");
    if let Some(names) = names {
        let package_init = init_path_for(&target_base);
        if py_files.contains(&package_init) {
            let resolution = resolve_target(package_init, importer);
            return add_child_targets(py_files, importer, resolution, &target_base, names);
        }
    }
    let resolution = find_relative_target(
        py_files,
        importer,
        specifier,
        &base_dir,
        &target_base,
        remainder_segments.len() == 1,
    );
    if let Some(names) = names
        && !py_files.contains(&format!("{target_base}.py"))
    {
        return add_child_targets(py_files, importer, resolution, &target_base, names);
    }
    resolution
}

fn find_relative_target(
    py_files: &HashSet<String>,
    importer: &str,
    specifier: &str,
    base_dir: &str,
    target_base: &str,
    allow_init_fallback: bool,
) -> Resolution {
    if let Some(path) = find_module_file(py_files, target_base) {
        return resolve_target(path, importer);
    }
    if allow_init_fallback {
        let init_candidate = init_path_for(base_dir);
        if init_candidate != importer && py_files.contains(&init_candidate) {
            return Resolution::Resolved(vec![init_candidate]);
        }
    }
    Resolution::Unresolved(format!(
        "no Python module in the repository matches {specifier:?}"
    ))
}

fn find_module_file(py_files: &HashSet<String>, target_base: &str) -> Option<String> {
    if !target_base.is_empty() {
        let module = format!("{target_base}.py");
        if py_files.contains(&module) {
            return Some(module);
        }
    }
    let package = init_path_for(target_base);
    py_files.contains(&package).then_some(package)
}

fn find_child_module(py_files: &HashSet<String>, package: &str, name: &str) -> Option<String> {
    let child = format!("{package}/{name}");
    let package_init = init_path_for(&child);
    if py_files.contains(&package_init) {
        return Some(package_init);
    }
    let file = format!("{child}.py");
    (name != "__init__" && py_files.contains(&file)).then_some(file)
}

fn add_child_targets(
    py_files: &HashSet<String>,
    importer: &str,
    resolution: Resolution,
    package: &str,
    names: &str,
) -> Resolution {
    let children: Vec<_> = names
        .split(',')
        .filter_map(|name| find_child_module(py_files, package, name))
        .filter(|target| target != importer)
        .collect();
    if children.is_empty() {
        return resolution;
    }
    if let Resolution::Resolved(mut paths) = resolution {
        paths.extend(children);
        return Resolution::Resolved(paths);
    }
    Resolution::Resolved(children)
}

fn resolve_target(target: String, importer: &str) -> Resolution {
    if target == importer {
        Resolution::Builtin
    } else {
        Resolution::Resolved(vec![target])
    }
}

fn init_path_for(dir: &str) -> String {
    if dir.is_empty() {
        "__init__.py".to_owned()
    } else {
        format!("{dir}/__init__.py")
    }
}
