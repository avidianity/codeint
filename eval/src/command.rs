use std::process::{Command, Output};
use std::time::Duration;

use crate::error::EvaluationError;

pub const DEFAULT_DOWNLOAD_ATTEMPTS: usize = 3;
pub const DEFAULT_DOWNLOAD_RETRY_WAIT_MS: u64 = 2_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RetryPolicy {
    pub max_attempts: usize,
    pub base_wait: Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_attempts: DEFAULT_DOWNLOAD_ATTEMPTS,
            base_wait: Duration::from_millis(DEFAULT_DOWNLOAD_RETRY_WAIT_MS),
        }
    }
}

impl RetryPolicy {
    pub fn new(max_attempts: usize, base_wait: Duration) -> Self {
        Self {
            max_attempts: max_attempts.max(1),
            base_wait,
        }
    }

    pub(crate) fn effective_attempts(self) -> usize {
        self.max_attempts.max(1)
    }

    pub(crate) fn wait_before_retry(self, failed_attempt: usize) -> Duration {
        let multiplier = u32::try_from(failed_attempt).unwrap_or(u32::MAX);
        self.base_wait.saturating_mul(multiplier)
    }
}

pub(crate) fn describe(command: &Command) -> String {
    let mut parts = vec![command.get_program().to_string_lossy().into_owned()];
    parts.extend(
        command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned()),
    );
    parts.join(" ")
}

pub(crate) fn run_checked(command: &mut Command) -> Result<Output, EvaluationError> {
    let output = command.output().map_err(|error| EvaluationError::Command {
        command: describe(command),
        detail: error.to_string(),
    })?;
    if output.status.success() {
        return Ok(output);
    }
    Err(EvaluationError::Command {
        command: describe(command),
        detail: format!(
            "{}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ),
    })
}

pub(crate) fn run_download_with_retry<F>(
    what: &str,
    policy: RetryPolicy,
    make_command: F,
) -> Result<Output, EvaluationError>
where
    F: FnMut() -> Command,
{
    run_download_with_retry_and_sleep(what, policy, make_command, std::thread::sleep)
}

fn run_download_with_retry_and_sleep<F, S>(
    what: &str,
    policy: RetryPolicy,
    mut make_command: F,
    mut sleep: S,
) -> Result<Output, EvaluationError>
where
    F: FnMut() -> Command,
    S: FnMut(Duration),
{
    let attempts = policy.effective_attempts();
    let mut last_detail = String::new();
    for attempt in 1..=attempts {
        let mut command = make_command();
        match run_checked(&mut command) {
            Ok(output) => return Ok(output),
            Err(error) => {
                last_detail = error.to_string();
                if attempt < attempts {
                    let wait = policy.wait_before_retry(attempt);
                    eprintln!(
                        "codeint-eval: attempt {attempt}/{attempts} failed while downloading {what}; retrying in {}ms...",
                        wait.as_millis()
                    );
                    if !wait.is_zero() {
                        sleep(wait);
                    }
                }
            }
        }
    }
    Err(EvaluationError::Download {
        what: what.to_owned(),
        attempts,
        detail: last_detail,
    })
}

pub(crate) fn stdout_text(command: &mut Command) -> Result<String, EvaluationError> {
    let output = run_checked(command)?;
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

#[cfg(test)]
mod tests;
