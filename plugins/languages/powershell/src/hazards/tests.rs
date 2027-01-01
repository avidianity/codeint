use super::{POWERSHELL_HAZARD_RULE_CATALOG, POWERSHELL_HAZARD_RULES, evaluate};
use crate::lexer;

fn eval(source: &str) -> Vec<(u32, String)> {
    let lexed = lexer::scan(source).expect("valid PowerShell");
    evaluate(&lexed.tokens, &lexed.code_lines)
        .into_iter()
        .map(|h| (h.line, h.rule))
        .collect()
}

#[test]
fn hazard_catalog_matches_exported_rule_keys_with_descriptions() {
    let keys: Vec<&str> = POWERSHELL_HAZARD_RULE_CATALOG
        .iter()
        .map(|entry| entry.key)
        .collect();
    assert_eq!(keys.as_slice(), POWERSHELL_HAZARD_RULES);
    for entry in POWERSHELL_HAZARD_RULE_CATALOG {
        assert!(!entry.key.is_empty());
        assert!(!entry.description.trim().is_empty());
    }
}

#[test]
fn evaluates_hazards_inside_interpolated_subexpression() {
    let src = "$out = \"result: $(Invoke-Expression $payload)\"\n";
    assert_eq!(eval(src), vec![(1, "invoke-expression".to_owned())]);
}
