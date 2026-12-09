use codeint_lang_csharp::CSharp;
use codeint_model::{FileModel, LanguagePlugin, RepoPath};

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
