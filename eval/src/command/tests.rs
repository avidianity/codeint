#[cfg(unix)]
use std::cell::Cell;
use std::time::Duration;

use super::*;

#[test]
fn retry_policy_clamps_zero_attempts_and_scales_wait_per_attempt() {
    let policy = RetryPolicy::new(0, Duration::from_secs(2));
    assert_eq!(policy.max_attempts, 1);
    assert_eq!(policy.wait_before_retry(1), Duration::from_secs(2));
    assert_eq!(policy.wait_before_retry(2), Duration::from_secs(4));
}

#[cfg(unix)]
#[test]
fn download_retry_recovers_after_transient_failure_with_expected_wait() {
    let policy = RetryPolicy::new(3, Duration::from_secs(2));
    let attempts = Cell::new(0usize);
    let mut sleeps = Vec::new();

    let output = run_download_with_retry_and_sleep(
        "Dart oracle packages",
        policy,
        || {
            let current = attempts.get() + 1;
            attempts.set(current);
            let mut command = Command::new("sh");
            if current == 1 {
                command.args(["-c", "echo '403 Forbidden' >&2; exit 1"]);
            } else {
                command.args(["-c", "echo ok"]);
            }
            command
        },
        |duration| sleeps.push(duration),
    )
    .expect("transient download failure should succeed on retry");

    assert!(output.status.success());
    assert_eq!(attempts.get(), 2);
    assert_eq!(sleeps, vec![Duration::from_secs(2)]);
}

#[cfg(unix)]
#[test]
fn download_retry_exhaustion_names_target_and_waits_between_attempts() {
    let policy = RetryPolicy::new(3, Duration::from_secs(2));
    let attempts = Cell::new(0usize);
    let mut sleeps = Vec::new();

    let error = run_download_with_retry_and_sleep(
        "C# oracle packages (dotnet restore)",
        policy,
        || {
            attempts.set(attempts.get() + 1);
            let mut command = Command::new("sh");
            command.args(["-c", "echo '403 Forbidden' >&2; exit 1"]);
            command
        },
        |duration| sleeps.push(duration),
    )
    .expect_err("persistent failure must return error");

    assert_eq!(attempts.get(), 3);
    assert_eq!(sleeps, vec![Duration::from_secs(2), Duration::from_secs(4)]);
    let message = error.to_string();
    assert!(
        message.contains("failed to download C# oracle packages (dotnet restore) after 3 attempts"),
        "{message}"
    );
    assert!(message.contains("403 Forbidden"), "{message}");
}
