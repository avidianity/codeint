use codeint_lang_csharp::{CSharp, flagged_line_rules};
use codeint_model::language::{ImportRequest, Resolution};
use codeint_model::{
    LanguagePlugin, LowerError, Manifest, ProjectPolicy, RepoPath, SourceFile, SourceSet, TokenKind,
};

fn lower_cs(path: &str, source: &str) -> codeint_model::FileModel {
    CSharp
        .lower(&RepoPath::new(path).expect("valid repo path"), source, None)
        .unwrap_or_else(|error| panic!("expected {path} to lower cleanly: {error}"))
}

#[test]
fn csharp_plugin_declares_contract_capabilities_and_calibrated_reference_ranges() {
    assert_eq!(CSharp.extensions(), vec!["cs"]);
    assert!(CSharp.known_dialects().is_empty());
    assert!(CSharp.has_imports());
    assert!(!CSharp.has_hazard_rules());
    assert!(CSharp.hazard_rules().is_empty());
    assert!(!CSharp.has_scope_analysis());
    assert_eq!(
        CSharp.known_framework_profiles(),
        vec!["aspnet-core", "ef-core"]
    );
    assert!(!flagged_line_rules().collect::<Vec<_>>().is_empty());

    let ranges = CSharp.reference_ranges().expect("reference ranges valid");
    let entries: Vec<(&str, u32, f64, f64)> = ranges
        .iter()
        .map(|range| {
            (
                range.metric.as_str(),
                range.metric_version,
                range.low,
                range.high,
            )
        })
        .collect();
    assert_eq!(
        entries,
        vec![
            ("cognitive_complexity", 3, 0.116, 0.578),
            ("duplication", 3, 0.033, 0.276),
            ("erosion", 3, 0.122, 0.704),
            ("import_cycles", 4, 0.000, 0.384),
            ("verbosity", 5, 0.001, 0.012),
        ]
    );
    for range in ranges.iter() {
        assert_eq!(
            range.source,
            "codeint stratified panel of 100 C# repositories, ADR 0048, eval/panels.json, 2026-12-12, commit c40e7759ba6c"
        );
    }

    let unsupported = CSharp.lower(
        &RepoPath::new("README.md").expect("valid path"),
        "plain text\n",
        None,
    );
    assert!(matches!(
        unsupported,
        Err(LowerError::UnsupportedFile { .. })
    ));

    let empty = lower_cs("src/Empty.cs", "");
    assert_eq!(empty.source_lines, 0);
    assert!(empty.functions.is_empty());
    assert!(empty.tokens.is_empty());
    assert!(empty.runtime_imports.is_empty());
    assert!(empty.hazard_lines.is_empty());
    assert_eq!(empty.source_set, SourceSet::Production);
}

#[test]
fn csharp_lexer_rejects_unclosed_literals_and_delimiters_and_matches_crlf() {
    for (path, source) in [
        (
            "src/UnclosedStr.cs",
            "namespace A;\nclass C { string s = \"abc;\n}\n",
        ),
        (
            "src/NewlineStr.cs",
            "namespace A;\nclass C { string s = \"a\nb\"; }\n",
        ),
        (
            "src/UnclosedChar.cs",
            "namespace A;\nclass C { char c = 'a;\n}\n",
        ),
        ("src/UnclosedComment.cs", "namespace A;\n/* never closed\n"),
        ("src/UnclosedBrace.cs", "namespace A;\nclass C {\n"),
        (
            "src/MismatchedDelim.cs",
            "namespace A;\nclass C { void F() { (] } }\n",
        ),
    ] {
        let result = CSharp.lower(&RepoPath::new(path).expect("path"), source, None);
        assert!(
            matches!(result, Err(LowerError::Unparsable { .. })),
            "expected Unparsable for {path}, got {result:?}"
        );
    }

    let lf = concat!(
        "using System;\n",
        "using App.Helpers;\n\n",
        "namespace App;\n\n",
        "public class OrderService\n",
        "{\n",
        "    public OrderService(int seed)\n",
        "    {\n",
        "        Seed = seed;\n",
        "    }\n\n",
        "    public int Compute(int x, bool flag)\n",
        "    {\n",
        "        if (flag && x > 0)\n",
        "        {\n",
        "            return x > 10 ? x : 10;\n",
        "        }\n",
        "        return 0;\n",
        "    }\n",
        "}\n",
    );
    let crlf = lf.replace('\n', "\r\n");
    let model_lf = lower_cs("src/OrderService.cs", lf);
    let model_crlf = lower_cs("src/OrderService.cs", &crlf);

    assert_eq!(model_lf.source_lines, model_crlf.source_lines);
    assert_eq!(model_lf.functions, model_crlf.functions);
    assert_eq!(model_lf.runtime_imports, model_crlf.runtime_imports);
    assert_eq!(
        model_lf.runtime_import_specifiers().collect::<Vec<_>>(),
        vec!["App.Helpers", "System"]
    );
    assert!(
        model_lf
            .tokens
            .iter()
            .filter(|tok| tok.line <= 2)
            .all(|tok| tok.kind == TokenKind::ImportOrExport)
    );
}

#[test]
fn csharp_extracts_methods_constructors_decisions_and_cognitive_complexity() {
    let source = r#"using System;
using System.Collections.Generic;

namespace Shop;

public class Pricing
{
    private readonly int _base;

    public Pricing(int basePrice)
    {
        _base = basePrice;
    }

    public int Evaluate(List<int> items, bool vip, bool rush)
    {
        int total = _base;
        foreach (var item in items)
        {
            if (item > 0 && vip || rush)
            {
                switch (item)
                {
                    case 1:
                        total += 5;
                        break;
                    case 2:
                        total += 10;
                        break;
                    default:
                        total += item;
                        break;
                }
            }
            else
            {
                total += item > 0 ? 1 : 0;
            }
        }
        for (int i = 0; i < 3; i++)
        {
            while (total > 100)
            {
                total -= 10;
            }
        }
        try
        {
            return total;
        }
        catch (Exception)
        {
            return 0;
        }
    }
}
"#;

    let model = lower_cs("src/Shop/Pricing.cs", source);
    assert_eq!(model.functions.len(), 2);
    let ctor = &model.functions[0];
    assert_eq!(ctor.name.as_deref(), Some("Pricing"));
    assert_eq!(ctor.decision_points, 0);
    assert_eq!(ctor.cognitive_complexity, 0);

    let evaluate = &model.functions[1];
    assert_eq!(evaluate.name.as_deref(), Some("Evaluate"));
    assert_eq!(evaluate.decision_points, 10);
    assert_eq!(evaluate.cognitive_complexity, 16);
    assert!(model.hazard_lines.is_empty());
}

#[test]
fn csharp_classifies_source_sets_for_production_test_generated_and_vendored() {
    let sample = "namespace Demo;\npublic class Sample { public int Run() { return 1; } }\n";
    let auto_generated = "// <auto-generated />\nnamespace Demo;\npublic class Auto { }\n";

    let cases = [
        ("src/Demo/Sample.cs", sample, SourceSet::Production),
        ("src/Demo/SampleTests.cs", sample, SourceSet::Test),
        ("src/Demo/SampleTest.cs", sample, SourceSet::Test),
        (
            "src/Demo/bin/Debug/net8.0/App.cs",
            sample,
            SourceSet::Generated,
        ),
        (
            "src/Demo/obj/Release/Generated.cs",
            sample,
            SourceSet::Generated,
        ),
        ("src/Demo/View.g.cs", sample, SourceSet::Generated),
        ("src/Demo/Form.Designer.cs", sample, SourceSet::Generated),
        ("src/Demo/Auto.cs", auto_generated, SourceSet::Generated),
        ("vendor/ThirdParty/Lib.cs", sample, SourceSet::Vendored),
    ];

    for (path, text, expected) in cases {
        let model = lower_cs(path, text);
        assert_eq!(model.source_set, expected, "source_set for {path}");
    }
}

#[test]
fn csharp_manifests_imports_and_entry_points_satisfy_contract() {
    let repo_paths: Vec<RepoPath> = [
        "src/App/App.csproj",
        "src/App/Program.cs",
        "src/App/Helpers/MathHelper.cs",
        "src/App/Helpers/MathHelperTests.cs",
        "src/App/bin/Debug/Temp.csproj",
    ]
    .into_iter()
    .map(|path| RepoPath::new(path).expect("repo path"))
    .collect();

    assert_eq!(
        CSharp.manifest_paths(&repo_paths).expect("manifest paths"),
        vec!["src/App/App.csproj"]
    );

    let manifests = vec![Manifest {
        path: "src/App/App.csproj".to_owned(),
        text: "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><RootNamespace>Acme.App</RootNamespace></PropertyGroup></Project>\n".to_owned(),
    }];
    let analyzed = CSharp
        .analyze_manifests(manifests.clone())
        .expect("analyze valid csproj");
    assert_eq!(analyzed.workspace_packages, vec!["src/App"]);
    assert!(analyzed.invalid_manifests.is_empty());

    let invalid = CSharp
        .analyze_manifests(vec![Manifest {
            path: "src/App/App.csproj".to_owned(),
            text: "<Project><PropertyGroup>".to_owned(),
        }])
        .expect("analyze invalid csproj");
    assert_eq!(invalid.invalid_manifests.len(), 1);
    assert_eq!(invalid.invalid_manifests[0].path, "src/App/App.csproj");

    let requests = vec![
        ImportRequest::new("src/App/Program.cs", "Acme.App.Helpers"),
        ImportRequest::new("src/App/Program.cs", "System.Collections.Generic"),
        ImportRequest::new("src/App/Program.cs", "Acme.App.Missing"),
    ];
    let resolved = CSharp
        .resolve_imports(&repo_paths, manifests.clone(), requests, &[])
        .expect("resolve imports");
    assert_eq!(
        resolved[0],
        Resolution::Resolved(vec!["src/App/Helpers/MathHelper.cs".to_owned()])
    );
    assert_eq!(resolved[1], Resolution::Builtin);
    assert!(matches!(resolved[2], Resolution::Unresolved(_)));

    let entries = CSharp
        .entry_points(&repo_paths, manifests)
        .expect("entry points");
    assert_eq!(
        entries,
        vec![RepoPath::new("src/App/Program.cs").expect("path")]
    );
}

#[test]
fn csharp_project_policy_exposes_ownership_ancestor_props_and_contextual_resolver() {
    let manifests = vec![
        Manifest {
            path: "src/App/App.csproj".to_owned(),
            text: "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><RootNamespace>Acme.App</RootNamespace></PropertyGroup></Project>\n".to_owned(),
        },
        Manifest {
            path: "tests/App.Tests/App.Tests.csproj".to_owned(),
            text: "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><IsTestProject>true</IsTestProject></PropertyGroup></Project>\n".to_owned(),
        },
    ];
    let ownership = CSharp
        .project_ownership(&manifests)
        .expect("csharp provides project ownership");
    assert_eq!(
        ownership.owning_package_root("src/App/Service.cs", false),
        Some("src/App")
    );
    assert!(!ownership.is_test_project_file("src/App/Service.cs"));
    assert!(ownership.is_test_project_file("tests/App.Tests/Helper.cs"));

    assert!(CSharp.manifest_applies_to_package("src/App", "Directory.Build.props"));
    assert!(CSharp.manifest_applies_to_package("src/App", "src/Directory.Build.props"));
    assert!(!CSharp.manifest_applies_to_package("", "Directory.Build.props"));
    assert!(!CSharp.manifest_applies_to_package("src/App", "src/App/Directory.Build.props"));
    assert!(!CSharp.manifest_applies_to_package("src/App", "src/Other/Directory.Build.props"));

    let declared_path = RepoPath::new("src/App/Nested/Custom.cs").expect("path");
    let declared_model = lower_cs(
        declared_path.as_str(),
        "namespace Acme.App.Virtual;\npublic class Custom {}\n",
    );
    let files = vec![SourceFile {
        path: declared_path.clone(),
        model: declared_model,
    }];
    let resolver = CSharp
        .import_resolver_for_files(&files)
        .expect("csharp provides contextual import resolver");
    let repo_paths = vec![
        RepoPath::new("src/App/App.csproj").expect("path"),
        RepoPath::new("src/App/Program.cs").expect("path"),
        declared_path,
    ];
    let resolved = resolver
        .resolve_imports(
            &repo_paths,
            manifests,
            vec![ImportRequest::new("src/App/Program.cs", "Acme.App.Virtual")],
            &[],
        )
        .expect("resolve with namespace artifact");
    assert_eq!(
        resolved,
        vec![Resolution::Resolved(vec![
            "src/App/Nested/Custom.cs".to_owned()
        ])]
    );
}
