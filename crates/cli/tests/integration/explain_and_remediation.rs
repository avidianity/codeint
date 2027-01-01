use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use crate::common::{
    codeint_command, eroded_ts, init_git_repo, mcp_payload, mcp_tool_call, send_mcp_requests,
};

fn check_json(repo_path: &Path) -> Value {
    let output = codeint_command()
        .args(["check", "--format", "json"])
        .current_dir(repo_path)
        .output()
        .expect("run codeint check --format json");
    assert_eq!(output.status.code(), Some(1));
    serde_json::from_slice(&output.stdout).expect("parse check JSON report")
}

fn explain_json(topic: &str) -> Value {
    let output = codeint_command()
        .args(["explain", topic, "--format", "json"])
        .output()
        .expect("run codeint explain --format json");
    assert_eq!(output.status.code(), Some(0));
    serde_json::from_slice(&output.stdout).expect("valid JSON")
}

fn assert_string_array_contains(value: &Value, field: &str, expected: &str) {
    let items = value[field].as_array().expect("expected array field");
    assert!(
        items.iter().any(|item| item == expected),
        "expected {expected:?} in {field}, got {items:?}"
    );
}

#[test]
fn json_and_toon_findings_include_actions_auto_fixable_and_report_next_steps() {
    let repo = init_git_repo(&[
        (
            "codeint.json",
            r#"{"budgets":{"production":{"erosion":0.0}}}"#,
        ),
        (
            "package.json",
            r#"{"name":"sample","dependencies":{"left-pad":"^1.0.0"}}"#,
        ),
        (
            "a.ts",
            "import { b } from './b';\nexport const a = b + 1;\n",
        ),
        (
            "b.ts",
            "import { a } from './a';\nexport const b = a + 1;\n",
        ),
        ("eroded.ts", &eroded_ts("complexWork", 12)),
    ]);

    let report = check_json(repo.path());

    let erosion_finding = &report["source_sets"]["production"]["erosion"]["findings"][0];
    assert_string_array_contains(erosion_finding, "actions", "extract-function");
    assert_eq!(erosion_finding["auto_fixable"], false);

    let cycle_finding = &report["source_sets"]["production"]["import_cycles"]["findings"][0];
    assert_string_array_contains(cycle_finding, "actions", "break-import-cycle");
    assert_eq!(cycle_finding["auto_fixable"], false);

    let unused_dep_finding = &report["dependencies"]["unused_dependencies"]["findings"][0];
    assert_string_array_contains(unused_dep_finding, "actions", "remove-dependency");
    assert_eq!(unused_dep_finding["auto_fixable"], true);

    let step_strings: Vec<&str> = report["next_steps"]
        .as_array()
        .expect("report next_steps array")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(
        step_strings
            .iter()
            .any(|step| step.contains("codeint trace")),
        "expected codeint trace in next_steps, got {step_strings:?}"
    );
    assert!(
        !step_strings.contains(&"codeint baseline update"),
        "did not expect codeint baseline update without baseline file, got {step_strings:?}"
    );
    assert!(
        step_strings.contains(&"codeint explain erosion"),
        "expected codeint explain erosion in next_steps, got {step_strings:?}"
    );

    let toon_output = codeint_command()
        .args(["check", "--format", "toon"])
        .current_dir(repo.path())
        .output()
        .expect("run codeint check --format toon");
    assert_eq!(toon_output.status.code(), Some(1));
    let toon_text = String::from_utf8(toon_output.stdout).expect("valid UTF-8 TOON");
    for needle in [
        "actions",
        "auto_fixable",
        "extract-function",
        "remove-dependency",
        "next_steps",
        "codeint explain erosion",
    ] {
        assert!(
            toon_text.contains(needle),
            "expected {needle:?} in TOON output"
        );
    }

    let baseline_init = codeint_command()
        .args(["baseline", "update"])
        .current_dir(repo.path())
        .output()
        .expect("run codeint baseline update");
    assert_eq!(baseline_init.status.code(), Some(0));

    fs::write(
        repo.path().join("eroded_extra.ts"),
        eroded_ts("extraComplexWork", 12),
    )
    .expect("write extra eroded file");

    let with_baseline_report = check_json(repo.path());
    assert_string_array_contains(
        &with_baseline_report,
        "next_steps",
        "codeint baseline update",
    );
}

#[test]
fn explain_cli_prints_metric_and_rule_details_in_text_json_and_toon() {
    let text_out = codeint_command()
        .args(["explain", "erosion"])
        .output()
        .expect("run codeint explain erosion");
    assert_eq!(
        text_out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&text_out.stderr)
    );
    let text = String::from_utf8(text_out.stdout).expect("valid UTF-8");
    for needle in ["Erosion", "10", "extract-function", "Fix steps:"] {
        assert!(text.contains(needle), "expected {needle:?} in explain text");
    }

    let dep_json = explain_json("unused_dependencies");
    assert_eq!(dep_json["topic"], "unused_dependencies");
    assert_eq!(dep_json["kind"], "metric");
    assert_eq!(dep_json["auto_fixable"], true);
    assert_string_array_contains(&dep_json, "actions", "remove-dependency");
    assert!(
        !dep_json["fix_steps"]
            .as_array()
            .expect("fix_steps")
            .is_empty()
    );

    let boundary_json = explain_json("zone_rule");
    assert_eq!(boundary_json["kind"], "boundary_rule");
    assert_string_array_contains(&boundary_json, "actions", "remove-disallowed-import");

    let hazard_json = explain_json("select-star");
    assert_eq!(hazard_json["kind"], "hazard_rule");
    assert_string_array_contains(&hazard_json, "languages", "sql");

    let batch_hazard_json = explain_json("missing-setlocal");
    assert_eq!(batch_hazard_json["kind"], "hazard_rule");
    assert_string_array_contains(&batch_hazard_json, "languages", "batch");

    let ps_hazard_json = explain_json("invoke-expression");
    assert_eq!(ps_hazard_json["kind"], "hazard_rule");
    assert_string_array_contains(&ps_hazard_json, "languages", "powershell");

    let toon_out = codeint_command()
        .args(["explain", "file_size", "--format", "toon"])
        .output()
        .expect("run codeint explain file_size --format toon");
    assert_eq!(toon_out.status.code(), Some(0));
    let toon = String::from_utf8(toon_out.stdout).expect("valid UTF-8");
    assert!(toon.contains("file_size") && toon.contains("split-file"));

    let unknown_out = codeint_command()
        .args(["explain", "unknown_topic_xyz"])
        .output()
        .expect("run codeint explain unknown_topic_xyz");
    assert_eq!(unknown_out.status.code(), Some(2));
    let stderr = String::from_utf8(unknown_out.stderr).expect("valid UTF-8");
    assert!(stderr.contains("unknown_topic_xyz"));
}

#[test]
fn mcp_explain_tool_returns_structured_guidance_and_errors_on_unknown_topic() {
    let repo = init_git_repo(&[("app.ts", "export const ok = 1;\n")]);
    let responses = send_mcp_requests(
        repo.path(),
        &[
            json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}),
            mcp_tool_call(2, "explain", json!({"topic": "file_size"})),
            mcp_tool_call(
                3,
                "explain",
                json!({"topic": "file_size", "format": "json"}),
            ),
            mcp_tool_call(4, "explain", json!({"topic": "nonexistent_rule_abc"})),
        ],
    );
    assert_eq!(responses.len(), 4);
    let tools = responses[0]["result"]["tools"].as_array().expect("tools");
    assert!(tools.iter().any(|tool| tool["name"] == "explain"));

    assert_eq!(responses[1]["result"]["isError"], false);
    let payload = mcp_payload(&responses[1]);
    assert_eq!(payload["topic"], "file_size");
    assert_string_array_contains(&payload, "actions", "split-file");

    assert_eq!(responses[2]["result"]["isError"], false);
    let json_text = responses[2]["result"]["content"][0]["text"]
        .as_str()
        .expect("json text");
    let json_payload: Value = serde_json::from_str(json_text).expect("valid JSON MCP payload");
    assert_eq!(json_payload["topic"], "file_size");
    assert_string_array_contains(&json_payload, "actions", "split-file");

    assert_eq!(responses[3]["result"]["isError"], true);
}
