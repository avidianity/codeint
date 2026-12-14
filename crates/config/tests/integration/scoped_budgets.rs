use codeint_config::{ConfigFileKind, parse_configuration_files};
use codeint_model::{Metric, SourceSet};

#[test]
fn parses_language_scoped_budgets_new_file_budgets_regression_limits_and_dependencies() {
    let config = parse_configuration_files(&[(
        ConfigFileKind::Json,
        r#"{
  "dependencies": {
    "ignore": ["shared-tool"],
    "languages": {
      "typescript-javascript": { "enabled": false },
      "dart": { "ignore": ["flutter_lints"] }
    }
  },
  "budgets": {
    "production": { "erosion": 0.5 },
    "languages": {
      "dart": {
        "production": { "erosion": 0.1, "orphan_files": 0 },
        "test": { "duplication": 0.2 },
        "unused_dependencies": 0,
        "unlisted_dependencies": 0.05,
        "dev_in_production_dependencies": 0
      },
      "sql": {
        "production": { "hazards": 0 }
      }
    }
  },
  "new_file_budgets": {
    "production": { "erosion": 0.2 },
    "languages": {
      "dart": {
        "production": { "erosion": 0, "hazards": 0 }
      }
    }
  },
  "regression_limits": {
    "languages": {
      "dart": {
        "erosion": { "ratio_rise": 0.02 },
        "production": { "erosion": { "new_findings": "any_new_finding" } },
        "unused_dependencies": { "ratio_rise": 0, "new_findings": "any_new_finding" }
      }
    }
  }
}"#,
    )])
    .expect("valid scoped configuration");

    assert!(
        !config
            .dependencies
            .is_enabled_for_language("typescript-javascript")
    );
    assert!(config.dependencies.is_enabled_for_language("dart"));
    assert!(
        config
            .dependencies
            .is_ignored_for_language("dart", "shared-tool")
    );
    assert!(
        config
            .dependencies
            .is_ignored_for_language("dart", "flutter_lints")
    );
    assert!(
        !config
            .dependencies
            .is_ignored_for_language("rust", "flutter_lints")
    );
    assert_eq!(
        config
            .budgets
            .language_budget("dart", SourceSet::Production, Metric::Erosion)
            .map(|b| b.ratio()),
        Some(0.1)
    );
    assert_eq!(
        config
            .budgets
            .language_dependency_budget("dart", Metric::UnusedDependencies.key())
            .map(|b| b.ratio()),
        Some(0.0)
    );
    assert_eq!(
        config
            .new_file_budgets
            .language_budget("dart", SourceSet::Production, Metric::Erosion)
            .map(|b| b.ratio()),
        Some(0.0)
    );
    let dart_erosion = config
        .regression_limits
        .language_limit("dart", SourceSet::Production, Metric::Erosion)
        .expect("dart production erosion regression limit");
    assert_eq!(dart_erosion.ratio_rise.ratio(), 0.02);
    assert_eq!(
        dart_erosion.new_findings,
        codeint_config::NewFindingsRule::AnyNewFinding
    );
    let dart_unused = config
        .regression_limits
        .language_dependency_limit("dart", Metric::UnusedDependencies.key())
        .expect("dart unused_dependencies regression limit");
    assert_eq!(dart_unused.ratio_rise.ratio(), 0.0);
}

#[test]
fn rejects_invalid_language_scoped_budget_and_dependency_keys() {
    let prod_only_err = parse_configuration_files(&[(
        ConfigFileKind::Json,
        r#"{ "budgets": { "languages": { "dart": { "test": { "orphan_files": 0 } } } } }"#,
    )])
    .unwrap_err();
    assert!(
        prod_only_err
            .to_string()
            .contains("budgets.languages.dart.test.orphan_files"),
        "unexpected error: {prod_only_err}"
    );

    let test_gap_reg_err = parse_configuration_files(&[(
        ConfigFileKind::Json,
        r#"{ "regression_limits": { "languages": { "dart": { "test_gap": { "ratio_rise": 0 } } } } }"#,
    )])
    .unwrap_err();
    assert!(
        test_gap_reg_err
            .to_string()
            .contains("regression_limits.languages.dart.test_gap"),
        "unexpected error: {test_gap_reg_err}"
    );

    let empty_ignore_err = parse_configuration_files(&[(
        ConfigFileKind::Json,
        r#"{ "dependencies": { "languages": { "dart": { "ignore": ["   "] } } } }"#,
    )])
    .unwrap_err();
    assert!(
        empty_ignore_err
            .to_string()
            .contains("dependencies.languages.dart.ignore[0]"),
        "unexpected error: {empty_ignore_err}"
    );
}
