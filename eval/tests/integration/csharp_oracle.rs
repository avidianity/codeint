use std::path::Path;

#[test]
fn csharp_oracle_project_pins_roslyn_package_and_enables_major_roll_forward() {
    let manifest_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("oracles/csharp/Oracle.csproj");
    let csproj = std::fs::read_to_string(&manifest_path).expect("read Oracle.csproj");
    for required in [
        "<TargetFramework>net8.0</TargetFramework>",
        "<RollForward>Major</RollForward>",
        "Include=\"Microsoft.CodeAnalysis.CSharp\" Version=\"[5.12.0]\"",
    ] {
        assert!(
            csproj.contains(required),
            "missing {required} in Oracle.csproj:\n{csproj}"
        );
    }
}

#[cfg(unix)]
mod offline_contract {
    use crate::oracle_fixture::unix::{ExpectedRecall, OracleEvalFixture};

    const APP_CS: &str = concat!(
        "global using System;\n",
        "using static System.Math;\n",
        "using Map = System.Collections.Generic.Dictionary<string, int>;\n",
        "\n",
        "namespace Demo;\n",
        "\n",
        "public class Calculator\n",
        "{\n",
        "    public int Scale { get; set; }\n",
        "\n",
        "    public int Double => Scale > 0 ? Scale * 2 : 0;\n",
        "\n",
        "    public int Compute(int x, bool extra)\n",
        "    {\n",
        "        if (x > 0 && extra)\n",
        "        {\n",
        "            return Max(x, Scale);\n",
        "        }\n",
        "        return 0;\n",
        "    }\n",
        "}\n",
    );

    const BROKEN_CS: &str = "public class Broken { void F( {\n";

    #[test]
    fn csharp_evaluation_with_stub_oracle_scores_exact_recall_and_precision_offline() {
        let fixture = OracleEvalFixture::new(
            "csharp",
            &[("src/App.cs", APP_CS), ("src/Broken.cs", BROKEN_CS)],
        );
        fixture.assert_stub_oracle_outcome(
            concat!(
                "#!/bin/sh\n",
                "test -f \"$1\" || exit 2\n",
                "printf '{\"path\":\"src/App.cs\",\"functions\":[[11,11,1],[13,20,2]],\"imports\":[\"System\",\"System.Collections.Generic.Dictionary\",\"System.Math\"]}\\n'\n",
                "printf '{\"path\":\"src/Broken.cs\",\"error\":\"unexpected end of file\"}\\n'\n",
            ),
            &ExpectedRecall {
                exit_code: 0,
                passed: true,
                files_compared: Some(1),
                functions: [2, 2, 2],
                decision_points: [3, 3, 3],
                imports: [3, 3, 3],
                oracle_unparsable: &["src/Broken.cs"],
                unexpected_unparsable: &[],
            },
        );
    }

    #[test]
    fn csharp_evaluation_with_stub_oracle_fails_when_recall_or_precision_is_below_bar_offline() {
        let fixture = OracleEvalFixture::new("csharp", &[("src/App.cs", APP_CS)]);
        fixture.assert_stub_oracle_outcome(
            concat!(
                "#!/bin/sh\n",
                "printf '{\"path\":\"src/App.cs\",\"functions\":[[11,11,1],[13,20,2],[18,19,1]],\"imports\":[\"System\",\"System.Collections.Generic.Dictionary\",\"System.Math\",\"Missing.Ns\"]}\\n'\n",
            ),
            &ExpectedRecall {
                exit_code: 1,
                passed: false,
                files_compared: None,
                functions: [2, 3, 2],
                decision_points: [3, 4, 3],
                imports: [3, 4, 3],
                oracle_unparsable: &[],
                unexpected_unparsable: &[],
            },
        );
    }

    #[test]
    fn csharp_evaluation_with_missing_dotnet_skips_leniently_and_fails_with_require_oracles_offline()
     {
        let fixture = OracleEvalFixture::new("csharp", &[("src/App.cs", APP_CS)]);
        fixture.assert_missing_runtime_behavior("dotnet 8.0+");
    }
}
