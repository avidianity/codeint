use codeint_model::language::SourceSet;
use codeint_model::{has_generated_header_marker_with_extra, path_file_name};

const GENERATED_HEADER_MARKERS: &[&str] = &[
    "code generated",
    "do not modify by hand",
    "this file is generated",
];

const TEST_DIR_NAMES: &[&str] = &["test", "tests", "spec", "specs"];

const VENDORED_DIR_NAMES: &[&str] = &["vendor", "third_party"];

pub(crate) fn classify(path: &str, header_comments: &[String]) -> SourceSet {
    if has_folder_named_ci(path, VENDORED_DIR_NAMES) {
        return SourceSet::Vendored;
    }
    if header_comments
        .iter()
        .any(|comment| has_generated_header_marker_with_extra(comment, GENERATED_HEADER_MARKERS))
    {
        return SourceSet::Generated;
    }
    let file_name = path_file_name(path);
    if has_folder_named_ci(path, TEST_DIR_NAMES) || is_test_batch_name(file_name) {
        return SourceSet::Test;
    }
    SourceSet::Production
}

fn has_folder_named_ci(path: &str, names: &[&str]) -> bool {
    let Some((folders, _)) = path.rsplit_once('/') else {
        return false;
    };
    folders
        .split('/')
        .any(|folder| names.iter().any(|name| folder.eq_ignore_ascii_case(name)))
}

fn is_test_batch_name(file_name: &str) -> bool {
    let Some((stem, ext)) = file_name.rsplit_once('.') else {
        return false;
    };
    if !(ext.eq_ignore_ascii_case("bat") || ext.eq_ignore_ascii_case("cmd")) {
        return false;
    }
    let lower_stem = stem.to_ascii_lowercase();
    lower_stem.starts_with("test_")
        || lower_stem.ends_with("_test")
        || lower_stem.ends_with(".test")
}
