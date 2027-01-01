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

fn lex_lines(lines: &[&str]) -> Vec<Token> {
    let mut out = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        let line_no = (idx + 1) as u32;
        for part in line.split_whitespace() {
            let kind = if part.starts_with('"') {
                TokenKind::Literal
            } else if matches!(
                part,
                "function" | "class" | "public" | "async" | "void" | "if"
            ) || !part
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
            {
                TokenKind::Other
            } else {
                TokenKind::Identifier
            };
            out.push(token(kind, part, line_no));
        }
    }
    out
}

fn export_names(path: &str, src: &str) -> Vec<String> {
    extract_exports(&repo_path(path), src)
        .into_iter()
        .map(|item| item.name)
        .collect()
}

fn assert_exports_with_lines(path: &str, src: &str, expected: &[(&str, u32)]) {
    let actual: Vec<(String, u32)> = extract_exports(&repo_path(path), src)
        .into_iter()
        .map(|item| (item.name, item.line))
        .collect();
    let expected: Vec<(String, u32)> = expected
        .iter()
        .map(|&(name, line)| (name.to_owned(), line))
        .collect();
    assert_eq!(actual, expected);
}

#[test]
fn banned_calls_match_bare_member_and_generic_calls_and_skip_declarations() {
    let tokens = lex_lines(&[
        "function eval ( )",
        "obj . eval (",
        "eval (",
        "console . log (",
        "foo . bar < T > (",
    ]);
    assert_eq!(find_banned_call_lines(&tokens, "eval"), vec![3]);
    assert_eq!(find_banned_call_lines(&tokens, "console.log"), vec![4]);
    assert_eq!(find_banned_call_lines(&tokens, "console.*"), vec![4]);
    assert_eq!(find_banned_call_lines(&tokens, "foo.bar"), vec![5]);
}

#[test]
fn banned_calls_match_optional_chaining_and_skip_class_method_declarations() {
    let tokens = lex_lines(&[
        "console . log ?. ( \"message\" ) ;",
        "class C {",
        "eval ( ) { }",
        "public async eval ( ) : Promise < void > { }",
        "}",
        "if ( eval ( \"x\" ) ) { }",
    ]);
    assert_eq!(find_banned_call_lines(&tokens, "console.log"), vec![1]);
    assert_eq!(find_banned_call_lines(&tokens, "eval"), vec![6]);
}

#[test]
fn extract_exports_handles_ts_rust_python_and_go_and_ignores_comments_and_strings() {
    assert_exports_with_lines(
        "src/a.ts",
        "const s = 'export default x';\nexport default function a() {}\nexport const legacyFoo = 1;\nexport { bar as legacyBar };\n",
        &[("default", 2), ("legacyFoo", 3), ("legacyBar", 4)],
    );
    assert_eq!(
        export_names(
            "src/lib.rs",
            "pub(crate) fn internal() {}\npub fn legacy_api() {}\npub struct LegacyType;\n",
        ),
        vec!["legacy_api", "LegacyType"]
    );
    assert_eq!(
        export_names(
            "app/mod.py",
            "def legacy_fn():\n    pass\ndef _private():\n    pass\n",
        ),
        vec!["legacy_fn", "_private"]
    );
    assert_eq!(
        export_names(
            "pkg/a.go",
            "package p\nfunc LegacyHandler() {}\nfunc privateHelper() {}\n",
        ),
        vec!["LegacyHandler"]
    );
}

#[test]
fn extract_exports_handles_multiple_statements_per_line_and_destructuring() {
    let ts_src = concat!(
        "export const current = 1; export const legacyThing = 2;\n",
        "export const { legacyObj } = obj;\n",
        "export const { orig: legacyRenamed, nested: { inner: legacyInner }, ...legacyRest } = obj;\n",
        "export const [legacyArr, , legacyDefault = 1, ...legacyTail] = arr;\n",
    );
    assert_exports_with_lines(
        "src/a.ts",
        ts_src,
        &[
            ("current", 1),
            ("legacyThing", 1),
            ("legacyObj", 2),
            ("legacyRenamed", 3),
            ("legacyInner", 3),
            ("legacyRest", 3),
            ("legacyArr", 4),
            ("legacyDefault", 4),
            ("legacyTail", 4),
        ],
    );
    assert_eq!(
        export_names(
            "src/a.ts",
            "export const first = 1; export const second = 2;\n"
        ),
        vec!["first", "second"]
    );
    assert_eq!(
        export_names(
            "src/a.ts",
            "export const { alpha, beta: gamma } = source;\n"
        ),
        vec!["alpha", "gamma"]
    );
    assert_eq!(
        export_names("src/a.ts", "export const [head, ...tail] = list;\n"),
        vec!["head", "tail"]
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

#[test]
fn extract_exports_preserves_rust_exports_after_lifetimes_and_escaped_char_literals() {
    let single_lifetime = concat!(
        "pub fn label() -> &'static str {\n",
        "    \"ok\"\n",
        "}\n",
        "pub fn legacy_after_lifetime() {}\n",
    );
    assert_exports_with_lines(
        "src/lib.rs",
        single_lifetime,
        &[("label", 1), ("legacy_after_lifetime", 4)],
    );

    let lifetime_and_char = concat!(
        "pub fn first<'a>(input: &'a str) -> &'a str {\n",
        "    let quote = '\\'';\n",
        "    let _ = quote;\n",
        "    input\n",
        "}\n",
        "pub struct LegacyHolder<'a> {\n",
        "    data: &'a str,\n",
        "}\n",
        "pub fn legacy_tail() {}\n",
    );
    assert_exports_with_lines(
        "src/holder.rs",
        lifetime_and_char,
        &[("first", 1), ("LegacyHolder", 6), ("legacy_tail", 9)],
    );
}

#[test]
fn extract_exports_ignores_python_dunder_all_inside_docstrings_and_comments() {
    let doc_only = concat!(
        "\"\"\"Module docs.\n",
        "\n",
        "__all__ = [\"fake_doc_export\"]\n",
        "\"\"\"\n",
        "# __all__ = [\"fake_comment_export\"]\n",
        "def legacy_real():\n",
        "    pass\n",
    );
    assert_exports_with_lines("app/mod.py", doc_only, &[("legacy_real", 6)]);

    let doc_and_real = concat!(
        "'''Example:\n",
        "__all__ = [\"fake_doc_export\"]\n",
        "'''\n",
        "__all__ = [\n",
        "    \"legacy_exported\",  # \"commented_export\"\n",
        "]\n",
        "def hidden_impl():\n",
        "    pass\n",
    );
    assert_exports_with_lines("app/pkg.py", doc_and_real, &[("legacy_exported", 5)]);
}

#[test]
fn extract_exports_handles_annotated_and_forward_ref_python_dunder_all() {
    let multiline_annotated = concat!(
        "__all__: list[str] = [\n",
        "    \"first\",\n",
        "    \"second\",\n",
        "]\n",
        "def hidden():\n",
        "    pass\n",
    );
    assert_exports_with_lines(
        "app/annotated.py",
        multiline_annotated,
        &[("first", 2), ("second", 3)],
    );

    let forward_ref = "__all__: \"list[str]\" = [\"ok\"]\n";
    assert_exports_with_lines("app/forward_ref.py", forward_ref, &[("ok", 1)]);

    let multiline_forward_ref = concat!(
        "__all__: \"list[str]\" = [\n",
        "    \"alpha\",\n",
        "    \"beta\",\n",
        "]\n",
    );
    assert_exports_with_lines(
        "app/multiline_forward_ref.py",
        multiline_forward_ref,
        &[("alpha", 2), ("beta", 3)],
    );
}

#[test]
fn extract_exports_matches_uppercase_extensions_case_insensitively() {
    assert_eq!(
        export_names("src/D.TS", "export const legacyValue = 1;\n"),
        vec!["legacyValue"]
    );
    assert_eq!(
        export_names("src/B.PHP", "<?php\nfunction legacyAction() {}\n"),
        vec!["legacyAction"]
    );
    assert_eq!(
        export_names("app/E.PY", "def legacy_task():\n    pass\n"),
        vec!["legacy_task"]
    );
    assert_eq!(
        export_names("src/LIB.RS", "pub fn legacy_fn() {}\n"),
        vec!["legacy_fn"]
    );
    assert_eq!(
        export_names("pkg/A.GO", "package p\nfunc LegacyRun() {}\n"),
        vec!["LegacyRun"]
    );
    assert_eq!(
        export_names("lib/C.DART", "class LegacyWidget {}\n"),
        vec!["LegacyWidget"]
    );
    assert_eq!(
        export_names("src/App.CS", "public class LegacyService {}\n"),
        vec!["LegacyService"]
    );
}
