mod aspnet_core;
mod ef_core;

use std::collections::BTreeSet;

use codeint_model::frameworks::{select_framework_profiles, strip_package_root};
use codeint_model::language::{FrameworkProfileResult, FrameworkProfileSelection, Manifest};
use codeint_model::{RepoPath, path_file_name};

use crate::manifests::{CsprojProject, ends_with_ascii_ignore_case, parse_package_projects};
use crate::source_set;

const IGNORED_DIRS: [&str; 10] = [
    "vendor",
    "third_party",
    "bin",
    "obj",
    "node_modules",
    ".git",
    "dist",
    "build",
    "out",
    "coverage",
];

const GENERATED_SUFFIXES: [&str; 5] = [
    ".g.cs",
    ".g.i.cs",
    ".generated.cs",
    ".designer.cs",
    "modelsnapshot.cs",
];

const TEST_DIRS: [&str; 2] = ["test", "tests"];

const TEST_SUFFIXES: [&str; 4] = ["Tests.cs", "Test.cs", "Specs.cs", "Spec.cs"];

const PROFILES: [&CSharpProfile; 2] = [&aspnet_core::PROFILE, &ef_core::PROFILE];

pub(crate) fn known_profiles() -> Vec<String> {
    PROFILES
        .iter()
        .map(|profile| profile.name.to_owned())
        .collect()
}

pub(super) struct CSharpProfile {
    pub(super) name: &'static str,
    pub(super) detect: fn(&CSharpPackage<'_>) -> bool,
    pub(super) entry_points: fn(&CSharpPackage<'_>) -> Vec<String>,
    pub(super) generated_paths: fn(&CSharpPackage<'_>) -> Vec<String>,
}

pub(super) struct CSharpPackage<'a> {
    projects: Vec<CsprojProject>,
    cs_files: Vec<(&'a str, &'a str)>,
}

impl<'a> CSharpPackage<'a> {
    fn build(package_root: &str, files: &'a [RepoPath], manifests: &[Manifest]) -> Self {
        let projects = parse_package_projects(package_root, manifests);
        let cs_files = files
            .iter()
            .filter_map(|repo_path| {
                let full = repo_path.as_str();
                if !full.ends_with(".cs") {
                    return None;
                }
                let rel = strip_package_root(package_root, full)?;
                if has_folder_segment_ignore_case(rel, &IGNORED_DIRS) {
                    return None;
                }
                Some((full, rel))
            })
            .collect();
        Self { projects, cs_files }
    }

    pub(super) fn has_non_test_project(&self, predicate: impl Fn(&CsprojProject) -> bool) -> bool {
        self.projects
            .iter()
            .any(|project| !project.is_test_project && predicate(project))
    }

    pub(super) fn matching_production_files(
        &self,
        predicate: impl Fn(&str, &str) -> bool,
    ) -> Vec<String> {
        self.cs_files
            .iter()
            .filter(|&&(full, rel)| {
                let file_name = path_file_name(rel);
                !is_non_production_convention_file(full, rel, file_name)
                    && predicate(rel, file_name)
            })
            .map(|&(full, _)| full.to_owned())
            .collect()
    }

    pub(super) fn matching_non_vendored_files(
        &self,
        predicate: impl Fn(&str, &str) -> bool,
    ) -> Vec<String> {
        self.cs_files
            .iter()
            .filter(|&&(_, rel)| predicate(rel, path_file_name(rel)))
            .map(|&(full, _)| full.to_owned())
            .collect()
    }

    fn resolve(
        &self,
        selection: FrameworkProfileSelection,
    ) -> Result<FrameworkProfileResult, String> {
        let chosen = select_framework_profiles(
            &PROFILES,
            |entry| entry.name,
            |entry| (entry.detect)(self),
            selection,
            unknown_csharp_profile_error,
        )?;
        Ok(assemble_profile_result(self, &chosen))
    }
}

pub(super) fn has_folder_segment_ignore_case(rel: &str, targets: &[&str]) -> bool {
    let Some((folders, _)) = rel.rsplit_once('/') else {
        return false;
    };
    folders.split('/').any(|segment| {
        targets
            .iter()
            .any(|target| segment.eq_ignore_ascii_case(target))
    })
}

pub(super) fn ends_with_any_ignore_case(value: &str, suffixes: &[&str]) -> bool {
    suffixes
        .iter()
        .any(|suffix| ends_with_ascii_ignore_case(value, suffix))
}

pub(super) fn empty_generated(_pkg: &CSharpPackage<'_>) -> Vec<String> {
    Vec::new()
}

fn is_non_production_convention_file(full: &str, rel: &str, file_name: &str) -> bool {
    source_set::is_non_production_path(full)
        || source_set::is_tooling_file(full)
        || has_folder_segment_ignore_case(rel, &TEST_DIRS)
        || ends_with_any_ignore_case(file_name, &GENERATED_SUFFIXES)
        || TEST_SUFFIXES
            .iter()
            .any(|suffix| file_name.ends_with(suffix))
}

pub(crate) fn resolve_framework_profiles(
    package_root: &str,
    files: &[RepoPath],
    manifests: &[Manifest],
    selection: FrameworkProfileSelection,
) -> Result<FrameworkProfileResult, String> {
    CSharpPackage::build(package_root, files, manifests).resolve(selection)
}

fn unknown_csharp_profile_error(unknown: &str) -> String {
    format!("unknown C# Framework profile {unknown:?}")
}

fn assemble_profile_result(
    package: &CSharpPackage<'_>,
    chosen: &[&CSharpProfile],
) -> FrameworkProfileResult {
    if chosen.is_empty() {
        return codeint_model::empty_framework_profile_result();
    }
    let active_profiles = chosen
        .iter()
        .map(|entry| entry.name.to_owned())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let entry_points = merge_profile_outputs(chosen, |entry| (entry.entry_points)(package));
    let generated_paths = merge_profile_outputs(chosen, |entry| (entry.generated_paths)(package));
    FrameworkProfileResult {
        active_profiles,
        entry_points,
        generated_paths,
        ..codeint_model::empty_framework_profile_result()
    }
}

fn merge_profile_outputs(
    profiles: &[&CSharpProfile],
    extract: impl Fn(&CSharpProfile) -> Vec<String>,
) -> Vec<String> {
    profiles
        .iter()
        .copied()
        .flat_map(extract)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}
