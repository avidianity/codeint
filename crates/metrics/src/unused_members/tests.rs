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

#[test]
fn aliased_enum_export_credits_used_member_and_flags_only_unused() {
    let state_path = repo_path("src/state.ts");
    let consumer_path = repo_path("src/consumer.ts");

    let mut state_aliases = BTreeMap::new();
    state_aliases.insert("Status".to_owned(), "State".to_owned());
    let state_exports = FileExports {
        exports: vec![ExportSymbol {
            name: "Status".to_owned(),
            kind: ExportKind::Value,
            line: 2,
            tags: Vec::new(),
            used_in_file: false,
            is_local_definition: true,
        }],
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
        export_aliases: state_aliases,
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

    let mut file_exports = BTreeMap::new();
    file_exports.insert(state_path.clone(), state_exports);
    file_exports.insert(consumer_path.clone(), consumer_exports);

    let model = CodeModel {
        files: vec![source_file("src/state.ts"), source_file("src/consumer.ts")],
        runtime_imports: vec![RuntimeImport {
            importer: consumer_path.clone(),
            specifier: "./state".to_owned(),
            resolution: ImportResolution::Resolved(vec![state_path]),
        }],
        file_exports,
        ..CodeModel::default()
    };

    let measured = UnusedMembers::measure(
        &model,
        std::slice::from_ref(&consumer_path),
        std::slice::from_ref(&consumer_path),
        &DefaultUnusedMembersPolicy,
    )
    .expect("evaluated enum members");
    let members: Vec<(&str, &str)> = measured
        .findings()
        .iter()
        .map(|f| (f.owner.as_str(), f.member.as_str()))
        .collect();
    assert_eq!(members, vec![("State", "Closed")]);
}

#[test]
fn aliased_public_class_export_exposes_public_members() {
    let foo_path = repo_path("src/foo.ts");
    let index_path = repo_path("src/index.ts");

    let mut foo_aliases = BTreeMap::new();
    foo_aliases.insert("PublicFoo".to_owned(), "Foo".to_owned());
    let foo_exports = FileExports {
        exports: vec![ExportSymbol {
            name: "PublicFoo".to_owned(),
            kind: ExportKind::Value,
            line: 4,
            tags: Vec::new(),
            used_in_file: false,
            is_local_definition: true,
        }],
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
        export_aliases: foo_aliases,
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

    let mut file_exports = BTreeMap::new();
    file_exports.insert(foo_path.clone(), foo_exports);
    file_exports.insert(index_path.clone(), index_exports);

    let model = CodeModel {
        files: vec![source_file("src/foo.ts"), source_file("src/index.ts")],
        runtime_imports: vec![RuntimeImport {
            importer: index_path.clone(),
            specifier: "./foo".to_owned(),
            resolution: ImportResolution::Resolved(vec![foo_path]),
        }],
        file_exports,
        ..CodeModel::default()
    };

    let measured = UnusedMembers::measure(
        &model,
        std::slice::from_ref(&index_path),
        std::slice::from_ref(&index_path),
        &DefaultUnusedMembersPolicy,
    )
    .expect("evaluated class members");
    assert!(measured.findings().is_empty());
}
