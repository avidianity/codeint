use codeint_model::{
    SourceSet, has_any_ascii_marker, has_folder_named, has_generated_header_marker, path_file_name,
};

const EXTRA_GENERATED_MARKERS: &[&str] = &["sourceMappingURL=", "compiled from", "auto-generated"];

pub(crate) fn classify(path: &str, header_comments: &[String]) -> SourceSet {
    if has_folder_named(path, &["vendor", "third_party"]) {
        return SourceSet::Vendored;
    }
    if is_generated_path(path) || has_generated_header(header_comments) {
        return SourceSet::Generated;
    }
    if is_test_path(path) {
        return SourceSet::Test;
    }
    SourceSet::Production
}

fn is_generated_path(path: &str) -> bool {
    if has_folder_named(path, &["dist", "build", ".next", ".nuxt", ".svelte-kit"]) {
        return true;
    }
    let name = path_file_name(path);
    name.ends_with(".min.css")
        || name.ends_with(".generated.css")
        || name.ends_with(".generated.scss")
        || name.ends_with(".generated.less")
        || name.ends_with(".g.css")
}

fn has_generated_header(header_comments: &[String]) -> bool {
    header_comments.iter().any(|comment| {
        has_generated_header_marker(comment)
            || has_any_ascii_marker(comment, EXTRA_GENERATED_MARKERS)
    })
}

fn is_test_path(path: &str) -> bool {
    if has_folder_named(path, &["test", "tests", "spec", "__tests__", "fixtures"]) {
        return true;
    }
    let name = path_file_name(path);
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    stem.ends_with(".test")
        || stem.ends_with(".spec")
        || stem.ends_with("_test")
        || stem.ends_with("_spec")
}
