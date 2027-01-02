#![forbid(unsafe_code)]

mod config;

use std::process::ExitCode;

use codeint_eval::{
    EvaluationSummary, apply_verdicts_to_summary, run_evaluation, sweep_stale_scratch_folders,
};
use config::RunMode;

fn print_results(summary: &EvaluationSummary) {
    for repository in &summary.repositories {
        eprintln!(
            "{} {} {} {}",
            repository.result.label(),
            repository.name,
            repository.commit,
            repository.error.as_deref().unwrap_or_default()
        );
    }
    for language in &summary.languages {
        for (fact, score) in &language.facts {
            if let Some(reason) = &score.reason {
                eprintln!(
                    "{} {} {}: {reason}",
                    score.result.label(),
                    language.title(),
                    fact.title()
                );
            }
        }
    }
}

fn main() -> ExitCode {
    let mode = match config::run_mode() {
        Ok(mode) => mode,
        Err(error) => {
            eprintln!("codeint-eval: cannot read the current folder: {error}");
            return ExitCode::from(2);
        }
    };
    let config = match mode {
        RunMode::ApplyVerdicts {
            summary,
            verdicts,
            output_dir,
        } => {
            return match apply_verdicts_to_summary(&summary, &verdicts, &output_dir) {
                Ok(updated) => ExitCode::from(u8::from(updated.result.failed())),
                Err(error) => {
                    eprintln!("codeint-eval: {error}");
                    ExitCode::from(2)
                }
            };
        }
        RunMode::Evaluate(config) => config,
    };
    let sweep = sweep_stale_scratch_folders(config.scratch_root.as_deref());
    eprintln!(
        "codeint-eval: removed {} stale scratch folders of ended runs",
        sweep.removed
    );
    for failure in &sweep.failures {
        eprintln!("codeint-eval: {failure}");
    }
    match run_evaluation(&config) {
        Ok(summary) => {
            print_results(&summary);
            ExitCode::from(u8::from(summary.result.failed()))
        }
        Err(error) => {
            eprintln!("codeint-eval: {error}");
            ExitCode::from(2)
        }
    }
}
