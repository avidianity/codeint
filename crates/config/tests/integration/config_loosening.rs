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

#[test]
fn detects_global_threshold_loosening_and_allows_tightening() {
    assert_single_loosening(
        r#"{ "function_size": { "max_source_lines": 60 } }"#,
        r#"{ "function_size": { "max_source_lines": 80 } }"#,
        "threshold_loosened",
        "function_size.max_source_lines",
    );
    assert_single_loosening(
        r#"{ "function_size": {} }"#,
        r#"{}"#,
        "threshold_loosened",
        "function_size.max_source_lines",
    );
    assert_loosening_kinds(
        r#"{ "function_size": { "max_source_lines": 80 } }"#,
        r#"{ "function_size": { "max_source_lines": 60 } }"#,
        &[],
    );
    assert_loosening_kinds(
        r#"{}"#,
        r#"{ "function_size": { "max_source_lines": 80 } }"#,
        &[],
    );
    assert_single_loosening(
        r#"{ "file_size": { "max_source_lines": 300 } }"#,
        r#"{ "file_size": { "max_source_lines": 500 } }"#,
        "threshold_loosened",
        "file_size.max_source_lines",
    );
    assert_single_loosening(
        r#"{ "file_size": { "max_source_lines": 300 } }"#,
        r#"{}"#,
        "threshold_loosened",
        "file_size.max_source_lines",
    );
    assert_loosening_kinds(
        r#"{ "file_size": { "max_source_lines": 500 } }"#,
        r#"{ "file_size": { "max_source_lines": 300 } }"#,
        &[],
    );
    assert_loosening_kinds(
        r#"{}"#,
        r#"{ "file_size": { "max_source_lines": 300 } }"#,
        &[],
    );
    assert_single_loosening(
        r#"{}"#,
        r#"{ "crap": { "max_crap": 50 } }"#,
        "threshold_loosened",
        "crap.max_crap",
    );
    assert_loosening_kinds(
        r#"{ "crap": { "max_crap": 50 } }"#,
        r#"{ "crap": { "max_crap": 30 } }"#,
        &[],
    );
}

#[test]
fn detects_duplication_loosening_and_allows_tightening() {
    assert_single_loosening(
        r#"{}"#,
        r#"{ "duplication": { "min_tokens": 100 } }"#,
        "threshold_loosened",
        "duplication.min_tokens",
    );
    assert_single_loosening(
        r#"{}"#,
        r#"{ "duplication": { "min_lines": 5 } }"#,
        "threshold_loosened",
        "duplication.min_lines",
    );
    assert_single_loosening(
        r#"{}"#,
        r#"{ "duplication": { "min_occurrences": 3 } }"#,
        "threshold_loosened",
        "duplication.min_occurrences",
    );
    assert_loosening_kinds(
        r#"{ "duplication": { "min_tokens": 100, "min_lines": 5, "min_occurrences": 3 } }"#,
        r#"{ "duplication": { "min_tokens": 75, "min_lines": 1, "min_occurrences": 2 } }"#,
        &[],
    );
    assert_single_loosening(
        r#"{}"#,
        r#"{ "duplication": { "ignore": ["src/generated/**"] } }"#,
        "ignore_list_broadened",
        "duplication.ignore",
    );
    assert_loosening_kinds(
        r#"{ "duplication": { "ignore": ["src/generated/**"] } }"#,
        r#"{}"#,
        &[],
    );
    let two_clones = accepted_clone_json(2);
    let three_clones = accepted_clone_json(3);
    assert_single_loosening(
        r#"{}"#,
        &two_clones,
        "ignore_list_broadened",
        "duplication.accepted_clones",
    );
    assert_single_loosening(
        &two_clones,
        &three_clones,
        "threshold_loosened",
        "duplication.accepted_clones",
    );
    assert_loosening_kinds(&three_clones, &two_clones, &[]);
    assert_loosening_kinds(&two_clones, r#"{}"#, &[]);
}

fn accepted_clone_json(instances: u32) -> String {
    format!(
        r#"{{ "duplication": {{ "accepted_clones": [{{ "id": "0123456789abcdef", "instances": {instances} }}] }} }}"#
    )
}

#[test]
fn accepted_test_removals_are_never_a_loosening() {
    let with_entry = r#"{ "diff_checks": { "accepted_test_removals": [
        { "path": "src/m.test.ts", "test_cases": 1, "reason": "b had no caller" }
    ] } }"#;
    assert_loosening_kinds("{}", with_entry, &[]);
    assert_loosening_kinds(with_entry, "{}", &[]);
}

fn assert_entry_is_rejected(entry: &str, problem: &str) {
    let json = format!(r#"{{ "diff_checks": {{ "accepted_test_removals": [{entry}] }} }}"#);
    let error = parse_configuration_files(&[(ConfigFileKind::Json, &json)])
        .expect_err("the entry is invalid");
    assert!(error.to_string().contains(problem), "{error}");
}

#[test]
fn rejects_accepted_test_removals_without_a_path_a_count_or_a_reason() {
    for (entry, problem) in [
        (
            r#"{ "path": "../m.test.ts", "test_cases": 1, "reason": "r" }"#,
            "diff_checks.accepted_test_removals[0].path must be a repository-relative file path",
        ),
        (
            r#"{ "path": "m.test.ts", "reason": "r" }"#,
            "diff_checks.accepted_test_removals[0] must set test_cases or assertions to at least 1",
        ),
        (
            r#"{ "path": "m.test.ts", "assertions": 1, "reason": " " }"#,
            "diff_checks.accepted_test_removals[0].reason must not be empty",
        ),
        (r#"{ "path": "m.test.ts", "assertions": 1 }"#, "reason"),
        (
            r#"{ "path": "m.test.ts", "test_cases": -1, "assertions": 1, "reason": "r" }"#,
            "diff_checks.accepted_test_removals[0].test_cases must be between 0 and 1000000, not -1",
        ),
    ] {
        assert_entry_is_rejected(entry, problem);
    }
}

#[test]
fn rejects_an_accepted_test_removal_whose_reason_shows_no_text() {
    for reason in [
        r"\u200b\u2060",
        r"\u3164\uffa0\u115f\u1160",
        r"\u001b\u2800\u00ad",
        r"\u0345",
        r"\u093e\u0903",
        "...",
    ] {
        assert_entry_is_rejected(
            &format!(r#"{{ "path": "m.test.ts", "assertions": 1, "reason": "{reason}" }}"#),
            "diff_checks.accepted_test_removals[0].reason must not be empty",
        );
    }
}
