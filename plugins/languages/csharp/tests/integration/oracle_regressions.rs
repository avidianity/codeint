use codeint_lang_csharp::CSharp;
use codeint_model::{FileModel, LanguagePlugin, RepoPath, TokenKind, token_text_hash};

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

fn assert_named_spans(model: &FileModel, expected: &[(&str, u32, u32, u32)]) {
    for &(name, start, end, decisions) in expected {
        let func = model
            .functions
            .iter()
            .find(|f| f.name.as_deref() == Some(name))
            .unwrap_or_else(|| panic!("missing function {name}"));
        assert_eq!((func.line, func.end_line), (start, end), "span for {name}");
        assert_eq!(func.decision_points, decisions, "decisions for {name}");
    }
}

fn assert_method_metrics(model: &FileModel, expected: &[(&str, u32, u32, u32, u32, u32)]) {
    for &(name, start, end, decisions, cognitive, lines) in expected {
        let func = model
            .functions
            .iter()
            .find(|f| f.name.as_deref() == Some(name))
            .unwrap_or_else(|| panic!("missing method {name}"));
        assert_eq!((func.line, func.end_line), (start, end), "span for {name}");
        assert_eq!(func.decision_points, decisions, "decisions for {name}");
        assert_eq!(func.cognitive_complexity, cognitive, "cognitive for {name}");
        assert_eq!(func.source_lines, lines, "source_lines for {name}");
    }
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
        ("GetCallback", 7, 11, 1),
        ("GetNative", 13, 13, 1),
        ("Current.get", 17, 20, 0),
        ("Locals", 23, 33, 0),
        ("Helper", 26, 30, 1),
        ("NativeHelper", 31, 31, 1),
        ("explicit operator checked ( int , int )", 35, 35, 0),
    ];
    assert_eq!(model.functions.len(), expected.len());
    assert_named_spans(&model, &expected);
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

#[test]
fn ternary_before_parenthesized_lambda_is_not_swallowed_as_nullable_return_type() {
    let source = r#"using System;
namespace TernaryLambdas;
public class Holder { public bool Flag { get; set; } }
public class Samples
{
    public Func<int> Inline(bool flag)
    {
        return flag ? () => 1 : () => 2;
    }

    public Func<int, int> Multiline(bool flag)
    {
        return flag
            ? (int x) => x + 1
            : (int x) => x - 1;
    }

    public Func<int, int> MemberFlag(Holder h)
    {
        return h.Flag ? (x) => x + 1 : (x) => x - 1;
    }

    public Func<int> ParenCond(bool a, bool b)
    {
        return (a && b) ? () => 1 : () => 2;
    }

    public Func<int, int?> ExplicitNullable()
    {
        return int?
            (int x) => x;
    }

    public Func<int, (int, int)?> ExplicitTupleNullable()
    {
        return (int, int)?
            (int x) => (x, x);
    }
}
"#;
    let model = scan("src/TernaryLambdas.cs", source);
    assert_method_metrics(
        &model,
        &[
            ("Inline", 6, 9, 1, 1, 3),
            ("Multiline", 11, 16, 1, 1, 4),
            ("MemberFlag", 18, 21, 1, 1, 3),
            ("ParenCond", 23, 26, 2, 2, 3),
            ("ExplicitNullable", 28, 32, 0, 0, 3),
            ("ExplicitTupleNullable", 34, 38, 0, 0, 3),
        ],
    );
    assert_eq!(
        lambda_summaries(&model),
        vec![
            (8, 8, 0, 0),
            (8, 8, 0, 0),
            (14, 14, 0, 0),
            (15, 15, 0, 0),
            (20, 20, 0, 0),
            (20, 20, 0, 0),
            (25, 25, 0, 0),
            (25, 25, 0, 0),
            (30, 31, 0, 0),
            (36, 37, 0, 0),
        ]
    );
}

#[test]
fn generic_type_arg_commas_do_not_break_switch_expression_arms_or_is_patterns() {
    let source = r#"using System;
using System.Collections.Generic;
namespace GenericPatterns;
public class Matcher
{
    private static Func<int, int> DefaultHandler<K, V>() => x => x;

    public int SwitchOr(object obj) => obj switch
    {
        IDictionary<string, int> or IReadOnlyDictionary<string, int> => 1,
        _ => 0,
    };

    public Func<int, int> SwitchGenericTernaryLambda(int kind, bool flag) => kind switch
    {
        1 => flag ? DefaultHandler<string, int>() : x => x + 1,
        _ => x => x - 1,
    };

    public bool IsOr(object obj)
    {
        return obj is IDictionary<string, int> or IReadOnlyDictionary<string, int>;
    }

    public bool IsAnd(object obj)
    {
        return obj is KeyValuePair<string, int> and { Key: "a" };
    }

    public int IfIsAnd(object obj)
    {
        if (obj is Dictionary<string, int> and { Count: > 0 })
        {
            return 1;
        }
        return 0;
    }
}
"#;
    let model = scan("src/GenericPatterns.cs", source);
    assert_named_spans(
        &model,
        &[
            ("DefaultHandler", 6, 6, 0),
            ("SwitchOr", 8, 12, 2),
            ("SwitchGenericTernaryLambda", 14, 18, 2),
            ("IsOr", 20, 23, 1),
            ("IsAnd", 25, 28, 1),
            ("IfIsAnd", 30, 37, 2),
        ],
    );
    assert_eq!(
        lambda_summaries(&model),
        vec![(6, 6, 0, 0), (16, 16, 0, 0), (17, 17, 0, 0)]
    );
}

#[test]
fn ternary_branches_starting_with_unary_index_deref_or_address_of_count_as_ternaries() {
    let source = r#"namespace UnaryTernary;
public unsafe class Ops
{
    public int IndexFromEnd(int[] arr, bool fromEnd)
    {
        return arr[fromEnd ? ^1 : ^2];
    }

    public int PointerDeref(bool flag, int* a, int* b)
    {
        return flag ? *a : *b;
    }

    public int* AddressOf(bool flag, int a, int b)
    {
        return flag ? &a : &b;
    }

    public bool[] IndexPatternAndRel(bool flag, int a, int b, int c, int d)
    {
        return new bool[] { flag ? ^1 is { IsFromEnd: true } : a < b, c > d };
    }

    public bool[] DerefAndRel(bool flag, int* p, int a, int b, int c, int d)
    {
        return new bool[] { flag ? *p > 0 : a < b, c > d };
    }

    public void LambdaDerefAndRel(bool flag, int* p, int a, int b, int c, int d, bool ok)
    {
        Call(x => flag ? *p > 0 : a < b, c > d && ok);
    }
}
"#;
    let model = scan("src/UnaryTernary.cs", source);
    for method in [
        "IndexFromEnd",
        "PointerDeref",
        "AddressOf",
        "IndexPatternAndRel",
        "DerefAndRel",
        "LambdaDerefAndRel",
    ] {
        assert_eq!(decisions_for(&model, method), 1, "decisions for {method}");
        assert_eq!(cognitive_for(&model, method), 1, "cognitive for {method}");
    }
    assert_eq!(lambda_summaries(&model), vec![(31, 31, 1, 1)]);
}

#[test]
fn top_level_tuple_returning_delegates_do_not_emit_top_level_function_or_program_start() {
    let delegates_only = concat!(
        "public delegate (int, int) PairFactory(int x);\n",
        "public delegate (int A, string B)? MaybePair(int x);\n",
        "public delegate (int, int)?[] ManyPairs(int n);\n",
    );
    let model = scan("src/Delegates.cs", delegates_only);
    assert!(!model.program_start);
    assert!(
        model.functions.is_empty(),
        "unexpected functions: {:?}",
        model.functions
    );

    let anon_delegate_top_level = concat!(
        "using System;\n",
        "Action<int> handler = delegate (int x) { Console.WriteLine(x); };\n",
        "handler(1);\n",
    );
    let top_model = scan("src/Program.cs", anon_delegate_top_level);
    assert!(top_model.program_start);
    assert!(
        top_model
            .functions
            .iter()
            .any(|f| f.name.as_deref() == Some("<top-level>"))
    );
    assert_eq!(lambda_summaries(&top_model), vec![(2, 2, 0, 0)]);
}

#[test]
fn fn_ptr_in_out_tuples_nullable_tuple_operators_and_multiline_fn_ptr_lambdas_match_roslyn() {
    let source = r#"namespace FnPtrs;
public unsafe class FnPtrEdges
{
    public delegate*<in (int, int), void> Prop
    {
        get
        {
            return null;
        }
    }

    public delegate*<out (int, int), void> GetPtr(bool flag)
    {
        if (flag) { return null; }
        return null;
    }

    public static explicit operator (int, int)?(FnPtrEdges value) => (1, 2);

    public static explicit operator checked (int, int)?(FnPtrEdges value) => (1, 2);

    public void MultiLineFnPtrLambda()
    {
        var f =
            delegate*<int, void>
            (int x) => null;
        var g =
            delegate* unmanaged[Cdecl]<int, void>
            (int x) => null;
        _ = (f, g);
    }
}
"#;
    let model = scan("src/FnPtrEdges.cs", source);
    let actual: Vec<(Option<&str>, u32, u32, u32)> = model
        .functions
        .iter()
        .map(|f| (f.name.as_deref(), f.line, f.end_line, f.decision_points))
        .collect();
    assert_eq!(
        actual,
        vec![
            (Some("Prop.get"), 6, 9, 0),
            (Some("GetPtr"), 12, 16, 1),
            (Some("explicit operator ( int , int ) ?"), 18, 18, 0),
            (Some("explicit operator checked ( int , int ) ?"), 20, 20, 0),
            (Some("MultiLineFnPtrLambda"), 22, 31, 0),
            (None, 25, 26, 0),
            (None, 28, 29, 0),
        ]
    );
}

#[test]
fn nullable_array_creation_with_whitespace_inside_ternary_lambda_matches_roslyn() {
    let source = r#"using System;
namespace NullableArray;
public struct Foo {}
public class Sample
{
    public Func<int, object> Build(bool flag)
    {
        return flag
            ? x => new Foo? [1]
            : x => new object();
    }

    public int[] CollExpr(bool flag)
    {
        return flag ? [1, 2] : [3];
    }
}
"#;
    let model = scan("src/NullableArray.cs", source);
    assert_eq!(decisions_for(&model, "Build"), 1);
    assert_eq!(cognitive_for(&model, "Build"), 1);
    assert_eq!(decisions_for(&model, "CollExpr"), 1);
    assert_eq!(cognitive_for(&model, "CollExpr"), 1);
    assert_eq!(lambda_summaries(&model), vec![(9, 9, 0, 0), (10, 10, 0, 0)]);
}

fn assert_method_scores(model: &FileModel, expected: &[(&str, u32, u32)]) {
    for &(method, dec, cog) in expected {
        assert_eq!(decisions_for(model, method), dec, "decisions for {method}");
        assert_eq!(cognitive_for(model, method), cog, "cognitive for {method}");
    }
}

struct NullableLambdaCase<'a> {
    path: &'a str,
    source: &'a str,
    lambdas: &'a [(u32, u32, u32, u32)],
    scores: &'a [(&'a str, u32, u32)],
}

#[test]
fn nullable_explicit_lambda_return_types_inside_ternary_branches_match_roslyn() {
    let cases = [
        NullableLambdaCase {
            path: "src/MultiLineStatic.cs",
            source: concat!(
                "using System;\nstruct Foo {}\nclass C {\n",
                "    Func<Foo?> MultiLineStatic(bool flag) {\n",
                "        return flag ? static Foo?\n            () => null\n            : static Foo?\n            () => new Foo();\n",
                "    }\n}\n",
            ),
            lambdas: &[(5, 6, 0, 0), (7, 8, 0, 0)],
            scores: &[("MultiLineStatic", 1, 1)],
        },
        NullableLambdaCase {
            path: "src/MultiLineTuple.cs",
            source: concat!(
                "using System;\nclass C {\n",
                "    Func<(int, int)?> MultiLineTuple(bool flag) {\n",
                "        return flag ? static (int, int)?\n            () => null\n            : static (int, int)?\n            () => (1, 2);\n",
                "    }\n}\n",
            ),
            lambdas: &[(4, 5, 0, 0), (6, 7, 0, 0)],
            scores: &[("MultiLineTuple", 1, 1)],
        },
        NullableLambdaCase {
            path: "src/NestedDecisions.cs",
            source: concat!(
                "using System;\nstruct Foo {}\nclass C {\n",
                "    Func<Func<Foo?>> NestedDecisions(bool a, bool b) =>\n",
                "        a ? () => b ? static Foo? () => null : static Foo? () => new Foo() : () => null;\n}\n",
            ),
            lambdas: &[(5, 5, 1, 1), (5, 5, 0, 0), (5, 5, 0, 0), (5, 5, 0, 0)],
            scores: &[("NestedDecisions", 1, 1)],
        },
        NullableLambdaCase {
            path: "src/GenericAndRefReturn.cs",
            source: concat!(
                "using System;\nusing System.Collections.Generic;\nstruct Foo {}\nclass C {\n",
                "    Func<List<int>?> GenericReturn(bool flag) => flag ? static List<int>? () => null : static List<int>? () => new List<int>();\n",
                "    object RefReturn(bool flag, ref Foo? target) => flag ? ref Foo? () => ref target : ref Foo? () => ref target;\n",
                "    Func<int> PlainCall(bool flag, int a, int b) => flag ? (Check(a, b) ? () => 1 : () => 2) : () => 3;\n}\n",
            ),
            lambdas: &[
                (5, 5, 0, 0),
                (5, 5, 0, 0),
                (6, 6, 0, 0),
                (6, 6, 0, 0),
                (7, 7, 0, 0),
                (7, 7, 0, 0),
                (7, 7, 0, 0),
            ],
            scores: &[
                ("GenericReturn", 1, 1),
                ("RefReturn", 1, 1),
                ("PlainCall", 2, 3),
            ],
        },
    ];
    for case in &cases {
        let model = scan(case.path, case.source);
        assert_method_scores(&model, case.scores);
        assert_eq!(
            lambda_summaries(&model),
            case.lambdas,
            "lambdas in {}",
            case.path
        );
    }
}

#[test]
fn jagged_multidim_nullable_array_creation_and_target_typed_new_ternary_match_roslyn() {
    let source = concat!(
        "using System;\nstruct Foo {}\nclass S {\n",
        "    Func<int, object> JaggedPrim(bool f) => f ? x => new int[]? [1] : x => new object();\n",
        "    Func<int, object> MultiDim(bool f) => f ? x => new int[,]? [1] : x => new object();\n",
        "    Func<int, object> NullElem(bool f) => f ? x => new Foo?[]? [1] : x => new object();\n",
        "    Func<int, object> TupleJag(bool f) => f ? x => new (int, int)[]? [1] : x => new object();\n",
        "    Func<int, object> DeepJag(bool f) => f ? x => new string[][]? [1] : x => new object();\n",
        "    int[] TargetNew() => new() ? [1, 2] : [3];\n}\n",
    );
    let model = scan("src/JaggedArrays.cs", source);
    assert_method_scores(
        &model,
        &[
            ("JaggedPrim", 1, 1),
            ("MultiDim", 1, 1),
            ("NullElem", 1, 1),
            ("TupleJag", 1, 1),
            ("DeepJag", 1, 1),
            ("TargetNew", 1, 1),
        ],
    );
    assert_eq!(lambda_summaries(&model).len(), 10);
}

#[test]
fn methods_and_constructors_named_after_contextual_modifiers_are_extracted() {
    let source = concat!(
        "class Api {\n",
        "    public void file() { if (true) {} }\n",
        "    public void required(bool f) { if (f) {} }\n",
        "    public void scoped(int x) { if (x > 0) {} }\n",
        "    public void partial() { if (true) {} }\n",
        "    public void async() { if (true) {} }\n",
        "    public int file(bool f) => f ? 1 : 2;\n",
        "    public void required(bool a, bool b) { if (a && b) {} }\n",
        "    public (int, int) GetPair() => (1, 2);\n",
        "    public partial (int, int) GetPartial() => (1, 2);\n",
        "}\n",
        "class async { public async() { if (true) {} } }\n",
        "class partial {\n",
        "    public partial() { if (true) {} }\n",
        "    public partial(int a, int b) : this() { if (a > b) {} }\n",
        "}\n",
    );
    let model = scan("src/ContextualNames.cs", source);
    let summary: Vec<String> = model
        .functions
        .iter()
        .map(|f| {
            format!(
                "{}:{}",
                f.name.as_deref().unwrap_or("<anon>"),
                f.decision_points
            )
        })
        .collect();
    assert_eq!(
        summary,
        [
            "file:1",
            "required:1",
            "scoped:1",
            "partial:1",
            "async:1",
            "file:1",
            "required:2",
            "GetPair:0",
            "GetPartial:0",
            "async:1",
            "partial:1",
            "partial:1",
        ]
    );
}

#[test]
fn whitespace_free_ternaries_with_decimal_or_collection_expressions_match_roslyn() {
    let cases = [
        ("double Dec(bool f) => f?.5:1.0;", 1, 1),
        ("int[] Coll(bool f) => f?[1, 2]:[3];", 1, 1),
        ("int[] EmptyColl(bool f) => f?[]:[1];", 1, 1),
        (
            "int[] NestedColl(bool o, bool f) => o ? f?[1, 2]:[3] : [4];",
            2,
            3,
        ),
        (
            "int? Idx(bool f, int[]? a, int[]? b) => f ? a?[0] : b?[1];",
            1,
            1,
        ),
        (
            "int? Mem(bool f, string? a, string? b) => f ? a?.Length : b?.Length;",
            1,
            1,
        ),
    ];
    for (idx, &(decl, dec, cog)) in cases.iter().enumerate() {
        let model = scan(
            &format!("src/Compact_{idx}.cs"),
            &format!("class C {{ {decl} }}\n"),
        );
        assert_eq!(model.functions.len(), 1, "decl: {decl}");
        assert_eq!(
            (
                model.functions[0].decision_points,
                model.functions[0].cognitive_complexity
            ),
            (dec, cog),
            "scores for {decl}"
        );
    }
    let lambda_model = scan(
        "src/CompactLambda.cs",
        "using System;\nclass C { Func<bool, int[]> Lam() => f => f?[1, 2]:[3]; }\n",
    );
    assert_eq!(decisions_for(&lambda_model, "Lam"), 0);
    assert_eq!(lambda_summaries(&lambda_model), vec![(2, 2, 1, 1)]);
}

#[test]
fn ternary_yields_boolean_fires_inside_linq_query_clauses() {
    let source = concat!(
        "using System.Collections.Generic;\nusing System.Linq;\nclass QueryRules {\n",
        "    IEnumerable<bool> Redundant(IEnumerable<int> xs) =>\n",
        "        from x in xs\n",
        "        where x > 0 ? true : false\n",
        "        let b = x > 1 ? true : false\n",
        "        select b;\n}\n",
    );
    let model = scan("src/QueryRules.cs", source);
    assert_eq!(rule_lines(&model, "ternary-yields-boolean"), vec![6, 7]);
}

#[test]
fn whitespace_free_ternary_before_range_operator_matches_roslyn() {
    let source = concat!(
        "using System;\n",
        "class Ranges {\n",
        "    Range R1(bool f) => f?..1:..2;\n",
        "    Range R2(bool f) => f?..:0..1;\n",
        "    Range R3(bool f, int n) => f?..n:1..n;\n",
        "    Range R4(bool f) => f?..^1:..^2;\n",
        "    Range SwitchRange(int k, bool f) => k switch {\n",
        "        1 => f?..1:..2,\n",
        "        2 => f?..:0..1,\n",
        "        _ => 0..1,\n",
        "    };\n",
        "    int? NullCond(string? a) => a?.Length;\n",
        "    int? TernaryNullCond(bool f, string? a, string? b) => f ? a?.Length : b?.Length;\n",
        "}\n",
    );
    let model = scan("src/Ranges.cs", source);
    assert_method_scores(
        &model,
        &[
            ("R1", 1, 1),
            ("R2", 1, 1),
            ("R3", 1, 1),
            ("R4", 1, 1),
            ("SwitchRange", 4, 5),
            ("NullCond", 0, 0),
            ("TernaryNullCond", 1, 1),
        ],
    );

    let line3_hashes: Vec<u64> = model
        .tokens
        .iter()
        .filter(|tok| tok.line == 3)
        .map(|tok| tok.text_hash)
        .collect();
    let q_hash = token_text_hash("?");
    let range_hash = token_text_hash("..");
    let null_dot_hash = token_text_hash("?.");
    assert!(
        line3_hashes
            .windows(2)
            .any(|pair| pair == [q_hash, range_hash]),
        "expected ? followed by .. on line 3"
    );
    assert!(!line3_hashes.contains(&null_dot_hash));

    let line12_hashes: Vec<u64> = model
        .tokens
        .iter()
        .filter(|tok| tok.line == 12)
        .map(|tok| tok.text_hash)
        .collect();
    assert!(
        line12_hashes.contains(&null_dot_hash),
        "expected ?. preserved on line 12"
    );
}

#[test]
fn whitespace_free_ternary_with_attributed_lambda_in_true_branch_matches_roslyn() {
    let source = concat!(
        "using System;\n",
        "class AttrAttribute : Attribute {}\n",
        "class Foo {}\n",
        "class CompactAttrLambdas {\n",
        "    Func<int> M1(bool f) => f?[Attr]() => 1 : () => 2;\n",
        "    Func<int, int> M2(bool f) => f?[Attr] (int x) => x : (int x) => 0;\n",
        "    Func<int, int> M3(bool f) => f?[Attr][Attr] static (int x) => x : (int x) => 0;\n",
        "    Func<int, int?> M5(bool f) => f?[Attr] int? (int x) => x : null;\n",
        "    Func<int, Foo?> M6(bool f) => f?[Attr] Foo? (int x) => null : null;\n",
        "    Func<int> M7(bool o, bool f) => o ? f?[Attr]() => 1 : () => 2 : () => 3;\n",
        "    int? Idx(int[]? a) => a?[0];\n",
        "    int? IdxTernary(bool f, int[]? a, int[]? b) => f ? a?[0] : b?[1];\n",
        "    int? IdxCall(Func<int>[]? a) => a?[0]();\n",
        "    Func<int> IdxCallTernary(Func<int, int, bool>[]? a, int x, int y) => a?[0](x, y) ? () => 1 : () => 2;\n",
        "}\n",
    );
    let model = scan("src/CompactAttrLambdas.cs", source);
    assert_method_scores(
        &model,
        &[
            ("M1", 1, 1),
            ("M2", 1, 1),
            ("M3", 1, 1),
            ("M5", 1, 1),
            ("M6", 1, 1),
            ("M7", 2, 3),
            ("Idx", 0, 0),
            ("IdxTernary", 1, 1),
            ("IdxCall", 0, 0),
            ("IdxCallTernary", 1, 1),
        ],
    );
    assert_eq!(
        lambda_summaries(&model),
        vec![
            (5, 5, 0, 0),
            (5, 5, 0, 0),
            (6, 6, 0, 0),
            (6, 6, 0, 0),
            (7, 7, 0, 0),
            (7, 7, 0, 0),
            (8, 8, 0, 0),
            (9, 9, 0, 0),
            (10, 10, 0, 0),
            (10, 10, 0, 0),
            (10, 10, 0, 0),
            (14, 14, 0, 0),
            (14, 14, 0, 0),
        ]
    );

    let multiline = concat!(
        "using System;\n",
        "class AttrAttribute : Attribute {}\n",
        "class Foo {}\n",
        "class Multi {\n",
        "    Func<int, Foo?> Build(bool f) =>\n",
        "        f?[Attr]\n",
        "            Foo?\n",
        "            (int x) => null\n",
        "            : null;\n",
        "}\n",
    );
    let multi_model = scan("src/MultiCompactAttrLambda.cs", multiline);
    assert_method_scores(&multi_model, &[("Build", 1, 1)]);
    assert_eq!(lambda_summaries(&multi_model), vec![(7, 8, 0, 0)]);
}

#[test]
fn async_call_before_ternary_with_lambda_branches_matches_roslyn() {
    let source = concat!(
        "using System;\n",
        "using System.Threading.Tasks;\n",
        "class AsyncCalls {\n",
        "    bool async(int a, int b) => a > b;\n",
        "    Func<int> CallMethod(int a, int b) => async(a, b) ? () => 1 : () => 2;\n",
        "    Func<int> CallMethodSpaced(int a, int b) => async (a, b) ? () => 1 : () => 2;\n",
        "    Func<int> CallDelegate(Func<int, int, bool> async, int a, int b) => async(a, b) ? () => 1 : () => 2;\n",
        "    Func<(int, string)?> StaticNullableTuple() => static (int, string)? () => null;\n",
        "    Func<Task<int>?> AsyncNullableTask() => async Task<int>? () => null;\n",
        "}\n",
    );
    let model = scan("src/AsyncCalls.cs", source);
    assert_method_scores(
        &model,
        &[
            ("CallMethod", 1, 1),
            ("CallMethodSpaced", 1, 1),
            ("CallDelegate", 1, 1),
            ("StaticNullableTuple", 0, 0),
            ("AsyncNullableTask", 0, 0),
        ],
    );
    assert_eq!(
        lambda_summaries(&model),
        vec![
            (5, 5, 0, 0),
            (5, 5, 0, 0),
            (6, 6, 0, 0),
            (6, 6, 0, 0),
            (7, 7, 0, 0),
            (7, 7, 0, 0),
            (8, 8, 0, 0),
            (9, 9, 0, 0),
        ]
    );
}

fn assert_top_level_case(
    path: &str,
    source: &str,
    scores: &[(&str, u32, u32)],
    top_span: Option<(u32, u32)>,
) -> FileModel {
    let model = scan(path, source);
    assert!(model.program_start, "program_start for {path}");
    assert_method_scores(&model, scores);
    if let Some(expected_span) = top_span {
        let top_level = model
            .functions
            .iter()
            .find(|func| func.name.as_deref() == Some("<top-level>"))
            .expect("top-level function");
        assert_eq!(
            (top_level.line, top_level.end_line),
            expected_span,
            "top-level span for {path}"
        );
    }
    model
}

#[test]
fn top_level_generic_local_functions_and_mid_statement_record_patterns_do_not_split_early() {
    let generic_locals = r#"using System;

static T Id<T>(T v, bool flag) where T : class
{
    try
    {
        if (flag)
        {
            return v;
        }
    }
    catch
    {
        throw;
    }
    return v;
}

static T Box<T>(T v, bool flag) where T : struct
{
    if (flag)
    {
        return v;
    }
    return default;
}

static int Len<T>(T v) where T : allows ref struct
{
    try
    {
        return 1;
    }
    catch
    {
    }
    return 0;
}

Console.WriteLine(Id("ok", true));
"#;
    let model = assert_top_level_case(
        "src/TopGenericLocals.cs",
        generic_locals,
        &[
            ("Id", 2, 2),
            ("Box", 1, 1),
            ("Len", 1, 1),
            ("<top-level>", 0, 0),
        ],
        None,
    );
    assert_eq!(
        rule_lines(&model, "catch-only-rethrows"),
        vec![12, 13, 14, 15]
    );

    let nullable_class_constraint = r#"static T? Id<T>(T? v) where T : class?
{
    return v;
}

static T? Pick<T, U>(T? v, U u) where T : class? where U : struct => v;

_ = Id("ok");
"#;
    assert_top_level_case(
        "src/TopNullableClassConstraint.cs",
        nullable_class_constraint,
        &[("Id", 0, 0), ("Pick", 0, 0), ("<top-level>", 0, 0)],
        None,
    );

    let record_patterns = r#"object o = new record();
bool a = o is record r && r != null;
var b = o is record r2 ? r2 : null;
static int Check(object x) => x is record r ? 1 : 0;

class record {}
"#;
    assert_top_level_case(
        "src/TopRecordPatterns.cs",
        record_patterns,
        &[("Check", 1, 1), ("<top-level>", 2, 2)],
        Some((1, 4)),
    );

    let brace_then_class = r#"bool ok = true;
if (ok) { System.Console.WriteLine(1); }
class Bar
{
    void M(bool f)
    {
        if (f) { return; }
    }
}
"#;
    assert_top_level_case(
        "src/TopBraceThenClass.cs",
        brace_then_class,
        &[("<top-level>", 1, 1), ("M", 1, 1)],
        Some((1, 2)),
    );

    let local_fn_then_class = r#"static T Id<T>(T v) where T : class { return v; }
class Bar { void M(bool f) { if (f) { } } }
"#;
    assert_top_level_case(
        "src/TopLocalFnThenClass.cs",
        local_fn_then_class,
        &[("Id", 0, 0), ("<top-level>", 0, 0), ("M", 1, 1)],
        None,
    );
}
