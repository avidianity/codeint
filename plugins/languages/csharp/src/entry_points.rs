use std::collections::BTreeSet;

use codeint_model::{Manifest, RepoPath, has_folder_named, path_file_name};

use crate::manifests::{CsprojProject, owning_project_index, parent_dir, parse_workspace};
use crate::source_set;

const BUILD_OUTPUT_FOLDERS: [&str; 4] = ["dist", "build", "out", "coverage"];

const EXECUTABLE_SDKS: [&str; 4] = [
    "Microsoft.NET.Sdk.Web",
    "Microsoft.NET.Sdk.Worker",
    "Microsoft.NET.Sdk.Razor",
    "Microsoft.NET.Sdk.BlazorWebAssembly",
];

pub(crate) fn discover(repository_paths: &[RepoPath], manifests: &[Manifest]) -> Vec<String> {
    let parsed = parse_workspace(manifests);
    let projects = &parsed.projects;

    let mut files_by_project: Vec<Vec<&str>> = vec![Vec::new(); projects.len()];
    let mut standalone_files: Vec<&str> = Vec::new();

    for repo_path in repository_paths {
        let path = repo_path.as_str();
        if !is_eligible_production_cs(path) {
            continue;
        }
        if let Some(idx) = owning_project_index(path, projects, false) {
            files_by_project[idx].push(path);
        } else {
            standalone_files.push(path);
        }
    }

    let mut entries = BTreeSet::new();
    for (project, project_files) in projects.iter().zip(&files_by_project) {
        if project.is_test_project {
            for &path in project_files {
                entries.insert(path.to_owned());
            }
            continue;
        }
        collect_project_entries(project, project_files, &mut entries);
    }

    for path in standalone_files {
        if path_file_name(path).eq_ignore_ascii_case("Program.cs") {
            entries.insert(path.to_owned());
        }
    }

    entries.into_iter().collect()
}

fn collect_project_entries(
    project: &CsprojProject,
    project_files: &[&str],
    entries: &mut BTreeSet<String>,
) {
    if is_executable_project(project, project_files) {
        for &path in project_files {
            if parent_dir(path).eq_ignore_ascii_case(&project.package_root)
                || path_file_name(path).eq_ignore_ascii_case("Program.cs")
            {
                entries.insert(path.to_owned());
            }
        }
        if let Some(startup) = project.startup_object.as_deref() {
            collect_startup_object_matches(project, startup, project_files, entries);
        }
        return;
    }

    for &path in project_files {
        if !has_internal_folder_relative_to(path, &project.package_root) {
            entries.insert(path.to_owned());
        }
    }
}

fn is_executable_project(project: &CsprojProject, project_files: &[&str]) -> bool {
    if project
        .output_type
        .as_deref()
        .is_some_and(|kind| kind.eq_ignore_ascii_case("Exe") || kind.eq_ignore_ascii_case("WinExe"))
    {
        return true;
    }
    if project.sdks.iter().any(|sdk| {
        EXECUTABLE_SDKS
            .iter()
            .any(|exec_sdk| sdk.eq_ignore_ascii_case(exec_sdk))
    }) {
        return true;
    }
    if project
        .startup_object
        .as_deref()
        .is_some_and(|value| !value.trim().is_empty())
    {
        return true;
    }
    let explicit_library = project
        .output_type
        .as_deref()
        .is_some_and(|kind| kind.eq_ignore_ascii_case("Library"));
    if explicit_library {
        return false;
    }
    project_files.iter().any(|path| {
        parent_dir(path).eq_ignore_ascii_case(&project.package_root)
            && path_file_name(path).eq_ignore_ascii_case("Program.cs")
    })
}

fn collect_startup_object_matches(
    project: &CsprojProject,
    startup_object: &str,
    project_files: &[&str],
    entries: &mut BTreeSet<String>,
) {
    let trimmed = startup_object.trim();
    if trimmed.is_empty() {
        return;
    }
    let relative = strip_root_namespace(trimmed, &project.root_namespace);
    let rel_path = format!("{}.cs", relative.replace('.', "/"));
    let expected = if project.package_root.is_empty() {
        rel_path
    } else {
        format!("{}/{rel_path}", project.package_root)
    };
    let mut matched = false;
    for &path in project_files {
        if path.eq_ignore_ascii_case(&expected) {
            entries.insert(path.to_owned());
            matched = true;
        }
    }
    if !matched {
        let type_name = trimmed.rsplit('.').next().unwrap_or(trimmed);
        let target_file = format!("{type_name}.cs");
        for &path in project_files {
            if path_file_name(path).eq_ignore_ascii_case(&target_file) {
                entries.insert(path.to_owned());
            }
        }
    }
}

fn strip_root_namespace<'a>(startup: &'a str, root_namespace: &str) -> &'a str {
    if !root_namespace.is_empty()
        && startup.len() > root_namespace.len()
        && startup.as_bytes()[root_namespace.len()] == b'.'
        && startup[..root_namespace.len()].eq_ignore_ascii_case(root_namespace)
    {
        &startup[root_namespace.len() + 1..]
    } else {
        startup
    }
}

fn is_eligible_production_cs(path: &str) -> bool {
    path.ends_with(".cs")
        && !has_folder_named(path, &BUILD_OUTPUT_FOLDERS)
        && !source_set::is_non_production_path(path)
        && !source_set::is_tooling_file(path)
}

fn has_internal_folder_relative_to(path: &str, root: &str) -> bool {
    let relative = if root.is_empty() {
        path
    } else if path.len() > root.len()
        && path.as_bytes()[root.len()] == b'/'
        && path[..root.len()].eq_ignore_ascii_case(root)
    {
        &path[root.len() + 1..]
    } else {
        path
    };
    let Some((folders, _)) = relative.rsplit_once('/') else {
        return false;
    };
    folders
        .split('/')
        .any(|segment| segment.eq_ignore_ascii_case("internal"))
}
