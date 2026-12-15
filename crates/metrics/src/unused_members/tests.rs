use std::collections::BTreeMap;

use codeint_model::{
    ClassDecl, ClassMemberDecl, CodeModel, EnumDecl, EnumMemberDecl, ExportKind, ExportSymbol,
    FileExports, FileModel, ImportResolution, ImportedNames, ImportedSymbolUsage, MemberKind,
    MemberVisibility, ReExportEdge, ReExportKind, RepoPath, RuntimeImport, SourceFile, SourceSet,
    SymbolImport, language::ImportKind,
};

use super::{DefaultUnusedMembersPolicy, UnusedMembers};

fn repo_path(text: &str) -> RepoPath {
    RepoPath::new(text).expect("valid repo path")
}

fn source_file(name: &str) -> SourceFile {
    SourceFile {
        path: repo_path(name),
        model: FileModel {
            source_set: SourceSet::Production,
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

fn aliased_export(
    exported: &str,
    local: &str,
    line: u32,
) -> (Vec<ExportSymbol>, BTreeMap<String, String>) {
    let mut aliases = BTreeMap::new();
    aliases.insert(exported.to_owned(), local.to_owned());
    let exports = vec![ExportSymbol {
        name: exported.to_owned(),
        kind: ExportKind::Value,
        line,
        tags: Vec::new(),
        used_in_file: false,
        is_local_definition: true,
    }];
    (exports, aliases)
}

fn measure_two_file_members(
    target_name: &str,
    target_exports: FileExports,
    consumer_name: &str,
    consumer_exports: FileExports,
    specifier: &str,
) -> UnusedMembers {
    let target_path = repo_path(target_name);
    let consumer_path = repo_path(consumer_name);
    let mut file_exports = BTreeMap::new();
    file_exports.insert(target_path.clone(), target_exports);
    file_exports.insert(consumer_path.clone(), consumer_exports);
    let model = CodeModel {
        files: vec![source_file(target_name), source_file(consumer_name)],
        runtime_imports: vec![RuntimeImport {
            importer: consumer_path.clone(),
            specifier: specifier.to_owned(),
            resolution: ImportResolution::Resolved(vec![target_path]),
        }],
        file_exports,
        ..CodeModel::default()
    };
    UnusedMembers::measure(
        &model,
        std::slice::from_ref(&consumer_path),
        std::slice::from_ref(&consumer_path),
        &DefaultUnusedMembersPolicy,
    )
    .expect("evaluated members")
}

#[test]
fn aliased_enum_export_credits_used_member_and_flags_only_unused() {
    let (exports, export_aliases) = aliased_export("Status", "State", 2);
    let state_exports = FileExports {
        exports,
        enums: vec![EnumDecl {
            name: "State".to_owned(),
            line: 1,
            exported: true,
            tags: Vec::new(),
            members: vec![
                EnumMemberDecl {
                    name: "Open".to_owned(),
                    line: 1,
                    tags: Vec::new(),
                },
                EnumMemberDecl {
                    name: "Closed".to_owned(),
                    line: 1,
                    tags: Vec::new(),
                },
            ],
        }],
        export_aliases,
        ..FileExports::default()
    };

    let consumer_exports = FileExports {
        symbol_imports: vec![SymbolImport {
            specifier: "./state".to_owned(),
            kind: ImportKind::Import,
            is_type_only: false,
            names: ImportedNames::Named(vec!["Status".to_owned()]),
        }],
        imported_symbol_usages: vec![ImportedSymbolUsage {
            specifier: "./state".to_owned(),
            imported_name: "Status".to_owned(),
            members: vec!["Open".to_owned()],
            escapes: false,
        }],
        ..FileExports::default()
    };

    let measured = measure_two_file_members(
        "src/state.ts",
        state_exports,
        "src/consumer.ts",
        consumer_exports,
        "./state",
    );
    let members: Vec<(&str, &str)> = measured
        .findings()
        .iter()
        .map(|f| (f.owner.as_str(), f.member.as_str()))
        .collect();
    assert_eq!(members, vec![("State", "Closed")]);
}

#[test]
fn aliased_public_class_export_exposes_public_members() {
    let (exports, export_aliases) = aliased_export("PublicFoo", "Foo", 4);
    let foo_exports = FileExports {
        exports,
        classes: vec![ClassDecl {
            name: "Foo".to_owned(),
            line: 1,
            exported: true,
            extends: None,
            implements: Vec::new(),
            has_decorator: false,
            tags: Vec::new(),
            members: vec![ClassMemberDecl {
                name: "bar".to_owned(),
                kind: MemberKind::ClassMethod,
                line: 2,
                visibility: MemberVisibility::Public,
                is_static: false,
                has_decorator: false,
                tags: Vec::new(),
            }],
        }],
        export_aliases,
        ..FileExports::default()
    };

    let index_exports = FileExports {
        re_exports: vec![ReExportEdge {
            specifier: "./foo".to_owned(),
            kind: ReExportKind::Named {
                source_name: "PublicFoo".to_owned(),
                exported_name: "PublicFoo".to_owned(),
                is_type_only: false,
            },
            line: 1,
            tags: Vec::new(),
        }],
        ..FileExports::default()
    };

    let measured = measure_two_file_members(
        "src/foo.ts",
        foo_exports,
        "src/index.ts",
        index_exports,
        "./foo",
    );
    assert!(measured.findings().is_empty());
}
