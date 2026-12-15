use std::collections::BTreeMap;

use codeint_model::language::{FileModel, Function};
use codeint_model::{CodeModel, FunctionMutation, SourceFile, SourceSet, SourceSetModel};

use crate::mutation::{NamedMutationReport, apply_mutation_reports, parse_mutation_report};
use crate::test_support::{named_function, repo_path};

use super::MutationGap;

#[test]
fn returns_none_when_no_mutation_data_present() {
    let model = SourceSetModel::empty(SourceSet::Production);
    assert!(MutationGap::measure(&model).is_none());
}

#[test]
fn measures_surviving_ratio_and_orders_findings_worst_first() {
    let path = repo_path("src/calc.ts");
    let file = SourceFile {
        path: path.clone(),
        model: FileModel {
            source_set: SourceSet::Production,
            source_lines: 20,
            functions: vec![
                named_function("clean", 1, 3),
                named_function("weak", 5, 10),
                named_function("weakest", 12, 18),
            ],
            tokens: Vec::new(),
            flagged_lines: Vec::new(),
            hazard_lines: Vec::new(),
            runtime_imports: Vec::new(),
            program_start: false,
            is_tooling_file: false,
            diagnostics: Vec::new(),
            scope_artifact: None,
        },
    };
    let model = SourceSetModel {
        source_set: SourceSet::Production,
        files: vec![file],
        function_mutations: BTreeMap::from([(
            path,
            vec![
                FunctionMutation {
                    surviving_mutants: 0,
                    killed_mutants: 2,
                },
                FunctionMutation {
                    surviving_mutants: 1,
                    killed_mutants: 1,
                },
                FunctionMutation {
                    surviving_mutants: 3,
                    killed_mutants: 1,
                },
            ],
        )]),
        ..SourceSetModel::empty(SourceSet::Production)
    };
    let measured = MutationGap::measure(&model).expect("mutation gap measured");
    let totals = measured.totals();
    assert_eq!(totals.surviving_mutants, 4);
    assert_eq!(totals.killed_mutants, 4);
    assert_eq!(totals.total_mutants, 8);
    assert_eq!(totals.measured_functions, 3);
    assert_eq!(measured.ratio(), 0.5);
    let names: Vec<Option<&str>> = measured
        .findings()
        .iter()
        .map(|finding| finding.name.as_deref())
        .collect();
    assert_eq!(names, vec![Some("weakest"), Some("weak")]);
}

fn measure_with_report(functions: Vec<Function>, json: &[u8]) -> MutationGap {
    let path = repo_path("src/calc.ts");
    let mut models = vec![CodeModel {
        files: vec![SourceFile {
            path: path.clone(),
            model: FileModel {
                source_set: SourceSet::Production,
                source_lines: 10,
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
    }];
    let report = parse_mutation_report(json).expect("valid mutation report");
    let line_counts = BTreeMap::from([(path, 10)]);
    apply_mutation_reports(
        &[NamedMutationReport {
            path: "mutation.json".to_owned(),
            report,
        }],
        &mut models,
        &line_counts,
    )
    .expect("apply mutation report");
    let code_model = models.pop().expect("code model");
    let source_set_model = SourceSetModel {
        source_set: SourceSet::Production,
        files: code_model.files,
        function_mutations: code_model.function_mutations,
        ..SourceSetModel::empty(SourceSet::Production)
    };
    MutationGap::measure(&source_set_model).expect("mutation gap measured")
}

#[test]
fn shared_line_sibling_functions_preserve_exact_mutation_gap_ratio() {
    let shared_line = vec![
        named_function("left", 1, 1),
        named_function("right", 1, 1),
        named_function("other", 4, 6),
    ];
    let separate_lines = vec![
        named_function("left", 1, 1),
        named_function("right", 2, 2),
        named_function("other", 4, 6),
    ];
    let killed_on_line_one = br#"{
        "files": {
            "src/calc.ts": {
                "mutants": [
                    { "status": "Killed", "location": { "start": { "line": 1 } } },
                    { "status": "Survived", "location": { "start": { "line": 5 } } }
                ]
            }
        }
    }"#;
    let survived_on_line_one = br#"{
        "files": {
            "src/calc.ts": {
                "mutants": [
                    { "status": "Survived", "location": { "start": { "line": 1 } } },
                    { "status": "Killed", "location": { "start": { "line": 5 } } }
                ]
            }
        }
    }"#;

    let shared_killed = measure_with_report(shared_line.clone(), killed_on_line_one);
    let shared_survived = measure_with_report(shared_line, survived_on_line_one);
    let separate_killed = measure_with_report(separate_lines, killed_on_line_one);

    for measured in [&shared_killed, &shared_survived, &separate_killed] {
        assert_eq!(measured.totals().total_mutants, 2);
        assert_eq!(measured.totals().surviving_mutants, 1);
        assert_eq!(measured.totals().killed_mutants, 1);
        assert_eq!(measured.ratio(), 0.5);
    }
}
