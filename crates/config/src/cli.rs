use std::path::{Path, PathBuf};

use clap::Parser;

use crate::PluginLimits;
use crate::agent_home;
use crate::calendar_day::CalendarDay;
use crate::check_run_env;
use crate::churn::{ChurnSince, ChurnWindow};
use crate::command::{
    AgentCommand, BaselineCommand, CheckRunConfig, Command, ConfigError, ConfigFormat,
    DEFAULT_PLUGIN_DOWNLOAD_TIMEOUT_SECONDS, DEFAULT_PLUGIN_MAX_DOWNLOAD_BYTES, FindingsShown,
    Invocation, MAX_PLUGIN_DOWNLOAD_MIB, PluginCommand, PluginHostConfig, RatchetCommand,
    ReportDestination, ReportInput, ReportMode, ReportRenderFormat, SchemaFormat, StateCommand,
    TrendFormat, TrendRange, WORST_FINDINGS_PER_METRIC,
};
use crate::coupling::{CouplingRatio, CouplingSettings};
use crate::resolved::ConfigOverrides;
use crate::result_cache_folder;

mod args;
#[cfg(test)]
mod tests;

pub(crate) use args::Arguments;

use args::{
    AgentSubcommandArguments, BaselineSubcommandArguments, CheckRunArguments, CommandArguments,
    HistoryReportArguments, ImpactArguments, PluginSubcommandArguments, RatchetSubcommandArguments,
    ReportArguments, StateSubcommandArguments, TraceArguments,
};

const TEST_CA_CERT_VARIABLE: &str = "CODEINT_TEST_CA_CERT";
const PLUGIN_MAX_DOWNLOAD_MB_VARIABLE: &str = "CODEINT_PLUGIN_MAX_DOWNLOAD_MB";
const RELEASE_BASE_URL_VARIABLE: &str = "CODEINT_RELEASE_BASE_URL";
const PLUGIN_CACHE_SUBDIR: &str = "plugins";
const COMPILED_PLUGIN_CACHE_SUBDIR: &str = "plugins-compiled";
const NO_COMPILED_PLUGIN_CACHE_VARIABLE: &str = "CODEINT_NO_PLUGIN_COMPILE_CACHE";
const BYTES_PER_MIB: u64 = 1024 * 1024;

pub fn read_invocation() -> Result<Invocation, ConfigError> {
    let arguments = Arguments::parse();
    let current_folder = std::env::current_dir().map_err(ConfigError::CurrentFolder)?;
    let command = build_command(&current_folder, arguments.command)?;
    Ok(Invocation { command })
}

fn build_command(
    current_folder: &Path,
    arguments: CommandArguments,
) -> Result<Command, ConfigError> {
    match arguments {
        CommandArguments::Check {
            path,
            external_reports,
            ignore_baseline,
            report,
        } => build_check_command(
            current_folder,
            path,
            CheckSelection {
                coverage_reports: external_reports.coverage_reports,
                mutation_reports: external_reports.mutation_reports,
                ignore_baseline,
            },
            report,
        ),
        CommandArguments::Diff { target, report } => build_diff_command(
            current_folder,
            target.base_ref,
            target.head_ref,
            target.rename.rename_threshold,
            report,
        ),
        CommandArguments::Trend {
            since,
            commits,
            output,
            format,
        } => Ok(report_target(current_folder, output.output)?.into_trend(
            resolve_trend_range(since, commits),
            format,
            result_cache_folder_of_this_process(current_folder),
        )),
        CommandArguments::Impact(mut args) => {
            let output = args.output.output.take();
            Ok(report_target(current_folder, output)?.into_impact(args))
        }
        CommandArguments::Trace(mut args) => {
            let output = args.output.output.take();
            Ok(report_target(current_folder, output)?.into_trace(args))
        }
        other => build_auxiliary_command(current_folder, other),
    }
}

fn build_auxiliary_command(
    current_folder: &Path,
    arguments: CommandArguments,
) -> Result<Command, ConfigError> {
    match arguments {
        CommandArguments::Init { adopt, format } => Ok(Command::Init {
            folder: current_folder.to_path_buf(),
            adopt,
            format,
            plugin_host: plugin_host_config_of_this_process(current_folder)?,
        }),
        CommandArguments::Update { check, version } => Ok(build_update_command(check, version)),
        CommandArguments::Mcp => Ok(Command::Mcp {
            result_cache: result_cache_folder_of_this_process(current_folder),
            plugin_host: plugin_host_config_of_this_process(current_folder)?,
            folder: current_folder.to_path_buf(),
        }),
        CommandArguments::Guard { path, format } => Ok(Command::Guard {
            folder: current_folder.to_path_buf(),
            target: path,
            format,
        }),
        other => build_analysis_command(current_folder, other),
    }
}

fn build_analysis_command(
    current_folder: &Path,
    arguments: CommandArguments,
) -> Result<Command, ConfigError> {
    match arguments {
        CommandArguments::Explain { topic, format } => Ok(Command::Explain { topic, format }),
        CommandArguments::Fix {
            path,
            dry_run,
            only,
        } => Ok(Command::Fix {
            folder: existing_folder(current_folder, path)?,
            dry_run,
            only,
            plugin_host: plugin_host_config_of_this_process(current_folder)?,
        }),
        CommandArguments::Churn { history } => build_churn_command(current_folder, history),
        CommandArguments::Coupling {
            history,
            max_commit_files,
            min_co_changes,
            min_ratio,
            include_tests,
        } => build_coupling_command(
            current_folder,
            history,
            max_commit_files.get(),
            min_co_changes.get(),
            min_ratio,
            include_tests,
        ),
        other => build_tooling_command(current_folder, other),
    }
}

fn build_tooling_command(
    current_folder: &Path,
    arguments: CommandArguments,
) -> Result<Command, ConfigError> {
    match arguments {
        CommandArguments::Schema { output, format } => {
            build_schema_command(current_folder, output.output, format)
        }
        CommandArguments::Config {
            path,
            resolved: _,
            format,
            budgets,
            source_sets,
            plugin_limits,
        } => build_config_command(
            current_folder,
            path,
            format,
            ConfigOverrides {
                budgets,
                source_sets,
                plugin_memory_mb: plugin_limits.memory_mb,
                plugin_timeout_ms: plugin_limits.timeout_ms,
            },
        ),
        CommandArguments::Report {
            input,
            output,
            all,
            format,
            check_run,
        } => build_report_command(current_folder, input, output.output, all, format, check_run),
        CommandArguments::Doctor { path, format } => {
            build_doctor_command(current_folder, path, format)
        }
        CommandArguments::Lsp => build_lsp_command(current_folder),
        other => build_management_command(current_folder, other),
    }
}

fn build_lsp_command(current_folder: &Path) -> Result<Command, ConfigError> {
    Ok(Command::Lsp {
        plugin_host: plugin_host_config_of_this_process(current_folder)?,
        folder: current_folder.to_path_buf(),
    })
}

fn build_management_command(
    current_folder: &Path,
    arguments: CommandArguments,
) -> Result<Command, ConfigError> {
    match arguments {
        CommandArguments::Agent { command } => build_agent_command(current_folder, command),
        CommandArguments::Ratchet { command } => build_ratchet_command(current_folder, command),
        CommandArguments::Plugin { command } => build_plugin_command(current_folder, command),
        CommandArguments::Baseline { command } => build_baseline_command(current_folder, command),
        CommandArguments::State { command } => build_state_command(current_folder, command),
        CommandArguments::Check { .. }
        | CommandArguments::Diff { .. }
        | CommandArguments::Trend { .. }
        | CommandArguments::Impact(_)
        | CommandArguments::Trace(_)
        | CommandArguments::Init { .. }
        | CommandArguments::Update { .. }
        | CommandArguments::Mcp
        | CommandArguments::Lsp
        | CommandArguments::Guard { .. }
        | CommandArguments::Explain { .. }
        | CommandArguments::Fix { .. }
        | CommandArguments::Churn { .. }
        | CommandArguments::Coupling { .. }
        | CommandArguments::Schema { .. }
        | CommandArguments::Config { .. }
        | CommandArguments::Report { .. }
        | CommandArguments::Doctor { .. } => unreachable!("handled by build_command"),
    }
}

fn build_doctor_command(
    current_folder: &Path,
    path: Option<PathBuf>,
    format: crate::command::DoctorFormat,
) -> Result<Command, ConfigError> {
    Ok(Command::Doctor {
        folder: existing_folder(current_folder, path)?,
        format,
        plugin_host: plugin_host_config_of_this_process(current_folder)?,
    })
}

fn build_schema_command(
    current_folder: &Path,
    output: Option<PathBuf>,
    format: SchemaFormat,
) -> Result<Command, ConfigError> {
    Ok(Command::Schema {
        destination: report_destination(current_folder, output)?,
        format,
    })
}

fn build_report_command(
    current_folder: &Path,
    input: PathBuf,
    output: Option<PathBuf>,
    all: bool,
    format: Option<ReportRenderFormat>,
    check_run: CheckRunArguments,
) -> Result<Command, ConfigError> {
    let source = if input.as_os_str() == "-" {
        ReportInput::StandardInput
    } else {
        ReportInput::File(input)
    };
    let mode = if check_run.check_run || check_run.publish_check_run {
        let resolved_env = check_run_env::from_process(check_run.head_sha, check_run.repository);
        ReportMode::CheckRun(CheckRunConfig {
            name: check_run.name,
            base_ref: check_run.base_ref,
            env_base_ref: resolved_env.env_base_ref,
            head_sha: resolved_env.head_sha,
            conclusion: check_run.conclusion,
            max_annotations: check_run.max_annotations,
            publish: check_run.publish_check_run.then_some(resolved_env.publish),
        })
    } else {
        ReportMode::Render { all, format }
    };
    Ok(Command::Report {
        folder: current_folder.to_path_buf(),
        input: source,
        destination: report_destination(current_folder, output)?,
        mode,
    })
}

fn build_config_command(
    current_folder: &Path,
    path: Option<PathBuf>,
    format: ConfigFormat,
    overrides: ConfigOverrides,
) -> Result<Command, ConfigError> {
    Ok(Command::Config {
        folder: existing_folder(current_folder, path)?,
        format,
        overrides,
    })
}

fn build_agent_command(
    current_folder: &Path,
    arguments: AgentSubcommandArguments,
) -> Result<Command, ConfigError> {
    match arguments {
        AgentSubcommandArguments::Status {
            client,
            format,
            config_root,
        } => Ok(Command::Agent(AgentCommand::Status {
            config_root: agent_home_of_this_process(current_folder, config_root.as_deref())?,
            client,
            format,
        })),
        AgentSubcommandArguments::Install {
            client,
            base,
            config_root,
            repo,
        } => Ok(Command::Agent(AgentCommand::Install {
            config_root: agent_home_of_this_process(current_folder, config_root.as_deref())?,
            folder: existing_folder(current_folder, repo.path)?,
            client,
            hooks: deduplicate_hooks(repo.hook),
            base_ref: base,
            instructions: repo.instructions,
            dry_run: repo.dry_run,
            format: repo.format,
        })),
        AgentSubcommandArguments::Uninstall { repo } => {
            Ok(Command::Agent(AgentCommand::Uninstall {
                folder: existing_folder(current_folder, repo.path)?,
                hooks: deduplicate_hooks(repo.hook),
                instructions: repo.instructions,
                dry_run: repo.dry_run,
                format: repo.format,
            }))
        }
    }
}

fn deduplicate_hooks(hooks: Vec<crate::AgentHook>) -> Vec<crate::AgentHook> {
    let mut unique = Vec::with_capacity(hooks.len());
    for hook in hooks {
        if !unique.contains(&hook) {
            unique.push(hook);
        }
    }
    unique
}

fn build_plugin_command(
    current_folder: &Path,
    arguments: PluginSubcommandArguments,
) -> Result<Command, ConfigError> {
    match arguments {
        PluginSubcommandArguments::Test {
            path,
            kind,
            sources,
            plugin_limits,
            format,
        } => {
            let defaults = PluginLimits::default();
            Ok(Command::Plugin(PluginCommand::Test {
                plugin_host: plugin_host_config_of_this_process(current_folder)?,
                path: current_folder.join(path),
                kind,
                sources: sources
                    .into_iter()
                    .map(|source| current_folder.join(source))
                    .collect(),
                limits: PluginLimits {
                    memory_mb: plugin_limits.memory_mb.unwrap_or(defaults.memory_mb),
                    timeout_ms: plugin_limits.timeout_ms.unwrap_or(defaults.timeout_ms),
                },
                format,
            }))
        }
    }
}

fn build_state_update_command<F: From<args::StateUpdateFormat>>(
    current_folder: &Path,
    target: args::StateUpdateTargetArguments,
    reset: bool,
) -> Result<crate::command::StateUpdateCommand<F>, ConfigError> {
    Ok(crate::command::StateUpdateCommand {
        folder: existing_folder(current_folder, target.path)?,
        reset,
        coverage_reports: target.external_reports.coverage_reports,
        mutation_reports: target.external_reports.mutation_reports,
        format: target.format.into(),
        plugin_host: plugin_host_config_of_this_process(current_folder)?,
    })
}

fn build_ratchet_command(
    current_folder: &Path,
    arguments: RatchetSubcommandArguments,
) -> Result<Command, ConfigError> {
    match arguments {
        RatchetSubcommandArguments::Update { target, reset } => Ok(Command::Ratchet(
            RatchetCommand::Update(build_state_update_command(current_folder, target, reset)?),
        )),
    }
}

fn build_baseline_command(
    current_folder: &Path,
    arguments: BaselineSubcommandArguments,
) -> Result<Command, ConfigError> {
    match arguments {
        BaselineSubcommandArguments::Update { target, reset } => Ok(Command::Baseline(
            BaselineCommand::Update(build_state_update_command(current_folder, target, reset)?),
        )),
    }
}

fn build_state_command(
    current_folder: &Path,
    arguments: StateSubcommandArguments,
) -> Result<Command, ConfigError> {
    match arguments {
        StateSubcommandArguments::Check {
            base_ref,
            path,
            head_ref,
            rename,
            output,
            format,
        } => Ok(Command::State(StateCommand::Check {
            folder: existing_folder(current_folder, path)?,
            base_ref,
            head_ref,
            rename_threshold: rename.rename_threshold,
            destination: report_destination(current_folder, output.output)?,
            format,
            plugin_host: plugin_host_config_of_this_process(current_folder)?,
        })),
    }
}

fn agent_home_of_this_process(
    current_folder: &Path,
    explicit: Option<&Path>,
) -> Result<PathBuf, ConfigError> {
    agent_home::resolve_agent_home(current_folder, explicit, cfg!(windows), std::env::var_os)
        .ok_or(ConfigError::MissingAgentHome)
}

fn resolve_trend_range(
    since: Option<CalendarDay>,
    commits: Option<std::num::NonZeroUsize>,
) -> TrendRange {
    match (since, commits) {
        (Some(day), None) => TrendRange::Since(day),
        (None, Some(count)) => TrendRange::Latest(count.get()),
        _ => TrendRange::default(),
    }
}

fn resolve_churn_window(
    since: Option<ChurnSince>,
    commits: Option<std::num::NonZeroUsize>,
) -> ChurnWindow {
    match (since, commits) {
        (Some(since), None) => ChurnWindow::from(since),
        (None, Some(count)) => ChurnWindow::Commits(count.get()),
        _ => ChurnWindow::default(),
    }
}

fn build_churn_command(
    current_folder: &Path,
    history: HistoryReportArguments,
) -> Result<Command, ConfigError> {
    Ok(Command::Churn {
        folder: current_folder.to_path_buf(),
        window: resolve_churn_window(history.since, history.commits),
        destination: report_destination(current_folder, history.output.output)?,
        findings: findings_shown(history.all),
        format: history.format,
        plugin_host: plugin_host_config_of_this_process(current_folder)?,
    })
}

fn build_coupling_command(
    current_folder: &Path,
    history: HistoryReportArguments,
    max_commit_files: usize,
    min_co_changes: usize,
    min_ratio: CouplingRatio,
    include_tests: bool,
) -> Result<Command, ConfigError> {
    Ok(Command::Coupling {
        folder: current_folder.to_path_buf(),
        settings: CouplingSettings {
            window: resolve_churn_window(history.since, history.commits),
            max_commit_files,
            min_co_changes,
            min_ratio,
            include_tests,
        },
        destination: report_destination(current_folder, history.output.output)?,
        findings: findings_shown(history.all),
        format: history.format,
        plugin_host: plugin_host_config_of_this_process(current_folder)?,
    })
}

struct CheckSelection {
    coverage_reports: Vec<PathBuf>,
    mutation_reports: Vec<PathBuf>,
    ignore_baseline: bool,
}

fn build_check_command(
    current_folder: &Path,
    path: Option<PathBuf>,
    selection: CheckSelection,
    report: ReportArguments,
) -> Result<Command, ConfigError> {
    Ok(Command::Check {
        folder: existing_folder(current_folder, path)?,
        destination: report_destination(current_folder, report.output.output)?,
        findings: findings_shown(report.all),
        format: report.format,
        package: report.package,
        owner: report.owner,
        coverage_reports: selection.coverage_reports,
        mutation_reports: selection.mutation_reports,
        ignore_baseline: selection.ignore_baseline,
        plugin_host: plugin_host_config_of_this_process(current_folder)?,
    })
}

fn build_diff_command(
    current_folder: &Path,
    base_ref: String,
    head_ref: Option<String>,
    rename_threshold: u8,
    report: ReportArguments,
) -> Result<Command, ConfigError> {
    Ok(Command::Diff {
        folder: current_folder.to_path_buf(),
        base_ref,
        head_ref,
        rename_threshold,
        destination: report_destination(current_folder, report.output.output)?,
        findings: findings_shown(report.all),
        format: report.format,
        package: report.package,
        owner: report.owner,
        result_cache: result_cache_folder_of_this_process(current_folder),
        plugin_host: plugin_host_config_of_this_process(current_folder)?,
    })
}

struct ReportTarget {
    folder: PathBuf,
    destination: ReportDestination,
    plugin_host: PluginHostConfig,
}

impl ReportTarget {
    fn into_trend(
        self,
        range: TrendRange,
        format: Option<TrendFormat>,
        result_cache: Option<PathBuf>,
    ) -> Command {
        Command::Trend {
            folder: self.folder,
            range,
            destination: self.destination,
            format,
            result_cache,
            plugin_host: self.plugin_host,
        }
    }

    fn into_impact(self, args: ImpactArguments) -> Command {
        Command::Impact {
            folder: self.folder,
            paths: args.paths,
            changed: args.changed,
            depth: args.depth,
            package: args.package,
            destination: self.destination,
            format: args.format,
            plugin_host: self.plugin_host,
        }
    }

    fn into_trace(self, args: TraceArguments) -> Command {
        Command::Trace {
            folder: self.folder,
            from: args.target.from,
            to: args.target.to,
            export: args.target.export,
            all: args.all,
            max_paths: args.max_paths,
            package: args.package,
            destination: self.destination,
            format: args.format,
            plugin_host: self.plugin_host,
        }
    }
}

fn report_target(
    current_folder: &Path,
    output: Option<PathBuf>,
) -> Result<ReportTarget, ConfigError> {
    Ok(ReportTarget {
        folder: current_folder.to_path_buf(),
        destination: report_destination(current_folder, output)?,
        plugin_host: plugin_host_config_of_this_process(current_folder)?,
    })
}

fn build_update_command(check_only: bool, version: Option<String>) -> Command {
    Command::Update {
        check_only,
        version,
        release_base_url: std::env::var(RELEASE_BASE_URL_VARIABLE)
            .ok()
            .filter(|value| !value.is_empty()),
    }
}

fn read_env_var(name: &str) -> Option<std::ffi::OsString> {
    std::env::var_os(name)
}

fn result_cache_folder_of_this_process(current_folder: &Path) -> Option<PathBuf> {
    result_cache_folder::result_cache_folder(
        current_folder,
        result_cache_folder::CacheFolderConvention::of_this_platform(),
        read_env_var,
    )
}

fn plugin_host_config_of_this_process(
    current_folder: &Path,
) -> Result<PluginHostConfig, ConfigError> {
    let result_cache = result_cache_folder_of_this_process(current_folder);
    let cache_dir = result_cache
        .as_ref()
        .map(|dir| dir.join(PLUGIN_CACHE_SUBDIR));
    let compiled_plugin_cache = compiled_plugin_cache_folder(result_cache.as_deref(), read_env_var);
    let ca_cert = std::env::var_os(TEST_CA_CERT_VARIABLE)
        .filter(|value| !value.is_empty())
        .map(|value| current_folder.join(value));
    let max_download_bytes = parse_plugin_max_download_bytes(read_env_var)?;
    Ok(PluginHostConfig {
        cache_dir,
        ca_cert,
        download_timeout_seconds: DEFAULT_PLUGIN_DOWNLOAD_TIMEOUT_SECONDS,
        max_download_bytes,
        compiled_plugin_cache,
    })
}

fn compiled_plugin_cache_folder(
    result_cache: Option<&Path>,
    lookup: impl Fn(&str) -> Option<std::ffi::OsString>,
) -> Option<PathBuf> {
    if lookup(NO_COMPILED_PLUGIN_CACHE_VARIABLE).is_some_and(|value| !value.is_empty()) {
        return None;
    }
    let folder = std::path::absolute(result_cache?).ok()?;
    Some(folder.join(COMPILED_PLUGIN_CACHE_SUBDIR))
}

fn parse_plugin_max_download_bytes(
    lookup: impl Fn(&str) -> Option<std::ffi::OsString>,
) -> Result<u64, ConfigError> {
    let Some(raw) = lookup(PLUGIN_MAX_DOWNLOAD_MB_VARIABLE) else {
        return Ok(DEFAULT_PLUGIN_MAX_DOWNLOAD_BYTES);
    };
    if raw.is_empty() {
        return Ok(DEFAULT_PLUGIN_MAX_DOWNLOAD_BYTES);
    }
    let Some(text) = raw.to_str() else {
        return Err(ConfigError::InvalidPluginMaxDownloadMb {
            value: raw.to_string_lossy().into_owned(),
        });
    };
    let parsed = text
        .parse::<u64>()
        .ok()
        .filter(|&mb| mb > 0 && mb <= MAX_PLUGIN_DOWNLOAD_MIB)
        .and_then(|mb| mb.checked_mul(BYTES_PER_MIB));
    parsed.ok_or_else(|| ConfigError::InvalidPluginMaxDownloadMb {
        value: text.to_owned(),
    })
}

fn existing_folder(current_folder: &Path, path: Option<PathBuf>) -> Result<PathBuf, ConfigError> {
    let Some(path) = path else {
        return Ok(current_folder.to_path_buf());
    };
    let folder = std::fs::canonicalize(current_folder.join(&path)).map_err(|source| {
        if source.kind() == std::io::ErrorKind::NotFound {
            ConfigError::MissingPath { path: path.clone() }
        } else {
            ConfigError::UnreadablePath {
                path: path.clone(),
                source,
            }
        }
    })?;
    if folder.is_dir() {
        Ok(folder)
    } else {
        Err(ConfigError::NotAFolder { path })
    }
}

fn report_destination(
    current_folder: &Path,
    output: Option<PathBuf>,
) -> Result<ReportDestination, ConfigError> {
    let Some(path) = output else {
        return Ok(ReportDestination::StandardOutput);
    };
    let folder = path.parent().unwrap_or(Path::new("")).to_path_buf();
    if current_folder.join(&folder).is_dir() {
        Ok(ReportDestination::File(path))
    } else {
        Err(ConfigError::MissingOutputFolder { path, folder })
    }
}

fn findings_shown(all: bool) -> FindingsShown {
    if all {
        FindingsShown::All
    } else {
        FindingsShown::WorstPerMetric(WORST_FINDINGS_PER_METRIC)
    }
}
