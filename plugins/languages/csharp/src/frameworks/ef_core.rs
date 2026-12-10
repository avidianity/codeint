use crate::manifests::{CsprojProject, ends_with_ascii_ignore_case, starts_with_ascii_ignore_case};

use super::{
    CSharpPackage, CSharpProfile, ends_with_any_ignore_case, has_folder_segment_ignore_case,
};

const EF_CORE_EXACT_PACKAGE: &str = "Microsoft.EntityFrameworkCore";
const EF_CORE_PACKAGE_PREFIX: &str = "Microsoft.EntityFrameworkCore.";

const MIGRATIONS_FOLDERS: [&str; 1] = ["Migrations"];
const CONFIGURATION_FOLDERS: [&str; 2] = ["Configurations", "EntityConfigurations"];
const CONTEXT_FOLDERS: [&str; 4] = ["Data", "Persistence", "Database", "Infrastructure"];
const SCOPED_CONFIGURATION_FOLDERS: [&str; 3] = ["Data", "Persistence", "Database"];

const GLOBAL_ENTRY_SUFFIXES: [&str; 4] = [
    "DbContext.cs",
    "EntityTypeConfiguration.cs",
    "ContextFactory.cs",
    "DbContextFactory.cs",
];

pub(super) const PROFILE: CSharpProfile = CSharpProfile {
    name: "ef-core",
    detect,
    entry_points,
    generated_paths,
};

fn detect(pkg: &CSharpPackage<'_>) -> bool {
    pkg.has_non_test_project(has_ef_core_signal)
}

fn has_ef_core_signal(project: &CsprojProject) -> bool {
    project.package_references.iter().any(|package| {
        package.name.eq_ignore_ascii_case(EF_CORE_EXACT_PACKAGE)
            || starts_with_ascii_ignore_case(&package.name, EF_CORE_PACKAGE_PREFIX)
    })
}

fn entry_points(pkg: &CSharpPackage<'_>) -> Vec<String> {
    pkg.matching_production_files(|rel, file_name| {
        (has_folder_segment_ignore_case(rel, &MIGRATIONS_FOLDERS)
            && !is_generated_migration_file(file_name))
            || has_folder_segment_ignore_case(rel, &CONFIGURATION_FOLDERS)
            || ends_with_any_ignore_case(file_name, &GLOBAL_ENTRY_SUFFIXES)
            || (ends_with_ascii_ignore_case(file_name, "Context.cs")
                && has_folder_segment_ignore_case(rel, &CONTEXT_FOLDERS))
            || (ends_with_ascii_ignore_case(file_name, "Configuration.cs")
                && has_folder_segment_ignore_case(rel, &SCOPED_CONFIGURATION_FOLDERS))
    })
}

fn generated_paths(pkg: &CSharpPackage<'_>) -> Vec<String> {
    pkg.matching_non_vendored_files(|rel, file_name| {
        (has_folder_segment_ignore_case(rel, &MIGRATIONS_FOLDERS)
            && ends_with_ascii_ignore_case(file_name, ".designer.cs"))
            || ends_with_ascii_ignore_case(file_name, "modelsnapshot.cs")
    })
}

fn is_generated_migration_file(file_name: &str) -> bool {
    ends_with_ascii_ignore_case(file_name, ".designer.cs")
        || ends_with_ascii_ignore_case(file_name, "modelsnapshot.cs")
}
