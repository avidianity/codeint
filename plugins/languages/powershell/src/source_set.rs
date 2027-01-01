#[cfg(test)]
mod tests;

use codeint_model::language::SourceSet;
use codeint_model::{has_folder_named, has_generated_header_marker_with_extra, path_file_name};

const EXTRA_GENERATED_MARKERS: &[&str] = &[
    "code generated",
    "do not modify by hand",
    "this file is generated",
];

const VENDORED_FOLDERS: &[&str] = &["vendor", "third_party"];

const TEST_FOLDERS: &[&str] = &["test", "tests", "spec", "specs"];

const TOOLING_FILENAMES: &[&str] = &["build.ps1", "psakefile.ps1", "install.ps1"];

pub(crate) fn classify(path: &str, header_comments: &[String]) -> SourceSet {
    if has_folder_named(path, VENDORED_FOLDERS) {
        return SourceSet::Vendored;
    }
    let file_name = path_file_name(path);
    if is_generated_file(file_name, header_comments) {
        return SourceSet::Generated;
    }
    if is_test_path(path, file_name) {
        return SourceSet::Test;
    }
    SourceSet::Production
}

pub(crate) fn is_non_production_path(path: &str) -> bool {
    if has_folder_named(path, VENDORED_FOLDERS) {
        return true;
    }
    let file_name = path_file_name(path);
    has_ascii_suffix_ignore_case(file_name, ".designer.ps1") || is_test_path(path, file_name)
}

pub(crate) fn is_tooling_file(path: &str) -> bool {
    let file_name = path_file_name(path);
    if TOOLING_FILENAMES
        .iter()
        .any(|name| file_name.eq_ignore_ascii_case(name))
    {
        return true;
    }
    has_ascii_suffix_ignore_case(file_name, ".build.ps1")
}

fn is_generated_file(file_name: &str, header_comments: &[String]) -> bool {
    has_ascii_suffix_ignore_case(file_name, ".designer.ps1")
        || header_comments
            .iter()
            .any(|comment| has_generated_header_marker_with_extra(comment, EXTRA_GENERATED_MARKERS))
}

fn is_test_path(path: &str, file_name: &str) -> bool {
    has_folder_named_ci(path, TEST_FOLDERS) || is_test_file_name(file_name)
}

fn has_folder_named_ci(path: &str, names: &[&str]) -> bool {
    let Some((folders, _)) = path.rsplit_once('/') else {
        return false;
    };
    folders
        .split('/')
        .any(|folder| names.iter().any(|name| folder.eq_ignore_ascii_case(name)))
}

fn is_test_file_name(file_name: &str) -> bool {
    let Some((stem, ext)) = file_name.rsplit_once('.') else {
        return false;
    };
    if !ext.eq_ignore_ascii_case("ps1") && !ext.eq_ignore_ascii_case("psm1") {
        return false;
    }
    has_ascii_suffix_ignore_case(stem, ".tests")
        || has_ascii_suffix_ignore_case(stem, ".test")
        || has_ascii_suffix_ignore_case(stem, ".spec")
}

fn has_ascii_suffix_ignore_case(value: &str, suffix: &str) -> bool {
    value.len() >= suffix.len()
        && value
            .as_bytes()
            .get(value.len() - suffix.len()..)
            .is_some_and(|tail| tail.eq_ignore_ascii_case(suffix.as_bytes()))
}
