use codeint_model::language::{DeclaredDep, DepKind, DependencyManifestOwner, Manifest};

use super::extract_manifest_used_dependencies;

fn dart_dev_dep(package_root: &str, name: &str) -> DeclaredDep {
    DeclaredDep {
        package_root: package_root.to_owned(),
        name: name.to_owned(),
        kind: DepKind::Dev,
    }
}

#[test]
fn analysis_options_supports_list_includes_and_analyzer_plugins() {
    let text = "include:\n  - package:lints/recommended.yaml\n  - package:very_good_analysis/analysis_options.yaml\nanalyzer:\n  plugins:\n    - custom_lint\n";
    let deps = [
        dart_dev_dep("", "lints"),
        dart_dev_dep("", "very_good_analysis"),
        dart_dev_dep("", "custom_lint"),
        dart_dev_dep("", "unused_lint"),
    ];
    let used = extract_manifest_used_dependencies(
        &[Manifest {
            path: "analysis_options.yaml".to_owned(),
            text: text.to_owned(),
        }],
        &[DependencyManifestOwner {
            package_root: String::new(),
            path: "pubspec.yaml".to_owned(),
        }],
        &deps,
    );
    let names: Vec<&str> = used.iter().map(|dep| dep.name.as_str()).collect();
    assert_eq!(names, vec!["custom_lint", "lints", "very_good_analysis"]);
}

#[test]
fn build_yaml_credits_global_options_and_isolates_workspace_packages() {
    let build_yaml = "global_options:\n  source_gen|combining_builder:\n    options: {}\n";
    let deps = [
        dart_dev_dep("packages/a", "build_runner"),
        dart_dev_dep("packages/a", "source_gen"),
        dart_dev_dep("packages/a", "unused_a"),
        dart_dev_dep("packages/b", "build_runner"),
        dart_dev_dep("packages/b", "source_gen"),
    ];
    let used = extract_manifest_used_dependencies(
        &[Manifest {
            path: "packages/a/build.yaml".to_owned(),
            text: build_yaml.to_owned(),
        }],
        &[
            DependencyManifestOwner {
                package_root: "packages/a".to_owned(),
                path: "packages/a/pubspec.yaml".to_owned(),
            },
            DependencyManifestOwner {
                package_root: "packages/b".to_owned(),
                path: "packages/b/pubspec.yaml".to_owned(),
            },
        ],
        &deps,
    );
    let pairs: Vec<(&str, &str)> = used
        .iter()
        .map(|dep| (dep.package_root.as_str(), dep.name.as_str()))
        .collect();
    assert_eq!(
        pairs,
        vec![("packages/a", "build_runner"), ("packages/a", "source_gen")]
    );
}
