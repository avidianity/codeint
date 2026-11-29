use std::path::Path;
use std::process::{Command, Output};

use serde_json::{Value, json};

use crate::common::{
    MockGitHubServer, eroded_ts, git_head_sha, init_git_repo, run_git, write_repo_files,
};

fn invoke_codeint(cwd: &Path, args: &[&str], envs: &[(&str, &str)]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_codeint"));
    cmd.args(args)
        .current_dir(cwd)
        .env_remove("GITHUB_TOKEN")
        .env_remove("GH_TOKEN")
        .env_remove("GITHUB_REPOSITORY")
        .env_remove("GITHUB_API_URL")
        .env_remove("GITHUB_SHA")
        .env_remove("GITHUB_BASE_REF");
    for &(key, value) in envs {
        cmd.env(key, value);
    }
    cmd.output().expect("run codeint")
}

fn verbose_functions(count: usize) -> String {
    let mut text = String::new();
    for index in 0..count {
        text.push_str(&format!(
            "export function flag_{index}(v: number): number {{\n  if (v > {index}) {{\n    return 1;\n  }} else {{\n    return 0;\n  }}\n}}\n"
        ));
    }
    text
}

#[test]
fn report_check_run_offline_preview_annotates_changed_lines_and_applies_conclusion_rules() {
    let repo = init_git_repo(&[
        ("src/clean.ts", "export const ok = 1;\n"),
        (
            "codeint.json",
            "{\"regression_limits\":{\"verbosity\":{\"ratio_rise\":1.0,\"new_findings\":\"never\"}}}\n",
        ),
    ]);
    run_git(repo.path(), &["checkout", "-q", "-b", "feature"]);

    let diff_clean = invoke_codeint(
        repo.path(),
        &["diff", "main", "--format", "json", "--output", "clean.json"],
        &[],
    );
    assert_eq!(diff_clean.status.code(), Some(0));

    let stray_base = invoke_codeint(
        repo.path(),
        &["report", "clean.json", "--check-run-base", "main"],
        &[],
    );
    assert_eq!(stray_base.status.code(), Some(2));

    let clean_preview = invoke_codeint(
        repo.path(),
        &[
            "report",
            "clean.json",
            "--check-run",
            "--check-run-head-sha",
            "HEAD",
        ],
        &[],
    );
    assert_eq!(
        clean_preview.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&clean_preview.stderr)
    );
    let clean_reqs: Vec<Value> =
        serde_json::from_slice(&clean_preview.stdout).expect("valid check-run JSON");
    assert_eq!(clean_reqs.len(), 1);
    assert_eq!(clean_reqs[0]["method"], "POST");
    assert_eq!(clean_reqs[0]["body"]["name"], "codeint");
    assert_eq!(clean_reqs[0]["body"]["status"], "completed");
    assert_eq!(clean_reqs[0]["body"]["conclusion"], "success");
    assert_eq!(
        clean_reqs[0]["body"]["output"]["annotations"]
            .as_array()
            .expect("annotations array")
            .len(),
        0
    );

    write_repo_files(repo.path(), &[("src/added.ts", &verbose_functions(1))]);
    run_git(repo.path(), &["add", "src/added.ts"]);
    run_git(repo.path(), &["commit", "-q", "-m", "add flagged line"]);

    let diff_findings = invoke_codeint(
        repo.path(),
        &[
            "diff",
            "main",
            "--format",
            "json",
            "--output",
            "findings.json",
        ],
        &[],
    );
    assert_eq!(diff_findings.status.code(), Some(0));

    let auto_preview = invoke_codeint(
        repo.path(),
        &[
            "report",
            "findings.json",
            "--check-run",
            "--check-run-head-sha",
            "HEAD",
        ],
        &[],
    );
    assert_eq!(
        auto_preview.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&auto_preview.stderr)
    );
    let auto_reqs: Vec<Value> = serde_json::from_slice(&auto_preview.stdout).expect("json");
    assert_eq!(auto_reqs[0]["body"]["conclusion"], "neutral");
    let annotations = auto_reqs[0]["body"]["output"]["annotations"]
        .as_array()
        .expect("annotations");
    assert_eq!(annotations.len(), 1);
    assert_eq!(annotations[0]["path"], "src/added.ts");
    assert_eq!(annotations[0]["annotation_level"], "notice");
    assert_eq!(annotations[0]["title"], "verbosity");

    let fail_preview = invoke_codeint(
        repo.path(),
        &[
            "report",
            "findings.json",
            "--check-run",
            "--check-run-head-sha",
            "HEAD",
            "--check-run-conclusion",
            "failure",
        ],
        &[],
    );
    assert_eq!(fail_preview.status.code(), Some(0));
    let fail_reqs: Vec<Value> = serde_json::from_slice(&fail_preview.stdout).expect("json");
    assert_eq!(fail_reqs[0]["body"]["conclusion"], "failure");

    write_repo_files(
        repo.path(),
        &[
            ("codeint.json", "{}\n"),
            ("src/eroded.ts", &eroded_ts("heavy", 16)),
        ],
    );
    run_git(repo.path(), &["add", "."]);
    run_git(repo.path(), &["commit", "-q", "-m", "trigger gate failure"]);

    let diff_gate = invoke_codeint(
        repo.path(),
        &["diff", "main", "--format", "json", "--output", "gate.json"],
        &[],
    );
    assert_eq!(diff_gate.status.code(), Some(1));

    let gate_auto = invoke_codeint(
        repo.path(),
        &[
            "report",
            "gate.json",
            "--check-run",
            "--check-run-head-sha",
            "HEAD",
        ],
        &[],
    );
    assert_eq!(gate_auto.status.code(), Some(0));
    let gate_auto_reqs: Vec<Value> = serde_json::from_slice(&gate_auto.stdout).expect("json");
    assert_eq!(gate_auto_reqs[0]["body"]["conclusion"], "failure");
    assert!(
        gate_auto_reqs[0]["body"]["output"]["summary"]
            .as_str()
            .expect("summary")
            .contains("Gate failures:")
    );

    let gate_neutral = invoke_codeint(
        repo.path(),
        &[
            "report",
            "gate.json",
            "--check-run",
            "--check-run-head-sha",
            "HEAD",
            "--check-run-conclusion",
            "neutral",
        ],
        &[],
    );
    assert_eq!(gate_neutral.status.code(), Some(0));
    let gate_neutral_reqs: Vec<Value> = serde_json::from_slice(&gate_neutral.stdout).expect("json");
    assert_eq!(gate_neutral_reqs[0]["body"]["conclusion"], "neutral");
}

#[test]
fn report_publish_check_run_batches_50_annotations_per_request_and_never_leaks_token() {
    let repo = init_git_repo(&[("src/base.ts", "export const base = 1;\n")]);
    run_git(repo.path(), &["checkout", "-q", "-b", "feature"]);
    write_repo_files(repo.path(), &[("src/many.ts", &verbose_functions(65))]);
    run_git(repo.path(), &["add", "src/many.ts"]);
    run_git(repo.path(), &["commit", "-q", "-m", "add 65 flagged lines"]);

    let diff = invoke_codeint(
        repo.path(),
        &[
            "diff",
            "main",
            "--all",
            "--format",
            "json",
            "--output",
            "many.json",
        ],
        &[],
    );
    assert_eq!(diff.status.code(), Some(1));
    let head_sha = git_head_sha(repo.path());

    let server = MockGitHubServer::spawn(vec![
        (
            201,
            json!({"id": 707, "html_url": "https://github.com/acme/demo/runs/707"}),
        ),
        (
            200,
            json!({"id": 707, "html_url": "https://github.com/acme/demo/runs/707"}),
        ),
    ]);
    let api_url = server.url();

    let secret = "ghs_secret_token_never_print_12345";
    let publish = invoke_codeint(
        repo.path(),
        &[
            "report",
            "many.json",
            "--publish-check-run",
            "--check-run-head-sha",
            &head_sha,
        ],
        &[
            ("GITHUB_TOKEN", secret),
            ("GITHUB_REPOSITORY", "acme/demo"),
            ("GITHUB_API_URL", &api_url),
        ],
    );
    let requests = server.finish();

    let stdout = String::from_utf8_lossy(&publish.stdout);
    let stderr = String::from_utf8_lossy(&publish.stderr);
    assert_eq!(
        publish.status.code(),
        Some(0),
        "stdout={stdout}\nstderr={stderr}"
    );
    assert!(stdout.contains("https://github.com/acme/demo/runs/707"));
    assert!(!stdout.contains(secret));
    assert!(!stderr.contains(secret));

    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].method, "POST");
    assert_eq!(requests[0].path, "/repos/acme/demo/check-runs");
    assert_eq!(
        requests[0].authorization.as_deref(),
        Some("Bearer ghs_secret_token_never_print_12345")
    );
    assert_eq!(requests[0].body["status"], "in_progress");
    assert!(requests[0].body.get("conclusion").is_none());
    assert_eq!(
        requests[0].body["output"]["annotations"]
            .as_array()
            .expect("first batch")
            .len(),
        50
    );

    assert_eq!(requests[1].method, "PATCH");
    assert_eq!(requests[1].path, "/repos/acme/demo/check-runs/707");
    assert_eq!(requests[1].body["status"], "completed");
    assert_eq!(requests[1].body["conclusion"], "failure");
    let second_batch = requests[1].body["output"]["annotations"]
        .as_array()
        .expect("second batch");
    assert_eq!(second_batch.len(), 16);
    let verbosity_count = requests
        .iter()
        .flat_map(|req| req.body["output"]["annotations"].as_array().expect("batch"))
        .filter(|ann| ann["title"] == "verbosity")
        .count();
    assert_eq!(verbosity_count, 65);
}

#[test]
fn report_publish_check_run_completes_on_patch_failure_and_exits_2_on_missing_token_or_403() {
    let repo = init_git_repo(&[("src/base.ts", "export const base = 1;\n")]);
    run_git(repo.path(), &["checkout", "-q", "-b", "feature"]);
    write_repo_files(repo.path(), &[("src/many.ts", &verbose_functions(55))]);
    run_git(repo.path(), &["add", "src/many.ts"]);
    run_git(repo.path(), &["commit", "-q", "-m", "add 55 flagged lines"]);

    let diff = invoke_codeint(
        repo.path(),
        &[
            "diff",
            "main",
            "--all",
            "--format",
            "json",
            "--output",
            "many.json",
        ],
        &[],
    );
    assert_eq!(diff.status.code(), Some(1));
    let head_sha = git_head_sha(repo.path());

    let missing_token = invoke_codeint(
        repo.path(),
        &[
            "report",
            "many.json",
            "--publish-check-run",
            "--check-run-repo",
            "acme/demo",
            "--check-run-head-sha",
            &head_sha,
        ],
        &[],
    );
    assert_eq!(missing_token.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&missing_token.stderr).contains("GITHUB_TOKEN"));

    let server = MockGitHubServer::spawn(vec![
        (
            201,
            json!({"id": 808, "html_url": "https://github.com/acme/demo/runs/808"}),
        ),
        (500, json!({"message": "Internal error"})),
        (
            200,
            json!({"id": 808, "html_url": "https://github.com/acme/demo/runs/808"}),
        ),
    ]);
    let api_url = server.url();

    let failed_patch = invoke_codeint(
        repo.path(),
        &[
            "report",
            "many.json",
            "--publish-check-run",
            "--check-run-head-sha",
            &head_sha,
        ],
        &[
            ("GH_TOKEN", "ghp_fallback_token"),
            ("GITHUB_REPOSITORY", "acme/demo"),
            ("GITHUB_API_URL", &api_url),
        ],
    );
    let requests = server.finish();

    assert_eq!(failed_patch.status.code(), Some(2));
    assert_eq!(requests.len(), 3);
    assert_eq!(requests[2].method, "PATCH");
    assert_eq!(requests[2].path, "/repos/acme/demo/check-runs/808");
    assert_eq!(requests[2].body["status"], "completed");
    assert_eq!(
        requests[2].body["output"]["annotations"]
            .as_array()
            .expect("fallback empty annotations")
            .len(),
        0
    );

    let server_403 = MockGitHubServer::spawn(vec![(
        403,
        json!({"message": "Resource not accessible by integration"}),
    )]);
    let api_403 = server_403.url();
    let forbidden = invoke_codeint(
        repo.path(),
        &[
            "report",
            "many.json",
            "--publish-check-run",
            "--check-run-head-sha",
            &head_sha,
        ],
        &[
            ("GITHUB_TOKEN", "ghs_no_checks_perm"),
            ("GITHUB_REPOSITORY", "acme/demo"),
            ("GITHUB_API_URL", &api_403),
        ],
    );
    let _ = server_403.finish();
    assert_eq!(forbidden.status.code(), Some(2));
    let stderr_403 = String::from_utf8_lossy(&forbidden.stderr);
    assert!(stderr_403.contains("403"));
    assert!(!stderr_403.contains("ghs_no_checks_perm"));
}

#[test]
fn report_check_run_excludes_shifted_files_and_caps_total_annotations() {
    let repo = init_git_repo(&[
        (
            "src/shared.ts",
            "export const line1 = 1;\nexport const line2 = 2;\n",
        ),
        ("src/pr_only.ts", "export const ok = 1;\n"),
    ]);
    run_git(repo.path(), &["checkout", "-q", "-b", "feature"]);
    write_repo_files(
        repo.path(),
        &[
            (
                "src/shared.ts",
                &format!(
                    "export const line1 = 1;\nexport const line2 = 2;\n{}",
                    verbose_functions(1)
                ),
            ),
            ("src/pr_only.ts", &verbose_functions(4)),
        ],
    );
    run_git(repo.path(), &["add", "."]);
    run_git(repo.path(), &["commit", "-q", "-m", "pr head commit"]);
    let pr_head_sha = git_head_sha(repo.path());

    run_git(repo.path(), &["checkout", "-q", "main"]);
    write_repo_files(
        repo.path(),
        &[(
            "src/shared.ts",
            "export const shifted = 0;\nexport const line1 = 1;\nexport const line2 = 2;\n",
        )],
    );
    run_git(repo.path(), &["add", "src/shared.ts"]);
    run_git(
        repo.path(),
        &["commit", "-q", "-m", "main shifts shared.ts"],
    );

    run_git(
        repo.path(),
        &["checkout", "-q", "-b", "synthetic-merge", &pr_head_sha],
    );
    run_git(repo.path(), &["merge", "-q", "--no-edit", "main"]);

    let diff = invoke_codeint(
        repo.path(),
        &["diff", "main", "--format", "json", "--output", "merge.json"],
        &[],
    );
    assert_eq!(diff.status.code(), Some(1));

    let preview = invoke_codeint(
        repo.path(),
        &[
            "report",
            "merge.json",
            "--check-run",
            "--check-run-head-sha",
            &pr_head_sha,
            "--check-run-limit",
            "2",
        ],
        &[],
    );
    assert_eq!(
        preview.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&preview.stderr)
    );
    let reqs: Vec<Value> = serde_json::from_slice(&preview.stdout).expect("json");
    let annotations = reqs[0]["body"]["output"]["annotations"]
        .as_array()
        .expect("annotations");
    assert_eq!(annotations.len(), 2);
    assert!(annotations.iter().all(|a| a["path"] == "src/pr_only.ts"));
    let summary = reqs[0]["body"]["output"]["summary"]
        .as_str()
        .expect("summary");
    assert!(summary.contains("src/shared.ts"));
    assert!(summary.contains("src/pr_only.ts"));
}
