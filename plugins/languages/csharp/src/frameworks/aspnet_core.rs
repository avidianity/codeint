use crate::manifests::{CsprojProject, starts_with_ascii_ignore_case};

use super::{
    CSharpPackage, CSharpProfile, empty_generated, ends_with_any_ignore_case,
    has_folder_segment_ignore_case,
};

const WEB_SDK: &str = "Microsoft.NET.Sdk.Web";
const ASPNET_FRAMEWORK_REF: &str = "Microsoft.AspNetCore.App";
const ASPNET_PACKAGE_PREFIX: &str = "Microsoft.AspNetCore.";

const ROOT_ENTRY_FILES: [&str; 2] = ["Program.cs", "Startup.cs"];

const CONVENTION_FOLDERS: [&str; 9] = [
    "Controllers",
    "Endpoints",
    "Middleware",
    "Middlewares",
    "Hubs",
    "Filters",
    "BackgroundServices",
    "HostedServices",
    "Workers",
];

const CONVENTION_SUFFIXES: [&str; 8] = [
    "Controller.cs",
    "Endpoints.cs",
    "Endpoint.cs",
    "Middleware.cs",
    "Hub.cs",
    "Filter.cs",
    "BackgroundService.cs",
    "HostedService.cs",
];

pub(super) const PROFILE: CSharpProfile = CSharpProfile {
    name: "aspnet-core",
    detect,
    entry_points,
    generated_paths: empty_generated,
};

fn detect(pkg: &CSharpPackage<'_>) -> bool {
    pkg.has_non_test_project(has_aspnet_core_signal)
}

fn has_aspnet_core_signal(project: &CsprojProject) -> bool {
    project
        .sdks
        .iter()
        .any(|sdk| sdk.eq_ignore_ascii_case(WEB_SDK))
        || project
            .framework_references
            .iter()
            .any(|framework| framework.eq_ignore_ascii_case(ASPNET_FRAMEWORK_REF))
        || project
            .package_references
            .iter()
            .any(|package| starts_with_ascii_ignore_case(&package.name, ASPNET_PACKAGE_PREFIX))
}

fn entry_points(pkg: &CSharpPackage<'_>) -> Vec<String> {
    pkg.matching_production_files(|rel, file_name| {
        ROOT_ENTRY_FILES
            .iter()
            .any(|root_file| rel.eq_ignore_ascii_case(root_file))
            || has_folder_segment_ignore_case(rel, &CONVENTION_FOLDERS)
            || ends_with_any_ignore_case(file_name, &CONVENTION_SUFFIXES)
    })
}
