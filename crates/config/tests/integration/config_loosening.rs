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

fn assert_loosening_kinds(base_json: &str, head_json: &str, expected_kinds: &[&str]) {
    let found = compare(base_json, head_json);
    let actual_kinds: Vec<&str> = found.iter().map(|item| item.kind).collect();
    assert_eq!(actual_kinds, expected_kinds);
}

fn assert_single_loosening(
    base_json: &str,
    head_json: &str,
    expected_kind: &str,
    expected_detail: &str,
) {
    let found = compare(base_json, head_json);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].kind, expected_kind);
    assert!(found[0].detail.contains(expected_detail));
}

#[test]
fn detects_language_scoped_budget_loosening_and_allows_tightening() {
    assert_single_loosening(
        r#"{ "budgets": { "languages": { "dart": { "production": { "erosion": 0 } } } } }"#,
        r#"{ "budgets": { "languages": { "dart": { "production": { "erosion": 1 } } } } }"#,
        "budget_raised",
        "languages.dart.production.erosion",
    );
    assert_loosening_kinds(
        r#"{ "budgets": { "languages": { "dart": { "production": { "erosion": 0 } } } } }"#,
        r#"{ "budgets": {} }"#,
        &["budget_removed"],
    );
    assert_loosening_kinds(
        r#"{ "budgets": { "production": { "erosion": 0.5 }, "languages": { "dart": { "production": { "erosion": 0.1 } } } } }"#,
        r#"{ "budgets": { "production": { "erosion": 0.5 } } }"#,
        &["budget_raised"],
    );
    assert_loosening_kinds(
        r#"{ "budgets": { "production": { "erosion": 0.1 }, "languages": { "dart": { "production": { "erosion": 0.2 } } } } }"#,
        r#"{ "budgets": { "production": { "erosion": 0.1 } } }"#,
        &[],
    );
    assert_loosening_kinds(
        r#"{ "budgets": { "production": { "erosion": 0.2 } } }"#,
        r#"{ "budgets": { "production": { "erosion": 0.2 }, "languages": { "dart": { "production": { "erosion": 0.5 } } } } }"#,
        &["budget_raised"],
    );
    assert_loosening_kinds(
        r#"{ "budgets": { "production": { "erosion": 0.2 } } }"#,
        r#"{ "budgets": { "production": { "erosion": 0.2 }, "languages": { "dart": { "production": { "erosion": 0.1 } } } } }"#,
        &[],
    );
    assert_single_loosening(
        r#"{ "budgets": { "languages": { "dart": { "unused_dependencies": 0 } } } }"#,
        r#"{ "budgets": { "languages": { "dart": { "unused_dependencies": 0.5 } } } }"#,
        "budget_raised",
        "languages.dart.unused_dependencies",
    );
}

#[test]
fn detects_language_scoped_new_file_budget_loosening() {
    assert_single_loosening(
        r#"{ "new_file_budgets": { "languages": { "dart": { "production": { "erosion": 0 } } } } }"#,
        r#"{ "new_file_budgets": { "languages": { "dart": { "production": { "erosion": 1 } } } } }"#,
        "new_file_budget_raised",
        "languages.dart.production.erosion",
    );
    assert_loosening_kinds(
        r#"{ "new_file_budgets": { "languages": { "dart": { "production": { "erosion": 0 } } } } }"#,
        r#"{ "new_file_budgets": {} }"#,
        &["new_file_budget_removed"],
    );
    assert_loosening_kinds(
        r#"{ "new_file_budgets": { "languages": { "dart": { "production": { "erosion": 0.5 } } } } }"#,
        r#"{ "new_file_budgets": { "languages": { "dart": { "production": { "erosion": 0.1 } } } } }"#,
        &[],
    );
}

#[test]
fn detects_language_scoped_regression_limit_loosening_and_allows_tightening() {
    assert_single_loosening(
        r#"{ "regression_limits": { "languages": { "dart": { "production": { "erosion": { "new_findings": "any_new_finding" } } } } } }"#,
        r#"{ "regression_limits": { "languages": { "dart": { "production": { "erosion": { "new_findings": "never" } } } } } }"#,
        "regression_limit_loosened",
        "languages.dart.production.erosion",
    );
    assert_loosening_kinds(
        r#"{ "regression_limits": { "languages": { "dart": { "production": { "erosion": { "ratio_rise": 0 } } } } } }"#,
        r#"{ "regression_limits": { "languages": { "dart": { "production": { "erosion": { "ratio_rise": 0.05 } } } } } }"#,
        &["regression_limit_loosened"],
    );
    assert_loosening_kinds(
        r#"{ "regression_limits": { "languages": { "dart": { "production": { "erosion": { "ratio_rise": 0, "new_findings": "any_new_finding" } } } } } }"#,
        r#"{ "regression_limits": {} }"#,
        &["regression_limit_loosened", "regression_limit_loosened"],
    );
    assert_loosening_kinds(
        r#"{ "regression_limits": { "languages": { "dart": { "unused_dependencies": { "ratio_rise": 0, "new_findings": "any_new_finding" } } } } }"#,
        r#"{ "regression_limits": { "languages": { "dart": { "unused_dependencies": { "ratio_rise": 0.2, "new_findings": "never" } } } } }"#,
        &["regression_limit_loosened", "regression_limit_loosened"],
    );
    assert_loosening_kinds(
        r#"{ "regression_limits": {} }"#,
        r#"{ "regression_limits": { "languages": { "dart": { "production": { "erosion": { "ratio_rise": 0, "new_findings": "any_new_finding" } } } } } }"#,
        &[],
    );
}

#[test]
fn threshold_overrides_report_loosening_only_when_above_effective_baseline() {
    assert_loosening_kinds(
        r#"{}"#,
        r#"{ "threshold_overrides": [{ "path": "src/app.ts", "max_cyclomatic_complexity": 5 }] }"#,
        &[],
    );
    assert_loosening_kinds(
        r#"{}"#,
        r#"{ "threshold_overrides": [{ "path": "src/app.ts", "max_cyclomatic_complexity": 15 }] }"#,
        &["threshold_override_loosened"],
    );
    assert_loosening_kinds(
        r#"{}"#,
        r#"{ "threshold_overrides": [{ "path": "src/app.ts", "max_cognitive_complexity": 10 }] }"#,
        &[],
    );
    assert_loosening_kinds(
        r#"{}"#,
        r#"{ "threshold_overrides": [{ "path": "src/app.ts", "max_cognitive_complexity": 20 }] }"#,
        &["threshold_override_loosened"],
    );
    assert_loosening_kinds(
        r#"{}"#,
        r#"{ "threshold_overrides": [{ "path": "src/app.ts", "max_source_lines": 40 }] }"#,
        &[],
    );
    assert_loosening_kinds(
        r#"{}"#,
        r#"{ "threshold_overrides": [{ "path": "src/app.ts", "max_source_lines": 80 }] }"#,
        &["threshold_override_loosened"],
    );
    assert_loosening_kinds(
        r#"{ "function_size": { "max_source_lines": 40 } }"#,
        r#"{ "function_size": { "max_source_lines": 40 }, "threshold_overrides": [{ "path": "src/app.ts", "max_source_lines": 50 }] }"#,
        &["threshold_override_loosened"],
    );
    assert_loosening_kinds(
        r#"{}"#,
        r#"{ "threshold_overrides": [{ "path": "src/app.ts", "max_crap": 20 }] }"#,
        &[],
    );
    assert_loosening_kinds(
        r#"{}"#,
        r#"{ "threshold_overrides": [{ "path": "src/app.ts", "max_crap": 50 }] }"#,
        &["threshold_override_loosened"],
    );
    assert_loosening_kinds(
        r#"{ "threshold_overrides": [{ "path": "src/app.ts", "max_source_lines": 80 }] }"#,
        r#"{ "threshold_overrides": [{ "path": "src/app.ts", "max_source_lines": 80, "max_cyclomatic_complexity": 5 }] }"#,
        &[],
    );
    assert_loosening_kinds(
        r#"{ "threshold_overrides": [{ "path": "src/app.ts", "max_source_lines": 80 }] }"#,
        r#"{ "threshold_overrides": [{ "path": "src/app.ts", "max_source_lines": 80, "max_cyclomatic_complexity": 15 }] }"#,
        &["threshold_override_loosened"],
    );
}
