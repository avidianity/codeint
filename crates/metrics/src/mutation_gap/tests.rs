use std::collections::BTreeMap;

use codeint_model::language::FileModel;
use codeint_model::{FunctionMutation, SourceFile, SourceSet, SourceSetModel};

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
