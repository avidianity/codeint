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
        ". \"$PSScriptRoot/lib/util.ps1\"\n",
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
    std::fs::write(checkout.path().join("app.ps1"), valid_source).expect("write app.ps1");
    std::fs::write(checkout.path().join("broken.ps1"), broken_source).expect("write broken.ps1");
    std::fs::write(checkout.path().join("list.txt"), "app.ps1\0broken.ps1\0").expect("write list");

    let output = Command::new("pwsh")
        .args(["-NoProfile", "-NonInteractive", "-File"])
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("oracles/powershell/oracle.ps1"))
        .arg("list.txt")
        .current_dir(checkout.path())
        .output()
        .expect("run powershell oracle");

    assert!(output.status.success(), "{output:?}");
    let records: Vec<Value> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("one JSON record per line"))
        .collect();
    assert_eq!(records.len(), 2, "{records:?}");

    let plugin = built_in_language_plugin("powershell").expect("powershell built-in plugin");
    let app_path = RepoPath::new("app.ps1").expect("repo path");
    let model = plugin
        .plugin
        .lower(&app_path, valid_source, None)
        .expect("lower app.ps1");
    let expected_functions: Vec<[u32; 3]> = model
        .functions
        .iter()
        .map(|function| [function.line, function.end_line, function.decision_points])
        .collect();
    let expected_imports: BTreeSet<String> = model
        .runtime_imports
        .into_iter()
        .map(|edge| edge.specifier)
        .collect();

    let mut oracle_functions: Vec<[u32; 3]> =
        serde_json::from_value(records[0]["functions"].clone()).expect("oracle functions");
    oracle_functions.sort_unstable();
    let mut sorted_expected_functions = expected_functions;
    sorted_expected_functions.sort_unstable();
    assert_eq!(oracle_functions, sorted_expected_functions, "{records:?}");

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
    use crate::oracle_fixture::unix::{ExpectedRecall, OracleEvalFixture};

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

    #[test]
    fn powershell_evaluation_with_stub_oracle_scores_exact_recall_and_precision_offline() {
        let fixture = OracleEvalFixture::new(
            "powershell",
            &[("src/App.ps1", APP_PS1), ("src/Broken.ps1", BROKEN_PS1)],
        );
        fixture.assert_stub_oracle_outcome(
            concat!(
                "#!/bin/sh\n",
                "test -f \"$1\" || exit 2\n",
                "printf '{\"path\":\"src/App.ps1\",\"functions\":[[1,1,0],[3,9,2]],\"imports\":[\"./Helper.psm1\"]}\\n'\n",
                "printf '{\"path\":\"src/Broken.ps1\",\"error\":\"The string is missing the terminator\"}\\n'\n",
            ),
            &ExpectedRecall {
                exit_code: 0,
                passed: true,
                files_compared: Some(1),
                functions: [2, 2, 2],
                decision_points: [2, 2, 2],
                imports: [1, 1, 1],
                oracle_unparsable: &["src/Broken.ps1"],
                unexpected_unparsable: &[],
            },
        );
    }

    #[test]
    fn powershell_evaluation_with_stub_oracle_fails_when_recall_or_precision_is_below_bar_offline()
    {
        let fixture = OracleEvalFixture::new("powershell", &[("src/App.ps1", APP_PS1)]);
        fixture.assert_stub_oracle_outcome(
            concat!(
                "#!/bin/sh\n",
                "printf '{\"path\":\"src/App.ps1\",\"functions\":[[1,1,0],[3,9,2],[10,12,1]],\"imports\":[\"./Helper.psm1\",\"Missing.Mod\"]}\\n'\n",
            ),
            &ExpectedRecall {
                exit_code: 1,
                passed: false,
                files_compared: None,
                functions: [2, 3, 2],
                decision_points: [2, 3, 2],
                imports: [1, 2, 1],
                oracle_unparsable: &[],
                unexpected_unparsable: &[],
            },
        );
    }

    #[test]
    fn powershell_evaluation_with_missing_pwsh_skips_leniently_and_fails_with_require_oracles_offline()
     {
        let fixture = OracleEvalFixture::new("powershell", &[("src/App.ps1", APP_PS1)]);
        fixture.assert_missing_runtime_behavior("pwsh 7.4+");
    }
}
