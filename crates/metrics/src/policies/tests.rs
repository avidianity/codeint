use std::collections::BTreeMap;

use codeint_model::{
    CodeModel, DeclaredDep, DepKind, DependencyManifest, ImportResolution, RepoPath, RuntimeImport,
    SourceSet, Token, TokenKind, token_text_hash,
};

use super::calls::find_banned_call_lines;
use super::exports::extract_exports;
use super::{BannedCallSpec, Policies, PolicyKind, PolicyRuleMatch, PolicyRules};
use crate::test_support::{empty_source_file, repo_path};

fn token(kind: TokenKind, text: &str, line: u32) -> Token {
    Token {
        kind,
        text_hash: token_text_hash(text),
        line,
    }
}

struct StubRules {
    calls: Vec<BannedCallSpec>,
    banned_pkg: Option<String>,
    ignore_type_only: bool,
    banned_export_prefix: Option<String>,
}

impl PolicyRules for StubRules {
    fn is_empty(&self) -> bool {
        self.calls.is_empty() && self.banned_pkg.is_none() && self.banned_export_prefix.is_none()
    }

    fn evaluates_source_set(&self, source_set: SourceSet) -> bool {
        source_set == SourceSet::Production
    }

    fn banned_calls_for(&self, _path: &RepoPath, source_set: SourceSet) -> Vec<BannedCallSpec> {
        if source_set == SourceSet::Production {
            self.calls.clone()
        } else {
            Vec::new()
        }
    }

    fn match_banned_dependency_manifest(
        &self,
        _manifest_path: &RepoPath,
        package: &str,
    ) -> Vec<PolicyRuleMatch> {
        if self.banned_pkg.as_deref() == Some(package) {
            vec![PolicyRuleMatch {
                target: package.to_owned(),
                reason: "deprecated".to_owned(),
                replacement: Some("date-fns".to_owned()),
            }]
        } else {
            Vec::new()
        }
    }

    fn match_banned_dependency_import(
        &self,
        _importer: &RepoPath,
        source_set: SourceSet,
        package: &str,
        is_type_only: bool,
    ) -> Vec<PolicyRuleMatch> {
        if source_set == SourceSet::Production
            && self.banned_pkg.as_deref() == Some(package)
            && !(is_type_only && self.ignore_type_only)
        {
            vec![PolicyRuleMatch {
                target: package.to_owned(),
                reason: "deprecated".to_owned(),
                replacement: Some("date-fns".to_owned()),
            }]
        } else {
            Vec::new()
        }
    }

    fn match_banned_export(
        &self,
        _path: &RepoPath,
        source_set: SourceSet,
        export_name: &str,
    ) -> Vec<PolicyRuleMatch> {
        if source_set == SourceSet::Production
            && let Some(prefix) = &self.banned_export_prefix
            && export_name.starts_with(prefix)
        {
            return vec![PolicyRuleMatch {
                target: export_name.to_owned(),
                reason: "no legacy exports".to_owned(),
                replacement: None,
            }];
        }
        Vec::new()
    }
}

#[test]
fn banned_calls_match_bare_member_and_generic_calls_and_skip_declarations() {
    let tokens = vec![
        token(TokenKind::Other, "function", 1),
        token(TokenKind::Identifier, "eval", 1),
        token(TokenKind::Other, "(", 1),
        token(TokenKind::Other, ")", 1),
        token(TokenKind::Identifier, "obj", 2),
        token(TokenKind::Other, ".", 2),
        token(TokenKind::Identifier, "eval", 2),
        token(TokenKind::Other, "(", 2),
        token(TokenKind::Identifier, "eval", 3),
        token(TokenKind::Other, "(", 3),
        token(TokenKind::Identifier, "console", 4),
        token(TokenKind::Other, ".", 4),
        token(TokenKind::Identifier, "log", 4),
        token(TokenKind::Other, "(", 4),
        token(TokenKind::Identifier, "foo", 5),
        token(TokenKind::Other, ".", 5),
        token(TokenKind::Identifier, "bar", 5),
        token(TokenKind::Other, "<", 5),
        token(TokenKind::Identifier, "T", 5),
        token(TokenKind::Other, ">", 5),
        token(TokenKind::Other, "(", 5),
    ];
    assert_eq!(find_banned_call_lines(&tokens, "eval"), vec![3]);
    assert_eq!(find_banned_call_lines(&tokens, "console.log"), vec![4]);
    assert_eq!(find_banned_call_lines(&tokens, "console.*"), vec![4]);
    assert_eq!(find_banned_call_lines(&tokens, "foo.bar"), vec![5]);
}

#[test]
fn banned_calls_match_optional_chaining_and_skip_class_method_declarations() {
    let tokens = vec![
        token(TokenKind::Identifier, "console", 1),
        token(TokenKind::Other, ".", 1),
        token(TokenKind::Identifier, "log", 1),
        token(TokenKind::Other, "?.", 1),
        token(TokenKind::Other, "(", 1),
        token(TokenKind::Literal, "\"message\"", 1),
        token(TokenKind::Other, ")", 1),
        token(TokenKind::Other, ";", 1),
        token(TokenKind::Other, "class", 2),
        token(TokenKind::Identifier, "C", 2),
        token(TokenKind::Other, "{", 2),
        token(TokenKind::Identifier, "eval", 3),
        token(TokenKind::Other, "(", 3),
        token(TokenKind::Other, ")", 3),
        token(TokenKind::Other, "{", 3),
        token(TokenKind::Other, "}", 3),
        token(TokenKind::Other, "public", 4),
        token(TokenKind::Other, "async", 4),
        token(TokenKind::Identifier, "eval", 4),
        token(TokenKind::Other, "(", 4),
        token(TokenKind::Other, ")", 4),
        token(TokenKind::Other, ":", 4),
        token(TokenKind::Identifier, "Promise", 4),
        token(TokenKind::Other, "<", 4),
        token(TokenKind::Other, "void", 4),
        token(TokenKind::Other, ">", 4),
        token(TokenKind::Other, "{", 4),
        token(TokenKind::Other, "}", 4),
        token(TokenKind::Other, "}", 5),
        token(TokenKind::Other, "if", 6),
        token(TokenKind::Other, "(", 6),
        token(TokenKind::Identifier, "eval", 6),
        token(TokenKind::Other, "(", 6),
        token(TokenKind::Literal, "\"x\"", 6),
        token(TokenKind::Other, ")", 6),
        token(TokenKind::Other, ")", 6),
        token(TokenKind::Other, "{", 6),
        token(TokenKind::Other, "}", 6),
    ];
    assert_eq!(find_banned_call_lines(&tokens, "console.log"), vec![1]);
    assert_eq!(find_banned_call_lines(&tokens, "eval"), vec![6]);
}

#[test]
fn extract_exports_handles_ts_rust_python_and_go_and_ignores_comments_and_strings() {
    let ts_src = "const s = 'export default x';\nexport default function a() {}\nexport const legacyFoo = 1;\nexport { bar as legacyBar };\n";
    let ts_names: Vec<(String, u32)> = extract_exports(&repo_path("src/a.ts"), ts_src)
        .into_iter()
        .map(|item| (item.name, item.line))
        .collect();
    assert_eq!(
        ts_names,
        vec![
            ("default".to_owned(), 2),
            ("legacyFoo".to_owned(), 3),
            ("legacyBar".to_owned(), 4),
        ]
    );

    let rs_src = "pub(crate) fn internal() {}\npub fn legacy_api() {}\npub struct LegacyType;\n";
    let rs_names: Vec<String> = extract_exports(&repo_path("src/lib.rs"), rs_src)
        .into_iter()
        .map(|item| item.name)
        .collect();
    assert_eq!(rs_names, vec!["legacy_api", "LegacyType"]);

    let py_src = "def legacy_fn():\n    pass\ndef _private():\n    pass\n";
    let py_names: Vec<String> = extract_exports(&repo_path("app/mod.py"), py_src)
        .into_iter()
        .map(|item| item.name)
        .collect();
    assert_eq!(py_names, vec!["legacy_fn", "_private"]);

    let go_src = "package p\nfunc LegacyHandler() {}\nfunc privateHelper() {}\n";
    let go_names: Vec<String> = extract_exports(&repo_path("pkg/a.go"), go_src)
        .into_iter()
        .map(|item| item.name)
        .collect();
    assert_eq!(go_names, vec!["LegacyHandler"]);
}

#[test]
fn extract_exports_handles_multiple_statements_per_line_and_destructuring() {
    let ts_src = concat!(
        "export const current = 1; export const legacyThing = 2;\n",
        "export const { legacyObj } = obj;\n",
        "export const { orig: legacyRenamed, nested: { inner: legacyInner }, ...legacyRest } = obj;\n",
        "export const [legacyArr, , legacyDefault = 1, ...legacyTail] = arr;\n",
    );
    let ts_names: Vec<(String, u32)> = extract_exports(&repo_path("src/a.ts"), ts_src)
        .into_iter()
        .map(|item| (item.name, item.line))
        .collect();
    assert_eq!(
        ts_names,
        vec![
            ("current".to_owned(), 1),
            ("legacyThing".to_owned(), 1),
            ("legacyObj".to_owned(), 2),
            ("legacyRenamed".to_owned(), 3),
            ("legacyInner".to_owned(), 3),
            ("legacyRest".to_owned(), 3),
            ("legacyArr".to_owned(), 4),
            ("legacyDefault".to_owned(), 4),
            ("legacyTail".to_owned(), 4),
        ]
    );
}

#[test]
fn policies_measure_combines_calls_dependencies_and_exports_with_clamped_ratio() {
    let mut file = empty_source_file("src/app.ts", SourceSet::Production, 10);
    file.model.tokens = vec![
        token(TokenKind::Identifier, "eval", 2),
        token(TokenKind::Other, "(", 2),
    ];
    let model = CodeModel {
        files: vec![file],
        dependency_manifests: vec![DependencyManifest {
            package_root: String::new(),
            path: repo_path("package.json"),
        }],
        declared_dependencies: vec![DeclaredDep {
            package_root: String::new(),
            name: "moment".to_owned(),
            kind: DepKind::Runtime,
        }],
        runtime_imports: vec![RuntimeImport {
            importer: repo_path("src/app.ts"),
            specifier: "moment".to_owned(),
            resolution: ImportResolution::External("moment".to_owned()),
        }],
        ..CodeModel::default()
    };
    let mut texts = BTreeMap::new();
    texts.insert(
        repo_path("src/app.ts"),
        "export function legacyRun() {}\n".to_owned(),
    );
    let rules = StubRules {
        calls: vec![BannedCallSpec {
            callee: "eval".to_owned(),
            reason: "no eval".to_owned(),
            replacement: None,
        }],
        banned_pkg: Some("moment".to_owned()),
        ignore_type_only: false,
        banned_export_prefix: Some("legacy".to_owned()),
    };

    let measured = Policies::measure(&model, &texts, &rules);
    let prod = measured.get(&SourceSet::Production).expect("production");
    assert_eq!(prod.policy_violations(), 4);
    assert_eq!(prod.ratio(), 1.0);
    assert!(
        prod.findings()
            .iter()
            .any(|f| f.kind == PolicyKind::BannedCall)
    );
    assert!(
        prod.findings()
            .iter()
            .any(|f| f.kind == PolicyKind::BannedDependency && f.line.is_none())
    );
    assert!(
        prod.findings()
            .iter()
            .any(|f| f.kind == PolicyKind::BannedExport && f.target == "legacyRun")
    );
}
