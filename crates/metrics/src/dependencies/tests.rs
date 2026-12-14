use std::collections::BTreeSet;

use codeint_model::{
    CodeModel, DeclaredDep, DepKind, DependencyManifest, ImportResolution, ManifestUsedDep,
    RepoPath, RuntimeImport, SourceFile, SourceSet, Workspace,
};

use super::{DependencyHygiene, UnusedDependencyKind};
use crate::test_support::empty_source_file;

fn source_file(path: &str, source_set: SourceSet) -> SourceFile {
    empty_source_file(path, source_set, 10)
}

fn manifest(package_root: &str, path: &str) -> DependencyManifest {
    DependencyManifest {
        package_root: package_root.to_owned(),
        path: RepoPath::new(path).expect("valid path"),
    }
}

fn declared(package_root: &str, name: &str, kind: DepKind) -> DeclaredDep {
    DeclaredDep {
        package_root: package_root.to_owned(),
        name: name.to_owned(),
        kind,
    }
}

fn import_with(importer: &str, specifier: &str, resolution: ImportResolution) -> RuntimeImport {
    RuntimeImport {
        importer: RepoPath::new(importer).expect("valid path"),
        specifier: specifier.to_owned(),
        resolution,
    }
}

fn external(importer: &str, package: &str) -> RuntimeImport {
    import_with(
        importer,
        package,
        ImportResolution::External(package.to_owned()),
    )
}

fn model_with(
    files: Vec<SourceFile>,
    manifests: Vec<DependencyManifest>,
    declared_deps: Vec<DeclaredDep>,
    imports: Vec<RuntimeImport>,
) -> CodeModel {
    CodeModel {
        files,
        dependency_manifests: manifests,
        declared_dependencies: declared_deps,
        runtime_imports: imports,
        ..CodeModel::default()
    }
}

fn declared_list(entries: &[(&str, &str, DepKind)]) -> Vec<DeclaredDep> {
    entries
        .iter()
        .map(|&(root, name, kind)| DeclaredDep {
            package_root: root.to_owned(),
            name: name.to_owned(),
            kind,
        })
        .collect()
}

fn source_files(entries: &[(&str, SourceSet)]) -> Vec<SourceFile> {
    entries
        .iter()
        .map(|&(path, source_set)| source_file(path, source_set))
        .collect()
}

fn externals(entries: &[(&str, &str)]) -> Vec<RuntimeImport> {
    entries
        .iter()
        .map(|&(importer, pkg)| external(importer, pkg))
        .collect()
}

#[test]
fn detects_unused_unlisted_and_dev_in_production_while_ignoring_builtins_and_resolved() {
    let mut imports = externals(&[
        ("src/app.ts", "zod"),
        ("src/app.ts", "axios"),
        ("src/app.ts", "faker"),
        ("src/app.test.ts", "vitest"),
    ]);
    imports.extend([
        import_with("src/app.ts", "node:fs", ImportResolution::Builtin),
        import_with(
            "src/app.ts",
            "./helper",
            ImportResolution::Resolved(vec![RepoPath::new("src/helper.ts").unwrap()]),
        ),
        import_with(
            "src/app.ts",
            "./missing",
            ImportResolution::Unresolved {
                reason: "missing".to_owned(),
            },
        ),
    ]);
    let model = model_with(
        source_files(&[
            ("src/app.ts", SourceSet::Production),
            ("src/helper.ts", SourceSet::Production),
            ("src/app.test.ts", SourceSet::Test),
        ]),
        vec![manifest("", "package.json")],
        declared_list(&[
            ("", "zod", DepKind::Runtime),
            ("", "moment", DepKind::Runtime),
            ("", "vitest", DepKind::Dev),
            ("", "faker", DepKind::Dev),
            ("", "unused-dev", DepKind::Dev),
            ("", "react", DepKind::Optional),
        ]),
        imports,
    );

    let result = DependencyHygiene::measure(&model, &BTreeSet::new());

    assert!(result.has_manifests());
    assert_eq!(result.declared_count(), 5);
    assert_eq!(result.imported_count(), 4);
    assert_eq!(result.production_imported_count(), 3);
    assert_eq!(result.unused().len(), 2);
    assert_eq!(result.unused()[0].dependency, "moment");
    assert_eq!(result.unused()[0].kind, UnusedDependencyKind::Runtime);
    assert_eq!(result.unused()[1].dependency, "unused-dev");
    assert_eq!(result.unused()[1].kind, UnusedDependencyKind::Dev);
    assert_eq!(result.unlisted().len(), 1);
    assert_eq!(result.unlisted()[0].dependency, "axios");
    assert_eq!(result.dev_in_production().len(), 1);
    assert_eq!(result.dev_in_production()[0].dependency, "faker");
}

#[test]
fn matches_longest_package_root_prefix_in_nested_monorepo_without_prefix_collisions() {
    let model = model_with(
        source_files(&[
            ("scripts/build.ts", SourceSet::Production),
            ("packages/api/src/index.ts", SourceSet::Production),
            ("packages/api/sub/src/worker.ts", SourceSet::Production),
            ("packages/api-v2/src/index.ts", SourceSet::Production),
        ]),
        vec![
            manifest("", "package.json"),
            manifest("packages/api", "packages/api/package.json"),
            manifest("packages/api/sub", "packages/api/sub/package.json"),
        ],
        declared_list(&[
            ("", "chalk", DepKind::Runtime),
            ("packages/api", "fastify", DepKind::Runtime),
            ("packages/api/sub", "bullmq", DepKind::Runtime),
        ]),
        externals(&[
            ("scripts/build.ts", "chalk"),
            ("packages/api/src/index.ts", "fastify"),
            ("packages/api/sub/src/worker.ts", "bullmq"),
            ("packages/api-v2/src/index.ts", "chalk"),
            ("packages/api/src/index.ts", "chalk"),
        ]),
    );

    let result = DependencyHygiene::measure(&model, &BTreeSet::new());

    assert!(result.unused().is_empty());
    assert_eq!(result.unlisted().len(), 1);
    assert_eq!(result.unlisted()[0].package_root, "packages/api");
    assert_eq!(result.unlisted()[0].dependency, "chalk");
    assert_eq!(
        result.unlisted()[0].manifest.as_str(),
        "packages/api/package.json"
    );
}

#[test]
fn produces_no_findings_when_no_dependency_manifests_exist() {
    let model = model_with(
        vec![source_file("src/app.ts", SourceSet::Production)],
        Vec::new(),
        Vec::new(),
        vec![external("src/app.ts", "lodash")],
    );

    let result = DependencyHygiene::measure(&model, &BTreeSet::new());

    assert!(!result.has_manifests());
    assert!(!result.has_activity());
}

#[test]
fn empty_manifest_still_flags_unlisted_external_imports() {
    let model = model_with(
        vec![source_file("src/app.ts", SourceSet::Production)],
        vec![manifest("", "package.json")],
        Vec::new(),
        vec![external("src/app.ts", "lodash")],
    );

    let result = DependencyHygiene::measure(&model, &BTreeSet::new());

    assert!(result.has_manifests());
    let unlisted: Vec<&str> = result
        .unlisted()
        .iter()
        .map(|f| f.dependency.as_str())
        .collect();
    assert_eq!(unlisted, ["lodash"]);
}

#[test]
fn handles_generated_vendored_optional_and_ignore_allowlist() {
    let model = model_with(
        source_files(&[
            ("src/app.ts", SourceSet::Production),
            ("src/gen.g.dart", SourceSet::Generated),
            ("vendor/lib.ts", SourceSet::Vendored),
        ]),
        vec![manifest("", "package.json")],
        declared_list(&[
            ("", "codegen-runtime", DepKind::Runtime),
            ("", "ignored-unused", DepKind::Runtime),
            ("", "ignored-dev", DepKind::Dev),
            ("", "optional-peer", DepKind::Optional),
            ("", "both-runtime-and-dev", DepKind::Runtime),
            ("", "both-runtime-and-dev", DepKind::Dev),
        ]),
        externals(&[
            ("src/app.ts", "optional-peer"),
            ("src/app.ts", "both-runtime-and-dev"),
            ("src/app.ts", "ignored-dev"),
            ("src/app.ts", "ignored-unlisted"),
            ("src/gen.g.dart", "codegen-runtime"),
            ("src/gen.g.dart", "gen-only-unlisted"),
            ("vendor/lib.ts", "vendor-unlisted"),
        ]),
    );
    let ignored: BTreeSet<String> = ["ignored-unused", "ignored-dev", "ignored-unlisted"]
        .into_iter()
        .map(str::to_owned)
        .collect();

    let result = DependencyHygiene::measure(&model, &ignored);

    assert!(result.unused().is_empty());
    assert!(result.unlisted().is_empty());
    assert!(result.dev_in_production().is_empty());
}

#[test]
fn merges_independent_language_models_deterministically_with_stable_ids() {
    let ts = model_with(
        vec![source_file("web/src/index.ts", SourceSet::Production)],
        vec![manifest("web", "web/package.json")],
        vec![declared("web", "lodash", DepKind::Runtime)],
        vec![external("web/src/index.ts", "axios")],
    );
    let rust = model_with(
        vec![source_file("crates/api/src/lib.rs", SourceSet::Production)],
        vec![manifest("crates/api", "crates/api/Cargo.toml")],
        vec![declared("crates/api", "serde", DepKind::Runtime)],
        vec![external("crates/api/src/lib.rs", "reqwest")],
    );

    let first = DependencyHygiene::merge([
        DependencyHygiene::measure(&ts, &BTreeSet::new()),
        DependencyHygiene::measure(&rust, &BTreeSet::new()),
    ]);
    let second = DependencyHygiene::merge([
        DependencyHygiene::measure(&rust, &BTreeSet::new()),
        DependencyHygiene::measure(&ts, &BTreeSet::new()),
    ]);

    assert_eq!(first, second);
    assert_eq!(first.declared_count(), 2);
    assert_eq!(first.imported_count(), 2);
    assert_eq!(first.unused()[0].manifest.as_str(), "crates/api/Cargo.toml");
    assert_eq!(first.unused()[1].manifest.as_str(), "web/package.json");
}

#[test]
fn manifest_used_dependencies_credit_usage_without_hiding_dev_in_production_or_declared_count() {
    let mut model = model_with(
        source_files(&[("src/index.ts", SourceSet::Production)]),
        vec![manifest("", "package.json")],
        declared_list(&[
            ("", "zod", DepKind::Runtime),
            ("", "vitest", DepKind::Dev),
            ("", "eslint", DepKind::Dev),
            ("", "unused-dev", DepKind::Dev),
        ]),
        externals(&[("src/index.ts", "zod"), ("src/index.ts", "vitest")]),
    );
    model.manifest_used_dependencies = vec![
        ManifestUsedDep {
            package_root: String::new(),
            name: "vitest".to_owned(),
        },
        ManifestUsedDep {
            package_root: String::new(),
            name: "eslint".to_owned(),
        },
    ];

    let result = DependencyHygiene::measure(&model, &BTreeSet::new());

    assert_eq!(result.declared_count(), 4);
    assert_eq!(result.imported_count(), 2);
    assert_eq!(result.production_imported_count(), 2);
    assert_eq!(result.unused().len(), 1);
    assert_eq!(result.unused()[0].dependency, "unused-dev");
    assert!(result.unlisted().is_empty());
    assert_eq!(result.dev_in_production().len(), 1);
    assert_eq!(result.dev_in_production()[0].dependency, "vitest");
}

fn js_workspace_hoisting_model() -> CodeModel {
    let mut js_model = model_with(
        source_files(&[
            ("packages/app/src/index.ts", SourceSet::Production),
            ("packages/app/src/index.test.ts", SourceSet::Test),
            ("examples/demo/src/index.ts", SourceSet::Production),
        ]),
        vec![
            manifest("", "package.json"),
            manifest("packages/app", "packages/app/package.json"),
            manifest("examples/demo", "examples/demo/package.json"),
        ],
        declared_list(&[
            ("", "zod", DepKind::Runtime),
            ("", "vitest", DepKind::Dev),
            ("", "faker", DepKind::Dev),
            ("", "unused-root", DepKind::Dev),
            ("packages/app", "react", DepKind::Runtime),
        ]),
        externals(&[
            ("packages/app/src/index.ts", "react"),
            ("packages/app/src/index.ts", "zod"),
            ("packages/app/src/index.ts", "faker"),
            ("packages/app/src/index.ts", "axios"),
            ("packages/app/src/index.test.ts", "vitest"),
            ("examples/demo/src/index.ts", "zod"),
        ]),
    );
    js_model.workspace = Workspace::new([RepoPath::new("packages/app").expect("valid root")]);
    js_model.root_dependency_inheritance = vec!["packages/app".to_owned()];
    js_model
}

#[test]
fn js_workspace_hoisting_credits_root_and_preserves_dev_in_production_and_isolation() {
    let js_model = js_workspace_hoisting_model();

    let result = DependencyHygiene::measure(&js_model, &BTreeSet::new());

    assert_eq!(result.unused().len(), 1);
    assert_eq!(result.unused()[0].package_root, "");
    assert_eq!(result.unused()[0].dependency, "unused-root");

    let unlisted: Vec<(&str, &str)> = result
        .unlisted()
        .iter()
        .map(|f| (f.package_root.as_str(), f.dependency.as_str()))
        .collect();
    assert_eq!(
        unlisted,
        vec![("examples/demo", "zod"), ("packages/app", "axios")]
    );

    assert_eq!(result.dev_in_production().len(), 1);
    assert_eq!(result.dev_in_production()[0].package_root, "packages/app");
    assert_eq!(result.dev_in_production()[0].dependency, "faker");

    let mut rust_model = model_with(
        source_files(&[("crates/app/src/lib.rs", SourceSet::Production)]),
        vec![
            manifest("", "Cargo.toml"),
            manifest("crates/app", "crates/app/Cargo.toml"),
        ],
        declared_list(&[("", "serde", DepKind::Runtime)]),
        externals(&[("crates/app/src/lib.rs", "serde")]),
    );
    rust_model.workspace = Workspace::new([RepoPath::new("crates/app").expect("valid root")]);

    let rust_result = DependencyHygiene::measure(&rust_model, &BTreeSet::new());
    assert_eq!(rust_result.unused().len(), 1);
    assert_eq!(rust_result.unlisted().len(), 1);
    assert_eq!(rust_result.unlisted()[0].dependency, "serde");
}

#[test]
fn measure_filtered_preserves_workspace_hoisting_for_member_and_root_scopes() {
    let model = js_workspace_hoisting_model();

    let member = DependencyHygiene::measure_filtered(&model, &BTreeSet::new(), |root| {
        root == "packages/app"
    });
    assert!(member.has_manifests());
    assert_eq!(member.declared_count(), 1);
    assert!(member.unused().is_empty());
    assert_eq!(member.imported_count(), 5);
    assert_eq!(member.production_imported_count(), 4);
    assert_eq!(member.unlisted().len(), 1);
    assert_eq!(member.unlisted()[0].package_root, "packages/app");
    assert_eq!(member.unlisted()[0].dependency, "axios");
    assert_eq!(member.dev_in_production().len(), 1);
    assert_eq!(member.dev_in_production()[0].package_root, "packages/app");
    assert_eq!(member.dev_in_production()[0].dependency, "faker");

    let root_only =
        DependencyHygiene::measure_filtered(&model, &BTreeSet::new(), |root| root.is_empty());
    assert!(root_only.has_manifests());
    assert_eq!(root_only.declared_count(), 4);
    assert_eq!(root_only.unused().len(), 1);
    assert_eq!(root_only.unused()[0].package_root, "");
    assert_eq!(root_only.unused()[0].dependency, "unused-root");
    assert_eq!(root_only.imported_count(), 0);
    assert_eq!(root_only.production_imported_count(), 0);
    assert!(root_only.unlisted().is_empty());
    assert!(root_only.dev_in_production().is_empty());

    let missing = DependencyHygiene::measure_filtered(&model, &BTreeSet::new(), |root| {
        root == "packages/other"
    });
    assert!(!missing.has_manifests());
    assert!(!missing.has_activity());
}

fn mark_tooling(model: &mut CodeModel, paths: &[&str]) {
    for file in &mut model.files {
        if paths.contains(&file.path.as_str()) {
            file.model.is_tooling_file = true;
        }
    }
}

#[test]
fn non_runtime_tooling_files_mark_dev_deps_used_without_dev_in_production_findings() {
    let mut model = model_with(
        source_files(&[
            ("src/app.ts", SourceSet::Production),
            ("vite.config.ts", SourceSet::Production),
            ("scripts/release.ts", SourceSet::Production),
            ("tool/jnigen.dart", SourceSet::Production),
            ("docs/conf.py", SourceSet::Production),
            ("examples/demo/main.dart", SourceSet::Production),
        ]),
        vec![manifest("", "package.json")],
        declared_list(&[
            ("", "zod", DepKind::Runtime),
            ("", "vitest", DepKind::Dev),
            ("", "esbuild", DepKind::Dev),
            ("", "jnigen", DepKind::Dev),
            ("", "sphinx-theme", DepKind::Dev),
            ("", "shelf", DepKind::Dev),
            ("", "faker", DepKind::Dev),
        ]),
        externals(&[
            ("src/app.ts", "zod"),
            ("src/app.ts", "faker"),
            ("vite.config.ts", "vitest"),
            ("scripts/release.ts", "esbuild"),
            ("tool/jnigen.dart", "jnigen"),
            ("docs/conf.py", "sphinx-theme"),
            ("examples/demo/main.dart", "shelf"),
        ]),
    );
    mark_tooling(&mut model, &["vite.config.ts", "tool/jnigen.dart"]);

    let result = DependencyHygiene::measure(&model, &BTreeSet::new());

    assert!(result.unused().is_empty());
    assert!(result.unlisted().is_empty());
    assert_eq!(result.dev_in_production().len(), 1);
    assert_eq!(result.dev_in_production()[0].dependency, "faker");
    assert_eq!(
        result.dev_in_production()[0].importers,
        vec![RepoPath::new("src/app.ts").expect("valid path")]
    );
}

#[test]
fn monorepo_tooling_named_packages_and_nested_app_configs_still_flag_dev_in_production() {
    let mut model = model_with(
        source_files(&[
            ("packages/tools/src/index.ts", SourceSet::Production),
            ("packages/tools/app/app.config.ts", SourceSet::Production),
            ("packages/tools/vite.config.ts", SourceSet::Production),
            ("packages/tools/scripts/gen.ts", SourceSet::Production),
        ]),
        vec![manifest("packages/tools", "packages/tools/package.json")],
        declared_list(&[
            ("packages/tools", "faker", DepKind::Dev),
            ("packages/tools", "msw", DepKind::Dev),
            ("packages/tools", "vitest", DepKind::Dev),
            ("packages/tools", "esbuild", DepKind::Dev),
        ]),
        externals(&[
            ("packages/tools/src/index.ts", "faker"),
            ("packages/tools/app/app.config.ts", "msw"),
            ("packages/tools/vite.config.ts", "vitest"),
            ("packages/tools/scripts/gen.ts", "esbuild"),
        ]),
    );
    mark_tooling(&mut model, &["packages/tools/vite.config.ts"]);

    let result = DependencyHygiene::measure(&model, &BTreeSet::new());

    assert!(result.unused().is_empty());
    assert!(result.unlisted().is_empty());
    let flagged: Vec<(&str, Vec<&str>)> = result
        .dev_in_production()
        .iter()
        .map(|finding| {
            (
                finding.dependency.as_str(),
                finding.importers.iter().map(RepoPath::as_str).collect(),
            )
        })
        .collect();
    assert_eq!(
        flagged,
        vec![
            ("faker", vec!["packages/tools/src/index.ts"]),
            ("msw", vec!["packages/tools/app/app.config.ts"]),
        ]
    );
}

#[test]
fn file_dependency_owners_routes_excluded_nested_file_imports_to_enclosing_manifest() {
    let mut model = model_with(
        source_files(&[
            ("src/Shared/Sub/SubOwned.cs", SourceSet::Production),
            ("src/Shared/Sub/SubHelper.cs", SourceSet::Test),
        ]),
        vec![
            manifest("src/Shared", "src/Shared/App.csproj"),
            manifest("src/Shared/Sub", "src/Shared/Sub/Sub.csproj"),
        ],
        declared_list(&[("src/Shared", "xunit", DepKind::Dev)]),
        externals(&[("src/Shared/Sub/SubHelper.cs", "xunit")]),
    );
    model.file_dependency_owners.insert(
        RepoPath::new("src/Shared/Sub/SubHelper.cs").expect("valid path"),
        "src/Shared".to_owned(),
    );

    let result = DependencyHygiene::measure(&model, &BTreeSet::new());

    assert!(result.unused().is_empty());
    assert!(result.unlisted().is_empty());
    assert!(result.dev_in_production().is_empty());
}

#[test]
fn detects_type_only_test_only_and_unused_optional_while_preserving_ambient_types() {
    let mut model = model_with(
        source_files(&[
            ("src/app.ts", SourceSet::Production),
            ("src/app.test.ts", SourceSet::Test),
            ("src/gen.ts", SourceSet::Generated),
        ]),
        vec![manifest("", "package.json")],
        declared_list(&[
            ("", "zod", DepKind::Runtime),
            ("", "type-fest", DepKind::Runtime),
            ("", "both-type-and-value", DepKind::Runtime),
            ("", "msw", DepKind::Runtime),
            ("", "generated-runtime", DepKind::Runtime),
            ("", "script-runtime", DepKind::Runtime),
            ("", "ts-essentials", DepKind::Dev),
            ("", "@types/node", DepKind::Optional),
            ("", "fsevents", DepKind::Optional),
            ("", "sharp", DepKind::Optional),
            ("", "optional-type", DepKind::Optional),
        ]),
        externals(&[
            ("src/app.ts", "zod"),
            ("src/app.ts", "both-type-and-value"),
            ("src/app.ts", "sharp"),
            ("src/app.test.ts", "msw"),
            ("src/gen.ts", "generated-runtime"),
        ]),
    );
    model.type_only_imports = externals(&[
        ("src/app.ts", "type-fest"),
        ("src/app.ts", "both-type-and-value"),
        ("src/app.ts", "ts-essentials"),
        ("src/app.ts", "optional-type"),
    ]);
    model.manifest_used_dependencies = vec![ManifestUsedDep {
        package_root: String::new(),
        name: "script-runtime".to_owned(),
    }];

    let result = DependencyHygiene::measure(&model, &BTreeSet::new());

    assert_eq!(result.runtime_declared_count(), 6);
    assert_eq!(result.optional_declared_count(), 3);
    assert!(result.unused().is_empty());
    assert!(result.unlisted().is_empty());
    assert!(result.dev_in_production().is_empty());
    assert_eq!(result.type_only().len(), 1);
    assert_eq!(result.type_only()[0].dependency, "type-fest");
    assert_eq!(
        result.type_only()[0]
            .importers
            .iter()
            .map(RepoPath::as_str)
            .collect::<Vec<_>>(),
        vec!["src/app.ts"]
    );
    assert_eq!(result.test_only().len(), 1);
    assert_eq!(result.test_only()[0].dependency, "msw");
    assert_eq!(
        result.test_only()[0]
            .importers
            .iter()
            .map(RepoPath::as_str)
            .collect::<Vec<_>>(),
        vec!["src/app.test.ts"]
    );
    assert_eq!(result.unused_optional().len(), 1);
    assert_eq!(result.unused_optional()[0].dependency, "fsevents");
}
