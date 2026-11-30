use super::{
    Verdict, ci_gate_seconds, gating_run_ids, gating_run_ids_excluding, median_of_odd_runs,
    parse_timestamp, pull_request_head_sha, verdict,
};

#[test]
fn eleven_minutes_fails_a_ten_minute_gate() {
    assert_eq!(verdict(660.0, 600.0, 0.8), Verdict::OverBudget);
}

#[test]
fn seven_minutes_passes_and_eight_and_a_half_warns() {
    assert_eq!(verdict(420.0, 600.0, 0.8), Verdict::Within);
    assert_eq!(verdict(510.0, 600.0, 0.8), Verdict::NearBudget);
}

#[test]
fn timestamps_parse_to_unix_seconds() {
    assert_eq!(parse_timestamp("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(parse_timestamp("2026-11-21T00:00:10Z"), Some(1_795_219_210));
}

#[test]
fn ci_gate_spans_first_start_to_last_end_without_budget_measurement_or_reporting() {
    let jobs = serde_json::json!({"jobs": [
        {"name": "test", "started_at": "2026-11-21T00:00:00Z", "completed_at": "2026-11-21T00:05:00Z"},
        {"name": "lint", "started_at": "2026-11-21T00:01:00Z", "completed_at": "2026-11-21T00:07:00Z"},
        {"name": "budget", "started_at": "2026-11-21T00:07:10Z", "completed_at": null},
        {"name": "budget-report (hook)", "started_at": "2026-11-21T00:07:50Z", "completed_at": "2026-11-21T00:08:20Z"}
    ]});
    assert_eq!(
        ci_gate_seconds(&[jobs], &["budget".into(), "budget-report (hook)".into()]),
        Some(420.0)
    );
}

#[test]
fn ci_gate_spans_earliest_start_when_pull_request_workflow_starts_first() {
    let ci_jobs = serde_json::json!({"jobs": [
        {"name": "rust", "started_at": "2026-11-21T00:01:00Z", "completed_at": "2026-11-21T00:06:00Z"},
        {"name": "budget", "started_at": "2026-11-21T00:06:05Z", "completed_at": "2026-11-21T00:09:00Z"}
    ]});
    let pull_request_jobs = serde_json::json!({"jobs": [
        {"name": "body", "started_at": "2026-11-21T00:00:00Z", "completed_at": "2026-11-21T00:00:45Z"}
    ]});
    assert_eq!(
        ci_gate_seconds(&[ci_jobs, pull_request_jobs], &["budget".into()]),
        Some(360.0)
    );
}

#[test]
fn ci_gate_spans_latest_end_when_pull_request_workflow_finishes_last() {
    let ci_jobs = serde_json::json!({"jobs": [
        {"name": "rust", "started_at": "2026-11-21T00:00:00Z", "completed_at": "2026-11-21T00:05:00Z"},
        {"name": "budget", "started_at": "2026-11-21T00:05:10Z", "completed_at": null}
    ]});
    let pull_request_jobs = serde_json::json!({"jobs": [
        {"name": "body", "started_at": "2026-11-21T00:02:00Z", "completed_at": "2026-11-21T00:08:00Z"}
    ]});
    assert_eq!(
        ci_gate_seconds(&[ci_jobs, pull_request_jobs], &["budget".into()]),
        Some(480.0)
    );
}

#[test]
fn gating_run_ids_includes_pull_request_workflow_and_ignores_other_events_and_cancelled_runs() {
    let primary = serde_json::json!({
        "id": 200,
        "workflow_id": 10,
        "name": "ci",
        "event": "pull_request",
        "head_sha": "abc123"
    });
    let sha_runs = serde_json::json!({"workflow_runs": [
        {"id": 200, "workflow_id": 10, "name": "ci", "event": "pull_request", "conclusion": null},
        {"id": 150, "workflow_id": 10, "name": "ci", "event": "pull_request", "conclusion": "failure"},
        {"id": 201, "workflow_id": 20, "name": "pull-request", "event": "pull_request", "conclusion": "cancelled"},
        {"id": 202, "workflow_id": 20, "name": "pull-request", "event": "pull_request", "conclusion": "success"},
        {"id": 205, "workflow_id": 20, "name": "pull-request", "event": "pull_request", "conclusion": "success"},
        {"id": 206, "workflow_id": 30, "name": "label", "event": "workflow_run", "conclusion": "success"}
    ]});
    assert_eq!(pull_request_head_sha(&primary), Some("abc123"));
    assert_eq!(
        gating_run_ids(&primary, Some(&sha_runs), "200"),
        vec!["200".to_string(), "205".to_string()]
    );
}

#[test]
fn gating_run_ids_times_only_ci_when_run_is_a_push_to_main() {
    let primary = serde_json::json!({
        "id": 300,
        "workflow_id": 10,
        "name": "ci",
        "event": "push",
        "head_sha": "def456"
    });
    assert_eq!(pull_request_head_sha(&primary), None);
    assert_eq!(
        gating_run_ids(&primary, None, "300"),
        vec!["300".to_string()]
    );
}

#[test]
fn gating_run_ids_handles_pull_request_with_only_ci_run() {
    let primary = serde_json::json!({
        "id": 400,
        "workflow_id": 10,
        "name": "ci",
        "event": "pull_request",
        "head_sha": "789abc"
    });
    let sha_runs = serde_json::json!({"workflow_runs": [
        {"id": 400, "workflow_id": 10, "name": "ci", "event": "pull_request", "conclusion": null}
    ]});
    assert_eq!(
        gating_run_ids(&primary, Some(&sha_runs), "400"),
        vec!["400".to_string()]
    );
}

#[test]
fn gating_run_ids_excludes_named_non_gating_workflows() {
    let make_run = |id: u64, workflow_id: u64, name: &str, conclusion: Option<&str>| {
        serde_json::json!({
            "id": id,
            "workflow_id": workflow_id,
            "name": name,
            "event": "pull_request",
            "head_sha": "deadbeef",
            "conclusion": conclusion,
        })
    };
    let primary = make_run(500, 10, "ci", None);
    let sha_runs = serde_json::json!({
        "workflow_runs": [
            make_run(500, 10, "ci", None),
            make_run(501, 20, "pull-request", Some("success")),
            make_run(502, 30, "CodeQL", Some("success")),
        ]
    });
    let excluded = vec!["CodeQL".to_string()];
    assert_eq!(
        gating_run_ids_excluding(&primary, Some(&sha_runs), "500", &excluded),
        vec!["500".to_string(), "501".to_string()]
    );
}

#[test]
fn the_median_of_timed_runs_ignores_one_slow_outlier() {
    assert_eq!(median_of_odd_runs(&[109.0, 75.0, 79.0]), Ok(79.0));
    assert_eq!(
        median_of_odd_runs(&[61.0, 93.0, 74.0, 61.0, 88.0]),
        Ok(74.0)
    );
}

#[test]
fn an_even_number_of_timed_runs_has_no_single_median() {
    assert!(median_of_odd_runs(&[75.0, 79.0]).is_err());
    assert!(median_of_odd_runs(&[]).is_err());
}

fn repository_root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("repository root")
        .to_path_buf()
}

fn rust_cache_prefix_for(manifest: &str) -> String {
    let action =
        std::fs::read_to_string(repository_root().join(".github/actions/rust-cache/action.yml"))
            .expect("read the shared Rust cache action");
    let command = action
        .lines()
        .map(str::trim)
        .find_map(|line| {
            line.strip_prefix("run: ")
                .filter(|run| run.contains("GITHUB_OUTPUT"))
        })
        .expect("the action computes its prefix in a run step");
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let folder = crate::config::temp_dir().join(format!(
        "xtask-rust-cache-prefix-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&folder).expect("create folder");
    std::fs::write(folder.join("Cargo.toml"), manifest).expect("write manifest");
    let output_file = folder.join("output");
    let status = std::process::Command::new("bash")
        .arg("-c")
        .arg(command)
        .current_dir(&folder)
        .env("GITHUB_OUTPUT", &output_file)
        .status()
        .expect("run the prefix command");
    assert!(status.success(), "the prefix command failed");
    let output = std::fs::read_to_string(&output_file).expect("read output");
    std::fs::remove_dir_all(&folder).expect("remove folder");
    output.trim().to_string()
}

const MANIFEST: &str = "[workspace.package]\nversion = \"0.10.2\"\n\n[workspace.dependencies]\ncodeint-model = { path = \"crates/model\", version = \"=0.10.2\" }\nwasmtime = { version = \"=51.0.0\", features = [\"cache\"] }\n\n[profile.release]\nlto = \"thin\"\n";

#[test]
fn a_release_version_bump_keeps_the_rust_cache_prefix() {
    let bumped = MANIFEST.replace("0.10.2", "0.10.3");
    assert_eq!(
        rust_cache_prefix_for(MANIFEST),
        rust_cache_prefix_for(&bumped)
    );
}

#[test]
fn windows_line_endings_keep_the_rust_cache_prefix() {
    let windows = MANIFEST.replace('\n', "\r\n");
    assert_eq!(
        rust_cache_prefix_for(MANIFEST),
        rust_cache_prefix_for(&windows)
    );
}

#[test]
fn a_profile_or_feature_edit_rolls_the_rust_cache_prefix() {
    let base = rust_cache_prefix_for(MANIFEST);
    assert_ne!(
        base,
        rust_cache_prefix_for(&MANIFEST.replace("\"thin\"", "\"fat\""))
    );
    assert_ne!(
        base,
        rust_cache_prefix_for(&MANIFEST.replace("[\"cache\"]", "[]"))
    );
}

#[test]
fn every_rust_cache_restore_goes_through_the_shared_action() {
    let github = repository_root().join(".github");
    let shared = github.join("actions/rust-cache/action.yml");
    let mut pending = vec![github];
    let mut offenders = Vec::new();
    while let Some(folder) = pending.pop() {
        for entry in std::fs::read_dir(&folder).expect("read folder") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                pending.push(path);
            } else if path != shared
                && std::fs::read_to_string(&path)
                    .is_ok_and(|text| text.contains(concat!("Swatinem/", "rust-cache")))
            {
                offenders.push(path);
            }
        }
    }
    assert_eq!(
        offenders,
        Vec::<std::path::PathBuf>::new(),
        "restore the Rust cache with ./.github/actions/rust-cache so a version bump keeps the cache warm"
    );
}
