use crate::workspace_root;

fn workflow_text() -> String {
    std::fs::read_to_string(workspace_root().join(".github/workflows/corpus-eval.yml"))
        .expect("read .github/workflows/corpus-eval.yml")
}

fn extract_section<'a>(text: &'a str, start_marker: &str, end_prefix: &str) -> &'a str {
    let start = text
        .find(start_marker)
        .unwrap_or_else(|| panic!("missing section marker `{start_marker}`"));
    let rest = &text[start..];
    let after_marker = start_marker.len();
    let end = rest[after_marker..]
        .find(end_prefix)
        .map_or(rest.len(), |idx| after_marker + idx);
    &rest[..end]
}

fn extract_indented_run_block(job_section: &str, step_name: &str) -> String {
    let step_start = job_section
        .find(step_name)
        .unwrap_or_else(|| panic!("missing step `{step_name}` in:\n{job_section}"));
    let after_step = &job_section[step_start..];
    let run_marker = after_step
        .find("run: |\n")
        .unwrap_or_else(|| panic!("missing `run: |` under `{step_name}`"));
    let body = &after_step[run_marker + "run: |\n".len()..];
    let mut lines = Vec::new();
    let mut indent: Option<usize> = None;
    for line in body.lines() {
        if line.trim().is_empty() {
            lines.push("");
            continue;
        }
        let leading = line.len() - line.trim_start_matches(' ').len();
        let expected = *indent.get_or_insert(leading);
        if leading < expected {
            break;
        }
        lines.push(&line[expected..]);
    }
    lines.join("\n")
}

#[test]
fn corpus_eval_workflow_wires_pull_requests_read_only_and_single_gate_check() {
    let workflow = workflow_text();
    let on_section = extract_section(&workflow, "on:\n", "\npermissions:");
    let pull_request_section = extract_section(on_section, "  pull_request:", "\n  push:");
    assert!(
        !pull_request_section.contains("paths:"),
        "pull_request trigger must not use workflow-level paths filter:\n{pull_request_section}"
    );
    assert!(
        !pull_request_section.contains("paths-ignore:"),
        "pull_request trigger must not use workflow-level paths-ignore filter:\n{pull_request_section}"
    );
    assert!(
        on_section.contains("  push:\n    branches: [main]"),
        "push on main trigger must stay:\n{on_section}"
    );
    assert!(
        on_section.contains("  schedule:\n    - cron: '17 3 * * 1'"),
        "weekly schedule trigger must stay:\n{on_section}"
    );
    assert!(
        on_section.contains("  workflow_dispatch:"),
        "workflow_dispatch trigger must stay:\n{on_section}"
    );

    assert!(
        !workflow.contains("pull_request_target"),
        "corpus-eval.yml must never use pull_request_target"
    );
    assert!(
        !workflow.contains("secrets."),
        "corpus-eval.yml must need no secrets so fork pull requests run safely"
    );
    assert!(
        !workflow.contains(": write"),
        "corpus-eval.yml must grant no write permissions"
    );
    assert!(
        workflow.contains("permissions:\n  contents: read"),
        "corpus-eval.yml must keep read-only contents permission"
    );

    let checkout_count = workflow.matches("actions/checkout@").count();
    let no_persist_count = workflow.matches("persist-credentials: false").count();
    assert_eq!(
        checkout_count, no_persist_count,
        "every actions/checkout step must set persist-credentials: false"
    );

    let changes_job = extract_section(&workflow, "  changes:\n", "\n  build:\n");
    for expected in [
        "if: github.event_name == 'pull_request'",
        "fetch-depth: 0",
        "scripts/corpus-eval-changes.sh",
    ] {
        assert!(
            changes_job.contains(expected),
            "changes job missing `{expected}`:\n{changes_job}"
        );
    }

    let build_job = extract_section(&workflow, "  build:\n", "\n  evaluate:\n");
    for expected in [
        "needs: [changes]",
        "github.event_name != 'pull_request'",
        "needs.changes.outputs.run_eval == 'true'",
    ] {
        assert!(
            build_job.contains(expected),
            "build job missing `{expected}`:\n{build_job}"
        );
    }

    let gate_job = extract_section(&workflow, "  corpus-eval:\n", "\n  __end__:");
    for expected in [
        "name: corpus-eval",
        "needs: [changes, build, evaluate]",
        "if: ${{ always() }}",
        "permissions: {}",
    ] {
        assert!(
            gate_job.contains(expected),
            "gathering corpus-eval job missing `{expected}`:\n{gate_job}"
        );
    }

    let how_to = std::fs::read_to_string(workspace_root().join("eval/HOW-TO.md"))
        .expect("read eval/HOW-TO.md");
    assert!(
        !how_to.contains("never runs on a pull request"),
        "eval/HOW-TO.md still claims corpus-eval never runs on a pull request"
    );
    assert!(
        how_to.contains("pull request"),
        "eval/HOW-TO.md must document pull request execution"
    );
    assert!(
        how_to.contains("`corpus-eval`"),
        "eval/HOW-TO.md must name the gathering corpus-eval check"
    );
}

#[cfg(unix)]
mod unix_checks {
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output};

    use tempfile::TempDir;

    use super::{extract_indented_run_block, extract_section, workflow_text, workspace_root};

    fn classifier_script() -> PathBuf {
        workspace_root().join("scripts/corpus-eval-changes.sh")
    }

    fn run_git(repo: &Path, args: &[&str]) {
        let output = Command::new("git")
            .args([
                "-c",
                "user.name=EvalTest",
                "-c",
                "user.email=eval@example.invalid",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .current_dir(repo)
            .output()
            .expect("spawn git");
        assert!(
            output.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn init_base_repo() -> TempDir {
        let dir = TempDir::new().expect("temp repo");
        let seed_files = [
            ("README.md", "seed\n"),
            ("plugins/languages/python/src/lib.rs", "fn seed() {}\n"),
            ("eval/oracles/python/oracle.py", "pass\n"),
        ];
        for (rel, body) in seed_files {
            let full = dir.path().join(rel);
            std::fs::create_dir_all(full.parent().expect("parent")).expect("mkdir");
            std::fs::write(&full, body).expect("write seed");
        }
        run_git(dir.path(), &["init", "--quiet", "--initial-branch=main"]);
        run_git(dir.path(), &["add", "."]);
        run_git(dir.path(), &["commit", "--quiet", "-m", "base"]);
        dir
    }

    fn run_classifier(repo: &Path, base: &str) -> (Output, String) {
        let out_file = repo.join(".github-output-test");
        let _ = std::fs::remove_file(&out_file);
        let output = Command::new("bash")
            .arg(classifier_script())
            .args(["--base", base, "--github-output"])
            .arg(&out_file)
            .current_dir(repo)
            .output()
            .expect("run corpus-eval-changes.sh");
        let written = std::fs::read_to_string(&out_file).unwrap_or_default();
        let _ = std::fs::remove_file(&out_file);
        (output, written)
    }

    fn classify_pr_writes(paths: &[&str]) -> bool {
        let repo = init_base_repo();
        run_git(repo.path(), &["switch", "--quiet", "-c", "pr-change"]);
        for rel in paths {
            let full = repo.path().join(rel);
            if let Some(parent) = full.parent() {
                std::fs::create_dir_all(parent).expect("mkdir");
            }
            std::fs::write(&full, "changed\n").expect("write changed file");
        }
        run_git(repo.path(), &["add", "."]);
        run_git(repo.path(), &["commit", "--quiet", "-m", "pr change"]);
        let (output, written) = run_classifier(repo.path(), "main");
        assert!(
            output.status.success(),
            "classifier failed for {paths:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        match written.trim() {
            "run_eval=true" => true,
            "run_eval=false" => false,
            other => panic!("unexpected GITHUB_OUTPUT for {paths:?}: {other:?}"),
        }
    }

    #[test]
    fn pull_request_change_classifier_triggers_on_every_relevant_category() {
        let relevant_paths = [
            "plugins/languages/python/src/lib.rs",
            "plugins/languages/ruby/src/lib.rs",
            "plugins/languages/python/src/my file.rs",
            "crates/model/src/lib.rs",
            "crates/plugin-host/src/lib.rs",
            "crates/config/src/lib.rs",
            "crates/cli/src/main.rs",
            "crates/git/src/lib.rs",
            "crates/metrics/src/lib.rs",
            "crates/report/src/lib.rs",
            "wit/language.wit",
            "eval/Cargo.toml",
            "eval/src/oracle.rs",
            "Cargo.toml",
            "Cargo.lock",
            "rust-toolchain.toml",
            "rust-toolchain",
            "eval/build.rs",
            ".cargo/config.toml",
            "eval/corpus.json",
            "eval/oracles/python/oracle.py",
            "eval/oracles/rust/src/main.rs",
            ".github/workflows/corpus-eval.yml",
            ".github/actions/setup-eval-runtime/action.yml",
            ".github/actions/rust-cache/action.yml",
            "scripts/retry-download.sh",
            "scripts/corpus-eval-changes.sh",
        ];
        for path in relevant_paths {
            assert!(
                classify_pr_writes(&[path]),
                "expected run_eval=true for `{path}`"
            );
        }
        assert!(
            classify_pr_writes(&["README.md", "eval/corpus.json"]),
            "expected run_eval=true when a relevant file changes alongside a doc"
        );

        let delete_repo = init_base_repo();
        run_git(
            delete_repo.path(),
            &["switch", "--quiet", "-c", "pr-delete"],
        );
        run_git(
            delete_repo.path(),
            &["rm", "--quiet", "eval/oracles/python/oracle.py"],
        );
        run_git(
            delete_repo.path(),
            &["commit", "--quiet", "-m", "delete oracle"],
        );
        let (output, written) = run_classifier(delete_repo.path(), "main");
        assert!(output.status.success());
        assert_eq!(written.trim(), "run_eval=true");

        let rename_repo = init_base_repo();
        run_git(
            rename_repo.path(),
            &["switch", "--quiet", "-c", "pr-rename"],
        );
        std::fs::create_dir_all(rename_repo.path().join("docs")).expect("mkdir docs");
        run_git(
            rename_repo.path(),
            &["mv", "plugins/languages/python/src/lib.rs", "docs/moved.md"],
        );
        run_git(
            rename_repo.path(),
            &["commit", "--quiet", "-m", "rename plugin"],
        );
        let (output, written) = run_classifier(rename_repo.path(), "main");
        assert!(output.status.success());
        assert_eq!(written.trim(), "run_eval=true");
    }

    #[test]
    fn pull_request_change_classifier_skips_unrelated_changes_and_fails_on_missing_base() {
        let unrelated_paths = [
            "README.md",
            "LICENSE",
            "llms.txt",
            "GLOSSARY.md",
            "docs/evaluation.md",
            "docs/guide/go.md",
            "eval/HOW-TO.md",
            "eval/panels.json",
            "eval/panel-selection.json",
            "eval/mssql.json",
            "eval/tests/integration/corpus.rs",
            "plugins/languages/python/HOW-TO.md",
            "crates/model/HOW-TO.md",
            "crates/plugin-sdk/src/lib.rs",
            "crates/cli/tests/fixtures/sample.txt",
            "crates/plugin-host/tests/integration/load.rs",
            "plugins/languages/python/tests/integration/conformance.rs",
            "xtask/src/main.rs",
            "npm/codeint/index.js",
            "sdks/dart/lib/codeint.dart",
            ".github/workflows/ci.yml",
            "scripts/publish-crates.sh",
            "checks.toml",
            "package.json",
        ];
        for path in unrelated_paths {
            assert!(
                !classify_pr_writes(&[path]),
                "expected run_eval=false for `{path}`"
            );
        }

        let repo = init_base_repo();
        let (output, _) = run_classifier(repo.path(), "refs/heads/does-not-exist");
        assert!(
            !output.status.success(),
            "missing base ref must fail instead of silently skipping"
        );
    }

    #[test]
    fn corpus_eval_gate_script_enforces_skip_pass_failure_and_cancellation() {
        let workflow = workflow_text();
        let gate_job = extract_section(&workflow, "  corpus-eval:\n", "\n  __end__:");
        let script = extract_indented_run_block(gate_job, "- name: Require corpus-eval status");

        let cases = [
            (
                "pull_request",
                "success",
                "false",
                "skipped",
                "skipped",
                true,
            ),
            (
                "pull_request",
                "success",
                "true",
                "success",
                "success",
                true,
            ),
            (
                "pull_request",
                "success",
                "true",
                "success",
                "failure",
                false,
            ),
            (
                "pull_request",
                "success",
                "true",
                "success",
                "cancelled",
                false,
            ),
            (
                "pull_request",
                "success",
                "true",
                "success",
                "skipped",
                false,
            ),
            (
                "pull_request",
                "success",
                "true",
                "failure",
                "skipped",
                false,
            ),
            (
                "pull_request",
                "success",
                "true",
                "cancelled",
                "skipped",
                false,
            ),
            ("pull_request", "failure", "", "skipped", "skipped", false),
            ("pull_request", "cancelled", "", "skipped", "skipped", false),
            ("pull_request", "success", "", "skipped", "skipped", false),
            (
                "pull_request",
                "success",
                "false",
                "failure",
                "skipped",
                false,
            ),
            ("push", "skipped", "", "success", "success", true),
            ("schedule", "skipped", "", "success", "success", true),
            (
                "workflow_dispatch",
                "skipped",
                "",
                "success",
                "success",
                true,
            ),
            ("push", "skipped", "", "success", "failure", false),
            ("schedule", "skipped", "", "success", "cancelled", false),
            ("push", "skipped", "", "failure", "skipped", false),
        ];

        for (event, changes, run_eval, build, evaluate, expect_pass) in cases {
            let output = Command::new("bash")
                .args(["-c", &script])
                .env("EVENT", event)
                .env("CHANGES_RESULT", changes)
                .env("RUN_EVAL", run_eval)
                .env("BUILD_RESULT", build)
                .env("EVALUATE_RESULT", evaluate)
                .output()
                .expect("run corpus-eval gate script");
            assert_eq!(
                output.status.success(),
                expect_pass,
                "case ({event}, changes={changes}, run_eval={run_eval}, build={build}, evaluate={evaluate}) stdout={} stderr={}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }
}
