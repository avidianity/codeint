use super::{SavedReport, SavedReportError};

#[test]
fn rejects_non_object_json_values() {
    let err = SavedReport::from_json("[1, 2]").expect_err("array is not a saved report");
    assert!(matches!(err, SavedReportError::NotAnObject));
}

#[test]
fn accepts_explicit_schema_version_1() {
    let json = r#"{"schema_version": 1, "files": 0, "source_lines": 0, "source_sets": {}}"#;
    let parsed = SavedReport::from_json(json).expect("schema_version 1 is supported");
    assert!(matches!(parsed, SavedReport::Check(_)));
}

#[test]
fn rejects_unsupported_schema_version_values() {
    let err = SavedReport::from_json(
        r#"{"schema_version": "2.0", "files": 0, "source_lines": 0, "source_sets": {}}"#,
    )
    .expect_err("schema_version 2.0 is unsupported");
    assert!(matches!(
        err,
        SavedReportError::UnsupportedSchemaVersion { .. }
    ));
}

fn rerender_saved_json(raw: &str) -> (SavedReport, serde_json::Value) {
    let parsed = SavedReport::from_json(raw).expect("parse saved report");
    let rendered = parsed
        .render(codeint_config::ReportRenderFormat::Json)
        .expect("render saved json");
    let value: serde_json::Value = serde_json::from_str(&rendered).expect("valid json");
    (parsed, value)
}

#[test]
fn saved_check_and_diff_reports_preserve_metric_versions_across_json_and_toon_round_trips() {
    use codeint_config::{
        Budgets, FindingsShown, RegressionLimits, ReportFormat, ReportRenderFormat,
    };
    use codeint_model::{
        CodeModel, ExternalMetricMeasurement, FileModel, MetricPlugin, MetricPluginError,
        ReferenceRanges, RepoPath, SourceFile, SourceSet,
    };

    use crate::{BaseCommit, CommitMeasurement, DiffReport, Head, MeasuredLanguage, Report};

    struct VersionFourMetric;

    impl MetricPlugin for VersionFourMetric {
        fn key(&self) -> &str {
            "custom_v4"
        }

        fn name(&self) -> &str {
            "Custom v4"
        }

        fn description(&self) -> &str {
            "Test Metric plugin at version 4"
        }

        fn version(&self) -> u32 {
            4
        }

        fn measure(
            &self,
            _model: &CodeModel,
        ) -> Result<ExternalMetricMeasurement, MetricPluginError> {
            Ok(ExternalMetricMeasurement {
                ratio: 0.5,
                numerator: 1.0,
                denominator: 2.0,
                findings: Vec::new(),
            })
        }
    }

    let mut model = CodeModel::default();
    model.files.push(SourceFile {
        path: RepoPath::new("src/app.ts").expect("path"),
        model: FileModel {
            source_set: SourceSet::Production,
            source_lines: 4,
            functions: Vec::new(),
            tokens: Vec::new(),
            flagged_lines: Vec::new(),
            hazard_lines: Vec::new(),
            runtime_imports: Vec::new(),
            program_start: false,
            is_tooling_file: false,
            diagnostics: Vec::new(),
            scope_artifact: None,
        },
    });
    let plugin = VersionFourMetric;
    let plugins: [&dyn MetricPlugin; 1] = [&plugin];
    let budgets = Budgets::default();

    let check = Report::summarize_with_options(
        vec![MeasuredLanguage::new(
            "typescript-javascript",
            model.clone(),
            ReferenceRanges::default(),
            true,
        )],
        Vec::new(),
        crate::ReportOptions {
            metric_plugins: &plugins,
            ..crate::ReportOptions::new(FindingsShown::default(), &budgets)
        },
    )
    .expect("check report");
    let check_json = check.render(ReportFormat::Json).expect("check json");
    let (saved_check, rerendered_check_json) = rerender_saved_json(&check_json);
    assert_eq!(
        rerendered_check_json["source_sets"]["production"]["erosion"]["metric_version"],
        2
    );
    assert_eq!(
        rerendered_check_json["source_sets"]["production"]["verbosity"]["metric_version"],
        3
    );
    assert_eq!(
        rerendered_check_json["source_sets"]["production"]["custom_v4"]["metric_version"],
        4
    );
    let rerendered_check_toon = saved_check
        .render(ReportRenderFormat::Toon)
        .expect("render saved check toon");
    assert!(rerendered_check_toon.contains("metric_version: 2"));
    assert!(rerendered_check_toon.contains("metric_version: 3"));
    assert!(rerendered_check_toon.contains("metric_version: 4"));

    let mut legacy_check: serde_json::Value =
        serde_json::from_str(&check_json).expect("parse check json");
    for metric in [
        "erosion",
        "cognitive_complexity",
        "duplication",
        "verbosity",
        "import_cycles",
        "custom_v4",
    ] {
        legacy_check["source_sets"]["production"][metric]
            .as_object_mut()
            .expect("metric object")
            .remove("metric_version");
    }
    legacy_check["source_sets"]["production"]["verbosity"]
        .as_object_mut()
        .expect("verbosity object")
        .insert("clone_lines".to_owned(), serde_json::json!(5));
    let (_, legacy_rerendered) = rerender_saved_json(&legacy_check.to_string());
    assert_eq!(
        legacy_rerendered["source_sets"]["production"]["erosion"]["metric_version"],
        1
    );
    assert_eq!(
        legacy_rerendered["source_sets"]["production"]["verbosity"]["metric_version"],
        1
    );

    let plugin_options = crate::CommitMeasurementOptions {
        metric_plugins: &plugins,
        ..crate::CommitMeasurementOptions::default()
    };
    let base_measurement = CommitMeasurement::of_languages(vec![model.clone()], plugin_options)
        .expect("base measurement");
    let head_measurement =
        CommitMeasurement::of_languages(vec![model], plugin_options).expect("head measurement");
    let diff = DiffReport::compare(
        BaseCommit {
            git_ref: "main".to_owned(),
            merge_base: "abc".to_owned(),
        },
        Head::WorkingTree,
        base_measurement,
        head_measurement,
        FindingsShown::default(),
        &budgets,
        &RegressionLimits::default(),
    );
    let diff_json = diff.render(ReportFormat::Json).expect("diff json");
    let (_, rerendered_diff) = rerender_saved_json(&diff_json);
    assert_eq!(
        rerendered_diff["source_sets"]["production"]["erosion"]["metric_version"],
        2
    );
    assert_eq!(
        rerendered_diff["source_sets"]["production"]["custom_v4"]["metric_version"],
        4
    );
}

#[test]
fn saved_report_deserializes_legacy_sql_schemas_and_rejected_statements_into_generic_keys() {
    let historical = serde_json::json!({
        "files": 2,
        "source_lines": 10,
        "source_sets": {},
        "rejected_statements": [
            { "path": "queries/mixed.sql", "line": 2, "dialect": "generic SQL" }
        ],
        "sql_schemas": [
            { "package": "packages/billing", "dialect": "postgresql", "tables": 3 }
        ]
    })
    .to_string();

    let (saved, rerendered) = rerender_saved_json(&historical);
    assert!(rerendered.get("rejected_statements").is_none());
    assert!(rerendered.get("sql_schemas").is_none());
    assert_eq!(
        rerendered["file_diagnostics"][0]["path"],
        "queries/mixed.sql"
    );
    assert_eq!(rerendered["file_diagnostics"][0]["line"], 2);
    assert_eq!(
        rerendered["file_diagnostics"][0]["kind"],
        "rejected-statement"
    );
    assert_eq!(
        rerendered["file_diagnostics"][0]["message"],
        "could not parse statement as generic SQL"
    );
    assert_eq!(rerendered["scope_summaries"][0]["language"], "sql");
    assert_eq!(
        rerendered["scope_summaries"][0]["package"],
        "packages/billing"
    );
    assert_eq!(rerendered["scope_summaries"][0]["dialect"], "postgresql");
    assert_eq!(rerendered["scope_summaries"][0]["kind"], "sql-schema");
    assert_eq!(rerendered["scope_summaries"][0]["fields"]["tables"], "3");

    let text = saved
        .render(codeint_config::ReportRenderFormat::Text)
        .expect("render text");
    assert!(text.contains("file diagnostics (1)"));
    assert!(text.contains("scope summaries:"));

    let markdown = saved
        .render(codeint_config::ReportRenderFormat::Markdown)
        .expect("render markdown");
    assert!(markdown.contains("## Scope summaries"));
    assert!(markdown.contains("## File diagnostics"));
}

#[test]
fn saved_report_rejects_malformed_or_non_array_legacy_sql_fields() {
    let invalid_payloads = [
        serde_json::json!({
            "files": 1,
            "source_lines": 1,
            "source_sets": {},
            "rejected_statements": "not-an-array"
        }),
        serde_json::json!({
            "files": 1,
            "source_lines": 1,
            "source_sets": {},
            "rejected_statements": [{ "path": "a.sql" }]
        }),
        serde_json::json!({
            "files": 1,
            "source_lines": 1,
            "source_sets": {},
            "sql_schemas": { "dialect": "postgresql" }
        }),
        serde_json::json!({
            "files": 1,
            "source_lines": 1,
            "source_sets": {},
            "sql_schemas": [{ "dialect": "postgresql" }]
        }),
    ];
    for payload in invalid_payloads {
        let err = SavedReport::from_json(&payload.to_string())
            .expect_err("malformed legacy payload must be rejected");
        assert!(
            matches!(err, SavedReportError::InvalidPayload { kind: "check", .. }),
            "unexpected error for {payload}: {err}"
        );
    }
}
