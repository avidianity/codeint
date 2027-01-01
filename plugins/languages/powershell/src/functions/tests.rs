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
