use std::fs;
use std::path::{Path, PathBuf};

use codeint_config::{AgentClient, AgentHook};
use codeint_report::{
    AgentInstallAction, AgentInstallEntry, AgentInstallReport, AgentStatusEntry, AgentStatusReport,
    AgentUninstallReport,
};
use serde_json::{Map as JsonMap, Value as JsonValue};

pub(crate) use crate::agent_fs::AgentError;
use crate::agent_fs::{ConfigTarget, atomic_write, read_config_file, resolve_config_target};
use crate::agent_repo;

const CODEINT_SERVER_NAME: &str = "codeint";
const CODEINT_COMMAND: &str = "codeint";
const CODEINT_MCP_ARG: &str = "mcp";
const JSON_MCP_KEY: &str = "mcpServers";
const TOML_MCP_KEY: &str = "mcp_servers";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConfigFormat {
    Json,
    Toml,
}

enum MergeOutcome {
    Unchanged,
    Changed(String),
}

struct PlannedUpdate {
    client: AgentClient,
    config_path: PathBuf,
    write_path: PathBuf,
    action: AgentInstallAction,
    content: Option<String>,
}

pub(crate) struct AgentInstallOptions<'a> {
    pub repo_root: &'a Path,
    pub hooks: &'a [AgentHook],
    pub base_ref: &'a str,
    pub instructions: Option<&'a Path>,
}

trait ConfigDocument: Sized {
    const MCP_KEY: &'static str;

    fn empty() -> Self;
    fn parse(path: &Path, raw: &str) -> Result<Self, AgentError>;
    fn render(&self, path: &Path) -> Result<String, AgentError>;
    fn child_object(&self, key: &str) -> Result<Option<&Self>, ()>;
    fn ensure_child_object(&mut self, key: &str) -> Result<&mut Self, ()>;
    fn matches_codeint_mcp(&self) -> bool;
    fn write_codeint_mcp(&mut self);
}

impl ConfigDocument for JsonMap<String, JsonValue> {
    const MCP_KEY: &'static str = JSON_MCP_KEY;

    fn empty() -> Self {
        JsonMap::new()
    }

    fn parse(path: &Path, raw: &str) -> Result<Self, AgentError> {
        let parsed: JsonValue =
            serde_json::from_str(raw).map_err(|source| AgentError::InvalidJson {
                path: path.to_path_buf(),
                source,
            })?;
        match parsed {
            JsonValue::Object(map) => Ok(map),
            _ => Err(AgentError::ExpectedRootObject {
                path: path.to_path_buf(),
            }),
        }
    }

    fn render(&self, path: &Path) -> Result<String, AgentError> {
        let mut rendered =
            serde_json::to_string_pretty(&JsonValue::Object(self.clone())).map_err(|source| {
                AgentError::SerializeJson {
                    path: path.to_path_buf(),
                    source,
                }
            })?;
        rendered.push('\n');
        Ok(rendered)
    }

    fn child_object(&self, key: &str) -> Result<Option<&Self>, ()> {
        match self.get(key) {
            None => Ok(None),
            Some(JsonValue::Object(map)) => Ok(Some(map)),
            Some(_) => Err(()),
        }
    }

    fn ensure_child_object(&mut self, key: &str) -> Result<&mut Self, ()> {
        self.entry(key.to_owned())
            .or_insert_with(|| JsonValue::Object(JsonMap::new()))
            .as_object_mut()
            .ok_or(())
    }

    fn matches_codeint_mcp(&self) -> bool {
        self.get("command") == Some(&JsonValue::String(CODEINT_COMMAND.to_owned()))
            && self.get("args") == Some(&serde_json::json!([CODEINT_MCP_ARG]))
    }

    fn write_codeint_mcp(&mut self) {
        self.insert(
            "command".to_owned(),
            JsonValue::String(CODEINT_COMMAND.to_owned()),
        );
        self.insert("args".to_owned(), serde_json::json!([CODEINT_MCP_ARG]));
    }
}

impl ConfigDocument for toml::Table {
    const MCP_KEY: &'static str = TOML_MCP_KEY;

    fn empty() -> Self {
        toml::Table::new()
    }

    fn parse(path: &Path, raw: &str) -> Result<Self, AgentError> {
        toml::from_str::<toml::Table>(raw).map_err(|source| AgentError::InvalidToml {
            path: path.to_path_buf(),
            source,
        })
    }

    fn render(&self, path: &Path) -> Result<String, AgentError> {
        let mut rendered =
            toml::to_string_pretty(self).map_err(|source| AgentError::SerializeToml {
                path: path.to_path_buf(),
                source,
            })?;
        if !rendered.ends_with('\n') {
            rendered.push('\n');
        }
        Ok(rendered)
    }

    fn child_object(&self, key: &str) -> Result<Option<&Self>, ()> {
        self.get(key)
            .map(|value| value.as_table().ok_or(()))
            .transpose()
    }

    fn ensure_child_object(&mut self, key: &str) -> Result<&mut Self, ()> {
        if !self.contains_key(key) {
            self.insert(key.to_owned(), toml::Value::Table(toml::Table::new()));
        }
        self.get_mut(key)
            .and_then(toml::Value::as_table_mut)
            .ok_or(())
    }

    fn matches_codeint_mcp(&self) -> bool {
        matches!(
            (self.get("command"), self.get("args")),
            (Some(toml::Value::String(cmd)), Some(toml::Value::Array(args)))
                if cmd == CODEINT_COMMAND
                    && args.len() == 1
                    && args[0].as_str() == Some(CODEINT_MCP_ARG)
        )
    }

    fn write_codeint_mcp(&mut self) {
        let args = vec![toml::Value::from(CODEINT_MCP_ARG)];
        self.insert("command".to_owned(), toml::Value::from(CODEINT_COMMAND));
        self.insert("args".to_owned(), toml::Value::from(args));
    }
}

pub(crate) fn status(
    config_root: &Path,
    selected: Option<AgentClient>,
) -> Result<AgentStatusReport, AgentError> {
    let clients = selected.map_or_else(|| AgentClient::ALL.to_vec(), |client| vec![client]);
    let mut agents = Vec::with_capacity(clients.len());
    for client in clients {
        agents.push(inspect_client(config_root, client)?);
    }
    Ok(AgentStatusReport {
        config_root: config_root.display().to_string(),
        agents,
    })
}

pub(crate) fn install(
    config_root: &Path,
    selected: Option<AgentClient>,
    dry_run: bool,
) -> Result<AgentInstallReport, AgentError> {
    install_with_options(
        config_root,
        selected,
        &AgentInstallOptions {
            repo_root: config_root,
            hooks: &[],
            base_ref: codeint_config::DEFAULT_AGENT_HOOK_BASE_REF,
            instructions: None,
        },
        dry_run,
    )
}

pub(crate) fn install_with_options(
    config_root: &Path,
    selected: Option<AgentClient>,
    options: &AgentInstallOptions<'_>,
    dry_run: bool,
) -> Result<AgentInstallReport, AgentError> {
    let targets = resolve_install_targets(config_root, selected);
    if targets.is_empty() && options.hooks.is_empty() && options.instructions.is_none() {
        return Ok(empty_install_report(config_root, dry_run));
    }
    let plans = plan_client_updates(config_root, targets)?;
    let hook_plans =
        agent_repo::plan_install_hooks(options.repo_root, options.hooks, options.base_ref)?;
    let instructions_plan = agent_repo::plan_install_instructions(
        options.repo_root,
        options.instructions,
        options.base_ref,
    )?;
    Ok(AgentInstallReport {
        config_root: config_root.display().to_string(),
        dry_run,
        results: apply_client_plans(plans, dry_run)?,
        hooks: agent_repo::apply_hook_plans(hook_plans, dry_run)?,
        instructions: agent_repo::apply_instructions_plan(instructions_plan, dry_run)?,
        note: None,
    })
}

fn empty_install_report(config_root: &Path, dry_run: bool) -> AgentInstallReport {
    AgentInstallReport {
        config_root: config_root.display().to_string(),
        dry_run,
        results: Vec::new(),
        hooks: Vec::new(),
        instructions: None,
        note: Some(
            "No supported coding agents detected; pass --client <name> to configure one explicitly."
                .to_owned(),
        ),
    }
}

fn plan_client_updates(
    config_root: &Path,
    targets: Vec<AgentClient>,
) -> Result<Vec<PlannedUpdate>, AgentError> {
    targets
        .into_iter()
        .map(|client| plan_client_update(config_root, client))
        .collect()
}

fn apply_client_plans(
    plans: Vec<PlannedUpdate>,
    dry_run: bool,
) -> Result<Vec<AgentInstallEntry>, AgentError> {
    plans
        .into_iter()
        .map(|plan| apply_or_preview(plan, dry_run))
        .collect()
}

pub(crate) fn uninstall(
    repo_root: &Path,
    hooks: &[AgentHook],
    instructions: Option<&Path>,
    dry_run: bool,
) -> Result<AgentUninstallReport, AgentError> {
    agent_repo::uninstall(repo_root, hooks, instructions, dry_run)
}

fn resolve_install_targets(config_root: &Path, selected: Option<AgentClient>) -> Vec<AgentClient> {
    match selected {
        Some(client) => vec![client],
        None => AgentClient::ALL
            .into_iter()
            .filter(|client| is_client_detected(config_root, *client))
            .collect(),
    }
}

fn apply_or_preview(plan: PlannedUpdate, dry_run: bool) -> Result<AgentInstallEntry, AgentError> {
    let (written, preview) = if dry_run {
        (false, plan.content)
    } else if let Some(content) = plan.content {
        atomic_write(&plan.write_path, content.as_bytes())?;
        (true, None)
    } else {
        (false, None)
    };
    Ok(AgentInstallEntry {
        client: plan.client.as_str(),
        name: plan.client.display_name(),
        config_path: plan.config_path.display().to_string(),
        action: plan.action,
        written,
        preview,
    })
}

fn inspect_client(config_root: &Path, client: AgentClient) -> Result<AgentStatusEntry, AgentError> {
    let config_path = client_config_path(config_root, client);
    let detected = is_client_detected(config_root, client);
    let (config_exists, registered) = match resolve_config_target(&config_path)? {
        ConfigTarget::Missing { .. } => (false, false),
        ConfigTarget::Existing { write_path } => {
            let raw = read_config_file(&write_path)?;
            let registered = match client_format(client) {
                ConfigFormat::Json => {
                    is_registered_in_doc::<JsonMap<String, JsonValue>>(&config_path, &raw)?
                }
                ConfigFormat::Toml => is_registered_in_doc::<toml::Table>(&config_path, &raw)?,
            };
            (true, registered)
        }
    };
    Ok(AgentStatusEntry {
        client: client.as_str(),
        name: client.display_name(),
        config_path: config_path.display().to_string(),
        detected,
        config_exists,
        registered,
    })
}

fn plan_client_update(
    config_root: &Path,
    client: AgentClient,
) -> Result<PlannedUpdate, AgentError> {
    let config_path = client_config_path(config_root, client);
    let (existed, write_path, existing) = match resolve_config_target(&config_path)? {
        ConfigTarget::Missing { write_path } => (false, write_path, None),
        ConfigTarget::Existing { write_path } => {
            let raw = read_config_file(&write_path)?;
            (true, write_path, Some(raw))
        }
    };
    let merge = match client_format(client) {
        ConfigFormat::Json => {
            merge_document::<JsonMap<String, JsonValue>>(&config_path, existing.as_deref())?
        }
        ConfigFormat::Toml => merge_document::<toml::Table>(&config_path, existing.as_deref())?,
    };
    let (action, content) = match merge {
        MergeOutcome::Unchanged => (AgentInstallAction::Unchanged, None),
        MergeOutcome::Changed(rendered) => {
            let action = if existed {
                AgentInstallAction::Update
            } else {
                AgentInstallAction::Create
            };
            (action, Some(rendered))
        }
    };
    Ok(PlannedUpdate {
        client,
        config_path,
        write_path,
        action,
        content,
    })
}

fn is_registered_in_doc<D: ConfigDocument>(path: &Path, raw: &str) -> Result<bool, AgentError> {
    if raw.trim().is_empty() {
        return Ok(false);
    }
    let root = D::parse(path, raw)?;
    doc_has_codeint_mcp(path, &root)
}

fn doc_has_codeint_mcp<D: ConfigDocument>(path: &Path, root: &D) -> Result<bool, AgentError> {
    let Some(servers) =
        root.child_object(D::MCP_KEY)
            .map_err(|()| AgentError::InvalidMcpSection {
                path: path.to_path_buf(),
                key: D::MCP_KEY,
            })?
    else {
        return Ok(false);
    };
    let Some(entry) = servers.child_object(CODEINT_SERVER_NAME).map_err(|()| {
        AgentError::InvalidCodeintEntry {
            path: path.to_path_buf(),
            key: CODEINT_SERVER_NAME,
        }
    })?
    else {
        return Ok(false);
    };
    Ok(entry.matches_codeint_mcp())
}

fn merge_document<D: ConfigDocument>(
    path: &Path,
    existing: Option<&str>,
) -> Result<MergeOutcome, AgentError> {
    let mut root = match existing.map(str::trim).filter(|text| !text.is_empty()) {
        Some(raw) => D::parse(path, raw)?,
        None => D::empty(),
    };
    if doc_has_codeint_mcp(path, &root)? {
        return Ok(MergeOutcome::Unchanged);
    }
    let servers =
        root.ensure_child_object(D::MCP_KEY)
            .map_err(|()| AgentError::InvalidMcpSection {
                path: path.to_path_buf(),
                key: D::MCP_KEY,
            })?;
    let entry = servers
        .ensure_child_object(CODEINT_SERVER_NAME)
        .map_err(|()| AgentError::InvalidCodeintEntry {
            path: path.to_path_buf(),
            key: CODEINT_SERVER_NAME,
        })?;
    entry.write_codeint_mcp();
    Ok(MergeOutcome::Changed(root.render(path)?))
}

fn client_config_path(config_root: &Path, client: AgentClient) -> PathBuf {
    match client {
        AgentClient::ClaudeCode => config_root.join(".claude.json"),
        AgentClient::Cursor => config_root.join(".cursor").join("mcp.json"),
        AgentClient::Codex => config_root.join(".codex").join("config.toml"),
    }
}

fn is_client_detected(config_root: &Path, client: AgentClient) -> bool {
    match client {
        AgentClient::ClaudeCode => {
            config_entry_present(&config_root.join(".claude.json"))
                || config_root.join(".claude").is_dir()
        }
        AgentClient::Cursor => {
            config_root.join(".cursor").is_dir()
                || config_entry_present(&config_root.join(".cursor").join("mcp.json"))
        }
        AgentClient::Codex => {
            config_root.join(".codex").is_dir()
                || config_entry_present(&config_root.join(".codex").join("config.toml"))
        }
    }
}

fn config_entry_present(path: &Path) -> bool {
    path.is_file() || fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink())
}

fn client_format(client: AgentClient) -> ConfigFormat {
    match client {
        AgentClient::ClaudeCode | AgentClient::Cursor => ConfigFormat::Json,
        AgentClient::Codex => ConfigFormat::Toml,
    }
}
