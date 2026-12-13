use std::fmt::Write as _;

use codeint_config::AgentFormat;
use serde::Serialize;

use crate::ReportError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AgentStatusReport {
    pub config_root: String,
    pub agents: Vec<AgentStatusEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AgentStatusEntry {
    pub client: &'static str,
    pub name: &'static str,
    pub config_path: String,
    pub detected: bool,
    pub config_exists: bool,
    pub registered: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentInstallAction {
    Create,
    Update,
    Remove,
    Unchanged,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AgentHookEntry {
    pub hook: &'static str,
    #[serde(flatten)]
    pub change: AgentInstructionsEntry,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AgentInstructionsEntry {
    pub path: String,
    pub action: AgentInstallAction,
    pub written: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preview: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AgentInstallReport {
    pub config_root: String,
    pub dry_run: bool,
    pub results: Vec<AgentInstallEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hooks: Vec<AgentHookEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instructions: Option<AgentInstructionsEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AgentInstallEntry {
    pub client: &'static str,
    pub name: &'static str,
    pub config_path: String,
    pub action: AgentInstallAction,
    pub written: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preview: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AgentUninstallReport {
    pub dry_run: bool,
    pub hooks: Vec<AgentHookEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instructions: Option<AgentInstructionsEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl AgentStatusReport {
    pub fn render(&self, format: AgentFormat) -> Result<String, ReportError> {
        crate::render_text_report(self, format.into(), format_status_text)
    }
}

impl AgentInstallReport {
    pub fn render(&self, format: AgentFormat) -> Result<String, ReportError> {
        crate::render_text_report(self, format.into(), format_install_text)
    }
}

impl AgentUninstallReport {
    pub fn render(&self, format: AgentFormat) -> Result<String, ReportError> {
        crate::render_text_report(self, format.into(), format_uninstall_text)
    }
}

fn format_status_text(report: &AgentStatusReport) -> String {
    let mut lines = vec![format!("config_root: {}", report.config_root)];
    for entry in &report.agents {
        let detection = if entry.detected {
            "detected"
        } else {
            "not detected"
        };
        let registration = if entry.registered {
            "registered"
        } else {
            "not registered"
        };
        lines.push(format!(
            "{} ({}): {}, {} ({})",
            entry.client, entry.name, detection, registration, entry.config_path
        ));
    }
    lines.join("\n")
}

fn format_install_text(report: &AgentInstallReport) -> String {
    let mut buf = String::new();
    let mode = mode_label(report.dry_run);
    let _ = writeln!(buf, "mode: {mode}\nconfig_root: {}", report.config_root);
    for entry in &report.results {
        let verb = install_action_label(entry.action, report.dry_run);
        let _ = writeln!(
            buf,
            "{} ({}): {} ({})",
            entry.client, entry.name, verb, entry.config_path
        );
        append_preview(&mut buf, entry.preview.as_deref());
    }
    finish_repo_text(
        buf,
        &report.hooks,
        report.instructions.as_ref(),
        report.note.as_deref(),
        report.dry_run,
    )
}

fn format_uninstall_text(report: &AgentUninstallReport) -> String {
    let buf = format!("mode: {}\n", mode_label(report.dry_run));
    finish_repo_text(
        buf,
        &report.hooks,
        report.instructions.as_ref(),
        report.note.as_deref(),
        report.dry_run,
    )
}

fn finish_repo_text(
    mut buf: String,
    hooks: &[AgentHookEntry],
    instructions: Option<&AgentInstructionsEntry>,
    note: Option<&str>,
    dry_run: bool,
) -> String {
    for hook in hooks {
        let verb = install_action_label(hook.change.action, dry_run);
        let _ = writeln!(buf, "hook ({}): {} ({})", hook.hook, verb, hook.change.path);
        append_preview(&mut buf, hook.change.preview.as_deref());
    }
    if let Some(entry) = instructions {
        let verb = install_action_label(entry.action, dry_run);
        let _ = writeln!(buf, "instructions: {} ({})", verb, entry.path);
        append_preview(&mut buf, entry.preview.as_deref());
    }
    if let Some(note) = note {
        let _ = writeln!(buf, "note: {note}");
    }
    buf.trim_end_matches('\n').to_owned()
}

fn mode_label(dry_run: bool) -> &'static str {
    if dry_run {
        "dry-run (no files modified)"
    } else {
        "apply"
    }
}

fn append_preview(buf: &mut String, preview: Option<&str>) {
    if let Some(preview) = preview {
        for preview_line in preview.lines() {
            let _ = writeln!(buf, "  {preview_line}");
        }
    }
}

fn install_action_label(action: AgentInstallAction, dry_run: bool) -> &'static str {
    match (action, dry_run) {
        (AgentInstallAction::Create, true) => "would create",
        (AgentInstallAction::Create, false) => "created",
        (AgentInstallAction::Update, true) => "would update",
        (AgentInstallAction::Update, false) => "updated",
        (AgentInstallAction::Remove, true) => "would remove",
        (AgentInstallAction::Remove, false) => "removed",
        (AgentInstallAction::Unchanged, _) => "unchanged",
    }
}
