use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};

use codeint_config::{FixMetric, PluginHostConfig};
use codeint_metrics::UnusedDependencyKind;
use codeint_model::RepoPath;

use crate::check::{self, CheckError, WorkspaceContext};

mod csproj;
mod diff;
mod go_mod;
mod json_manifest;
#[cfg(test)]
mod tests;
mod toml_manifest;
mod yaml_manifest;

#[derive(Debug, thiserror::Error)]
pub(crate) enum FixError {
    #[error(transparent)]
    Check(#[from] CheckError),
    #[error("cannot read manifest {}", path.display())]
    ReadManifest {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("cannot write manifest {}", path.display())]
    WriteManifest {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AppliedFix {
    pub(crate) manifest: String,
    pub(crate) description: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FileChange {
    pub(crate) manifest: String,
    pub(crate) original: String,
    pub(crate) updated: String,
    pub(crate) fixes: Vec<AppliedFix>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FixOutcome {
    pub(crate) dry_run: bool,
    pub(crate) changes: Vec<FileChange>,
}

impl FixOutcome {
    pub(crate) fn render(&self) -> String {
        if self.changes.is_empty() {
            return "No fixes to apply.\n".to_owned();
        }
        if self.dry_run {
            let mut out = String::new();
            for change in &self.changes {
                out.push_str(&diff::unified_diff(
                    &change.manifest,
                    &change.original,
                    &change.updated,
                ));
            }
            return out;
        }
        let total_fixes: usize = self.changes.iter().map(|change| change.fixes.len()).sum();
        let file_count = self.changes.len();
        let fix_word = if total_fixes == 1 { "fix" } else { "fixes" };
        let file_word = if file_count == 1 { "file" } else { "files" };
        let mut out =
            format!("Applied {total_fixes} {fix_word} across {file_count} {file_word}:\n");
        for change in &self.changes {
            for fix in &change.fixes {
                let _ = writeln!(out, "  {}: {}", fix.manifest, fix.description);
            }
        }
        out
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ManifestKind {
    PackageJson,
    ComposerJson,
    PubspecYaml,
    CargoToml,
    PyprojectToml,
    GoMod,
    Csproj,
}

enum PlannedEdit {
    RemoveUnused {
        dependency: String,
        kind: UnusedDependencyKind,
    },
    MoveDevToRuntime {
        dependency: String,
    },
}

pub(crate) fn fix(
    folder: &Path,
    dry_run: bool,
    only: &[FixMetric],
    plugin_host: &PluginHostConfig,
) -> Result<FixOutcome, FixError> {
    let context = WorkspaceContext::load(folder, plugin_host)?;
    let plugins = context.plugins.as_named();
    let tree = context.repository.working_tree().map_err(CheckError::Git)?;
    let snapshot = check::measure_snapshot(&tree, &plugins, &context.configuration)?;
    let (hygiene, _) =
        check::compute_dependency_hygiene(&snapshot, &context.configuration.dependencies, None);

    let selected = selected_metrics(only);
    let edits_by_manifest = collect_planned_edits(&hygiene, &selected);
    let root = context.repository.root();
    let mut changes = Vec::new();
    for (manifest_path, edits) in edits_by_manifest {
        if let Some(change) = apply_manifest_edits(root, &manifest_path, &edits, dry_run)? {
            changes.push(change);
        }
    }

    Ok(FixOutcome { dry_run, changes })
}

fn selected_metrics(only: &[FixMetric]) -> BTreeSet<FixMetric> {
    if only.is_empty() {
        [
            FixMetric::UnusedDependencies,
            FixMetric::DevInProductionDependencies,
        ]
        .into_iter()
        .collect()
    } else {
        only.iter().copied().collect()
    }
}

fn collect_planned_edits(
    hygiene: &codeint_metrics::DependencyHygiene,
    selected: &BTreeSet<FixMetric>,
) -> BTreeMap<RepoPath, Vec<PlannedEdit>> {
    let mut edits_by_manifest: BTreeMap<RepoPath, Vec<PlannedEdit>> = BTreeMap::new();
    if selected.contains(&FixMetric::UnusedDependencies) {
        for finding in hygiene.unused() {
            edits_by_manifest
                .entry(finding.manifest.clone())
                .or_default()
                .push(PlannedEdit::RemoveUnused {
                    dependency: finding.dependency.clone(),
                    kind: finding.kind,
                });
        }
    }
    if selected.contains(&FixMetric::DevInProductionDependencies) {
        for finding in hygiene.dev_in_production() {
            edits_by_manifest
                .entry(finding.manifest.clone())
                .or_default()
                .push(PlannedEdit::MoveDevToRuntime {
                    dependency: finding.dependency.clone(),
                });
        }
    }
    edits_by_manifest
}

fn apply_manifest_edits(
    root: &Path,
    manifest_path: &RepoPath,
    edits: &[PlannedEdit],
    dry_run: bool,
) -> Result<Option<FileChange>, FixError> {
    let Some(kind) = classify_manifest(manifest_path.as_str()) else {
        return Ok(None);
    };
    let abs_path = root.join(manifest_path.as_str());
    let original = fs::read_to_string(&abs_path).map_err(|source| FixError::ReadManifest {
        path: abs_path.clone(),
        source,
    })?;
    let mut current = original.clone();
    let mut applied = Vec::new();
    for edit in edits {
        if let Some((updated, description)) = apply_edit(kind, &current, edit)
            && updated != current
        {
            current = updated;
            applied.push(AppliedFix {
                manifest: manifest_path.to_string(),
                description,
            });
        }
    }
    if current == original {
        return Ok(None);
    }
    if !dry_run {
        fs::write(&abs_path, &current).map_err(|source| FixError::WriteManifest {
            path: abs_path,
            source,
        })?;
    }
    Ok(Some(FileChange {
        manifest: manifest_path.to_string(),
        original,
        updated: current,
        fixes: applied,
    }))
}

fn classify_manifest(path: &str) -> Option<ManifestKind> {
    let file_name = path.rsplit('/').next().unwrap_or(path);
    match file_name {
        "package.json" => Some(ManifestKind::PackageJson),
        "composer.json" => Some(ManifestKind::ComposerJson),
        "pubspec.yaml" => Some(ManifestKind::PubspecYaml),
        "Cargo.toml" => Some(ManifestKind::CargoToml),
        "pyproject.toml" => Some(ManifestKind::PyprojectToml),
        "go.mod" => Some(ManifestKind::GoMod),
        _ if file_name.len() > 7
            && file_name.as_bytes()[file_name.len() - 7..].eq_ignore_ascii_case(b".csproj") =>
        {
            Some(ManifestKind::Csproj)
        }
        _ => None,
    }
}

fn apply_edit(kind: ManifestKind, text: &str, edit: &PlannedEdit) -> Option<(String, String)> {
    match edit {
        PlannedEdit::RemoveUnused {
            dependency,
            kind: dep_kind,
        } => apply_remove_unused(kind, text, dependency, *dep_kind),
        PlannedEdit::MoveDevToRuntime { dependency } => {
            apply_move_dev_to_runtime(kind, text, dependency)
        }
    }
}

fn apply_remove_unused(
    kind: ManifestKind,
    text: &str,
    dependency: &str,
    dep_kind: UnusedDependencyKind,
) -> Option<(String, String)> {
    let is_dev = matches!(dep_kind, UnusedDependencyKind::Dev);
    let updated = match kind {
        ManifestKind::PackageJson => json_manifest::remove_json_dependency(
            text,
            pick_section(is_dev, "devDependencies", "dependencies"),
            dependency,
            false,
        ),
        ManifestKind::ComposerJson => json_manifest::remove_json_dependency(
            text,
            pick_section(is_dev, "require-dev", "require"),
            dependency,
            true,
        ),
        ManifestKind::PubspecYaml => yaml_manifest::remove_pubspec_dependency(
            text,
            pick_section(is_dev, "dev_dependencies", "dependencies"),
            dependency,
        ),
        ManifestKind::CargoToml => toml_manifest::remove_cargo_dependency(text, dependency, is_dev),
        ManifestKind::PyprojectToml => {
            toml_manifest::remove_pyproject_dependency(text, dependency, is_dev)
        }
        ManifestKind::GoMod => go_mod::remove_go_mod_dependency(text, dependency),
        ManifestKind::Csproj => csproj::remove_csproj_dependency(text, dependency),
    }?;
    Some((updated, format!("removed unused dependency {dependency}")))
}

fn pick_section(is_dev: bool, dev: &'static str, runtime: &'static str) -> &'static str {
    if is_dev { dev } else { runtime }
}

fn apply_move_dev_to_runtime(
    kind: ManifestKind,
    text: &str,
    dependency: &str,
) -> Option<(String, String)> {
    let (updated, runtime_section) = match kind {
        ManifestKind::PackageJson => (
            json_manifest::move_json_dependency(
                text,
                "devDependencies",
                "dependencies",
                dependency,
                false,
            ),
            "dependencies",
        ),
        ManifestKind::ComposerJson => (
            json_manifest::move_json_dependency(text, "require-dev", "require", dependency, true),
            "require",
        ),
        ManifestKind::PubspecYaml => (
            yaml_manifest::move_pubspec_dependency(
                text,
                "dev_dependencies",
                "dependencies",
                dependency,
            ),
            "dependencies",
        ),
        ManifestKind::CargoToml => (
            toml_manifest::move_cargo_dev_to_runtime(text, dependency),
            "dependencies",
        ),
        ManifestKind::PyprojectToml => (
            toml_manifest::move_pyproject_dev_to_runtime(text, dependency),
            "runtime dependencies",
        ),
        ManifestKind::GoMod | ManifestKind::Csproj => (None, ""),
    };
    Some((
        updated?,
        format!("moved dev-in-production dependency {dependency} to {runtime_section}"),
    ))
}
