use std::time::{Duration, Instant};

use codeint_lang_csharp::CSharp;
use codeint_model::{FileModel, LanguagePlugin, LowerError, Manifest, RepoPath, SourceSet};

const LARGE_INPUT_BOUND: Duration = Duration::from_secs(30);

fn try_lower(path: &str, source: &str) -> Result<FileModel, LowerError> {
    CSharp.lower(&RepoPath::new(path).expect("valid repo path"), source, None)
}

#[test]
fn malformed_truncated_and_adversarial_utf8_inputs_never_panic() {
    let inputs = [
        "\"",
        "@\"",
        "$\"",
        "$@\"",
        "@$\"",
        "\"\"\"",
        "$$\"\"\"",
        "$$\"\"\"{{",
        "$\"{",
        "$\"{\"unclosed",
        "$\"{x:F2",
        "$\"{new { a = 1 }",
        "'",
        "'\\'",
        "'\\é'",
        "\"\\é\"",
        "\"\\",
        "/*",
        "@",
        "@123",
        "$",
        "$$\"notraw\"",
        "class C { void F() { var x = arr?[0; } }",
        "class C { void F() { int a = 🚀; } }",
        "#if DEBUG\nclass C {\n",
        "#else\nclass C {}\n#endif\n",
        "#elif FOO\nclass C {}\n",
        "#endif\n",
        "#if false\n{{{{ \"unterminated /* unclosed\n#endif\nclass C { void F() {} }\n",
        "namespace A;\nclass C { void F() { switch (x) { case : break; } } }\n",
        "namespace A;\nclass C { void F() { var x = a ? ; } }\n",
        "namespace A;\nclass C { void F() { var x = y switch { => 1 }; } }\n",
        "namespace A;\nclass C { (int, ) Broken() => (1, 2); }\n",
        "namespace A;\nclass C { void F() { if () else {} } }\n",
    ];

    for (idx, src) in inputs.iter().enumerate() {
        let _ = try_lower(&format!("src/Adversarial_{idx}.cs"), src);
    }

    let ok_if_false = try_lower(
        "src/InactiveSkip.cs",
        "#if false\n{{{{ \"unterminated /* unclosed\n#endif\nclass C { void F() {} }\n",
    )
    .expect("inactive #if false branch must be skipped cleanly");
    assert_eq!(ok_if_false.functions.len(), 1);

    let ok_unmatched = try_lower(
        "src/UnmatchedDirective.cs",
        "#else\nclass C { void F() {} }\n#endif\n",
    )
    .expect("unmatched preprocessor directives must not crash");
    assert_eq!(ok_unmatched.functions.len(), 1);
}

#[test]
fn deeply_nested_interpolations_and_delimiters_do_not_overflow_stack() {
    let deep_interp = format!(
        "class C {{ string S() => {}{}\"x\"{}; }}\n",
        "$\"{".repeat(4_000),
        "",
        "}\"".repeat(4_000)
    );
    let interp_result = try_lower("src/DeepInterp.cs", &deep_interp);
    assert!(matches!(interp_result, Err(LowerError::Unparsable { .. })));

    let deep_parens = format!(
        "class C {{ int F() => {}1{}; }}\n",
        "(".repeat(4_000),
        ")".repeat(4_000)
    );
    let paren_result = try_lower("src/DeepParens.cs", &deep_parens);
    assert!(matches!(paren_result, Err(LowerError::Unparsable { .. })));

    let deep_if = format!(
        "class C {{ void F(bool a) {{ {}return;{} }} }}\n",
        "if (a) { ".repeat(128),
        " }".repeat(128)
    );
    let ok_if = try_lower("src/NestedIf.cs", &deep_if).expect("moderate nesting lowers");
    assert_eq!(ok_if.functions.len(), 1);
    assert_eq!(ok_if.functions[0].decision_points, 128);
}

#[test]
fn unbalanced_preprocessor_branches_keep_active_branch_cleanly() {
    let source = r#"namespace Preproc;

public class Platform
{
#if NET8_0_OR_GREATER
    public int Run(ReadOnlySpan<char> input)
    {
#elif NET6_0
    public int Run(string input)
    {
#else
    public int Run(object input)
    {
#endif
        return input is not null ? 1 : 0;
    }

#if FEATURE_A
#if NESTED_OFF
    public void Unused() { }
#else
    public void SkippedInner() { }
#endif
#else
    public void SkippedOuter() { { {
#endif
}
"#;
    let model = try_lower("src/Platform.cs", source).expect("preprocessor branches lower cleanly");
    let names: Vec<Option<&str>> = model.functions.iter().map(|f| f.name.as_deref()).collect();
    assert_eq!(names, vec![Some("Run"), Some("Unused")]);
}

#[test]
fn large_sequential_and_nested_functions_lower_within_bound() {
    let mut sequential = String::from("namespace Bench;\npublic class Many {\n");
    for idx in 0..5_000 {
        sequential.push_str(&format!("    public int F{idx}(int x) => x > 0 ? x : 0;\n"));
    }
    sequential.push_str("}\n");

    let start = Instant::now();
    let model = try_lower("src/Many.cs", &sequential).expect("sequential methods lower");
    assert_eq!(model.functions.len(), 5_000);
    assert!(
        start.elapsed() < LARGE_INPUT_BOUND,
        "sequential took {:?}",
        start.elapsed()
    );

    let mut nested =
        String::from("namespace Bench;\npublic class Deep {\n    public int Outer() {\n");
    for idx in 0..80 {
        nested.push_str(&format!("        int L{idx}() {{\n"));
    }
    nested.push_str("        return 1;\n");
    for _ in 0..80 {
        nested.push_str("        }\n");
    }
    nested.push_str("        return L0();\n    }\n}\n");

    let start_nested = Instant::now();
    let nested_model = try_lower("src/Deep.cs", &nested).expect("nested local functions lower");
    assert_eq!(nested_model.functions.len(), 81);
    assert!(
        start_nested.elapsed() < LARGE_INPUT_BOUND,
        "nested took {:?}",
        start_nested.elapsed()
    );
}

#[test]
fn chained_lambdas_and_chained_less_than_comparisons_complete_fast_without_stack_overflow() {
    let mut chained_lambdas =
        String::from("namespace Bench;\npublic class Chain {\n    public object Make() => ");
    for idx in 0..15_000 {
        chained_lambdas.push_str(&format!("x{idx} => "));
    }
    chained_lambdas.push_str("1;\n}\n");

    let lambda_start = Instant::now();
    let lambda_result = try_lower("src/ChainedLambdas.cs", &chained_lambdas);
    assert!(
        matches!(lambda_result, Err(LowerError::Unparsable { .. })),
        "expected nesting depth error, got {lambda_result:?}"
    );
    assert!(
        lambda_start.elapsed() < Duration::from_secs(5),
        "chained lambdas took {:?}",
        lambda_start.elapsed()
    );

    let mut chained_lt =
        String::from("namespace Bench;\npublic class Compare {\n    public bool Check(int a) => a");
    for _ in 0..10_000 {
        chained_lt.push_str(" < a");
    }
    chained_lt.push_str(";\n}\n");

    let lt_start = Instant::now();
    let lt_model = try_lower("src/ChainedLessThan.cs", &chained_lt)
        .expect("chained comparisons must lower cleanly");
    assert_eq!(lt_model.functions.len(), 1);
    assert_eq!(lt_model.functions[0].decision_points, 0);

    let mut lambda_lt = String::from(
        "namespace Bench;\npublic class LambdaCompare {\n    public object Make() => (int a) => a",
    );
    for _ in 0..10_000 {
        lambda_lt.push_str(" < a");
    }
    lambda_lt.push_str(";\n}\n");
    let lambda_lt_model =
        try_lower("src/LambdaChainedLessThan.cs", &lambda_lt).expect("lambda comparisons lower");
    assert_eq!(lambda_lt_model.functions.len(), 2);
    assert!(
        lt_start.elapsed() < Duration::from_secs(5),
        "chained comparisons took {:?}",
        lt_start.elapsed()
    );
}

fn assert_linear_ternary(path: &str, source: &str, count: u32) {
    let expected_cognitive = count * (count + 1) / 2;
    let start = Instant::now();
    let model = try_lower(path, source).expect("chained ternaries lower");
    let elapsed = start.elapsed();
    assert_eq!(model.functions.len(), 1);
    assert_eq!(model.functions[0].decision_points, count);
    assert_eq!(model.functions[0].cognitive_complexity, expected_cognitive);
    assert!(elapsed < Duration::from_secs(1), "{path} took {elapsed:?}");
}

#[test]
fn deeply_chained_true_and_false_branch_ternaries_lower_in_linear_time() {
    let count: u32 = 5_000;
    let true_branch = format!(
        "namespace Bench;\npublic class TernaryTrue {{\n    public int Eval(bool a) => {}1{};\n}}\n",
        "a ? ".repeat(count as usize),
        " : 2".repeat(count as usize),
    );
    assert_linear_ternary("src/TernaryTrue.cs", &true_branch, count);

    let false_branch = format!(
        "namespace Bench;\npublic class TernaryFalse {{\n    public int Eval(bool a) => {}2;\n}}\n",
        "a ? 1 : ".repeat(count as usize),
    );
    assert_linear_ternary("src/TernaryFalse.cs", &false_branch, count);
}

#[test]
fn repeated_greater_than_question_bracket_lowers_in_linear_time() {
    let plus_chain = format!(
        "class C {{ void F() {{ var x = {}0; }} }}\n",
        "a > ? [1] + ".repeat(8_000),
    );
    let start_plus = Instant::now();
    let plus_model = try_lower("src/GtQBracketPlus.cs", &plus_chain).expect("plus chain lowers");
    let elapsed_plus = start_plus.elapsed();
    assert_eq!(plus_model.functions.len(), 1);
    assert!(
        elapsed_plus < Duration::from_secs(2),
        "plus chain took {elapsed_plus:?}"
    );

    let comma_chain = format!(
        "class C {{ void F() {{ var x = M({}0); }} }}\n",
        "a > ? [x], ".repeat(8_000),
    );
    let start_comma = Instant::now();
    let comma_model =
        try_lower("src/GtQBracketComma.cs", &comma_chain).expect("comma chain lowers");
    let elapsed_comma = start_comma.elapsed();
    assert_eq!(comma_model.functions.len(), 1);
    assert!(
        elapsed_comma < Duration::from_secs(2),
        "comma chain took {elapsed_comma:?}"
    );
}

#[test]
fn repeated_nullable_array_suffixes_and_attribute_runs_lower_in_linear_time() {
    let count = 8_000usize;
    let bound = Duration::from_secs(2);
    let cases = [
        (
            "src/RepeatQEmptyArray.cs",
            format!(
                "class C {{ void F() {{ var x = {}0; }} }}\n",
                "? [] ".repeat(count)
            ),
            SourceSet::Production,
        ),
        (
            "src/RepeatQRankArray.cs",
            format!(
                "class C {{ void F() {{ var x = {}0; }} }}\n",
                "? [,] ".repeat(count)
            ),
            SourceSet::Production,
        ),
        (
            "src/RepeatAttrsProd.cs",
            format!("class C {{ {} void M() {{}} }}\n", "[A]".repeat(count)),
            SourceSet::Production,
        ),
        (
            "src/RepeatAttrsTest.cs",
            format!(
                "class C {{ {}[Test] void M() {{}} }}\n",
                "[A]".repeat(count)
            ),
            SourceSet::Test,
        ),
        (
            "src/RepeatAttrsTopLevel.cs",
            format!("{} void M() {{}}\n", "[A]".repeat(count)),
            SourceSet::Production,
        ),
        (
            "src/RepeatArrayType.cs",
            format!("class C {{ int{}? x = null; }}\n", "[]".repeat(count)),
            SourceSet::Production,
        ),
        (
            "src/RepeatArrayTopLevel.cs",
            format!("int{}? x = null;\n", "[]".repeat(count)),
            SourceSet::Production,
        ),
        (
            "src/RepeatQAttrAngle.cs",
            format!(
                "class C {{ void F() {{ var x = {}0; }} }}\n",
                "?[A] X<".repeat(count)
            ),
            SourceSet::Production,
        ),
        (
            "src/RepeatNestedListPatternAttrs.cs",
            format!(
                "class C {{ bool F(object o) => o is ({}{}{}); }}\n",
                "([".repeat(100),
                "([Test] and Array), ".repeat(1_000),
                "])".repeat(100)
            ),
            SourceSet::Production,
        ),
        (
            "src/RepeatGenericPatternChain.cs",
            format!(
                "class C {{ bool F(object o) => {}false; }}\n",
                "o is Box<int[]>([Test] and Array) || ".repeat(2_000)
            ),
            SourceSet::Production,
        ),
    ];

    for (path, source, expected_set) in cases {
        let start = Instant::now();
        let model = try_lower(path, &source).expect("linear-time case lowers");
        let elapsed = start.elapsed();
        assert_eq!(model.source_set, expected_set, "source_set for {path}");
        assert!(
            elapsed < bound,
            "{path} took {elapsed:?}, expected < {bound:?}"
        );
    }
}

#[test]
fn repeated_top_level_decl_modifiers_lower_in_linear_time_and_split_declarations_cleanly() {
    let count = 8_000usize;
    let bound = Duration::from_secs(2);
    let scaling_cases = [
        (
            "src/RepeatStaticMod.cs",
            format!("{}int x = 0;\n", "static ".repeat(count)),
        ),
        (
            "src/RepeatPublicMod.cs",
            format!("{}int x = 0;\n", "public ".repeat(count)),
        ),
        (
            "src/RepeatPartialMod.cs",
            format!("{}int x = 0;\n", "partial ".repeat(count)),
        ),
        (
            "src/RepeatAsyncMod.cs",
            format!("{}int x = 0;\n", "async ".repeat(count)),
        ),
        (
            "src/RepeatAttrStaticMod.cs",
            format!("{}int x = 0;\n", "[A] static ".repeat(count)),
        ),
        (
            "src/RepeatNamespaceStaticMod.cs",
            format!("namespace N;\n{}int x = 0;\n", "static ".repeat(count)),
        ),
    ];

    for (path, source) in scaling_cases {
        let start = Instant::now();
        let _ = try_lower(path, &source).expect("modifier run lowers");
        let elapsed = start.elapsed();
        assert!(
            elapsed < bound,
            "{path} took {elapsed:?}, expected < {bound:?}"
        );
    }

    let partial_then_local = try_lower(
        "src/PartialThenLocal.cs",
        "partial();\nstatic void Helper() {}\n",
    )
    .expect("contextual modifier call then local fn lowers");
    assert!(partial_then_local.program_start);
    let partial_names: Vec<Option<&str>> = partial_then_local
        .functions
        .iter()
        .map(|f| f.name.as_deref())
        .collect();
    assert_eq!(partial_names, vec![Some("<top-level>"), Some("Helper")]);

    let top_then_class = try_lower(
        "src/TopThenClass.cs",
        concat!(
            "async(1);\n",
            "partial = 1;\n",
            "file.Read();\n",
            "var x = static () => 1;\n",
            "Console.WriteLine(1);\n",
            "public class Foo { void M() {} }\n",
        ),
    )
    .expect("top-level contextual modifiers then class lowers");
    assert!(top_then_class.program_start);
    let class_names: Vec<Option<&str>> = top_then_class
        .functions
        .iter()
        .map(|f| f.name.as_deref())
        .collect();
    assert_eq!(class_names, vec![Some("<top-level>"), None, Some("M")]);
}

fn active_function_names(source: &str) -> Vec<String> {
    try_lower("src/Service.cs", source)
        .expect("preprocessor source lowers")
        .functions
        .into_iter()
        .filter_map(|function| function.name)
        .collect()
}

fn two_branch_source(header: &str, condition: &str) -> String {
    format!(
        "{header}namespace App;\npublic class Service\n{{\n#if {condition}\n    public void IfBranch() {{ }}\n#else\n    public void ElseBranch() {{ }}\n#endif\n}}\n"
    )
}

#[test]
fn preprocessor_conditions_that_are_false_for_every_build_skip_their_branch() {
    for (header, condition) in [
        ("", "false || false"),
        ("", "false && UNKNOWN"),
        ("", "!(true || UNKNOWN)"),
        ("", "true == false"),
        ("", "(true != true)"),
        ("#define FEATURE\n", "!FEATURE"),
        ("#define FEATURE\n#undef FEATURE\n", "FEATURE"),
        ("#undef DEBUG\n", "DEBUG && UNKNOWN"),
    ] {
        assert_eq!(
            active_function_names(&two_branch_source(header, condition)),
            ["ElseBranch"],
            "{header}#if {condition}"
        );
    }
}

#[test]
fn preprocessor_conditions_that_some_build_makes_true_keep_their_branch() {
    for (header, condition) in [
        ("", "true"),
        ("", "DEBUG"),
        ("", "!DEBUG"),
        ("", "DEBUG || false"),
        ("", "DEBUG == RELEASE"),
        ("#define FEATURE\n", "FEATURE"),
        ("#undef FEATURE\n", "!FEATURE"),
        ("", "not a valid ( expression"),
    ] {
        assert_eq!(
            active_function_names(&two_branch_source(header, condition)),
            ["IfBranch"],
            "{header}#if {condition}"
        );
    }
}

#[test]
fn false_preprocessor_expression_measures_the_active_else_branch() {
    let source = "#if false || false
public class Service { public int Evaluate() => 0; }
#else
public class Service {
  public int Evaluate(int value) {
    if (value < 0) return -value;
    return value;
  }
}
#endif
";
    let model = try_lower("src/Service.cs", source).expect("lowers");
    assert_eq!(model.functions.len(), 1);
    assert_eq!(model.functions[0].line, 5);
    assert_eq!(model.functions[0].cognitive_complexity, 1);
}

#[test]
fn deeply_nested_preprocessor_condition_counts_as_active_without_overflow() {
    let depth = 100_000;
    let condition = format!("{}false{}", "(".repeat(depth), ")".repeat(depth));
    assert_eq!(
        active_function_names(&two_branch_source("", &condition)),
        ["IfBranch"]
    );
    let negations = format!("{}true", "!".repeat(depth));
    assert_eq!(
        active_function_names(&two_branch_source("", &negations)),
        ["IfBranch"]
    );
    for operator in ["||", "&&", "=="] {
        let chain = format!("{}false", format!("false {operator} ").repeat(depth));
        assert_eq!(
            active_function_names(&two_branch_source("", &chain)),
            ["IfBranch"],
            "{operator}"
        );
    }
}

#[test]
fn symbols_set_inside_a_conditional_branch_vary_with_the_build() {
    for header in [
        "#if DEBUG\n#define FEATURE\n#endif\n",
        "#if true\n#undef FEATURE\n#endif\n#define FEATURE\n",
        "#if false\n#define FEATURE\n#endif\n",
    ] {
        assert_eq!(
            active_function_names(&two_branch_source(header, "!FEATURE")),
            ["IfBranch"],
            "{header}"
        );
    }
}

#[test]
fn symbols_with_combining_marks_are_tracked_like_roslyn() {
    assert_eq!(
        active_function_names(&two_branch_source("#define e\u{301}x\n", "!e\u{301}x")),
        ["ElseBranch"]
    );
}

#[test]
fn xml_manifest_with_many_unique_attributes_parses_in_linear_time_and_rejects_duplicates() {
    let mut wide_csproj = String::from("<Project Sdk=\"Microsoft.NET.Sdk\"");
    for idx in 0..40_000 {
        wide_csproj.push_str(&format!(" a{idx}=\"{idx}\""));
    }
    wide_csproj.push_str(
        "><ItemGroup><PackageReference Include=\"Newtonsoft.Json\" Version=\"13.0.3\" /></ItemGroup></Project>",
    );

    let start = Instant::now();
    let analyzed = CSharp
        .analyze_manifests(vec![Manifest {
            path: "src/Wide/Wide.csproj".to_owned(),
            text: wide_csproj,
        }])
        .expect("analyze wide manifest");
    let elapsed = start.elapsed();

    assert!(
        analyzed.invalid_manifests.is_empty(),
        "unexpected invalid manifests: {:?}",
        analyzed.invalid_manifests
    );
    assert_eq!(analyzed.workspace_packages, vec!["src/Wide"]);
    assert!(
        analyzed
            .declared_dependencies
            .iter()
            .any(|dep| dep.name == "Newtonsoft.Json"),
        "expected declared dependency in {:?}",
        analyzed.declared_dependencies
    );
    assert!(
        elapsed < Duration::from_secs(1),
        "wide XML manifest took {elapsed:?}, expected < 1s"
    );

    let dup_root = CSharp
        .analyze_manifests(vec![Manifest {
            path: "src/Dup/Dup.csproj".to_owned(),
            text: "<Project Sdk=\"Microsoft.NET.Sdk\" Sdk=\"Microsoft.NET.Sdk.Web\" />".to_owned(),
        }])
        .expect("analyze duplicate attribute manifest");
    assert_eq!(dup_root.invalid_manifests.len(), 1);
    assert_eq!(dup_root.invalid_manifests[0].path, "src/Dup/Dup.csproj");
    assert!(
        dup_root.invalid_manifests[0]
            .message
            .contains("duplicate XML attribute \"Sdk\""),
        "unexpected error message: {}",
        dup_root.invalid_manifests[0].message
    );

    let mut late_dup = String::from("<Project Sdk=\"Microsoft.NET.Sdk\"");
    for idx in 0..100 {
        late_dup.push_str(&format!(" a{idx}=\"{idx}\""));
    }
    late_dup.push_str(" a0=\"dup\" />");
    let dup_late = CSharp
        .analyze_manifests(vec![Manifest {
            path: "src/LateDup/LateDup.csproj".to_owned(),
            text: late_dup,
        }])
        .expect("analyze late duplicate attribute manifest");
    assert_eq!(dup_late.invalid_manifests.len(), 1);
    assert!(
        dup_late.invalid_manifests[0]
            .message
            .contains("duplicate XML attribute \"a0\""),
        "unexpected error message: {}",
        dup_late.invalid_manifests[0].message
    );
}
