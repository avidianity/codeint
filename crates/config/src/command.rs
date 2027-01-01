use std::path::PathBuf;

use crate::OutputFormat;
use crate::PluginKind;
use crate::PluginLimits;
use crate::calendar_day::CalendarDay;
use crate::churn::{ChurnFormat, ChurnWindow};
use crate::coupling::CouplingSettings;
use crate::resolved::ConfigOverrides;

pub(crate) const DEFAULT_PLUGIN_DOWNLOAD_TIMEOUT_SECONDS: u64 = 60;
pub const DEFAULT_PLUGIN_MAX_DOWNLOAD_BYTES: u64 = 50 * 1024 * 1024;
pub(crate) const MAX_PLUGIN_DOWNLOAD_MIB: u64 = (i64::MAX as u64) / (1024 * 1024);
pub(crate) const WORST_FINDINGS_PER_METRIC: usize = 20;
pub const DEFAULT_MAX_TRACE_PATHS: usize = 10;
pub const DEFAULT_RENAME_THRESHOLD: u8 = 50;
pub const MAX_RENAME_THRESHOLD: u8 = 100;
pub const DEFAULT_UPDATE_CONNECT_TIMEOUT_SECONDS: u64 = 15;
pub const DEFAULT_UPDATE_METADATA_MAX_TIME_SECONDS: u64 = 30;
pub const DEFAULT_UPDATE_DOWNLOAD_MAX_TIME_SECONDS: u64 = 300;
pub const DEFAULT_CHECK_RUN_NAME: &str = "codeint";
pub const CHECK_RUN_ANNOTATIONS_PER_REQUEST: usize = 50;
pub const DEFAULT_CHECK_RUN_MAX_ANNOTATIONS: usize = 250;
pub const CHECK_RUN_SUMMARY_MAX_BYTES: usize = 65_535;
pub const CHECK_RUN_ANNOTATION_MESSAGE_MAX_BYTES: usize = 65_535;
pub const CHECK_RUN_API_ERROR_MAX_CHARS: usize = 200;
pub const DEFAULT_CHECK_RUN_CONNECT_TIMEOUT_SECONDS: u64 = 15;
pub const DEFAULT_CHECK_RUN_MAX_TIME_SECONDS: u64 = 30;
pub const DEFAULT_GITHUB_API_URL: &str = "https://api.github.com";
pub const DEFAULT_AGENT_HOOK_BASE_REF: &str = "origin/main";
pub const DEFAULT_AGENT_INSTRUCTIONS_FILE: &str = "AGENTS.md";
const LATEST_COMMITS_OF_A_TREND: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginHostConfig {
    pub cache_dir: Option<PathBuf>,
    pub ca_cert: Option<PathBuf>,
    pub download_timeout_seconds: u64,
    pub max_download_bytes: u64,
    pub compiled_plugin_cache: Option<PathBuf>,
}

impl Default for PluginHostConfig {
    fn default() -> PluginHostConfig {
        PluginHostConfig {
            cache_dir: None,
            ca_cert: None,
            download_timeout_seconds: DEFAULT_PLUGIN_DOWNLOAD_TIMEOUT_SECONDS,
            max_download_bytes: DEFAULT_PLUGIN_MAX_DOWNLOAD_BYTES,
            compiled_plugin_cache: None,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("cannot read the current folder")]
    CurrentFolder(#[source] std::io::Error),
    #[error("{} does not exist", path.display())]
    MissingPath { path: PathBuf },
    #[error("{} is not a folder", path.display())]
    NotAFolder { path: PathBuf },
    #[error("cannot open {}", path.display())]
    UnreadablePath {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error(
        "cannot write the report to {}: {} is not a folder that exists",
        path.display(),
        folder.display()
    )]
    MissingOutputFolder { path: PathBuf, folder: PathBuf },
    #[error("cannot determine the home folder for agent configuration")]
    MissingAgentHome,
    #[error(
        "CODEINT_PLUGIN_MAX_DOWNLOAD_MB must be a positive integer in MiB up to {MAX_PLUGIN_DOWNLOAD_MIB}, got {value:?}"
    )]
    InvalidPluginMaxDownloadMb { value: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReportDestination {
    StandardOutput,
    File(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReportInput {
    StandardInput,
    File(PathBuf),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindingsShown {
    WorstPerMetric(usize),
    All,
}

impl Default for FindingsShown {
    fn default() -> FindingsShown {
        FindingsShown::WorstPerMetric(WORST_FINDINGS_PER_METRIC)
    }
}

macro_rules! impl_full_output_format {
    ($target:ident) => {
        impl From<OutputFormat> for $target {
            fn from(format: OutputFormat) -> $target {
                match format {
                    OutputFormat::Toon => $target::Toon,
                    OutputFormat::Text => $target::Text,
                    OutputFormat::Json => $target::Json,
                    OutputFormat::Sarif => $target::Sarif,
                    OutputFormat::Markdown => $target::Markdown,
                    OutputFormat::Codeclimate => $target::Codeclimate,
                }
            }
        }
    };
}

macro_rules! impl_subset_output_format {
    ($target:ident, $supported:expr, $($from:ident => $to:ident),+ $(,)?) => {
        impl $target {
            pub const SUPPORTED: &'static [&'static str] = $supported;

            pub fn try_from_output_format(format: OutputFormat) -> Option<$target> {
                match format {
                    $(OutputFormat::$from => Some($target::$to),)+
                    _ => None,
                }
            }
        }
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum ReportFormat {
    Toon,
    Text,
    Json,
    Sarif,
    Markdown,
    Codeclimate,
}

impl_full_output_format!(ReportFormat);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum CheckRunConclusionMode {
    #[default]
    Auto,
    Neutral,
    Failure,
}

#[derive(Clone, PartialEq, Eq)]
pub struct CheckRunPublishConfig {
    pub repository: Option<String>,
    pub api_url: String,
    pub token: Option<String>,
    pub connect_timeout_seconds: u64,
    pub max_time_seconds: u64,
}

impl CheckRunPublishConfig {
    pub fn new(
        repository: Option<String>,
        api_url: String,
        token: Option<String>,
    ) -> CheckRunPublishConfig {
        CheckRunPublishConfig {
            repository,
            api_url,
            token,
            connect_timeout_seconds: DEFAULT_CHECK_RUN_CONNECT_TIMEOUT_SECONDS,
            max_time_seconds: DEFAULT_CHECK_RUN_MAX_TIME_SECONDS,
        }
    }
}

impl std::fmt::Debug for CheckRunPublishConfig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CheckRunPublishConfig")
            .field("repository", &self.repository)
            .field("api_url", &self.api_url)
            .field("token", &self.token.as_ref().map(|_| "[REDACTED]"))
            .field("connect_timeout_seconds", &self.connect_timeout_seconds)
            .field("max_time_seconds", &self.max_time_seconds)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckRunConfig {
    pub name: String,
    pub base_ref: Option<String>,
    pub env_base_ref: Option<String>,
    pub head_sha: Option<String>,
    pub conclusion: CheckRunConclusionMode,
    pub max_annotations: usize,
    pub publish: Option<CheckRunPublishConfig>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReportMode {
    Render {
        all: bool,
        format: Option<ReportRenderFormat>,
    },
    CheckRun(CheckRunConfig),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum ReportRenderFormat {
    Toon,
    Text,
    Json,
    Sarif,
    Markdown,
    Codeclimate,
}

impl_full_output_format!(ReportRenderFormat);

impl ReportRenderFormat {
    pub fn as_report_format(self) -> ReportFormat {
        match self {
            ReportRenderFormat::Toon => ReportFormat::Toon,
            ReportRenderFormat::Text => ReportFormat::Text,
            ReportRenderFormat::Json => ReportFormat::Json,
            ReportRenderFormat::Sarif => ReportFormat::Sarif,
            ReportRenderFormat::Markdown => ReportFormat::Markdown,
            ReportRenderFormat::Codeclimate => ReportFormat::Codeclimate,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum TrendFormat {
    Toon,
    Text,
    Json,
    Markdown,
}

impl_subset_output_format!(
    TrendFormat,
    &["toon", "text", "json", "markdown"],
    Toon => Toon,
    Text => Text,
    Json => Json,
    Markdown => Markdown,
);

impl_subset_output_format!(
    ChurnFormat,
    &["toon", "text", "json", "markdown"],
    Toon => Toon,
    Text => Text,
    Json => Json,
    Markdown => Markdown,
);

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum GuardFormat {
    Text,
    Toon,
    Json,
}

pub type ExplainFormat = GuardFormat;

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum SchemaFormat {
    Json,
    Toon,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum InitFormat {
    #[default]
    Jsonc,
    Json,
    Toml,
    Yaml,
}

impl InitFormat {
    pub fn file_name(self) -> &'static str {
        match self {
            InitFormat::Jsonc => "codeint.jsonc",
            InitFormat::Json => "codeint.json",
            InitFormat::Toml => "codeint.toml",
            InitFormat::Yaml => "codeint.yaml",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum ConfigFormat {
    Text,
    Toon,
    Json,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum AgentFormat {
    Text,
    Toon,
    Json,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum RatchetFormat {
    Text,
    Toon,
    Json,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum BaselineFormat {
    Text,
    Toon,
    Json,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum StateCheckFormat {
    Toon,
    Text,
    Json,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum DoctorFormat {
    Text,
    Json,
    Toon,
}

pub type PluginTestFormat = DoctorFormat;

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum ImpactFormat {
    Toon,
    Json,
    Text,
}

impl_subset_output_format!(
    ImpactFormat,
    &["toon", "text", "json"],
    Toon => Toon,
    Text => Text,
    Json => Json,
);

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum TraceFormat {
    Toon,
    Json,
    Text,
}

impl_subset_output_format!(
    TraceFormat,
    &["toon", "text", "json"],
    Toon => Toon,
    Text => Text,
    Json => Json,
);

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum AgentClient {
    ClaudeCode,
    Cursor,
    Codex,
}

impl AgentClient {
    pub const ALL: [AgentClient; 3] = [
        AgentClient::ClaudeCode,
        AgentClient::Cursor,
        AgentClient::Codex,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            AgentClient::ClaudeCode => "claude-code",
            AgentClient::Cursor => "cursor",
            AgentClient::Codex => "codex",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            AgentClient::ClaudeCode => "Claude Code",
            AgentClient::Cursor => "Cursor",
            AgentClient::Codex => "Codex",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum AgentHook {
    PreCommit,
    PrePush,
}

impl AgentHook {
    pub const ALL: [AgentHook; 2] = [AgentHook::PreCommit, AgentHook::PrePush];

    pub fn as_str(self) -> &'static str {
        match self {
            AgentHook::PreCommit => "pre-commit",
            AgentHook::PrePush => "pre-push",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentCommand {
    Status {
        config_root: PathBuf,
        client: Option<AgentClient>,
        format: AgentFormat,
    },
    Install {
        config_root: PathBuf,
        folder: PathBuf,
        client: Option<AgentClient>,
        hooks: Vec<AgentHook>,
        base_ref: String,
        instructions: Option<PathBuf>,
        dry_run: bool,
        format: AgentFormat,
    },
    Uninstall {
        folder: PathBuf,
        hooks: Vec<AgentHook>,
        instructions: Option<PathBuf>,
        dry_run: bool,
        format: AgentFormat,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum PluginCommand {
    Test {
        plugin_host: PluginHostConfig,
        path: PathBuf,
        kind: PluginKind,
        sources: Vec<PathBuf>,
        limits: PluginLimits,
        format: PluginTestFormat,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateUpdateCommand<F> {
    pub folder: PathBuf,
    pub reset: bool,
    pub coverage_reports: Vec<PathBuf>,
    pub mutation_reports: Vec<PathBuf>,
    pub format: F,
    pub plugin_host: PluginHostConfig,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RatchetCommand {
    Update(StateUpdateCommand<RatchetFormat>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BaselineCommand {
    Update(StateUpdateCommand<BaselineFormat>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateCommand {
    Check {
        folder: PathBuf,
        base_ref: String,
        head_ref: Option<String>,
        rename_threshold: u8,
        destination: ReportDestination,
        format: StateCheckFormat,
        plugin_host: PluginHostConfig,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrendRange {
    Latest(usize),
    Since(CalendarDay),
}

impl Default for TrendRange {
    fn default() -> TrendRange {
        TrendRange::Latest(LATEST_COMMITS_OF_A_TREND)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, clap::ValueEnum)]
pub enum FixMetric {
    #[value(name = "unused_dependencies", alias = "unused-dependencies")]
    UnusedDependencies,
    #[value(
        name = "dev_in_production_dependencies",
        alias = "dev-in-production-dependencies"
    )]
    DevInProductionDependencies,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Check {
        folder: PathBuf,
        destination: ReportDestination,
        findings: FindingsShown,
        format: Option<ReportFormat>,
        package: Option<String>,
        owner: Option<String>,
        coverage_reports: Vec<PathBuf>,
        mutation_reports: Vec<PathBuf>,
        ignore_baseline: bool,
        plugin_host: PluginHostConfig,
    },
    Diff {
        folder: PathBuf,
        base_ref: String,
        head_ref: Option<String>,
        rename_threshold: u8,
        destination: ReportDestination,
        findings: FindingsShown,
        format: Option<ReportFormat>,
        package: Option<String>,
        owner: Option<String>,
        result_cache: Option<PathBuf>,
        plugin_host: PluginHostConfig,
    },
    Trend {
        folder: PathBuf,
        range: TrendRange,
        destination: ReportDestination,
        format: Option<TrendFormat>,
        result_cache: Option<PathBuf>,
        plugin_host: PluginHostConfig,
    },
    Impact {
        folder: PathBuf,
        paths: Vec<String>,
        changed: Option<String>,
        depth: Option<usize>,
        package: Option<String>,
        destination: ReportDestination,
        format: Option<ImpactFormat>,
        plugin_host: PluginHostConfig,
    },
    Trace {
        folder: PathBuf,
        from: String,
        to: Option<String>,
        export: Option<String>,
        all: bool,
        max_paths: usize,
        package: Option<String>,
        destination: ReportDestination,
        format: Option<TraceFormat>,
        plugin_host: PluginHostConfig,
    },
    Init {
        folder: PathBuf,
        adopt: bool,
        format: InitFormat,
        plugin_host: PluginHostConfig,
    },
    Update {
        check_only: bool,
        version: Option<String>,
        release_base_url: Option<String>,
    },
    Mcp {
        folder: PathBuf,
        result_cache: Option<PathBuf>,
        plugin_host: PluginHostConfig,
    },
    Lsp {
        folder: PathBuf,
        plugin_host: PluginHostConfig,
    },
    Guard {
        folder: PathBuf,
        target: PathBuf,
        format: GuardFormat,
    },
    Explain {
        topic: String,
        format: ExplainFormat,
    },
    Fix {
        folder: PathBuf,
        dry_run: bool,
        only: Vec<FixMetric>,
        plugin_host: PluginHostConfig,
    },
    Schema {
        destination: ReportDestination,
        format: SchemaFormat,
    },
    Config {
        folder: PathBuf,
        format: ConfigFormat,
        overrides: ConfigOverrides,
    },
    Report {
        folder: PathBuf,
        input: ReportInput,
        destination: ReportDestination,
        mode: ReportMode,
    },
    Doctor {
        folder: PathBuf,
        format: DoctorFormat,
        plugin_host: PluginHostConfig,
    },
    Agent(AgentCommand),
    Ratchet(RatchetCommand),
    Plugin(PluginCommand),
    Baseline(BaselineCommand),
    State(StateCommand),
    Churn {
        folder: PathBuf,
        window: ChurnWindow,
        destination: ReportDestination,
        findings: FindingsShown,
        format: Option<ChurnFormat>,
        plugin_host: PluginHostConfig,
    },
    Coupling {
        folder: PathBuf,
        settings: CouplingSettings,
        destination: ReportDestination,
        findings: FindingsShown,
        format: Option<ChurnFormat>,
        plugin_host: PluginHostConfig,
    },
}

#[derive(Debug)]
pub struct Invocation {
    pub command: Command,
}
