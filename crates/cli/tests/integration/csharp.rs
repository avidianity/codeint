use crate::common::{check_json_with_config, finding_names, init_git_repo, run_codeint_json};

const ERODED_CSHARP: &str = concat!(
    "using System;\n\n",
    "namespace Billing;\n\n",
    "public class PricingEngine\n",
    "{\n",
    "    public PricingEngine(int baseRate)\n",
    "    {\n",
    "        BaseRate = baseRate;\n",
    "    }\n\n",
    "    public int BaseRate { get; }\n\n",
    "    public int CalculateTier(int amount, int region, bool vip, bool seasonal, bool promo)\n",
    "    {\n",
    "        int score = BaseRate;\n",
    "        if (amount > 10)\n",
    "        {\n",
    "            if (region == 1)\n",
    "            {\n",
    "                if (vip && seasonal)\n",
    "                {\n",
    "                    if (promo || amount > 500)\n",
    "                    {\n",
    "                        score += amount > 1000 ? 40 : 25;\n",
    "                    }\n",
    "                }\n",
    "            }\n",
    "            else if (region == 2)\n",
    "            {\n",
    "                switch (amount)\n",
    "                {\n",
    "                    case 20:\n",
    "                        score += 5;\n",
    "                        break;\n",
    "                    case 30:\n",
    "                        score += 8;\n",
    "                        break;\n",
    "                    default:\n",
    "                        score += 2;\n",
    "                        break;\n",
    "                }\n",
    "            }\n",
    "        }\n",
    "        for (int step = 0; step < 3; step++)\n",
    "        {\n",
    "            if (step > 0 && score > 20)\n",
    "            {\n",
    "                score += step;\n",
    "            }\n",
    "        }\n",
    "        return score;\n",
    "    }\n",
    "}\n",
);

const CLONE_ONE_CSHARP: &str = concat!(
    "using System;\n\n",
    "namespace Billing;\n\n",
    "public class InvoiceFormatterAlpha\n",
    "{\n",
    "    public int ComputeTotal(int unitPrice, int quantity, int discount, int shipping, int tax)\n",
    "    {\n",
    "        int subtotal = unitPrice * quantity;\n",
    "        int discounted = subtotal - discount;\n",
    "        int taxed = discounted + tax;\n",
    "        int withShipping = taxed + shipping;\n",
    "        int capped = withShipping > 5000 ? 5000 : withShipping;\n",
    "        int floorChecked = capped < 0 ? 0 : capped;\n",
    "        int adjustment = floorChecked / 10;\n",
    "        int finalAmount = floorChecked + adjustment;\n",
    "        return finalAmount;\n",
    "    }\n",
    "}\n",
);

const CLONE_TWO_CSHARP: &str = concat!(
    "using System;\n\n",
    "namespace Billing;\n\n",
    "public class InvoiceFormatterBeta\n",
    "{\n",
    "    public int BuildTotal(int itemCost, int count, int rebate, int freight, int levy)\n",
    "    {\n",
    "        int baseSum = itemCost * count;\n",
    "        int afterRebate = baseSum - rebate;\n",
    "        int withLevy = afterRebate + levy;\n",
    "        int delivered = withLevy + freight;\n",
    "        int bounded = delivered > 5000 ? 5000 : delivered;\n",
    "        int clamped = bounded < 0 ? 0 : bounded;\n",
    "        int fee = clamped / 10;\n",
    "        int resultAmount = clamped + fee;\n",
    "        return resultAmount;\n",
    "    }\n",
    "}\n",
);

#[test]
fn csharp_check_reports_erosion_cognitive_duplication_file_size_and_omits_hazards() {
    let repo = init_git_repo(&[
        (
            "src/Billing/Billing.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <RootNamespace>Billing</RootNamespace>\n  </PropertyGroup>\n</Project>\n",
        ),
        ("src/Billing/PricingEngine.cs", ERODED_CSHARP),
        ("src/Billing/InvoiceFormatterAlpha.cs", CLONE_ONE_CSHARP),
        ("src/Billing/InvoiceFormatterBeta.cs", CLONE_TWO_CSHARP),
        (
            "src/Billing/PricingEngineTests.cs",
            "namespace Billing;\npublic class PricingEngineTests { public int Smoke() { return 1; } }\n",
        ),
        (
            "src/Billing/Auto.g.cs",
            "namespace Billing;\npublic class GeneratedStub { public int Id() { return 0; } }\n",
        ),
    ]);

    let report = check_json_with_config(
        repo.path(),
        r#"{ "file_size": { "max_source_lines": 25 } }"#,
    );

    let sets = &report["source_sets"];
    let prod = &sets["production"];
    assert_eq!(prod["files"], 3, "report: {report}");
    assert_eq!(sets["test"]["files"], 1, "report: {report}");
    assert_eq!(sets["generated"]["files"], 1, "report: {report}");

    let erosion_ratio = prod["erosion"]["ratio"].as_f64().expect("erosion ratio");
    assert!(erosion_ratio > 0.0, "expected positive erosion: {prod}");
    assert!(
        finding_names(&prod["erosion"]["findings"]).contains(&"CalculateTier"),
        "expected CalculateTier in erosion findings: {prod}"
    );

    let cognitive_ratio = prod["cognitive_complexity"]["ratio"]
        .as_f64()
        .expect("cognitive complexity ratio");
    assert!(
        cognitive_ratio > 0.0,
        "expected positive cognitive complexity: {prod}"
    );
    assert!(
        finding_names(&prod["cognitive_complexity"]["findings"]).contains(&"CalculateTier"),
        "expected CalculateTier in cognitive findings: {prod}"
    );

    let duplication_ratio = prod["duplication"]["ratio"]
        .as_f64()
        .expect("duplication ratio");
    assert!(
        duplication_ratio > 0.0,
        "expected duplication clone group across InvoiceFormatter files: {prod}"
    );

    let file_size_ratio = prod["file_size"]["ratio"]
        .as_f64()
        .expect("file_size ratio");
    assert!(
        file_size_ratio > 0.0,
        "expected PricingEngine.cs to exceed max_source_lines: {prod}"
    );

    assert!(
        prod.get("hazards").is_none(),
        "expected hazards absent for csharp in v1: {prod}"
    );
    assert!(
        report["source_sets"]["production"].get("hazards").is_none(),
        "expected top-level hazards absent in csharp-only repo: {report}"
    );
}

const VERBOSE_CSHARP: &str = r#"using System;

namespace Rules;

public class BaseItem
{
    public BaseItem(string name)
    {
        Name = name;
    }

    public string Name { get; }
}

public class VerboseItem : BaseItem
{
    public VerboseItem(string name) : base(name)
    {
    }

    public string ClassifyDelta(int delta)
    {
        if (delta < 0)
        {
            return "deficit";
        }
        else
        {
            return "surplus";
        }
    }

    public bool CanShip(int weightGrams)
    {
        if (weightGrams > 0)
        {
            return true;
        }
        return false;
    }

    public bool HasStock(int remaining) => remaining > 0 ? true : false;

    public void Dispatch(Action run)
    {
        try
        {
            run();
        }
        catch (InvalidOperationException failure)
        {
            throw failure;
        }
    }

    public void EmitAudit(Action record)
    {
        record();
        return;
    }
}
"#;

#[test]
fn csharp_check_reports_all_six_verbosity_rules_source_sets_tooling_and_using_clone_exclusion() {
    let usings_only_a = concat!(
        "global using System;\n",
        "global using System.Collections.Generic;\n",
        "global using System.IO;\n",
        "global using System.Linq;\n",
        "global using System.Net.Http;\n",
        "global using System.Text;\n",
        "global using System.Text.Json;\n",
        "global using System.Threading;\n",
        "global using System.Threading.Tasks;\n",
    );
    let usings_only_b = concat!(
        "using System;\n",
        "using System.Collections.Generic;\n",
        "using System.IO;\n",
        "using System.Linq;\n",
        "using System.Net.Http;\n",
        "using System.Text;\n",
        "using System.Text.Json;\n",
        "using System.Threading;\n",
        "using System.Threading.Tasks;\n",
        "\nnamespace Rules;\npublic class CleanEmpty { public int Id => 1; }\n",
    );
    let program_cs = concat!(
        "using System;\n",
        "var msg = args.Length > 0 ? args[0] : \"ok\";\n",
        "Console.WriteLine(msg);\n",
    );

    let repo = init_git_repo(&[
        (
            "src/Rules/Rules.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><RootNamespace>Rules</RootNamespace></PropertyGroup></Project>\n",
        ),
        ("src/Rules/GlobalUsings.cs", usings_only_a),
        (
            "src/Rules/Properties/AssemblyInfo.cs",
            "[assembly: System.Reflection.AssemblyTitle(\"Rules\")]\n",
        ),
        ("src/Rules/CleanEmpty.cs", usings_only_b),
        ("src/Rules/Program.cs", program_cs),
        ("src/Rules/VerboseItem.cs", VERBOSE_CSHARP),
        (
            "src/Rules/Migrations/AppModelSnapshot.cs",
            "namespace Rules;\npublic class AppModelSnapshot { public int Version => 1; }\n",
        ),
        (
            "src/Rules.UnitTests/Smoke.cs",
            "using Xunit;\nnamespace Rules.UnitTests;\npublic class Smoke { [Fact] public void Runs() {} }\n",
        ),
    ]);

    let report = run_codeint_json(repo.path(), &["check", "--all"], 0);
    let sets = &report["source_sets"];
    let prod = &sets["production"];
    assert_eq!(sets["generated"]["files"], 1, "report: {report}");
    assert_eq!(sets["test"]["files"], 1, "report: {report}");

    let orphan_paths: std::collections::BTreeSet<&str> = prod["orphan_files"]["findings"]
        .as_array()
        .expect("orphan findings")
        .iter()
        .filter_map(|finding| finding["path"].as_str())
        .collect();
    assert!(
        !orphan_paths.contains("src/Rules/GlobalUsings.cs"),
        "GlobalUsings.cs must be excluded as a Tooling file: {orphan_paths:?}"
    );
    assert!(
        !orphan_paths.contains("src/Rules/Properties/AssemblyInfo.cs"),
        "AssemblyInfo.cs must be excluded as a Tooling file: {orphan_paths:?}"
    );

    let rules_found: std::collections::BTreeSet<&str> = prod["verbosity"]["findings"]
        .as_array()
        .expect("verbosity findings")
        .iter()
        .filter_map(|finding| finding["rule"].as_str())
        .collect();
    let expected: std::collections::BTreeSet<&str> = [
        "else-after-return",
        "if-else-returns-boolean",
        "ternary-yields-boolean",
        "catch-only-rethrows",
        "trailing-bare-return",
        "constructor-only-forwards",
    ]
    .into_iter()
    .collect();
    assert_eq!(rules_found, expected, "report: {report}");

    let duplication_ratio = prod["duplication"]["ratio"]
        .as_f64()
        .expect("duplication ratio");
    assert_eq!(
        duplication_ratio, 0.0,
        "using and global using directives must not create clone groups: {prod}"
    );
}

#[test]
fn csharp_check_displays_calibrated_reference_ranges_in_json_toon_markdown_and_text() {
    let repo = init_git_repo(&[
        (
            "src/Billing/Billing.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><RootNamespace>Billing</RootNamespace></PropertyGroup></Project>\n",
        ),
        ("src/Billing/PricingEngine.cs", ERODED_CSHARP),
    ]);

    let json = run_codeint_json(repo.path(), &["check"], 0);
    let prod = &json["source_sets"]["production"];
    for (metric, low, high) in [
        ("erosion", 0.122, 0.704),
        ("cognitive_complexity", 0.116, 0.578),
        ("verbosity", 0.001, 0.012),
        ("duplication", 0.033, 0.276),
        ("import_cycles", 0.000, 0.384),
    ] {
        let range = &prod[metric]["reference_range"];
        assert_eq!(range["low"].as_f64(), Some(low), "{metric}: {range}");
        assert_eq!(range["high"].as_f64(), Some(high), "{metric}: {range}");
        let source = range["source"].as_str().expect("reference range source");
        assert!(
            source.contains("100 C# repositories") && source.contains("ADR 0048"),
            "{metric}: {source}"
        );
    }

    for (format, expected_snippets) in [
        ("toon", &["low: 0.122", "high: 0.704", "ADR 0048"][..]),
        (
            "markdown",
            &["0.122 to 0.704", "0 to 0.384", "ADR 0048"][..],
        ),
        ("text", &["0.122-0.704", "0.116-0.578", "0-0.384"][..]),
    ] {
        let (stdout, _) =
            crate::common::run_codeint_text(repo.path(), &["check", "--format", format], 0);
        for snippet in expected_snippets {
            assert!(
                stdout.contains(snippet),
                "format `{format}` missing `{snippet}`:\n{stdout}"
            );
        }
    }
}

#[test]
fn csharp_referenced_packages_credit_the_declaring_project() {
    for (assets, unlisted) in [
        ("", 0),
        (r#"PrivateAssets="compile""#, 1),
        (r#"IncludeAssets="none""#, 1),
        ("PrivateAssets=\"all\"", 1),
        ("IncludeAssets=\"build;analyzers\"", 1),
    ] {
        let app = format!(
            r#"<Project Sdk="Microsoft.NET.Sdk"><ItemGroup><PackageReference Include="Newtonsoft.Json" Version="13.0.3" {assets}/></ItemGroup></Project>"#
        );
        let repo = init_git_repo(&[
            ("App/App.csproj", &app),
            ("App/App.cs", "namespace App; public class Entry {}"),
            (
                "Bridge/Bridge.csproj",
                r#"<Project Sdk="Microsoft.NET.Sdk"><ItemGroup><ProjectReference Include="../App/App.csproj"/></ItemGroup></Project>"#,
            ),
            (
                "App.Tests/App.Tests.csproj",
                r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><IsTestProject>true</IsTestProject></PropertyGroup><ItemGroup><ProjectReference Include="../Bridge/Bridge.csproj"/></ItemGroup></Project>"#,
            ),
            (
                "App.Tests/Test.cs",
                "using Newtonsoft.Json; namespace App.Tests; public class SerializerTests {}",
            ),
        ]);
        let report = run_codeint_json(repo.path(), &["check"], 0);
        let deps = &report["dependencies"];
        assert_eq!(
            deps["unlisted_dependencies"]["unlisted"], unlisted,
            "{deps}"
        );
        assert_eq!(
            deps["unused_dependencies"]["unused"],
            u32::from(assets.contains("compile")),
            "{deps}"
        );
    }
}

const EXE_CSPROJ: &str = "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Exe</OutputType><RootNamespace>App</RootNamespace></PropertyGroup></Project>\n";

fn orphan_paths(report: &serde_json::Value) -> Vec<String> {
    report["source_sets"]["production"]["orphan_files"]["findings"]
        .as_array()
        .expect("orphan findings")
        .iter()
        .filter_map(|finding| finding["path"].as_str().map(str::to_owned))
        .collect()
}

fn global_using_repo(global_usings: &str, program_usings: &str) -> tempfile::TempDir {
    init_git_repo(&[
        ("src/App/App.csproj", EXE_CSPROJ),
        ("src/App/GlobalUsings.cs", global_usings),
        (
            "src/App/Program.cs",
            &format!(
                "{program_usings}namespace App;\npublic static class Program\n{{\n    public static void Main() {{ var widget = new Widget(); var gadget = new Gadget(); }}\n}}\n"
            ),
        ),
        (
            "src/App/Models/Widget.cs",
            "namespace App.Models;\npublic class Widget { }\n",
        ),
        (
            "src/App/Parts/Gadget.cs",
            "namespace App.Parts;\npublic class Gadget { }\n",
        ),
    ])
}

fn import_cycle_count(report: &serde_json::Value) -> usize {
    report["source_sets"]["production"]["import_cycles"]["findings"]
        .as_array()
        .map_or(0, Vec::len)
}

#[test]
fn csharp_global_using_keeps_the_imported_namespace_reachable_without_import_cycles() {
    let repo = global_using_repo("global using App.Models;\nglobal using App.Parts;\n", "");
    let report = run_codeint_json(repo.path(), &["check", "--all"], 0);
    assert_eq!(orphan_paths(&report), Vec::<String>::new(), "{report}");
    assert_eq!(import_cycle_count(&report), 0, "{report}");

    let control = global_using_repo("", "using App.Models;\nusing App.Parts;\n");
    let control_report = run_codeint_json(control.path(), &["check", "--all"], 0);
    assert_eq!(orphan_paths(&control_report), Vec::<String>::new());
    assert_eq!(import_cycle_count(&control_report), 0);
}

#[test]
fn csharp_global_using_stays_inside_its_own_project() {
    let other_csproj = EXE_CSPROJ.replace("<RootNamespace>App", "<RootNamespace>Tool");
    let repo = init_git_repo(&[
        ("src/App/App.csproj", EXE_CSPROJ),
        ("src/App/GlobalUsings.cs", "global using Shared.Models;\n"),
        (
            "src/App/Program.cs",
            "namespace App;\npublic static class Program\n{\n    public static void Main() { }\n}\n",
        ),
        ("src/Tool/Tool.csproj", &other_csproj),
        (
            "src/Tool/Program.cs",
            "namespace Tool;\npublic static class Program\n{\n    public static void Main() { var widget = new Widget(); }\n}\n",
        ),
        (
            "src/Tool/Models/Widget.cs",
            "namespace Shared.Models;\npublic class Widget { }\n",
        ),
    ]);
    let report = run_codeint_json(repo.path(), &["check", "--all"], 0);
    assert_eq!(
        orphan_paths(&report),
        ["src/Tool/Models/Widget.cs"],
        "{report}"
    );
}

#[derive(Debug, PartialEq)]
struct SpellingOutcome {
    orphans: Vec<String>,
    unlisted: Vec<String>,
    trace_paths: serde_json::Value,
}

fn spelling_outcome(files: &[(&str, &str)], traced: &str) -> SpellingOutcome {
    let csproj = EXE_CSPROJ.replace(
        "</Project>",
        "<ItemGroup><PackageReference Include=\"Newtonsoft.Json\" Version=\"13.0.3\" /></ItemGroup></Project>",
    );
    let mut all_files = vec![("src/App/App.csproj", csproj.as_str())];
    all_files.extend_from_slice(files);
    let repo = init_git_repo(&all_files);
    let report = run_codeint_json(repo.path(), &["check", "--all"], 0);
    let unlisted = report["dependencies"]["unlisted_dependencies"]["findings"]
        .as_array()
        .expect("unlisted dependency findings")
        .iter()
        .filter_map(|finding| finding["dependency"].as_str().map(str::to_owned))
        .collect();
    let trace = run_codeint_json(repo.path(), &["trace", "src/App/Program.cs", traced], 0);
    SpellingOutcome {
        orphans: orphan_paths(&report),
        unlisted,
        trace_paths: trace["paths"].clone(),
    }
}

fn namespace_spelling_outcome(program: &str) -> SpellingOutcome {
    spelling_outcome(
        &[
            ("src/App/Program.cs", program),
            (
                "src/App/Models/Widget.cs",
                "namespace App.Models;\npublic class Widget { }\n",
            ),
            (
                "src/App/Parts/Gear.cs",
                "namespace App.Tools.Models.Spare;\npublic class Gear { }\n",
            ),
            (
                "src/App/Other/Thing.cs",
                "namespace App.Other;\npublic class Thing { }\n",
            ),
        ],
        "src/App/Models/Widget.cs",
    )
}

const PROGRAM_BODY: &str =
    "public static class Program { public static void Main() { var widget = new Widget(); } }";

#[test]
fn csharp_equivalent_namespace_spellings_yield_the_same_import_graph_and_dependencies() {
    let absolute = namespace_spelling_outcome(&format!(
        "namespace App\n{{\n    using App.Models;\n    {PROGRAM_BODY}\n}}\n"
    ));
    assert_eq!(
        absolute,
        SpellingOutcome {
            orphans: vec![
                "src/App/Other/Thing.cs".to_owned(),
                "src/App/Parts/Gear.cs".to_owned(),
            ],
            unlisted: Vec::new(),
            trace_paths: serde_json::json!([["src/App/Program.cs", "src/App/Models/Widget.cs"]]),
        }
    );
    for program in [
        format!("namespace App\n{{\n    using Models;\n    {PROGRAM_BODY}\n}}\n"),
        format!("namespace App\n{{\n    using global::App.Models;\n    {PROGRAM_BODY}\n}}\n"),
        format!("namespace App;\nusing Models;\n{PROGRAM_BODY}\n"),
        format!(
            "namespace App\n{{\n    namespace Tools\n    {{\n        using Models;\n        {PROGRAM_BODY}\n    }}\n}}\n"
        ),
        format!("namespace App.Tools\n{{\n    using Models;\n    {PROGRAM_BODY}\n}}\n"),
    ] {
        assert_eq!(namespace_spelling_outcome(&program), absolute, "{program}");
    }
}

#[test]
fn csharp_global_qualified_using_keeps_absolute_lookup() {
    let outcome = namespace_spelling_outcome(&format!(
        "namespace App\n{{\n    using global::Models;\n    {PROGRAM_BODY}\n}}\n"
    ));
    assert!(
        outcome
            .orphans
            .contains(&"src/App/Models/Widget.cs".to_owned()),
        "{outcome:?}"
    );
    assert_eq!(outcome.trace_paths, serde_json::json!([]), "{outcome:?}");
}

fn static_type_outcome(program: &str, type_path: &str, type_source: &str) -> SpellingOutcome {
    spelling_outcome(
        &[("src/App/Program.cs", program), (type_path, type_source)],
        type_path,
    )
}

const STATIC_PROGRAM_BODY: &str =
    "public static class Program { public static void Main() { var limit = Max; } }";

#[test]
fn csharp_using_static_resolves_declared_types_whatever_the_file_name() {
    let namespaced_type =
        "namespace App.Utilities;\npublic static class Constants { public const int Max = 3; }\n";
    let global_type = "public static class Constants { public const int Max = 3; }\n";
    let cases = [
        (
            "using static App.Utilities.Constants;",
            namespaced_type,
            "src/App/Utilities/Constants.cs",
        ),
        (
            "using static Constants;",
            global_type,
            "src/App/Constants.cs",
        ),
    ];
    for (directive, type_source, named_after_type) in cases {
        let program = format!("{directive}\nnamespace App;\n{STATIC_PROGRAM_BODY}\n");
        let original = static_type_outcome(&program, named_after_type, type_source);
        assert_eq!(
            original,
            SpellingOutcome {
                orphans: Vec::new(),
                unlisted: Vec::new(),
                trace_paths: serde_json::json!([["src/App/Program.cs", named_after_type]]),
            },
            "{directive}"
        );
        let renamed_path = "src/App/Internal/UtilityTypes.cs";
        let renamed = static_type_outcome(&program, renamed_path, type_source);
        let renamed_trace = serde_json::to_string(&renamed.trace_paths)
            .expect("trace paths serialize")
            .replace(renamed_path, named_after_type);
        assert_eq!(
            (renamed.orphans, renamed.unlisted, renamed_trace),
            (
                original.orphans,
                original.unlisted,
                serde_json::to_string(&original.trace_paths).expect("trace paths serialize"),
            ),
            "{directive} after renaming {named_after_type} to {renamed_path}"
        );
    }
}

fn owned_dependencies(report: &serde_json::Value, metric: &str) -> Vec<String> {
    let findings = report["dependencies"][metric]["findings"]
        .as_array()
        .unwrap_or_else(|| panic!("{metric} findings in {report}"));
    findings
        .iter()
        .map(|finding| {
            let manifest = finding["manifest"].as_str().unwrap_or_default();
            let dependency = finding["dependency"].as_str().unwrap_or_default();
            format!("{manifest} owns {dependency}")
        })
        .collect()
}

struct TwoProjectFixture<'a> {
    consumer_csproj_path: &'a str,
    consumer_props: &'a str,
    consumer_ref: &'a str,
    consumer_base_packages: &'a str,
    consumer_cs_path: &'a str,
    consumer_cs: &'a str,
    provider_csproj_path: &'a str,
    provider_base_packages: &'a str,
    provider_cs_path: &'a str,
    provider_cs: &'a str,
}

impl TwoProjectFixture<'_> {
    fn outcome(
        &self,
        consumer_packages: &str,
        provider_packages: &str,
    ) -> (Vec<String>, Vec<String>) {
        let consumer_csproj = format!(
            r#"<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup>{}</PropertyGroup><ItemGroup><ProjectReference Include="{}" />{}{consumer_packages}</ItemGroup></Project>"#,
            self.consumer_props, self.consumer_ref, self.consumer_base_packages
        );
        let provider_csproj = format!(
            r#"<Project Sdk="Microsoft.NET.Sdk"><ItemGroup>{}{provider_packages}</ItemGroup></Project>"#,
            self.provider_base_packages
        );
        let repo = init_git_repo(&[
            (self.consumer_csproj_path, &consumer_csproj),
            (self.consumer_cs_path, self.consumer_cs),
            (self.provider_csproj_path, &provider_csproj),
            (self.provider_cs_path, self.provider_cs),
        ]);
        let report = run_codeint_json(repo.path(), &["check", "--all"], 0);
        (
            owned_dependencies(&report, "unused_dependencies"),
            owned_dependencies(&report, "unlisted_dependencies"),
        )
    }
}

const LOGGING_ABSTRACTIONS: &str =
    r#"<PackageReference Include="Microsoft.Extensions.Logging.Abstractions" Version="9.0.0" />"#;

fn abstractions_outcome(app_packages: &str, lib_packages: &str) -> (Vec<String>, Vec<String>) {
    let marker = r#"<PackageReference Include="Newtonsoft.Json" Version="13.0.3" />"#;
    TwoProjectFixture {
        consumer_csproj_path: "src/App/App.csproj",
        consumer_props: "<OutputType>Exe</OutputType>",
        consumer_ref: "../Lib/Lib.csproj",
        consumer_base_packages: marker,
        consumer_cs_path: "src/App/Program.cs",
        consumer_cs: "using Microsoft.Extensions.Logging;\nusing Newtonsoft.Json;\nusing Lib;\nnamespace App;\npublic static class Program { public static void Main() { ILogger? logger = null; Helper.Run(); } }\n",
        provider_csproj_path: "src/Lib/Lib.csproj",
        provider_base_packages: marker,
        provider_cs_path: "src/Lib/Helper.cs",
        provider_cs: "using Newtonsoft.Json;\nnamespace Lib;\npublic static class Helper { public static void Run() { } }\n",
    }
    .outcome(app_packages, lib_packages)
}

#[test]
fn csharp_abstractions_package_from_a_referenced_project_credits_the_declaring_project() {
    let direct = abstractions_outcome(LOGGING_ABSTRACTIONS, "");
    assert_eq!(direct, (Vec::new(), Vec::new()));
    assert_eq!(abstractions_outcome("", LOGGING_ABSTRACTIONS), direct);
}

#[test]
fn csharp_abstractions_package_with_private_compile_assets_stays_with_its_project() {
    let private = LOGGING_ABSTRACTIONS.replace(" />", r#" PrivateAssets="compile" />"#);
    assert_eq!(
        abstractions_outcome("", &private),
        (
            vec!["src/Lib/Lib.csproj owns Microsoft.Extensions.Logging.Abstractions".to_owned()],
            vec!["src/App/App.csproj owns Microsoft.Extensions".to_owned()],
        )
    );
}

#[test]
fn csharp_direct_child_package_of_the_importer_wins_over_a_referenced_project() {
    let console =
        r#"<PackageReference Include="Microsoft.Extensions.Logging.Console" Version="9.0.0" />"#;
    assert_eq!(
        abstractions_outcome(LOGGING_ABSTRACTIONS, console),
        (
            vec!["src/Lib/Lib.csproj owns Microsoft.Extensions.Logging.Console".to_owned()],
            Vec::new(),
        )
    );
}

const MVC_TESTING: &str =
    r#"<PackageReference Include="Microsoft.AspNetCore.Mvc.Testing" Version="9.0.0" />"#;

fn testhost_companion_outcome(
    test_packages: &str,
    support_packages: &str,
) -> (Vec<String>, Vec<String>) {
    TwoProjectFixture {
        consumer_csproj_path: "tests/App.Tests/App.Tests.csproj",
        consumer_props: "<IsTestProject>true</IsTestProject>",
        consumer_ref: "../TestSupport/TestSupport.csproj",
        consumer_base_packages: r#"<PackageReference Include="xunit" Version="2.9.0" />"#,
        consumer_cs_path: "tests/App.Tests/ApiTests.cs",
        consumer_cs: "using Microsoft.AspNetCore.TestHost;\nusing TestSupport;\nusing Xunit;\nnamespace App.Tests;\npublic class ApiTests { [Fact] public void Runs() { Harness.Boot(); } }\n",
        provider_csproj_path: "tests/TestSupport/TestSupport.csproj",
        provider_base_packages: r#"<PackageReference Include="Newtonsoft.Json" Version="13.0.3" />"#,
        provider_cs_path: "tests/TestSupport/Harness.cs",
        provider_cs: "using Newtonsoft.Json;\nnamespace TestSupport;\npublic static class Harness { public static void Boot() { } }\n",
    }
    .outcome(test_packages, support_packages)
}

#[test]
fn csharp_testhost_companion_from_a_referenced_project_credits_the_declaring_project() {
    let direct = testhost_companion_outcome(MVC_TESTING, "");
    assert_eq!(direct, (Vec::new(), Vec::new()));
    assert_eq!(testhost_companion_outcome("", MVC_TESTING), direct);
}

#[test]
fn csharp_testhost_companion_without_exported_compile_assets_stays_with_its_project() {
    let private_all = MVC_TESTING.replace(" />", r#" PrivateAssets="all" />"#);
    assert_eq!(
        testhost_companion_outcome("", &private_all),
        (
            Vec::new(),
            vec!["tests/App.Tests/App.Tests.csproj owns Microsoft.AspNetCore".to_owned()],
        )
    );
    let private_compile = MVC_TESTING.replace(" />", r#" PrivateAssets="compile" />"#);
    assert_eq!(
        testhost_companion_outcome("", &private_compile),
        (
            vec![
                "tests/TestSupport/TestSupport.csproj owns Microsoft.AspNetCore.Mvc.Testing"
                    .to_owned()
            ],
            vec!["tests/App.Tests/App.Tests.csproj owns Microsoft.AspNetCore".to_owned()],
        )
    );
}

#[test]
fn csharp_testhost_companion_of_the_importer_wins_over_a_referenced_project() {
    assert_eq!(
        testhost_companion_outcome(MVC_TESTING, MVC_TESTING),
        (
            vec![
                "tests/TestSupport/TestSupport.csproj owns Microsoft.AspNetCore.Mvc.Testing"
                    .to_owned()
            ],
            Vec::new(),
        )
    );
}
