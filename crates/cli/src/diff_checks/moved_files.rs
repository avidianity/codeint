use std::collections::{BTreeMap, BTreeSet};

use codeint_git::Snapshot;
use codeint_model::{RepoPath, SourceSet};

use super::{
    DiffChecksContext, LanguageKind, TEST_DIR_SEGMENTS, collect_imported_production_modules,
    collect_production_files, file_name_looks_like_test, join_repo_path, load_scannable_file,
};

pub(super) fn base_paths_of_moved_files(
    ctx: &DiffChecksContext<'_>,
) -> BTreeMap<RepoPath, RepoPath> {
    let pairs: Vec<(RepoPath, RepoPath)> = ctx
        .renames
        .iter()
        .filter_map(|(old, new)| Some((RepoPath::new(new).ok()?, RepoPath::new(old).ok()?)))
        .collect();
    if pairs.is_empty() {
        return BTreeMap::new();
    }
    let base_production = collect_production_files(ctx, ctx.base_snapshot, ctx.base_source_sets);
    let head_production = collect_production_files(ctx, ctx.head_snapshot, ctx.head_source_sets);
    pairs
        .into_iter()
        .filter(|(head_path, base_path)| {
            only_moved(
                ctx,
                base_path,
                head_path,
                &base_production,
                &head_production,
            )
        })
        .collect()
}

pub(super) fn is_unchanged_rename(ctx: &DiffChecksContext<'_>, base_path: &RepoPath) -> bool {
    ctx.renames
        .get(base_path.as_str())
        .and_then(|new| RepoPath::new(new).ok())
        .and_then(|head_path| ctx.head_snapshot.read(&head_path).ok())
        .zip(ctx.base_snapshot.read(base_path).ok())
        .is_some_and(|(head, base)| head == base)
}

fn only_moved(
    ctx: &DiffChecksContext<'_>,
    base_path: &RepoPath,
    head_path: &RepoPath,
    base_production: &BTreeSet<&str>,
    head_production: &BTreeSet<&str>,
) -> bool {
    let base = load_scannable_file(ctx, base_path, ctx.base_snapshot, ctx.base_source_sets);
    let head = load_scannable_file(ctx, head_path, ctx.head_snapshot, ctx.head_source_sets);
    let Some(((language, _, base_set), (head_language, _, head_set))) = base.zip(head) else {
        return false;
    };
    if language != head_language || base_set != head_set {
        return false;
    }
    base_set != SourceSet::Test
        || (stays_selected_by_the_runner(ctx, base_path, head_path, language)
            && still_tests_the_same_modules(
                ctx,
                base_path,
                head_path,
                language,
                base_production,
                head_production,
            ))
}

fn stays_selected_by_the_runner(
    ctx: &DiffChecksContext<'_>,
    base_path: &RepoPath,
    head_path: &RepoPath,
    language: LanguageKind,
) -> bool {
    let (old, new) = (base_path.as_str(), head_path.as_str());
    if language == LanguageKind::Rust {
        return is_cargo_integration_test(ctx.base_snapshot, old)
            && is_cargo_integration_test(ctx.head_snapshot, new);
    }
    let old_name_marks_a_test = file_name_looks_like_test(old, language);
    let folder_matters =
        !old_name_marks_a_test || matches!(language, LanguageKind::Dart | LanguageKind::Php);
    (!old_name_marks_a_test || file_name_looks_like_test(new, language))
        && (!folder_matters || test_folder(old) == test_folder(new))
}

fn is_cargo_integration_test(snapshot: &Snapshot, path: &str) -> bool {
    let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
    let package = match folder.strip_suffix("tests") {
        Some("") => "",
        Some(parent) if parent.ends_with('/') => parent.trim_end_matches('/'),
        _ => return false,
    };
    RepoPath::new(join_repo_path(package, "Cargo.toml"))
        .is_ok_and(|manifest| snapshot.contains_file(&manifest))
}

fn test_folder(path: &str) -> Vec<&str> {
    let mut folders: Vec<&str> = path.split('/').collect();
    folders.pop();
    let first_test_folder = folders
        .iter()
        .position(|folder| TEST_DIR_SEGMENTS.contains(&folder.to_ascii_lowercase().as_str()));
    folders.split_off(first_test_folder.unwrap_or(0))
}

fn still_tests_the_same_modules(
    ctx: &DiffChecksContext<'_>,
    base_path: &RepoPath,
    head_path: &RepoPath,
    language: LanguageKind,
    base_production: &BTreeSet<&str>,
    head_production: &BTreeSet<&str>,
) -> bool {
    let old_modules =
        collect_imported_production_modules(base_path, language, ctx.base_imports, base_production);
    if old_modules.is_empty() {
        return is_unchanged_rename(ctx, base_path);
    }
    let surviving: BTreeSet<&str> = old_modules
        .iter()
        .map(|module| ctx.renames.get(module).unwrap_or(module).as_str())
        .filter(|module| {
            RepoPath::new(*module).is_ok_and(|path| ctx.head_snapshot.contains_file(&path))
        })
        .collect();
    let new_modules =
        collect_imported_production_modules(head_path, language, ctx.head_imports, head_production);
    !surviving.is_empty() && surviving.iter().all(|&module| new_modules.contains(module))
}
