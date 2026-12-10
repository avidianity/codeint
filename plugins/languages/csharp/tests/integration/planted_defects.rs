use std::collections::BTreeSet;

use codeint_lang_csharp::{CSharp, flagged_line_rules};
use codeint_model::language::Function;
use codeint_model::{FileModel, LanguagePlugin, RepoPath, SourceSet, TokenKind};

fn lower_cs(path: &str, source: &str) -> FileModel {
    let repo_path = RepoPath::new(path).expect("valid repo path");
    match CSharp.lower(&repo_path, source, None) {
        Ok(model) => model,
        Err(error) => panic!("expected {path} to lower cleanly: {error}"),
    }
}

fn function_named<'a>(model: &'a FileModel, target: &str) -> &'a Function {
    for func in &model.functions {
        if func.name.as_deref() == Some(target) {
            return func;
        }
    }
    let found: Vec<_> = model.functions.iter().map(|f| f.name.as_deref()).collect();
    panic!("expected function {target:?}, found {found:?}")
}

fn assert_rule(rule: &str, hits: &[(&str, &str, &[u32])], misses: &[(&str, &str)]) {
    let lines_for = |model: &FileModel| -> Vec<u32> {
        model
            .flagged_lines
            .iter()
            .filter_map(|hit| (hit.rule == rule).then_some(hit.line))
            .collect()
    };
    for &(path, src, expected) in hits {
        let actual = lines_for(&lower_cs(path, src));
        assert_eq!(actual, expected, "rule {rule} mismatch on {path}:\n{src}");
    }
    for &(path, src) in misses {
        let actual = lines_for(&lower_cs(path, src));
        assert!(
            actual.is_empty(),
            "rule {rule} false positive at {actual:?} on {path}:\n{src}"
        );
    }
}

#[test]
fn flagged_line_rules_declare_all_six_csharp_rules() {
    let declared: BTreeSet<&str> = flagged_line_rules().collect();
    let expected: BTreeSet<&str> = [
        "else-after-return",
        "if-else-returns-boolean",
        "ternary-yields-boolean",
        "catch-only-rethrows",
        "trailing-bare-return",
        "constructor-only-forwards",
    ]
    .into_iter()
    .collect();
    assert_eq!(declared, expected);
}

#[test]
fn planted_defects_all_six_flagged_line_rules_fire_with_zero_false_positives() {
    assert_rule(
        "else-after-return",
        &[
            (
                "src/ElseReturn.cs",
                "class C {\n    int Sign(int v) {\n        if (v < 0) {\n            return -1;\n        } else {\n            return 1;\n        }\n    }\n}\n",
                &[5, 6, 7],
            ),
            (
                "src/ElseThrow.cs",
                "class C {\n    int Check(int v) {\n        if (v < 0) {\n            throw new Exception();\n        } else {\n            return v;\n        }\n    }\n}\n",
                &[5, 6, 7],
            ),
            (
                "src/ElseAfterBracelessReturn.cs",
                "class C {\n    int Sign(int a) {\n        if (a < 0) return -1;\n        else {\n            return 1;\n        }\n    }\n}\n",
                &[4, 5, 6],
            ),
        ],
        &[
            (
                "src/CleanEarly.cs",
                "class C {\n    int Sign(int v) {\n        if (v < 0) {\n            return -1;\n        }\n        return 1;\n    }\n}\n",
            ),
            (
                "src/ElseIfChain.cs",
                "class C {\n    int Sign(int v) {\n        if (v < 0) {\n            return -1;\n        } else if (v == 0) {\n            return 0;\n        }\n        return 1;\n    }\n}\n",
            ),
            (
                "src/YieldReturn.cs",
                "class C {\n    IEnumerable<int> Gen(bool flag) {\n        if (flag) {\n            yield return 1;\n        } else {\n            yield return 2;\n        }\n    }\n}\n",
            ),
        ],
    );

    assert_rule(
        "if-else-returns-boolean",
        &[
            (
                "src/IfElseBool.cs",
                "class C {\n    bool Adult(int age) {\n        if (age >= 18) {\n            return true;\n        } else {\n            return false;\n        }\n    }\n}\n",
                &[3, 4, 5, 6, 7],
            ),
            (
                "src/IfNoElseBool.cs",
                "class C {\n    bool Adult(int age) {\n        if (age >= 18) {\n            return true;\n        }\n        return false;\n    }\n}\n",
                &[3, 4, 5, 6],
            ),
            (
                "src/IfNegatedBool.cs",
                "class C {\n    bool NotAdult(int age) {\n        if (age >= 18) {\n            return false;\n        }\n        return true;\n    }\n}\n",
                &[3, 4, 5, 6],
            ),
            (
                "src/IfBracedElseBracelessBool.cs",
                "class C {\n    bool Flag(bool a) {\n        if (a) { return true; }\n        else return false;\n    }\n}\n",
                &[3, 4],
            ),
            (
                "src/IfBracelessElseBracedBool.cs",
                "class C {\n    bool Flag(bool a) {\n        if (a) return true;\n        else { return false; }\n    }\n}\n",
                &[3, 4],
            ),
        ],
        &[
            (
                "src/DirectBool.cs",
                "class C {\n    bool Adult(int age) => age >= 18;\n}\n",
            ),
            (
                "src/ElseIfBool.cs",
                "class C {\n    bool Check(bool a, bool b) {\n        if (a) {\n            return true;\n        } else if (b) {\n            return true;\n        }\n        return false;\n    }\n}\n",
            ),
            (
                "src/SameBool.cs",
                "class C {\n    bool Check(bool a) {\n        if (a) {\n            return true;\n        } else {\n            return true;\n        }\n    }\n}\n",
            ),
        ],
    );

    assert_rule(
        "ternary-yields-boolean",
        &[
            (
                "src/TernaryTrueFalse.cs",
                "class C {\n    bool Ready(int n) => n > 3 ? true : false;\n}\n",
                &[2],
            ),
            (
                "src/TernaryFalseTrue.cs",
                "class C {\n    bool Empty(int n) => n > 0 ? false : true;\n}\n",
                &[2],
            ),
        ],
        &[
            (
                "src/TernaryValues.cs",
                "class C {\n    string Label(int n) => n > 3 ? \"many\" : \"few\";\n}\n",
            ),
            (
                "src/TernaryOneBool.cs",
                "class C {\n    bool Pick(bool a, bool b) => a ? true : b;\n}\n",
            ),
            (
                "src/TernaryCompoundFalse.cs",
                "class C {\n    bool Pick(bool a, bool b) => a ? false : true && b;\n}\n",
            ),
            (
                "src/TernarySwitchFalse.cs",
                "class C {\n    object Pick(bool cond) => cond ? true : false switch { true => 1, false => 2 };\n}\n",
            ),
            (
                "src/TernaryConcatFalse.cs",
                "class C {\n    object Label(bool cond) => cond ? true : false + \"!\";\n}\n",
            ),
        ],
    );

    assert_rule(
        "catch-only-rethrows",
        &[
            (
                "src/CatchBare.cs",
                "class C {\n    void Run() {\n        try {\n            Work();\n        } catch {\n            throw;\n        }\n    }\n}\n",
                &[5, 6, 7],
            ),
            (
                "src/CatchTyped.cs",
                "class C {\n    void Run() {\n        try {\n            Work();\n        } catch (Exception) {\n            throw;\n        }\n    }\n}\n",
                &[5, 6, 7],
            ),
            (
                "src/CatchNamedBare.cs",
                "class C {\n    void Run() {\n        try {\n            Work();\n        } catch (InvalidOperationException ex) {\n            throw;\n        }\n    }\n}\n",
                &[5, 6, 7],
            ),
            (
                "src/CatchNamedRethrow.cs",
                "class C {\n    void Run() {\n        try {\n            Work();\n        } catch (Exception ex) {\n            throw ex;\n        }\n    }\n}\n",
                &[5, 6, 7],
            ),
            (
                "src/CatchVerbatimRethrow.cs",
                "class C {\n    void Run() {\n        try {\n            Work();\n        } catch (Exception @ex) {\n            throw ex;\n        }\n    }\n}\n",
                &[5, 6, 7],
            ),
        ],
        &[
            (
                "src/CatchLogs.cs",
                "class C {\n    void Run() {\n        try {\n            Work();\n        } catch (Exception ex) {\n            Log(ex);\n            throw;\n        }\n    }\n}\n",
            ),
            (
                "src/CatchWhen.cs",
                "class C {\n    void Run() {\n        try {\n            Work();\n        } catch (Exception ex) when (Log(ex)) {\n            throw;\n        }\n    }\n}\n",
            ),
            (
                "src/CatchSibling.cs",
                "class C {\n    void Run() {\n        try {\n            Work();\n        } catch (OperationCanceledException) {\n            throw;\n        } catch (Exception ex) {\n            Handle(ex);\n        }\n    }\n}\n",
            ),
            (
                "src/CatchFinally.cs",
                "class C {\n    void Run() {\n        try {\n            Work();\n        } catch (Exception) {\n            throw;\n        } finally {\n            Cleanup();\n        }\n    }\n}\n",
            ),
            (
                "src/CatchWrap.cs",
                "class C {\n    void Run() {\n        try {\n            Work();\n        } catch (Exception ex) {\n            throw new ApplicationException(\"fail\", ex);\n        }\n    }\n}\n",
            ),
        ],
    );

    assert_rule(
        "trailing-bare-return",
        &[
            (
                "src/TrailingVoid.cs",
                "class C {\n    void Notify() {\n        Send();\n        return;\n    }\n}\n",
                &[4],
            ),
            (
                "src/TrailingTask.cs",
                "class C {\n    async Task NotifyAsync() {\n        await SendAsync();\n        return;\n    }\n}\n",
                &[4],
            ),
        ],
        &[
            (
                "src/EarlyReturn.cs",
                "class C {\n    void Notify(bool enabled) {\n        if (!enabled) {\n            return;\n        }\n        Send();\n    }\n}\n",
            ),
            (
                "src/BracelessGuard.cs",
                "class C {\n    void Notify(bool enabled) {\n        if (!enabled)\n            return;\n    }\n}\n",
            ),
            (
                "src/ValueReturn.cs",
                "class C {\n    int Get() {\n        return 1;\n    }\n}\n",
            ),
            (
                "src/LabeledReturn.cs",
                "class C {\n    void Run(bool skip) {\n        if (skip) goto done;\n        Work();\n        done: return;\n    }\n}\n",
            ),
        ],
    );

    assert_rule(
        "constructor-only-forwards",
        &[
            (
                "src/CtorForwards.cs",
                "class Child : Base {\n    public Child(string name, int age) : base(name, age)\n    {\n    }\n}\n",
                &[2, 3, 4],
            ),
            (
                "src/CtorForwardsEmpty.cs",
                "class Child : Base {\n    public Child() : base() { }\n}\n",
                &[2],
            ),
        ],
        &[
            (
                "src/CtorTransforms.cs",
                "class Child : Base {\n    public Child(string name, int age) : base(name.Trim(), age) { }\n}\n",
            ),
            (
                "src/CtorNonEmpty.cs",
                "class Child : Base {\n    public Child(string name) : base(name) {\n        Tag = name;\n    }\n}\n",
            ),
            (
                "src/CtorThis.cs",
                "class Child : Base {\n    public Child(string name) : this(name, 0) { }\n}\n",
            ),
            (
                "src/CtorProtected.cs",
                "class Child : Base {\n    protected Child(string name) : base(name) { }\n}\n",
            ),
            (
                "src/CtorPrivate.cs",
                "class Child : Base {\n    private Child(string name) : base(name) { }\n}\n",
            ),
            (
                "src/CtorImplicitPrivate.cs",
                "class Child : Base {\n    Child(string name) : base(name) { }\n}\n",
            ),
            (
                "src/CtorInParam.cs",
                "class Child : Base {\n    public Child(in Point p) : base(p) { }\n}\n",
            ),
            (
                "src/CtorInternal.cs",
                "class Child : Base {\n    internal Child(string name) : base(name) { }\n}\n",
            ),
            (
                "src/CtorAttributed.cs",
                "class Child : Base {\n    [JsonConstructor]\n    public Child(string name) : base(name) { }\n}\n",
            ),
            (
                "src/CtorDefaultParam.cs",
                "class Child : Base {\n    public Child(int code = 400) : base(code) { }\n}\n",
            ),
            (
                "src/CtorParamAttr.cs",
                "class Child : Base {\n    public Child([FromServices] ILogger log) : base(log) { }\n}\n",
            ),
            (
                "src/CtorReorder.cs",
                "class Child : Base {\n    public Child(int a, int b) : base(b, a) { }\n}\n",
            ),
        ],
    );
}

#[test]
fn modern_csharp_literals_preprocessor_and_operators_lex_cleanly() {
    let source = r##"/// <summary>XML doc comment</summary>
#nullable enable
#pragma warning disable CS0168
global using System;
using System.Collections.Generic;

namespace Modern;

public class SyntaxShowcase
{
    public string Run(int[]? arr, int @class, string @event)
    {
        char ch1 = 'a';
        char ch2 = '\'';
        char ch3 = '\u0041';
        string regular = "hello \"world\"\n";
        string verbatim = @"line 1 ""quoted""
line 2 \not-escape";
        string interp = $"val={{lit}} {(@class > 0 ? "pos" : "neg"):N2}";
        string verbInterp1 = $@"v1 {{ok}} {arr?[0] ?? 0}";
        string verbInterp2 = @$"v2 {arr?[1] ?? 1}";
        string raw = """
            raw "quotes" and ""two""
            """;
        string multiRaw = $$"""
            {single} and {{(@class > 0 ? @event : "none")}} and {{{@class}}}
            """;
        int a = 1_000 + 0xFF + 0b1010_0001;
        int hexSub = 0x1e-5;
        decimal d = 1.5m;
        float f = 1e-5f;
        ulong u = 0x1_0UL;
        int shift = a >>> 2;
        shift >>>= 1;
        int? nullable = null;
        nullable ??= 42;
        int[] nums = [.. arr ?? [], 1, 2];
#if NET8_0_OR_GREATER
        if (nums.Length > 0)
        {
#else
        if (nums.Length > 1)
        {
#endif
            return $"{ch1}{ch2}{ch3}{regular}{verbatim}{interp}{verbInterp1}{verbInterp2}{raw}{multiRaw}{hexSub}{d}{f}{u}{shift}{nullable}";
        }
        return "";
    }
}
"##;

    let model = lower_cs("src/SyntaxShowcase.cs", source);
    assert_eq!(model.source_set, SourceSet::Production);
    assert!(
        model
            .tokens
            .iter()
            .filter(|t| t.line == 4 || t.line == 5)
            .all(|t| t.kind == TokenKind::ImportOrExport),
        "global using and using tokens must be ImportOrExport"
    );
    let run = function_named(&model, "Run");
    assert_eq!(run.decision_points, 7);
    assert_eq!(model.flagged_lines, Vec::new());
}

#[test]
fn callable_extraction_covers_all_csharp_constructs_and_excludes_auto_properties() {
    let source = r#"namespace Shop;

public record OrderRecord(int Id, string Label);

public class Order(int seed)
{
    private int _value = seed;
    private EventHandler? _changed;

    public string AutoName { get; set; }
    public string AutoInit { get; init; } = "";
    public string AutoPrivateSet { get; private set; }
    public int AutoReadOnly { get; }

    public int ExprProp => _value > 0 ? _value : 0;

    public int CustomProp
    {
        get { return _value; }
        set
        {
            if (value >= 0)
            {
                _value = value;
            }
        }
    }

    public int CustomInitProp
    {
        get => _value;
        init => _value = value > 0 ? value : 0;
    }

    public event EventHandler? Changed
    {
        add { _changed += value; }
        remove => _changed -= value;
    }

    public Order(int seed, bool extra) : this(seed)
    {
        if (extra) _value += 1;
    }

    static Order()
    {
        _ = 1;
    }

    ~Order()
    {
        _value = 0;
    }

    public static Order operator +(Order a, Order b) => new(a._value + b._value);

    public static implicit operator int(Order a) => a._value;

    public (int Min, int Max) TupleBounds<T>(List<T> items) where T : struct
    {
        int Helper(int x)
        {
            return x > 0 ? x : -x;
        }
        Func<int, int> sq = x => x > 0 ? x * x : 0;
        Func<int, int, int> add = (a, b) =>
        {
            if (a > b) return a;
            return b;
        };
        Func<int, int> anon = delegate(int k)
        {
            return k > 0 ? k : 0;
        };
        return (Helper(sq(1)), add(anon(2), items.Count));
    }

    int IComparable.CompareTo(object? obj) => 0;
}
"#;

    let model = lower_cs("src/Order.cs", source);
    let named: Vec<&str> = model
        .functions
        .iter()
        .filter_map(|f| f.name.as_deref())
        .collect();
    let anonymous_count = model.functions.iter().filter(|f| f.name.is_none()).count();

    assert!(named.contains(&"ExprProp"), "found {named:?}");
    assert!(named.contains(&"CustomProp.get"), "found {named:?}");
    assert!(named.contains(&"CustomProp.set"), "found {named:?}");
    assert!(named.contains(&"CustomInitProp.get"), "found {named:?}");
    assert!(named.contains(&"CustomInitProp.init"), "found {named:?}");
    assert!(named.contains(&"Changed.add"), "found {named:?}");
    assert!(named.contains(&"Changed.remove"), "found {named:?}");
    assert!(named.contains(&"~Order"), "found {named:?}");
    assert!(named.contains(&"operator +"), "found {named:?}");
    assert!(named.contains(&"implicit operator int"), "found {named:?}");
    assert!(named.contains(&"TupleBounds"), "found {named:?}");
    assert!(named.contains(&"Helper"), "found {named:?}");
    assert!(named.contains(&"CompareTo"), "found {named:?}");
    assert!(!named.iter().any(|n| n.contains("Auto")), "found {named:?}");
    assert!(
        !named.contains(&"OrderRecord"),
        "primary ctor record has no body: {named:?}"
    );
    assert_eq!(anonymous_count, 3, "expected 2 lambdas + 1 delegate");

    let bounds = function_named(&model, "TupleBounds");
    assert_eq!(
        bounds.decision_points, 0,
        "nested local fn/lambdas/delegate must not add decisions to outer"
    );
    assert_eq!(
        bounds.cognitive_complexity, 0,
        "nested local fn/lambdas/delegate must not add cognitive complexity to outer"
    );
    assert_eq!(
        bounds.source_lines, 4,
        "nested local fn/lambdas/delegate lines must not count toward outer"
    );

    let helper = function_named(&model, "Helper");
    assert_eq!(helper.decision_points, 1);
    assert_eq!(helper.cognitive_complexity, 1);
}

#[test]
fn erosion_and_cognitive_complexity_handle_patterns_switch_expressions_fallthrough_and_coalescing()
{
    let source = r#"namespace Scoring;

public class Matcher
{
    public int Classify(int value, string? text, int? fallback, bool and, bool or)
    {
        if (value is > 0 and < 100 or 200)
        {
            text ??= "ok";
        }
        else if (and && or)
        {
            _ = text ?? "empty";
        }

        int mapped = value switch
        {
            1 => 10,
            2 or 3 => 20,
            _ => 0,
        };

        switch (mapped)
        {
            case 10:
            case 20:
                mapped += 1;
                break;
            default:
                break;
        }

        int loops = 0;
        do
        {
            loops++;
        } while (loops < (fallback ?? 1));

        return mapped + loops;
    }
}
"#;

    let model = lower_cs("src/Matcher.cs", source);
    let func = function_named(&model, "Classify");
    assert_eq!(
        func.decision_points, 13,
        "if + pattern(and, or) + ??= + else-if + && + ?? + switch-arms(1, 2 or 3, pattern or) + non-empty case 20 + do-while + ??"
    );
    assert_eq!(
        func.cognitive_complexity, 12,
        "if(1) + and(1) + or(1) + ??=(1) + else-if(1) + &&(1) + ??(1) + switch-expr(1) + or(1) + switch-stmt(1) + do(1) + ??(1)"
    );
}

#[test]
fn top_level_statements_and_static_main_set_program_start() {
    let top_level = r#"using System;

var greeting = args.Length > 0 ? args[0] : "world";
Func<string, string> shout = s => s.Length > 0 ? s.ToUpper() : "";
Console.WriteLine(shout(greeting));

record Summary(string Text);
"#;
    let model = lower_cs("src/Program.cs", top_level);
    assert!(model.program_start);
    let synthetic = function_named(&model, "<top-level>");
    assert_eq!(synthetic.line, 3);
    assert_eq!(synthetic.end_line, 5);
    assert_eq!(synthetic.source_lines, 2);
    assert_eq!(synthetic.decision_points, 1);
    assert_eq!(model.functions.len(), 2);

    let static_main = r#"namespace App;
public static class Program
{
    public static int Main(string[] args) => args.Length;
}
"#;
    let main_model = lower_cs("src/Entry.cs", static_main);
    assert!(main_model.program_start);
    assert_eq!(main_model.functions.len(), 1);

    let library = "namespace Lib;\npublic class Service { public int Run() => 1; }\n";
    let lib_model = lower_cs("src/Service.cs", library);
    assert!(!lib_model.program_start);
}

fn assert_classification(path: &str, source: &str, expected_set: SourceSet, tooling: bool) {
    let model = lower_cs(path, source);
    assert_eq!(model.source_set, expected_set, "source_set for {path}");
    assert_eq!(model.is_tooling_file, tooling, "is_tooling_file for {path}");
}

#[test]
fn source_sets_and_tooling_files_classify_generated_tests_markers_and_tooling() {
    let plain = "namespace App;\npublic class Item { public int Id => 1; }\n";

    for path in ["src/App/Item.cs", "src/App/Latest.cs", "src/App/Contest.cs"] {
        assert_classification(path, plain, SourceSet::Production, false);
    }
    for path in [
        "src/App/Migrations/AppDbContextModelSnapshot.cs",
        "src/App/Page.g.i.cs",
        "src/App/Client.generated.cs",
    ] {
        assert_classification(path, plain, SourceSet::Generated, false);
    }
    for path in [
        "tests/OrderHelper.cs",
        "src/MyApp.UnitTests/Helper.cs",
        "src/MyApp.IntegrationTests/ApiFixture.cs",
        "src/MyApp.FunctionalTests/Flow.cs",
        "src/MyApp.Specs/Billing.cs",
        "src/App/OrderSpec.cs",
        "src/App/OrderSpecs.cs",
    ] {
        assert_classification(path, plain, SourceSet::Test, false);
    }

    assert_classification(
        "src/App/GlobalUsings.cs",
        "global using System;\n",
        SourceSet::Production,
        true,
    );
    assert_classification(
        "src/App/Properties/AssemblyInfo.cs",
        "using System.Reflection;\n[assembly: AssemblyTitle(\"App\")]\n",
        SourceSet::Production,
        true,
    );
    assert_classification(
        "src/App/globalusings.cs",
        "global using System;\n",
        SourceSet::Production,
        true,
    );
    assert_classification(
        "src/App/HeaderGen.cs",
        "// line 1\n// <AUTO-GENERATED />\nnamespace App;\nclass G {}\n",
        SourceSet::Generated,
        false,
    );
    assert_classification(
        "src/App/DocCommentNotGenerated.cs",
        "/// <summary>Parses files generated by users.</summary>\nnamespace App;\npublic class Parser { public int Run() => 1; }\n",
        SourceSet::Production,
        false,
    );
    assert_classification(
        "src/App/XunitCheck.cs",
        "using Xunit;\nnamespace App;\npublic class Checks { [Fact] public void Works() {} }\n",
        SourceSet::Test,
        false,
    );
    assert_classification(
        "src/App/NunitCheck.cs",
        "using NUnit.Framework;\nnamespace App;\npublic class Checks { [Test] public void Works() {} }\n",
        SourceSet::Test,
        false,
    );
    assert_classification(
        "src/App/MstestCheck.cs",
        "using Microsoft.VisualStudio.TestTools.UnitTesting;\nnamespace App;\n[TestClass]\npublic class Checks { [TestMethod] public void Works() {} }\n",
        SourceSet::Test,
        false,
    );
    assert_classification(
        "src/App/AttrOnlyCheck.cs",
        "namespace App;\npublic class Checks { [Theory] public void Works(int x) {} }\n",
        SourceSet::Test,
        false,
    );
    assert_classification(
        "src/App/IndexerCheck.cs",
        "namespace App;\npublic class Holder { int Get(int[] a, int Test) => a[Test]; }\n",
        SourceSet::Production,
        false,
    );
    assert_classification(
        "src/App/ListPatternCheck.cs",
        "namespace App;\npublic class Matcher { int Pick(int[] items, int Test) => items switch { [Test] => 1, _ => 0 }; }\n",
        SourceSet::Production,
        false,
    );
    assert_classification(
        "src/App/GenericTestCase.cs",
        "namespace App;\npublic class Checks { [TestCase<string>(\"a\")] public void Works(string x) {} }\n",
        SourceSet::Test,
        false,
    );
    assert_classification(
        "src/App/GenericFact.cs",
        "namespace App;\npublic class Checks { [Fact<int>] public void Works() {} }\n",
        SourceSet::Test,
        false,
    );

    let global_usings = lower_cs("src/App/GlobalUsings.cs", "global using System;\n");
    assert!(global_usings.functions.is_empty());
    assert!(!global_usings.program_start);

    let assembly_info = lower_cs(
        "Properties/AssemblyInfo.cs",
        "using System.Reflection;\n[assembly: AssemblyTitle(\"App\")]\n",
    );
    assert!(assembly_info.functions.is_empty());
    assert!(!assembly_info.program_start);
}

#[test]
fn edge_cases_indexers_braceless_nesting_catch_when_record_ident_and_switch_return() {
    let source = r#"using XunitHelper;

namespace EdgeCases;

public class Bag
{
    private readonly List<(int, int)> _pairs = [];
    private string record = "not-a-type";
    private readonly int[] _items = [1, 2, 3];

    public int this[int i] => _items[i];

    public string this[string key]
    {
        get => key;
        set { record = value; }
    }

    public int BracelessAndCatchWhen(bool a, bool b, bool retry)
    {
        if (a)
            if (b)
                return 1;
        try
        {
            return 0;
        }
        catch (InvalidOperationException ex) when (ex.HResult != 0 && retry)
        {
            if (a)
            {
                return 2;
            }
            return 3;
        }
    }

    public void SwitchExitNotTrailing(int x)
    {
        switch (x)
        {
            case 1:
                return;
        }
    }

    public Func<int, Task<int>> AsyncAndBareDelegate()
    {
        Action bare = delegate { _ = record; };
        bare();
        return async x => await Task.FromResult(x + 1);
    }
}
"#;
    let model = lower_cs("src/EdgeCases/Bag.cs", source);
    assert_eq!(model.source_set, SourceSet::Production);
    assert!(
        model.flagged_lines.is_empty(),
        "unexpected flagged lines: {:?}",
        model.flagged_lines
    );

    let names: Vec<&str> = model
        .functions
        .iter()
        .filter_map(|f| f.name.as_deref())
        .collect();
    assert!(names.contains(&"this[]"), "found {names:?}");
    assert!(names.contains(&"this[].get"), "found {names:?}");
    assert!(names.contains(&"this[].set"), "found {names:?}");
    assert_eq!(
        model.functions.iter().filter(|f| f.name.is_none()).count(),
        2,
        "expected bare delegate + async single-param lambda"
    );

    let nested = function_named(&model, "BracelessAndCatchWhen");
    assert_eq!(nested.decision_points, 5);
    assert_eq!(
        nested.cognitive_complexity, 7,
        "if(1) + nested braceless if(2) + catch(1) + when &&(1) + nested if in catch(2)"
    );
}

#[test]
fn nested_ternary_in_true_branch_does_not_leak_cognitive_depth_to_following_statements() {
    let two_ifs = r#"namespace Scoring;

public class BranchDepth
{
    public int Pair(bool a, bool b, bool c)
    {
        int r = a ? b ? 1 : 2 : 3;
        if (c) { r += 1; }
        if (c) { r += 2; }
        return r;
    }
}
"#;
    let model = lower_cs("src/BranchDepth.cs", two_ifs);
    let pair = function_named(&model, "Pair");
    assert_eq!(pair.decision_points, 4);
    assert_eq!(pair.cognitive_complexity, 5);

    let mut twelve_ifs = String::from(
        "namespace Scoring;\npublic class ManyIfs {\n    public int Run(bool a, bool b, bool c) {\n        int r = a ? b ? 1 : 2 : 3;\n",
    );
    for idx in 1..=12 {
        twelve_ifs.push_str(&format!("        if (c) {{ r += {idx}; }}\n"));
    }
    twelve_ifs.push_str("        return r;\n    }\n}\n");
    let many = lower_cs("src/ManyIfs.cs", &twelve_ifs);
    let run = function_named(&many, "Run");
    assert_eq!(run.decision_points, 14);
    assert_eq!(run.cognitive_complexity, 15);
}

fn assert_production_and_test(production: &[(&str, &str)], test: &[(&str, &str)]) {
    for &(path, source) in production {
        assert_classification(path, source, SourceSet::Production, false);
    }
    for &(path, source) in test {
        assert_classification(path, source, SourceSet::Test, false);
    }
}

#[test]
fn list_patterns_and_dictionary_initializers_stay_production_while_test_attributes_stay_test() {
    assert_production_and_test(
        &[
            (
                "src/App/ListPatternWhen.cs",
                "namespace App;\npublic class M { int Pick(int[] xs, int Test) => xs switch { [Test] when xs.Length > 0 => 1, _ => 0 }; }\n",
            ),
            (
                "src/App/ListPatternOr.cs",
                "namespace App;\npublic class M { int Pick(int[] xs, int Test) => xs switch { [Test] or [1, 2] => 1, _ => 0 }; }\n",
            ),
            (
                "src/App/ListPatternAnd.cs",
                "namespace App;\npublic class M { int Pick(int[] xs, int Test) => xs switch { [Test] and var m => 1, _ => 0 }; }\n",
            ),
            (
                "src/App/DictInit.cs",
                "namespace App;\npublic class M { Dictionary<int, int> Build(int Test) => new() { [Test] = 1 }; }\n",
            ),
        ],
        &[
            (
                "src/App/QualifiedGenericFact.cs",
                "namespace App;\npublic class C { [Xunit.Fact<Dictionary<string, List<int>>>] public void Works() {} }\n",
            ),
            (
                "src/App/StackedAfter.cs",
                "namespace App;\npublic class C { [Serializable] [Fact] public void Works() {} }\n",
            ),
            (
                "src/App/StackedBefore.cs",
                "namespace App;\npublic class C { [Fact] [Trait(\"A\", \"B\")] public void Works() {} }\n",
            ),
            (
                "src/App/ParamAttr.cs",
                "namespace App;\npublic class C { void Works([Test] int x) {} }\n",
            ),
            (
                "src/App/DefaultVisibilityTask.cs",
                "namespace App;\npublic class C { [Fact] Task Works() => Task.CompletedTask; }\n",
            ),
        ],
    );
}

#[test]
fn chained_indexers_with_test_identifier_stay_production_while_stacked_tuple_test_attributes_stay_test()
 {
    assert_production_and_test(
        &[
            (
                "src/App/ChainedIndexerCall.cs",
                "namespace App;\npublic class Dispatcher { int Run(int bucket, int Test, int input) => _handlers[bucket][Test](input)[0]; }\n",
            ),
            (
                "src/App/ChainedIndexerTernary.cs",
                "namespace App;\npublic class Dispatcher { int Run(int bucket, int Test, int input) => _checks[bucket][Test](input) ? 1 : 0; }\n",
            ),
            (
                "src/App/ChainedIndexerTwoArgsTernary.cs",
                "namespace App;\npublic class Dispatcher { int Run(int bucket, int Test, int a, int b, int x, int y) => _checks[bucket][Test](a, b) ? x : y; }\n",
            ),
        ],
        &[
            (
                "src/App/StackedPublicTupleFact.cs",
                "namespace App;\npublic class Checks {\n    [Other]\n    [Fact]\n    public (int, int) Run() => (1, 2);\n}\n",
            ),
            (
                "src/App/StackedPrivateTupleFact.cs",
                "namespace App;\npublic class Checks {\n    [Other]\n    [Fact]\n    (int, int) Run() => (1, 2);\n}\n",
            ),
            (
                "src/App/NullableArrayTupleFact.cs",
                "namespace App;\npublic class Checks {\n    [Fact]\n    (int, int)?[] Run() => [];\n}\n",
            ),
        ],
    );
}

#[test]
fn list_pattern_designations_in_switch_and_positional_patterns_stay_production() {
    assert_production_and_test(
        &[
            (
                "src/App/MatchSwitch.cs",
                "namespace App;\npublic class M { int Pick(int[] values, int Test) => values switch { [] => 0, [Test] items when items.Length == 1 => 1, _ => 2 }; }\n",
            ),
            (
                "src/App/MatchPositional.cs",
                "namespace App;\npublic class M { bool Check((int[], int) pair, int Test) => pair is ([Test] items and not null, 0); }\n",
            ),
        ],
        &[
            (
                "src/App/ParamTypedAttr.cs",
                "namespace App;\npublic class C { void Run([Test] CustomArg value) {} }\n",
            ),
            (
                "src/App/MethodAttr.cs",
                "namespace App;\npublic class C { [Test] public void Run() {} }\n",
            ),
        ],
    );
}

#[test]
fn braceless_if_with_unparenthesized_switch_expression_keeps_cognitive_nesting_depth() {
    let source = r#"namespace Scoring;

public class SwitchNesting
{
    public int BracelessIfSwitchUnparenThenTernary(bool a, int x, bool b)
    {
        if (a)
            return x switch { 1 => 1, _ => 0 } + (b ? 1 : 2);
        return 0;
    }

    public int BracedEquivalent(bool a, int x, bool b)
    {
        if (a)
        {
            return x switch { 1 => 1, _ => 0 } + (b ? 1 : 2);
        }
        return 0;
    }

    public int BracedIfThenSiblingIf(bool a, bool b)
    {
        if (a) { return 1; }
        if (b) { return 2; }
        return 0;
    }
}
"#;
    let model = lower_cs("src/SwitchNesting.cs", source);
    let braceless = function_named(&model, "BracelessIfSwitchUnparenThenTernary");
    let braced = function_named(&model, "BracedEquivalent");
    let sibling = function_named(&model, "BracedIfThenSiblingIf");
    assert_eq!(braceless.cognitive_complexity, 5);
    assert_eq!(braced.cognitive_complexity, 5);
    assert_eq!(sibling.cognitive_complexity, 2);
}

#[test]
fn test_attributes_on_default_access_methods_and_records_named_after_pattern_keywords_classify_as_test()
 {
    assert_production_and_test(
        &[
            (
                "src/App/MatchSwitchGuard.cs",
                "namespace App;\npublic class M { int Pick(int[] values, int Test) => values switch { [] => 0, [Test] items when items.Length == 1 => 1, _ => 2 }; }\n",
            ),
            (
                "src/App/MatchPositionalAnd.cs",
                "namespace App;\npublic class M { bool Check((int[], int) pair, int Test) => pair is ([Test] items and not null, 0); }\n",
            ),
        ],
        &[
            (
                "src/App/DefaultAccessWhen.cs",
                "namespace App;\nclass Suite {\n    [Test]\n    Task when() => Task.CompletedTask;\n}\n",
            ),
            (
                "src/App/RecordWhen.cs",
                "namespace App;\n[TestClass]\nrecord when();\n",
            ),
            (
                "src/App/DefaultAccessAnd.cs",
                "namespace App;\nclass Suite {\n    [Test]\n    Task and() => Task.CompletedTask;\n}\n",
            ),
            (
                "src/App/DefaultAccessGenericOr.cs",
                "namespace App;\nclass Suite {\n    [Test]\n    Task or<T>() => Task.CompletedTask;\n}\n",
            ),
            (
                "src/App/DefaultAccessPropNot.cs",
                "namespace App;\nclass Suite {\n    [Test]\n    Foo not { get; }\n}\n",
            ),
        ],
    );
}

#[test]
fn list_patterns_with_guards_combinators_and_contextual_designations_stay_production() {
    assert_production_and_test(
        &[
            (
                "src/App/SwitchParenWhen.cs",
                "namespace App;\npublic class M { const int Test = 1; int Pick(int[] xs) => xs switch { [] => 0, [Test] items when (items.Length > 0) => 1, _ => 2 }; }\n",
            ),
            (
                "src/App/IsParenAndProperty.cs",
                "namespace App;\npublic class M { const int Test = 1; bool Check(int[] segments) => segments is ([Test] items and { Length: 1 }); }\n",
            ),
            (
                "src/App/IsParenAndNotNull.cs",
                "namespace App;\npublic class M { const int Test = 1; bool Check(int[] segments) => segments is ([Test] items and (not null)); }\n",
            ),
            (
                "src/App/SwitchAndProperty.cs",
                "namespace App;\npublic class M { const int Test = 1; int Pick(int[] xs) => xs switch { [] => 0, [Test] items and { Length: 1 } => 1, _ => 2 }; }\n",
            ),
            (
                "src/App/SwitchAndParen.cs",
                "namespace App;\npublic class M { const int Test = 1; int Pick(int[] xs) => xs switch { [] => 0, [Test] items and (not null) => 1, _ => 2 }; }\n",
            ),
            (
                "src/App/SwitchFileDesignation.cs",
                "namespace App;\npublic class M { const int Test = 1; int Pick(int[] xs) => xs switch { [] => 0, [Test] file when file.Length > 0 => 1, _ => 2 }; }\n",
            ),
            (
                "src/App/SwitchRecordDesignation.cs",
                "namespace App;\npublic class M { const int Test = 1; int Pick(int[] xs) => xs switch { [] => 0, [Test] record when (record.Length > 0) => 1, _ => 2 }; }\n",
            ),
            (
                "src/App/SwitchAsyncDesignation.cs",
                "namespace App;\npublic class M { const int Test = 1; int Pick(int[] xs) => xs switch { [] => 0, [Test] async and { Length: 1 } => 1, _ => 2 }; }\n",
            ),
            (
                "src/App/SwitchPartialDesignation.cs",
                "namespace App;\npublic class M { const int Test = 1; int Pick(int[] xs) => xs switch { [] => 0, [Test] partial and not null => 1, _ => 2 }; }\n",
            ),
            (
                "src/App/SwitchScopedDesignation.cs",
                "namespace App;\npublic class M { const int Test = 1; int Pick(int[] xs) => xs switch { [] => 0, [Test] scoped when scoped.Length > 0 => 1, _ => 2 }; }\n",
            ),
            (
                "src/App/SwitchRequiredDesignation.cs",
                "namespace App;\npublic class M { const int Test = 1; int Pick(int[] xs) => xs switch { [] => 0, [Test] required when required.Length > 0 => 1, _ => 2 }; }\n",
            ),
            (
                "src/App/SwitchExtensionDesignation.cs",
                "namespace App;\npublic class M { const int Test = 1; int Pick(int[] xs) => xs switch { [] => 0, [Test] extension when extension.Length > 0 => 1, _ => 2 }; }\n",
            ),
            (
                "src/App/TupleSwitchAndProp.cs",
                "namespace App;\npublic class M { const int Test = 1; int Pick((int[], int) pair) => pair switch { ([Test] items and { Length: 1 }, 0) => 1, _ => 2 }; }\n",
            ),
            (
                "src/App/TupleSwitchFileAndParen.cs",
                "namespace App;\npublic class M { const int Test = 1; int Pick((int[], int) pair) => pair switch { ([Test] file and (not null), 0) => 1, _ => 2 }; }\n",
            ),
            (
                "src/App/CaseParenAndProp.cs",
                "namespace App;\npublic class M { const int Test = 1; int Pick(int[] xs) { switch (xs) { case ([Test] items and { Length: 1 }): return 1; default: return 0; } } }\n",
            ),
        ],
        &[
            (
                "src/App/VoidWhen.cs",
                "namespace App;\nclass Suite { [Test] void when() {} }\n",
            ),
            (
                "src/App/TaskWhenBlock.cs",
                "namespace App;\nclass Suite { [Test] Task when() { return Task.CompletedTask; } }\n",
            ),
            (
                "src/App/TaskWhenArrow.cs",
                "namespace App;\nclass Suite { [Test] Task when() => Task.CompletedTask; }\n",
            ),
            (
                "src/App/TupleWhen.cs",
                "namespace App;\nclass Suite { [Test] (int, int) when() => (1, 2); }\n",
            ),
            (
                "src/App/RecordWhenParam.cs",
                "namespace App;\n[TestClass] record when(int X);\n",
            ),
            (
                "src/App/RecordStructWhen.cs",
                "namespace App;\n[TestClass] record struct when(int X);\n",
            ),
            (
                "src/App/AsyncTaskAttr.cs",
                "namespace App;\nclass Suite { [Test] async Task M() => Task.CompletedTask; }\n",
            ),
            (
                "src/App/PartialVoidAttr.cs",
                "namespace App;\npartial class Suite { [Test] partial void M(); }\n",
            ),
            (
                "src/App/FileClassAttr.cs",
                "namespace App;\n[TestClass] file class C {}\n",
            ),
            (
                "src/App/ScopedSpanAttr.cs",
                "namespace App;\nclass Suite { [Test] scoped Span<int> M() => default; }\n",
            ),
            (
                "src/App/ParamNamedWhen.cs",
                "namespace App;\nclass Suite { void Run([Test] CustomArg when) {} }\n",
            ),
            (
                "src/App/SecondParamAttr.cs",
                "namespace App;\nclass Suite { void Run(int a, [Test] CustomArg value) {} }\n",
            ),
            (
                "src/App/ScopedParamAttr.cs",
                "namespace App;\nclass Suite { void Run([Test] scoped ReadOnlySpan<char> value) {} }\n",
            ),
            (
                "src/App/RecordWhenBaseSemi.cs",
                "namespace App;\n[TestClass] record when : BaseSuite;\n",
            ),
            (
                "src/App/RecordAndBaseSemi.cs",
                "namespace App;\n[TestClass] record and : Base;\n",
            ),
            (
                "src/App/RecordOrBaseSemi.cs",
                "namespace App;\n[TestClass] record or : Base;\n",
            ),
            (
                "src/App/RecordNotBaseSemi.cs",
                "namespace App;\n[TestClass] record not : Base;\n",
            ),
            (
                "src/App/RecordWhenBaseBody.cs",
                "namespace App;\n[TestClass] record when : BaseSuite { }\n",
            ),
        ],
    );
}

#[test]
fn test_attributes_on_default_access_expr_properties_and_multi_fields_named_after_pattern_keywords_classify_as_test()
 {
    assert_production_and_test(
        &[
            (
                "src/App/ListPatternWhenControl.cs",
                "namespace App;\npublic class M { const int Test = 1; int Pick(int[] xs) => xs switch { [] => 0, [Test] items when items.Length > 0 => 1, _ => 2 }; }\n",
            ),
            (
                "src/App/ListPatternAndControl.cs",
                "namespace App;\npublic class M { const int Test = 1; int Pick(int[] xs) => xs switch { [] => 0, [Test] items and { Length: 1 } => 1, _ => 2 }; }\n",
            ),
            (
                "src/App/ListPatternOrControl.cs",
                "namespace App;\npublic class M { const int Test = 1; int Pick(int[] xs) => xs switch { [] => 0, [Test] items or [1, 2] => 1, _ => 2 }; }\n",
            ),
            (
                "src/App/ListPatternPositionalControl.cs",
                "namespace App;\npublic class M { const int Test = 1; bool Check((int[], int) pair) => pair is ([Test] items and not null, 0); }\n",
            ),
        ],
        &[
            (
                "src/App/ExprPropWhen.cs",
                "namespace App;\nclass Suite { [Test] Payload when => new(); }\n",
            ),
            (
                "src/App/ExprPropAnd.cs",
                "namespace App;\nclass Suite { [Test] Payload and => new(); }\n",
            ),
            (
                "src/App/ExprPropOr.cs",
                "namespace App;\nclass Suite { [Test] Payload or => new(); }\n",
            ),
            (
                "src/App/ExprPropNot.cs",
                "namespace App;\nclass Suite { [Test] Payload not => new(); }\n",
            ),
            (
                "src/App/MultiFieldWhen.cs",
                "namespace App;\nclass Suite { [Test] Payload when, other; }\n",
            ),
            (
                "src/App/MultiFieldAnd.cs",
                "namespace App;\nclass Suite { [Test] Payload and, other; }\n",
            ),
            (
                "src/App/MultiFieldOr.cs",
                "namespace App;\nclass Suite { [Test] Payload or, other; }\n",
            ),
            (
                "src/App/MultiFieldNot.cs",
                "namespace App;\nclass Suite { [Test] Payload not, other; }\n",
            ),
        ],
    );
}

#[test]
fn test_attributes_on_explicit_interface_impls_named_after_pattern_keywords_classify_as_test() {
    for kw in ["when", "and", "or", "not"] {
        let dot_path = format!("src/App/ExplicitInterface_{kw}.cs");
        let dot_src =
            format!("namespace App;\nclass Suite {{ [Test] Payload {kw}.Run() => new(); }}\n");
        assert_classification(&dot_path, &dot_src, SourceSet::Test, false);

        for (kind, member) in [
            ("Method", "IRunner.Run() => new();"),
            ("Property", "IRunner.Value => new();"),
            ("Indexer", "IRunner.this[int i] => new();"),
        ] {
            let alias_path = format!("src/App/AliasExplicitInterface_{kw}_{kind}.cs");
            let alias_src = format!(
                "extern alias {kw};\nnamespace App;\nclass Suite {{ [Test] Payload {kw}::{member} }}\n"
            );
            assert_classification(&alias_path, &alias_src, SourceSet::Test, false);
        }

        let alias_ret_path = format!("src/App/AliasReturnType_{kw}.cs");
        let alias_ret_src = format!(
            "extern alias {kw};\nnamespace App;\nclass Suite {{ [Test] {kw}::Payload Run() => new(); }}\n"
        );
        assert_classification(&alias_ret_path, &alias_ret_src, SourceSet::Test, false);
    }
    assert_production_and_test(
        &[
            (
                "src/App/ListPatternGuardControl.cs",
                "namespace App;\npublic class M { const int Test = 1; int Pick(int[] xs) => xs switch { [Test] items when items.Length > 0 => 1, _ => 0 }; }\n",
            ),
            (
                "src/App/ListPatternAliasGuardControl.cs",
                "namespace App;\npublic class M { const int Test = 1; int Pick(int[] xs) => xs switch { [Test] items when global::App.Guard.Ok(items) => 1, _ => 0 }; }\n",
            ),
            (
                "src/App/ListPatternCombinatorControl.cs",
                "namespace App;\npublic class M { const int Test = 1; bool Check(int[] xs) => xs is [Test] items and not null or [1]; }\n",
            ),
        ],
        &[],
    );
}

#[test]
fn test_attributes_on_declarations_with_pattern_keyword_type_names_classify_as_test() {
    assert_production_and_test(
        &[
            (
                "src/App/SwitchWhenCallControl.cs",
                "namespace App;\npublic class M { const int Test = 1; bool Run() => true; int Pick(int[] arr) => arr switch { [Test] when Run() => 1, _ => 0 }; }\n",
            ),
            (
                "src/App/CaseWhenCallControl.cs",
                "namespace App;\npublic class M { const int Test = 1; bool Run() => true; int Pick(int[] arr) { switch (arr) { case [Test] when Run(): return 1; default: return 0; } } }\n",
            ),
            (
                "src/App/IsAndNotNullControl.cs",
                "namespace App;\npublic class M { const int Test = 1; bool Check(int[] arr) => arr is [Test] and not null; }\n",
            ),
            (
                "src/App/SwitchDiscardControl.cs",
                "namespace App;\npublic class M { const int Test = 1; int Pick(int[] arr) => arr switch { [Test] _ => 1, _ => 0 }; }\n",
            ),
            (
                "src/App/IsDiscardControl.cs",
                "namespace App;\npublic class M { const int Test = 1; bool Check(int[] arr) => arr is [Test] _; }\n",
            ),
            (
                "src/App/TupleSwitchAndNotNullControl.cs",
                "namespace App;\npublic class M { const int Test = 1; int Pick((int[], int) pair) => pair switch { ([Test] and not null, 0) => 1, _ => 0 }; }\n",
            ),
            (
                "src/App/TupleSwitchAndListControl.cs",
                "namespace App;\npublic class M { const int Test = 1; int Pick((int[], int) pair) => pair switch { ([Test] and [1, 2], 0) => 1, _ => 0 }; }\n",
            ),
            (
                "src/App/PositionalRecordOrConstControl.cs",
                "namespace App;\npublic record Box(int[] Items, int Tag);\npublic class M { const int Test = 1; bool Check(object o) => o is Box([Test] or null, 0); }\n",
            ),
        ],
        &[
            (
                "src/App/DotWhenReturn.cs",
                "namespace App;\nclass Suite { [Test] when.Payload Run() => new(); }\n",
            ),
            (
                "src/App/DotAndReturn.cs",
                "namespace App;\nclass Suite { [Test] and.Payload Run() => new(); }\n",
            ),
            (
                "src/App/DotOrReturn.cs",
                "namespace App;\nclass Suite { [Test] or.Payload Run() => new(); }\n",
            ),
            (
                "src/App/DotNotReturn.cs",
                "namespace App;\nclass Suite { [Test] not.Payload Run() => new(); }\n",
            ),
            (
                "src/App/DotVarReturn.cs",
                "namespace App;\nclass Suite { [Test] var.Payload Run() => new(); }\n",
            ),
            (
                "src/App/DotDiscardReturn.cs",
                "namespace App;\nclass Suite { [Test] _.Payload Run() => new(); }\n",
            ),
            (
                "src/App/GenericWhenReturn.cs",
                "namespace App;\nclass Suite { [Test] when<int> Run() => new(); }\n",
            ),
            (
                "src/App/GenericNotReturn.cs",
                "namespace App;\nclass Suite { [Test] not<int> Run() => new(); }\n",
            ),
            (
                "src/App/NullableWhenReturn.cs",
                "namespace App;\nclass Suite { [Test] when? Run() => null; }\n",
            ),
            (
                "src/App/NullableAndReturn.cs",
                "namespace App;\nclass Suite { [Test] and? Run() => null; }\n",
            ),
            (
                "src/App/BareWhenReturn.cs",
                "namespace App;\nclass Suite { [Test] when Run() => new(); }\n",
            ),
            (
                "src/App/ParamDotWhen.cs",
                "namespace App;\nclass Suite { public void Run([Test] when.Payload x) {} }\n",
            ),
        ],
    );
}

#[test]
fn nested_list_and_positional_type_patterns_stay_production_while_pattern_kw_arrays_and_indexers_classify_as_test()
 {
    assert_production_and_test(
        &[
            (
                "src/App/ListNestedParen.cs",
                "namespace App;\npublic class M { const int Test = 1; bool Check(int[][] xs) => xs is [([Test] and Array)]; }\n",
            ),
            (
                "src/App/ListSecondElementParen.cs",
                "namespace App;\npublic class M { const int Test = 1; bool Check(int[][] xs) => xs is [_, ([Test] and Array)]; }\n",
            ),
            (
                "src/App/ListSliceParen.cs",
                "namespace App;\npublic class M { const int Test = 1; bool Check(int[][] xs) => xs is [.. ([Test] and Array)]; }\n",
            ),
            (
                "src/App/SwitchListNestedParen.cs",
                "namespace App;\npublic class M { const int Test = 1; int Pick(int[][] xs) => xs switch { [([Test] and Array)] => 1, _ => 0 }; }\n",
            ),
            (
                "src/App/GenericBoxPattern.cs",
                "namespace App;\npublic record Box<T>(T Value);\npublic class M { const int Test = 1; bool Check(object o) => o is Box<int[]>([Test] and Array); }\n",
            ),
            (
                "src/App/GenericPairPattern.cs",
                "namespace App;\npublic record Pair<T1, T2>(T1 First, T2 Second);\npublic class M { const int Test = 1; bool Check(object o) => o is Pair<int[], int>([Test] and Array, 0); }\n",
            ),
            (
                "src/App/QualifiedBoxPattern.cs",
                "namespace App;\npublic class M { const int Test = 1; bool Check(object o) => o is Ns.Box([Test] and Array); }\n",
            ),
            (
                "src/App/GlobalQualifiedGenericBoxPattern.cs",
                "namespace App;\npublic class M { const int Test = 1; bool Check(object o) => o is global::Ns.Box<int[]>([Test] and Array); }\n",
            ),
            (
                "src/App/NegatedBoxPattern.cs",
                "namespace App;\npublic record Box(int[] Items);\npublic class M { const int Test = 1; bool Check(object o) => o is not Box([Test] and Array); }\n",
            ),
            (
                "src/App/PropertySubpatternBox.cs",
                "namespace App;\npublic record Box(int[] Items);\npublic class M { const int Test = 1; bool Check(object o) => o is { Inner: Box([Test] and Array) }; }\n",
            ),
            (
                "src/App/TupleNestedBoxPattern.cs",
                "namespace App;\npublic record Box(int[] Items);\npublic class M { const int Test = 1; bool Check((int, Box) pair) => pair is (1, Box([Test] and Array)); }\n",
            ),
            (
                "src/App/SwitchGenericBoxPattern.cs",
                "namespace App;\npublic record Box<T>(T Value);\npublic class M { const int Test = 1; int Pick(object o) => o switch { Box<int[]>([Test] and Array) => 1, _ => 0 }; }\n",
            ),
            (
                "src/App/CaseGenericBoxPattern.cs",
                "namespace App;\npublic record Box<T>(T Value);\npublic class M { const int Test = 1; int Pick(object o) { switch (o) { case Box<int[]>([Test] and Array): return 1; default: return 0; } } }\n",
            ),
            (
                "src/App/SwitchSecondArmGenericBoxPattern.cs",
                "namespace App;\npublic record Box<T>(T Value);\npublic class M { const int Test = 1; int Pick(object o) => o switch { null => 0, Box<int[]>([Test] and Array) => 1, _ => 2 }; }\n",
            ),
            (
                "src/App/AndBoxPattern.cs",
                "namespace App;\npublic record Box(int[] Items);\npublic class M { const int Test = 1; bool Check(object o) => o is IMarker and Box([Test] and Array); }\n",
            ),
            (
                "src/App/OrBoxPattern.cs",
                "namespace App;\npublic record Box(int[] Items);\npublic class M { const int Test = 1; bool Check(object o) => o is null or Box([Test] and Array); }\n",
            ),
            (
                "src/App/NestedPositionalBoxPattern.cs",
                "namespace App;\npublic record Outer(int Tag, Box<int[]> Inner);\npublic record Box<T>(T Value);\npublic class M { const int Test = 1; bool Check(object o) => o is Outer(1, Box<int[]>([Test] and Array)); }\n",
            ),
            (
                "src/App/ListElementBoxPattern.cs",
                "namespace App;\npublic record Box(int[] Items);\npublic class M { const int Test = 1; bool Check(Box[] xs) => xs is [Box([Test] and Array)]; }\n",
            ),
        ],
        &[
            (
                "src/App/ParamWhenArray.cs",
                "namespace App;\nclass Suite { public void Run([Test] when[] items) {} }\n",
            ),
            (
                "src/App/ParamWhenMatrix.cs",
                "namespace App;\nclass Suite { public void Run([Test] when[,] matrix) {} }\n",
            ),
            (
                "src/App/ParamWhenNullableArray.cs",
                "namespace App;\nclass Suite { public void Run([Test] when[]? items) {} }\n",
            ),
            (
                "src/App/ParamWhenJaggedArray.cs",
                "namespace App;\nclass Suite { public void Run([Test] when[][] items) {} }\n",
            ),
            (
                "src/App/LambdaWhenArray.cs",
                "namespace App;\nclass Suite { Action<when[]> fn = ([Test] when[] items) => {}; }\n",
            ),
            (
                "src/App/PrimaryCtorWhenArray.cs",
                "namespace App;\nclass Suite([Test] when[] items) {}\n",
            ),
            (
                "src/App/IndexerWhenReturn.cs",
                "namespace App;\nclass Suite { [Test] when this[int i] => new(); }\n",
            ),
            (
                "src/App/IndexerWhenArrayReturn.cs",
                "namespace App;\nclass Suite { [Test] when[] this[int i] => []; }\n",
            ),
            (
                "src/App/IndexerAndReturn.cs",
                "namespace App;\nclass Suite { [Test] and this[int i] => new(); }\n",
            ),
            (
                "src/App/ParamAndArray.cs",
                "namespace App;\nclass Suite { public void Run([Test] and[] items) {} }\n",
            ),
            (
                "src/App/ParamOrArray.cs",
                "namespace App;\nclass Suite { public void Run([Test] or[] items) {} }\n",
            ),
            (
                "src/App/ParamNotArray.cs",
                "namespace App;\nclass Suite { public void Run([Test] not[] items) {} }\n",
            ),
            (
                "src/App/ParamVarArray.cs",
                "namespace App;\nclass Suite { public void Run([Test] var[] items) {} }\n",
            ),
            (
                "src/App/ParamDiscardArray.cs",
                "namespace App;\nclass Suite { public void Run([Test] _[] items) {} }\n",
            ),
            (
                "src/App/MethodReturningNotWithTestParam.cs",
                "namespace App;\nclass Suite { not Run([Test] int x) => new(); }\n",
            ),
            (
                "src/App/CollectionLambdaWithTestParam.cs",
                "namespace App;\nclass Suite { Func<int, int>[] fns = [([Test] int x) => x]; }\n",
            ),
        ],
    );
}

#[test]
fn typed_property_and_predefined_positional_patterns_stay_production_while_methods_named_and_or_classify_as_test()
 {
    assert_production_and_test(
        &[
            (
                "src/App/ArrayPropertyPatternAnd.cs",
                "namespace App;\npublic class M { const int Test = 1; bool Check(object o) => o is int[] { Length: 1 } and ([Test] and Array); }\n",
            ),
            (
                "src/App/TypedPropertyPatternAnd.cs",
                "namespace App;\npublic record Box(int Value);\npublic class M { const int Test = 1; bool Check(object o) => o is Box { Value: 1 } and ([Test] and Array); }\n",
            ),
            (
                "src/App/GenericPropertyPatternAnd.cs",
                "namespace App;\npublic record Box<T>(T Value);\npublic class M { const int Test = 1; bool Check(object o) => o is Box<int[]> { Value: not null } and ([Test] and Array); }\n",
            ),
            (
                "src/App/PositionalPropertyPatternAnd.cs",
                "namespace App;\npublic record Pair(int A, int B) { public int Tag => A; }\npublic class M { const int Test = 1; bool Check(object o) => o is Pair(_, 1) { Tag: 2 } and ([Test] and Array); }\n",
            ),
            (
                "src/App/TypedPropertyPatternOr.cs",
                "namespace App;\npublic record Box(int Value);\npublic class M { const int Test = 1; bool Check(object o) => o is Box { Value: 1 } or ([Test] and Array); }\n",
            ),
            (
                "src/App/PredefinedStringPositionalPattern.cs",
                "namespace App;\npublic class M { const int Test = 1; bool Check(object o) => o is string([Test] and Array, _); }\n",
            ),
            (
                "src/App/PredefinedIntPositionalPattern.cs",
                "namespace App;\npublic class M { const int Test = 1; bool Check(object o) => o is int([Test] and Array, _); }\n",
            ),
            (
                "src/App/PredefinedObjectPositionalPattern.cs",
                "namespace App;\npublic class M { const int Test = 1; bool Check(object o) => o is object([Test] and Array, _); }\n",
            ),
            (
                "src/App/UntypedPropertyPatternAndControl.cs",
                "namespace App;\npublic class M { const int Test = 1; bool Check(object o) => o is { Length: 1 } and ([Test] and Array); }\n",
            ),
            (
                "src/App/PredefinedTypePatternAndControl.cs",
                "namespace App;\npublic class M { const int Test = 1; bool Check(object o) => o is int and ([Test] and Array); }\n",
            ),
            (
                "src/App/ArrayTypePatternAndControl.cs",
                "namespace App;\npublic class M { const int Test = 1; bool Check(object o) => o is int[] and ([Test] and Array); }\n",
            ),
            (
                "src/App/PropertyPatternDesignationAndControl.cs",
                "namespace App;\npublic record Box(int Value);\npublic class M { const int Test = 1; bool Check(object o) => o is Box { Value: 1 } b and ([Test] and Array); }\n",
            ),
            (
                "src/App/ConstantPatternAndControl.cs",
                "namespace App;\npublic class M { const int Test = 1; bool Check(object o) => o is 1 and ([Test] and Array); }\n",
            ),
            (
                "src/App/StringConstantPatternAndControl.cs",
                "namespace App;\npublic class M { const int Test = 1; bool Check(object o) => o is \"a\" and ([Test] and Array); }\n",
            ),
            (
                "src/App/ListPatternDesignationAndControl.cs",
                "namespace App;\npublic class M { const int Test = 1; bool Check(int[] xs) => xs is [1] items and ([Test] and Array); }\n",
            ),
            (
                "src/App/OrUntypedPropertyPatternAndControl.cs",
                "namespace App;\npublic class M { const int Test = 1; bool Check(object o) => o is 1 or { Length: 1 } and ([Test] and Array); }\n",
            ),
            (
                "src/App/OrPositionalPropertyPatternAndControl.cs",
                "namespace App;\npublic class M { const int Test = 1; bool Check(object o) => o is 1 or (1, 2) { Tag: 1 } and ([Test] and Array); }\n",
            ),
            (
                "src/App/TupleArrayPropertyPatternAndControl.cs",
                "namespace App;\npublic class M { const int Test = 1; bool Check(object o) => o is (int, int)[] { Length: 1 } and ([Test] and Array); }\n",
            ),
        ],
        &[
            (
                "src/App/MethodTaskAnd.cs",
                "namespace App;\nclass Suite { public Task and([Test] int x) => Task.CompletedTask; }\n",
            ),
            (
                "src/App/MethodAsyncTaskAnd.cs",
                "namespace App;\nclass Suite { public async Task and([Test] int x) => await Task.CompletedTask; }\n",
            ),
            (
                "src/App/MethodCustomReturnOr.cs",
                "namespace App;\nclass Suite { public Res or([Test] int x) => new(); }\n",
            ),
            (
                "src/App/MethodArrayReturnAnd.cs",
                "namespace App;\nclass Suite { public int[] and([Test] int x) => []; }\n",
            ),
            (
                "src/App/MethodNullableReturnAnd.cs",
                "namespace App;\nclass Suite { public int? and([Test] int x) => null; }\n",
            ),
            (
                "src/App/MethodGenericReturnOr.cs",
                "namespace App;\nclass Suite { public Task<int> or([Test] int x) => Task.FromResult(x); }\n",
            ),
            (
                "src/App/MethodTupleReturnAnd.cs",
                "namespace App;\nclass Suite { public (int, int) and([Test] int x) => (x, x); }\n",
            ),
            (
                "src/App/InterfaceTaskAnd.cs",
                "namespace App;\npublic interface ISuite { Task and([Test] int x); }\n",
            ),
            (
                "src/App/AttributedTaskAnd.cs",
                "namespace App;\nclass Suite { [Pure] Task and([Test] int x) => Task.CompletedTask; }\n",
            ),
            (
                "src/App/DefaultAccessTaskAndAfterMethod.cs",
                "namespace App;\nclass Suite { void Other() {} Task and([Test] int x) => Task.CompletedTask; }\n",
            ),
        ],
    );
}
