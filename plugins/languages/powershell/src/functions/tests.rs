use crate::lexer::scan;

use super::extract;

fn extract_from(src: &str) -> Vec<(String, u32, u32, u32)> {
    let lexed = scan(src).unwrap();
    let extracted = extract(&lexed.tokens, &lexed.code_lines);
    extracted
        .functions
        .into_iter()
        .map(|f| {
            (
                f.name.unwrap_or_default(),
                f.source_lines,
                f.decision_points,
                f.cognitive_complexity,
            )
        })
        .collect()
}

#[test]
fn handles_logical_operator_sequences_labeled_breaks_and_trap() {
    let src = "\
function ComplexLogic($a, $b, $c, $d) {
    if ($a -and $b -and $c -or $d) {
        :outer foreach ($x in $a) {
            if ($x -eq 0) {
                break outer
            }
        }
    }
    trap [System.Exception] {
        continue
    }
}
";
    assert_eq!(
        extract_from(src),
        vec![("ComplexLogic".to_owned(), 12, 7, 10)]
    );
}

#[test]
fn handles_assigned_if_and_do_while_without_double_counting() {
    let src = "\
function Compute($n) {
    $val = if ($n -gt 0) { 'pos' } else { 'nonpos' }
    do {
        $n--
    } while ($n -gt 0)
    return $val
}
";
    assert_eq!(extract_from(src), vec![("Compute".to_owned(), 7, 2, 3)]);
}

#[test]
fn handles_switch_nested_if_and_hashtable_without_false_nesting() {
    let src = "\
function Dispatch($k, $flag) {
    $map = @{
        a = 1
        b = 2
    }
    switch ($k) {
        'a' {
            if ($flag) {
                return $map['a']
            }
        }
        default {
            return 0
        }
    }
}
";
    assert_eq!(extract_from(src), vec![("Dispatch".to_owned(), 16, 2, 3)]);
}

#[test]
fn handles_class_inheritance_attributes_and_properties() {
    let src = "\
class Service : BaseService {
    [ValidateNotNullOrEmpty()]
    [string]$Endpoint

    hidden [int]$Retries = 3

    [void] Send([string]$payload) {
        if ($payload) {
            Write-Output $payload
        }
    }
}
";
    assert_eq!(
        extract_from(src),
        vec![("Service.Send".to_owned(), 5, 1, 1)]
    );
}

type ExpectedFunction<'a> = (&'a str, u32, u32, u32);
type FunctionCase<'a> = (&'a str, &'a str, &'a [ExpectedFunction<'a>]);

#[test]
fn handles_inline_param_if_alias_question_question_base_ctor_and_glob_names() {
    let cases: &[FunctionCase<'_>] = &[
        (
            "inline_if_after_param",
            "\
function Run-Inline {
    param($x) if ($x) { return 1 }
    $sb = { param ($Name) if ($Name) { $Name } else { 'n/a' } }
    return $sb
}
",
            &[("Run-Inline", 5, 2, 4)],
        ),
        (
            "set_alias_question_question_and_null_coalesce",
            "\
Set-Alias ?? Invoke-NullCoalescing -Force
Set-Alias -Name ?? -Value Invoke-NullCoalescing
function Resolve-Value($a, $b) {
    $first = $a ?? $b
    return $a.Prop ?? $first
}
",
            &[("<script>", 2, 0, 0), ("Resolve-Value", 4, 2, 2)],
        ),
        (
            "base_ctor_and_glob_function_name",
            "\
class ChildError : System.Exception {
    ChildError([string]$message) : base ($message) {
    }
}
function f[f]f {
    'orig'
}
",
            &[("ChildError.ChildError", 2, 0, 0), ("f[f]f", 3, 0, 0)],
        ),
    ];
    for &(label, src, expected) in cases {
        let actual = extract_from(src);
        let expected_owned: Vec<(String, u32, u32, u32)> = expected
            .iter()
            .map(|&(name, lines, dec, cog)| (name.to_owned(), lines, dec, cog))
            .collect();
        assert_eq!(actual, expected_owned, "case {label}");
    }

    let enum_src = "$x = 1\n\n[Flags()]\nenum ModeFlags {\n    None = 0\n}\n";
    let lexed = scan(enum_src).unwrap();
    let extracted = extract(&lexed.tokens, &lexed.code_lines);
    assert_eq!(extracted.functions.len(), 1);
    assert_eq!(
        (extracted.functions[0].line, extracted.functions[0].end_line),
        (1, 1)
    );
}
