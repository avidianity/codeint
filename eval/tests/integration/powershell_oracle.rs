use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use codeint_model::RepoPath;
use codeint_plugin_host::built_in_language_plugin;
use serde_json::Value;
use tempfile::TempDir;

#[test]
fn powershell_oracle_script_uses_native_parser_and_handles_ast_nodes() {
    let script_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("oracles/powershell/oracle.ps1");
    let script = std::fs::read_to_string(&script_path).expect("read oracle.ps1");
    for required in [
        "[System.Management.Automation.Language.Parser]::ParseFile",
        "FunctionDefinitionAst",
        "FunctionMemberAst",
        "ConfigurationDefinitionAst",
        "PipelineChainAst",
        "TernaryExpressionAst",
        "UsingStatementAst",
        "ScriptRequirements",
    ] {
        assert!(
            script.contains(required),
            "missing {required} in oracle.ps1:\n{script}"
        );
    }
}

fn pwsh_is_new_enough() -> bool {
    let Ok(output) = Command::new("pwsh").arg("-Version").output() else {
        return false;
    };
    if !output.status.success() {
        return false;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let Some(start) = text.find(|ch: char| ch.is_ascii_digit()) else {
        return false;
    };
    let mut parts = text[start..]
        .split(|ch: char| !ch.is_ascii_digit())
        .filter_map(|part| part.parse::<u32>().ok());
    matches!((parts.next(), parts.next()), (Some(major), Some(minor)) if (major, minor) >= (7, 4))
}

fn require_pwsh() -> bool {
    if pwsh_is_new_enough() {
        return true;
    }
    eprintln!("SKIPPED: pwsh 7.4 or newer is not available, so the PowerShell oracle is untested");
    false
}

fn run_pwsh_oracle_script(checkout: &Path, files: &[(&str, &str)]) -> Vec<Value> {
    let mut listing = String::new();
    for (name, body) in files {
        std::fs::write(checkout.join(name), body).expect("write fixture");
        listing.push_str(name);
        listing.push('\0');
    }
    std::fs::write(checkout.join("list.txt"), listing).expect("write listing");
    let oracle_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("oracles/powershell/oracle.ps1");
    let output = Command::new("pwsh")
        .args(["-NoProfile", "-NonInteractive", "-File"])
        .arg(oracle_path)
        .arg("list.txt")
        .current_dir(checkout)
        .output()
        .expect("run powershell oracle");
    assert!(output.status.success(), "{output:?}");
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("parse oracle json line"))
        .collect()
}

#[test]
fn powershell_oracle_matches_plugin_on_functions_decisions_imports_and_errors_when_pwsh_is_available()
 {
    if !require_pwsh() {
        return;
    }
    let valid_source = concat!(
        "#Requires -Modules Pester\n",
        "using module ./Helper.psm1\n",
        "Import-Module Az.Accounts\n",
        "Import-Module $PSScriptRoot/UnquotedMod.psm1\n",
        ". \"$PSScriptRoot/lib/util.ps1\"\n",
        ". $PSScriptRoot\\unquoted.ps1\n",
        "\n",
        "function Invoke-Work {\n",
        "    param([int]$Count, [bool]$Flag)\n",
        "    if ($Count -gt 0 -and $Flag) {\n",
        "        switch ($Count) {\n",
        "            1 { return 'one' }\n",
        "            default { return 'many' }\n",
        "        }\n",
        "    }\n",
        "    return $Flag ? 'yes' : 'no'\n",
        "}\n",
        "\n",
        "class Worker {\n",
        "    [int] Run([int]$n) {\n",
        "        while ($n -gt 0) {\n",
        "            $n--\n",
        "        }\n",
        "        return $n ?? 0\n",
        "    }\n",
        "}\n",
    );
    let broken_source = "function Broken { $x = 'unterminated\n";

    let checkout = TempDir::new().expect("checkout folder");
    let records = run_pwsh_oracle_script(
        checkout.path(),
        &[("app.ps1", valid_source), ("broken.ps1", broken_source)],
    );
    assert_eq!(records.len(), 2, "{records:?}");

    let plugin = built_in_language_plugin("powershell").expect("powershell built-in plugin");
    let app_path = RepoPath::new("app.ps1").expect("repo path");
    let model = plugin
        .plugin
        .lower(&app_path, valid_source, None)
        .expect("lower app.ps1");
    let mut expected_functions: Vec<[u32; 3]> = model
        .functions
        .iter()
        .map(|function| [function.line, function.end_line, function.decision_points])
        .collect();
    expected_functions.sort_unstable();
    let expected_imports: BTreeSet<String> = model
        .runtime_imports
        .into_iter()
        .map(|edge| edge.specifier)
        .collect();

    let mut oracle_functions: Vec<[u32; 3]> =
        serde_json::from_value(records[0]["functions"].clone()).expect("oracle functions");
    oracle_functions.sort_unstable();
    assert_eq!(oracle_functions, expected_functions, "{records:?}");

    let oracle_imports: BTreeSet<String> =
        serde_json::from_value(records[0]["imports"].clone()).expect("oracle imports");
    assert_eq!(oracle_imports, expected_imports, "{records:?}");

    assert_eq!(records[1]["path"], "broken.ps1");
    assert!(
        records[1]["error"]
            .as_str()
            .is_some_and(|error| !error.is_empty()),
        "{records:?}"
    );
}

#[cfg(unix)]
mod offline_contract {
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;
    use std::process::{Command, Output};

    use serde_json::{Value, json};
    use tempfile::TempDir;

    const APP_PS1: &str = concat!(
        "using module ./Helper.psm1\n",
        "\n",
        "function Get-Total {\n",
        "    param([int]$Value, [bool]$Extra)\n",
        "    if ($Value -gt 0 -and $Extra) {\n",
        "        return $Value * 2\n",
        "    }\n",
        "    return 0\n",
        "}\n",
    );

    const BROKEN_PS1: &str = "function Broken { $x = 'unterminated\n";

    fn run_git(repo: &Path, args: &[&str]) -> String {
        let mut cmd = Command::new("git");
        cmd.arg("-C").arg(repo).args(["-c", "commit.gpgsign=false"]);
        for (k, v) in [
            ("GIT_AUTHOR_NAME", "Eval"),
            ("GIT_AUTHOR_EMAIL", "eval@example.com"),
            ("GIT_COMMITTER_NAME", "Eval"),
            ("GIT_COMMITTER_EMAIL", "eval@example.com"),
        ] {
            cmd.env(k, v);
        }
        let out = cmd.args(args).output().expect("git");
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout)
            .expect("utf8")
            .trim()
            .to_owned()
    }

    fn write_exec(path: &Path, contents: &str) {
        std::fs::write(path, contents).expect("write exec");
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    }

    fn setup_eval_dirs(files: &[(&str, &str)]) -> (TempDir, TempDir) {
        let repo = TempDir::new().expect("repo");
        let work = TempDir::new().expect("work");
        write_exec(
            &work.path().join("codeint"),
            concat!(
                "#!/bin/sh\n",
                "case \"$1\" in --version) echo 'codeint 0.0.0'; exit 0 ;; esac\n",
                "printf '%s\\n' '{\"source_sets\":{\"production\":{\"source_lines\":2500,\"verbosity\":{\"findings\":[]},\"orphan_files\":{\"findings\":[]}}},\"skipped\":[]}'\n",
            ),
        );
        run_git(repo.path(), &["init", "--quiet"]);
        files.iter().for_each(|(rel, body)| {
            let full = repo.path().join(rel);
            std::fs::create_dir_all(full.parent().expect("parent")).expect("mkdir");
            std::fs::write(full, body).expect("write ps1");
        });
        for git_args in [&["add", "."][..], &["commit", "--quiet", "-m", "init"][..]] {
            run_git(repo.path(), git_args);
        }
        let sha = run_git(repo.path(), &["rev-parse", "HEAD"]);
        let manifest_text = format!(
            "{{\"measured_on\":\"2027-01-01\",\"repositories\":[{{\"name\":\"local/ps-demo\",\"language\":\"powershell\",\"bucket\":\"small\",\"url\":\"file://{}\",\"commit\":\"{sha}\"}}]}}",
            repo.path().display()
        );
        std::fs::write(work.path().join("corpus.json"), manifest_text).expect("manifest");
        (repo, work)
    }

    fn invoke_eval(work: &Path, extra_args: &[&str], env_path: Option<&Path>) -> (Output, Value) {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_codeint-eval"));
        cmd.current_dir(work)
            .args([
                "--manifest",
                "corpus.json",
                "--codeint",
                "./codeint",
                "--output-dir",
                "out",
                "--runs",
                "1",
            ])
            .args(extra_args);
        if let Some(path) = env_path {
            cmd.env("PATH", path);
        }
        let out = cmd.output().expect("codeint-eval");
        let summary = std::fs::read_to_string(work.join("out/evaluation-summary.json"))
            .ok()
            .map(|raw| serde_json::from_str(&raw).expect("json"))
            .unwrap_or(Value::Null);
        (out, summary)
    }

    fn run_stub_eval(
        files: &[(&str, &str)],
        stub_body: &str,
        expected_exit: i32,
        expected_result: &str,
    ) -> Value {
        let (_repo, work) = setup_eval_dirs(files);
        let stub = work.path().join("ps-oracle.sh");
        write_exec(&stub, stub_body);
        let arg = format!("powershell={}", stub.display());
        let (out, summary) =
            invoke_eval(work.path(), &["--oracle", &arg, "--require-oracles"], None);
        assert_eq!(
            out.status.code(),
            Some(expected_exit),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(summary["result"], expected_result);
        summary
    }

    fn assert_recall_triplet(recall: &Value, key: &str, matched: u64, total: u64, actual: u64) {
        assert_eq!(
            recall[key],
            json!({"matched": matched, "total": total, "actual": actual}),
            "recall mismatch for {key}"
        );
    }

    #[test]
    fn powershell_evaluation_with_stub_oracle_scores_exact_recall_and_precision_offline() {
        let summary = run_stub_eval(
            &[("src/App.ps1", APP_PS1), ("src/Broken.ps1", BROKEN_PS1)],
            concat!(
                "#!/bin/sh\n",
                "test -f \"$1\" || exit 2\n",
                "printf '{\"path\":\"src/App.ps1\",\"functions\":[[1,1,0],[3,9,2]],\"imports\":[\"./Helper.psm1\"]}\\n'\n",
                "printf '{\"path\":\"src/Broken.ps1\",\"error\":\"The string is missing the terminator\"}\\n'\n",
            ),
            0,
            "PASS",
        );
        let recall = &summary["repositories"][0]["oracle"]["recall"];
        assert_eq!(recall["files_compared"], 1);
        assert_recall_triplet(recall, "functions", 2, 2, 2);
        assert_recall_triplet(recall, "decision_points", 2, 2, 2);
        assert_recall_triplet(recall, "imports", 1, 1, 1);
        assert_eq!(recall["oracle_unparsable_files"], json!(["src/Broken.ps1"]));
        assert_eq!(recall["unexpected_unparsable_files"], json!([]));
    }

    #[test]
    fn powershell_evaluation_with_stub_oracle_fails_when_recall_or_precision_is_below_bar_offline()
    {
        let summary = run_stub_eval(
            &[("src/App.ps1", APP_PS1)],
            concat!(
                "#!/bin/sh\n",
                "printf '{\"path\":\"src/App.ps1\",\"functions\":[[1,1,0],[3,9,2],[10,12,1]],\"imports\":[\"./Helper.psm1\",\"Missing.Mod\"]}\\n'\n",
            ),
            1,
            "FAIL",
        );
        assert_eq!(summary["repositories"][0]["result"], "FAIL");
        let recall = &summary["repositories"][0]["oracle"]["recall"];
        assert_recall_triplet(recall, "functions", 2, 3, 2);
        assert_recall_triplet(recall, "decision_points", 2, 3, 2);
        assert_recall_triplet(recall, "imports", 1, 2, 1);
    }

    #[test]
    fn powershell_evaluation_with_missing_pwsh_skips_leniently_and_fails_with_require_oracles_offline()
     {
        let (_repo, work) = setup_eval_dirs(&[("src/App.ps1", APP_PS1)]);
        let bin_dir = TempDir::new().expect("bin dir");
        let git_path = String::from_utf8(
            Command::new("sh")
                .args(["-c", "command -v git"])
                .output()
                .expect("which git")
                .stdout,
        )
        .expect("utf8");
        std::os::unix::fs::symlink(git_path.trim(), bin_dir.path().join("git")).expect("symlink");

        let (ok, ok_json) = invoke_eval(work.path(), &[], Some(bin_dir.path()));
        assert_eq!(ok.status.code(), Some(0));
        let oracle = &ok_json["repositories"][0]["oracle"];
        assert_eq!(oracle["status"], "skipped");
        assert!(
            oracle["reason"]
                .as_str()
                .is_some_and(|r| r.contains("pwsh 7.4+"))
        );

        let (fail, fail_json) =
            invoke_eval(work.path(), &["--require-oracles"], Some(bin_dir.path()));
        assert_eq!(fail.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&fail.stderr).contains("oracle skipped"));
        assert_eq!(fail_json["result"], "FAIL");
    }
}
