#[cfg(unix)]
mod retry_script {
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output};
    use std::time::{Duration, Instant};

    use serde_json::{Value, json};
    use tempfile::TempDir;

    fn workspace_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("eval crate lives in workspace root")
            .to_path_buf()
    }

    fn write_executable(folder: &Path, name: &str, body: &str) -> PathBuf {
        let path = folder.join(name);
        std::fs::write(&path, body).expect("write script");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
            .expect("chmod script");
        path
    }

    fn retry_script_path() -> PathBuf {
        workspace_root().join("scripts/retry-download.sh")
    }

    fn inherited_path_with_prefix(prefix: &Path) -> String {
        let output = Command::new("sh")
            .args(["-c", "printf '%s' \"$PATH\""])
            .output()
            .expect("read PATH");
        assert!(output.status.success(), "{output:?}");
        let existing = String::from_utf8(output.stdout).expect("utf8 PATH");
        format!("{}:{existing}", prefix.display())
    }

    fn resolve_tool(name: &str) -> String {
        let output = Command::new("sh")
            .args(["-c", &format!("command -v {name}")])
            .output()
            .expect("locate tool");
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout)
            .expect("utf8 tool path")
            .trim()
            .to_owned()
    }

    fn create_git_repo(relative_file: &str, content: &str) -> (TempDir, String) {
        let repo = TempDir::new().expect("temp git repo");
        let file = repo.path().join(relative_file);
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent).expect("create parent dirs");
        }
        std::fs::write(&file, content).expect("write source file");
        for args in [
            vec!["init", "--quiet", "--initial-branch=main"],
            vec!["add", "."],
            vec!["commit", "--quiet", "-m", "seed"],
        ] {
            let status = Command::new("git")
                .args([
                    "-c",
                    "user.name=EvalTest",
                    "-c",
                    "user.email=eval@example.invalid",
                    "-c",
                    "commit.gpgsign=false",
                ])
                .args(&args)
                .current_dir(repo.path())
                .status()
                .expect("run git");
            assert!(status.success(), "git {args:?} failed");
        }
        let rev = Command::new("git")
            .args(["rev-parse", "HEAD"])
            .current_dir(repo.path())
            .output()
            .expect("rev-parse");
        assert!(rev.status.success(), "{rev:?}");
        (
            repo,
            String::from_utf8(rev.stdout)
                .expect("sha")
                .trim()
                .to_owned(),
        )
    }

    fn read_count(path: &Path) -> u32 {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| text.trim().parse().ok())
            .unwrap_or(0)
    }

    fn run_eval_case(
        work: &Path,
        bin_dir: &Path,
        language: &str,
        url: &str,
        commit: &str,
        codeint_script: &str,
        extra_args: &[&str],
    ) -> (Output, Value) {
        let scratch = TempDir::new().expect("scratch root");
        let manifest = work.join("corpus.json");
        let manifest_body = json!({
            "measured_on": "2027-01-02",
            "repositories": [{
                "name": "local/sample",
                "language": language,
                "bucket": "small",
                "url": url,
                "commit": commit,
            }]
        });
        std::fs::write(&manifest, manifest_body.to_string()).expect("write manifest");
        let codeint = write_executable(work, "fake-codeint.sh", codeint_script);
        let out_dir = work.join("report");
        let output = Command::new(env!("CARGO_BIN_EXE_codeint-eval"))
            .env("PATH", inherited_path_with_prefix(bin_dir))
            .current_dir(work)
            .args([
                "--manifest",
                manifest.to_str().expect("manifest"),
                "--codeint",
                codeint.to_str().expect("codeint"),
                "--output-dir",
                out_dir.to_str().expect("out_dir"),
                "--scratch-root",
                scratch.path().to_str().expect("scratch"),
                "--runs",
                "1",
                "--download-attempts",
                "3",
                "--download-retry-wait-ms",
                "15",
            ])
            .args(extra_args)
            .output()
            .expect("spawn codeint-eval");
        let summary = std::fs::read_to_string(out_dir.join("evaluation-summary.json"))
            .map(|text| serde_json::from_str(&text).expect("parse summary"))
            .unwrap_or(Value::Null);
        (output, summary)
    }

    fn assert_eval_outcome(
        output: &Output,
        summary: &Value,
        expected_result: &str,
        expected_error: Option<&str>,
    ) {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let expected_code = i32::from(expected_result == "FAIL");
        assert_eq!(output.status.code(), Some(expected_code), "{stderr}");
        assert_eq!(summary["result"], expected_result, "{summary}");
        if let Some(needle) = expected_error {
            let error_text = summary["repositories"][0]["error"]
                .as_str()
                .unwrap_or_default();
            assert!(
                error_text.contains(needle) && error_text.contains("3 attempts"),
                "expected error naming `{needle}` and 3 attempts, got: {error_text}"
            );
        }
    }

    fn write_fake_dart(bin_dir: &Path, counter: &Path, fail_until: u32) {
        write_executable(
            bin_dir,
            "dart",
            &format!(
                concat!(
                    "#!/usr/bin/env bash\n",
                    "set -euo pipefail\n",
                    "if [ \"$1\" = \"--version\" ]; then echo 'Dart SDK version: 3.11.0 (stable)'; exit 0; fi\n",
                    "if [ \"$1\" = \"pub\" ] && [ \"$2\" = \"get\" ]; then\n",
                    "  count=$(($(cat \"{counter}\" 2>/dev/null || echo 0) + 1))\n",
                    "  printf '%s\\n' \"$count\" > \"{counter}\"\n",
                    "  if [ \"$count\" -le {fail_until} ]; then echo 'pub.dev returned 403 Forbidden' >&2; exit 69; fi\n",
                    "  exit 0\n",
                    "fi\n",
                    "if [ \"$1\" = \"compile\" ]; then\n",
                    "  out=\"\"\n",
                    "  while [ \"$#\" -gt 0 ]; do\n",
                    "    if [ \"$1\" = \"-o\" ]; then out=\"$2\"; shift 2; else shift; fi\n",
                    "  done\n",
                    "  cat <<'EOF' > \"$out\"\n",
                    "#!/bin/sh\n",
                    "printf '{{\"path\":\"lib/app.dart\",\"functions\":[[1,3,0]],\"imports\":[]}}\\n'\n",
                    "EOF\n",
                    "  chmod +x \"$out\"\n",
                    "  exit 0\n",
                    "fi\n",
                    "exit 1\n",
                ),
                counter = counter.display(),
                fail_until = fail_until,
            ),
        );
    }

    fn write_fake_dotnet(
        bin_dir: &Path,
        restore_counter: &Path,
        build_counter: &Path,
        fail_restore_until: u32,
        fail_build: bool,
    ) {
        write_executable(
            bin_dir,
            "dotnet",
            &format!(
                concat!(
                    "#!/usr/bin/env bash\n",
                    "set -euo pipefail\n",
                    "if [ \"$1\" = \"--version\" ]; then echo '8.0.400'; exit 0; fi\n",
                    "if [ \"$1\" = \"restore\" ]; then\n",
                    "  count=$(($(cat \"{restore_counter}\" 2>/dev/null || echo 0) + 1))\n",
                    "  printf '%s\\n' \"$count\" > \"{restore_counter}\"\n",
                    "  if [ \"$count\" -le {fail_restore_until} ]; then echo 'NuGet server returned 403 Forbidden' >&2; exit 1; fi\n",
                    "  exit 0\n",
                    "fi\n",
                    "if [ \"$1\" = \"build\" ]; then\n",
                    "  count=$(($(cat \"{build_counter}\" 2>/dev/null || echo 0) + 1))\n",
                    "  printf '%s\\n' \"$count\" > \"{build_counter}\"\n",
                    "  has_no_restore=0; out_dir=\"\"\n",
                    "  while [ \"$#\" -gt 0 ]; do\n",
                    "    case \"$1\" in --no-restore) has_no_restore=1; shift ;; -o) out_dir=\"$2\"; shift 2 ;; *) shift ;; esac\n",
                    "  done\n",
                    "  [ \"$has_no_restore\" -eq 1 ] || exit 2\n",
                    "  if [ \"{fail_build}\" = \"true\" ]; then echo 'CS1002 syntax error' >&2; exit 1; fi\n",
                    "  mkdir -p \"$out_dir\" && touch \"$out_dir/Oracle.dll\"\n",
                    "  exit 0\n",
                    "fi\n",
                    "printf '{{\"path\":\"src/App.cs\",\"functions\":[[2,4,0]],\"imports\":[]}}\\n'\n",
                ),
                restore_counter = restore_counter.display(),
                build_counter = build_counter.display(),
                fail_restore_until = fail_restore_until,
                fail_build = fail_build,
            ),
        );
    }

    fn write_fake_git(
        bin_dir: &Path,
        real_git: &str,
        remote_url: &str,
        local_url: &str,
        counter: &Path,
        fail_until: u32,
    ) {
        write_executable(
            bin_dir,
            "git",
            &format!(
                concat!(
                    "#!/usr/bin/env bash\n",
                    "set -euo pipefail\n",
                    "is_remote_fetch=0; rewritten=()\n",
                    "for arg in \"$@\"; do\n",
                    "  if [ \"$arg\" = \"{remote_url}\" ]; then is_remote_fetch=1; rewritten+=(\"{local_url}\"); else rewritten+=(\"$arg\"); fi\n",
                    "done\n",
                    "if [ \"$is_remote_fetch\" -eq 1 ]; then\n",
                    "  count=$(($(cat \"{counter}\" 2>/dev/null || echo 0) + 1))\n",
                    "  printf '%s\\n' \"$count\" > \"{counter}\"\n",
                    "  if [ \"$count\" -le {fail_until} ]; then\n",
                    "    echo 'fatal: unable to access {remote_url}: The requested URL returned error: 403' >&2\n",
                    "    exit 128\n",
                    "  fi\n",
                    "  exec \"{real_git}\" \"${{rewritten[@]}}\"\n",
                    "fi\n",
                    "exec \"{real_git}\" \"$@\"\n",
                ),
                remote_url = remote_url,
                local_url = local_url,
                counter = counter.display(),
                fail_until = fail_until,
                real_git = real_git,
            ),
        );
    }

    const STUB_CODEINT: &str = concat!(
        "#!/bin/sh\n",
        "if [ \"$1\" = \"--version\" ]; then echo 'codeint 0.16.0'; exit 0; fi\n",
        "echo '{\"source_sets\":{\"production\":{\"source_lines\":2500}},\"skipped\":[]}'\n",
    );

    fn run_retry_script(
        work: &Path,
        fail_until: u32,
        wait_seconds: &str,
        label: &str,
    ) -> (Output, u32, Duration) {
        let counter = work.join("attempts.txt");
        let target = write_executable(
            work,
            "download-target.sh",
            &format!(
                concat!(
                    "#!/usr/bin/env bash\n",
                    "set -euo pipefail\n",
                    "count=$(($(cat \"{counter}\" 2>/dev/null || echo 0) + 1))\n",
                    "printf '%s\\n' \"$count\" > \"{counter}\"\n",
                    "if [ \"$count\" -le {fail_until} ]; then echo 'HTTP 403 Forbidden' >&2; exit 22; fi\n",
                    "echo 'downloaded ok'\n",
                ),
                counter = counter.display(),
                fail_until = fail_until,
            ),
        );
        let started = Instant::now();
        let output = Command::new("bash")
            .arg(retry_script_path())
            .args([
                "--attempts",
                "3",
                "--wait-seconds",
                wait_seconds,
                label,
                "--",
            ])
            .arg(&target)
            .output()
            .expect("run retry-download.sh");
        (output, read_count(&counter), started.elapsed())
    }

    #[test]
    fn retry_download_script_passes_when_download_fails_once_then_succeeds() {
        let work = TempDir::new().expect("work");
        let (output, attempts, elapsed) =
            run_retry_script(work.path(), 1, "0.05", "apt package lld");

        assert!(
            output.status.success(),
            "expected success after retry, got {output:?}"
        );
        assert_eq!(attempts, 2);
        assert!(
            elapsed >= Duration::from_millis(40),
            "expected a wait between attempts, took {elapsed:?}"
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("apt package lld"),
            "expected retry log to name download, got: {stderr}"
        );
    }

    #[test]
    fn retry_download_script_fails_after_limit_naming_what_could_not_be_downloaded() {
        let work = TempDir::new().expect("work");
        let (output, attempts, _) = run_retry_script(
            work.path(),
            99,
            "0.01",
            "Rust crates (cargo fetch --locked)",
        );

        assert!(
            !output.status.success(),
            "expected failure after exhausting attempts"
        );
        assert_eq!(attempts, 3);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr
                .contains("Failed to download Rust crates (cargo fetch --locked) after 3 attempts"),
            "expected error naming failed download, got: {stderr}"
        );
    }

    #[test]
    fn dart_oracle_pub_get_retries_transient_403_and_names_package_on_exhaustion() {
        let (repo, commit) = create_git_repo("lib/app.dart", "int calc() {\n  return 1;\n}\n");
        let repo_url = format!("file://{}", repo.path().display());

        for (fail_until, expected_result, expect_attempts, needle) in [
            (1, "PASS", 2, None),
            (99, "FAIL", 3, Some("Dart oracle packages")),
        ] {
            let work = TempDir::new().expect("work");
            let bin_dir = TempDir::new().expect("bin");
            let counter = work.path().join("pub-get-count.txt");
            write_fake_dart(bin_dir.path(), &counter, fail_until);
            let (output, summary) = run_eval_case(
                work.path(),
                bin_dir.path(),
                "dart",
                &repo_url,
                &commit,
                STUB_CODEINT,
                &["--require-oracles"],
            );
            assert_eq!(read_count(&counter), expect_attempts);
            assert_eval_outcome(&output, &summary, expected_result, needle);
        }
    }

    #[test]
    fn csharp_oracle_restore_retries_transient_403_and_never_retries_build_failure() {
        let (repo, commit) = create_git_repo(
            "src/App.cs",
            "class App {\n    int Calc() {\n        return 1;\n    }\n}\n",
        );
        let repo_url = format!("file://{}", repo.path().display());

        let cases = [
            (1, false, "PASS", 2, 1, None),
            (99, false, "FAIL", 3, 0, Some("C# oracle packages")),
            (0, true, "FAIL", 1, 1, None),
        ];
        for (fail_restore, fail_build, expected_result, restores, builds, needle) in cases {
            let work = TempDir::new().expect("work");
            let bin_dir = TempDir::new().expect("bin");
            let restore_counter = work.path().join("restore-count.txt");
            let build_counter = work.path().join("build-count.txt");
            write_fake_dotnet(
                bin_dir.path(),
                &restore_counter,
                &build_counter,
                fail_restore,
                fail_build,
            );
            let (output, summary) = run_eval_case(
                work.path(),
                bin_dir.path(),
                "csharp",
                &repo_url,
                &commit,
                STUB_CODEINT,
                &["--require-oracles"],
            );
            assert_eq!(read_count(&restore_counter), restores);
            assert_eq!(read_count(&build_counter), builds);
            assert_eval_outcome(&output, &summary, expected_result, needle);
        }
    }

    #[test]
    fn remote_repository_fetch_retries_transient_403_and_names_repository_on_exhaustion() {
        let (repo, commit) = create_git_repo("src/a.sql", "SELECT 1;\n");
        let real_git = resolve_tool("git");
        let remote_url = "https://example.invalid/owner/repo.git";
        let local_url = format!("file://{}", repo.path().display());

        for (fail_until, expected_result, expect_attempts, needle) in [
            (1, "not checked", 2, None),
            (99, "FAIL", 3, Some(remote_url)),
        ] {
            let work = TempDir::new().expect("work");
            let bin_dir = TempDir::new().expect("bin");
            let counter = work.path().join("fetch-count.txt");
            write_fake_git(
                bin_dir.path(),
                &real_git,
                remote_url,
                &local_url,
                &counter,
                fail_until,
            );
            let (output, summary) = run_eval_case(
                work.path(),
                bin_dir.path(),
                "sql",
                remote_url,
                &commit,
                STUB_CODEINT,
                &[],
            );
            assert_eq!(read_count(&counter), expect_attempts);
            assert_eval_outcome(&output, &summary, expected_result, needle);
        }
    }

    #[test]
    fn failed_oracle_comparison_is_never_retried() {
        let (repo, commit) = create_git_repo("src/app.py", "def calc():\n    return 1\n");
        let work = TempDir::new().expect("work");
        let bin_dir = TempDir::new().expect("bin");
        let oracle_counter = work.path().join("oracle-count.txt");
        let check_counter = work.path().join("check-count.txt");
        let stub_oracle = write_executable(
            work.path(),
            "mismatch-oracle.sh",
            &format!(
                concat!(
                    "#!/usr/bin/env bash\n",
                    "set -euo pipefail\n",
                    "count=$(($(cat \"{counter}\" 2>/dev/null || echo 0) + 1))\n",
                    "printf '%s\\n' \"$count\" > \"{counter}\"\n",
                    "printf '{{\"path\":\"src/app.py\",\"functions\":[[1,2,99]],\"imports\":[\"missing_mod\"]}}\\n'\n",
                ),
                counter = oracle_counter.display(),
            ),
        );
        let counting_codeint = format!(
            concat!(
                "#!/usr/bin/env bash\n",
                "set -euo pipefail\n",
                "if [ \"$1\" = \"--version\" ]; then echo 'codeint 0.16.0'; exit 0; fi\n",
                "count=$(($(cat \"{counter}\" 2>/dev/null || echo 0) + 1))\n",
                "printf '%s\\n' \"$count\" > \"{counter}\"\n",
                "echo '{{\"source_sets\":{{\"production\":{{\"source_lines\":2500}}}},\"skipped\":[]}}'\n",
            ),
            counter = check_counter.display(),
        );
        let oracle_arg = format!("python={}", stub_oracle.display());
        let repo_url = format!("file://{}", repo.path().display());

        let (output, summary) = run_eval_case(
            work.path(),
            bin_dir.path(),
            "python",
            &repo_url,
            &commit,
            &counting_codeint,
            &["--require-oracles", "--oracle", &oracle_arg],
        );

        assert_eval_outcome(&output, &summary, "FAIL", None);
        assert_eq!(
            read_count(&oracle_counter),
            1,
            "failed comparison must never retry the oracle"
        );
        assert_eq!(
            read_count(&check_counter),
            1,
            "failed comparison must never retry codeint check"
        );
    }
}

mod workflow_retries {
    use std::path::{Path, PathBuf};

    fn workspace_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("eval crate lives in workspace root")
            .to_path_buf()
    }

    #[test]
    fn corpus_eval_workflow_retries_every_download_and_never_retries_comparisons() {
        let root = workspace_root();
        let workflow = std::fs::read_to_string(root.join(".github/workflows/corpus-eval.yml"))
            .expect("read .github/workflows/corpus-eval.yml");
        let runtime_action =
            std::fs::read_to_string(root.join(".github/actions/setup-eval-runtime/action.yml"))
                .expect("read .github/actions/setup-eval-runtime/action.yml");

        for bare_setup in [
            "actions/setup-python@",
            "actions/setup-go@",
            "shivammathur/setup-php@",
            "dart-lang/setup-dart@",
            "actions/setup-dotnet@",
        ] {
            assert!(
                !workflow.contains(bare_setup),
                "corpus-eval.yml must delegate {bare_setup} through ./.github/actions/setup-eval-runtime"
            );
            assert_eq!(
                runtime_action.matches(bare_setup).count(),
                3,
                "setup-eval-runtime/action.yml must attempt {bare_setup} 3 times"
            );
            let attempts: Vec<&str> = runtime_action
                .split(bare_setup)
                .skip(1)
                .filter_map(|rest| rest.split("\n    - ").next())
                .map(str::trim_end)
                .collect();
            assert!(
                attempts.iter().all(|attempt| *attempt == attempts[0]),
                "every attempt of {bare_setup} must install the same runtime: {attempts:?}"
            );
        }

        for expected in [
            "uses: ./.github/actions/setup-eval-runtime",
            "scripts/retry-download.sh \"apt package lld\"",
            "scripts/retry-download.sh \"Rust toolchain\" -- rustup toolchain install --no-self-update",
            "scripts/retry-download.sh \"Rust crates (cargo fetch --locked)\" -- cargo fetch --locked",
            "cargo build --release --locked --offline --bin codeint --bin codeint-eval",
            "scripts/retry-download.sh \"apt package time\"",
            "scripts/retry-download.sh",
            ".github/actions/setup-eval-runtime",
            "Failed to download the codeint repository history for change detection after 3 attempts",
            "Failed to download the codeint repository checkout after 3 attempts",
            "Failed to download the codeint repository sparse checkout after 3 attempts",
            "Failed to download the corpus-eval-binaries artifact after 3 attempts",
        ] {
            assert!(
                workflow.contains(expected),
                "corpus-eval.yml missing `{expected}`"
            );
        }

        assert!(
            workflow.find("rustup toolchain install")
                < workflow.find("./.github/actions/rust-cache"),
            "the Rust cache step runs rustc, so the toolchain download must come first"
        );
        assert!(
            workflow.matches("actions/checkout@").count() == 9,
            "all three checkout steps in corpus-eval.yml must attempt 3 times"
        );
        assert!(
            workflow.matches("actions/download-artifact@").count() == 3,
            "download-artifact in corpus-eval.yml must attempt 3 times"
        );

        let evaluate_step = workflow
            .split("- name: Evaluate the pinned repositories")
            .nth(1)
            .and_then(|rest| rest.split("- name: Report the evaluation").next())
            .expect("Evaluate the pinned repositories step");
        assert!(
            !evaluate_step.contains("retry-download.sh")
                && !evaluate_step.contains("continue-on-error"),
            "Evaluate the pinned repositories step must never retry a failed comparison:\n{evaluate_step}"
        );

        for runtime_error in [
            "Failed to download Python 3.12 runtime after 3 attempts",
            "Failed to download Go 1.24 runtime after 3 attempts",
            "Failed to download PHP 8.1 runtime after 3 attempts",
            "Failed to download Dart 3.11 runtime after 3 attempts",
            "Failed to download .NET 8.0 runtime after 3 attempts",
        ] {
            assert!(
                runtime_action.contains(runtime_error),
                "setup-eval-runtime/action.yml missing failure message `{runtime_error}`"
            );
        }
        assert!(
            runtime_action.contains("continue-on-error: true") && runtime_action.contains("sleep "),
            "setup-eval-runtime/action.yml must wait between bounded retries"
        );
    }
}
