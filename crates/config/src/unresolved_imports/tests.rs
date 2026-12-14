use codeint_model::{Metric, SourceSet};

use crate::{Budget, NewFindingsRule};

#[test]
fn parses_unresolved_imports_ignore_globs_budgets_and_regression_limits() {
    let config = crate::config_file::parse(
        r#"{
  "budgets": { "production": { "unresolved_imports": 0 }, "test": { "unresolved_imports": 0.1 } },
  "regression_limits": { "unresolved_imports": { "new_findings": "never" } },
  "unresolved_imports": { "ignore": ["virtual:*", " @generated/* "] }
}"#,
    )
    .expect("valid unresolved_imports config");

    for matched in [
        "virtual:pwa-register",
        "virtual:nested/path",
        "@generated/routes/index",
    ] {
        assert!(config.unresolved_imports.is_ignored(matched));
    }
    assert!(!config.unresolved_imports.is_ignored("./missing"));
    assert_eq!(
        config.unresolved_imports.ignored(),
        &["virtual:*", "@generated/*"]
    );
    assert_eq!(
        config
            .budgets
            .budget(SourceSet::Production, Metric::UnresolvedImports)
            .map(Budget::ratio),
        Some(0.0)
    );
    assert_eq!(
        config
            .budgets
            .budget(SourceSet::Test, Metric::UnresolvedImports)
            .map(Budget::ratio),
        Some(0.1)
    );
    assert_eq!(
        config
            .regression_limits
            .limit(SourceSet::Production, Metric::UnresolvedImports)
            .new_findings,
        NewFindingsRule::Never
    );
}

#[test]
fn rejects_empty_and_invalid_unresolved_imports_ignore_entries() {
    for invalid in [
        r#"{ "unresolved_imports": { "ignore": ["   "] } }"#,
        r#"{ "unresolved_imports": { "ignore": ["virtual:[unclosed"] } }"#,
    ] {
        let error = crate::config_file::parse(invalid).unwrap_err().to_string();
        assert!(error.contains("unresolved_imports.ignore[0]"), "{error}");
    }
}
