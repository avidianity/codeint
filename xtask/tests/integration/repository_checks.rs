use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

const CHECKS_TOML: &str = include_str!("../../../checks.toml");
const MARKDOWNLINT_CONFIG: &str = include_str!("../../../.markdownlint-cli2.jsonc");
static NEXT_REPOSITORY: AtomicUsize = AtomicUsize::new(0);

struct Repository {
    path: PathBuf,
}

impl Repository {
    fn new() -> Repository {
        let unique = NEXT_REPOSITORY.fetch_add(1, Ordering::SeqCst);
        let path =
            std::env::temp_dir().join(format!("xtask-check-{}-{unique}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create the temporary repository folder");
        let repository = Repository { path };
        repository.git(&["init", "--quiet", "--initial-branch", "main"]);
        repository.write("checks.toml", CHECKS_TOML);
        repository.commit_all("chore: start");
        repository
    }

    fn write(&self, relative: &str, text: &str) {
        let full = self.path.join(relative);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).expect("create the parent folder");
        }
        fs::write(full, text).expect("write the file");
    }

    fn git(&self, args: &[&str]) -> String {
        let output = Command::new("git")
            .args([
                "-c",
                "user.name=Check",
                "-c",
                "user.email=check@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "tag.gpgsign=false",
            ])
            .args(args)
            .current_dir(&self.path)
            .output()
            .expect("run git");
        assert!(
            output.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    fn commit_all(&self, message: &str) {
        self.git(&["add", "--all"]);
        self.git(&["commit", "--quiet", "--allow-empty", "--message", message]);
    }

    fn branch(&self, name: &str) {
        self.git(&["checkout", "--quiet", "-b", name]);
    }

    fn xtask(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_xtask"))
            .args(args)
            .current_dir(&self.path)
            .output()
            .expect("run xtask")
    }
}

impl Drop for Repository {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn assert_fails_with(output: &Output, expected: &str) {
    assert_eq!(
        output.status.code(),
        Some(1),
        "stdout: {}\nstderr: {}",
        stdout(output),
        stderr(output)
    );
    assert!(
        stderr(output).contains(expected),
        "stderr lacks {expected:?}: {}",
        stderr(output)
    );
}

fn assert_passes(output: &Output) {
    assert_eq!(
        output.status.code(),
        Some(0),
        "stdout: {}\nstderr: {}",
        stdout(output),
        stderr(output)
    );
}

#[cfg(unix)]
fn install_fake_budget_gh(repository: &Repository) {
    use std::os::unix::fs::PermissionsExt;

    repository.write("gh", include_str!("../fixtures/budget-gh.sh"));
    fs::set_permissions(
        repository.path.join("gh"),
        fs::Permissions::from_mode(0o700),
    )
    .expect("make fake gh executable");
}

#[cfg(unix)]
fn run_budget_report(repository: &Repository, env: &[(&str, &str)]) -> Output {
    let mut command = Command::new("sh");
    command
        .args([
            "-c",
            "PATH=\"$PWD:$PATH\" exec \"$@\"",
            "budget-test",
            env!("CARGO_BIN_EXE_xtask"),
            "feedback-budget",
            "--loop",
            "ci-gate",
            "--seconds",
            "527",
            "--report",
        ])
        .current_dir(&repository.path);
    for (key, value) in env {
        command.env(key, value);
    }
    command.output().expect("run Feedback budget report")
}

#[cfg(unix)]
#[test]
fn concurrent_pull_requests_file_one_budget_issue_per_loop() {
    use std::sync::{Barrier, Mutex};

    let repository = Repository::new();
    let workflow = include_str!("../../../.github/workflows/ci.yml");
    let shared_group = workflow
        .split_once("\n  budget-report:\n")
        .is_some_and(|(_, jobs)| {
            jobs.lines()
                .take_while(|line| line.is_empty() || line.starts_with("    "))
                .collect::<Vec<_>>()
                .windows(3)
                .any(|lines| {
                    lines
                        == [
                            "    concurrency:",
                            "      group: feedback-budget-${{ matrix.loop }}",
                            "      cancel-in-progress: false",
                        ]
                })
        });
    install_fake_budget_gh(&repository);

    let job_lock = Mutex::new(());
    let start = Barrier::new(2);
    std::thread::scope(|scope| {
        for filer in ["first", "second"] {
            let repository = &repository;
            let job_lock = &job_lock;
            let start = &start;
            scope.spawn(move || {
                start.wait();
                let _job = shared_group.then(|| job_lock.lock().expect("acquire job group"));
                let serialized = if shared_group { "yes" } else { "no" };
                let output =
                    run_budget_report(repository, &[("FILER", filer), ("SERIALIZED", serialized)]);
                assert_passes(&output);
            });
        }
    });

    let actions = fs::read_to_string(repository.path.join("actions")).expect("read issue changes");
    assert_eq!(
        actions.lines().filter(|action| *action == "create").count(),
        1
    );
    assert_eq!(actions, "create\ncomment 683\n");
}

#[cfg(unix)]
#[test]
fn report_reuses_an_open_issue_when_the_budget_label_filter_lags() {
    let repository = Repository::new();
    install_fake_budget_gh(&repository);
    repository.write("issue", "");

    let output = run_budget_report(&repository, &[("LABEL_FILTER_LAG", "yes")]);
    assert_passes(&output);

    let actions = fs::read_to_string(repository.path.join("actions")).expect("read issue changes");
    assert_eq!(actions, "comment 683\n");
}

#[cfg(unix)]
fn budget_report_actions(labelled_issues: &str, open_issues: &str) -> String {
    let repository = Repository::new();
    install_fake_budget_gh(&repository);
    repository.write("labelled-issues.json", labelled_issues);
    repository.write("open-issues.json", open_issues);

    let output = run_budget_report(&repository, &[]);
    assert_passes(&output);

    fs::read_to_string(repository.path.join("actions")).expect("read issue changes")
}

#[cfg(unix)]
#[test]
fn report_does_not_hijack_unlabelled_open_issue_with_matching_title() {
    let actions = budget_report_actions(
        "[[]]",
        r#"[[{"title":"Feedback budget: CI gate","number":701,"labels":[],"body":"CI gate is slow on local runs."}]]"#,
    );
    assert_eq!(actions, "create\n");
}

#[cfg(unix)]
#[test]
fn report_does_not_hijack_unlabelled_bug_quoting_budget_marker_in_code_fence() {
    let actions = budget_report_actions(
        "[[]]",
        r#"[[{"title":"Bug: budget dedupe quotes marker","number":702,"labels":[],"body":"Seen in logs:\n\n```html\n<!-- codeint-feedback-budget:ci-gate -->\n```\n"},{"title":"Feedback budget: CI gate","number":703,"labels":[],"body":"Quoted:\n\n```html\n<!-- codeint-feedback-budget:ci-gate -->\n```\n"}]]"#,
    );
    assert_eq!(actions, "create\n");
}

#[cfg(unix)]
#[test]
fn report_reuses_lagged_budget_labelled_issue_with_omitted_pull_request() {
    let actions = budget_report_actions(
        "[[]]",
        r#"[[{"title":"Feedback budget: CI gate","number":704,"pull_request":{},"labels":[{"name":"budget"}],"body":"<!-- codeint-feedback-budget:ci-gate -->"},{"title":"Renamed CI gate budget","number":705,"labels":[{"name":"budget"}],"body":"Details\n\n<!-- codeint-feedback-budget:ci-gate -->"}]]"#,
    );
    assert_eq!(actions, "comment 705\n");
}

#[cfg(unix)]
#[test]
fn report_adds_budget_label_when_reusing_in_flight_unlabelled_budget_issue() {
    let actions = budget_report_actions(
        "[[]]",
        r#"[[{"title":"Feedback budget: CI gate","number":706,"labels":[],"body":"The CI gate loop took 527 seconds.\n\n<!-- codeint-feedback-budget:ci-gate -->\n"}]]"#,
    );
    assert_eq!(actions, "edit 706 --add-label budget\ncomment 706\n");
}

#[test]
fn feedback_budget_exports_only_near_budget_measurements() {
    let repository = Repository::new();
    repository.write("step-output", "");
    let check = |seconds| {
        repository.xtask(&[
            "feedback-budget",
            "--loop",
            "ci-gate",
            "--seconds",
            seconds,
            "--github-output",
            "step-output",
        ])
    };
    let read_output =
        || fs::read_to_string(repository.path.join("step-output")).expect("read step output");
    assert_passes(&check("479"));
    assert!(read_output().is_empty());
    assert_fails_with(&check("601"), "CI gate took 601 seconds");
    assert!(read_output().is_empty());
    assert_passes(&check("527.5"));
    assert_eq!(read_output(), "report_seconds=527.5\n");
}

#[test]
fn no_comments_rejects_an_added_comment_and_accepts_a_rename() {
    let repository = Repository::new();
    repository.write("crates/a/src/lib.rs", "fn total() -> u32 {\n    1 + 2\n}\n");
    repository.commit_all("feat: add total");
    repository.branch("feature");
    repository.write(
        "crates/a/src/lib.rs",
        "fn total() -> u32 {\n    // add the numbers\n    1 + 2\n}\n",
    );
    repository.commit_all("feat: explain total");
    assert_fails_with(
        &repository.xtask(&["no-comments", "--base", "main"]),
        "crates/a/src/lib.rs:2 adds a comment",
    );
    repository.write(
        "crates/a/src/lib.rs",
        "fn sum_of_one_and_two() -> u32 {\n    1 + 2\n}\n",
    );
    repository.commit_all("refactor: rename total");
    assert_passes(&repository.xtask(&["no-comments", "--base", "main"]));
}

#[test]
fn no_comments_skips_test_fixtures_but_not_other_test_or_source_files() {
    let repository = Repository::new();
    repository.branch("feature");
    repository.write(
        "crates/lang-ts/tests/fixtures/commented.ts",
        "// a comment-only line is test input\nexport const one = 1;\n",
    );
    repository.write(
        "plugins/languages/ts/tests/fixtures/commented.ts",
        "// a plugin fixture comment is test input\nexport const pluginOne = 1;\n",
    );
    repository.git(&[
        "add",
        "crates/lang-ts/tests/fixtures/commented.ts",
        "plugins/languages/ts/tests/fixtures/commented.ts",
    ]);
    assert_passes(&repository.xtask(&["no-comments", "--staged"]));
    repository.commit_all("test: add a commented fixture");
    assert_passes(&repository.xtask(&["no-comments", "--base", "main"]));
    repository.write(
        "crates/lang-ts/tests/conformance.ts",
        "// not a fixture\nexport const two = 2;\n",
    );
    repository.commit_all("test: add a commented test file");
    assert_fails_with(
        &repository.xtask(&["no-comments", "--base", "main"]),
        "crates/lang-ts/tests/conformance.ts:1 adds a comment",
    );
    repository.git(&["rm", "-q", "crates/lang-ts/tests/conformance.ts"]);
    repository.write(
        "crates/lang-ts/src/fixtures/inline.ts",
        "// fixtures outside tests are source\nexport const three = 3;\n",
    );
    repository.commit_all("feat: add a source file named fixtures");
    assert_fails_with(
        &repository.xtask(&["no-comments", "--base", "main"]),
        "crates/lang-ts/src/fixtures/inline.ts:1 adds a comment",
    );
}

#[test]
fn no_comments_checks_staged_lines_for_the_hook() {
    let repository = Repository::new();
    repository.write("install.sh", "#!/usr/bin/env bash\necho hi\n");
    repository.git(&["add", "install.sh"]);
    assert_passes(&repository.xtask(&["no-comments", "--staged"]));
    repository.write("install.sh", "#!/usr/bin/env bash\necho hi # greet\n");
    repository.git(&["add", "install.sh"]);
    assert_fails_with(
        &repository.xtask(&["no-comments", "--staged"]),
        "install.sh:2 adds a comment",
    );
}

#[test]
fn risk_tier_raises_a_skipped_test_and_a_changed_assertion_to_tier_three() {
    let repository = Repository::new();
    repository.write(
        "crates/a/tests/flow.rs",
        "#[test]\nfn adds() {\n    assert_eq!(1 + 1, 2);\n}\n",
    );
    repository.commit_all("test: add flow");
    repository.branch("feature");
    repository.write(
        "crates/a/tests/flow.rs",
        "#[test]\n#[ignore]\nfn adds() {\n    assert_eq!(1 + 1, 3);\n}\n",
    );
    repository.commit_all("test: weaken flow");
    let output = repository.xtask(&["risk-tier", "--base", "main"]);
    assert_passes(&output);
    assert!(
        stdout(&output).starts_with("Tier 3."),
        "{}",
        stdout(&output)
    );
    assert!(stdout(&output).contains("skips a test"));
    assert!(stdout(&output).contains("removes or changes an assertion"));
}

#[test]
fn risk_tier_gives_tier_two_to_ordinary_code_and_tier_zero_to_docs() {
    let repository = Repository::new();
    repository.branch("feature");
    repository.write("README.md", "# Readme\n");
    repository.commit_all("docs: add readme");
    assert!(stdout(&repository.xtask(&["risk-tier", "--base", "main"])).starts_with("Tier 0."));
    repository.write("crates/a/src/lib.rs", "fn a() {}\n");
    repository.commit_all("feat: add a");
    assert!(stdout(&repository.xtask(&["risk-tier", "--base", "main"])).starts_with("Tier 2."));
}

#[test]
fn behavior_has_test_needs_a_test_or_a_reason() {
    let repository = Repository::new();
    repository.branch("feature");
    repository.write("crates/a/src/lib.rs", "fn a() {}\n");
    repository.commit_all("feat: add a");
    repository.write("body-empty.md", "## Summary\n\nAdds a.\n");
    repository.write(
        "body-reason.md",
        "## Fail-first test\n\nNo behavior change: rename only.\n",
    );
    assert_fails_with(
        &repository.xtask(&[
            "behavior-has-test",
            "--base",
            "main",
            "--body-file",
            "body-empty.md",
        ]),
        "changes source files but no tests",
    );
    assert_passes(&repository.xtask(&[
        "behavior-has-test",
        "--base",
        "main",
        "--body-file",
        "body-reason.md",
    ]));
    repository.write("crates/a/src/lib/tests.rs", "#[test]\nfn a() {}\n");
    repository.commit_all("test: cover a");
    assert_passes(&repository.xtask(&[
        "behavior-has-test",
        "--base",
        "main",
        "--body-file",
        "body-empty.md",
    ]));
}

#[test]
fn record_numbers_reject_a_duplicate_and_accept_a_sequence() {
    let repository = Repository::new();
    repository.write("docs/adr/0001-first.md", "# First\n");
    repository.write("docs/adr/0002-a.md", "# A\n");
    repository.write("docs/adr/0002-b.md", "# B\n");
    assert_fails_with(
        &repository.xtask(&["record-numbers"]),
        "Record number 0002 is used by docs/adr/0002-a.md and docs/adr/0002-b.md",
    );
    fs::rename(
        repository.path.join("docs/adr/0002-b.md"),
        repository.path.join("docs/adr/0003-b.md"),
    )
    .expect("rename");
    assert_passes(&repository.xtask(&["record-numbers"]));
}

#[test]
fn agent_entry_links_need_links_to_the_rules_file() {
    let repository = Repository::new();
    repository.write(".rules", "# Agent guidance\n");
    repository.write("AGENTS.md", "# Own rules\n");
    assert_fails_with(
        &repository.xtask(&["agent-entry-links"]),
        "AGENTS.md must be a link to .rules",
    );
    fs::remove_file(repository.path.join("AGENTS.md")).expect("remove");
    link(Path::new(".rules"), &repository.path.join("AGENTS.md"));
    link(Path::new(".rules"), &repository.path.join("CLAUDE.md"));
    assert_passes(&repository.xtask(&["agent-entry-links"]));
}

#[test]
fn skills_link_needs_one_folder_and_pinned_skills() {
    let repository = Repository::new();
    repository.write(".agents/skills/grilling/SKILL.md", "# grilling\n");
    repository.write(".agents/skills/correction/SKILL.md", "# correction\n");
    repository.write(".claude/skills/grilling/SKILL.md", "# copy\n");
    repository.write("skills-lock.json", "{\"version\": 2, \"skills\": {}}");
    let output = repository.xtask(&["skills-link"]);
    assert_fails_with(&output, ".claude/skills must be a link to .agents/skills");
    assert!(stderr(&output).contains("grilling is not pinned in the skills lock file"));
    fs::remove_dir_all(repository.path.join(".claude/skills")).expect("remove copy");
    link(
        Path::new("../.agents/skills"),
        &repository.path.join(".claude/skills"),
    );
    repository.write(
        "skills-lock.json",
        "{\"version\": 2, \"skills\": {\"grilling\": {}}}",
    );
    assert_passes(&repository.xtask(&["skills-link"]));
}

#[test]
fn doc_style_and_placeholders_reject_unfinished_docs() {
    let repository = Repository::new();
    repository.write(
        "docs/agents/git.md",
        "Allowed scopes: <scope list>.\nA dash \u{2014} here.\n",
    );
    repository.commit_all("docs: draft git page");
    assert_fails_with(
        &repository.xtask(&["no-placeholders"]),
        "docs/agents/git.md:1 still holds the placeholder <scope list>",
    );
    assert_fails_with(
        &repository.xtask(&["doc-style"]),
        "docs/agents/git.md:2 uses an em dash",
    );
    repository.write(
        "docs/agents/git.md",
        "Allowed scopes: see checks.toml.\nA dash - here.\n",
    );
    repository.commit_all("docs: finish git page");
    assert_passes(&repository.xtask(&["no-placeholders"]));
    assert_passes(&repository.xtask(&["doc-style"]));
}

#[test]
fn commit_message_range_rejects_attribution() {
    let repository = Repository::new();
    repository.branch("feature");
    repository.write("a.txt", "a\n");
    repository.commit_all("feat(cli): add a\n\nCo-Authored-By: Bot <bot@example.invalid>");
    assert_fails_with(
        &repository.xtask(&["commit-message", "--range", "main"]),
        "it has a co-author line",
    );
    repository.write("message.txt", "fix(cli): refuse an empty path\n");
    assert_passes(&repository.xtask(&["commit-message", "--file", "message.txt"]));
}

#[test]
fn config_access_rejects_direct_reads_outside_the_config_crate() {
    let repository = Repository::new();
    repository.write(
        "crates/cli/src/handler.rs",
        "fn token() -> String {\n    std::env::var(\"TOKEN\").unwrap_or_default()\n}\n",
    );
    repository.write(
        "crates/config/src/lib.rs",
        "fn token() -> String {\n    std::env::var(\"TOKEN\").unwrap_or_default()\n}\n",
    );
    repository.commit_all("feat: read token");
    assert_fails_with(
        &repository.xtask(&["config-access"]),
        "crates/cli/src/handler.rs:2 reads configuration directly",
    );
    let output = repository.xtask(&["config-access"]);
    assert!(!stderr(&output).contains("crates/config/src/lib.rs"));
}

#[test]
fn no_suppressions_rejects_an_allow_attribute() {
    let repository = Repository::new();
    repository.write("crates/a/src/lib.rs", "#[allow(dead_code)]\nfn a() {}\n");
    repository.commit_all("feat: add a");
    assert_fails_with(
        &repository.xtask(&["no-suppressions"]),
        "crates/a/src/lib.rs:1 suppresses allow(dead_code)",
    );
    repository.write("crates/a/src/lib.rs", "pub fn a() {}\n");
    repository.commit_all("fix: use a");
    assert_passes(&repository.xtask(&["no-suppressions"]));
}

#[test]
fn evidence_bundle_rejects_a_summary_only_body() {
    let repository = Repository::new();
    repository.write("body.md", "This change fixes the thing.\n");
    assert_fails_with(
        &repository.xtask(&["evidence-bundle", "--body-file", "body.md"]),
        "lacks the Tier section",
    );
}

fn seed_release_manifests(repository: &Repository, version: &str) {
    repository.write(
        "Cargo.toml",
        &format!(
            "[workspace]\nmembers = []\n\n[workspace.package]\nversion = \"{version}\"\nedition = \"2024\"\n"
        ),
    );
    let platforms = [
        "darwin-arm64",
        "darwin-x64",
        "linux-arm64",
        "linux-x64",
        "win32-arm64",
        "win32-x64",
    ];
    let optional_deps: Vec<String> = platforms
        .iter()
        .map(|platform| format!("    \"@avidian/codeint-{platform}\": \"{version}\""))
        .collect();
    repository.write(
        "npm/codeint/package.json",
        &format!(
            "{{\n  \"name\": \"codeint\",\n  \"version\": \"{version}\",\n  \"optionalDependencies\": {{\n{}\n  }}\n}}\n",
            optional_deps.join(",\n")
        ),
    );
    for platform in platforms {
        repository.write(
            &format!("npm/platforms/{platform}/package.json"),
            &format!(
                "{{\n  \"name\": \"@avidian/codeint-{platform}\",\n  \"version\": \"{version}\"\n}}\n"
            ),
        );
    }
    repository.write(
        "sdks/dart/pubspec.yaml",
        &format!("name: codeint\nversion: {version}\nenvironment:\n  sdk: ^3.6.0\n"),
    );
    repository.write(
        "sdks/dart/lib/src/options.dart",
        &format!("import 'enums.dart';\n\nconst String codeintVersion = '{version}';\n"),
    );
    repository.write(
        "sdks/dart/README.md",
        &format!("# codeint\n\n```yaml\ndev_dependencies:\n  codeint: ^{version}\n```\n"),
    );
}

#[test]
fn version_sync_and_prepare_release_enforce_manifest_and_tag_agreement() {
    let repository = Repository::new();
    seed_release_manifests(&repository, "0.1.0");
    repository.commit_all("chore(release): seed manifests");
    repository.git(&["tag", "v0.1.0"]);
    repository.write("README.md", "# codeint\n");
    repository.commit_all("feat(cli): add summary output");
    repository.write("NOTES.txt", "fix\n");
    repository.commit_all("fix(metrics): handle empty file");

    assert_passes(&repository.xtask(&["version-sync"]));
    assert_passes(&repository.xtask(&["version-sync", "--tag", "v0.1.0"]));
    assert_fails_with(
        &repository.xtask(&["version-sync", "--tag", "v0.2.0"]),
        "Release tag \"v0.2.0\" disagrees with manifest version \"0.1.0\"",
    );

    let dry_run = repository.xtask(&["prepare-release", "--version", "0.2.0", "--dry-run"]);
    assert_passes(&dry_run);
    assert!(stdout(&dry_run).contains("Dry run: would update version 0.1.0 -> 0.2.0"));
    assert!(stdout(&dry_run).contains("### Features"));
    assert!(stdout(&dry_run).contains("- **cli:** add summary output"));
    assert!(stdout(&dry_run).contains("### Fixes"));
    assert!(stdout(&dry_run).contains("- **metrics:** handle empty file"));
    assert!(
        fs::read_to_string(repository.path.join("Cargo.toml"))
            .unwrap()
            .contains("version = \"0.1.0\"")
    );
    assert!(!repository.path.join("CHANGELOG.md").exists());

    let apply = repository.xtask(&["prepare-release", "--version", "0.2.0"]);
    assert_passes(&apply);
    assert_passes(&repository.xtask(&["version-sync", "--tag", "v0.2.0"]));
    assert!(
        fs::read_to_string(repository.path.join("sdks/dart/pubspec.yaml"))
            .unwrap()
            .contains("version: 0.2.0")
    );
    assert!(
        fs::read_to_string(repository.path.join("sdks/dart/lib/src/options.dart"))
            .unwrap()
            .contains("const String codeintVersion = '0.2.0';")
    );
    assert!(
        fs::read_to_string(repository.path.join("sdks/dart/README.md"))
            .unwrap()
            .contains("codeint: ^0.2.0")
    );
    assert!(!repository.path.join("CHANGELOG.md").exists());
}

#[test]
fn markdownlint_skips_gitignored_markdown_and_lints_tracked_markdown() {
    let config: serde_json::Value =
        serde_json::from_str(MARKDOWNLINT_CONFIG).expect("parse .markdownlint-cli2.jsonc");
    assert_eq!(
        config.get("gitignore"),
        Some(&serde_json::Value::Bool(true))
    );

    let binary_name = if cfg!(windows) {
        "markdownlint-cli2.cmd"
    } else {
        "markdownlint-cli2"
    };
    let binary = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("node_modules/.bin")
        .join(binary_name);
    if !binary.exists() {
        return;
    }

    let repository = Repository::new();
    repository.write(".markdownlint-cli2.jsonc", MARKDOWNLINT_CONFIG);
    repository.write(".gitignore", "ignored/\n");
    repository.commit_all("chore(checks): add markdownlint config and gitignore");
    repository.write("ignored/untracked.md", "no top-level heading\n");

    let ignored_only = Command::new(&binary)
        .current_dir(&repository.path)
        .output()
        .expect("run markdownlint-cli2 on ignored file");
    assert_passes(&ignored_only);

    repository.write("tracked.md", "no top-level heading\n");
    repository.commit_all("docs: add tracked markdown without heading");

    let with_tracked = Command::new(&binary)
        .current_dir(&repository.path)
        .output()
        .expect("run markdownlint-cli2 on tracked file");
    assert_eq!(
        with_tracked.status.code(),
        Some(1),
        "stdout: {}\nstderr: {}",
        stdout(&with_tracked),
        stderr(&with_tracked)
    );
    let combined = format!("{}\n{}", stdout(&with_tracked), stderr(&with_tracked));
    assert!(
        combined.contains("tracked.md") && combined.contains("MD041"),
        "expected tracked.md MD041 failure, got:\n{combined}"
    );
    assert!(
        !combined.contains("ignored/untracked.md"),
        "expected ignored/untracked.md to be skipped, got:\n{combined}"
    );
}

#[test]
fn finding_id_lock_rejects_unbumped_finding_id_drift_and_accepts_version_bumps() {
    let snapshot_path = "crates/cli/tests/snapshots/finding-id-stability.json";
    let base_snapshot = r#"{
  "schema_version": 1,
  "suites": {
    "dart": {
      "input_hash": "0123456789abcdef",
      "metrics": {
        "duplication": {
          "metric_version": 2,
          "finding_ids": ["aaaaaaaaaaaaaaaa"]
        }
      }
    }
  }
}
"#;
    let unbumped_drift = r#"{
  "schema_version": 1,
  "suites": {
    "dart": {
      "input_hash": "0123456789abcdef",
      "metrics": {
        "duplication": {
          "metric_version": 2,
          "finding_ids": ["bbbbbbbbbbbbbbbb"]
        }
      }
    }
  }
}
"#;
    let bumped_snapshot = r#"{
  "schema_version": 1,
  "suites": {
    "dart": {
      "input_hash": "0123456789abcdef",
      "metrics": {
        "duplication": {
          "metric_version": 3,
          "finding_ids": ["bbbbbbbbbbbbbbbb"]
        }
      }
    }
  }
}
"#;
    let repository = Repository::new();
    repository.write(snapshot_path, base_snapshot);
    repository.commit_all("test(cli): seed finding id snapshot");
    repository.branch("feature");

    repository.write(snapshot_path, unbumped_drift);
    repository.git(&["add", snapshot_path]);
    assert_fails_with(
        &repository.xtask(&["finding-id-lock", "--staged"]),
        "changed Finding IDs for dart/duplication on an unchanged fixture without bumping metric_version (still 2)",
    );
    repository.commit_all("fix(lang-dart): update snapshot without bump");
    assert_fails_with(
        &repository.xtask(&["finding-id-lock", "--base", "main"]),
        "changed Finding IDs for dart/duplication on an unchanged fixture without bumping metric_version (still 2)",
    );

    repository.write(snapshot_path, bumped_snapshot);
    repository.git(&["add", snapshot_path]);
    assert_passes(&repository.xtask(&["finding-id-lock", "--staged"]));
    repository.commit_all("fix(model): bump duplication metric_version to 3");
    assert_passes(&repository.xtask(&["finding-id-lock", "--base", "main"]));

    let renamed_suite = bumped_snapshot.replace("\"dart\"", "\"dart_renamed\"");
    repository.write(snapshot_path, &renamed_suite);
    repository.git(&["add", snapshot_path]);
    assert_fails_with(
        &repository.xtask(&["finding-id-lock", "--staged"]),
        "removed suite \"dart\"",
    );

    let mutated_hash = bumped_snapshot.replace("0123456789abcdef", "fedcba9876543210");
    repository.write(snapshot_path, &mutated_hash);
    repository.git(&["add", snapshot_path]);
    assert_fails_with(
        &repository.xtask(&["finding-id-lock", "--staged"]),
        "changed input_hash of existing suite \"dart\"",
    );
}

#[cfg(unix)]
fn link(target: &Path, at: &Path) {
    std::os::unix::fs::symlink(target, at).expect("create the link");
}
