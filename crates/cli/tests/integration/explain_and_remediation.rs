use serde_json::{Value, json};

use crate::common::{
    codeint_command, eroded_ts, init_git_repo, mcp_payload, mcp_tool_call, send_mcp_requests,
};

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

    let json_output = codeint_command()
        .args(["check", "--format", "json"])
        .current_dir(repo.path())
        .output()
        .expect("run codeint check --format json");
    assert_eq!(json_output.status.code(), Some(1));

    let report: Value =
        serde_json::from_slice(&json_output.stdout).expect("parse check JSON report");

    let erosion_finding = &report["source_sets"]["production"]["erosion"]["findings"][0];
    let erosion_actions = erosion_finding["actions"]
        .as_array()
        .expect("erosion finding actions array");
    assert!(
        erosion_actions
            .iter()
            .any(|action| action == "extract-function"),
        "expected extract-function in erosion actions, got {erosion_actions:?}"
    );
    assert_eq!(erosion_finding["auto_fixable"], false);

    let cycle_finding = &report["source_sets"]["production"]["import_cycles"]["findings"][0];
    let cycle_actions = cycle_finding["actions"]
        .as_array()
        .expect("import cycle finding actions array");
    assert!(
        cycle_actions
            .iter()
            .any(|action| action == "break-import-cycle"),
        "expected break-import-cycle in import_cycles actions, got {cycle_actions:?}"
    );
    assert_eq!(cycle_finding["auto_fixable"], false);

    let unused_dep_finding = &report["dependencies"]["unused_dependencies"]["findings"][0];
    let unused_dep_actions = unused_dep_finding["actions"]
        .as_array()
        .expect("unused dependency finding actions array");
    assert!(
        unused_dep_actions
            .iter()
            .any(|action| action == "remove-dependency"),
        "expected remove-dependency in unused_dependencies actions, got {unused_dep_actions:?}"
    );
    assert_eq!(unused_dep_finding["auto_fixable"], true);

    let next_steps = report["next_steps"]
        .as_array()
        .expect("report next_steps array");
    let step_strings: Vec<&str> = next_steps.iter().filter_map(Value::as_str).collect();
    assert!(
        step_strings
            .iter()
            .any(|step| step.contains("codeint trace")),
        "expected codeint trace in next_steps, got {step_strings:?}"
    );
    assert!(
        step_strings.contains(&"codeint baseline update"),
        "expected codeint baseline update in next_steps, got {step_strings:?}"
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
    assert!(toon_text.contains("actions"));
    assert!(toon_text.contains("auto_fixable"));
    assert!(toon_text.contains("extract-function"));
    assert!(toon_text.contains("remove-dependency"));
    assert!(toon_text.contains("next_steps"));
    assert!(toon_text.contains("codeint baseline update"));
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
    assert!(text.contains("Erosion"));
    assert!(text.contains("10"));
    assert!(text.contains("extract-function"));
    assert!(text.contains("Fix steps:"));

    let dep_out = codeint_command()
        .args(["explain", "unused_dependencies", "--format", "json"])
        .output()
        .expect("run codeint explain unused_dependencies --format json");
    assert_eq!(dep_out.status.code(), Some(0));
    let dep_json: Value = serde_json::from_slice(&dep_out.stdout).expect("valid JSON");
    assert_eq!(dep_json["topic"], "unused_dependencies");
    assert_eq!(dep_json["kind"], "metric");
    assert_eq!(dep_json["auto_fixable"], true);
    assert!(
        dep_json["actions"]
            .as_array()
            .expect("actions")
            .iter()
            .any(|action| action == "remove-dependency")
    );
    assert!(
        !dep_json["fix_steps"]
            .as_array()
            .expect("fix_steps")
            .is_empty()
    );

    let boundary_out = codeint_command()
        .args(["explain", "zone_rule", "--format", "json"])
        .output()
        .expect("run codeint explain zone_rule --format json");
    assert_eq!(boundary_out.status.code(), Some(0));
    let boundary_json: Value = serde_json::from_slice(&boundary_out.stdout).expect("valid JSON");
    assert_eq!(boundary_json["kind"], "boundary_rule");
    assert!(
        boundary_json["actions"]
            .as_array()
            .expect("actions")
            .iter()
            .any(|action| action == "remove-disallowed-import")
    );

    let hazard_out = codeint_command()
        .args(["explain", "select-star", "--format", "json"])
        .output()
        .expect("run codeint explain select-star --format json");
    assert_eq!(hazard_out.status.code(), Some(0));
    let hazard_json: Value = serde_json::from_slice(&hazard_out.stdout).expect("valid JSON");
    assert_eq!(hazard_json["kind"], "hazard_rule");
    assert!(
        hazard_json["languages"]
            .as_array()
            .expect("languages")
            .iter()
            .any(|lang| lang == "sql")
    );

    let toon_out = codeint_command()
        .args(["explain", "file_size", "--format", "toon"])
        .output()
        .expect("run codeint explain file_size --format toon");
    assert_eq!(toon_out.status.code(), Some(0));
    let toon = String::from_utf8(toon_out.stdout).expect("valid UTF-8");
    assert!(toon.contains("file_size"));
    assert!(toon.contains("split-file"));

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
    assert!(
        payload["actions"]
            .as_array()
            .expect("actions")
            .iter()
            .any(|action| action == "split-file")
    );

    assert_eq!(responses[2]["result"]["isError"], false);
    let json_text = responses[2]["result"]["content"][0]["text"]
        .as_str()
        .expect("json text");
    let json_payload: Value = serde_json::from_str(json_text).expect("valid JSON MCP payload");
    assert_eq!(json_payload["topic"], "file_size");
    assert!(
        json_payload["actions"]
            .as_array()
            .expect("actions")
            .iter()
            .any(|action| action == "split-file")
    );

    assert_eq!(responses[3]["result"]["isError"], true);
}
