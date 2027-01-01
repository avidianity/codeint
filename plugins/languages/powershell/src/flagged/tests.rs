use super::{POWERSHELL_FLAGGED_RULE_CATALOG, POWERSHELL_FLAGGED_RULES, evaluate};
use crate::lexer;

fn eval(source: &str) -> Vec<(u32, String)> {
    let lexed = lexer::scan(source).expect("valid PowerShell");
    evaluate(&lexed.tokens, &lexed.code_lines)
        .into_iter()
        .map(|f| (f.line, f.rule))
        .collect()
}

#[test]
fn flagged_catalog_matches_exported_rule_keys_with_descriptions() {
    let keys: Vec<&str> = POWERSHELL_FLAGGED_RULE_CATALOG
        .iter()
        .map(|entry| entry.key)
        .collect();
    assert_eq!(keys.as_slice(), POWERSHELL_FLAGGED_RULES);
    for entry in POWERSHELL_FLAGGED_RULE_CATALOG {
        assert!(!entry.key.is_empty());
        assert!(!entry.description.trim().is_empty());
    }
}

#[test]
fn evaluates_subexpression_inside_double_quoted_string() {
    let src = "Write-Output \"$(if ($ok -eq $true) { 'yes' })\"\n";
    assert_eq!(
        eval(src),
        vec![(1, "redundant-boolean-comparison".to_owned())]
    );
}
