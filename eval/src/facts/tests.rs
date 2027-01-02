use super::*;
use crate::recall::OracleFile;

#[test]
fn an_oracle_record_keeps_an_unsent_fact_apart_from_an_empty_one() {
    let record: OracleFile =
        serde_json::from_str(r#"{"path":"a.py","functions":[],"parser":"ast"}"#).expect("record");

    assert_eq!(record.facts.items(Fact::Functions), Some(FactItems::new()));
    assert_eq!(record.facts.items(Fact::Imports), None);
}

#[test]
fn a_hand_written_fact_set_rejects_a_fact_that_codeint_does_not_know() {
    let error = serde_json::from_str::<FactSet>(r#"{"function":[[1,2,0]]}"#)
        .expect_err("a misspelled fact must not vanish");

    assert!(error.to_string().contains("function"), "{error}");
}

#[test]
fn every_language_with_an_oracle_reports_all_three_facts() {
    for language in ["python", "go", "php", "dart", "csharp", "powershell"] {
        assert_eq!(Fact::reported_by(language), Fact::ALL, "{language}");
    }
}

#[test]
fn the_first_difference_names_missing_and_extra_items() {
    let expected = import_items(&["os".to_owned()]);

    assert_eq!(first_difference(&expected, &expected), None);
    assert_eq!(
        first_difference(&expected, &FactItems::new()).as_deref(),
        Some("reads 0 of os, not 1")
    );
    assert_eq!(
        first_difference(&FactItems::new(), &expected).as_deref(),
        Some("reads 1 of os, not 0")
    );
}
