use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};
use tempfile::TempDir;

fn git(folder: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(folder)
        .output()
        .expect("run git");
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).expect("utf8")
}

fn init_repo(root: &Path, name: &str, relative: &str, body: &str) -> (std::path::PathBuf, String) {
    let folder = root.join(name);
    let target = folder.join(relative);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).expect("mkdir");
    }
    std::fs::write(target, body).expect("write");
    git(&folder, &["init", "--initial-branch=main"]);
    git(&folder, &["config", "user.name", "Test"]);
    git(&folder, &["config", "user.email", "test@example.com"]);
    git(&folder, &["add", "."]);
    git(&folder, &["commit", "-m", "initial"]);
    let commit = git(&folder, &["rev-parse", "HEAD"]).trim().to_owned();
    (folder, commit)
}

fn write_fake_codeint(folder: &Path, name: &str, report_json: &str) -> std::path::PathBuf {
    let path = folder.join(name);
    std::fs::write(&path, format!("#!/bin/sh\nprintf '%s' '{report_json}'\n"))
        .expect("write fake codeint");
    #[cfg(unix)]
    make_executable(&path);
    path
}

#[cfg(unix)]
fn make_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let mut permissions = std::fs::metadata(path).expect("meta").permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(path, permissions).expect("chmod");
}

fn run_eval(
    manifest: &Path,
    codeint: &Path,
    out: &Path,
    scratch: &Path,
    extra: &[&str],
) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_codeint-eval"))
        .args([
            "--manifest",
            manifest.to_str().expect("manifest str"),
            "--codeint",
            codeint.to_str().expect("codeint str"),
            "--output-dir",
            out.to_str().expect("out str"),
            "--scratch-root",
            scratch.to_str().expect("scratch str"),
            "--runs",
            "1",
        ])
        .args(extra)
        .output()
        .expect("run codeint-eval")
}

#[test]
fn parallel_jobs_preserves_manifest_order_and_apply_verdicts_rerenders_summary() {
    let work = TempDir::new().expect("work");
    let scratch = TempDir::new().expect("scratch");
    let (r1, c1) = init_repo(work.path(), "r1", "src/a.sql", "SELECT 1;\n");
    let (r2, c2) = init_repo(work.path(), "r2", "src/a.sql", "SELECT 2;\n");
    let (r3, c3) = init_repo(work.path(), "r3", "src/a.sql", "SELECT 3;\n");
    let manifest = work.path().join("manifest.json");
    let body = json!({
        "measured_on": "2026-11-26",
        "repositories": [
            {"name": "local/one", "language": "sql", "bucket": "small", "url": format!("file://{}", r1.display()), "commit": c1},
            {"name": "local/two", "language": "sql", "bucket": "small", "url": format!("file://{}", r2.display()), "commit": c2},
            {"name": "local/three", "language": "sql", "bucket": "small", "url": format!("file://{}", r3.display()), "commit": c3}
        ]
    });
    std::fs::write(&manifest, body.to_string()).expect("manifest");
    let fake_codeint = write_fake_codeint(
        work.path(),
        "fake-codeint.sh",
        r#"{"source_sets":{"production":{"source_lines":3000,"verbosity":{"findings":[]},"orphan_files":{"findings":[]}}}}"#,
    );
    let first_out = work.path().join("out1");

    let run = run_eval(
        &manifest,
        &fake_codeint,
        &first_out,
        scratch.path(),
        &["--jobs", "3"],
    );
    assert!(run.status.success(), "{run:?}");

    let summary_path = first_out.join("evaluation-summary.json");
    let summary: Value =
        serde_json::from_str(&std::fs::read_to_string(&summary_path).expect("summary"))
            .expect("json");
    let names: Vec<&str> = summary["repositories"]
        .as_array()
        .expect("repos")
        .iter()
        .filter_map(|item| item["name"].as_str())
        .collect();
    assert_eq!(names, ["local/one", "local/two", "local/three"]);
    assert!(summary["audit_review"].is_null());

    let sampled_item = summary["audit"][0]["items"][0]
        .as_str()
        .expect("sampled source set item");
    let verdicts_path = work.path().join("verdicts.json");
    let verdicts = json!({
        "reviewer": "agent",
        "verdicts": [{
            "category": "source_sets",
            "item": sampled_item,
            "verdict": "correct",
            "note": "matches source set"
        }]
    });
    std::fs::write(&verdicts_path, verdicts.to_string()).expect("verdicts");
    let second_out = work.path().join("out2");

    let rerender = Command::new(env!("CARGO_BIN_EXE_codeint-eval"))
        .args([
            "--apply-verdicts-to",
            summary_path.to_str().expect("summary str"),
            "--audit-verdicts",
            verdicts_path.to_str().expect("verdicts str"),
            "--output-dir",
            second_out.to_str().expect("out2 str"),
        ])
        .output()
        .expect("rerender codeint-eval");
    assert!(rerender.status.success(), "{rerender:?}");

    let updated: Value = serde_json::from_str(
        &std::fs::read_to_string(second_out.join("evaluation-summary.json")).expect("updated"),
    )
    .expect("json");
    assert_eq!(updated["audit_review"]["reviewer"], "agent");
    assert_eq!(updated["audit_review"]["categories"][0]["reviewed"], 1);
    let markdown = std::fs::read_to_string(second_out.join("evaluation.md")).expect("markdown");
    assert!(markdown.contains("agent-reviewed"), "{markdown}");
}

fn run_single_repo_eval(
    repo_dir: &str,
    relative_file: &str,
    file_body: &str,
    entry_name: &str,
    language: &str,
    fake_report: &str,
    expected_code: i32,
) -> (Value, String) {
    let work = TempDir::new().expect("work");
    let scratch = TempDir::new().expect("scratch");
    let (folder, commit) = init_repo(work.path(), repo_dir, relative_file, file_body);
    let fake_codeint = write_fake_codeint(work.path(), "fake-codeint.sh", fake_report);
    let manifest = work.path().join("manifest.json");
    let body = json!({
        "measured_on": "2026-11-27",
        "repositories": [{
            "name": entry_name,
            "language": language,
            "bucket": "small",
            "url": format!("file://{}", folder.display()),
            "commit": commit
        }]
    });
    std::fs::write(&manifest, body.to_string()).expect("manifest");
    let out = work.path().join("out");
    let run = run_eval(&manifest, &fake_codeint, &out, scratch.path(), &[]);
    assert_eq!(run.status.code(), Some(expected_code), "{run:?}");
    let summary: Value = serde_json::from_str(
        &std::fs::read_to_string(out.join("evaluation-summary.json")).expect("summary"),
    )
    .expect("json");
    let markdown = std::fs::read_to_string(out.join("evaluation.md")).expect("markdown");
    (summary, markdown)
}

#[test]
fn missing_declared_language_fails_repository_instead_of_falling_back() {
    let (summary, _) = run_single_repo_eval(
        "py_only",
        "src/app.py",
        "def f():\n    return 1\n",
        "local/misclassified-sql",
        "sql",
        r#"{"languages":{"python":{"source_sets":{"production":{"source_lines":3000,"import_cycles":{"ratio":0.0,"metric_version":1}}}}},"source_sets":{"production":{"source_lines":3000,"import_cycles":{"ratio":0.0,"metric_version":1},"verbosity":{"findings":[]},"orphan_files":{"findings":[]}}}}"#,
        1,
    );
    assert_eq!(summary["result"], "FAIL");
    assert_eq!(summary["repositories"][0]["result"], "FAIL");
    assert!(
        summary["repositories"][0]["error"]
            .as_str()
            .is_some_and(|message| message.contains("no measured files for declared language sql")),
        "{summary}"
    );
    assert!(
        summary["panels"][0]["metrics"]["import_cycles"].is_null(),
        "{summary}"
    );
}

#[test]
fn cognitive_complexity_is_collected_into_panel_distributions_and_markdown_tables() {
    let (summary, markdown) = run_single_repo_eval(
        "sql_repo",
        "src/a.sql",
        "SELECT 1;\n",
        "local/sql",
        "sql",
        r#"{"source_sets":{"production":{"source_lines":3000,"erosion":{"ratio":0.25,"metric_version":1},"cognitive_complexity":{"ratio":0.125,"metric_version":1},"verbosity":{"ratio":0.0,"metric_version":2,"findings":[]},"duplication":{"ratio":0.05,"metric_version":1},"orphan_files":{"findings":[]}}}}"#,
        0,
    );
    assert_eq!(
        summary["panels"][0]["metrics"]["cognitive_complexity"]["version"],
        1
    );
    assert_eq!(
        summary["panels"][0]["metrics"]["cognitive_complexity"]["distribution"]["p10"],
        0.125
    );
    assert!(
        markdown.contains("| Cognitive complexity | 1 |"),
        "{markdown}"
    );
}

#[test]
fn dialect_entry_configures_check_and_reports_sql_statement_parse_coverage() {
    let work = TempDir::new().expect("work");
    let scratch = TempDir::new().expect("scratch");
    let tsql = concat!(
        ":setvar db AppDb\n",
        "DROP TABLE IF EXISTS [dbo].[Orders]\n",
        "GO\n",
        "CREATE TABLE [dbo].[Orders] ([Id] INT PRIMARY KEY)\n",
        "SELECT [Id] FROM [dbo].[Orders] WHERE [Id] = 1\n",
        "GO\n",
        "THIS IS INVALID TSQL\n",
    );
    let (folder, commit) = init_repo(work.path(), "mssql_repo", "db/init.sql", tsql);
    let fake_codeint = work.path().join("fake-codeint-mssql.sh");
    let report_json = r#"{"source_sets":{"production":{"source_lines":3000,"erosion":{"ratio":0.1,"metric_version":2},"cognitive_complexity":{"ratio":0.05,"metric_version":2},"verbosity":{"ratio":0.0,"metric_version":4,"findings":[]},"duplication":{"ratio":0.0,"metric_version":3},"orphan_files":{"findings":[]}}}}"#;
    std::fs::write(
        &fake_codeint,
        format!(
            "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then printf 'codeint 0.0.0\\n'; exit 0; fi\ngrep -q '\"dialect\":\"mssql\"' codeint.json || exit 2\nprintf '%s' '{report_json}'\n"
        ),
    )
    .expect("write fake codeint");
    #[cfg(unix)]
    make_executable(&fake_codeint);
    let manifest_path = work.path().join("mssql-manifest.json");
    let manifest_json = codeint_eval::Corpus {
        measured_on: "2026-12-09".to_owned(),
        repositories: vec![codeint_eval::CorpusEntry {
            name: "local/tsql".to_owned(),
            language: "sql".to_owned(),
            bucket: codeint_eval::SizeBucket::Small,
            url: format!("file://{}", folder.display()),
            commit,
            panel: None,
            dialect: Some("mssql".to_owned()),
        }],
        case_studies: Vec::new(),
    };
    std::fs::write(
        &manifest_path,
        serde_json::to_string(&manifest_json).expect("serialize corpus"),
    )
    .expect("write manifest");
    let output_dir = work.path().join("out");
    let run = run_eval(
        &manifest_path,
        &fake_codeint,
        &output_dir,
        scratch.path(),
        &[],
    );
    assert!(run.status.success(), "{run:?}");
    let summary_text =
        std::fs::read_to_string(output_dir.join("evaluation-summary.json")).expect("read summary");
    let summary: codeint_eval::EvaluationSummary =
        serde_json::from_str(&summary_text).expect("deserialize summary");
    let repo = &summary.repositories[0];
    assert_eq!(repo.dialect.as_deref(), Some("mssql"));
    let parse = repo.statement_parse.expect("statement_parse summary");
    assert_eq!(
        (
            parse.total_files,
            parse.measured_files,
            parse.unparsable_files,
            parse.total_statements,
            parse.parsed_statements,
            parse.rejected_statements,
        ),
        (1, 1, 0, 4, 3, 1)
    );
    let markdown = std::fs::read_to_string(output_dir.join("evaluation.md")).expect("markdown");
    assert!(
        markdown.contains("## Statement parse coverage")
            && markdown.contains("| local/tsql | mssql | 1 | 0 | 4 | 3 | 1 | 75.00% (3/4) |"),
        "{markdown}"
    );
}

const MEASURED_REPORT: &str = r#"{"source_sets":{"production":{"source_lines":3000,"verbosity":{"findings":[]},"orphan_files":{"findings":[]}}}}"#;

struct LocalSource {
    name: &'static str,
    language: &'static str,
    dialect: Option<&'static str>,
    file: &'static str,
    text: &'static str,
}

const SHELL_SOURCE: LocalSource = LocalSource {
    name: "local/shell",
    language: "shell",
    dialect: None,
    file: "run.sh",
    text: "greet() {\n  echo hi\n}\n",
};

const SQL_SOURCE: LocalSource = LocalSource {
    name: "local/sql",
    language: "sql",
    dialect: None,
    file: "report.sql",
    text: "SELECT 1;\n",
};

const MSSQL_SOURCE: LocalSource = LocalSource {
    name: "local/mssql",
    language: "sql",
    dialect: Some("mssql"),
    file: "report.sql",
    text: "SELECT 1;\n",
};

const PYTHON_SOURCE: LocalSource = LocalSource {
    name: "local/python",
    language: "python",
    dialect: None,
    file: "calc.py",
    text: "def f():\n    return 1\n",
};

struct EvaluatedSources {
    exit_code: Option<i32>,
    stderr: String,
    summary: Value,
    markdown: String,
}

fn evaluate_sources(
    sources: &[LocalSource],
    fake_codeint: &str,
    extra: &[&str],
) -> EvaluatedSources {
    let work = TempDir::new().expect("work");
    let scratch = TempDir::new().expect("scratch");
    let entries: Vec<Value> = sources
        .iter()
        .map(|source| {
            let folder_name = source.name.replace('/', "-");
            let (folder, commit) = init_repo(work.path(), &folder_name, source.file, source.text);
            json!({
                "name": source.name,
                "language": source.language,
                "dialect": source.dialect,
                "bucket": "small",
                "url": format!("file://{}", folder.display()),
                "commit": commit
            })
        })
        .collect();
    let manifest = work.path().join("manifest.json");
    let body = json!({"measured_on": "2027-01-02", "repositories": entries});
    std::fs::write(&manifest, body.to_string()).expect("manifest");
    let codeint = write_fake_codeint(work.path(), "fake-codeint.sh", fake_codeint);
    let out = work.path().join("out");
    let run = run_eval(&manifest, &codeint, &out, scratch.path(), extra);
    let stderr = String::from_utf8_lossy(&run.stderr).into_owned();
    let summary = std::fs::read_to_string(out.join("evaluation-summary.json"))
        .unwrap_or_else(|error| panic!("read summary: {error}; {stderr}"));
    EvaluatedSources {
        exit_code: run.status.code(),
        summary: serde_json::from_str(&summary).expect("json"),
        markdown: std::fs::read_to_string(out.join("evaluation.md")).expect("markdown"),
        stderr,
    }
}

fn language_results(summary: &Value) -> Vec<(&str, Option<&str>, Option<&str>)> {
    summary["languages"]
        .as_array()
        .expect("languages")
        .iter()
        .map(|row| {
            (
                row["language"].as_str().expect("language"),
                row["dialect"].as_str(),
                row["result"].as_str(),
            )
        })
        .collect()
}

#[test]
fn a_language_or_dialect_without_an_oracle_is_not_checked_and_does_not_fail_the_run() {
    let run = evaluate_sources(
        &[SHELL_SOURCE, SQL_SOURCE, MSSQL_SOURCE],
        MEASURED_REPORT,
        &["--require-oracles"],
    );

    assert_eq!(run.exit_code, Some(0), "{}", run.stderr);
    assert_eq!(
        language_results(&run.summary),
        [
            ("shell", None, Some("not checked")),
            ("sql", None, Some("not checked")),
            ("sql", Some("mssql"), Some("not checked")),
        ]
    );
    for row in [
        "| shell | no oracle | - | - | - | - | - | - | - | - | - | not checked |",
        "| sql | no oracle | - | - | - | - | - | - | - | - | - | not checked |",
        "| sql (mssql Dialect) | no oracle | - | - | - | - | - | - | - | - | - | not checked |",
        "Result: not checked.",
    ] {
        assert!(run.markdown.contains(row), "{row}\n{}", run.markdown);
    }
    assert!(!run.markdown.contains("PASS"), "{}", run.markdown);
    assert!(!run.summary.to_string().contains("PASS"), "{}", run.summary);
    assert!(!run.stderr.contains("PASS"), "{}", run.stderr);
}

#[cfg(unix)]
#[test]
fn a_checked_language_passes_next_to_one_that_is_not_checked() {
    let oracle_folder = TempDir::new().expect("oracle folder");
    let oracle = oracle_folder.path().join("oracle.sh");
    std::fs::write(
        &oracle,
        "#!/bin/sh\nprintf '{\"path\":\"calc.py\",\"functions\":[[1,2,0]],\"imports\":[]}\\n'\n",
    )
    .expect("oracle script");
    make_executable(&oracle);
    let run = evaluate_sources(
        &[PYTHON_SOURCE, SHELL_SOURCE],
        MEASURED_REPORT,
        &[
            "--require-oracles",
            "--oracle",
            &format!("python={}", oracle.display()),
        ],
    );

    assert_eq!(run.exit_code, Some(0), "{}", run.stderr);
    assert_eq!(run.summary["result"], "PASS");
    assert_eq!(
        language_results(&run.summary),
        [
            ("python", None, Some("PASS")),
            ("shell", None, Some("not checked")),
        ]
    );
}

#[test]
fn a_language_without_an_oracle_still_fails_when_its_measurement_fails() {
    let run = evaluate_sources(
        &[SHELL_SOURCE],
        MEASURED_REPORT,
        &["--max-wall-seconds", "0"],
    );

    assert_eq!(run.exit_code, Some(1), "{}", run.stderr);
    assert_eq!(run.summary["result"], "FAIL");
    assert_eq!(
        language_results(&run.summary),
        [("shell", None, Some("FAIL"))]
    );
}
