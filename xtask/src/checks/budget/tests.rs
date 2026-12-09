use super::{
    ExistingIssue, FeedbackLoop, Verdict, ci_gate_seconds, find_fallback_budget_issue,
    find_labelled_budget_issue, gating_run_ids, gating_run_ids_excluding, median_of_odd_runs,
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

fn assert_ci_gate_span(
    rust: serde_json::Value,
    budget: serde_json::Value,
    body: serde_json::Value,
    expected: f64,
) {
    let workflows = [
        serde_json::json!({"jobs": [rust, budget]}),
        serde_json::json!({"jobs": [body]}),
    ];
    assert_eq!(
        ci_gate_seconds(&workflows, &["budget".into()]),
        Some(expected)
    );
}

#[test]
fn ci_gate_spans_earliest_start_when_pull_request_workflow_starts_first() {
    assert_ci_gate_span(
        serde_json::json!({"name": "rust", "started_at": "2026-11-21T00:01:00Z", "completed_at": "2026-11-21T00:06:00Z"}),
        serde_json::json!({"name": "budget", "started_at": "2026-11-21T00:06:05Z", "completed_at": "2026-11-21T00:09:00Z"}),
        serde_json::json!({"name": "body", "started_at": "2026-11-21T00:00:00Z", "completed_at": "2026-11-21T00:00:45Z"}),
        360.0,
    );
}

#[test]
fn ci_gate_spans_latest_end_when_pull_request_workflow_finishes_last() {
    assert_ci_gate_span(
        serde_json::json!({"name": "rust", "started_at": "2026-11-21T00:00:00Z", "completed_at": "2026-11-21T00:05:00Z"}),
        serde_json::json!({"name": "budget", "started_at": "2026-11-21T00:05:10Z", "completed_at": null}),
        serde_json::json!({"name": "body", "started_at": "2026-11-21T00:02:00Z", "completed_at": "2026-11-21T00:08:00Z"}),
        480.0,
    );
}

fn ci_run(id: u64, event: &str, sha: &str) -> serde_json::Value {
    serde_json::json!({
        "id": id, "workflow_id": 10, "name": "ci", "event": event, "head_sha": sha
    })
}

#[test]
fn gating_run_ids_includes_pull_request_workflow_and_ignores_other_events_and_cancelled_runs() {
    let primary = ci_run(200, "pull_request", "abc123");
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
    let primary = ci_run(300, "push", "def456");
    assert_eq!(pull_request_head_sha(&primary), None);
    assert_eq!(
        gating_run_ids(&primary, None, "300"),
        vec!["300".to_string()]
    );
}

#[test]
fn gating_run_ids_handles_pull_request_with_only_ci_run() {
    let primary = ci_run(400, "pull_request", "789abc");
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

#[test]
fn release_tag_builds_do_not_save_unreadable_rust_caches() {
    let release = std::fs::read_to_string(repository_root().join(".github/workflows/release.yml"))
        .expect("read release workflow");
    let rust_cache_uses = release
        .matches("uses: ./.github/actions/rust-cache")
        .count();
    let guarded_saves = release
        .matches("save-if: ${{ !startsWith(github.ref, 'refs/tags/') }}")
        .count();
    assert!(rust_cache_uses > 0);
    assert_eq!(
        guarded_saves, rust_cache_uses,
        "tag builds in release.yml must disable saving Rust caches so tag refs do not evict main caches"
    );
}

#[test]
fn pull_request_only_rust_jobs_share_a_main_branch_cache_key() {
    let ci = std::fs::read_to_string(repository_root().join(".github/workflows/ci.yml"))
        .expect("read ci workflow");
    let codeint = std::fs::read_to_string(repository_root().join(".github/workflows/codeint.yml"))
        .expect("read codeint workflow");
    let pull_request =
        std::fs::read_to_string(repository_root().join(".github/workflows/pull-request.yml"))
            .expect("read pull-request workflow");
    assert!(
        codeint.contains("shared-key: \"ubuntu-rust-sdks\""),
        "codeint.yml should reuse the main-warmed ubuntu-rust-sdks cache"
    );
    assert!(
        pull_request.contains("CARGO_TERM_COLOR: never")
            && pull_request.contains("shared-key: \"ubuntu-rust-xtask\""),
        "pull-request.yml should share the main-warmed ubuntu-rust-xtask cache"
    );
    let risk_tier = ci
        .split_once("\n  risk-tier:\n")
        .and_then(|(_, rest)| rest.split_once("\n  budget-measure:\n"))
        .map(|(section, _)| section)
        .expect("find risk-tier job in ci.yml");
    assert!(
        risk_tier.contains("shared-key: \"ubuntu-rust-xtask\""),
        "risk-tier should share the main-warmed ubuntu-rust-xtask cache"
    );
    assert!(
        ci.contains("rust-cache-key: \"ubuntu-rust-xtask\""),
        "repository job in ci.yml should warm ubuntu-rust-xtask on main"
    );
}

#[test]
fn labelled_budget_match_uses_key_then_title_and_handles_omitted_or_null_pull_request() {
    let omitted_pr = vec![
        serde_json::json!({"number": 10, "title": "Feedback budget: CI gate", "pull_request": {}, "body": "<!-- codeint-feedback-budget:ci-gate -->"}),
        serde_json::json!({"number": 11, "title": "Feedback budget: CI gate", "body": "<!-- codeint-feedback-budget:hook -->"}),
        serde_json::json!({"number": 12, "title": "Renamed CI gate warning", "body": "Notes\n\n<!-- codeint-feedback-budget:ci-gate -->"}),
    ];
    assert_eq!(
        find_labelled_budget_issue(&omitted_pr, FeedbackLoop::CiGate),
        Ok(Some(ExistingIssue {
            number: 12,
            needs_budget_label: false,
        }))
    );

    let legacy_title_with_null_pr = vec![serde_json::json!({
        "number": 13,
        "title": "Feedback budget: CI gate",
        "pull_request": null,
        "body": "Legacy issue before markers."
    })];
    assert_eq!(
        find_labelled_budget_issue(&legacy_title_with_null_pr, FeedbackLoop::CiGate),
        Ok(Some(ExistingIssue {
            number: 13,
            needs_budget_label: false,
        }))
    );
}

fn fake_issue(number: u64, title: &str, labels: &[&str], body: &str) -> serde_json::Value {
    let label_objects: Vec<serde_json::Value> = labels
        .iter()
        .map(|name| serde_json::json!({ "name": name }))
        .collect();
    serde_json::json!({
        "number": number,
        "title": title,
        "labels": label_objects,
        "body": body,
    })
}

#[test]
fn fallback_match_rejects_unlabelled_title_and_quoted_marker_bugs() {
    let unrelated = vec![
        fake_issue(
            20,
            "Feedback budget: CI gate",
            &[],
            "CI gate feels slow locally.",
        ),
        fake_issue(
            21,
            "Bug: dedupe marker leaked",
            &["bug"],
            "Repro:\n```html\n<!-- codeint-feedback-budget:ci-gate -->\n```",
        ),
        fake_issue(
            22,
            "Feedback budget: CI gate",
            &[],
            "Quoted:\n```html\n<!-- codeint-feedback-budget:ci-gate -->\n```",
        ),
        fake_issue(
            23,
            "Renamed unlabelled issue",
            &[],
            "Notes\n\n<!-- codeint-feedback-budget:ci-gate -->",
        ),
        fake_issue(
            24,
            "Feedback budget: CI gate",
            &[],
            "Wrong loop\n\n<!-- codeint-feedback-budget:hook -->",
        ),
    ];
    assert_eq!(
        find_fallback_budget_issue(&unrelated, FeedbackLoop::CiGate),
        Ok(None)
    );
}

#[test]
fn fallback_match_reuses_lagged_labelled_issue_without_re_labelling() {
    let with_omitted_pr = vec![
        fake_issue(
            30,
            "Feedback budget: CI gate",
            &[],
            "The CI gate loop took 500s.\n\n<!-- codeint-feedback-budget:ci-gate -->",
        ),
        fake_issue(
            31,
            "Renamed budget warning",
            &["budget"],
            "Notes\n\n<!-- codeint-feedback-budget:ci-gate -->",
        ),
    ];
    assert_eq!(
        find_fallback_budget_issue(&with_omitted_pr, FeedbackLoop::CiGate),
        Ok(Some(ExistingIssue {
            number: 31,
            needs_budget_label: false,
        }))
    );

    let legacy_with_null_pr = vec![serde_json::json!({
        "number": 32,
        "title": "Feedback budget: CI gate",
        "pull_request": null,
        "labels": [{"name": "budget"}],
        "body": "Older budget issue without marker."
    })];
    assert_eq!(
        find_fallback_budget_issue(&legacy_with_null_pr, FeedbackLoop::CiGate),
        Ok(Some(ExistingIssue {
            number: 32,
            needs_budget_label: false,
        }))
    );
}

#[test]
fn fallback_match_flags_in_flight_unlabelled_issue_for_budget_label() {
    let issues = vec![
        serde_json::json!({
            "number": 40,
            "title": "Feedback budget: CI gate",
            "pull_request": {},
            "labels": [],
            "body": "PR\n\n<!-- codeint-feedback-budget:ci-gate -->"
        }),
        fake_issue(
            41,
            "Feedback budget: CI gate",
            &[],
            "The CI gate loop took 527 seconds.\r\n\r\n  <!-- codeint-feedback-budget:ci-gate -->  \r\n\r\n",
        ),
    ];
    assert_eq!(
        find_fallback_budget_issue(&issues, FeedbackLoop::CiGate),
        Ok(Some(ExistingIssue {
            number: 41,
            needs_budget_label: true,
        }))
    );
}
