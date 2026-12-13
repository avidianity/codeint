use codeint_model::{
    CodeModel, DependencyManifest, FileModel, ImportResolution, RepoPath, RuntimeImport,
    SourceFile, SourceSet, Workspace,
};

use super::{OrphanFileKind, OrphanFiles};

fn repo_path(text: &str) -> RepoPath {
    RepoPath::new(text).expect("valid repo path")
}

fn source_file(name: &str, source_set: SourceSet) -> SourceFile {
    SourceFile {
        path: repo_path(name),
        model: FileModel {
            source_set,
            source_lines: 5,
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
    }
}

fn build_model(
    files: &[(&str, SourceSet)],
    edges: &[(&str, &str)],
    workspace_members: &[&str],
) -> CodeModel {
    CodeModel {
        files: files
            .iter()
            .map(|(name, set)| source_file(name, *set))
            .collect(),
        runtime_imports: edges
            .iter()
            .map(|(from, to)| RuntimeImport {
                importer: repo_path(from),
                specifier: format!("./{to}"),
                resolution: ImportResolution::Resolved(vec![repo_path(to)]),
            })
            .collect(),
        workspace: Workspace::new(workspace_members.iter().copied().map(repo_path)),
        ..CodeModel::default()
    }
}

fn production_model(files: &[&str], edges: &[(&str, &str)]) -> CodeModel {
    workspace_production_model(files, edges, &[])
}

fn workspace_production_model(
    files: &[&str],
    edges: &[(&str, &str)],
    workspace_members: &[&str],
) -> CodeModel {
    let entries: Vec<(&str, SourceSet)> = files
        .iter()
        .map(|name| (*name, SourceSet::Production))
        .collect();
    build_model(&entries, edges, workspace_members)
}

fn orphan_paths(measured: &OrphanFiles) -> Vec<&str> {
    measured
        .findings()
        .iter()
        .map(|finding| finding.path.as_str())
        .collect()
}

#[test]
fn detects_live_unreferenced_and_test_only_production_files() {
    let model = build_model(
        &[
            ("src/index.ts", SourceSet::Production),
            ("src/live.ts", SourceSet::Production),
            ("src/deep.ts", SourceSet::Production),
            ("src/dead.ts", SourceSet::Production),
            ("src/test_only.ts", SourceSet::Production),
            ("src/test_only_dep.ts", SourceSet::Production),
            ("src/test_only.test.ts", SourceSet::Test),
            ("src/live.test.ts", SourceSet::Test),
        ],
        &[
            ("src/index.ts", "src/live.ts"),
            ("src/live.ts", "src/deep.ts"),
            ("src/test_only.test.ts", "src/test_only.ts"),
            ("src/test_only.ts", "src/test_only_dep.ts"),
            ("src/live.test.ts", "src/live.ts"),
        ],
        &[],
    );

    let measured = OrphanFiles::measure(&model, &[repo_path("src/index.ts")])
        .expect("entry point activates orphan-file detection");

    assert_eq!(measured.evaluated_files(), 6);
    assert_eq!(measured.entry_points(), &[repo_path("src/index.ts")]);
    assert_eq!(measured.unreferenced_count(), 1);
    assert_eq!(measured.test_only_count(), 2);
    assert_eq!(measured.findings().len(), 3);
    assert!((measured.ratio() - 0.5).abs() < 1e-9);

    let summary: Vec<(&str, OrphanFileKind, Vec<&str>)> = measured
        .findings()
        .iter()
        .map(|f| {
            (
                f.path.as_str(),
                f.kind,
                f.test_importers.iter().map(RepoPath::as_str).collect(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            ("src/dead.ts", OrphanFileKind::Unreferenced, vec![]),
            (
                "src/test_only.ts",
                OrphanFileKind::TestOnly,
                vec!["src/test_only.test.ts"],
            ),
            (
                "src/test_only_dep.ts",
                OrphanFileKind::TestOnly,
                vec!["src/test_only.test.ts"],
            ),
        ]
    );
    assert!(
        measured.findings()[1]
            .message
            .contains("only imported by tests")
    );
}

#[test]
fn reachable_import_cycle_is_live_while_unreachable_import_cycle_is_orphan() {
    let model = production_model(
        &[
            "src/main.ts",
            "src/live_a.ts",
            "src/live_b.ts",
            "src/dead_a.ts",
            "src/dead_b.ts",
        ],
        &[
            ("src/main.ts", "src/live_a.ts"),
            ("src/live_a.ts", "src/live_b.ts"),
            ("src/live_b.ts", "src/live_a.ts"),
            ("src/dead_a.ts", "src/dead_b.ts"),
            ("src/dead_b.ts", "src/dead_a.ts"),
        ],
    );

    let measured = OrphanFiles::measure(&model, &[repo_path("src/main.ts")])
        .expect("entry point activates detection");

    assert_eq!(
        orphan_paths(&measured),
        vec!["src/dead_a.ts", "src/dead_b.ts"]
    );
    assert_eq!(measured.unreferenced_count(), 2);
    assert_eq!(measured.test_only_count(), 0);
}

#[test]
fn stays_silently_inactive_when_zero_entry_points_exist() {
    let model = build_model(
        &[
            ("src/a.ts", SourceSet::Production),
            ("src/b.ts", SourceSet::Production),
            ("src/a.test.ts", SourceSet::Test),
        ],
        &[("src/a.test.ts", "src/a.ts")],
        &[],
    );

    assert!(OrphanFiles::measure(&model, &[]).is_none());
    assert!(OrphanFiles::measure(&model, &[repo_path("src/missing.ts")]).is_none());
    assert!(OrphanFiles::measure(&model, &[repo_path("src/a.test.ts")]).is_none());
}

#[test]
fn excludes_generated_and_vendored_source_sets() {
    let model = build_model(
        &[
            ("src/index.ts", SourceSet::Production),
            ("src/orphan.ts", SourceSet::Production),
            ("src/schema.g.ts", SourceSet::Generated),
            ("vendor/lib.ts", SourceSet::Vendored),
        ],
        &[],
        &[],
    );

    let measured = OrphanFiles::measure(&model, &[repo_path("src/index.ts")])
        .expect("entry point activates detection");

    assert_eq!(measured.evaluated_files(), 2);
    assert_eq!(orphan_paths(&measured), vec!["src/orphan.ts"]);
}

#[test]
fn generated_and_vendored_entry_points_do_not_activate_orphan_detection() {
    let single = build_model(
        &[
            ("app/main.ts", SourceSet::Production),
            ("app/util.ts", SourceSet::Production),
            ("app/types.g.ts", SourceSet::Generated),
            ("vendor/pkg.ts", SourceSet::Vendored),
        ],
        &[],
        &[],
    );
    for candidates in [
        vec![repo_path("app/types.g.ts")],
        vec![repo_path("vendor/pkg.ts")],
        vec![repo_path("app/types.g.ts"), repo_path("vendor/pkg.ts")],
    ] {
        assert!(OrphanFiles::measure(&single, &candidates).is_none());
    }

    let workspace = build_model(
        &[
            ("mods/web/main.ts", SourceSet::Production),
            ("mods/web/unused.ts", SourceSet::Production),
            ("mods/gen/service.ts", SourceSet::Production),
            ("mods/gen/router.g.ts", SourceSet::Generated),
            ("mods/gen/vendor/entry.ts", SourceSet::Vendored),
        ],
        &[],
        &["mods/web", "mods/gen"],
    );
    let measured = OrphanFiles::measure(
        &workspace,
        &[
            repo_path("mods/web/main.ts"),
            repo_path("mods/gen/router.g.ts"),
            repo_path("mods/gen/vendor/entry.ts"),
        ],
    )
    .expect("production root activates detection");

    assert_eq!(
        (
            measured.entry_points(),
            measured.evaluated_files(),
            orphan_paths(&measured),
        ),
        (
            &[repo_path("mods/web/main.ts")][..],
            2,
            vec!["mods/web/unused.ts"],
        )
    );
}

#[test]
fn traverses_cross_package_imports_and_skips_unrooted_isolated_packages() {
    let model = build_model(
        &[
            ("packages/app/src/index.ts", SourceSet::Production),
            ("packages/lib/src/used.ts", SourceSet::Production),
            ("packages/lib/src/unused.ts", SourceSet::Production),
            ("packages/site/pages/home.ts", SourceSet::Production),
            ("packages/site/pages/about.ts", SourceSet::Production),
        ],
        &[("packages/app/src/index.ts", "packages/lib/src/used.ts")],
        &["packages/app", "packages/lib", "packages/site"],
    );

    let measured = OrphanFiles::measure(&model, &[repo_path("packages/app/src/index.ts")])
        .expect("entry point in app activates detection");

    assert_eq!(measured.evaluated_files(), 3);
    assert_eq!(orphan_paths(&measured), vec!["packages/lib/src/unused.ts"]);

    let lib_only =
        OrphanFiles::measure_filtered(&model, &[repo_path("packages/app/src/index.ts")], |path| {
            path.as_str().starts_with("packages/lib/")
        })
        .expect("lib package stays active via cross-package import");
    assert_eq!(lib_only.evaluated_files(), 2);
    assert_eq!(lib_only.findings().len(), 1);
    assert_eq!(
        lib_only.findings()[0].path.as_str(),
        "packages/lib/src/unused.ts"
    );
}

#[test]
fn assigns_stable_finding_ids_and_merges_across_languages() {
    let ts_model = build_model(
        &[
            ("web/index.ts", SourceSet::Production),
            ("web/dead.ts", SourceSet::Production),
        ],
        &[],
        &[],
    );
    let py_model = build_model(
        &[
            ("api/main.py", SourceSet::Production),
            ("api/dead.py", SourceSet::Production),
        ],
        &[],
        &[],
    );

    let first_ts = OrphanFiles::measure(&ts_model, &[repo_path("web/index.ts")]).expect("ts");
    let second_ts = OrphanFiles::measure(&ts_model, &[repo_path("web/index.ts")]).expect("ts");
    assert_eq!(first_ts.findings()[0].id, second_ts.findings()[0].id);

    let py = OrphanFiles::measure(&py_model, &[repo_path("api/main.py")]).expect("py");
    assert_ne!(first_ts.findings()[0].id, py.findings()[0].id);

    let merged = OrphanFiles::merge([first_ts, py]).expect("merged");
    assert_eq!(merged.evaluated_files(), 4);
    assert_eq!(merged.findings().len(), 2);
    assert_eq!(merged.findings()[0].path.as_str(), "api/dead.py");
    assert_eq!(merged.findings()[1].path.as_str(), "web/dead.ts");
    assert!((merged.ratio() - 0.5).abs() < 1e-9);
}

fn mark_tooling_files(model: &mut CodeModel, paths: &[&str]) {
    for file in &mut model.files {
        if paths.contains(&file.path.as_str()) {
            file.model.is_tooling_file = true;
        }
    }
}

#[test]
fn excludes_non_runtime_tooling_files_from_orphan_evaluation_while_keeping_runtime_orphans() {
    let mut model = workspace_production_model(
        &[
            "packages/tools/src/index.ts",
            "packages/tools/src/dead.ts",
            "packages/tools/app/app.config.ts",
            "packages/tools/scripts/release.ts",
            "packages/tools/vite.config.ts",
            "scripts/release.ts",
            "docs/conf.py",
            "examples/demo.dart",
            "vite.config.ts",
            ".github/scripts/check.mjs",
        ],
        &[],
        &["packages/tools"],
    );
    mark_tooling_files(
        &mut model,
        &["packages/tools/vite.config.ts", "vite.config.ts"],
    );

    let measured = OrphanFiles::measure(&model, &[repo_path("packages/tools/src/index.ts")])
        .expect("production root activates detection");

    assert_eq!(measured.evaluated_files(), 3);
    assert_eq!(
        orphan_paths(&measured),
        vec![
            "packages/tools/app/app.config.ts",
            "packages/tools/src/dead.ts"
        ]
    );
}

fn dep_manifest(package_root: &str, path: &str) -> DependencyManifest {
    DependencyManifest {
        package_root: package_root.to_owned(),
        path: repo_path(path),
    }
}

fn assert_tooling_entry_ignored(
    model: &CodeModel,
    runtime_entry: &str,
    tooling_entries: &[&str],
    expected_dead: &str,
) {
    let tooling_paths: Vec<RepoPath> = tooling_entries.iter().copied().map(repo_path).collect();
    assert!(OrphanFiles::measure(model, &tooling_paths).is_none());

    let mut all_entries = vec![repo_path(runtime_entry)];
    all_entries.extend(tooling_paths);
    let measured =
        OrphanFiles::measure(model, &all_entries).expect("runtime entry point activates detection");
    assert_eq!(measured.entry_points(), &[repo_path(runtime_entry)]);
    assert_eq!(measured.evaluated_files(), 2);
    assert_eq!(orphan_paths(&measured), vec![expected_dead]);
}

#[test]
fn tooling_entry_points_do_not_activate_orphan_detection_or_keep_dead_runtime_files_live() {
    let dart_model = production_model(
        &[
            "lib/main.dart",
            "lib/dead.dart",
            "examples/demo/lib/main.dart",
            "scripts/cli.ts",
        ],
        &[("examples/demo/lib/main.dart", "lib/dead.dart")],
    );
    assert_tooling_entry_ignored(
        &dart_model,
        "lib/main.dart",
        &["examples/demo/lib/main.dart", "scripts/cli.ts"],
        "lib/dead.dart",
    );

    let workspace = workspace_production_model(
        &[
            "packages/core/src/index.ts",
            "packages/core/src/dead.ts",
            "packages/core/scripts/cli.ts",
        ],
        &[("packages/core/scripts/cli.ts", "packages/core/src/dead.ts")],
        &["packages/core"],
    );
    assert_tooling_entry_ignored(
        &workspace,
        "packages/core/src/index.ts",
        &["packages/core/scripts/cli.ts"],
        "packages/core/src/dead.ts",
    );
}

#[test]
fn excludes_non_workspace_subdirectory_manifest_tooling_files_from_orphans() {
    let mut model = production_model(
        &[
            "frontend/src/index.ts",
            "frontend/src/dead.ts",
            "frontend/vite.config.ts",
            "frontend/scripts/release.ts",
            "pkgs/foo/lib/main.dart",
            "pkgs/foo/lib/dead.dart",
            "pkgs/foo/tool/jnigen.dart",
        ],
        &[],
    );
    model.dependency_manifests = vec![
        dep_manifest("frontend", "frontend/package.json"),
        dep_manifest("pkgs/foo", "pkgs/foo/pubspec.yaml"),
    ];
    mark_tooling_files(
        &mut model,
        &["frontend/vite.config.ts", "pkgs/foo/tool/jnigen.dart"],
    );

    let measured = OrphanFiles::measure(
        &model,
        &[
            repo_path("frontend/src/index.ts"),
            repo_path("pkgs/foo/lib/main.dart"),
        ],
    )
    .expect("runtime entry points activate detection");

    assert_eq!(measured.evaluated_files(), 4);
    assert_eq!(
        orphan_paths(&measured),
        vec!["frontend/src/dead.ts", "pkgs/foo/lib/dead.dart"]
    );
}

#[test]
fn excludes_nested_example_subpackage_from_orphan_roots_and_evaluated_files() {
    let mut model = production_model(
        &[
            "pkgs/foo/lib/main.dart",
            "pkgs/foo/lib/dead.dart",
            "pkgs/foo/example/lib/main.dart",
        ],
        &[("pkgs/foo/example/lib/main.dart", "pkgs/foo/lib/dead.dart")],
    );
    model.dependency_manifests = vec![
        dep_manifest("pkgs/foo", "pkgs/foo/pubspec.yaml"),
        dep_manifest("pkgs/foo/example", "pkgs/foo/example/pubspec.yaml"),
    ];
    mark_tooling_files(&mut model, &["pkgs/foo/example/lib/main.dart"]);

    assert_tooling_entry_ignored(
        &model,
        "pkgs/foo/lib/main.dart",
        &["pkgs/foo/example/lib/main.dart"],
        "pkgs/foo/lib/dead.dart",
    );
}

#[test]
fn explicit_entry_points_override_tooling_file_exclusion_and_keep_imported_files_live() {
    let mut model = production_model(
        &[
            "src/index.ts",
            "src/dead.ts",
            "src/script_helper.ts",
            "src/config_helper.ts",
            "scripts/worker.ts",
            "custom.config.ts",
        ],
        &[
            ("scripts/worker.ts", "src/script_helper.ts"),
            ("custom.config.ts", "src/config_helper.ts"),
        ],
    );
    mark_tooling_files(&mut model, &["custom.config.ts"]);

    let discovered = OrphanFiles::measure(
        &model,
        &[
            repo_path("src/index.ts"),
            repo_path("scripts/worker.ts"),
            repo_path("custom.config.ts"),
        ],
    )
    .expect("runtime entry point activates detection");
    assert_eq!(discovered.entry_points(), &[repo_path("src/index.ts")]);
    assert_eq!(discovered.evaluated_files(), 4);
    assert_eq!(
        orphan_paths(&discovered),
        vec![
            "src/config_helper.ts",
            "src/dead.ts",
            "src/script_helper.ts"
        ]
    );

    let overridden = OrphanFiles::measure_with_explicit_entry_points(
        &model,
        &[repo_path("src/index.ts")],
        &[
            repo_path("scripts/worker.ts"),
            repo_path("custom.config.ts"),
        ],
    )
    .expect("explicit tooling entry points override exclusion");
    assert_eq!(
        overridden.entry_points(),
        &[
            repo_path("custom.config.ts"),
            repo_path("scripts/worker.ts"),
            repo_path("src/index.ts"),
        ]
    );
    assert_eq!(overridden.evaluated_files(), 6);
    assert_eq!(orphan_paths(&overridden), vec!["src/dead.ts"]);
}

#[test]
fn multi_file_resolved_imports_mark_all_targets_and_transitive_folders_reachable() {
    let mut model = build_model(
        &[
            ("app/main.fld", SourceSet::Production),
            ("core/alpha.fld", SourceSet::Production),
            ("core/beta.fld", SourceSet::Production),
            ("core/alpha_test.fld", SourceSet::Test),
            ("nested/first.fld", SourceSet::Production),
            ("nested/second.fld", SourceSet::Production),
            ("solo/only.fld", SourceSet::Production),
            ("unused/orphan_a.fld", SourceSet::Production),
            ("unused/orphan_b.fld", SourceSet::Production),
            ("helpers/mock_a.fld", SourceSet::Production),
            ("helpers/mock_b.fld", SourceSet::Production),
            ("helpers_deep/deep_a.fld", SourceSet::Production),
            ("helpers_deep/deep_b.fld", SourceSet::Production),
            ("tests/suite_test.fld", SourceSet::Test),
        ],
        &[],
        &[],
    );
    let multi_import = |importer: &str, specifier: &str, targets: &[&str]| RuntimeImport {
        importer: repo_path(importer),
        specifier: specifier.to_owned(),
        resolution: ImportResolution::Resolved(targets.iter().copied().map(repo_path).collect()),
    };
    model.runtime_imports = vec![
        multi_import(
            "app/main.fld",
            "core",
            &["core/alpha.fld", "core/alpha_test.fld", "core/beta.fld"],
        ),
        multi_import("app/main.fld", "solo", &["solo/only.fld"]),
        multi_import(
            "core/beta.fld",
            "nested",
            &["nested/first.fld", "nested/second.fld"],
        ),
        multi_import(
            "core/alpha_test.fld",
            "helpers",
            &["helpers/mock_a.fld", "helpers/mock_b.fld"],
        ),
        multi_import(
            "tests/suite_test.fld",
            "helpers",
            &["helpers/mock_a.fld", "helpers/mock_b.fld"],
        ),
        multi_import(
            "helpers/mock_b.fld",
            "helpers_deep",
            &["helpers_deep/deep_a.fld", "helpers_deep/deep_b.fld"],
        ),
    ];

    let measured = OrphanFiles::measure(&model, &[repo_path("app/main.fld")])
        .expect("entry point activates orphan-file detection");

    assert_eq!(measured.evaluated_files(), 12);
    assert_eq!(measured.entry_points(), &[repo_path("app/main.fld")]);
    assert_eq!(measured.unreferenced_count(), 2);
    assert_eq!(measured.test_only_count(), 4);

    let expected_importers: &[&str] = &["core/alpha_test.fld", "tests/suite_test.fld"];
    let expected: Vec<(&str, OrphanFileKind, &[&str])> = vec![
        (
            "helpers/mock_a.fld",
            OrphanFileKind::TestOnly,
            expected_importers,
        ),
        (
            "helpers/mock_b.fld",
            OrphanFileKind::TestOnly,
            expected_importers,
        ),
        (
            "helpers_deep/deep_a.fld",
            OrphanFileKind::TestOnly,
            expected_importers,
        ),
        (
            "helpers_deep/deep_b.fld",
            OrphanFileKind::TestOnly,
            expected_importers,
        ),
        ("unused/orphan_a.fld", OrphanFileKind::Unreferenced, &[]),
        ("unused/orphan_b.fld", OrphanFileKind::Unreferenced, &[]),
    ];
    let summary: Vec<(&str, OrphanFileKind, Vec<&str>)> = measured
        .findings()
        .iter()
        .map(|finding| {
            (
                finding.path.as_str(),
                finding.kind,
                finding
                    .test_importers
                    .iter()
                    .map(RepoPath::as_str)
                    .collect(),
            )
        })
        .collect();
    assert_eq!(
        summary
            .iter()
            .map(|(path, kind, importers)| (*path, *kind, importers.as_slice()))
            .collect::<Vec<_>>(),
        expected
    );
}

fn tagged_files<'a>(prod: &[&'a str], tests: &[&'a str]) -> Vec<(&'a str, SourceSet)> {
    prod.iter()
        .map(|&path| (path, SourceSet::Production))
        .chain(tests.iter().map(|&path| (path, SourceSet::Test)))
        .collect()
}

#[test]
fn linear_test_only_traversal_handles_cycles_diamonds_direct_precedence_and_deep_chains() {
    let files = tagged_files(
        &[
            "src/entry.ts",
            "src/direct_and_upstream.ts",
            "src/direct_and_downstream.ts",
            "src/leaf_after_both.ts",
            "src/cycle_a.ts",
            "src/cycle_b.ts",
            "src/cycle_tail.ts",
        ],
        &["tests/t1.test.ts", "tests/t2.test.ts", "tests/t3.test.ts"],
    );
    let model = build_model(
        &files,
        &[
            ("tests/t1.test.ts", "src/direct_and_upstream.ts"),
            ("src/direct_and_upstream.ts", "src/direct_and_downstream.ts"),
            ("tests/t2.test.ts", "src/direct_and_downstream.ts"),
            ("src/direct_and_downstream.ts", "src/leaf_after_both.ts"),
            ("tests/t3.test.ts", "src/cycle_a.ts"),
            ("src/cycle_a.ts", "src/cycle_b.ts"),
            ("src/cycle_b.ts", "src/cycle_a.ts"),
            ("src/cycle_b.ts", "src/cycle_tail.ts"),
        ],
        &[],
    );

    let measured = OrphanFiles::measure(&model, &[repo_path("src/entry.ts")])
        .expect("entry point activates orphan-file detection");

    let mut summary = Vec::new();
    for finding in measured.findings() {
        let importers: Vec<&str> = finding
            .test_importers
            .iter()
            .map(RepoPath::as_str)
            .collect();
        summary.push((finding.path.as_str(), finding.kind, importers));
    }
    assert_eq!(
        summary,
        vec![
            (
                "src/cycle_a.ts",
                OrphanFileKind::TestOnly,
                vec!["tests/t3.test.ts"],
            ),
            (
                "src/cycle_b.ts",
                OrphanFileKind::TestOnly,
                vec!["tests/t3.test.ts"],
            ),
            (
                "src/cycle_tail.ts",
                OrphanFileKind::TestOnly,
                vec!["tests/t3.test.ts"],
            ),
            (
                "src/direct_and_downstream.ts",
                OrphanFileKind::TestOnly,
                vec!["tests/t2.test.ts"],
            ),
            (
                "src/direct_and_upstream.ts",
                OrphanFileKind::TestOnly,
                vec!["tests/t1.test.ts"],
            ),
            (
                "src/leaf_after_both.ts",
                OrphanFileKind::TestOnly,
                vec!["tests/t1.test.ts", "tests/t2.test.ts"],
            ),
        ]
    );
}

#[test]
fn linear_test_only_traversal_handles_deep_chain_without_stack_overflow() {
    let depth = 1_500usize;
    let mut files = vec![
        ("src/entry.ts".to_owned(), SourceSet::Production),
        ("tests/root.test.ts".to_owned(), SourceSet::Test),
    ];
    for idx in 0..depth {
        files.push((format!("src/node_{idx:04}.ts"), SourceSet::Production));
    }
    let mut edges = vec![(
        "tests/root.test.ts".to_owned(),
        "src/node_0000.ts".to_owned(),
    )];
    for idx in 0..(depth - 1) {
        edges.push((
            format!("src/node_{idx:04}.ts"),
            format!("src/node_{:04}.ts", idx + 1),
        ));
    }
    let file_refs: Vec<(&str, SourceSet)> = files
        .iter()
        .map(|(name, set)| (name.as_str(), *set))
        .collect();
    let edge_refs: Vec<(&str, &str)> = edges
        .iter()
        .map(|(from, to)| (from.as_str(), to.as_str()))
        .collect();
    let model = build_model(&file_refs, &edge_refs, &[]);

    let measured = OrphanFiles::measure(&model, &[repo_path("src/entry.ts")])
        .expect("entry point activates orphan-file detection");

    assert_eq!(measured.test_only_count(), depth);
    assert_eq!(measured.unreferenced_count(), 0);
    let last = measured.findings().last().expect("deepest orphan");
    assert_eq!(last.path.as_str(), format!("src/node_{:04}.ts", depth - 1));
    assert_eq!(last.test_importers, vec![repo_path("tests/root.test.ts")]);
}

#[test]
fn type_only_imports_make_modules_reachable_for_orphan_files_but_not_import_cycles() {
    let mut model = build_model(
        &[
            ("src/index.ts", SourceSet::Production),
            ("src/types.ts", SourceSet::Production),
            ("src/base.ts", SourceSet::Production),
            ("src/test_types.ts", SourceSet::Production),
            ("src/dead.ts", SourceSet::Production),
            ("src/app.test.ts", SourceSet::Test),
        ],
        &[],
        &[],
    );
    model.type_only_imports = vec![
        RuntimeImport {
            importer: repo_path("src/index.ts"),
            specifier: "./types".to_owned(),
            resolution: ImportResolution::Resolved(vec![repo_path("src/types.ts")]),
        },
        RuntimeImport {
            importer: repo_path("src/types.ts"),
            specifier: "./base".to_owned(),
            resolution: ImportResolution::Resolved(vec![repo_path("src/base.ts")]),
        },
        RuntimeImport {
            importer: repo_path("src/base.ts"),
            specifier: "./types".to_owned(),
            resolution: ImportResolution::Resolved(vec![repo_path("src/types.ts")]),
        },
        RuntimeImport {
            importer: repo_path("src/app.test.ts"),
            specifier: "./test_types".to_owned(),
            resolution: ImportResolution::Resolved(vec![repo_path("src/test_types.ts")]),
        },
    ];

    let measured = OrphanFiles::measure(&model, &[repo_path("src/index.ts")])
        .expect("entry point activates orphan-file detection");

    assert_eq!(measured.evaluated_files(), 5);
    assert_eq!(
        orphan_paths(&measured),
        vec!["src/dead.ts", "src/test_types.ts"]
    );
    assert_eq!(measured.unreferenced_count(), 1);
    assert_eq!(measured.test_only_count(), 1);
    assert_eq!(measured.findings()[1].kind, OrphanFileKind::TestOnly);
    assert_eq!(
        measured.findings()[1].test_importers,
        vec![repo_path("src/app.test.ts")]
    );

    let production = model.into_source_sets();
    let cycles = crate::ImportCycles::measure(production.get(SourceSet::Production));
    assert_eq!(cycles.modules_in_import_cycles(), 0);
    assert!(cycles.cycles().is_empty());
}
