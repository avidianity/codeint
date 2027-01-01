#[cfg(unix)]
pub(crate) mod unix {
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;
    use std::process::{Command, Output};

    use serde_json::{Value, json};
    use tempfile::TempDir;

    fn git_ok(repo: &Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(repo)
            .env("GIT_AUTHOR_NAME", "Eval")
            .env("GIT_AUTHOR_EMAIL", "eval@example.com")
            .env("GIT_COMMITTER_NAME", "Eval")
            .env("GIT_COMMITTER_EMAIL", "eval@example.com")
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .expect("invoke git");
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout)
            .expect("utf8 git output")
            .trim()
            .to_owned()
    }

    const FAKE_CODEINT: &str = concat!(
        "#!/bin/sh\n",
        "if [ \"$1\" = \"--version\" ]; then echo 'codeint 0.0.0'; exit 0; fi\n",
        "echo '{\"source_sets\":{\"production\":{\"source_lines\":2500,\"verbosity\":{\"findings\":[]},\"orphan_files\":{\"findings\":[]}}},\"skipped\":[]}'\n",
    );

    fn write_executable(path: &Path, body: &str) {
        std::fs::write(path, body).expect("write executable script");
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
            .expect("chmod executable script");
    }

    fn write_corpus_manifest(language: &str, work_dir: &Path, source_dir: &Path, commit: &str) {
        let entry = json!({
            "name": format!("local/{language}-demo"),
            "language": language,
            "bucket": "small",
            "url": format!("file://{}", source_dir.display()),
            "commit": commit,
        });
        let payload = json!({ "measured_on": "2027-01-01", "repositories": [entry] });
        std::fs::write(work_dir.join("corpus.json"), payload.to_string()).expect("write manifest");
    }

    pub(crate) struct OracleEvalFixture {
        language: &'static str,
        _source: TempDir,
        work: TempDir,
    }

    pub(crate) struct ExpectedRecall<'expected> {
        pub(crate) exit_code: i32,
        pub(crate) passed: bool,
        pub(crate) files_compared: Option<u64>,
        pub(crate) functions: [u64; 3],
        pub(crate) decision_points: [u64; 3],
        pub(crate) imports: [u64; 3],
        pub(crate) oracle_unparsable: &'expected [&'expected str],
        pub(crate) unexpected_unparsable: &'expected [&'expected str],
    }

    impl OracleEvalFixture {
        pub(crate) fn assert_stub_oracle_outcome(
            &self,
            script_body: &str,
            expected: &ExpectedRecall<'_>,
        ) {
            let oracle = self.write_stub_oracle(script_body);
            let (output, summary) = self.run(&["--oracle", &oracle, "--require-oracles"], None);
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert_eq!(output.status.code(), Some(expected.exit_code), "{stderr}");
            assert_eq!(summary["passed"], expected.passed);
            assert_eq!(summary["repositories"][0]["passed"], expected.passed);

            let recall = &summary["repositories"][0]["oracle"]["recall"];
            if let Some(files_compared) = expected.files_compared {
                assert_eq!(recall["files_compared"], files_compared);
            }
            for (field, counts) in [
                ("functions", expected.functions),
                ("decision_points", expected.decision_points),
                ("imports", expected.imports),
            ] {
                assert_eq!(
                    recall[field],
                    json!({"matched": counts[0], "total": counts[1], "actual": counts[2]}),
                    "{field}: {recall}"
                );
            }
            assert_eq!(
                recall["oracle_unparsable_files"],
                json!(expected.oracle_unparsable)
            );
            assert_eq!(
                recall["unexpected_unparsable_files"],
                json!(expected.unexpected_unparsable)
            );
        }

        pub(crate) fn new(language: &'static str, files: &[(&str, &str)]) -> Self {
            let source = TempDir::new().expect("source repository");
            git_ok(source.path(), &["init", "--quiet"]);
            for (relative, content) in files {
                let target = source.path().join(relative);
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent).expect("create parent");
                }
                std::fs::write(&target, content).expect("write fixture file");
            }
            git_ok(source.path(), &["add", "."]);
            git_ok(source.path(), &["commit", "--quiet", "-m", "init"]);
            let commit = git_ok(source.path(), &["rev-parse", "HEAD"]);

            let work = TempDir::new().expect("work folder");
            write_corpus_manifest(language, work.path(), source.path(), &commit);
            write_executable(&work.path().join("codeint"), FAKE_CODEINT);

            Self {
                language,
                _source: source,
                work,
            }
        }

        pub(crate) fn write_stub_oracle(&self, script_body: &str) -> String {
            let script = self
                .work
                .path()
                .join(format!("{}-oracle.sh", self.language));
            write_executable(&script, script_body);
            format!("{}={}", self.language, script.display())
        }

        pub(crate) fn run(&self, extra: &[&str], path_override: Option<&Path>) -> (Output, Value) {
            let mut command = Command::new(env!("CARGO_BIN_EXE_codeint-eval"));
            command
                .current_dir(self.work.path())
                .arg("--manifest")
                .arg(self.work.path().join("corpus.json"))
                .arg("--codeint")
                .arg(self.work.path().join("codeint"))
                .arg("--output-dir")
                .arg(self.work.path().join("out"))
                .args(["--runs", "1"])
                .args(extra);
            if let Some(path) = path_override {
                command.env("PATH", path);
            }
            let output = command.output().expect("run codeint-eval");
            let summary =
                std::fs::read_to_string(self.work.path().join("out/evaluation-summary.json"))
                    .map(|text| serde_json::from_str(&text).expect("summary JSON"))
                    .unwrap_or(Value::Null);
            (output, summary)
        }

        pub(crate) fn assert_missing_runtime_behavior(&self, expected_runtime_label: &str) {
            let minimal_path = TempDir::new().expect("minimal PATH");
            let located = Command::new("sh")
                .args(["-c", "command -v git"])
                .output()
                .expect("locate git");
            assert!(located.status.success(), "{located:?}");
            let git_binary = String::from_utf8(located.stdout)
                .expect("git path")
                .trim()
                .to_owned();
            std::os::unix::fs::symlink(git_binary, minimal_path.path().join("git"))
                .expect("link git");

            let (lenient, lenient_summary) = self.run(&[], Some(minimal_path.path()));
            assert_eq!(
                lenient.status.code(),
                Some(0),
                "{}",
                String::from_utf8_lossy(&lenient.stderr)
            );
            assert_eq!(
                lenient_summary["repositories"][0]["oracle"]["status"],
                "skipped"
            );
            assert!(
                lenient_summary["repositories"][0]["oracle"]["reason"]
                    .as_str()
                    .is_some_and(|reason| reason.contains(expected_runtime_label)),
                "{lenient_summary}"
            );

            let (strict, strict_summary) =
                self.run(&["--require-oracles"], Some(minimal_path.path()));
            let stderr = String::from_utf8_lossy(&strict.stderr);
            assert_eq!(strict.status.code(), Some(1), "{stderr}");
            assert!(stderr.contains("oracle skipped"), "{stderr}");
            assert_eq!(strict_summary["passed"], false);
        }
    }
}
