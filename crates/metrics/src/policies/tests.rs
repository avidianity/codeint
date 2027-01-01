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

#[test]
fn extract_exports_tracks_type_arguments_and_angle_operators_accurately() {
    assert_exports_with_lines(
        "src/types.ts",
        concat!(
            "export const m: Map<string, Legacy> = new Map();\n",
            "export const nested: Map<string, Array<Legacy>> = new Map(), RealAfterNested = 1;\n",
            "export const a: Map<string, number> = new Map(), Legacy = 1;\n",
            "export const fn1: (x: number) => Map<string, Hidden> = () => new Map(), AfterArrow = 1;\n",
            "export const fn2: Map<string, (x: number) => Hidden> = new Map(), AfterInnerArrow = 2;\n",
            "export const cmp1 = x <= y, cmp2 = x >= y, cmp3 = x << 1, cmp4 = x >> 1, cmp5 = x < y, AfterCmp = 3;\n",
            "export const gen = <T, HiddenParam>(v: T) => v, AfterGenericFn = 4;\n",
        ),
        &[
            ("m", 1),
            ("nested", 2),
            ("RealAfterNested", 2),
            ("a", 3),
            ("Legacy", 3),
            ("fn1", 4),
            ("AfterArrow", 4),
            ("fn2", 5),
            ("AfterInnerArrow", 5),
            ("cmp1", 6),
            ("cmp2", 6),
            ("cmp3", 6),
            ("cmp4", 6),
            ("cmp5", 6),
            ("AfterCmp", 6),
            ("gen", 7),
            ("AfterGenericFn", 7),
        ],
    );
}

#[test]
fn extract_exports_handles_multiline_jsts_destructuring_declarators_enums_and_namespaces() {
    let ts_src = concat!(
        "export const {\n",
        "  a,\n",
        "  foo: LegacyRenamed,\n",
        "  LegacyDefault = 1,\n",
        "  nested: {\n",
        "    inner: [LegacyNested, ...LegacyNestedRest],\n",
        "  } = { inner: [] },\n",
        "  ...LegacyObjRest\n",
        "} = obj;\n",
        "export const [\n",
        "  firstElem,\n",
        "  ,\n",
        "  LegacyArr = 2,\n",
        "  ...LegacyArrRest\n",
        "] = arr;\n",
        "export const multiA = 1,\n",
        "  LegacyConst = 2;\n",
        "export let multiB = 1,\n",
        "  LegacyLet = 2;\n",
        "export var multiC = 1,\n",
        "  LegacyVar = 2;\n",
        "export const enum LegacyConstEnum { A = 1 }\n",
        "export declare const enum LegacyDeclaredEnum { B = 2 }\n",
        "export * as LegacyNs from './mod';\n",
        "export type * as LegacyTypeNs from './types';\n",
        "export * from './bare';\n",
        "export type * from './bare-types';\n",
    );
    assert_exports_with_lines(
        "src/multiline.ts",
        ts_src,
        &[
            ("a", 2),
            ("LegacyRenamed", 3),
            ("LegacyDefault", 4),
            ("LegacyNested", 6),
            ("LegacyNestedRest", 6),
            ("LegacyObjRest", 8),
            ("firstElem", 11),
            ("LegacyArr", 13),
            ("LegacyArrRest", 14),
            ("multiA", 16),
            ("LegacyConst", 17),
            ("multiB", 18),
            ("LegacyLet", 19),
            ("multiC", 20),
            ("LegacyVar", 21),
            ("LegacyConstEnum", 22),
            ("LegacyDeclaredEnum", 23),
            ("LegacyNs", 24),
            ("LegacyTypeNs", 25),
        ],
    );

    let asi_src = concat!(
        "export const a = 1\n",
        "const notExported = 2\n",
        "export const b = 3\n",
        "  , LegacyCommaFirst = 4\n",
        "const alsoNotExported = 5\n",
    );
    assert_exports_with_lines(
        "src/asi.ts",
        asi_src,
        &[("a", 1), ("b", 3), ("LegacyCommaFirst", 4)],
    );
}

#[test]
fn extract_exports_handles_jsts_regex_literals_and_unclosed_jsx_apostrophes() {
    let tsx_src = concat!(
        "const q = /['\"]/;\n",
        "export const LegacyAfterQuotesRegex = 1;\n",
        "const r = /[/`]/;\n",
        "export const LegacyAfterClassRegex = 2;\n",
        "const esc = /\\/\"/;\n",
        "export const LegacyAfterEscapedRegex = 3;\n",
        "if (cond) /['\"]/.test(s);\n",
        "export const LegacyAfterControlRegex = 4;\n",
        "const ratio = a / b + c / d;\n",
        "export const LegacyAfterDivision = 5;\n",
        "const el = <p>don't break</p>;\n",
        "export const LegacyAfterJsxApostrophe = 6;\n",
        "const continued = \"line1 \\\n",
        "export const FakeContinued = 0\";\n",
        "export const LegacyAfterContinued = 7;\n",
    );
    assert_exports_with_lines(
        "src/view.tsx",
        tsx_src,
        &[
            ("LegacyAfterQuotesRegex", 2),
            ("LegacyAfterClassRegex", 4),
            ("LegacyAfterEscapedRegex", 6),
            ("LegacyAfterControlRegex", 8),
            ("LegacyAfterDivision", 10),
            ("LegacyAfterJsxApostrophe", 12),
            ("LegacyAfterContinued", 15),
        ],
    );
}

#[test]
fn extract_exports_handles_raw_and_verbatim_strings_across_go_csharp_rust_dart_and_python() {
    assert_exports_with_lines(
        "pkg/raw.go",
        concat!(
            "package p\n",
            "var a = `\\`\n",
            "func LegacyGoA() {}\n",
            "var b = `\n",
            "func FakeGo() {}\n",
            "\\`\n",
            "func LegacyGoB() {}\n",
        ),
        &[("LegacyGoA", 3), ("LegacyGoB", 7)],
    );

    assert_exports_with_lines(
        "src/Raw.cs",
        concat!(
            "var a = @\"C:\\\";\n",
            "public class LegacyCsA {}\n",
            "var b = $@\"\"\"quoted\"\" \\\";\n",
            "public class LegacyCsB {}\n",
            "var c = @$\"\n",
            "public class FakeCsVerbatim {}\n",
            "\\\";\n",
            "public class LegacyCsC {}\n",
            "var d = \"\"\"\n",
            "public class FakeCsRaw {}\n",
            "\"\"\n",
            "\\\n",
            "\"\"\";\n",
            "public class LegacyCsD {}\n",
            "var e = \"\"\"\"\n",
            "\"\"\"\n",
            "public class FakeCsRaw4 {}\n",
            "\"\"\"\"\n",
            "public class LegacyCsE {}\n",
        ),
        &[
            ("LegacyCsA", 2),
            ("LegacyCsB", 4),
            ("LegacyCsC", 8),
            ("LegacyCsD", 14),
            ("LegacyCsE", 19),
        ],
    );

    assert_exports_with_lines(
        "src/raw.rs",
        concat!(
            "const A: &str = r\"\\\";\n",
            "pub fn legacy_rs_a() {}\n",
            "const B: &str = r#\"pub fn fake_rs() {} \\\"\"#;\n",
            "pub fn legacy_rs_b() {}\n",
            "const C: &[u8] = br\"\\\";\n",
            "pub fn legacy_rs_c() {}\n",
            "const D: &core::ffi::CStr = cr#\"\n",
            "pub fn fake_rs_c() {}\n",
            "\\\"#;\n",
            "pub fn legacy_rs_d() {}\n",
        ),
        &[
            ("legacy_rs_a", 2),
            ("legacy_rs_b", 4),
            ("legacy_rs_c", 6),
            ("legacy_rs_d", 10),
        ],
    );

    assert_exports_with_lines(
        "lib/raw.dart",
        concat!(
            "final a = r'C:\\';\n",
            "class LegacyDartA {}\n",
            "final b = r\"C:\\\";\n",
            "class LegacyDartB {}\n",
            "final c = r'''\n",
            "class FakeDartC {}\n",
            "\\''';\n",
            "class LegacyDartC {}\n",
            "final d = r\"\"\"\n",
            "class FakeDartD {}\n",
            "\\\"\"\";\n",
            "class LegacyDartD {}\n",
        ),
        &[
            ("LegacyDartA", 2),
            ("LegacyDartB", 4),
            ("LegacyDartC", 8),
            ("LegacyDartD", 12),
        ],
    );

    assert_exports_with_lines(
        "app/raw.py",
        concat!(
            "a = r\"escaped \\\" def fake_py_a(): pass\"\n",
            "def legacy_py_a():\n",
            "    pass\n",
            "b = r'escaped \\' def fake_py_b(): pass'\n",
            "def legacy_py_b():\n",
            "    pass\n",
            "c = r\"\"\"\n",
            "def fake_py_c():\n",
            "    pass\n",
            "\\\"\"\"\"\n",
            "def legacy_py_c():\n",
            "    pass\n",
        ),
        &[("legacy_py_a", 2), ("legacy_py_b", 5), ("legacy_py_c", 11)],
    );
}

#[test]
fn extract_exports_preserves_exports_after_semicolonless_literals_comparisons_and_jsx() {
    let src = concat!(
        "export const NAME = 'foo'\n",
        "export const LegacyAfterString = 1\n",
        "export const PATTERN = /foo/\n",
        "export const LegacyAfterRegex = 2\n",
        "export const TMPL = `line1\n",
        "line2`\n",
        "export const LegacyAfterTemplate = 3\n",
        "export const FALLBACK = base || 'x'\n",
        "export const LegacyAfterOrString = 4\n",
        "export let kind: 'a' | 'b'\n",
        "export const LegacyAfterUnion = 5\n",
        "export const s1 = n<10;\n",
        "export const LegacyAfterTightLt = 6;\n",
        "export const s2 = n <10\n",
        "export const LegacyAfterLeftSpaceLt = 7\n",
        "export const s3 = n<\n",
        "  10\n",
        "export const LegacyAfterLineEndLt = 8\n",
        "export const cmp = a < b && c > d, LegacyAfterBoolCmp = 9;\n",
        "export const A = <p>:( </p>;\n",
        "export const LegacyAfterJsx = 10;\n",
        "export { \"foo\" as LegacyStringAlias };\n",
    );
    assert_exports_with_lines(
        "src/asi-and-lt.tsx",
        src,
        &[
            ("NAME", 1),
            ("LegacyAfterString", 2),
            ("PATTERN", 3),
            ("LegacyAfterRegex", 4),
            ("TMPL", 5),
            ("LegacyAfterTemplate", 7),
            ("FALLBACK", 8),
            ("LegacyAfterOrString", 9),
            ("kind", 10),
            ("LegacyAfterUnion", 11),
            ("s1", 12),
            ("LegacyAfterTightLt", 13),
            ("s2", 14),
            ("LegacyAfterLeftSpaceLt", 15),
            ("s3", 16),
            ("LegacyAfterLineEndLt", 18),
            ("cmp", 19),
            ("LegacyAfterBoolCmp", 19),
            ("A", 20),
            ("LegacyAfterJsx", 21),
            ("LegacyStringAlias", 22),
        ],
    );
}

#[test]
fn extract_exports_handles_many_adjacent_regexes_on_single_line() {
    let mut src = String::from("const rs = [");
    for _ in 0..4000 {
        src.push_str("/a/,");
    }
    src.push_str("];\nexport const LegacyAfterManyRegexes = 1;\n");
    assert_exports_with_lines(
        "src/many-regexes.ts",
        &src,
        &[("LegacyAfterManyRegexes", 2)],
    );
}
