use std::path::Path;

use codeint_config::PluginHostConfig;
use codeint_model::{CodeModel, RepoPath};
use codeint_report::{
    ConfigUnusedExportsPolicy, ExportTraceError, ExportTraceReport, TraceError, TraceReport,
};

use crate::check::{CheckError, WorkspaceContext, WorkspaceRef};

#[derive(Debug, thiserror::Error)]
pub(crate) enum TraceCommandError {
    #[error(transparent)]
    Check(#[from] CheckError),
    #[error("file {path:?} is not in the measured Code model")]
    UnknownModule { path: String },
    #[error(
        "missing target module <TO> or export specifier; pass `codeint trace <FROM> <TO>`, `codeint trace <FILE>:<EXPORT>`, or `codeint trace <FILE> --export <EXPORT>`"
    )]
    MissingTargetOrExport,
    #[error(transparent)]
    Trace(#[from] TraceError),
    #[error(transparent)]
    ExportTrace(#[from] ExportTraceError),
}

pub(crate) fn trace(
    folder: &Path,
    from: &str,
    to: &str,
    all: bool,
    max_paths: usize,
    package: Option<&str>,
    plugin_host: &PluginHostConfig,
) -> Result<TraceReport, TraceCommandError> {
    let context = WorkspaceContext::load(folder, plugin_host)?;
    trace_with_workspace(folder, context.as_ref(), from, to, all, max_paths, package)
}

pub(crate) fn trace_with_workspace(
    folder: &Path,
    workspace: WorkspaceRef<'_>,
    from: &str,
    to: &str,
    all: bool,
    max_paths: usize,
    package: Option<&str>,
) -> Result<TraceReport, TraceCommandError> {
    let model = workspace.measure_working_tree_model_for_package(package)?;
    let from_path = resolve_model_path(from, folder, workspace.repository.root(), &model)?;
    let to_path = resolve_model_path(to, folder, workspace.repository.root(), &model)?;
    Ok(TraceReport::trace(
        &model, &from_path, &to_path, all, max_paths,
    )?)
}

pub(crate) fn trace_export(
    folder: &Path,
    raw_file: &str,
    export_name: &str,
    plugin_host: &PluginHostConfig,
) -> Result<ExportTraceReport, TraceCommandError> {
    let context = WorkspaceContext::load(folder, plugin_host)?;
    trace_export_with_workspace(folder, context.as_ref(), raw_file, export_name)
}

pub(crate) fn trace_export_with_workspace(
    folder: &Path,
    workspace: WorkspaceRef<'_>,
    raw_file: &str,
    export_name: &str,
) -> Result<ExportTraceReport, TraceCommandError> {
    let snapshot = workspace.measure_working_tree_snapshot()?;
    let policy = ConfigUnusedExportsPolicy(&workspace.configuration.unused_exports);
    for language in &snapshot.languages {
        if let Ok(resolved) = resolve_model_path(
            raw_file,
            folder,
            workspace.repository.root(),
            &language.model,
        ) {
            let entry_points = snapshot
                .entry_points_by_language
                .get(&language.plugin)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let explicit_entry_points = snapshot
                .explicit_entry_points_by_language
                .get(&language.plugin)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            return Ok(ExportTraceReport::trace(
                &language.model,
                entry_points,
                explicit_entry_points,
                &policy,
                &resolved,
                export_name,
            )?);
        }
    }
    Err(TraceCommandError::UnknownModule {
        path: raw_file.to_owned(),
    })
}

pub(crate) fn split_export_specifier(raw: &str) -> Option<(&str, &str)> {
    let (file_part, export_part) = raw.rsplit_once(':')?;
    if file_part.is_empty() || export_part.is_empty() || export_part.contains('/') {
        return None;
    }
    Some((file_part, export_part))
}

fn resolve_model_path(
    raw: &str,
    folder: &Path,
    repository_root: &Path,
    model: &CodeModel,
) -> Result<RepoPath, TraceCommandError> {
    let normalized = normalize_relative_str(raw);
    if let Ok(candidate) = RepoPath::new(normalized)
        && model.files.iter().any(|file| file.path == candidate)
    {
        return Ok(candidate);
    }
    if let (Ok(canonical_root), Ok(canonical_target)) = (
        std::fs::canonicalize(repository_root),
        std::fs::canonicalize(folder.join(raw)),
    ) && let Ok(relative) = canonical_target.strip_prefix(&canonical_root)
    {
        let joined = relative
            .components()
            .filter_map(|component| component.as_os_str().to_str())
            .collect::<Vec<_>>()
            .join("/");
        if let Ok(candidate) = RepoPath::new(joined)
            && model.files.iter().any(|file| file.path == candidate)
        {
            return Ok(candidate);
        }
    }
    Err(TraceCommandError::UnknownModule {
        path: raw.to_owned(),
    })
}

fn normalize_relative_str(raw: &str) -> String {
    let mut normalized = raw.replace('\\', "/");
    while let Some(stripped) = normalized.strip_prefix("./") {
        normalized = stripped.to_owned();
    }
    normalized
}
