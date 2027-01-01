use super::{POWERSHELL_HAZARD_RULE_CATALOG, POWERSHELL_HAZARD_RULES, evaluate};
use crate::lexer;

#[test]
fn hazard_catalog_matches_exported_rule_keys_with_descriptions() {
    assert!(
        POWERSHELL_HAZARD_RULE_CATALOG
            .iter()
            .map(|entry| entry.key)
            .eq(POWERSHELL_HAZARD_RULES.iter().copied())
    );
    assert!(
        POWERSHELL_HAZARD_RULE_CATALOG
            .iter()
            .all(|entry| !entry.key.is_empty() && !entry.description.trim().is_empty())
    );
}

#[test]
fn evaluates_hazards_inside_interpolated_subexpression() {
    let lexed =
        lexer::scan("$out = \"result: $(Invoke-Expression $payload)\"\n").expect("valid ps");
    let hits = evaluate(&lexed.tokens, &lexed.code_lines);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].line, 1);
    assert_eq!(hits[0].rule, "invoke-expression");
}
