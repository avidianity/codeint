use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;

use crate::common::{
    eroded_ts, host_target, init_git_repo, run_git, sha256_of, stage_codeint_for_packaging,
    write_repo_files,
};

fn script_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scripts")
        .join(name)
}

fn action_script() -> PathBuf {
    script_path("action-diff.sh")
        .canonicalize()
        .expect("locate scripts/action-diff.sh")
}

fn install_action_script() -> PathBuf {
    script_path("action-install.sh")
}

fn enforce_exit_script() -> PathBuf {
    script_path("action-enforce-exit.sh")
}

fn write_executable(path: &Path, content: &str) {
    fs::write(path, content).expect("write executable script");
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
        .expect("set executable permissions");
}

fn build_stub_release_dir(dir: &Path, reported_version: &str) {
    fs::create_dir_all(dir).expect("create release dir");
    let stage = TempDir::new().expect("create staging dir");
    let stub_bin = stage.path().join("codeint");
    write_executable(
        &stub_bin,
        &format!(
            "#!/bin/sh\nif [ \"${{1:-}}\" = \"--version\" ]; then\n  printf 'codeint {reported_version}\\n'\n  exit 0\nfi\nexit 0\n"
        ),
    );

    let archive_name = format!("codeint-{}.tar.gz", host_target());
    let archive_path = dir.join(&archive_name);
    let tar_status = Command::new("sh")
        .args(["-c", r#"tar -C "$1" -cf - codeint | gzip -1 > "$2""#, "_"])
        .arg(stage.path())
        .arg(&archive_path)
        .status()
        .expect("create stub release archive");
    assert!(tar_status.success(), "tar | gzip exited with {tar_status}");

    let digest = sha256_of(&archive_path);
    fs::write(
        dir.join("SHA256SUMS"),
        format!("{digest}  {archive_name}\n"),
    )
    .expect("write SHA256SUMS");

    let poisoned_installer =
        "#!/bin/sh\nprintf 'remote install.sh must never be executed\\n' >&2\nexit 99\n";
    fs::write(dir.join("install.sh"), poisoned_installer)
        .expect("write poisoned remote install.sh into stub release");
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("locate repository root")
}

fn run_action_install_with_stub_releases(
    version: &str,
    releases_root: &Path,
    inherited_codeint_version: Option<&str>,
) -> (Output, PathBuf, PathBuf, TempDir) {
    run_action_install_with_action_path(
        version,
        releases_root,
        inherited_codeint_version,
        &repo_root(),
    )
}

fn run_action_install_with_action_path(
    version: &str,
    releases_root: &Path,
    inherited_codeint_version: Option<&str>,
    action_path: &Path,
) -> (Output, PathBuf, PathBuf, TempDir) {
    let sandbox = TempDir::new().expect("create install sandbox");
    let home = sandbox.path().join("home");
    fs::create_dir_all(&home).expect("create home");
    let fake_bin = sandbox.path().join("bin");
    fs::create_dir_all(&fake_bin).expect("create fake bin");
    let github_path = sandbox.path().join("github-path");
    fs::write(&github_path, "").expect("create GITHUB_PATH");
    let curl_log = sandbox.path().join("curl-urls.log");
    fs::write(&curl_log, "").expect("create curl log");

    let fake_curl = fake_bin.join("curl");
    write_executable(
        &fake_curl,
        &format!(
            "#!/usr/bin/env bash\nset -euo pipefail\nOUT=\"\"\nURL=\"\"\nwhile [ \"$#\" -gt 0 ]; do\n  case \"$1\" in\n    -o)\n      OUT=\"$2\"\n      shift 2\n      ;;\n    http://*|https://*)\n      URL=\"$1\"\n      shift\n      ;;\n    *)\n      shift\n      ;;\n  esac\ndone\nprintf '%s\\n' \"$URL\" >> '{log}'\nPREFIX='https://github.com/avidianity/codeint/releases/'\nREL=\"${{URL#$PREFIX}}\"\nSRC='{root}'\"/$REL\"\nif [ ! -f \"$SRC\" ]; then\n  printf 'stub curl: missing %s\\n' \"$SRC\" >&2\n  exit 22\nfi\nif [ -n \"$OUT\" ]; then\n  cp \"$SRC\" \"$OUT\"\nelse\n  cat \"$SRC\"\nfi\n",
            log = curl_log.display(),
            root = releases_root.display(),
        ),
    );

    let search_path = format!("{}:/usr/bin:/bin", fake_bin.display());
    let mut cmd = Command::new("bash");
    cmd.arg(install_action_script())
        .env("PATH", search_path)
        .env("HOME", &home)
        .env("ACTION_PATH", action_path)
        .env("INPUT_VERSION", version)
        .env("GITHUB_PATH", &github_path)
        .env_remove("CODEINT_INSTALL_DIR")
        .env_remove("CODEINT_RELEASE_BASE_URL");
    if let Some(inherited) = inherited_codeint_version {
        cmd.env("CODEINT_VERSION", inherited);
    } else {
        cmd.env_remove("CODEINT_VERSION");
    }

    let output = cmd.output().expect("run scripts/action-install.sh");
    (output, curl_log, github_path, sandbox)
}

fn run_enforce_exit(
    diff_exit_code: Option<&str>,
    fail_on_regression: &str,
    upload_sarif: bool,
    sarif_exit_code: Option<&str>,
) -> Output {
    let mut cmd = Command::new("bash");
    cmd.arg(enforce_exit_script())
        .env("FAIL_ON_REGRESSION", fail_on_regression)
        .env(
            "INPUT_UPLOAD_SARIF",
            if upload_sarif { "true" } else { "false" },
        );
    match diff_exit_code {
        Some(code) => {
            cmd.env("DIFF_EXIT_CODE", code);
        }
        None => {
            cmd.env_remove("DIFF_EXIT_CODE");
        }
    }
    match sarif_exit_code {
        Some(code) => {
            cmd.env("SARIF_EXIT_CODE", code);
        }
        None => {
            cmd.env_remove("SARIF_EXIT_CODE");
        }
    }
    cmd.output().expect("run scripts/action-enforce-exit.sh")
}

fn run_action_diff_with_stub_codeint(
    markdown_exit: i32,
    sarif_exit: i32,
    upload_sarif: bool,
) -> ActionRun {
    let workspace = init_git_repo(&[("pkg/src/tidy.ts", "export const tidy = 1;\n")]);
    let tools = TempDir::new().expect("tool folder");
    let stub = tools.path().join("codeint");
    let invocations_log = tools.path().join("invocations.log");
    fs::write(&invocations_log, "").expect("create invocations log");
    write_executable(
        &stub,
        &format!(
            "#!/usr/bin/env bash\nset -euo pipefail\nFORMAT=\"\"\nOUTPUT=\"\"\nwhile [ \"$#\" -gt 0 ]; do\n  case \"$1\" in\n    --format) FORMAT=\"$2\"; shift 2 ;;\n    --output) OUTPUT=\"$2\"; shift 2 ;;\n    *) shift ;;\n  esac\ndone\nprintf '%s\\n' \"$FORMAT\" >> '{log}'\nif [ \"$FORMAT\" = \"sarif\" ]; then\n  if [ {sarif_exit} -eq 0 ] || [ {sarif_exit} -eq 1 ]; then\n    printf '{{}}' > \"$OUTPUT\"\n  fi\n  exit {sarif_exit}\nfi\nif [ -n \"$OUTPUT\" ]; then\n  printf '# report\\n' > \"$OUTPUT\"\nfi\nexit {markdown_exit}\n",
            log = invocations_log.display(),
        ),
    );
    let github_output = tools.path().join("github-output");
    let output = action_diff_command(workspace.path(), tools.path(), &github_output)
        .env("INPUT_PATH", ".")
        .env("INPUT_UPLOAD_SARIF", upload_sarif.to_string())
        .output()
        .expect("run scripts/action-diff.sh");
    let outputs = fs::read_to_string(&github_output).expect("read GITHUB_OUTPUT");
    let invocations = fs::read_to_string(&invocations_log)
        .expect("read invocations log")
        .lines()
        .map(str::to_owned)
        .collect();
    ActionRun {
        output,
        outputs,
        invocations,
        workspace,
        _tools: tools,
    }
}

fn tool_search_path(tools: &Path) -> String {
    format!("{}:/usr/bin:/bin", tools.display())
}

fn action_diff_command(workspace: &Path, tools: &Path, github_output: &Path) -> Command {
    fs::write(github_output, "").expect("create GITHUB_OUTPUT");
    let mut command = Command::new("bash");
    crate::common::isolate_codeint_cache(&mut command)
        .arg(action_script())
        .current_dir(workspace)
        .env("PATH", tool_search_path(tools))
        .env("INPUT_BASE_REF", "main")
        .env("GITHUB_BASE_REF", "")
        .env("GITHUB_OUTPUT", github_output);
    command
}

struct ActionRun {
    output: Output,
    outputs: String,
    invocations: Vec<String>,
    workspace: TempDir,
    _tools: TempDir,
}

fn run_action_diff(path_input: &str, upload_sarif: bool, edit: impl FnOnce(&Path)) -> ActionRun {
    let workspace = init_git_repo(&[("pkg/src/tidy.ts", "export const tidy = 1;\n")]);
    run_git(workspace.path(), &["checkout", "-q", "-b", "feature"]);
    edit(workspace.path());
    run_git(workspace.path(), &["add", "."]);
    run_git(workspace.path(), &["commit", "-q", "-m", "change"]);

    let tools = TempDir::new().expect("tool folder");
    let launcher = tools.path().join(if cfg!(windows) {
        "codeint.exe"
    } else {
        "codeint"
    });
    stage_codeint_for_packaging(&launcher);
    let github_output = tools.path().join("github-output");
    let output = action_diff_command(workspace.path(), tools.path(), &github_output)
        .env("INPUT_PATH", path_input)
        .env("INPUT_UPLOAD_SARIF", upload_sarif.to_string())
        .output()
        .expect("run the action script");
    let outputs = fs::read_to_string(&github_output).expect("read GITHUB_OUTPUT");
    ActionRun {
        output,
        outputs,
        invocations: Vec::new(),
        workspace,
        _tools: tools,
    }
}

#[test]
fn action_diff_runs_the_real_cli_from_the_path_input_folder_of_the_repository_and_reports_a_pass() {
    let run = run_action_diff("pkg", true, |root| {
        write_repo_files(root, &[("pkg/src/other.ts", "export const other = 2;\n")]);
    });

    let stderr = String::from_utf8_lossy(&run.output.stderr);
    assert!(run.output.status.success(), "script failed: {stderr}");
    assert!(
        !stderr.contains("unexpected argument"),
        "codeint rejected its arguments: {stderr}"
    );
    assert!(
        run.outputs.contains("exit-code=0\n"),
        "got: {}",
        run.outputs
    );
    assert!(
        run.outputs.contains("markdown-file=codeint-report.md\n")
            && run.outputs.contains("sarif-file=codeint.sarif\n"),
        "got: {}",
        run.outputs
    );
    let report = fs::read_to_string(run.workspace.path().join("codeint-report.md"))
        .expect("the Markdown report is written in the workspace root");
    assert!(!report.trim().is_empty());
    assert!(run.workspace.path().join("codeint.sarif").is_file());
}

#[test]
fn action_diff_reports_exit_code_one_for_a_regression() {
    let run = run_action_diff(".", false, |root| {
        write_repo_files(root, &[("pkg/src/worse.ts", &eroded_ts("worse", 16))]);
    });

    assert!(run.output.status.success());
    assert!(
        run.outputs.contains("exit-code=1\n"),
        "got: {}",
        run.outputs
    );
    assert!(!run.outputs.contains("sarif-file"), "got: {}", run.outputs);
}

#[test]
fn the_action_runs_its_diff_step_through_the_script_the_test_executes() {
    let action = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../action.yml"))
        .expect("read action.yml");

    for (snippet, detail) in [
        (
            "ACTION_PATH: ${{ github.action_path }}",
            "pass ACTION_PATH to its scripts",
        ),
        (
            "bash \"$ACTION_PATH/scripts/action-install.sh\"",
            "run scripts/action-install.sh",
        ),
        (
            "bash \"$ACTION_PATH/scripts/action-diff.sh\"",
            "run scripts/action-diff.sh",
        ),
        (
            "bash \"$ACTION_PATH/scripts/action-enforce-exit.sh\"",
            "run scripts/action-enforce-exit.sh",
        ),
    ] {
        assert!(action.contains(snippet), "action.yml does not {detail}");
    }
}

#[test]
fn enforce_exit_accepts_zero_and_advisory_one_and_rejects_every_unexpected_status() {
    assert!(
        run_enforce_exit(Some("0"), "true", false, None)
            .status
            .success()
    );
    assert!(
        run_enforce_exit(Some("0"), "false", false, None)
            .status
            .success()
    );

    let fail_on_reg_true = run_enforce_exit(Some("1"), "true", false, None);
    assert_eq!(fail_on_reg_true.status.code(), Some(1));

    let fail_on_reg_false = run_enforce_exit(Some("1"), "false", false, None);
    assert!(fail_on_reg_false.status.success());

    for unexpected in ["2", "101", "127", "137", "139"] {
        let expected_code: i32 = unexpected.parse().expect("numeric code");
        for fail_on_regression in ["true", "false"] {
            let output = run_enforce_exit(Some(unexpected), fail_on_regression, false, None);
            assert_eq!(
                output.status.code(),
                Some(expected_code),
                "expected exit {expected_code} for DIFF_EXIT_CODE={unexpected} fail-on-regression={fail_on_regression}, got {:?}, stderr={}",
                output.status.code(),
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }

    for invalid in [None, Some(""), Some("abc"), Some("-1"), Some("256")] {
        for fail_on_regression in ["true", "false"] {
            let output = run_enforce_exit(invalid, fail_on_regression, false, None);
            assert!(
                !output.status.success(),
                "expected failure for DIFF_EXIT_CODE={invalid:?} fail-on-regression={fail_on_regression}"
            );
        }
    }
}

#[test]
fn sarif_pass_unexpected_exit_code_fails_diff_wrapper_and_exit_enforcement() {
    for ok_sarif in [0, 1] {
        let run = run_action_diff_with_stub_codeint(0, ok_sarif, true);
        assert!(
            run.output.status.success(),
            "sarif exit {ok_sarif} should succeed: {}",
            String::from_utf8_lossy(&run.output.stderr)
        );
        assert!(
            run.outputs
                .contains(&format!("sarif-exit-code={ok_sarif}\n")),
            "missing sarif-exit-code output: {}",
            run.outputs
        );
        assert!(run.outputs.contains("sarif-file=codeint.sarif\n"));
        assert!(
            run_enforce_exit(Some("0"), "true", true, Some(&ok_sarif.to_string()))
                .status
                .success()
        );
    }

    for bad_sarif in [2, 101, 137] {
        let run = run_action_diff_with_stub_codeint(0, bad_sarif, true);
        assert!(
            run.output.status.success(),
            "action-diff.sh should exit 0 so PR comment and exit enforcement run, got {:?}, stderr={}",
            run.output.status.code(),
            String::from_utf8_lossy(&run.output.stderr)
        );
        assert_eq!(run.invocations, vec!["markdown", "sarif"]);
        assert!(
            run.outputs
                .contains(&format!("sarif-exit-code={bad_sarif}\n")),
            "missing sarif-exit-code={bad_sarif} output: {}",
            run.outputs
        );
        assert!(
            !run.outputs.contains("sarif-file="),
            "broken SARIF pass must not emit sarif-file output: {}",
            run.outputs
        );
        assert!(!run.workspace.path().join("codeint.sarif").exists());

        let enforced = run_enforce_exit(Some("0"), "false", true, Some(&bad_sarif.to_string()));
        assert_eq!(enforced.status.code(), Some(bad_sarif));
    }

    let md_crash = run_action_diff_with_stub_codeint(137, 0, true);
    assert!(
        md_crash.output.status.success(),
        "action-diff.sh should exit 0 and defer enforcement when markdown exits 137"
    );
    assert_eq!(
        md_crash.invocations,
        vec!["markdown"],
        "unexpected markdown exit must skip invoking SARIF pass"
    );
    assert!(md_crash.outputs.contains("exit-code=137\n"));
    assert!(!md_crash.outputs.contains("sarif-exit-code="));
    assert!(!md_crash.outputs.contains("sarif-file="));
    assert_eq!(
        run_enforce_exit(Some("137"), "false", true, None)
            .status
            .code(),
        Some(137)
    );

    assert!(
        !run_enforce_exit(Some("0"), "false", true, None)
            .status
            .success()
    );
    assert!(
        !run_enforce_exit(Some("0"), "false", true, Some("not-a-number"))
            .status
            .success()
    );
}

fn build_dual_stub_releases() -> TempDir {
    let releases = TempDir::new().expect("create stub releases");
    build_stub_release_dir(&releases.path().join("download/v0.8.0"), "0.8.0");
    build_stub_release_dir(&releases.path().join("latest/download"), "0.9.0");
    releases
}

fn assert_release_urls_fetched(
    urls: &str,
    release_subpath: &str,
    forbidden_subpath: &str,
    label: &str,
) {
    let archive_name = format!("codeint-{}.tar.gz", host_target());
    let base = format!("https://github.com/avidianity/codeint/releases/{release_subpath}");
    for asset in ["SHA256SUMS", archive_name.as_str()] {
        assert!(
            urls.contains(&format!("{base}/{asset}")),
            "expected {label} {asset} URL, got:\n{urls}"
        );
    }
    assert!(
        !urls.contains("install.sh"),
        "{label} install must not download remote install.sh:\n{urls}"
    );
    assert!(
        !urls.contains(forbidden_subpath),
        "{label} install must not touch {forbidden_subpath}:\n{urls}"
    );
}

#[test]
fn action_install_pins_version_tag_through_installer_and_verifies_binary_version() {
    let releases = build_dual_stub_releases();

    let (output, curl_log, github_path, sandbox) =
        run_action_install_with_stub_releases("v0.8.0", releases.path(), None);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "pinned install failed: stdout={}, stderr={stderr}",
        String::from_utf8_lossy(&output.stdout)
    );

    let urls = fs::read_to_string(&curl_log).expect("read curl log");
    assert_release_urls_fetched(
        &urls,
        "download/v0.8.0",
        "releases/latest/download",
        "tagged",
    );

    let expected_bin_dir = sandbox.path().join("home/.local/bin");
    let path_entries = fs::read_to_string(&github_path).expect("read GITHUB_PATH");
    assert!(
        path_entries.contains(&expected_bin_dir.display().to_string()),
        "GITHUB_PATH missing install dir: {path_entries}"
    );
}

#[test]
fn action_install_fails_when_installed_binary_version_mismatches_requested_tag() {
    let releases = TempDir::new().expect("create stub releases");
    build_stub_release_dir(&releases.path().join("download/v0.8.0"), "0.9.0");

    let (output, _curl_log, github_path, _sandbox) =
        run_action_install_with_stub_releases("v0.8.0", releases.path(), None);
    assert!(
        !output.status.success(),
        "expected version mismatch to fail, stdout={}",
        String::from_utf8_lossy(&output.stdout)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("0.8.0") && stderr.contains("0.9.0"),
        "expected version mismatch diagnostic in stderr, got: {stderr}"
    );
    let path_entries = fs::read_to_string(&github_path).expect("read GITHUB_PATH");
    assert!(
        path_entries.trim().is_empty(),
        "mismatched binary must not be added to GITHUB_PATH, got: {path_entries}"
    );
}

#[test]
fn action_install_latest_uses_latest_release_with_codeint_version_unset() {
    let releases = build_dual_stub_releases();

    let (output, curl_log, _github_path, _sandbox) =
        run_action_install_with_stub_releases("latest", releases.path(), Some("v0.8.0"));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "latest install failed: stdout={}, stderr={stderr}",
        String::from_utf8_lossy(&output.stdout)
    );

    let urls = fs::read_to_string(&curl_log).expect("read curl log");
    assert_release_urls_fetched(
        &urls,
        "latest/download",
        "releases/download/v0.8.0",
        "latest",
    );
}

#[test]
fn action_install_runs_local_action_path_installer_and_rejects_malformed_version_tags() {
    let releases = TempDir::new().expect("create stub releases");
    build_stub_release_dir(&releases.path().join("download/v0.8.0-rc.1"), "0.8.0-rc.1");

    let custom_action = TempDir::new().expect("create custom action dir");
    let marker = custom_action.path().join("local-installer-ran");
    let real_installer = repo_root().join("install.sh");
    write_executable(
        &custom_action.path().join("install.sh"),
        &format!(
            "#!/bin/sh\nset -eu\nprintf '%s\\n' \"${{CODEINT_VERSION:-unset}}\" > '{}'\nexec sh '{}' \"$@\"\n",
            marker.display(),
            real_installer.display(),
        ),
    );

    let (ok_output, ok_curl_log, _ok_github_path, _ok_sandbox) =
        run_action_install_with_action_path(
            "v0.8.0-rc.1",
            releases.path(),
            None,
            custom_action.path(),
        );
    assert!(
        ok_output.status.success(),
        "valid prerelease install failed: stdout={}, stderr={}",
        String::from_utf8_lossy(&ok_output.stdout),
        String::from_utf8_lossy(&ok_output.stderr),
    );
    assert_eq!(
        fs::read_to_string(&marker).expect("read local installer marker"),
        "v0.8.0-rc.1\n"
    );
    let ok_urls = fs::read_to_string(&ok_curl_log).expect("read curl log");
    assert_release_urls_fetched(
        &ok_urls,
        "download/v0.8.0-rc.1",
        "releases/latest/download",
        "prerelease",
    );

    for malformed in [
        "0.8.0",
        "v0.8",
        "v0.8.0.1",
        "v01.2.3",
        "v1.2.3-01",
        "v1.2.3-",
        "v1.2.3-rc..1",
        "v1.2.3/../v0.0.1",
        "v1.2.3?token=abc",
        "v1.2.3#fragment",
        "v1.2.3 extra",
        "v1.2.3\nevil",
    ] {
        let (output, curl_log, github_path, _sandbox) =
            run_action_install_with_stub_releases(malformed, releases.path(), None);
        assert!(
            !output.status.success(),
            "malformed version {malformed:?} must be rejected"
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("invalid version"),
            "expected invalid version diagnostic for {malformed:?}, got: {stderr}"
        );
        let urls = fs::read_to_string(&curl_log).expect("read curl log");
        assert!(
            urls.trim().is_empty(),
            "malformed version {malformed:?} must fail before network requests, got:\n{urls}"
        );
        let path_entries = fs::read_to_string(&github_path).expect("read GITHUB_PATH");
        assert!(
            path_entries.trim().is_empty(),
            "malformed version {malformed:?} must not touch GITHUB_PATH"
        );
    }
}

#[test]
fn action_keeps_the_analysis_result_when_github_forbids_comment_writes() {
    use crate::common::{MockGitHubServer, run_comment_script};
    use serde_json::json;

    let workspace = TempDir::new().expect("create comment workspace");
    let report = workspace.path().join("codeint-report.md");
    fs::write(&report, "Analysis report\n").expect("write Markdown report");
    let comments_url = "/repos/acme/demo/issues/763/comments";
    let cases = [
        ("POST", comments_url, json!([]), 403, "0", true),
        (
            "PATCH",
            "/repos/acme/demo/issues/comments/42",
            json!([{"id": 42, "body": "<!-- codeint-pr-comment -->"}]),
            403,
            "1",
            true,
        ),
        ("POST", comments_url, json!([]), 201, "0", true),
        ("POST", comments_url, json!([]), 500, "0", false),
    ];
    for (method, path, comments, status, diff_exit_code, succeeds) in cases {
        let server = MockGitHubServer::spawn(vec![(200, comments), (status, json!({}))]);
        let output = run_comment_script(&server, &report, diff_exit_code);
        let requests = server.finish();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].method, "GET");
        assert_eq!(requests[0].path, format!("{comments_url}?per_page=100"));
        assert_eq!(requests[1].method, method);
        assert_eq!(requests[1].path, path);
        let body = requests[1].body["body"].as_str().expect("comment body");
        assert!(body.contains("Analysis report"));
        assert!(body.contains(if diff_exit_code == "0" {
            "Passed (no Budget or Regression failures)"
        } else {
            "Failed (Budget or Regression exceeded)"
        }));
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            output.status.success(),
            succeeds,
            "{method} {status} with analysis exit {diff_exit_code}: {stderr}"
        );
        if status == 403 {
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(stdout.contains("::warning::"));
            assert!(stdout.contains("403"));
        }
        if succeeds {
            let enforced = run_enforce_exit(Some(diff_exit_code), "true", false, None);
            assert_eq!(
                enforced.status.code(),
                Some(if diff_exit_code == "0" { 0 } else { 1 })
            );
        }
    }
}

#[test]
fn action_check_run_script_publishes_via_codeint_report_and_skips_forks() {
    use crate::common::{MockGitHubServer, git_head_sha};

    let action = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../action.yml"))
        .expect("read action.yml");
    assert!(
        action.contains("bash \"$ACTION_PATH/scripts/action-check-run.sh\""),
        "action.yml does not run scripts/action-check-run.sh"
    );
    assert!(
        action.contains("check-run:"),
        "action.yml is missing check-run input"
    );

    let workspace = init_git_repo(&[("pkg/src/tidy.ts", "export const tidy = 1;\n")]);
    run_git(workspace.path(), &["checkout", "-q", "-b", "feature"]);
    write_repo_files(
        workspace.path(),
        &[("pkg/src/worse.ts", &eroded_ts("worse", 16))],
    );
    run_git(workspace.path(), &["add", "."]);
    run_git(workspace.path(), &["commit", "-q", "-m", "add eroded"]);
    let head_sha = git_head_sha(workspace.path());

    let tools = TempDir::new().expect("tool folder");
    let launcher = tools.path().join("codeint");
    stage_codeint_for_packaging(&launcher);
    let diff_output_file = tools.path().join("diff-output");
    let search_path = tool_search_path(tools.path());

    let diff_out = action_diff_command(workspace.path(), tools.path(), &diff_output_file)
        .env("INPUT_PATH", "pkg")
        .env("INPUT_UPLOAD_SARIF", "true")
        .env("INPUT_CHECK_RUN", "true")
        .output()
        .expect("run action-diff.sh with check-run");
    assert!(
        diff_out.status.success(),
        "action-diff.sh failed: {}",
        String::from_utf8_lossy(&diff_out.stderr)
    );
    let diff_outputs = fs::read_to_string(&diff_output_file).expect("read diff GITHUB_OUTPUT");
    assert!(diff_outputs.contains("exit-code=1\n"));
    assert!(diff_outputs.contains("json-file=codeint-diff.json\n"));
    assert!(diff_outputs.contains("markdown-file=codeint-report.md\n"));
    assert!(diff_outputs.contains("sarif-file=codeint.sarif\n"));
    assert!(diff_outputs.contains("base-ref=main\n"));

    let check_run_script = script_path("action-check-run.sh");

    for fork_head_repo in ["contributor/demo", ""] {
        let fork_out = crate::common::isolate_codeint_cache(&mut Command::new("bash"))
            .arg(&check_run_script)
            .current_dir(workspace.path())
            .env("PATH", &search_path)
            .env("GITHUB_EVENT_NAME", "pull_request")
            .env("GITHUB_REPOSITORY", "acme/demo")
            .env("HEAD_REPO", fork_head_repo)
            .env("HEAD_SHA", &head_sha)
            .env("INPUT_PATH", "pkg")
            .env("JSON_FILE", "codeint-diff.json")
            .env("BASE_REF", "main")
            .env_remove("GITHUB_TOKEN")
            .env_remove("GH_TOKEN")
            .output()
            .expect("run action-check-run.sh for fork");
        assert!(fork_out.status.success());
        assert!(
            String::from_utf8_lossy(&fork_out.stdout)
                .contains("skipping check run on pull request from fork")
        );
    }

    let ok_response = (
        201,
        serde_json::json!({"id": 909, "html_url": "https://github.com/acme/demo/runs/909"}),
    );
    let server =
        MockGitHubServer::spawn(vec![ok_response.clone(), ok_response.clone(), ok_response]);
    let api_url = server.url();
    let cases = [
        ("neutral", "true", "failure"),
        ("neutral", "false", "neutral"),
        ("failure", "false", "neutral"),
    ];
    for (index, (conclusion_input, fail_on_reg, _expected)) in cases.iter().enumerate() {
        let cr_output_file = tools.path().join(format!("cr-out-{index}"));
        fs::write(&cr_output_file, "").expect("create cr GITHUB_OUTPUT");
        let out = crate::common::isolate_codeint_cache(&mut Command::new("bash"))
            .arg(&check_run_script)
            .current_dir(workspace.path())
            .env("PATH", &search_path)
            .env_remove("GH_TOKEN")
            .env("GITHUB_TOKEN", "ghs_action_test_token")
            .env("GITHUB_REPOSITORY", "acme/demo")
            .env("GITHUB_API_URL", &api_url)
            .env("GITHUB_EVENT_NAME", "pull_request")
            .env("HEAD_REPO", "acme/demo")
            .env("HEAD_SHA", &head_sha)
            .env("INPUT_PATH", "pkg")
            .env("INPUT_CHECK_RUN_NAME", "codeint")
            .env("INPUT_CHECK_RUN_CONCLUSION", conclusion_input)
            .env("FAIL_ON_REGRESSION", fail_on_reg)
            .env("DIFF_EXIT_CODE", "1")
            .env("BASE_REF", "main")
            .env("JSON_FILE", "codeint-diff.json")
            .env("GITHUB_OUTPUT", &cr_output_file)
            .output()
            .expect("run action-check-run.sh");
        assert!(
            out.status.success(),
            "case {index} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let cr_outputs = fs::read_to_string(&cr_output_file).expect("read cr GITHUB_OUTPUT");
        assert!(cr_outputs.contains("url=https://github.com/acme/demo/runs/909\n"));
    }
    let recorded = server.finish();
    assert_eq!(recorded.len(), 3);
    for (index, (_, _, expected_conclusion)) in cases.iter().enumerate() {
        assert_eq!(recorded[index].body["conclusion"], *expected_conclusion);
        assert_eq!(recorded[index].body["name"], "codeint");
        assert_eq!(
            recorded[index].body["output"]["annotations"][0]["path"],
            "pkg/src/worse.ts"
        );
    }

    let invalid = crate::common::isolate_codeint_cache(&mut Command::new("bash"))
        .arg(&check_run_script)
        .current_dir(workspace.path())
        .env("PATH", &search_path)
        .env_remove("GITHUB_TOKEN")
        .env_remove("GH_TOKEN")
        .env("GITHUB_EVENT_NAME", "pull_request")
        .env("GITHUB_REPOSITORY", "acme/demo")
        .env("HEAD_REPO", "acme/demo")
        .env("INPUT_CHECK_RUN_CONCLUSION", "bogus")
        .env("JSON_FILE", "codeint-diff.json")
        .output()
        .expect("run invalid conclusion");
    assert_eq!(invalid.status.code(), Some(2));
}
