use std::path::Path;

#[test]
fn csharp_oracle_project_pins_roslyn_package_and_enables_major_roll_forward() {
    let csproj = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("oracles/csharp/Oracle.csproj"),
    )
    .expect("read Oracle.csproj");
    assert!(
        csproj.contains("<TargetFramework>net8.0</TargetFramework>"),
        "{csproj}"
    );
    assert!(
        csproj.contains("<RollForward>Major</RollForward>"),
        "{csproj}"
    );
    assert!(
        csproj.contains("Include=\"Microsoft.CodeAnalysis.CSharp\" Version=\"[5.12.0]\""),
        "{csproj}"
    );
}

#[cfg(unix)]
mod offline_contract {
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

    const APP_CS: &str = concat!(
        "global using System;\n",
        "using static System.Math;\n",
        "using Map = System.Collections.Generic.Dictionary<string, int>;\n",
        "\n",
        "namespace Demo;\n",
        "\n",
        "public class Calculator\n",
        "{\n",
        "    public int Scale { get; set; }\n",
        "\n",
        "    public int Double => Scale > 0 ? Scale * 2 : 0;\n",
        "\n",
        "    public int Compute(int x, bool extra)\n",
        "    {\n",
        "        if (x > 0 && extra)\n",
        "        {\n",
        "            return Max(x, Scale);\n",
        "        }\n",
        "        return 0;\n",
        "    }\n",
        "}\n",
    );

    const BROKEN_CS: &str = "public class Broken { void F( {\n";

    struct CSharpEvalFixture {
        _source: TempDir,
        work: TempDir,
    }

    impl CSharpEvalFixture {
        fn new(files: &[(&str, &str)]) -> Self {
            let source = TempDir::new().expect("source repository");
            git_ok(source.path(), &["init", "--quiet"]);
            for (relative, content) in files {
                let target = source.path().join(relative);
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent).expect("create parent");
                }
                std::fs::write(&target, content).expect("write csharp file");
            }
            git_ok(source.path(), &["add", "."]);
            git_ok(source.path(), &["commit", "--quiet", "-m", "init"]);
            let commit = git_ok(source.path(), &["rev-parse", "HEAD"]);

            let work = TempDir::new().expect("work folder");
            let corpus = json!({
                "measured_on": "2026-12-09",
                "repositories": [{
                    "name": "local/csharp-demo",
                    "language": "csharp",
                    "bucket": "small",
                    "url": format!("file://{}", source.path().display()),
                    "commit": commit,
                }]
            });
            std::fs::write(work.path().join("corpus.json"), corpus.to_string())
                .expect("write manifest");

            let codeint = work.path().join("codeint");
            std::fs::write(&codeint, FAKE_CODEINT).expect("write fake codeint");
            std::fs::set_permissions(&codeint, std::fs::Permissions::from_mode(0o755))
                .expect("chmod fake codeint");

            Self {
                _source: source,
                work,
            }
        }

        fn write_stub_oracle(&self, script_body: &str) -> String {
            let script = self.work.path().join("csharp-oracle.sh");
            std::fs::write(&script, script_body).expect("write stub oracle");
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
                .expect("chmod stub oracle");
            format!("csharp={}", script.display())
        }

        fn run(&self, extra: &[&str], path_override: Option<&Path>) -> (Output, Value) {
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
    }

    #[test]
    fn csharp_evaluation_with_stub_oracle_scores_exact_recall_and_precision_offline() {
        let fixture =
            CSharpEvalFixture::new(&[("src/App.cs", APP_CS), ("src/Broken.cs", BROKEN_CS)]);
        let oracle = fixture.write_stub_oracle(concat!(
            "#!/bin/sh\n",
            "test -f \"$1\" || exit 2\n",
            "printf '{\"path\":\"src/App.cs\",\"functions\":[[11,11,1],[13,20,2]],\"imports\":[\"System\",\"System.Collections.Generic.Dictionary\",\"System.Math\"]}\\n'\n",
            "printf '{\"path\":\"src/Broken.cs\",\"error\":\"unexpected end of file\"}\\n'\n",
        ));

        let (output, summary) = fixture.run(&["--oracle", &oracle, "--require-oracles"], None);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(0), "{stderr}");
        assert_eq!(summary["passed"], true);

        let recall = &summary["repositories"][0]["oracle"]["recall"];
        assert_eq!(recall["files_compared"], 1);
        assert_eq!(
            recall["functions"],
            json!({"matched": 2, "total": 2, "actual": 2})
        );
        assert_eq!(
            recall["decision_points"],
            json!({"matched": 3, "total": 3, "actual": 3})
        );
        assert_eq!(
            recall["imports"],
            json!({"matched": 3, "total": 3, "actual": 3})
        );
        assert_eq!(recall["oracle_unparsable_files"], json!(["src/Broken.cs"]));
        assert_eq!(recall["unexpected_unparsable_files"], json!([]));
    }

    #[test]
    fn csharp_evaluation_with_stub_oracle_fails_when_recall_or_precision_is_below_bar_offline() {
        let fixture = CSharpEvalFixture::new(&[("src/App.cs", APP_CS)]);
        let oracle = fixture.write_stub_oracle(concat!(
            "#!/bin/sh\n",
            "printf '{\"path\":\"src/App.cs\",\"functions\":[[11,11,1],[13,20,2],[18,19,1]],\"imports\":[\"System\",\"System.Collections.Generic.Dictionary\",\"System.Math\",\"Missing.Ns\"]}\\n'\n",
        ));

        let (output, summary) = fixture.run(&["--oracle", &oracle, "--require-oracles"], None);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{stderr}");
        assert_eq!(summary["passed"], false);
        assert_eq!(summary["repositories"][0]["passed"], false);

        let recall = &summary["repositories"][0]["oracle"]["recall"];
        assert_eq!(
            recall["functions"],
            json!({"matched": 2, "total": 3, "actual": 2})
        );
        assert_eq!(
            recall["decision_points"],
            json!({"matched": 3, "total": 4, "actual": 3})
        );
        assert_eq!(
            recall["imports"],
            json!({"matched": 3, "total": 4, "actual": 3})
        );
    }

    #[test]
    fn csharp_evaluation_with_missing_dotnet_skips_leniently_and_fails_with_require_oracles_offline()
     {
        let fixture = CSharpEvalFixture::new(&[("src/App.cs", APP_CS)]);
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
        std::os::unix::fs::symlink(git_binary, minimal_path.path().join("git")).expect("link git");

        let (lenient, lenient_summary) = fixture.run(&[], Some(minimal_path.path()));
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
                .is_some_and(|reason| reason.contains("dotnet 8.0+")),
            "{lenient_summary}"
        );

        let (strict, strict_summary) =
            fixture.run(&["--require-oracles"], Some(minimal_path.path()));
        let stderr = String::from_utf8_lossy(&strict.stderr);
        assert_eq!(strict.status.code(), Some(1), "{stderr}");
        assert!(stderr.contains("oracle skipped"), "{stderr}");
        assert_eq!(strict_summary["passed"], false);
    }
}
