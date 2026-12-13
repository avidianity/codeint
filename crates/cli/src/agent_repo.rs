use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use codeint_config::AgentHook;
use codeint_report::{
    AgentHookEntry, AgentInstallAction, AgentInstructionsEntry, AgentUninstallReport,
};

use crate::agent_fs::{
    AgentError, ConfigTarget, atomic_write_with_mode, read_config_file, resolve_config_target,
};

const HOOK_START_MARKER: &str = "# codeint:start";
const HOOK_END_MARKER: &str = "# codeint:end";
const INSTRUCTIONS_START_MARKER: &str = "<!-- codeint:start -->";
const INSTRUCTIONS_END_MARKER: &str = "<!-- codeint:end -->";
const DEFAULT_INSTRUCTIONS_CANDIDATES: [&str; 2] = ["AGENTS.md", "CLAUDE.md"];

#[derive(Debug, Clone)]
pub(crate) struct HookPlan {
    hook: AgentHook,
    display_path: PathBuf,
    write_path: PathBuf,
    action: AgentInstallAction,
    content: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct InstructionsPlan {
    display_path: PathBuf,
    write_path: PathBuf,
    action: AgentInstallAction,
    content: Option<String>,
}

enum MarkerRange {
    Absent,
    Span { start: usize, end: usize },
}

pub(crate) fn plan_install_hooks(
    repo_root: &Path,
    hooks: &[AgentHook],
    base_ref: &str,
) -> Result<Vec<HookPlan>, AgentError> {
    if hooks.is_empty() {
        return Ok(Vec::new());
    }
    validate_base_ref(base_ref)?;
    let hooks_dir = resolve_git_hooks_dir(repo_root)?;
    let block = render_hook_block(base_ref);
    let mut plans = Vec::with_capacity(hooks.len());
    for &hook in hooks {
        plans.push(plan_install_hook(&hooks_dir, hook, &block)?);
    }
    Ok(plans)
}

pub(crate) fn plan_install_instructions(
    repo_root: &Path,
    instructions_path: Option<&Path>,
    base_ref: &str,
) -> Result<Option<InstructionsPlan>, AgentError> {
    let Some(relative_or_abs) = instructions_path else {
        return Ok(None);
    };
    validate_base_ref(base_ref)?;
    let display_path = resolve_repo_path(repo_root, relative_or_abs);
    let block = render_instructions_block(base_ref);
    let plan = match resolve_config_target(&display_path)? {
        ConfigTarget::Missing { write_path } => InstructionsPlan {
            display_path,
            write_path,
            action: AgentInstallAction::Create,
            content: Some(format!("{block}\n")),
        },
        ConfigTarget::Existing { write_path } => {
            let existing = read_config_file(&write_path)?;
            let updated = upsert_instructions_section(&display_path, &existing, &block)?;
            let (action, content) = if updated == existing {
                (AgentInstallAction::Unchanged, None)
            } else {
                (AgentInstallAction::Update, Some(updated))
            };
            InstructionsPlan {
                display_path,
                write_path,
                action,
                content,
            }
        }
    };
    Ok(Some(plan))
}

pub(crate) fn apply_hook_plans(
    plans: Vec<HookPlan>,
    dry_run: bool,
) -> Result<Vec<AgentHookEntry>, AgentError> {
    let mut entries = Vec::with_capacity(plans.len());
    for plan in plans {
        entries.push(apply_hook_plan(plan, dry_run)?);
    }
    Ok(entries)
}

pub(crate) fn apply_instructions_plan(
    plan: Option<InstructionsPlan>,
    dry_run: bool,
) -> Result<Option<AgentInstructionsEntry>, AgentError> {
    let Some(plan) = plan else {
        return Ok(None);
    };
    let (written, preview) =
        apply_text_action(&plan.write_path, plan.action, plan.content, dry_run, false)?;
    Ok(Some(AgentInstructionsEntry {
        path: plan.display_path.display().to_string(),
        action: plan.action,
        written,
        preview,
    }))
}

pub(crate) fn uninstall(
    repo_root: &Path,
    hooks: &[AgentHook],
    instructions: Option<&Path>,
    dry_run: bool,
) -> Result<AgentUninstallReport, AgentError> {
    let auto_discover = hooks.is_empty() && instructions.is_none();
    let hook_plans = plan_uninstall_hooks(repo_root, hooks, auto_discover)?;
    let instructions_plan = plan_uninstall_instructions(repo_root, instructions, auto_discover)?;
    let hook_entries = apply_hook_plans(hook_plans, dry_run)?;
    let instructions_entry = apply_instructions_plan(instructions_plan, dry_run)?;
    let nothing_found = hook_entries.is_empty() && instructions_entry.is_none();
    let note = nothing_found
        .then(|| "No codeint-managed Git hooks or instructions sections found.".to_owned());
    Ok(AgentUninstallReport {
        dry_run,
        hooks: hook_entries,
        instructions: instructions_entry,
        note,
    })
}

fn plan_install_hook(
    hooks_dir: &Path,
    hook: AgentHook,
    block: &str,
) -> Result<HookPlan, AgentError> {
    let display_path = hooks_dir.join(hook.as_str());
    match resolve_config_target(&display_path)? {
        ConfigTarget::Missing { write_path } => Ok(HookPlan {
            hook,
            display_path,
            write_path,
            action: AgentInstallAction::Create,
            content: Some(format!("#!/bin/sh\n{block}\n")),
        }),
        ConfigTarget::Existing { write_path } => {
            let existing = read_config_file(&write_path)?;
            let MarkerRange::Span { start, end } =
                find_marker_range(&display_path, &existing, HOOK_START_MARKER, HOOK_END_MARKER)?
            else {
                return Err(AgentError::UnmanagedHookExists {
                    hook: hook.as_str(),
                    path: display_path,
                });
            };
            let updated = replace_span(&existing, start, end, block);
            let (action, content) = if updated == existing {
                (AgentInstallAction::Unchanged, None)
            } else {
                (AgentInstallAction::Update, Some(updated))
            };
            Ok(HookPlan {
                hook,
                display_path,
                write_path,
                action,
                content,
            })
        }
    }
}

fn plan_uninstall_hooks(
    repo_root: &Path,
    hooks: &[AgentHook],
    auto_discover: bool,
) -> Result<Vec<HookPlan>, AgentError> {
    if hooks.is_empty() && !auto_discover {
        return Ok(Vec::new());
    }
    let hooks_dir = match resolve_git_hooks_dir(repo_root) {
        Ok(dir) => dir,
        Err(_) if auto_discover => return Ok(Vec::new()),
        Err(err) => return Err(err),
    };
    let targets: &[AgentHook] = if hooks.is_empty() {
        &AgentHook::ALL
    } else {
        hooks
    };
    let mut plans = Vec::new();
    for &hook in targets {
        if let Some(plan) = plan_uninstall_hook(&hooks_dir, hook, !auto_discover)? {
            plans.push(plan);
        }
    }
    Ok(plans)
}

fn plan_uninstall_hook(
    hooks_dir: &Path,
    hook: AgentHook,
    explicit: bool,
) -> Result<Option<HookPlan>, AgentError> {
    let display_path = hooks_dir.join(hook.as_str());
    match resolve_config_target(&display_path)? {
        ConfigTarget::Missing { write_path } => {
            if explicit {
                Ok(Some(HookPlan {
                    hook,
                    display_path,
                    write_path,
                    action: AgentInstallAction::Unchanged,
                    content: None,
                }))
            } else {
                Ok(None)
            }
        }
        ConfigTarget::Existing { write_path } => {
            let existing = read_config_file(&write_path)?;
            let MarkerRange::Span { start, end } =
                find_marker_range(&display_path, &existing, HOOK_START_MARKER, HOOK_END_MARKER)?
            else {
                if explicit {
                    return Err(AgentError::UnmanagedHookExists {
                        hook: hook.as_str(),
                        path: display_path,
                    });
                }
                return Ok(None);
            };
            let stripped = strip_marker_span(&existing, start, end);
            let (action, content) = if is_empty_hook_remainder(&stripped) {
                (AgentInstallAction::Remove, None)
            } else {
                (AgentInstallAction::Update, Some(stripped))
            };
            Ok(Some(HookPlan {
                hook,
                display_path,
                write_path,
                action,
                content,
            }))
        }
    }
}

fn plan_uninstall_instructions(
    repo_root: &Path,
    instructions: Option<&Path>,
    auto_discover: bool,
) -> Result<Option<InstructionsPlan>, AgentError> {
    if let Some(path) = instructions {
        let display_path = resolve_repo_path(repo_root, path);
        return plan_uninstall_instructions_file(display_path, true);
    }
    if !auto_discover {
        return Ok(None);
    }
    for candidate in DEFAULT_INSTRUCTIONS_CANDIDATES {
        let display_path = repo_root.join(candidate);
        if let Some(plan) = plan_uninstall_instructions_file(display_path, false)? {
            return Ok(Some(plan));
        }
    }
    Ok(None)
}

fn plan_uninstall_instructions_file(
    display_path: PathBuf,
    explicit: bool,
) -> Result<Option<InstructionsPlan>, AgentError> {
    match resolve_config_target(&display_path)? {
        ConfigTarget::Missing { write_path } => Ok(explicit.then_some(InstructionsPlan {
            display_path,
            write_path,
            action: AgentInstallAction::Unchanged,
            content: None,
        })),
        ConfigTarget::Existing { write_path } => {
            let existing = read_config_file(&write_path)?;
            let MarkerRange::Span { start, end } = find_marker_range(
                &display_path,
                &existing,
                INSTRUCTIONS_START_MARKER,
                INSTRUCTIONS_END_MARKER,
            )?
            else {
                return Ok(explicit.then_some(InstructionsPlan {
                    display_path,
                    write_path,
                    action: AgentInstallAction::Unchanged,
                    content: None,
                }));
            };
            let stripped = strip_marker_span(&existing, start, end);
            let (action, content) = if stripped.trim().is_empty() {
                (AgentInstallAction::Remove, None)
            } else {
                (AgentInstallAction::Update, Some(stripped))
            };
            Ok(Some(InstructionsPlan {
                display_path,
                write_path,
                action,
                content,
            }))
        }
    }
}

fn apply_hook_plan(plan: HookPlan, dry_run: bool) -> Result<AgentHookEntry, AgentError> {
    let (written, preview) =
        apply_text_action(&plan.write_path, plan.action, plan.content, dry_run, true)?;
    Ok(AgentHookEntry {
        hook: plan.hook.as_str(),
        change: AgentInstructionsEntry {
            path: plan.display_path.display().to_string(),
            action: plan.action,
            written,
            preview,
        },
    })
}

fn apply_text_action(
    write_path: &Path,
    action: AgentInstallAction,
    content: Option<String>,
    dry_run: bool,
    executable: bool,
) -> Result<(bool, Option<String>), AgentError> {
    if dry_run {
        return Ok((false, content));
    }
    match action {
        AgentInstallAction::Unchanged => Ok((false, None)),
        AgentInstallAction::Remove => {
            fs::remove_file(write_path)
                .map_err(|source| AgentError::io("remove", write_path, source))?;
            Ok((true, None))
        }
        AgentInstallAction::Create | AgentInstallAction::Update => {
            if let Some(rendered) = content {
                atomic_write_with_mode(write_path, rendered.as_bytes(), executable)?;
                Ok((true, None))
            } else {
                Ok((false, None))
            }
        }
    }
}

fn resolve_git_hooks_dir(repo_root: &Path) -> Result<PathBuf, AgentError> {
    let output = Command::new("git")
        .args(["rev-parse", "--git-path", "hooks"])
        .current_dir(repo_root)
        .output()
        .map_err(|_| AgentError::NotAGitRepository {
            path: repo_root.to_path_buf(),
        })?;
    if !output.status.success() {
        return Err(AgentError::NotAGitRepository {
            path: repo_root.to_path_buf(),
        });
    }
    let raw = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if raw.is_empty() {
        return Err(AgentError::NotAGitRepository {
            path: repo_root.to_path_buf(),
        });
    }
    let hooks_path = PathBuf::from(raw);
    if hooks_path.is_absolute() {
        Ok(hooks_path)
    } else {
        Ok(repo_root.join(hooks_path))
    }
}

fn resolve_repo_path(repo_root: &Path, path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        repo_root.join(path)
    }
}

fn validate_base_ref(base_ref: &str) -> Result<(), AgentError> {
    if base_ref.trim().is_empty()
        || base_ref.contains('\n')
        || base_ref.contains('\r')
        || base_ref.contains('\0')
    {
        return Err(AgentError::InvalidBaseRef {
            base_ref: base_ref.to_owned(),
        });
    }
    Ok(())
}

fn shell_single_quote(value: &str) -> String {
    let escaped = value.replace('\'', "'\\''");
    format!("'{escaped}'")
}

fn render_hook_block(base_ref: &str) -> String {
    let quoted_base = shell_single_quote(base_ref);
    format!("{HOOK_START_MARKER}\nset -eu\nexec codeint diff {quoted_base}\n{HOOK_END_MARKER}")
}

fn render_instructions_block(base_ref: &str) -> String {
    format!(
        "{INSTRUCTIONS_START_MARKER}\n\
## Code quality with codeint\n\n\
Run `codeint` before committing or opening a pull request to catch Software entropy and Hazard regressions early:\n\n\
- Run `codeint diff {base_ref}` before committing or pushing to check changes against `{base_ref}`.\n\
- Run `codeint check` to inspect whole-repository Software entropy and Budgets.\n\
- Run `codeint guard <file>` before creating or moving files to verify architectural boundaries.\n\
- Use the `codeint` MCP server tools (`check`, `diff`, `guard`, `impact`, `trace`, `churn`, `coupling`) when available.\n\
{INSTRUCTIONS_END_MARKER}"
    )
}

fn upsert_instructions_section(
    path: &Path,
    existing: &str,
    block: &str,
) -> Result<String, AgentError> {
    match find_marker_range(
        path,
        existing,
        INSTRUCTIONS_START_MARKER,
        INSTRUCTIONS_END_MARKER,
    )? {
        MarkerRange::Span { start, end } => Ok(replace_span(existing, start, end, block)),
        MarkerRange::Absent => {
            if existing.trim().is_empty() {
                return Ok(format!("{block}\n"));
            }
            let mut result = existing.to_owned();
            if !result.ends_with('\n') {
                result.push('\n');
            }
            if !result.ends_with("\n\n") {
                result.push('\n');
            }
            result.push_str(block);
            result.push('\n');
            Ok(result)
        }
    }
}

fn find_marker_range(
    path: &Path,
    text: &str,
    start_marker: &str,
    end_marker: &str,
) -> Result<MarkerRange, AgentError> {
    let start = text.find(start_marker);
    let end = text.find(end_marker);
    match (start, end) {
        (None, None) => Ok(MarkerRange::Absent),
        (Some(start_idx), Some(end_idx)) if start_idx < end_idx => Ok(MarkerRange::Span {
            start: start_idx,
            end: end_idx + end_marker.len(),
        }),
        _ => Err(AgentError::MalformedMarkers {
            path: path.to_path_buf(),
        }),
    }
}

fn replace_span(existing: &str, start: usize, end: usize, replacement: &str) -> String {
    let mut out = String::with_capacity(existing.len() + replacement.len());
    out.push_str(&existing[..start]);
    out.push_str(replacement);
    out.push_str(&existing[end..]);
    out
}

fn strip_marker_span(existing: &str, start: usize, end: usize) -> String {
    let before = existing[..start].trim_end_matches(['\n', '\r']);
    let after = existing[end..].trim_start_matches(['\n', '\r']);
    match (before.is_empty(), after.is_empty()) {
        (true, true) => String::new(),
        (false, true) => format!("{before}\n"),
        (true, false) => after.to_owned(),
        (false, false) => format!("{before}\n\n{after}"),
    }
}

fn is_empty_hook_remainder(stripped: &str) -> bool {
    let mut non_empty = stripped
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty());
    match (non_empty.next(), non_empty.next()) {
        (None, _) => true,
        (Some(first), None) => first.starts_with("#!"),
        _ => false,
    }
}
