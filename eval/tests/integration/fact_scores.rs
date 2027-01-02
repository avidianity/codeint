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

fn assert_results(run: &EvaluatedSources, exit_code: i32, facts: [&str; 3]) {
    assert_eq!(run.exit_code, Some(exit_code), "{}", run.stderr);
    assert_eq!(fact_results(run), facts);
}

fn assert_logged(run: &EvaluatedSources, line: &str) {
    assert!(run.stderr.contains(line), "{}", run.stderr);
}

fn calc_record() -> Value {
    json!({"path": "calc.py", "functions": [[1, 2, 0]], "imports": []})
}

fn evaluate_case(stated_decisions: u32, oracle_decisions: u32) -> EvaluatedSources {
    let case = json!({
        "language": "python",
        "name": "and inside if",
        "path": "both.py",
        "source": ["def g(a, b):", "    if a and b:", "        return 1"],
        "facts": {"functions": [[1, 3, stated_decisions]]}
    });
    let record =
        json!({"path": "0/both.py", "functions": [[1, 3, oracle_decisions]], "imports": []});
    evaluate(PYTHON_SOURCE, &[case], &[calc_record(), record])
}

fn evaluate_import_case(case_record: &Value) -> EvaluatedSources {
    let case = json!({
        "language": "python",
        "name": "one import",
        "path": "uses.py",
        "source": ["import os"],
        "facts": {"imports": ["os"]}
    });
    let repository_record = json!({"path": "calc.py", "functions": [[1, 2, 0]]});
    evaluate(
        PYTHON_SOURCE,
        &[case],
        &[repository_record, case_record.clone()],
    )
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

    assert_results(&run, 1, ["PASS", "PASS", "FAIL"]);
    assert_eq!(run.summary["result"], "FAIL");
    assert_row(
        &run,
        "| python | decision points | 100.00% (2/2) | 100.00% (2/2) | 2 | - | PASS |",
    );
    assert_row(
        &run,
        "| python | static imports | 50.00% (1/2) | 100.00% (1/1) | 2 | - | FAIL: below the bar in local/branching |",
    );
    assert_logged(
        &run,
        "FAIL python static imports: below the bar in local/branching",
    );
}

#[test]
fn a_failing_hand_written_case_fails_the_run_and_names_what_differs() {
    let run = evaluate_case(3, 3);

    assert_results(&run, 1, ["PASS", "FAIL", "not checked"]);
    assert_eq!(run.summary["repositories"][0]["result"], "PASS");
    assert_eq!(run.summary["result"], "FAIL");
    assert_row(
        &run,
        "| python | decision points | - | - | 0 | 0 of 1 pass | FAIL: case \"and inside if\": codeint reads 2 of 1-3, not 3 |",
    );
}

#[test]
fn a_hand_written_case_that_the_oracle_reads_differently_fails_the_run() {
    let run = evaluate_case(2, 1);

    assert_eq!(run.exit_code, Some(1), "{}", run.stderr);
    assert_row(
        &run,
        "| python | decision points | - | - | 0 | 0 of 1 pass | FAIL: case \"and inside if\": the Oracle reads 1 of 1-3, not 2 |",
    );
}

#[test]
fn a_fact_without_an_example_passes_only_through_its_hand_written_cases() {
    let unproven = evaluate(PYTHON_SOURCE, &[], &[calc_record()]);
    assert_results(&unproven, 0, ["PASS", "not checked", "not checked"]);
    assert_row(
        &unproven,
        "| python | decision points | - | - | 0 | - | not checked: no example in the pinned repositories or in a hand-written case |",
    );

    let proven = evaluate_case(2, 2);
    assert_results(&proven, 0, ["PASS", "PASS", "not checked"]);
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

    assert_results(&run, 0, ["PASS", "not checked", "not checked"]);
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

    assert_results(&run, 0, ["PASS", "PASS", "not checked"]);
    assert_row(
        &run,
        "| python | static imports | - | - | - | - | not checked: the Oracle does not send it |",
    );
    assert_logged(
        &run,
        "not checked python static imports: the Oracle does not send it",
    );
}

#[test]
fn a_fact_that_the_oracle_sends_for_a_case_but_not_for_the_repositories_fails() {
    let run =
        evaluate_import_case(&json!({"path": "0/uses.py", "functions": [], "imports": ["os"]}));

    assert_results(&run, 1, ["PASS", "not checked", "FAIL"]);
    assert_row(
        &run,
        "| python | static imports | - | - | - | 1 of 1 pass | FAIL: the Oracle sends it for some files only |",
    );
}

#[test]
fn a_case_that_the_oracle_does_not_answer_is_not_counted_as_passed() {
    let run = evaluate_import_case(&json!({"path": "0/uses.py", "functions": []}));

    assert_results(&run, 0, ["PASS", "not checked", "not checked"]);
    assert_row(
        &run,
        "| python | static imports | - | - | - | 0 of 1 pass | not checked: the Oracle does not send it |",
    );
}

#[test]
fn a_language_without_one_passing_fact_is_not_checked() {
    let source = LocalSource {
        name: "local/flat",
        language: "python",
        dialect: None,
        file: "flat.py",
        text: "x = 1\n",
    };
    let run = evaluate(
        source,
        &[],
        &[json!({"path": "flat.py", "functions": [], "imports": []})],
    );

    assert_results(&run, 0, ["not checked", "not checked", "not checked"]);
    assert_eq!(run.summary["languages"][0]["result"], "not checked");
}
