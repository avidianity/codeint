use codeint_model::{ImportResolution, RuntimeImport, SourceSet, SourceSetModel, Workspace};

use super::UnresolvedImports;
use crate::test_support::{empty_source_file, repo_path};

fn unresolved_edge(importer: &str, specifier: &str, reason: &str) -> RuntimeImport {
    RuntimeImport {
        importer: repo_path(importer),
        specifier: specifier.to_owned(),
        resolution: ImportResolution::Unresolved {
            reason: reason.to_owned(),
        },
    }
}

fn model_with_imports(imports: Vec<RuntimeImport>) -> SourceSetModel {
    SourceSetModel {
        source_set: SourceSet::Production,
        files: vec![
            empty_source_file("src/a.ts", SourceSet::Production, 10),
            empty_source_file("src/b.ts", SourceSet::Production, 10),
        ],
        workspace: Workspace::default(),
        runtime_imports: imports,
        type_only_imports: Vec::new(),
        file_dependency_owners: Default::default(),
        languages: Default::default(),
        function_mutations: Default::default(),
        function_token_spans: Default::default(),
        suppressions: Default::default(),
    }
}

#[test]
fn measures_unresolved_imports_with_stable_ids_and_ratio() {
    let model = model_with_imports(vec![
        unresolved_edge("src/b.ts", "./missing-b", "not found"),
        RuntimeImport {
            importer: repo_path("src/a.ts"),
            specifier: "./present".to_owned(),
            resolution: ImportResolution::Resolved(vec![repo_path("src/b.ts")]),
        },
        unresolved_edge("src/a.ts", "./missing-a", "not found"),
        RuntimeImport {
            importer: repo_path("src/a.ts"),
            specifier: "fs".to_owned(),
            resolution: ImportResolution::Builtin,
        },
    ]);

    let measured = UnresolvedImports::measure(&model);
    assert_eq!(measured.runtime_imports(), 4);
    assert_eq!(measured.unresolved_count(), 2);
    assert!((measured.ratio() - 0.5).abs() < 1e-12);
    assert_eq!(measured.findings()[0].importer, repo_path("src/a.ts"));
    assert_eq!(measured.findings()[0].specifier, "./missing-a");
    assert_eq!(measured.findings()[1].importer, repo_path("src/b.ts"));
    assert_eq!(measured.findings()[1].specifier, "./missing-b");
    assert_ne!(measured.findings()[0].id, measured.findings()[1].id);

    let reworded = model_with_imports(vec![unresolved_edge(
        "src/a.ts",
        "./missing-a",
        "different reason wording",
    )]);
    assert_eq!(
        UnresolvedImports::measure(&reworded).findings()[0].id,
        measured.findings()[0].id
    );
}

#[test]
fn ignore_predicate_excludes_matching_specifiers_and_keeps_denominator_safe() {
    let model = model_with_imports(vec![
        unresolved_edge("src/a.ts", "virtual:pwa", "virtual module"),
        unresolved_edge("src/a.ts", "./missing", "not found"),
    ]);

    let measured =
        UnresolvedImports::measure_with_ignore(&model, |spec| spec.starts_with("virtual:"));
    assert_eq!(measured.runtime_imports(), 2);
    assert_eq!(measured.unresolved_count(), 1);
    assert_eq!(measured.findings()[0].specifier, "./missing");
    assert!((measured.ratio() - 0.5).abs() < 1e-12);
    assert_eq!(
        measured
            .finding_counts_by_file()
            .get(&repo_path("src/a.ts")),
        Some(&1)
    );
}

#[test]
fn empty_imports_has_zero_ratio() {
    let measured = UnresolvedImports::measure(&model_with_imports(Vec::new()));
    assert_eq!(measured.runtime_imports(), 0);
    assert_eq!(measured.unresolved_count(), 0);
    assert_eq!(measured.ratio(), 0.0);
}
