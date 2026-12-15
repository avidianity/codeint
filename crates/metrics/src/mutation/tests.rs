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

#[test]
fn parses_optional_column_on_mutant_positions() {
    let report = parse_mutation_report(
        br#"{
            "files": {
                "src/app.ts": {
                    "mutants": [
                        { "status": "Killed", "location": { "start": { "line": 2, "column": 7 } } },
                        { "status": "Survived", "location": { "start": { "line": 4 } } }
                    ]
                }
            }
        }"#,
    )
    .expect("valid report");
    let mutants = &report.files[0].mutants;
    assert_eq!(mutants[0].column, Some(7));
    assert_eq!(mutants[1].column, None);
}

fn apply_single_file_report(
    functions: Vec<Function>,
    source_lines: u32,
    json: &[u8],
) -> Vec<FunctionMutation> {
    let mut models = vec![model_with_file("src/app.ts", source_lines, functions)];
    let report = parse_mutation_report(json).expect("valid report");
    let line_counts = BTreeMap::from([(repo_path("src/app.ts"), source_lines as usize)]);
    apply_mutation_reports(
        &[NamedMutationReport {
            path: "mutation.json".to_owned(),
            report,
        }],
        &mut models,
        &line_counts,
    )
    .expect("apply succeeds");
    models[0]
        .function_mutations
        .get(&repo_path("src/app.ts"))
        .cloned()
        .unwrap_or_default()
}

#[test]
fn sibling_functions_on_same_line_never_double_count_mutants() {
    let functions = vec![
        named_function("first", 1, 1),
        named_function("second", 1, 1),
        named_function("other", 3, 5),
    ];
    let killed_on_shared = apply_single_file_report(
        functions.clone(),
        10,
        br#"{
            "files": {
                "src/app.ts": {
                    "mutants": [
                        { "status": "Killed", "location": { "start": { "line": 1, "column": 10 } } },
                        { "status": "Survived", "location": { "start": { "line": 4, "column": 5 } } }
                    ]
                }
            }
        }"#,
    );
    let total_killed: u32 = killed_on_shared.iter().map(|m| m.killed_mutants).sum();
    let total_surviving: u32 = killed_on_shared.iter().map(|m| m.surviving_mutants).sum();
    assert_eq!(total_killed, 1);
    assert_eq!(total_surviving, 1);
    assert_eq!(killed_on_shared[0].killed_mutants, 1);
    assert_eq!(killed_on_shared[1].total_mutants(), 0);
    assert_eq!(killed_on_shared[2].surviving_mutants, 1);

    let survived_on_shared = apply_single_file_report(
        functions,
        10,
        br#"{
            "files": {
                "src/app.ts": {
                    "mutants": [
                        { "status": "Survived", "location": { "start": { "line": 1, "column": 10 } } },
                        { "status": "Killed", "location": { "start": { "line": 4, "column": 5 } } }
                    ]
                }
            }
        }"#,
    );
    let total_killed: u32 = survived_on_shared.iter().map(|m| m.killed_mutants).sum();
    let total_surviving: u32 = survived_on_shared.iter().map(|m| m.surviving_mutants).sum();
    assert_eq!(total_killed, 1);
    assert_eq!(total_surviving, 1);
}

#[test]
fn conserves_mutant_totals_across_nested_overlapping_and_sibling_layouts() {
    let functions = vec![
        named_function("outer", 1, 20),
        named_function("nested_a", 5, 10),
        named_function("nested_b", 5, 10),
        named_function("overlap_left", 12, 15),
        named_function("overlap_right", 15, 18),
        named_function("single_a", 19, 19),
        named_function("single_b", 19, 19),
    ];
    let applied = apply_single_file_report(
        functions,
        25,
        br#"{
            "files": {
                "src/app.ts": {
                    "mutants": [
                        { "status": "Killed", "location": { "start": { "line": 2 } } },
                        { "status": "Survived", "location": { "start": { "line": 5 } } },
                        { "status": "Killed", "location": { "start": { "line": 7 } } },
                        { "status": "Survived", "location": { "start": { "line": 13 } } },
                        { "status": "Killed", "location": { "start": { "line": 15 } } },
                        { "status": "Survived", "location": { "start": { "line": 17 } } },
                        { "status": "Killed", "location": { "start": { "line": 19 } } },
                        { "status": "Survived", "location": { "start": { "line": 20 } } },
                        { "status": "Ignored", "location": { "start": { "line": 19 } } },
                        { "status": "Killed", "location": { "start": { "line": 24 } } }
                    ]
                }
            }
        }"#,
    );
    let attributed_total: u32 = applied
        .iter()
        .copied()
        .map(FunctionMutation::total_mutants)
        .sum();
    let attributed_killed: u32 = applied.iter().map(|m| m.killed_mutants).sum();
    let attributed_surviving: u32 = applied.iter().map(|m| m.surviving_mutants).sum();
    assert!(attributed_total <= 9);
    assert_eq!(attributed_total, 8);
    assert_eq!(attributed_killed, 4);
    assert_eq!(attributed_surviving, 4);
}
