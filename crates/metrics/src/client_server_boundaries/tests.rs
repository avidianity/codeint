use std::collections::BTreeMap;

use codeint_model::{
    EnvRead, EnvSource, FileBoundaryFacts, ImportResolution, RuntimeImport, SourceFile, SourceSet,
    SourceSetModel,
};

use super::{
    ClientServerBoundaries, ClientServerBoundariesOptions, ClientServerBoundaryDetails,
    ClientServerBoundaryFindingKind,
};
use crate::test_support::{empty_source_file, repo_path};

fn file_with_facts(path: &str, facts: FileBoundaryFacts) -> SourceFile {
    let mut file = empty_source_file(path, SourceSet::Production, 10);
    if !facts.is_empty() {
        file.model.scope_artifact = Some(facts.encode());
    }
    file
}

fn resolved_import(importer: &str, specifier: &str, target: &str) -> RuntimeImport {
    RuntimeImport {
        importer: repo_path(importer),
        specifier: specifier.to_owned(),
        resolution: ImportResolution::Resolved(vec![repo_path(target)]),
    }
}

fn measure_with_profiles(
    model: &SourceSetModel,
    profiles: &[&str],
    public_env_prefixes: Option<&[String]>,
) -> Option<ClientServerBoundaries> {
    let mut by_package = BTreeMap::new();
    if !profiles.is_empty() {
        by_package.insert(
            ".".to_owned(),
            profiles.iter().map(|&p| p.to_owned()).collect(),
        );
    }
    ClientServerBoundaries::measure(
        model,
        ClientServerBoundariesOptions {
            explicitly_enabled: false,
            public_env_prefixes,
            framework_profiles_by_package: &by_package,
        },
    )
}

#[test]
fn omitted_when_no_relevant_profile_and_not_explicitly_enabled() {
    let mut model = SourceSetModel::empty(SourceSet::Production);
    model.files = vec![file_with_facts(
        "src/Button.tsx",
        FileBoundaryFacts {
            is_use_client: true,
            env_reads: vec![EnvRead {
                source: EnvSource::ProcessEnv,
                variable: Some("SECRET".to_owned()),
                line: 2,
            }],
            ..FileBoundaryFacts::default()
        },
    )];
    assert!(measure_with_profiles(&model, &[], None).is_none());
}

#[test]
fn reports_transitive_nextjs_server_env_leak_with_shortest_import_path() {
    let mut model = SourceSetModel::empty(SourceSet::Production);
    model.files = vec![
        file_with_facts(
            "src/components/Widget.tsx",
            FileBoundaryFacts {
                is_use_client: true,
                ..FileBoundaryFacts::default()
            },
        ),
        file_with_facts("src/lib/api.ts", FileBoundaryFacts::default()),
        file_with_facts(
            "src/lib/env.ts",
            FileBoundaryFacts {
                env_reads: vec![
                    EnvRead {
                        source: EnvSource::ProcessEnv,
                        variable: Some("NEXT_PUBLIC_API".to_owned()),
                        line: 1,
                    },
                    EnvRead {
                        source: EnvSource::ProcessEnv,
                        variable: Some("NODE_ENV".to_owned()),
                        line: 2,
                    },
                    EnvRead {
                        source: EnvSource::ProcessEnv,
                        variable: Some("DATABASE_URL".to_owned()),
                        line: 3,
                    },
                ],
                ..FileBoundaryFacts::default()
            },
        ),
    ];
    model.runtime_imports = vec![
        resolved_import("src/components/Widget.tsx", "../lib/api", "src/lib/api.ts"),
        resolved_import("src/lib/api.ts", "./env", "src/lib/env.ts"),
    ];
    let measured =
        measure_with_profiles(&model, &["nextjs", "react"], None).expect("metric active");
    assert_eq!(measured.violating_files(), 1);
    assert_eq!(measured.evaluated_files(), 3);
    assert_eq!(measured.findings().len(), 1);
    let finding = &measured.findings()[0];
    assert_eq!(finding.kind, ClientServerBoundaryFindingKind::ServerEnvLeak);
    assert_eq!(finding.path, repo_path("src/components/Widget.tsx"));
    assert_eq!(
        finding.details,
        ClientServerBoundaryDetails::ServerEnvLeak {
            reading_file: repo_path("src/lib/env.ts"),
            line: Some(3),
            env_vars: vec!["DATABASE_URL".to_owned()],
            import_path: vec![
                repo_path("src/components/Widget.tsx"),
                repo_path("src/lib/api.ts"),
                repo_path("src/lib/env.ts"),
            ],
        }
    );
}

#[test]
fn stops_client_closure_at_use_server_boundary() {
    let mut model = SourceSetModel::empty(SourceSet::Production);
    model.files = vec![
        file_with_facts(
            "src/Form.tsx",
            FileBoundaryFacts {
                is_use_client: true,
                ..FileBoundaryFacts::default()
            },
        ),
        file_with_facts(
            "src/actions.ts",
            FileBoundaryFacts {
                is_use_server: true,
                env_reads: vec![EnvRead {
                    source: EnvSource::ProcessEnv,
                    variable: Some("DATABASE_URL".to_owned()),
                    line: 4,
                }],
                ..FileBoundaryFacts::default()
            },
        ),
    ];
    model.runtime_imports = vec![resolved_import(
        "src/Form.tsx",
        "./actions",
        "src/actions.ts",
    )];
    let measured =
        measure_with_profiles(&model, &["nextjs", "react"], None).expect("metric active");
    assert!(measured.findings().is_empty());
    assert_eq!(measured.ratio(), 0.0);
}

#[test]
fn reports_vite_import_meta_env_leak_and_respects_custom_prefix() {
    let mut model = SourceSetModel::empty(SourceSet::Production);
    model.files = vec![file_with_facts(
        "src/Client.tsx",
        FileBoundaryFacts {
            is_use_client: true,
            env_reads: vec![
                EnvRead {
                    source: EnvSource::ImportMetaEnv,
                    variable: Some("VITE_PUBLIC".to_owned()),
                    line: 1,
                },
                EnvRead {
                    source: EnvSource::ImportMetaEnv,
                    variable: Some("DEV".to_owned()),
                    line: 2,
                },
                EnvRead {
                    source: EnvSource::ImportMetaEnv,
                    variable: Some("APP_PUBLIC_ID".to_owned()),
                    line: 3,
                },
                EnvRead {
                    source: EnvSource::ImportMetaEnv,
                    variable: Some("SECRET_KEY".to_owned()),
                    line: 4,
                },
            ],
            ..FileBoundaryFacts::default()
        },
    )];
    let default_measured = measure_with_profiles(&model, &["react"], None).expect("vite active");
    assert!(matches!(
        &default_measured.findings()[0].details,
        ClientServerBoundaryDetails::ServerEnvLeak { env_vars, .. }
            if env_vars == &vec!["APP_PUBLIC_ID".to_owned(), "SECRET_KEY".to_owned()]
    ));

    let custom_prefixes = vec!["VITE_".to_owned(), "APP_PUBLIC_".to_owned()];
    let custom_measured =
        measure_with_profiles(&model, &["react"], Some(&custom_prefixes)).expect("custom active");
    assert!(matches!(
        &custom_measured.findings()[0].details,
        ClientServerBoundaryDetails::ServerEnvLeak { env_vars, .. }
            if env_vars == &vec!["SECRET_KEY".to_owned()]
    ));
}

#[test]
fn reports_mixed_client_server_barrel() {
    let mut model = SourceSetModel::empty(SourceSet::Production);
    model.files = vec![
        file_with_facts(
            "src/index.ts",
            FileBoundaryFacts {
                re_export_specifiers: vec!["./Button".to_owned(), "./db".to_owned()],
                ..FileBoundaryFacts::default()
            },
        ),
        file_with_facts(
            "src/Button.tsx",
            FileBoundaryFacts {
                is_use_client: true,
                ..FileBoundaryFacts::default()
            },
        ),
        file_with_facts(
            "src/db.ts",
            FileBoundaryFacts {
                imports_server_only: true,
                ..FileBoundaryFacts::default()
            },
        ),
    ];
    model.runtime_imports = vec![
        resolved_import("src/index.ts", "./Button", "src/Button.tsx"),
        resolved_import("src/index.ts", "./db", "src/db.ts"),
    ];
    let measured =
        measure_with_profiles(&model, &["nextjs", "react"], None).expect("metric active");
    assert_eq!(measured.findings().len(), 1);
    let finding = &measured.findings()[0];
    assert_eq!(
        finding.kind,
        ClientServerBoundaryFindingKind::MixedClientServerBarrel
    );
    assert_eq!(finding.path, repo_path("src/index.ts"));
    assert_eq!(
        finding.details,
        ClientServerBoundaryDetails::MixedClientServerBarrel {
            client_exports: vec![repo_path("src/Button.tsx")],
            server_exports: vec![repo_path("src/db.ts")],
        }
    );
}
