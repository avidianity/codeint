use codeint_config::{
    ConfigFileKind, ConfigLoosening, compare_configuration_loosening, parse_configuration_files,
};

fn compare(base_json: &str, head_json: &str) -> Vec<ConfigLoosening> {
    let base =
        parse_configuration_files(&[(ConfigFileKind::Json, base_json)]).expect("valid base config");
    let head =
        parse_configuration_files(&[(ConfigFileKind::Json, head_json)]).expect("valid head config");
    compare_configuration_loosening("codeint.json", &base, &head)
}

#[test]
fn detects_language_scoped_budget_loosening_and_allows_tightening() {
    let raised = compare(
        r#"{ "budgets": { "languages": { "dart": { "production": { "erosion": 0 } } } } }"#,
        r#"{ "budgets": { "languages": { "dart": { "production": { "erosion": 1 } } } } }"#,
    );
    assert_eq!(raised.len(), 1);
    assert_eq!(raised[0].kind, "budget_raised");
    assert!(
        raised[0]
            .detail
            .contains("languages.dart.production.erosion")
    );

    let removed_without_unscoped = compare(
        r#"{ "budgets": { "languages": { "dart": { "production": { "erosion": 0 } } } } }"#,
        r#"{ "budgets": {} }"#,
    );
    assert_eq!(removed_without_unscoped.len(), 1);
    assert_eq!(removed_without_unscoped[0].kind, "budget_removed");

    let removed_with_looser_unscoped = compare(
        r#"{ "budgets": { "production": { "erosion": 0.5 }, "languages": { "dart": { "production": { "erosion": 0.1 } } } } }"#,
        r#"{ "budgets": { "production": { "erosion": 0.5 } } }"#,
    );
    assert_eq!(removed_with_looser_unscoped.len(), 1);
    assert_eq!(removed_with_looser_unscoped[0].kind, "budget_raised");

    let removed_with_tighter_unscoped = compare(
        r#"{ "budgets": { "production": { "erosion": 0.1 }, "languages": { "dart": { "production": { "erosion": 0.2 } } } } }"#,
        r#"{ "budgets": { "production": { "erosion": 0.1 } } }"#,
    );
    assert!(removed_with_tighter_unscoped.is_empty());

    let added_looser_than_unscoped = compare(
        r#"{ "budgets": { "production": { "erosion": 0.2 } } }"#,
        r#"{ "budgets": { "production": { "erosion": 0.2 }, "languages": { "dart": { "production": { "erosion": 0.5 } } } } }"#,
    );
    assert_eq!(added_looser_than_unscoped.len(), 1);
    assert_eq!(added_looser_than_unscoped[0].kind, "budget_raised");

    let added_tighter_than_unscoped = compare(
        r#"{ "budgets": { "production": { "erosion": 0.2 } } }"#,
        r#"{ "budgets": { "production": { "erosion": 0.2 }, "languages": { "dart": { "production": { "erosion": 0.1 } } } } }"#,
    );
    assert!(added_tighter_than_unscoped.is_empty());

    let dep_raised = compare(
        r#"{ "budgets": { "languages": { "dart": { "unused_dependencies": 0 } } } }"#,
        r#"{ "budgets": { "languages": { "dart": { "unused_dependencies": 0.5 } } } }"#,
    );
    assert_eq!(dep_raised.len(), 1);
    assert_eq!(dep_raised[0].kind, "budget_raised");
    assert!(
        dep_raised[0]
            .detail
            .contains("languages.dart.unused_dependencies")
    );
}

#[test]
fn detects_language_scoped_new_file_budget_loosening() {
    let raised = compare(
        r#"{ "new_file_budgets": { "languages": { "dart": { "production": { "erosion": 0 } } } } }"#,
        r#"{ "new_file_budgets": { "languages": { "dart": { "production": { "erosion": 1 } } } } }"#,
    );
    assert_eq!(raised.len(), 1);
    assert_eq!(raised[0].kind, "new_file_budget_raised");
    assert!(
        raised[0]
            .detail
            .contains("languages.dart.production.erosion")
    );

    let removed = compare(
        r#"{ "new_file_budgets": { "languages": { "dart": { "production": { "erosion": 0 } } } } }"#,
        r#"{ "new_file_budgets": {} }"#,
    );
    assert_eq!(removed.len(), 1);
    assert_eq!(removed[0].kind, "new_file_budget_removed");

    let tightened = compare(
        r#"{ "new_file_budgets": { "languages": { "dart": { "production": { "erosion": 0.5 } } } } }"#,
        r#"{ "new_file_budgets": { "languages": { "dart": { "production": { "erosion": 0.1 } } } } }"#,
    );
    assert!(tightened.is_empty());
}

#[test]
fn detects_language_scoped_regression_limit_loosening_and_allows_tightening() {
    let loosened_new_findings = compare(
        r#"{ "regression_limits": { "languages": { "dart": { "production": { "erosion": { "new_findings": "any_new_finding" } } } } } }"#,
        r#"{ "regression_limits": { "languages": { "dart": { "production": { "erosion": { "new_findings": "never" } } } } } }"#,
    );
    assert_eq!(loosened_new_findings.len(), 1);
    assert_eq!(loosened_new_findings[0].kind, "regression_limit_loosened");
    assert!(
        loosened_new_findings[0]
            .detail
            .contains("languages.dart.production.erosion")
    );

    let raised_ratio_rise = compare(
        r#"{ "regression_limits": { "languages": { "dart": { "production": { "erosion": { "ratio_rise": 0 } } } } } }"#,
        r#"{ "regression_limits": { "languages": { "dart": { "production": { "erosion": { "ratio_rise": 0.05 } } } } } }"#,
    );
    assert_eq!(raised_ratio_rise.len(), 1);
    assert_eq!(raised_ratio_rise[0].kind, "regression_limit_loosened");

    let removed_stricter_lang_limit = compare(
        r#"{ "regression_limits": { "languages": { "dart": { "production": { "erosion": { "ratio_rise": 0, "new_findings": "any_new_finding" } } } } } }"#,
        r#"{ "regression_limits": {} }"#,
    );
    assert_eq!(removed_stricter_lang_limit.len(), 2);
    assert!(
        removed_stricter_lang_limit
            .iter()
            .all(|item| item.kind == "regression_limit_loosened")
    );

    let dep_loosened = compare(
        r#"{ "regression_limits": { "languages": { "dart": { "unused_dependencies": { "ratio_rise": 0, "new_findings": "any_new_finding" } } } } }"#,
        r#"{ "regression_limits": { "languages": { "dart": { "unused_dependencies": { "ratio_rise": 0.2, "new_findings": "never" } } } } }"#,
    );
    assert_eq!(dep_loosened.len(), 2);
    assert!(
        dep_loosened
            .iter()
            .all(|item| item.kind == "regression_limit_loosened")
    );

    let tightened = compare(
        r#"{ "regression_limits": {} }"#,
        r#"{ "regression_limits": { "languages": { "dart": { "production": { "erosion": { "ratio_rise": 0, "new_findings": "any_new_finding" } } } } } }"#,
    );
    assert!(tightened.is_empty());
}

#[test]
fn threshold_overrides_report_loosening_only_when_above_effective_baseline() {
    let stricter_cyclomatic = compare(
        r#"{}"#,
        r#"{ "threshold_overrides": [{ "path": "src/app.ts", "max_cyclomatic_complexity": 5 }] }"#,
    );
    assert!(stricter_cyclomatic.is_empty());

    let looser_cyclomatic = compare(
        r#"{}"#,
        r#"{ "threshold_overrides": [{ "path": "src/app.ts", "max_cyclomatic_complexity": 15 }] }"#,
    );
    assert_eq!(looser_cyclomatic.len(), 1);
    assert_eq!(looser_cyclomatic[0].kind, "threshold_override_loosened");

    let stricter_cognitive = compare(
        r#"{}"#,
        r#"{ "threshold_overrides": [{ "path": "src/app.ts", "max_cognitive_complexity": 10 }] }"#,
    );
    assert!(stricter_cognitive.is_empty());

    let looser_cognitive = compare(
        r#"{}"#,
        r#"{ "threshold_overrides": [{ "path": "src/app.ts", "max_cognitive_complexity": 20 }] }"#,
    );
    assert_eq!(looser_cognitive.len(), 1);
    assert_eq!(looser_cognitive[0].kind, "threshold_override_loosened");

    let stricter_lines = compare(
        r#"{}"#,
        r#"{ "threshold_overrides": [{ "path": "src/app.ts", "max_source_lines": 40 }] }"#,
    );
    assert!(stricter_lines.is_empty());

    let looser_lines = compare(
        r#"{}"#,
        r#"{ "threshold_overrides": [{ "path": "src/app.ts", "max_source_lines": 80 }] }"#,
    );
    assert_eq!(looser_lines.len(), 1);
    assert_eq!(looser_lines[0].kind, "threshold_override_loosened");

    let looser_than_custom_function_size = compare(
        r#"{ "function_size": { "max_source_lines": 40 } }"#,
        r#"{ "function_size": { "max_source_lines": 40 }, "threshold_overrides": [{ "path": "src/app.ts", "max_source_lines": 50 }] }"#,
    );
    assert_eq!(looser_than_custom_function_size.len(), 1);
    assert_eq!(
        looser_than_custom_function_size[0].kind,
        "threshold_override_loosened"
    );

    let stricter_crap = compare(
        r#"{}"#,
        r#"{ "threshold_overrides": [{ "path": "src/app.ts", "max_crap": 20 }] }"#,
    );
    assert!(stricter_crap.is_empty());

    let looser_crap = compare(
        r#"{}"#,
        r#"{ "threshold_overrides": [{ "path": "src/app.ts", "max_crap": 50 }] }"#,
    );
    assert_eq!(looser_crap.len(), 1);
    assert_eq!(looser_crap[0].kind, "threshold_override_loosened");

    let existing_entry_adds_stricter_field = compare(
        r#"{ "threshold_overrides": [{ "path": "src/app.ts", "max_source_lines": 80 }] }"#,
        r#"{ "threshold_overrides": [{ "path": "src/app.ts", "max_source_lines": 80, "max_cyclomatic_complexity": 5 }] }"#,
    );
    assert!(existing_entry_adds_stricter_field.is_empty());

    let existing_entry_adds_looser_field = compare(
        r#"{ "threshold_overrides": [{ "path": "src/app.ts", "max_source_lines": 80 }] }"#,
        r#"{ "threshold_overrides": [{ "path": "src/app.ts", "max_source_lines": 80, "max_cyclomatic_complexity": 15 }] }"#,
    );
    assert_eq!(existing_entry_adds_looser_field.len(), 1);
    assert_eq!(
        existing_entry_adds_looser_field[0].kind,
        "threshold_override_loosened"
    );
}
