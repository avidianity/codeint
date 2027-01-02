#![cfg(unix)]

use std::path::Path;

use serde_json::{Value, json};
use tempfile::TempDir;

use crate::runner_options::{
    EvaluatedSources, LocalSource, MEASURED_REPORT, PYTHON_SOURCE, SQL_SOURCE,
    evaluate_sources_and_cases, make_executable,
};

const BRANCHING_PYTHON: LocalSource = LocalSource {
    name: "local/branching",
    language: "python",
    dialect: None,
    file: "branch.py",
    text: "import os\n\n\ndef f(a, b):\n    if a and b:\n        return os.sep\n    return 1\n",
};

fn write_oracle(folder: &Path, records: &[Value]) -> String {
    let lines: Vec<String> = records.iter().map(Value::to_string).collect();
    let answers = folder.join("answers.jsonl");
    std::fs::write(&answers, lines.join("\n") + "\n").expect("write oracle answers");
    let program = folder.join("oracle.sh");
    std::fs::write(
        &program,
        format!(
            "#!/bin/sh\ntr '\\0' '\\n' < \"$1\" | while IFS= read -r path; do\n  grep -F \"\\\"path\\\":\\\"$path\\\"\" '{}' || exit 1\ndone\n",
            answers.display()
        ),
    )
    .expect("write oracle program");
    make_executable(&program);
    program.display().to_string()
}

fn evaluate(source: LocalSource, cases: &[Value], oracle_records: &[Value]) -> EvaluatedSources {
    let folder = TempDir::new().expect("oracle folder");
    let oracle = format!(
        "{}={}",
        source.language,
        write_oracle(folder.path(), oracle_records)
    );
    evaluate_sources_and_cases(
        &[source],
        cases,
        MEASURED_REPORT,
        &["--require-oracles", "--oracle", &oracle],
    )
}

fn fact_results(run: &EvaluatedSources) -> [&str; 3] {
    ["functions", "decision_points", "imports"].map(|fact| {
        run.summary["languages"][0]["facts"][fact]["result"]
            .as_str()
            .unwrap_or("missing")
    })
}

fn assert_row(run: &EvaluatedSources, row: &str) {
    assert!(
        run.markdown.lines().any(|line| line == row),
        "missing {row}\n{}",
        run.markdown
    );
}

fn and_case(facts: Value) -> Value {
    json!({
        "language": "python",
        "name": "and inside if",
        "path": "both.py",
        "source": ["def g(a, b):", "    if a and b:", "        return 1"],
        "facts": facts
    })
}

#[test]
fn one_fact_below_the_bar_fails_the_run_while_the_other_facts_pass() {
    let run = evaluate(
        BRANCHING_PYTHON,
        &[],
        &[json!({
            "path": "branch.py",
            "functions": [[4, 7, 2]],
            "imports": ["os", "sys"]
        })],
    );

    assert_eq!(run.exit_code, Some(1), "{}", run.stderr);
    assert_eq!(fact_results(&run), ["PASS", "PASS", "FAIL"]);
    assert_eq!(run.summary["result"], "FAIL");
    assert_row(
        &run,
        "| python | decision points | 100.00% (2/2) | 100.00% (2/2) | 2 | - | PASS |",
    );
    assert_row(
        &run,
        "| python | static imports | 50.00% (1/2) | 100.00% (1/1) | 2 | - | FAIL: below the bar in local/branching |",
    );
    assert!(
        run.stderr
            .contains("FAIL python static imports: below the bar in local/branching"),
        "{}",
        run.stderr
    );
}

#[test]
fn a_failing_hand_written_case_fails_the_run_and_names_what_differs() {
    let run = evaluate(
        PYTHON_SOURCE,
        &[and_case(json!({"functions": [[1, 3, 3]]}))],
        &[
            json!({"path": "calc.py", "functions": [[1, 2, 0]], "imports": []}),
            json!({"path": "0/both.py", "functions": [[1, 3, 3]], "imports": []}),
        ],
    );

    assert_eq!(run.exit_code, Some(1), "{}", run.stderr);
    assert_eq!(fact_results(&run), ["PASS", "FAIL", "not checked"]);
    assert_eq!(run.summary["repositories"][0]["result"], "PASS");
    assert_eq!(run.summary["result"], "FAIL");
    assert_row(
        &run,
        "| python | decision points | - | - | 0 | 0 of 1 pass | FAIL: case \"and inside if\": codeint reads 2 of 1-3, not 3 |",
    );
}

#[test]
fn a_hand_written_case_that_the_oracle_reads_differently_fails_the_run() {
    let run = evaluate(
        PYTHON_SOURCE,
        &[and_case(json!({"functions": [[1, 3, 2]]}))],
        &[
            json!({"path": "calc.py", "functions": [[1, 2, 0]], "imports": []}),
            json!({"path": "0/both.py", "functions": [[1, 3, 1]], "imports": []}),
        ],
    );

    assert_eq!(run.exit_code, Some(1), "{}", run.stderr);
    assert_row(
        &run,
        "| python | decision points | - | - | 0 | 0 of 1 pass | FAIL: case \"and inside if\": the Oracle reads 1 of 1-3, not 2 |",
    );
}

#[test]
fn a_fact_without_an_example_passes_only_through_its_hand_written_cases() {
    let oracle = [
        json!({"path": "calc.py", "functions": [[1, 2, 0]], "imports": []}),
        json!({"path": "0/both.py", "functions": [[1, 3, 2]], "imports": []}),
    ];

    let unproven = evaluate(PYTHON_SOURCE, &[], &oracle);
    assert_eq!(unproven.exit_code, Some(0), "{}", unproven.stderr);
    assert_eq!(
        fact_results(&unproven),
        ["PASS", "not checked", "not checked"]
    );
    assert_row(
        &unproven,
        "| python | decision points | - | - | 0 | - | not checked: no example in the pinned repositories or in a hand-written case |",
    );

    let proven = evaluate(
        PYTHON_SOURCE,
        &[and_case(json!({"functions": [[1, 3, 2]]}))],
        &oracle,
    );
    assert_eq!(proven.exit_code, Some(0), "{}", proven.stderr);
    assert_eq!(fact_results(&proven), ["PASS", "PASS", "not checked"]);
    assert_row(
        &proven,
        "| python | decision points | - | - | 0 | 1 of 1 pass | PASS |",
    );
}

#[test]
fn a_fact_that_the_language_plugin_does_not_report_is_not_checked() {
    let run = evaluate(
        SQL_SOURCE,
        &[],
        &[json!({"path": "report.sql", "functions": [[1, 1, 0]], "imports": ["other"]})],
    );

    assert_eq!(run.exit_code, Some(0), "{}", run.stderr);
    assert_eq!(fact_results(&run), ["PASS", "not checked", "not checked"]);
    assert_row(
        &run,
        "| sql | static imports | - | - | - | - | not checked: the Language plugin does not report it |",
    );
}

#[test]
fn a_fact_that_the_oracle_does_not_send_is_not_checked_and_does_not_stop_the_run() {
    let run = evaluate(
        BRANCHING_PYTHON,
        &[],
        &[json!({"path": "branch.py", "functions": [[4, 7, 2]]})],
    );

    assert_eq!(run.exit_code, Some(0), "{}", run.stderr);
    assert_eq!(fact_results(&run), ["PASS", "PASS", "not checked"]);
    assert_row(
        &run,
        "| python | static imports | - | - | - | - | not checked: the Oracle does not send it |",
    );
    assert!(
        run.stderr
            .contains("not checked python static imports: the Oracle does not send it"),
        "{}",
        run.stderr
    );
}
