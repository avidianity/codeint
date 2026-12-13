use codeint_model::{
    CodeModel, ImportResolution, RuntimeImport, SourceSet, SourceSetModel, Workspace,
};

use crate::test_support::{empty_source_file, repo_path};
use crate::{ImportCycles, PackageCycleEdge, PackageCycles};

fn workspace_model(members: &[&str], files: &[&str], imports: &[(&str, &str)]) -> SourceSetModel {
    let model = CodeModel {
        workspace: Workspace::new(members.iter().map(|path| repo_path(path))),
        files: files
            .iter()
            .map(|path| empty_source_file(path, SourceSet::Production, 10))
            .collect(),
        runtime_imports: imports
            .iter()
            .map(|(importer, target)| RuntimeImport {
                importer: repo_path(importer),
                specifier: (*target).to_owned(),
                resolution: ImportResolution::Resolved(vec![repo_path(target)]),
            })
            .collect(),
        ..Default::default()
    };
    model.into_source_sets().get(SourceSet::Production).clone()
}

#[test]
fn single_package_workspace_returns_none() {
    let model = workspace_model(
        &[],
        &["src/a.ts", "src/b.ts"],
        &[("src/a.ts", "src/b.ts"), ("src/b.ts", "src/a.ts")],
    );
    assert_eq!(PackageCycles::measure(&model), None);
}

#[test]
fn two_package_cycle_via_non_overlapping_files_detected_when_module_cycles_is_zero() {
    let model = workspace_model(
        &["packages/a", "packages/b"],
        &[
            "packages/a/src/x.ts",
            "packages/a/src/w.ts",
            "packages/b/src/y.ts",
            "packages/b/src/z.ts",
        ],
        &[
            ("packages/a/src/x.ts", "packages/b/src/y.ts"),
            ("packages/b/src/z.ts", "packages/a/src/w.ts"),
        ],
    );

    let module_cycles = ImportCycles::measure(&model);
    assert_eq!(module_cycles.cycles().len(), 0);
    assert_eq!(module_cycles.ratio(), 0.0);

    let package_cycles = PackageCycles::measure(&model).expect("multi-package workspace");
    assert_eq!(package_cycles.packages(), 2);
    assert_eq!(package_cycles.packages_in_package_cycles(), 2);
    assert_eq!(package_cycles.ratio(), 1.0);
    assert_eq!(package_cycles.cycles().len(), 1);

    let cycle = &package_cycles.cycles()[0];
    assert_eq!(cycle.packages(), &["packages/a", "packages/b"]);
    assert_eq!(
        cycle.edges(),
        &[
            PackageCycleEdge {
                from_package: "packages/a".to_owned(),
                to_package: "packages/b".to_owned(),
                from_file: repo_path("packages/a/src/x.ts"),
                to_file: repo_path("packages/b/src/y.ts"),
            },
            PackageCycleEdge {
                from_package: "packages/b".to_owned(),
                to_package: "packages/a".to_owned(),
                from_file: repo_path("packages/b/src/z.ts"),
                to_file: repo_path("packages/a/src/w.ts"),
            },
        ]
    );
}

#[test]
fn acyclic_packages_with_internal_module_cycle_report_zero_package_cycles() {
    let model = workspace_model(
        &["packages/a", "packages/b"],
        &[
            "packages/a/src/one.ts",
            "packages/a/src/two.ts",
            "packages/b/src/lib.ts",
        ],
        &[
            ("packages/a/src/one.ts", "packages/a/src/two.ts"),
            ("packages/a/src/two.ts", "packages/a/src/one.ts"),
            ("packages/a/src/one.ts", "packages/b/src/lib.ts"),
        ],
    );

    let package_cycles = PackageCycles::measure(&model).expect("multi-package workspace");
    assert_eq!(package_cycles.packages(), 2);
    assert_eq!(package_cycles.packages_in_package_cycles(), 0);
    assert_eq!(package_cycles.ratio(), 0.0);
    assert!(package_cycles.cycles().is_empty());
}

#[test]
fn representative_edge_and_finding_id_are_deterministic_regardless_of_import_order() {
    let files = [
        "packages/a/src/a1.ts",
        "packages/a/src/a2.ts",
        "packages/b/src/b1.ts",
        "packages/b/src/b2.ts",
    ];
    let first = workspace_model(
        &["packages/a", "packages/b"],
        &files,
        &[
            ("packages/a/src/a2.ts", "packages/b/src/b2.ts"),
            ("packages/a/src/a1.ts", "packages/b/src/b1.ts"),
            ("packages/b/src/b2.ts", "packages/a/src/a2.ts"),
            ("packages/b/src/b1.ts", "packages/a/src/a1.ts"),
        ],
    );
    let second = workspace_model(
        &["packages/a", "packages/b"],
        &files,
        &[
            ("packages/b/src/b1.ts", "packages/a/src/a1.ts"),
            ("packages/a/src/a1.ts", "packages/b/src/b1.ts"),
            ("packages/b/src/b2.ts", "packages/a/src/a2.ts"),
            ("packages/a/src/a2.ts", "packages/b/src/b2.ts"),
        ],
    );

    let measured_first = PackageCycles::measure(&first).expect("first");
    let measured_second = PackageCycles::measure(&second).expect("second");
    assert_eq!(measured_first, measured_second);
    assert_eq!(
        measured_first.cycles()[0].edges()[0].from_file,
        repo_path("packages/a/src/a1.ts")
    );
    assert_eq!(
        measured_first.cycles()[0].edges()[0].to_file,
        repo_path("packages/b/src/b1.ts")
    );
}
