use serde_json::{Value, json};

use crate::common::{init_git_repo, run_codeint_json, write_repo_files};

const ORDER_SERVICE_CS: &str = concat!(
    "using System;\n",
    "using System.Linq;\n",
    "using System.Threading.Tasks;\n",
    "\n",
    "namespace App;\n",
    "\n",
    "public class OrderService\n",
    "{\n",
    "    private int _taxRate;\n",
    "    private EventHandler? _completed;\n",
    "\n",
    "    public OrderService(int taxRate)\n",
    "    {\n",
    "        _taxRate = taxRate;\n",
    "    }\n",
    "\n",
    "    public int AutoId { get; set; }\n",
    "\n",
    "    public int TaxRate\n",
    "    {\n",
    "        get\n",
    "        {\n",
    "            return _taxRate;\n",
    "        }\n",
    "        set\n",
    "        {\n",
    "            _taxRate = value;\n",
    "        }\n",
    "    }\n",
    "\n",
    "    public event EventHandler? Completed\n",
    "    {\n",
    "        add\n",
    "        {\n",
    "            _completed += value;\n",
    "        }\n",
    "        remove\n",
    "        {\n",
    "            _completed -= value;\n",
    "        }\n",
    "    }\n",
    "\n",
    "    public int Calculate(int amount, bool express)\n",
    "    {\n",
    "        var total = amount;\n",
    "        if (express)\n",
    "        {\n",
    "            total += _taxRate;\n",
    "            return total;\n",
    "        }\n",
    "        return total;\n",
    "    }\n",
    "\n",
    "    public async Task<int> ProcessAsync(int seed)\n",
    "    {\n",
    "        await Task.Yield();\n",
    "        return seed + 1;\n",
    "    }\n",
    "\n",
    "    public int CountMatching(int[] values, int floor)\n",
    "    {\n",
    "        var total = values.Length;\n",
    "        var matches = values.Where(\n",
    "            item =>\n",
    "            {\n",
    "                return item > floor;\n",
    "            });\n",
    "        return total + matches.Count();\n",
    "    }\n",
    "\n",
    "    public class NestedValidator\n",
    "    {\n",
    "        public bool IsPositive(int value)\n",
    "        {\n",
    "            return value > 0;\n",
    "        }\n",
    "    }\n",
    "}\n",
);

const PROGRAM_CS: &str = concat!(
    "using System;\n",
    "\n",
    "var count = args.Length;\n",
    "Func<int, int> scale =\n",
    "    n =>\n",
    "    {\n",
    "        return n * 2;\n",
    "    };\n",
    "var total = scale(count);\n",
    "Console.WriteLine(total);\n",
);

const UNLOADED_CS: &str = concat!(
    "namespace App;\n",
    "\n",
    "public class Unloaded\n",
    "{\n",
    "    public int DeadCode(int x)\n",
    "    {\n",
    "        return x + 1;\n",
    "    }\n",
    "}\n",
);

const COVERLET_WINDOWS_XML: &str = concat!(
    "\u{feff}<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n",
    "<coverage line-rate=\"0.55\" branch-rate=\"0.5\" version=\"1.9\" timestamp=\"1711000000\" lines-covered=\"14\" lines-valid=\"25\" branches-covered=\"1\" branches-valid=\"2\">\r\n",
    "  <sources>\r\n",
    "    <source>C:\\</source>\r\n",
    "  </sources>\r\n",
    "  <packages>\r\n",
    "    <package name=\"App\" line-rate=\"0.55\" branch-rate=\"0.5\" complexity=\"12\">\r\n",
    "      <classes>\r\n",
    "        <class name=\"App.OrderService\" filename=\"Users\\dev\\repo\\src\\App\\OrderService.cs\" line-rate=\"0.6\" branch-rate=\"0.5\" complexity=\"8\">\r\n",
    "          <methods>\r\n",
    "            <method name=\"Calculate\" signature=\"(System.Int32,System.Boolean)\" line-rate=\"0.5\" branch-rate=\"0.5\" complexity=\"2\">\r\n",
    "              <lines>\r\n",
    "                <line number=\"45\" hits=\"1\" branch=\"False\" />\r\n",
    "                <line number=\"46\" hits=\"1\" branch=\"True\" condition-coverage=\"50% (1/2)\">\r\n",
    "                  <conditions>\r\n",
    "                    <condition number=\"7\" type=\"jump\" coverage=\"50%\" />\r\n",
    "                  </conditions>\r\n",
    "                </line>\r\n",
    "                <line number=\"48\" hits=\"0\" branch=\"False\" />\r\n",
    "                <line number=\"49\" hits=\"0\" branch=\"False\" />\r\n",
    "              </lines>\r\n",
    "            </method>\r\n",
    "          </methods>\r\n",
    "          <lines>\r\n",
    "            <line number=\"14\" hits=\"2\" branch=\"False\" />\r\n",
    "            <line number=\"17\" hits=\"1\" branch=\"False\" />\r\n",
    "            <line number=\"23\" hits=\"3\" branch=\"False\" />\r\n",
    "            <line number=\"27\" hits=\"0\" branch=\"False\" />\r\n",
    "            <line number=\"35\" hits=\"1\" branch=\"False\" />\r\n",
    "            <line number=\"39\" hits=\"0\" branch=\"False\" />\r\n",
    "            <line number=\"45\" hits=\"1\" branch=\"False\" />\r\n",
    "            <line number=\"46\" hits=\"1\" branch=\"True\" condition-coverage=\"50% (1/2)\">\r\n",
    "              <conditions>\r\n",
    "                <condition number=\"7\" type=\"jump\" coverage=\"50%\" />\r\n",
    "              </conditions>\r\n",
    "            </line>\r\n",
    "            <line number=\"48\" hits=\"0\" branch=\"False\" />\r\n",
    "            <line number=\"49\" hits=\"0\" branch=\"False\" />\r\n",
    "            <line number=\"62\" hits=\"1\" branch=\"False\" />\r\n",
    "            <line number=\"68\" hits=\"1\" branch=\"False\" />\r\n",
    "          </lines>\r\n",
    "        </class>\r\n",
    "        <class name=\"App.OrderService/&lt;ProcessAsync&gt;d__4\" filename=\"Users\\dev\\repo\\src\\App\\OrderService.cs\" line-rate=\"0.5\" branch-rate=\"1\" complexity=\"2\">\r\n",
    "          <methods>\r\n",
    "            <method name=\"MoveNext\" signature=\"()\" line-rate=\"0.5\" branch-rate=\"1\" complexity=\"2\">\r\n",
    "              <lines>\r\n",
    "                <line number=\"56\" hits=\"1\" branch=\"False\" />\r\n",
    "                <line number=\"57\" hits=\"0\" branch=\"False\" />\r\n",
    "              </lines>\r\n",
    "            </method>\r\n",
    "          </methods>\r\n",
    "          <lines>\r\n",
    "            <line number=\"56\" hits=\"1\" branch=\"False\" />\r\n",
    "            <line number=\"57\" hits=\"0\" branch=\"False\" />\r\n",
    "          </lines>\r\n",
    "        </class>\r\n",
    "        <class name=\"App.OrderService/&lt;&gt;c__DisplayClass2_0\" filename=\"Users\\dev\\repo\\src\\App\\OrderService.cs\" line-rate=\"0\" branch-rate=\"1\" complexity=\"1\">\r\n",
    "          <lines>\r\n",
    "            <line number=\"62\" hits=\"0\" branch=\"False\" />\r\n",
    "            <line number=\"66\" hits=\"0\" branch=\"False\" />\r\n",
    "          </lines>\r\n",
    "        </class>\r\n",
    "        <class name=\"App.OrderService+NestedValidator\" filename=\"Users\\dev\\repo\\src\\App\\OrderService.cs\" line-rate=\"1\" branch-rate=\"1\" complexity=\"1\">\r\n",
    "          <lines>\r\n",
    "            <line number=\"75\" hits=\"2\" branch=\"False\" />\r\n",
    "          </lines>\r\n",
    "        </class>\r\n",
    "        <class name=\"Program\" filename=\"Users\\dev\\repo\\src\\App\\Program.cs\" line-rate=\"0.5\" branch-rate=\"1\" complexity=\"1\">\r\n",
    "          <lines>\r\n",
    "            <line number=\"3\" hits=\"1\" branch=\"False\" />\r\n",
    "            <line number=\"9\" hits=\"0\" branch=\"False\" />\r\n",
    "          </lines>\r\n",
    "        </class>\r\n",
    "        <class name=\"Program/&lt;&gt;c\" filename=\"Users\\dev\\repo\\src\\App\\Program.cs\" line-rate=\"1\" branch-rate=\"1\" complexity=\"1\">\r\n",
    "          <lines>\r\n",
    "            <line number=\"7\" hits=\"2\" branch=\"False\" />\r\n",
    "          </lines>\r\n",
    "        </class>\r\n",
    "        <class name=\"App.OrderServiceGen\" filename=\"Users\\dev\\repo\\src\\App\\OrderService.g.cs\" line-rate=\"0\" branch-rate=\"1\" complexity=\"1\">\r\n",
    "          <lines>\r\n",
    "            <line number=\"6\" hits=\"0\" branch=\"False\" />\r\n",
    "          </lines>\r\n",
    "        </class>\r\n",
    "        <class name=\"App.Form1\" filename=\"Users\\dev\\repo\\src\\App\\Form1.Designer.cs\" line-rate=\"0\" branch-rate=\"1\" complexity=\"1\">\r\n",
    "          <lines>\r\n",
    "            <line number=\"6\" hits=\"0\" branch=\"False\" />\r\n",
    "          </lines>\r\n",
    "        </class>\r\n",
    "        <class name=\"App.ObjStub\" filename=\"Users\\dev\\repo\\src\\App\\obj\\Debug\\net8.0\\App.AssemblyInfo.cs\" line-rate=\"0\" branch-rate=\"1\" complexity=\"1\">\r\n",
    "          <lines>\r\n",
    "            <line number=\"6\" hits=\"0\" branch=\"False\" />\r\n",
    "          </lines>\r\n",
    "        </class>\r\n",
    "        <class name=\"App.GeneratedClient\" filename=\"Users\\dev\\repo\\src\\App\\GeneratedClient.cs\" line-rate=\"0\" branch-rate=\"1\" complexity=\"1\">\r\n",
    "          <lines>\r\n",
    "            <line number=\"7\" hits=\"0\" branch=\"False\" />\r\n",
    "          </lines>\r\n",
    "        </class>\r\n",
    "      </classes>\r\n",
    "    </package>\r\n",
    "    <package name=\"App.Tests\" line-rate=\"0\" branch-rate=\"1\" complexity=\"3\">\r\n",
    "      <classes>\r\n",
    "        <class name=\"App.OrderService\" filename=\"Users\\dev\\repo\\src\\App\\OrderService.cs\" line-rate=\"1\" branch-rate=\"1\" complexity=\"1\">\r\n",
    "          <lines>\r\n",
    "            <line number=\"14\" hits=\"0\" branch=\"False\" />\r\n",
    "            <line number=\"75\" hits=\"1\" branch=\"False\" />\r\n",
    "          </lines>\r\n",
    "        </class>\r\n",
    "        <class name=\"App.Tests.OrderServiceTests\" filename=\"Users\\dev\\repo\\tests\\App.Tests\\OrderServiceTests.cs\" line-rate=\"0\" branch-rate=\"1\" complexity=\"1\">\r\n",
    "          <lines>\r\n",
    "            <line number=\"6\" hits=\"0\" branch=\"False\" />\r\n",
    "          </lines>\r\n",
    "        </class>\r\n",
    "        <class name=\"App.InlineTests\" filename=\"Users\\dev\\repo\\src\\App\\OrderServiceTests.cs\" line-rate=\"0\" branch-rate=\"1\" complexity=\"1\">\r\n",
    "          <lines>\r\n",
    "            <line number=\"6\" hits=\"0\" branch=\"False\" />\r\n",
    "          </lines>\r\n",
    "        </class>\r\n",
    "        <class name=\"App.AttributeChecks\" filename=\"Users\\dev\\repo\\src\\App\\AttributeChecks.cs\" line-rate=\"0\" branch-rate=\"1\" complexity=\"1\">\r\n",
    "          <lines>\r\n",
    "            <line number=\"7\" hits=\"0\" branch=\"False\" />\r\n",
    "          </lines>\r\n",
    "        </class>\r\n",
    "      </classes>\r\n",
    "    </package>\r\n",
    "  </packages>\r\n",
    "</coverage>\r\n",
);

fn round4(value: f64) -> f64 {
    (value * 10_000.0).round() / 10_000.0
}

#[test]
fn csharp_coverlet_cobertura_computes_exact_test_gap_across_members_lambdas_top_level_and_excludes_non_production()
 {
    let repo = init_git_repo(&[
        (
            "src/App/App.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><RootNamespace>App</RootNamespace></PropertyGroup></Project>\n",
        ),
        ("src/App/OrderService.cs", ORDER_SERVICE_CS),
        ("src/App/Program.cs", PROGRAM_CS),
        ("src/App/Unloaded.cs", UNLOADED_CS),
        (
            "tests/App.Tests/OrderServiceTests.cs",
            "namespace App.Tests;\npublic class OrderServiceTests\n{\n    public int Smoke()\n    {\n        return 1;\n    }\n}\n",
        ),
        (
            "src/App/OrderServiceTests.cs",
            "namespace App;\npublic class InlineTests\n{\n    public int Smoke()\n    {\n        return 1;\n    }\n}\n",
        ),
        (
            "src/App/AttributeChecks.cs",
            "namespace App;\npublic class AttributeChecks\n{\n    [Fact]\n    public int Runs()\n    {\n        return 1;\n    }\n}\n",
        ),
        (
            "src/App/OrderService.g.cs",
            "namespace App;\npublic class OrderServiceGen\n{\n    public int Auto()\n    {\n        return 1;\n    }\n}\n",
        ),
        (
            "src/App/Form1.Designer.cs",
            "namespace App;\npublic class Form1\n{\n    public int Initialize()\n    {\n        return 1;\n    }\n}\n",
        ),
        (
            "src/App/obj/Debug/net8.0/App.AssemblyInfo.cs",
            "namespace App;\npublic class ObjStub\n{\n    public int Info()\n    {\n        return 1;\n    }\n}\n",
        ),
        (
            "src/App/GeneratedClient.cs",
            "// <auto-generated />\nnamespace App;\npublic class GeneratedClient\n{\n    public int Send()\n    {\n        return 1;\n    }\n}\n",
        ),
        ("TestResults/coverage.cobertura.xml", COVERLET_WINDOWS_XML),
    ]);

    let report = run_codeint_json(
        repo.path(),
        &[
            "check",
            "--all",
            "--coverage-report",
            "TestResults/coverage.cobertura.xml",
        ],
        0,
    );

    assert!(
        report.get("coverage_unmatched_note").is_none(),
        "unexpected unmatched paths: {report}"
    );
    assert!(report.get("test_gap_note").is_none(), "report: {report}");
    assert_eq!(report["source_sets"]["production"]["files"], 3);
    assert_eq!(report["source_sets"]["test"]["files"], 3);
    assert_eq!(report["source_sets"]["generated"]["files"], 4);
    assert!(report["source_sets"]["test"].get("test_gap").is_none());
    assert!(report["source_sets"]["generated"].get("test_gap").is_none());

    let gap = &report["source_sets"]["production"]["test_gap"];
    assert_eq!(gap["metric_version"], 2);
    assert_eq!(gap["measured_functions"], 13);

    let mass_4 = 4.0_f64.sqrt();
    let mass_5 = 5.0_f64.sqrt();
    let mass_6 = 6.0_f64.sqrt();
    let mass_calculate = 2.0 * 10.0_f64.sqrt();
    let expected_total = mass_4 * 10.0 + mass_5 + mass_6 + mass_calculate;
    let expected_untested = mass_4 * 1.0
        + mass_4 * 1.0
        + mass_calculate * 0.5
        + mass_5 * 0.5
        + mass_4 * 1.0
        + mass_4 * 0.5
        + mass_4 * 1.0;

    assert_eq!(gap["total_function_mass"], json!(round4(expected_total)));
    assert_eq!(
        gap["untested_function_mass"],
        json!(round4(expected_untested))
    );
    assert_eq!(
        gap["ratio"],
        json!(round4(expected_untested / expected_total))
    );

    let findings = gap["findings"].as_array().expect("test_gap findings");
    let summary: Vec<(&str, u64, Option<&str>, f64)> = findings
        .iter()
        .map(|row| {
            (
                row["path"].as_str().expect("path"),
                row["line"].as_u64().expect("line"),
                row.get("name").and_then(Value::as_str),
                row["untested_share"].as_f64().expect("untested_share"),
            )
        })
        .collect();

    assert_eq!(
        summary,
        vec![
            ("src/App/OrderService.cs", 43, Some("Calculate"), 0.5),
            ("src/App/OrderService.cs", 25, Some("TaxRate.set"), 1.0),
            ("src/App/OrderService.cs", 37, Some("Completed.remove"), 1.0),
            ("src/App/OrderService.cs", 64, None, 1.0),
            ("src/App/Unloaded.cs", 5, Some("DeadCode"), 1.0),
            ("src/App/OrderService.cs", 54, Some("ProcessAsync"), 0.5),
            ("src/App/Program.cs", 3, Some("<top-level>"), 0.5),
        ],
        "unexpected test_gap findings: {findings:#?}"
    );
}

#[test]
fn csharp_coverlet_cobertura_resolves_windows_posix_empty_and_multi_source_roots_end_to_end() {
    let repo = init_git_repo(&[
        (
            "Program.cs",
            "using System;\nvar rootArg = args.Length;\nvar doubled = rootArg * 2;\nConsole.WriteLine(doubled);\n",
        ),
        (
            "src/App/Program.cs",
            "using System;\nvar appArg = args.Length;\nvar tripled = appArg * 3;\nConsole.WriteLine(tripled);\n",
        ),
        (
            "src/App/OrderService.cs",
            "namespace App;\npublic class OrderService\n{\n    public int Run(int x)\n    {\n        return x + 1;\n    }\n}\n",
        ),
        (
            "src/Billing/BillingService.cs",
            "namespace Billing;\npublic class BillingService\n{\n    public int Charge(int x)\n    {\n        return x * 2;\n    }\n}\n",
        ),
    ]);

    let windows_repo_root = concat!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n",
        "<coverage version=\"1.9\">\n",
        "  <sources><source>C:\\repo\\</source></sources>\n",
        "  <packages><package name=\"All\"><classes>\n",
        "    <class name=\"RootProgram\" filename=\"Program.cs\"><lines><line number=\"2\" hits=\"1\" branch=\"False\" /></lines></class>\n",
        "    <class name=\"AppProgram\" filename=\"src\\App\\Program.cs\"><lines><line number=\"2\" hits=\"1\" branch=\"False\" /></lines></class>\n",
        "    <class name=\"OrderService\" filename=\"src\\App\\OrderService.cs\"><lines><line number=\"6\" hits=\"1\" branch=\"False\" /></lines></class>\n",
        "    <class name=\"BillingService\" filename=\"src\\Billing\\BillingService.cs\"><lines><line number=\"6\" hits=\"0\" branch=\"False\" /></lines></class>\n",
        "  </classes></package></packages>\n",
        "</coverage>\n",
    );

    let empty_source_windows_abs = concat!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n",
        "<coverage version=\"1.9\">\n",
        "  <sources><source></source></sources>\n",
        "  <packages><package name=\"All\"><classes>\n",
        "    <class name=\"RootProgram\" filename=\"C:\\repo\\Program.cs\"><lines><line number=\"2\" hits=\"1\" branch=\"False\" /></lines></class>\n",
        "    <class name=\"AppProgram\" filename=\"C:\\repo\\src\\App\\Program.cs\"><lines><line number=\"2\" hits=\"1\" branch=\"False\" /></lines></class>\n",
        "    <class name=\"OrderService\" filename=\"C:\\repo\\src\\App\\OrderService.cs\"><lines><line number=\"6\" hits=\"1\" branch=\"False\" /></lines></class>\n",
        "    <class name=\"BillingService\" filename=\"C:\\repo\\src\\Billing\\BillingService.cs\"><lines><line number=\"6\" hits=\"0\" branch=\"False\" /></lines></class>\n",
        "  </classes></package></packages>\n",
        "</coverage>\n",
    );

    let posix_root_mixed_abs = concat!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n",
        "<coverage version=\"1.9\">\n",
        "  <sources><source>/</source></sources>\n",
        "  <packages><package name=\"All\"><classes>\n",
        "    <class name=\"RootProgram\" filename=\"home/runner/work/repo/repo/Program.cs\"><lines><line number=\"2\" hits=\"1\" branch=\"False\" /></lines></class>\n",
        "    <class name=\"AppProgram\" filename=\"home/runner/work/repo/repo/src/App/Program.cs\"><lines><line number=\"2\" hits=\"1\" branch=\"False\" /></lines></class>\n",
        "    <class name=\"OrderService\" filename=\"home/runner/work/repo/repo/src/App/OrderService.cs\"><lines><line number=\"6\" hits=\"1\" branch=\"False\" /></lines></class>\n",
        "    <class name=\"BillingService\" filename=\"/home/runner/work/repo/repo/src/Billing/BillingService.cs\"><lines><line number=\"6\" hits=\"0\" branch=\"False\" /></lines></class>\n",
        "  </classes></package></packages>\n",
        "</coverage>\n",
    );

    let multi_source_drive_and_project = concat!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n",
        "<coverage version=\"1.9\">\n",
        "  <sources>\n",
        "    <source>C:\\</source>\n",
        "    <source>C:\\repo\\src\\App\\</source>\n",
        "  </sources>\n",
        "  <packages><package name=\"All\"><classes>\n",
        "    <class name=\"AppProgram\" filename=\"Program.cs\"><lines><line number=\"2\" hits=\"1\" branch=\"False\" /></lines></class>\n",
        "    <class name=\"RootProgram\" filename=\"Users\\dev\\repo\\Program.cs\"><lines><line number=\"2\" hits=\"0\" branch=\"False\" /></lines></class>\n",
        "    <class name=\"OrderService\" filename=\"Users\\dev\\repo\\src\\App\\OrderService.cs\"><lines><line number=\"6\" hits=\"1\" branch=\"False\" /></lines></class>\n",
        "    <class name=\"BillingService\" filename=\"Users\\dev\\repo\\src\\Billing\\BillingService.cs\"><lines><line number=\"6\" hits=\"1\" branch=\"False\" /></lines></class>\n",
        "  </classes></package></packages>\n",
        "</coverage>\n",
    );

    write_repo_files(
        repo.path(),
        &[
            ("reports/win-root.xml", windows_repo_root),
            ("reports/win-empty-source.xml", empty_source_windows_abs),
            ("reports/posix-root.xml", posix_root_mixed_abs),
            ("reports/multi-source.xml", multi_source_drive_and_project),
        ],
    );

    for report_path in [
        "reports/win-root.xml",
        "reports/win-empty-source.xml",
        "reports/posix-root.xml",
    ] {
        let report = run_codeint_json(repo.path(), &["check", "--coverage-report", report_path], 0);
        assert!(
            report.get("coverage_unmatched_note").is_none(),
            "unexpected unmatched paths for {report_path}: {report}"
        );
        let gap = &report["source_sets"]["production"]["test_gap"];
        assert_eq!(gap["measured_functions"], 4, "{report_path}: {gap}");
        let findings = gap["findings"].as_array().expect("findings");
        assert_eq!(findings.len(), 1, "{report_path}: {findings:?}");
        assert_eq!(findings[0]["path"], "src/Billing/BillingService.cs");
        assert_eq!(findings[0]["name"], "Charge");
        assert_eq!(findings[0]["untested_share"], 1.0);
    }

    let multi = run_codeint_json(
        repo.path(),
        &["check", "--coverage-report", "reports/multi-source.xml"],
        0,
    );
    assert!(
        multi.get("coverage_unmatched_note").is_none(),
        "unexpected unmatched paths for multi-source: {multi}"
    );
    let multi_gap = &multi["source_sets"]["production"]["test_gap"];
    assert_eq!(multi_gap["measured_functions"], 4, "{multi_gap}");
    let multi_findings = multi_gap["findings"].as_array().expect("multi findings");
    assert_eq!(multi_findings.len(), 1, "{multi_findings:?}");
    assert_eq!(multi_findings[0]["path"], "Program.cs");
    assert_eq!(multi_findings[0]["name"], "<top-level>");
    assert_eq!(multi_findings[0]["untested_share"], 1.0);
}
