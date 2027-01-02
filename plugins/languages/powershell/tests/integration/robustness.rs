use std::time::{Duration, Instant};

use codeint_lang_powershell::PowerShell;
use codeint_model::{FileModel, LanguagePlugin, LowerError, ProjectPolicy, RepoPath};

fn lower(path: &str, src: &str) -> FileModel {
    try_lower(path, src).unwrap_or_else(|err| panic!("failed to lower {path}: {err}"))
}

fn try_lower(path: &str, src: &str) -> Result<FileModel, LowerError> {
    let repo_path = RepoPath::new(path).expect("valid fixture path");
    PowerShell.lower(&repo_path, src, None)
}

const LARGE_INPUT_BOUND: Duration = Duration::from_secs(30);
const NESTING_LIMIT: usize = 256;

#[test]
fn closing_bracket_in_a_command_name_is_not_an_index_delimiter() {
    let model = lower("command.ps1", "\x1btag]$name = 7\nWrite-Output $name\n");
    assert_eq!(model.source_lines, 2);
    assert_eq!(model.functions[0].name.as_deref(), Some("<script>"));
}

#[test]
fn nested_generic_type_arguments_can_start_on_a_new_line() {
    let script = "$pairs = [System.Tuple[string,\n    System.Collections.Generic.List[int]]]\n";
    let model = lower("pairs.ps1", script);
    assert_eq!(model.source_lines, 2);
}

#[test]
fn backtick_quotes_delimit_strings_inside_double_quoted_subexpressions() {
    for source in [
        r#""ids: $($ids -join `", ")""#,
        r#""ids: $($ids -join `", `")""#,
        r#""ids: $($ids -join ", `")""#,
    ] {
        let script = format!("{source}\nfunction Get-Next {{ return 1 }}\n");
        let model = lower("join.ps1", &script);
        assert_eq!(model.source_lines, 2);
        assert!(
            model
                .functions
                .iter()
                .any(|f| f.name.as_deref() == Some("Get-Next"))
        );
    }
}

#[test]
fn backtick_quotes_remain_literal_in_here_string_subexpressions() {
    let model = lower("literal.ps1", "@\"\n$(Write-Output `\"literal)\n\"@\n");
    assert_eq!(model.source_lines, 3);
}

#[test]
fn unclosed_delimiters_and_strings_return_unparsable_without_panicking() {
    for (name, bad) in [
        ("unclosed_single.ps1", "Write-Host 'unterminated\n"),
        ("unclosed_double.ps1", "Write-Host \"unterminated\n"),
        ("unclosed_block_comment.ps1", "<# unclosed comment\n"),
        ("unclosed_here_single.ps1", "$x = @'\nhello\n"),
        ("unclosed_here_double.ps1", "$x = @\"\nhello\n"),
        ("bad_here_header.ps1", "$x = @\"not_newline\"\n"),
        ("unclosed_brace.ps1", "function Foo {\n  Write-Host 1\n"),
        ("unmatched_brace.ps1", "Write-Host 1 }\n"),
        ("unclosed_paren.ps1", "if ($a -eq 1 {\n}\n"),
        ("unclosed_bracket.ps1", "$x = [string\n"),
        ("unclosed_subexpr.ps1", "\"hello $(Get-Date\"\n"),
        ("unclosed_braced_var.ps1", "${unterminated\n"),
        (
            "non_ascii_unclosed_single.ps1",
            "$x = 'café 🚀 unterminated\n",
        ),
        (
            "non_ascii_unclosed_smart.ps1",
            "$x = \u{201c}日本語テスト\n",
        ),
        ("non_ascii_unclosed_block.ps1", "<# 日本語 🚀\n"),
        ("non_ascii_bad_here.ps1", "$x = @\"café\n\"@\n"),
    ] {
        let res = try_lower(name, bad);
        assert!(
            matches!(res, Err(LowerError::Unparsable { .. })),
            "expected Unparsable for {name}, got {res:?}"
        );
    }
}

#[test]
fn nesting_at_limit_lowers_and_excessive_nesting_is_unparsable() {
    let at_limit = format!(
        "{}1{}\n",
        "(".repeat(NESTING_LIMIT),
        ")".repeat(NESTING_LIMIT)
    );
    assert_eq!(lower("at_limit.ps1", &at_limit).source_lines, 1);

    for (label, open, close, depth) in [
        ("paren_over", "(", ")", NESTING_LIMIT + 1),
        ("brace_deep", "{ ", " }", 4_000),
        ("subexpr_deep", "$(", ")", 4_000),
        ("quoted_subexpr_deep", "\"$(", ")\"", 4_000),
    ] {
        let src = format!("{}1{}\n", open.repeat(depth), close.repeat(depth));
        let res = try_lower("deep.ps1", &src);
        assert!(
            matches!(res, Err(LowerError::Unparsable { .. })),
            "{label}: expected Unparsable, got {res:?}"
        );
    }
}

#[test]
fn valid_unicode_here_strings_redirections_and_ranges_lower_cleanly() {
    let src = "\u{feff}#Requires -Version 7.4\r\n\
# 日本語コメント 🚀\r\n\
function Format-Report {\r\n\
    $items = 1..10\r\n\
    $msg = @\"\r\n\
Header: café 🚀\r\n\
Count: $($items.Count)\r\n\
\"@\r\n\
    Write-Output $msg 2>&1 | Out-Null\r\n\
    Invoke-External *>$null\r\n\
}\r\n";
    let model = lower("unicode.ps1", src);
    let summary: Vec<_> = model
        .functions
        .iter()
        .map(|f| (f.name.as_deref(), f.source_lines))
        .collect();
    assert_eq!(summary, vec![(Some("Format-Report"), 9)]);
    assert!(model.tokens.is_sorted_by_key(|token| token.line));
}

#[test]
fn large_sequential_and_nested_functions_lower_within_bound() {
    let mut sequential = String::new();
    for idx in 0..40_000 {
        sequential.push_str(&format!("function F{idx} {{ Write-Output {idx} }}\n"));
    }
    let started = Instant::now();
    let seq_model = lower("many.ps1", &sequential);
    assert_eq!(seq_model.functions.len(), 40_000);
    assert!(
        started.elapsed() < LARGE_INPUT_BOUND,
        "40k sequential functions took {:?}",
        started.elapsed()
    );

    let mut nested = String::new();
    for idx in 0..200 {
        nested.push_str(&format!("function N{idx} {{\n"));
    }
    nested.push_str("Write-Output 'leaf'\n");
    for _ in 0..200 {
        nested.push_str("}\n");
    }
    let started = Instant::now();
    let nested_model = lower("nested.ps1", &nested);
    assert_eq!(nested_model.functions.len(), 200);
    assert_eq!(nested_model.functions[0].source_lines, 2);
    assert_eq!(nested_model.functions[199].source_lines, 3);
    assert!(
        started.elapsed() < LARGE_INPUT_BOUND,
        "200 nested functions took {:?}",
        started.elapsed()
    );
}

const SCALING_BOUND: Duration = Duration::from_secs(2);

#[test]
fn flat_elseif_chain_lowers_without_stack_overflow() {
    let mut src = String::from("if ($a0) { Write-Output 0 }");
    for idx in 1..=5_000 {
        src.push_str(&format!(" elseif ($a{idx}) {{ Write-Output {idx} }}"));
    }
    src.push('\n');
    let model = lower("elseif_chain.ps1", &src);
    assert_eq!(model.functions.len(), 1);
    assert_eq!(model.functions[0].decision_points, 5_001);
}

#[test]
fn long_plus_concatenation_dot_source_lowers_without_stack_overflow() {
    let mut src = String::from(". ('./a'");
    for _ in 1..12_000 {
        src.push_str(" + './a'");
    }
    src.push_str(")\n");
    let model = lower("concat_dot_source.ps1", &src);
    assert_eq!(model.source_lines, 1);
}

fn assert_scales_within_bound(path: &str, src: &str, expected_decisions: u32, label: &str) {
    let started = Instant::now();
    let model = lower(path, src);
    assert_eq!(model.functions[0].decision_points, expected_decisions);
    assert!(
        started.elapsed() < SCALING_BOUND,
        "{label} took {:?}",
        started.elapsed()
    );
}

#[test]
fn scaling_guards_elseif_and_chained_ternaries_complete_within_two_seconds() {
    let mut guard_src = String::new();
    for idx in 0..4_000 {
        guard_src.push_str(&format!("if (!$a{idx}) {{ return }}\n"));
    }
    assert_scales_within_bound(
        "many_guards.ps1",
        &guard_src,
        4_000,
        "4,000 early-return guards",
    );

    let mut elseif_src = String::from("if ($a0) { 0 }");
    for idx in 1..=4_000 {
        elseif_src.push_str(&format!(" elseif ($a{idx}) {{ {idx} }}"));
    }
    elseif_src.push('\n');
    assert_scales_within_bound(
        "many_elseif.ps1",
        &elseif_src,
        4_001,
        "4,000 elseif branches",
    );

    let mut ternary_src = String::from("$x = ");
    for idx in 0..500 {
        ternary_src.push_str(&format!("$a{idx} ? "));
    }
    ternary_src.push('0');
    for idx in 1..=500 {
        ternary_src.push_str(&format!(" : {idx}"));
    }
    ternary_src.push('\n');
    assert_scales_within_bound(
        "chained_ternary.ps1",
        &ternary_src,
        500,
        "500 chained ternaries",
    );
}

#[test]
fn flat_quadratic_hotspots_complete_linearly_within_bound() {
    let mut elseif_bin_src = String::from("if ($a0) { 0 }");
    for idx in 1..=3_000 {
        elseif_bin_src.push_str(&format!(" elseif ($a{idx}) {{ {idx} }}"));
    }
    elseif_bin_src.push_str("\nnpx eslint .\n");
    let script_path = RepoPath::new("scripts/ci.ps1").expect("valid script path");
    let started = Instant::now();
    let bins = PowerShell.file_script_binaries(&script_path, &elseif_bin_src);
    assert_eq!(bins.len(), 1);
    assert_eq!(bins[0].binary, "eslint");
    assert!(
        started.elapsed() < SCALING_BOUND,
        "script_binaries elseif chain took {:?}",
        started.elapsed()
    );

    let attr_src = format!("{}$x = 1\n", "[a()]\n".repeat(3_000));
    let started = Instant::now();
    let attr_model = lower("attrs.ps1", &attr_src);
    assert_eq!(attr_model.functions.len(), 1);
    assert!(
        started.elapsed() < SCALING_BOUND,
        "3,000 leading attributes took {:?}",
        started.elapsed()
    );

    let class_src = "class A\n".repeat(3_000);
    let started = Instant::now();
    let class_model = lower("classes.ps1", &class_src);
    assert_eq!(class_model.source_lines, 3_000);
    assert!(
        started.elapsed() < SCALING_BOUND,
        "3,000 bodiless class headers took {:?}",
        started.elapsed()
    );

    let fn_src = "function A\n".repeat(3_000);
    let started = Instant::now();
    let fn_model = lower("fns.ps1", &fn_src);
    assert_eq!(fn_model.source_lines, 3_000);
    assert!(
        started.elapsed() < SCALING_BOUND,
        "3,000 bodiless function headers took {:?}",
        started.elapsed()
    );

    let mut cred_src = String::from("$x = (New-Object PSCredential $a)");
    for _ in 0..2_500 {
        cred_src.push_str(" + (New-Object PSCredential $a)");
    }
    cred_src.push('\n');
    let started = Instant::now();
    let cred_model = lower("creds.ps1", &cred_src);
    assert_eq!(cred_model.source_lines, 1);
    assert!(cred_model.hazard_lines.is_empty());
    assert!(
        started.elapsed() < SCALING_BOUND,
        "2,500 New-Object PSCredential chain took {:?}",
        started.elapsed()
    );
}

#[test]
fn escapes_that_survive_many_subexpressions_are_unparsable() {
    let nested = |depth: usize| {
        let quote = format!("{}\"", "`".repeat(depth));
        format!("{}'{quote}'{}\n", "\"$(".repeat(depth), ")\"".repeat(depth))
    };
    assert_eq!(lower("escapes.ps1", &nested(16)).source_lines, 1);
    assert!(matches!(
        try_lower("escapes.ps1", &nested(17)),
        Err(LowerError::Unparsable { .. })
    ));
}
