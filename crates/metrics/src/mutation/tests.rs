use std::collections::BTreeMap;

use codeint_model::language::{FileModel, Function};
use codeint_model::{CodeModel, FunctionMutation, SourceFile, SourceSet};

use crate::test_support::{named_function, repo_path};

use super::{
    MutantOutcome, MutationApplyError, MutationLimits, MutationParseError, NamedMutationReport,
    apply_mutation_reports, parse_mutation_report, parse_mutation_report_with_limits,
};

fn model_with_file(path: &str, source_lines: u32, functions: Vec<Function>) -> CodeModel {
    CodeModel {
        files: vec![SourceFile {
            path: repo_path(path),
            model: FileModel {
                source_set: SourceSet::Production,
                source_lines,
                functions,
                tokens: Vec::new(),
                flagged_lines: Vec::new(),
                hazard_lines: Vec::new(),
                runtime_imports: Vec::new(),
                program_start: false,
                is_tooling_file: false,
                diagnostics: Vec::new(),
                scope_artifact: None,
            },
        }],
        ..CodeModel::default()
    }
}

#[test]
fn parses_standard_mutation_testing_report_schema_statuses() {
    let json = r#"{
        "schemaVersion": "1",
        "files": {
            "src/calc.ts": {
                "language": "typescript",
                "mutants": [
                    { "id": "1", "status": "Killed", "location": { "start": { "line": 2, "column": 1 } } },
                    { "id": "2", "status": "Timeout", "location": { "start": { "line": 3, "column": 1 } } },
                    { "id": "3", "status": "Survived", "location": { "start": { "line": 4, "column": 1 } } },
                    { "id": "4", "status": "NoCoverage", "location": { "start": { "line": 5, "column": 1 } } },
                    { "id": "5", "status": "CompileError", "location": { "start": { "line": 6, "column": 1 } } },
                    { "id": "6", "status": "RuntimeError", "location": { "start": { "line": 7, "column": 1 } } },
                    { "id": "7", "status": "Ignored", "location": { "start": { "line": 8, "column": 1 } } },
                    { "id": "8", "status": "Pending", "location": { "start": { "line": 9, "column": 1 } } }
                ]
            }
        }
    }"#;
    let parsed = parse_mutation_report(json.as_bytes()).expect("valid mutation report");
    assert_eq!(parsed.files.len(), 1);
    let outcomes: Vec<MutantOutcome> = parsed.files[0]
        .mutants
        .iter()
        .map(|mutant| mutant.outcome)
        .collect();
    assert_eq!(
        outcomes,
        vec![
            MutantOutcome::Killed,
            MutantOutcome::Killed,
            MutantOutcome::Survived,
            MutantOutcome::Survived,
            MutantOutcome::Excluded,
            MutantOutcome::Excluded,
            MutantOutcome::Excluded,
            MutantOutcome::Excluded,
        ]
    );
}

#[test]
fn rejects_oversized_invalid_utf8_invalid_json_status_and_zero_line() {
    let err = parse_mutation_report_with_limits(b"{}", MutationLimits { max_bytes: 1 })
        .expect_err("oversized report rejected");
    assert!(matches!(err, MutationParseError::ReportTooLarge { .. }));

    let err = parse_mutation_report(&[0xff, 0xfe]).expect_err("invalid utf-8 rejected");
    assert_eq!(err, MutationParseError::InvalidUtf8);

    let err = parse_mutation_report(b"{ not json").expect_err("invalid json rejected");
    assert!(matches!(err, MutationParseError::InvalidJson { .. }));

    let bad_status =
        r#"{"files":{"a.ts":{"mutants":[{"status":"Unknown","location":{"start":{"line":1}}}]}}}"#;
    let err = parse_mutation_report(bad_status.as_bytes()).expect_err("unknown status rejected");
    assert!(matches!(
        err,
        MutationParseError::InvalidMutantStatus { .. }
    ));

    let zero_line =
        r#"{"files":{"a.ts":{"mutants":[{"status":"Killed","location":{"start":{"line":0}}}]}}}"#;
    let err = parse_mutation_report(zero_line.as_bytes()).expect_err("line 0 rejected");
    assert!(matches!(err, MutationParseError::InvalidMutantLine { .. }));
}

#[test]
fn attributes_mutants_to_innermost_function_and_reports_unmatched_and_out_of_range() {
    let mut models = vec![model_with_file(
        "src/app.ts",
        20,
        vec![
            named_function("outer", 1, 15),
            named_function("inner", 5, 10),
        ],
    )];
    let report = parse_mutation_report(
        br#"{
            "files": {
                "src/app.ts": {
                    "mutants": [
                        { "status": "Killed", "location": { "start": { "line": 3 } } },
                        { "status": "Survived", "location": { "start": { "line": 7 } } },
                        { "status": "CompileError", "location": { "start": { "line": 8 } } }
                    ]
                },
                "src/missing.ts": {
                    "mutants": [
                        { "status": "Survived", "location": { "start": { "line": 1 } } }
                    ]
                }
            }
        }"#,
    )
    .expect("valid report");
    let line_counts = BTreeMap::from([(repo_path("src/app.ts"), 20)]);
    let outcome = apply_mutation_reports(
        &[NamedMutationReport {
            path: "mutation.json".to_owned(),
            report,
        }],
        &mut models,
        &line_counts,
    )
    .expect("apply succeeds");
    assert_eq!(outcome.unmatched_paths, vec!["src/missing.ts".to_owned()]);
    assert_eq!(
        models[0].function_mutations.get(&repo_path("src/app.ts")),
        Some(&vec![
            FunctionMutation {
                surviving_mutants: 0,
                killed_mutants: 1,
            },
            FunctionMutation {
                surviving_mutants: 1,
                killed_mutants: 0,
            },
        ])
    );

    let out_of_range = parse_mutation_report(
        br#"{"files":{"src/app.ts":{"mutants":[{"status":"Killed","location":{"start":{"line":99}}}]}}}"#,
    )
    .expect("valid json");
    let err = apply_mutation_reports(
        &[NamedMutationReport {
            path: "bad.json".to_owned(),
            report: out_of_range,
        }],
        &mut models,
        &line_counts,
    )
    .expect_err("line out of range rejected");
    assert!(matches!(err, MutationApplyError::LineOutOfRange { .. }));
}
