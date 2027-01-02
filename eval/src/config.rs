use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use clap::Parser;
use codeint_eval::{
    Ceilings, DEFAULT_DOWNLOAD_ATTEMPTS, DEFAULT_DOWNLOAD_RETRY_WAIT_MS, EvaluationConfig,
    RetryPolicy,
};

#[derive(Parser)]
#[command(
    name = "codeint-eval",
    about = "Measure the pinned Evaluation suite corpus in scratch folders outside the repository"
)]
struct Arguments {
    #[arg(
        long,
        default_value = "eval/corpus.json",
        help = "The pinned corpus manifest"
    )]
    manifest: PathBuf,
    #[arg(
        long,
        default_value = "target/release/codeint",
        help = "The codeint binary to measure"
    )]
    codeint: PathBuf,
    #[arg(
        long,
        value_name = "SHA",
        help = "Git commit SHA of the measured codeint binary to record in calibration provenance"
    )]
    binary_commit: Option<String>,
    #[arg(
        long,
        default_value = "docs",
        help = "Where to write evaluation.md and evaluation-summary.json"
    )]
    output_dir: PathBuf,
    #[arg(
        long,
        help = "Measure only repositories of this Language plugin; may repeat"
    )]
    language: Vec<String>,
    #[arg(long, help = "Measure only the repository with this name; may repeat")]
    repository: Vec<String>,
    #[arg(
        long,
        default_value_t = 3,
        help = "How many times to run codeint check per repository"
    )]
    runs: u32,
    #[arg(
        long,
        default_value_t = 1,
        value_name = "COUNT",
        help = "How many repositories to evaluate in parallel"
    )]
    jobs: usize,
    #[arg(
        long,
        default_value_t = 100,
        help = "How many Findings to sample per audit category"
    )]
    audit_sample_size: usize,
    #[arg(
        long,
        help = "Create scratch folders under DIR instead of the system temporary folder"
    )]
    scratch_root: Option<PathBuf>,
    #[arg(
        long,
        help = "Read the reviewer's verdicts on the audit sample from FILE and report false positive rates"
    )]
    audit_verdicts: Option<PathBuf>,
    #[arg(
        long,
        value_name = "FILE",
        requires = "audit_verdicts",
        help = "Apply --audit-verdicts to an existing evaluation-summary.json and write updated reports without re-measuring"
    )]
    apply_verdicts_to: Option<PathBuf>,
    #[arg(long, value_parser = parse_oracle, help = "Use PROGRAM as the oracle for LANGUAGE, as LANGUAGE=PROGRAM; may repeat")]
    oracle: Vec<(String, PathBuf)>,
    #[arg(
        long,
        help = "Fail a repository whose Language plugin has no usable oracle instead of skipping it"
    )]
    require_oracles: bool,
    #[arg(
        long,
        value_name = "SECONDS",
        help = "Fail a repository whose median codeint check wall time exceeds SECONDS"
    )]
    max_wall_seconds: Option<f64>,
    #[arg(
        long,
        value_name = "MIB",
        help = "Fail a repository whose peak resident memory exceeds MIB mebibytes, or has no peak resident memory measurement"
    )]
    max_rss_mib: Option<u64>,
    #[arg(
        long,
        default_value_t = DEFAULT_DOWNLOAD_ATTEMPTS,
        value_name = "COUNT",
        value_parser = parse_positive_usize,
        help = "Maximum attempts for each repository or oracle package download"
    )]
    download_attempts: usize,
    #[arg(
        long,
        default_value_t = DEFAULT_DOWNLOAD_RETRY_WAIT_MS,
        value_name = "MS",
        help = "Base wait in milliseconds before retrying a failed download"
    )]
    download_retry_wait_ms: u64,
}

fn parse_positive_usize(value: &str) -> Result<usize, String> {
    let parsed = value
        .parse::<usize>()
        .map_err(|error| format!("expected a positive integer, not {value}: {error}"))?;
    if parsed == 0 {
        return Err("expected a positive integer greater than zero".to_owned());
    }
    Ok(parsed)
}

fn parse_oracle(value: &str) -> Result<(String, PathBuf), String> {
    value
        .split_once('=')
        .map(|(language, program)| (language.to_owned(), PathBuf::from(program)))
        .ok_or_else(|| format!("expected LANGUAGE=PROGRAM, not {value}"))
}

fn toplevel(folder: &Path) -> Option<PathBuf> {
    let output = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .current_dir(folder)
        .output()
        .ok()
        .filter(|output| output.status.success())?;
    let text = String::from_utf8(output.stdout).ok()?;
    Some(PathBuf::from(text.trim_end_matches(['\r', '\n'])))
}

fn codeint_checkout() -> PathBuf {
    let manifest_folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest_folder
        .parent()
        .unwrap_or(manifest_folder)
        .to_path_buf()
}

fn protected_repositories(manifest: &Path, current: &Path) -> Vec<PathBuf> {
    let manifest_repository = manifest
        .canonicalize()
        .ok()
        .and_then(|path| path.parent().and_then(toplevel));
    let mut repositories = vec![codeint_checkout()];
    repositories.extend(manifest_repository);
    repositories.extend(toplevel(current));
    repositories
}

pub(crate) enum RunMode {
    Evaluate(Box<EvaluationConfig>),
    ApplyVerdicts {
        summary: PathBuf,
        verdicts: PathBuf,
        output_dir: PathBuf,
    },
}

pub(crate) fn run_mode() -> Result<RunMode, std::io::Error> {
    let arguments = Arguments::parse();
    if let (Some(summary), Some(verdicts)) = (
        arguments.apply_verdicts_to,
        arguments.audit_verdicts.clone(),
    ) {
        return Ok(RunMode::ApplyVerdicts {
            summary,
            verdicts,
            output_dir: arguments.output_dir,
        });
    }
    let protected_repositories =
        protected_repositories(&arguments.manifest, &std::env::current_dir()?);
    Ok(RunMode::Evaluate(Box::new(EvaluationConfig {
        manifest: arguments.manifest,
        codeint: arguments.codeint,
        binary_commit: arguments.binary_commit,
        output_dir: arguments.output_dir,
        protected_repositories,
        scratch_root: arguments.scratch_root,
        case_studies: arguments.language.is_empty() && arguments.repository.is_empty(),
        languages: arguments.language,
        repositories: arguments.repository,
        runs: arguments.runs,
        jobs: arguments.jobs.max(1),
        audit_sample_size: arguments.audit_sample_size,
        oracle_overrides: arguments.oracle.into_iter().collect::<BTreeMap<_, _>>(),
        audit_verdicts: arguments.audit_verdicts,
        require_oracles: arguments.require_oracles,
        ceilings: Ceilings {
            max_wall_seconds: arguments.max_wall_seconds,
            max_peak_rss_bytes: arguments
                .max_rss_mib
                .map(|mebibytes| mebibytes * 1024 * 1024),
        },
        download_retry: RetryPolicy::new(
            arguments.download_attempts,
            Duration::from_millis(arguments.download_retry_wait_ms),
        ),
    })))
}
