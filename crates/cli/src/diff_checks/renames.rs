use std::collections::{BTreeMap, BTreeSet};

use codeint_model::{RepoPath, SourceSet};

use super::{
    DiffChecksContext, LanguageKind, collect_base_production_files, matches_package,
    read_classified_source_file, tested_production_modules_deleted,
};
use crate::check::CheckError;

pub(super) struct MovedTestContext<'a> {
    pub(super) base_production_files: BTreeSet<&'a str>,
    pub(super) exact_renamed_sources: BTreeSet<String>,
    moved_test_bases: BTreeMap<String, String>,
    excused_moved_tests: BTreeSet<String>,
}

impl<'a> MovedTestContext<'a> {
    pub(super) fn collect(ctx: &'a DiffChecksContext<'a>) -> Result<Self, CheckError> {
        let base_production_files = collect_base_production_files(ctx);
        let exact_renamed_sources = collect_exact_renamed_sources(ctx)?;
        let mut moved_test_bases = BTreeMap::new();
        let mut excused_moved_tests = BTreeSet::new();
        let no_preserved = BTreeSet::new();
        for (old_path, new_path) in ctx.renames {
            if is_test_moved_with_module(
                ctx,
                old_path,
                new_path,
                &no_preserved,
                &base_production_files,
            )? {
                moved_test_bases.insert(new_path.clone(), old_path.clone());
                excused_moved_tests.insert(old_path.clone());
            }
        }
        Ok(Self {
            base_production_files,
            exact_renamed_sources,
            moved_test_bases,
            excused_moved_tests,
        })
    }

    pub(super) fn base_path_for(&self, head_path: &RepoPath) -> RepoPath {
        self.moved_test_bases
            .get(head_path.as_str())
            .and_then(|old| RepoPath::new(old).ok())
            .unwrap_or_else(|| head_path.clone())
    }

    pub(super) fn is_excused_moved_test(&self, base_path: &RepoPath) -> bool {
        self.excused_moved_tests.contains(base_path.as_str())
    }
}

fn collect_exact_renamed_sources(
    ctx: &DiffChecksContext<'_>,
) -> Result<BTreeSet<String>, CheckError> {
    let mut exact = BTreeSet::new();
    for (old_path, new_path) in ctx.renames {
        let (Ok(old_repo), Ok(new_repo)) = (RepoPath::new(old_path), RepoPath::new(new_path))
        else {
            continue;
        };
        if !ctx.base_snapshot.contains_file(&old_repo)
            || !ctx.head_snapshot.contains_file(&new_repo)
        {
            continue;
        }
        let old_bytes = ctx.base_snapshot.read(&old_repo)?;
        let new_bytes = ctx.head_snapshot.read(&new_repo)?;
        if old_bytes == new_bytes {
            exact.insert(old_path.clone());
        }
    }
    Ok(exact)
}

fn is_test_moved_with_module(
    ctx: &DiffChecksContext<'_>,
    old_path: &str,
    new_path: &str,
    no_preserved: &BTreeSet<String>,
    base_production_files: &BTreeSet<&str>,
) -> Result<bool, CheckError> {
    let (Ok(old_repo), Ok(new_repo)) = (RepoPath::new(old_path), RepoPath::new(new_path)) else {
        return Ok(false);
    };
    if ctx.head_snapshot.contains_file(&old_repo)
        || !ctx.base_snapshot.contains_file(&old_repo)
        || !ctx.head_snapshot.contains_file(&new_repo)
        || !matches_package(&old_repo, ctx.selected_package, ctx.base_workspace)
        || !matches_package(&new_repo, ctx.selected_package, ctx.head_workspace)
    {
        return Ok(false);
    }
    let Some(old_language) = base_test_file_language(ctx, &old_repo)? else {
        return Ok(false);
    };
    if !is_head_test_file(ctx, &new_repo)? {
        return Ok(false);
    }
    Ok(tested_production_modules_deleted(
        ctx,
        &old_repo,
        old_language,
        no_preserved,
        base_production_files,
    ))
}

fn base_test_file_language(
    ctx: &DiffChecksContext<'_>,
    base_path: &RepoPath,
) -> Result<Option<LanguageKind>, CheckError> {
    let Some((language, _, source_set)) = read_classified_source_file(
        ctx.base_snapshot,
        base_path,
        ctx.base_configuration,
        ctx.base_source_sets,
    )?
    else {
        return Ok(None);
    };
    Ok((source_set == SourceSet::Test).then_some(language))
}

fn is_head_test_file(
    ctx: &DiffChecksContext<'_>,
    head_path: &RepoPath,
) -> Result<bool, CheckError> {
    let Some((_, _, source_set)) = read_classified_source_file(
        ctx.head_snapshot,
        head_path,
        ctx.configuration,
        ctx.head_source_sets,
    )?
    else {
        return Ok(false);
    };
    Ok(source_set == SourceSet::Test)
}
