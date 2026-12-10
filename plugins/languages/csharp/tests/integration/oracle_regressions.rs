use codeint_lang_csharp::CSharp;
use codeint_model::{FileModel, LanguagePlugin, RepoPath, TokenKind};

fn scan(path: &str, source: &str) -> FileModel {
    CSharp
        .lower(&RepoPath::new(path).expect("repo path"), source, None)
        .expect("lower csharp source")
}

fn decisions_for(model: &FileModel, name: &str) -> u32 {
    model
        .functions
        .iter()
        .find(|func| func.name.as_deref() == Some(name))
        .expect("named function")
        .decision_points
}

fn rule_lines(model: &FileModel, rule: &str) -> Vec<u32> {
    model
        .flagged_lines
        .iter()
        .filter_map(|hit| (hit.rule == rule).then_some(hit.line))
        .collect()
}

#[test]
fn interpolated_string_segments_with_delimiters_and_punct_do_not_corrupt_functions_or_rules() {
    let source = r##"namespace Formatters;

public class BracketedFormatter
{
    public string Target { get; }
    public string Slot { get; }

    public BracketedFormatter(string target, string slot)
    {
        Target = target;
        Slot = slot;
    }

    public string RenderBrackets()
    {
        return $"{Target}[{Slot}]";
    }

    public string RenderParensAndPunct(int a, int b)
    {
        string regular = $"{a}({b});{a}:{b}?{a}&&{b}";
        string verbatim = $@"{a}[{b}]{a}({b})";
        string raw = $$"""{{a}}[{{b}}]({{a}})""";
        return a > b ? regular : verbatim + raw;
    }
}
"##;

    let model = scan("src/BracketedFormatter.cs", source);
    let names: Vec<Option<&str>> = model.functions.iter().map(|f| f.name.as_deref()).collect();
    assert_eq!(
        names,
        vec![
            Some("BracketedFormatter"),
            Some("RenderBrackets"),
            Some("RenderParensAndPunct"),
        ]
    );
    assert_eq!(decisions_for(&model, "RenderBrackets"), 0);
    assert_eq!(decisions_for(&model, "RenderParensAndPunct"), 1);
}

#[test]
fn lambdas_inside_constructor_and_primary_constructor_base_initializers_are_extracted() {
    let source = r#"using System;

namespace Wiring;

public class BaseNode
{
    public BaseNode(Func<int, int> transform, Func<string, string>? format = null)
    {
        _ = transform;
        _ = format;
    }
}

public class ChildNode : BaseNode
{
    public ChildNode()
        : base(x => x > 0 ? x : 0, static s => s.Trim())
    {
    }

    public ChildNode(int fallback)
        : base(_ => fallback)
        => Touch();

    private void Touch()
    {
    }
}

public class PrimaryChild(int offset) : BaseNode(value => value + offset)
{
    public int Offset => offset;
}
"#;

    let model = scan("src/Wiring.cs", source);
    let spans: Vec<(u32, u32, u32, Option<&str>)> = model
        .functions
        .iter()
        .map(|f| (f.line, f.end_line, f.decision_points, f.name.as_deref()))
        .collect();
    assert_eq!(
        spans,
        vec![
            (7, 11, 0, Some("BaseNode")),
            (16, 19, 0, Some("ChildNode")),
            (17, 17, 1, None),
            (17, 17, 0, None),
            (21, 23, 0, Some("ChildNode")),
            (22, 22, 0, None),
            (25, 27, 0, Some("Touch")),
            (30, 30, 0, None),
            (32, 32, 0, Some("Offset")),
        ]
    );
}

#[test]
fn ternary_after_is_primitive_type_pattern_counts_decision_point_without_nullable_false_positives()
{
    let source = r#"namespace Patterns;

public class Classifier
{
    public int Classify(object? value, bool flag)
    {
        int? nullableLocal = null;
        string? nullableText = flag ? "yes" : "no";
        if (value is int? maybeInt)
        {
            nullableLocal = maybeInt;
        }
        int nested = value == null
            ? 0
            : value is string
                ? 1
                : value is not int
                    ? 2
                    : value is double or decimal
                        ? 3
                        : 4;
        int bound = value is int? parsed ? parsed.Value : 0;
        return (nullableLocal ?? 0) + nullableText.Length + nested + bound;
    }
}
"#;

    let model = scan("src/Classifier.cs", source);
    assert_eq!(decisions_for(&model, "Classify"), 9);
}

#[test]
fn nullable_array_syntax_works_in_local_functions_type_args_and_using_aliases() {
    let source = r#"using System.Collections.Generic;
using NullableRows = Acme.Data.RecordRow?[];

namespace Acme.Reports;

public class TableBuilder
{
    public IEnumerable<object?[]> Rows<T>(T seed) where T : IEnumerable<int?[]>
    {
        static object?[] MakeRow(int? first, string? second) => [first, second];
        yield return MakeRow(1, "ok");
    }
}
"#;

    let model = scan("src/TableBuilder.cs", source);
    let specifiers: Vec<&str> = model.runtime_import_specifiers().collect();
    assert_eq!(
        specifiers,
        vec!["Acme.Data.RecordRow", "System.Collections.Generic"]
    );
    let names: Vec<Option<&str>> = model.functions.iter().map(|f| f.name.as_deref()).collect();
    assert_eq!(names, vec![Some("Rows"), Some("MakeRow")]);
}

#[test]
fn csharp_14_extension_blocks_extract_inner_members_and_preserve_literal_extension_constructors() {
    let source = r#"using System.Collections.Generic;

namespace Extensions;

public static class NumericExtensions
{
    extension(double)
    {
        public static bool IsPositive(double value)
        {
            return value > 0 && value < double.PositiveInfinity;
        }

        public static double Zero => 0.0;
    }

    extension<T>(IReadOnlyList<T> items) where T : struct
    {
        public int SafeCount => items.Count > 0 ? items.Count : 0;
    }
}

public class extension
{
    public extension()
    {
    }
}
"#;

    let model = scan("src/NumericExtensions.cs", source);
    let expected = [
        ("IsPositive", 9, 12, 1),
        ("Zero", 14, 14, 0),
        ("SafeCount", 19, 19, 1),
        ("extension", 25, 27, 0),
    ];
    assert_eq!(model.functions.len(), expected.len());
    for (actual, (name, line, end_line, decisions)) in model.functions.iter().zip(expected) {
        assert_eq!(actual.name.as_deref(), Some(name));
        assert_eq!(
            (actual.line, actual.end_line, actual.decision_points),
            (line, end_line, decisions)
        );
    }
}

#[test]
fn trailing_semicolon_after_type_namespace_or_enum_does_not_create_top_level_function() {
    let source = r#"using System;

public class ServiceBag(int id)
{
    public int Id { get; } = id;
};

public enum RunMode
{
    Fast,
    Safe,
};

namespace InnerBox
{
    public struct EmptyStruct
    {
    };
};
"#;

    let model = scan("src/ServiceBag.cs", source);
    assert_eq!(
        model.functions.len(),
        0,
        "unexpected functions: {:?}",
        model.functions
    );
    assert!(!model.program_start);
}

#[test]
fn flagged_line_rules_avoid_false_positives_on_else_if_chains_preproc_guards_and_braceless_loops() {
    let clean_cases = [
        (
            "src/ElseIfChain.cs",
            r#"class C {
    void Run(bool a, bool b) {
        if (a) {
            Work();
        } else if (b) {
            throw new InvalidOperationException();
        } else {
            Fallback();
        }
    }
}
"#,
        ),
        (
            "src/PreprocGuardedBool.cs",
            r#"class C {
    bool Supports(int code) {
#if FEATURE_EXTRA
        if (code == 7) {
            return true;
        }
#endif
        return false;
    }
}
"#,
        ),
        (
            "src/BracelessLoopBool.cs",
            r#"class C {
    bool AllValid(int[] items) {
        foreach (var item in items)
            if (item < 0)
                return false;

        return true;
    }

    bool NoneNegative(int[] items) {
        for (int i = 0; i < items.Length; i++)
            if (items[i] < 0) {
                return false;
            }
        return true;
    }

    bool DrainWhile(Func<int?> next) {
        while (next() is int value)
            if (value == 0) return false;
        return true;
    }
}
"#,
        ),
    ];

    for (path, src) in clean_cases {
        let model = scan(path, src);
        assert!(
            model.flagged_lines.is_empty(),
            "unexpected flagged lines in {path}: {:?}",
            model.flagged_lines
        );
    }

    let same_preproc_bool = scan(
        "src/SamePreprocBool.cs",
        r#"class C {
    bool Supports(int code) {
#if FEATURE_EXTRA
        if (code == 7) {
            return true;
        }
        return false;
#else
        return code == 0;
#endif
    }
}
"#,
    );
    assert_eq!(
        rule_lines(&same_preproc_bool, "if-else-returns-boolean"),
        vec![4, 5, 6, 7]
    );

    let inner_preproc_else = scan(
        "src/InnerPreprocElse.cs",
        r#"class C {
    int Pick(bool flag) {
        if (flag) {
#if DEBUG
            Log();
#endif
            return 1;
        } else {
            return 2;
        }
    }
}
"#,
    );
    assert_eq!(
        rule_lines(&inner_preproc_else, "else-after-return"),
        vec![8, 9, 10]
    );
}

#[test]
fn unicode_format_characters_such_as_repeated_bom_and_soft_hyphen_lower_cleanly() {
    let double_bom = "\u{feff}\u{feff}using System;\n\u{feff}namespace Formatting;\npublic class Sample\n{\n    public int Check\u{00ad}Value(int x) => x > 0 ? x : 0;\n    public int \u{00ad}Other() { return 1; }\n}\n";
    let model = scan("src/Formatting.cs", double_bom);
    assert_eq!(model.functions.len(), 2);
    assert_eq!(
        model.functions[0].name.as_deref(),
        Some("Check\u{00ad}Value")
    );
    assert_eq!(model.functions[0].decision_points, 1);
    assert_eq!(model.functions[1].name.as_deref(), Some("Other"));
    assert_eq!(model.functions[1].decision_points, 0);
}

#[test]
fn unicode_escapes_and_extern_alias_directives_match_roslyn() {
    let escaped = scan(
        "src/Escapes.cs",
        concat!(
            "namespace Escapes;\n",
            "public class Sample {\n",
            "    public int F\\u006fo(int \\u0061) {\n",
            "        int b\\U00000061r = \\u0061;\n",
            "        return b\\U00000061r;\n",
            "    }\n",
            "}\n",
        ),
    );
    assert_eq!(escaped.functions.len(), 1);
    assert_eq!(escaped.functions[0].name.as_deref(), Some("Foo"));

    let aliased = scan(
        "src/ExternClient.cs",
        concat!(
            "extern alias MyAlias;\n",
            "using MyAlias::SomeNs.Sub;\n",
            "namespace Consumer;\n",
            "public class Client { public int Call() => 1; }\n",
        ),
    );
    assert!(!aliased.program_start);
    assert_eq!(aliased.functions.len(), 1);
    assert_eq!(aliased.functions[0].name.as_deref(), Some("Call"));
    assert_eq!(
        aliased.runtime_import_specifiers().collect::<Vec<_>>(),
        vec!["SomeNs.Sub"]
    );

    let all_extern_forms = scan(
        "src/ExternForms.cs",
        concat!(
            "extern alias Primary;\n",
            "extern alias @extra;\n",
            "using Primary::Acme.Widgets;\n",
            "using static Primary::Acme.Helpers.MathOps;\n",
            "using SubType = @extra::Acme.Models.Item;\n",
            "namespace Inner {\n",
            "    extern alias Scoped;\n",
            "    using Scoped::Acme.ScopedLib;\n",
            "    public class Box { public int Id() => 1; }\n",
            "}\n",
        ),
    );
    assert_eq!(
        all_extern_forms
            .runtime_import_specifiers()
            .collect::<Vec<_>>(),
        vec![
            "Acme.Helpers.MathOps",
            "Acme.Models.Item",
            "Acme.ScopedLib",
            "Acme.Widgets",
        ]
    );
}

#[test]
fn case_when_ternary_bitwise_is_pattern_and_explicit_lambda_return_match_roslyn() {
    let case_when = scan(
        "src/Guarded.cs",
        r#"namespace Cases;
public class Guarded
{
    public int Match(object obj, bool flag)
    {
        switch (obj)
        {
            case int n when flag ? n > 0 : default(bool):
                return n;
            default:
                return 0;
        }
    }
}
"#,
    );
    assert_eq!(decisions_for(&case_when, "Match"), 2);

    let bitwise = scan(
        "src/Bitwise.cs",
        "namespace Patterns;\npublic class Bitwise { public bool Check(int x, bool and, bool y) => x is > 0 & and & y; }\n",
    );
    assert_eq!(decisions_for(&bitwise, "Check"), 0);

    let explicit_lambda = scan(
        "src/ExplicitReturn.cs",
        r#"using System;
namespace Lambdas;
public class ExplicitReturn
{
    public Func<int, int> Build()
    {
        return static
            int
            (int x) =>
            {
                return x + 1;
            };
    }
}
"#,
    );
    let anon = explicit_lambda
        .functions
        .iter()
        .find(|f| f.name.is_none())
        .expect("explicit return type lambda");
    assert_eq!((anon.line, anon.end_line), (7, 12));
}

fn cognitive_for(model: &FileModel, name: &str) -> u32 {
    model
        .functions
        .iter()
        .find(|func| func.name.as_deref() == Some(name))
        .expect("named function")
        .cognitive_complexity
}

fn lambda_summaries(model: &FileModel) -> Vec<(u32, u32, u32, u32)> {
    model
        .functions
        .iter()
        .filter(|func| func.name.is_none())
        .map(|func| {
            (
                func.line,
                func.end_line,
                func.decision_points,
                func.cognitive_complexity,
            )
        })
        .collect()
}

#[test]
fn relational_comparisons_with_ternaries_and_lambdas_are_not_misclassified_as_generics() {
    let source = r#"using System;
using System.Collections.Generic;

namespace Comparisons;

public class Relations
{
    public bool DirectTernary(int a, int b, int c, int d)
    {
        return a < b ? c > d : false;
    }

    public bool MemberTernary(int a, int b, List<int> xs, int min)
    {
        return a < b ? xs.Count > min : false;
    }

    public (bool, bool) PairedTernary(int a, int b, int c, int d, bool flag)
    {
        return Pair(a < b, flag ? c > d : false);
    }

    public void LambdaSiblingArg(int a, int b, int c, bool flag)
    {
        Call(x => x < a, c > b && flag);
    }

    public Func<int, bool> LambdaTernary(int a, int b, int c)
    {
        return x => x < a ? c > b : false;
    }

    public Dictionary<string, List<Func<int?, bool>>> ValidGenerics(
        List<List<int>> nested,
        Func<(int?, Func<int, bool>)> tupleFn,
        bool flag,
        bool ok)
    {
        Call(x => new Dictionary<int, string>(), flag && ok);
        return new Dictionary<string, List<Func<int?, bool>>>();
    }
}
"#;

    let model = scan("src/Relations.cs", source);
    assert_eq!(
        (
            decisions_for(&model, "DirectTernary"),
            cognitive_for(&model, "DirectTernary")
        ),
        (1, 1)
    );
    assert_eq!(
        (
            decisions_for(&model, "MemberTernary"),
            cognitive_for(&model, "MemberTernary")
        ),
        (1, 1)
    );
    assert_eq!(
        (
            decisions_for(&model, "PairedTernary"),
            cognitive_for(&model, "PairedTernary")
        ),
        (1, 1)
    );
    assert_eq!(
        (
            decisions_for(&model, "LambdaSiblingArg"),
            cognitive_for(&model, "LambdaSiblingArg")
        ),
        (1, 1)
    );
    assert_eq!(
        (
            decisions_for(&model, "LambdaTernary"),
            cognitive_for(&model, "LambdaTernary")
        ),
        (0, 0)
    );
    assert_eq!(
        (
            decisions_for(&model, "ValidGenerics"),
            cognitive_for(&model, "ValidGenerics")
        ),
        (1, 1)
    );

    assert_eq!(
        lambda_summaries(&model),
        vec![(25, 25, 0, 0), (30, 30, 1, 1), (39, 39, 0, 0)]
    );
}

#[test]
fn unicode_escaped_keyword_identifiers_do_not_suppress_ternaries() {
    let source = concat!(
        "namespace EscapedKeywords;\n",
        "public class Sample\n",
        "{\n",
        "    public bool \\u0069f(int x) => x > 0;\n",
        "    public int CallIf(int x) { return \\u0069f(x) ? 1 : 2; }\n",
        "    public int UseElse(bool \\u0065lse) { return \\u0065lse ? 1 : 2; }\n",
        "    public int UseIs(bool flag, int \\u0069s) { return flag ? \\u0069s : 0; }\n",
        "}\n",
    );

    let model = scan("src/EscapedKeywords.cs", source);
    for method in ["CallIf", "UseElse", "UseIs"] {
        assert_eq!(decisions_for(&model, method), 1, "decisions for {method}");
        assert_eq!(cognitive_for(&model, method), 1, "cognitive for {method}");
    }
}

#[test]
fn else_after_return_handles_inner_braced_blocks_without_false_positives() {
    let after_block = scan(
        "src/ElseAfterBlock.cs",
        r#"class C {
    public int ElseAfterBlockThenReturn(bool a, bool b)
    {
        if (a) {
            if (b) {
                Console.WriteLine("hi");
            }
            return 1;
        } else {
            return 2;
        }
    }

    public object ReturnInitializerThenElse(bool a)
    {
        if (a) {
            return new { Value = 1 };
        } else {
            return new { Value = 2 };
        }
    }
}
"#,
    );
    assert_eq!(
        rule_lines(&after_block, "else-after-return"),
        vec![9, 10, 11, 18, 19, 20]
    );

    let conditional_inner = scan(
        "src/ConditionalInnerReturn.cs",
        r#"class C {
    public int OnlyInnerReturn(bool a, bool b)
    {
        if (a) {
            if (b) {
                return 1;
            }
        } else {
            return 2;
        }
        return 3;
    }

    public int InnerElseBracelessReturn(bool a, bool b)
    {
        if (a) {
            if (b) {
                Console.WriteLine("hi");
            } else return 1;
        } else {
            return 2;
        }
        return 3;
    }
}
"#,
    );
    assert!(
        rule_lines(&conditional_inner, "else-after-return").is_empty(),
        "unexpected else-after-return: {:?}",
        conditional_inner.flagged_lines
    );
}

fn source_lines_for(model: &FileModel, name: &str) -> u32 {
    model
        .functions
        .iter()
        .find(|func| func.name.as_deref() == Some(name))
        .expect("named function")
        .source_lines
}

#[test]
fn attributed_explicit_return_and_plain_lambdas_start_after_attributes_matching_roslyn() {
    let source = r#"using System;
namespace Lambdas;
public class AttributedReturn
{
    public Func<int, int> Build(int offset)
    {
        return [MyAttr]
            static
            int
            (int x) =>
            {
                if (x > 0) { return x + offset; }
                return 0;
            };
    }

    public Func<int, int> BuildPlain()
    {
        return [First]
            [Second]
            (int x) => x > 0 ? x : 0;
    }
}
"#;
    let model = scan("src/AttributedReturn.cs", source);
    assert_eq!(
        lambda_summaries(&model),
        vec![(8, 14, 1, 1), (21, 21, 1, 1)]
    );
    assert_eq!(source_lines_for(&model, "Build"), 4);
    assert_eq!(source_lines_for(&model, "BuildPlain"), 5);
}

#[test]
fn ternary_colon_comparisons_are_not_misclassified_as_generics_while_property_patterns_stay_generics()
 {
    let source = r#"using System;
using System.Collections.Generic;

namespace TernaryColon;

public class Comparisons
{
    public void WithAnd(bool flag, int a, int b, int c, int d, bool other)
    {
        Call(
            x => flag ? false : a < b,
            c > d && other
        );
    }

    public void WithTernary(bool flag, int a, int b, int c, int d)
    {
        Call(
            x => flag ? false : a < b,
            c > d ? true : false
        );
    }

    public void WithTrailingParen(bool flag, int a, int b, int c, int d)
    {
        Call(
            x => flag ? false : a < b,
            c > d
        );
    }

    public int PropertyPattern(object obj)
    {
        if (obj is { Items: Dictionary<string, int> map })
        {
            return map.Count;
        }
        return obj switch
        {
            { Items: Dictionary<string, int> items } => items.Count,
            _ => 0,
        };
    }
}
"#;
    let model = scan("src/TernaryColon.cs", source);
    for (method, expected) in [
        ("WithAnd", 1),
        ("WithTernary", 1),
        ("WithTrailingParen", 0),
        ("PropertyPattern", 2),
    ] {
        assert_eq!(decisions_for(&model, method), expected, "{method}");
    }
    assert_eq!(
        lambda_summaries(&model),
        vec![(11, 11, 1, 1), (19, 19, 1, 1), (27, 27, 1, 1)]
    );
}

#[test]
fn unicode_escaped_discard_in_switch_expression_counts_as_constant_pattern() {
    let source = r#"namespace SwitchPatterns;
public class EscapedDiscard
{
    private const int _ = 42;
    public int Match(int x) => x switch
    {
        \u005f => 1,
        _ => 2,
    };
}
"#;
    let model = scan("src/EscapedDiscard.cs", source);
    assert_eq!(decisions_for(&model, "Match"), 1);
}

#[test]
fn function_pointer_callables_and_checked_tuple_operator_extract_cleanly() {
    let source = r#"namespace FnPtrs;

public unsafe class Callbacks
{
    public delegate void PlainDelegate(int x);

    public delegate*<int, void> GetCallback(bool flag)
    {
        if (flag) { return null; }
        return null;
    }

    public delegate* unmanaged[Cdecl]<int, void> GetNative(bool flag) => flag ? null : null;

    public delegate*<int, void> Current
    {
        get
        {
            return null;
        }
    }

    public void Locals(int a, int b)
    {
        var sum = a + b;
        delegate*<int, void> Helper(bool f)
        {
            if (f) { return null; }
            return null;
        }
        delegate* unmanaged[Cdecl]<int, void> NativeHelper(bool f) => f ? null : null;
        _ = (sum, Helper(true) == null, NativeHelper(false) == null);
    }

    public static explicit operator checked (int, int)(Callbacks value) => (1, 2);
}
"#;
    let model = scan("src/Callbacks.cs", source);
    let expected = [
        ("GetCallback", 7u32..=11, 1u32),
        ("GetNative", 13..=13, 1),
        ("Current.get", 17..=20, 0),
        ("Locals", 23..=33, 0),
        ("Helper", 26..=30, 1),
        ("NativeHelper", 31..=31, 1),
        ("explicit operator checked ( int , int )", 35..=35, 0),
    ];
    assert_eq!(model.functions.len(), expected.len());
    for (func, (name, span, decisions)) in model.functions.iter().zip(expected) {
        assert_eq!(func.name.as_deref(), Some(name));
        assert_eq!(func.line..=func.end_line, span, "{name}");
        assert_eq!(func.decision_points, decisions, "{name}");
    }
}

#[test]
fn using_unsafe_aliases_mark_imports_without_creating_top_level_functions() {
    let with_class = r#"using unsafe IntPtrAlias = int*;
global using unsafe GlobalPtr = int*;
using System;

namespace UnsafeAliases;

public class Sample
{
    public int Run() => 1;
}
"#;
    let model = scan("src/Sample.cs", with_class);
    assert!(!model.program_start);
    let names: Vec<Option<&str>> = model.functions.iter().map(|f| f.name.as_deref()).collect();
    assert_eq!(names, vec![Some("Run")]);
    let specifiers: Vec<&str> = model.runtime_import_specifiers().collect();
    assert_eq!(specifiers, vec!["System"]);

    let import_lines: Vec<u32> = model
        .tokens
        .iter()
        .filter(|tok| tok.kind == TokenKind::ImportOrExport)
        .map(|tok| tok.line)
        .collect();
    assert!(import_lines.contains(&1), "line 1 tokens: {import_lines:?}");
    assert!(import_lines.contains(&2), "line 2 tokens: {import_lines:?}");
    assert!(import_lines.contains(&3), "line 3 tokens: {import_lines:?}");

    let alias_only = "using unsafe IntPtrAlias = int*;\nglobal using unsafe GlobalPtr = int*;\n";
    let only_model = scan("src/UnsafeAliasesOnly.cs", alias_only);
    assert!(!only_model.program_start);
    assert!(only_model.functions.is_empty());
    assert!(
        only_model
            .tokens
            .iter()
            .all(|tok| tok.kind == TokenKind::ImportOrExport),
        "expected every token in unsafe alias directives to be ImportOrExport: {:?}",
        only_model.tokens
    );
}
