use codeint_lang_powershell::{POWERSHELL_FLAGGED_RULES, POWERSHELL_HAZARD_RULES, PowerShell};
use codeint_model::{LanguagePlugin, LowerError, RepoPath, SourceSet, TokenKind, lower_with_spans};

fn repo_path(path: &str) -> RepoPath {
    RepoPath::new(path).unwrap()
}

fn lower_ok(path: &str, src: &str) -> codeint_model::FileModel {
    let model = PowerShell
        .lower(&repo_path(path), src, None)
        .unwrap_or_else(|err| panic!("expected {path} to lower cleanly: {err}"));
    for pair in model.tokens.windows(2) {
        assert!(
            pair[0].line <= pair[1].line,
            "tokens out of line order in {path}: {} > {}",
            pair[0].line,
            pair[1].line
        );
    }
    model
}

fn assert_fn_shapes(model: &codeint_model::FileModel, expected: &[(&str, u32, u32, u32)]) {
    let got: Vec<_> = model
        .functions
        .iter()
        .map(|f| {
            (
                f.name.as_deref().unwrap_or("<unnamed>"),
                f.source_lines,
                f.decision_points,
                f.cognitive_complexity,
            )
        })
        .collect();
    assert_eq!(got.as_slice(), expected, "function shapes mismatch");
}

#[test]
fn plugin_metadata_capabilities_and_extension_filtering() {
    assert_eq!(PowerShell.extensions(), ["ps1", "psm1"]);
    assert!(PowerShell.has_imports());
    assert!(PowerShell.has_hazard_rules());
    assert_eq!(PowerShell.flagged_line_rules(), POWERSHELL_FLAGGED_RULES);
    assert_eq!(PowerShell.hazard_rules(), POWERSHELL_HAZARD_RULES);
    assert!(PowerShell.known_dialects().is_empty());
    assert!(PowerShell.known_framework_profiles().is_empty());
    let ranges = PowerShell
        .reference_ranges()
        .expect("reference ranges valid");
    let expected_source = "codeint stratified panel of 100 PowerShell repositories, ADR 0060, eval/panels.json, 2027-01-01, commit c751948e";
    let expected_metrics = [
        ("erosion", 4_u32, 0.540, 0.962),
        ("cognitive_complexity", 4, 0.507, 0.928),
        ("duplication", 4, 0.021, 0.625),
        ("verbosity", 5, 0.000, 0.019),
        ("import_cycles", 5, 0.000, 0.000),
    ];
    assert_eq!(ranges.iter().count(), expected_metrics.len());
    for (metric, version, low, high) in expected_metrics {
        let found = ranges
            .for_metric(metric)
            .unwrap_or_else(|| panic!("missing calibrated range for {metric}"));
        assert_eq!(
            (
                found.metric_version,
                found.low,
                found.high,
                found.source.as_str()
            ),
            (version, low, high, expected_source),
            "calibrated range mismatch for {metric}"
        );
    }

    for bad in ["notes.txt", "main.sh", "manifest.psd1", "Makefile", ".ps1"] {
        let res = PowerShell.lower(&repo_path(bad), "Write-Host 'hi'\n", None);
        assert!(
            matches!(res, Err(LowerError::UnsupportedFile { .. })),
            "expected UnsupportedFile for {bad}, got {res:?}"
        );
    }

    let script = lower_ok("scripts/Deploy.PS1", "Write-Host 'ok'\n");
    assert_eq!(script.source_lines, 1);
    assert_eq!(script.source_set, SourceSet::Production);

    let module = lower_ok("src/Helper.psm1", "function Get-Value { return 1 }\n");
    assert_eq!(module.source_lines, 1);
    assert_eq!(module.source_set, SourceSet::Production);
}

#[test]
fn extracts_functions_filters_workflows_class_methods_and_script_bodies() {
    let empty = lower_ok(
        "empty.ps1",
        "#Requires -Version 7.0\n# line comment\n<# block\ncomment #>\n\n",
    );
    assert_eq!(empty.source_lines, 0);
    assert!(empty.functions.is_empty());

    let module_src = "\
function Get-Greeting([string]$Name) {
    param()
    begin { $prefix = 'Hi' }
    process { Write-Output \"$prefix $Name\" }
    end { }
}

filter Select-Even {
    if ($_ % 2 -eq 0) {
        $_
    }
}

workflow Invoke-Batch {
    foreach -Parallel ($item in $items) {
        Write-Output $item
    }
}

function script:Invoke-Recurse($n) {
    if ($n -gt 0) {
        invoke-recurse ($n - 1)
    }
}

enum Status {
    Ok = 0
    Failed = 1
}

class Greeter {
    hidden [string]$Prefix

    Greeter([string]$prefix) {
        $this.Prefix = $prefix
    }

    static [string] Format([string]$name) {
        if ($name -and $name.Length -gt 0) {
            return $name
        }
        return 'anon'
    }
}
";
    let module = lower_ok("src/Greeter.psm1", module_src);
    assert_fn_shapes(
        &module,
        &[
            ("Get-Greeting", 6, 0, 0),
            ("Select-Even", 5, 1, 1),
            ("Invoke-Batch", 5, 1, 1),
            ("script:Invoke-Recurse", 5, 1, 2),
            ("Greeter.Greeter", 3, 0, 0),
            ("Greeter.Format", 6, 2, 2),
        ],
    );

    let mixed_src = "\
$env = 'prod'
function Helper {
    Write-Output 'ok'
}
Helper
Write-Output $env
";
    let lowered = lower_with_spans(&PowerShell, &repo_path("mixed.ps1"), mixed_src, None).unwrap();
    assert_fn_shapes(
        &lowered.model,
        &[("<script>", 3, 0, 0), ("Helper", 3, 0, 0)],
    );
    assert_eq!(lowered.function_token_spans.len(), 2);
    assert!(lowered.function_token_spans[0].is_none());
    let helper_span = lowered.function_token_spans[1].expect("Helper token span");
    assert!(helper_span.start < helper_span.end);
    assert!(helper_span.end <= lowered.model.tokens.len());
}

#[test]
fn computes_cyclomatic_and_cognitive_complexity_across_control_flow_and_pipelines() {
    let flat_src = "\
if ($a -and $b) {
    for ($i = 0; $i -lt 10; $i++) {
        while ($running) {
            break
        }
    }
} elseif ($c) {
    Write-Output 'c'
} else {
    Write-Output 'd'
}
";
    let flat = lower_ok("flat.ps1", flat_src);
    assert_fn_shapes(&flat, &[("<script>", 11, 5, 9)]);

    let switch_try_do_src = "\
function Evaluate($x) {
    switch -Regex ($x) {
        '^a' { $r = 1 }
        { $_ -eq 'b' } { $r = 2 }
        default { $r = 0 }
    }
    try {
        do {
            $r++
        } until ($r -gt 5)
    } catch [System.Exception] {
        $r = -1
    } finally {
        Write-Output $r
    }
    return $r ?? 0
}
";
    let sw = lower_ok("switch_try.ps1", switch_try_do_src);
    assert_fn_shapes(&sw, &[("Evaluate", 17, 5, 4)]);

    let pipeline_and_args_src = "\
function Inspect($items) {
    Write-Host if else while for switch catch trap
    $a = $items | ForEach-Object { $_.Name }
    $b = $items | ? { $_.Active } | foreach {
        if ($_.Count -gt 0 -or $_.Force) {
            $_.Name
        }
    }
    $c = $x ? $a : $b
    return $c
}
";
    let pipe = lower_ok("pipe.ps1", pipeline_and_args_src);
    assert_fn_shapes(&pipe, &[("Inspect", 11, 3, 4)]);

    let nested_src = "\
function Outer {
    function Inner {
        if ($a) {
            return 1
        }
    }
    if ($b) {
        Inner
    }
}
";
    let nested = lower_ok("nested.ps1", nested_src);
    assert_fn_shapes(&nested, &[("Outer", 5, 1, 1), ("Inner", 5, 1, 1)]);
}

#[test]
fn normalizes_duplication_tokens_case_insensitively_and_excludes_comments() {
    let clone_a = lower_ok(
        "a.ps1",
        "# comment ignored\nIF ($alpha -EQ $true) {\n  Copy-Item $alpha 'out_a'\n}\n",
    );
    let clone_b = lower_ok(
        "b.ps1",
        "<# block comment #>\nif ($beta -eq $TRUE) {\n  Copy-Item $beta 'out_b'\n}\n",
    );
    let pair = clone_a.tokens.iter().zip(clone_b.tokens.iter());
    assert_eq!(clone_a.tokens.len(), clone_b.tokens.len());
    for (left, right) in pair {
        assert_eq!(left.kind, right.kind);
        if left.kind == TokenKind::Other {
            assert_eq!(left.text_hash, right.text_hash);
        }
    }
    assert!(
        [TokenKind::Identifier, TokenKind::Literal, TokenKind::Other]
            .into_iter()
            .all(|kind| clone_a.tokens.iter().any(|tok| tok.kind == kind))
    );
}

#[test]
fn source_set_classification_covers_pester_generated_vendored_and_tooling() {
    let plain = "function Invoke-Work { Write-Output 'ok' }\n";
    let prod = lower_ok("src/Worker.ps1", plain);
    assert_eq!(prod.source_set, SourceSet::Production);
    assert!(!prod.is_tooling_file);

    for test_path in [
        "Worker.Tests.ps1",
        "src/Worker.tests.ps1",
        "src/WORKER.TESTS.PS1",
        "src/Worker.Test.ps1",
        "src/Worker.Spec.ps1",
        "Tests/Worker.ps1",
        "tests/Smoke.psm1",
        "spec/Unit.ps1",
    ] {
        assert_eq!(
            lower_ok(test_path, plain).source_set,
            SourceSet::Test,
            "expected Test for {test_path}"
        );
    }

    assert_eq!(
        lower_ok("ui/Dialog.Designer.ps1", plain).source_set,
        SourceSet::Generated
    );
    assert_eq!(
        lower_ok("src/Api.ps1", "# Generated by OpenAPI\nWrite-Output 1\n").source_set,
        SourceSet::Generated
    );
    assert_eq!(
        lower_ok(
            "src/Api.ps1",
            "<#\nAuto-generated file. Do not edit.\n#>\nWrite-Output 1\n"
        )
        .source_set,
        SourceSet::Generated
    );
    assert_eq!(
        lower_ok(
            "src/Manual.ps1",
            "# Please do not modify without platform review.\nWrite-Output 1\n"
        )
        .source_set,
        SourceSet::Production
    );

    assert_eq!(
        lower_ok("vendor/ThirdParty.psm1", plain).source_set,
        SourceSet::Vendored
    );
    assert_eq!(
        lower_ok("third_party/Helper.ps1", plain).source_set,
        SourceSet::Vendored
    );

    assert!(lower_ok("build.ps1", plain).is_tooling_file);
    assert!(lower_ok("scripts/release.build.ps1", plain).is_tooling_file);
}
