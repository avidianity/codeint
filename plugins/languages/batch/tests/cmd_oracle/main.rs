#![forbid(unsafe_code)]

mod cases;
mod harness;
mod windows_runner;

use std::collections::BTreeSet;

use harness::{
    BatchCmdCase, CmdExpectation, CmdOutcome, CodeintFact, ExpectedDifference, Probe,
    evaluate_case, verify_codeint_snapshot,
};
use windows_runner::TempCaseDir;

fn ok_outcome(stdout: &str) -> CmdOutcome {
    CmdOutcome {
        exit_code: Some(0),
        stdout: stdout.to_owned(),
        stderr: String::new(),
    }
}

fn decision_case(
    id: &'static str,
    script: &str,
    marker: &'static str,
    diff: Option<(u32, u32, &'static str)>,
) -> BatchCmdCase {
    BatchCmdCase {
        id,
        script: script.to_owned(),
        expected_cmd: CmdExpectation::Markers {
            markers: vec![marker],
        },
        probe: Probe::Branch,
        expected_difference: diff.map(|(ticket, codeint_decisions, note)| ExpectedDifference {
            ticket,
            codeint_actual: CodeintFact::DecisionPoints(codeint_decisions),
            note,
        }),
    }
}

fn assert_error_parts(err: &str, needles: &[&str]) {
    for needle in needles {
        assert!(err.contains(needle), "missing {needle:?} in:\n{err}");
    }
}

#[test]
fn a_help_marker_alone_does_not_prove_help_ran() {
    for command in ["IF", "FOR", "REM"] {
        let case = cases::all_cases()
            .into_iter()
            .find(|case| matches!(case.probe, Probe::Help(name) if name == command))
            .unwrap();
        let output = format!("MARKER:{command}_HELP_AND\r\n");
        assert_error_parts(
            &evaluate_case(&case, &ok_outcome(&output)).unwrap_err(),
            &["help"],
        );
        assert_eq!(
            evaluate_case(&case, &ok_outcome(&format!("{command} syntax\r\n{output}"))),
            Ok(())
        );
    }
}

#[test]
fn a_missing_call_marker_cannot_count_as_a_call() {
    let mut case = cases::all_cases()
        .into_iter()
        .find(|case| case.id == "baseline_call_subroutine")
        .unwrap();
    case.expected_cmd = CmdExpectation::Markers {
        markers: vec!["MARKER:DONE"],
    };
    assert_error_parts(
        &evaluate_case(&case, &ok_outcome("MARKER:DONE")).unwrap_err(),
        &["unlisted difference"],
    );
}

#[test]
fn matching_and_expected_difference_ratchet_work() {
    let matching = decision_case(
        "matching_if",
        "@echo off\r\nif 1==1 echo MARKER:IF_TRUE\r\n",
        "MARKER:IF_TRUE",
        None,
    );
    assert_eq!(
        evaluate_case(&matching, &ok_outcome("MARKER:IF_TRUE\r\n")),
        Ok(())
    );

    let unlisted = decision_case(
        "unlisted_diff",
        "@echo off\r\n,;= if 1==1 echo MARKER:YES\r\n",
        "MARKER:YES",
        None,
    );
    let err = evaluate_case(&unlisted, &ok_outcome("MARKER:YES\r\n")).unwrap_err();
    assert_error_parts(
        &err,
        &[
            "unlisted_diff",
            ",;= if 1==1 echo MARKER:YES",
            "DecisionPoints(1)",
            "DecisionPoints(0)",
        ],
    );

    let known = decision_case(
        "known_mistake",
        "@echo off\r\n,;= if 1==1 echo MARKER:YES\r\n",
        "MARKER:YES",
        Some((1002, 0, "leading delimiters before if")),
    );
    assert_eq!(evaluate_case(&known, &ok_outcome("MARKER:YES\r\n")), Ok(()));

    let stale = decision_case(
        "stale_expected_diff",
        "@echo off\r\nif 1==1 echo MARKER:YES\r\n",
        "MARKER:YES",
        Some((1002, 0, "fixed mistake")),
    );
    let err = evaluate_case(&stale, &ok_outcome("MARKER:YES\r\n")).unwrap_err();
    assert_error_parts(&err, &["stale_expected_diff", "now matches", "#1002"]);
}

#[test]
fn wrong_cmd_expectation_and_parse_rejection_report_input_expected_and_actual() {
    let mismatch = decision_case(
        "cmd_mismatch",
        "@echo off\r\nif 1==1 echo MARKER:ACTUAL\r\n",
        "MARKER:EXPECTED",
        None,
    );
    let err = evaluate_case(&mismatch, &ok_outcome("MARKER:ACTUAL\r\n")).unwrap_err();
    assert_error_parts(
        &err,
        &[
            "cmd_mismatch",
            "if 1==1 echo MARKER:ACTUAL",
            "MARKER:EXPECTED",
            "MARKER:ACTUAL",
        ],
    );

    let rejected_case = BatchCmdCase {
        id: "syntax_error",
        script:
            "@echo off\r\nfor /f tokens^=1^,2 delims^=, %%a in (\"x,y\") do echo MARKER:%%a\r\n"
                .to_owned(),
        expected_cmd: CmdExpectation::ParseRejected {
            forbidden_markers: vec!["MARKER:x"],
        },
        probe: Probe::Rejected,
        expected_difference: None,
    };
    let rejected = CmdOutcome {
        exit_code: Some(1),
        stdout: String::new(),
        stderr: "delims=, was unexpected at this time.\r\n".to_owned(),
    };
    assert_eq!(evaluate_case(&rejected_case, &rejected), Ok(()));

    let accepted_err = evaluate_case(&rejected_case, &ok_outcome("MARKER:x\r\n")).unwrap_err();
    assert_error_parts(&accepted_err, &["syntax_error", "MARKER:x"]);
}

#[test]
fn subroutine_fact_shapes_observe_called_line_and_decisions() {
    let script = "@echo off\r\ncall :sub\r\ngoto :eof\r\n:sub\r\nif 1==1 echo MARKER:CALLED\r\ngoto :eof\r\n";
    for probe in [Probe::Call, Probe::SubroutineBranch(":sub")] {
        let case = BatchCmdCase {
            id: "sub_shape",
            script: script.to_owned(),
            expected_cmd: CmdExpectation::Markers {
                markers: vec!["MARKER:CALLED"],
            },
            probe,
            expected_difference: None,
        };
        assert_eq!(
            evaluate_case(&case, &ok_outcome("MARKER:CALLED\r\n")),
            Ok(())
        );
    }
    let mut duplicate = cases::all_cases()
        .into_iter()
        .find(|case| matches!(case.probe, Probe::DuplicateLabel { .. }))
        .unwrap();
    assert_eq!(
        evaluate_case(&duplicate, &ok_outcome("MARKER:SECOND")),
        Ok(())
    );
    duplicate.expected_cmd = CmdExpectation::Markers {
        markers: vec!["MARKER:FIRST"],
    };
    assert_error_parts(
        &evaluate_case(&duplicate, &ok_outcome("MARKER:FIRST")).unwrap_err(),
        &["now matches", "Some(3)"],
    );
}

#[test]
fn catalog_entries_have_unique_ids_and_codeint_matches_recorded_snapshot() {
    let cases = cases::all_cases();
    assert!(!cases.is_empty());

    let mut seen_ids = BTreeSet::new();
    let mut failures = Vec::new();
    for case in &cases {
        assert!(
            seen_ids.insert(case.id),
            "duplicate cmd_oracle case id `{}`",
            case.id
        );
        if let Err(err) = verify_codeint_snapshot(case) {
            failures.push(err);
        }
    }
    assert!(
        failures.is_empty(),
        "codeint snapshot mismatches ({}):\n\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}

#[test]
fn lf_512_boundary_case_places_label_across_byte_512_with_lf_only() {
    let cases = cases::all_cases();
    let case = cases
        .iter()
        .find(|case| case.id == "conflict_lf_label_spanning_512_byte_boundary")
        .expect("512-byte LF case present");
    assert!(!case.script.contains('\r'));
    let (_, tail) = case.script.split_once("call :target\n").unwrap();
    assert_eq!(tail.find("\n:target"), Some(509));
    let mut unlisted = case.clone();
    unlisted.expected_difference = None;
    let err = evaluate_case(&unlisted, &ok_outcome("MARKER:DONE\n")).unwrap_err();
    assert_error_parts(&err, &["unlisted difference", "called: true"]);
}

#[test]
fn rejected_scripts_still_report_lowering_errors() {
    let mut case = cases::all_cases()
        .into_iter()
        .find(|case| matches!(case.expected_cmd, CmdExpectation::ParseRejected { .. }))
        .unwrap();
    case.script = "if 1==1 (\n".to_owned();
    assert_error_parts(
        &verify_codeint_snapshot(&case).unwrap_err(),
        &["failed to lower"],
    );
}

#[test]
fn cleanup_failure_names_the_directory() {
    let owner = TempCaseDir::create("missing").unwrap();
    let path = owner.path().to_owned();
    std::fs::remove_dir(&path).unwrap();
    let failure = std::panic::catch_unwind(|| drop(owner)).unwrap_err();
    assert!(
        failure
            .downcast_ref::<String>()
            .unwrap()
            .contains(&path.display().to_string())
    );
}

#[test]
fn a_collision_never_takes_ownership_of_an_existing_directory() {
    let owner = TempCaseDir::create("owner").unwrap();
    let script = owner.write_script("owner", "original").unwrap();
    assert!(TempCaseDir::create_at("collision", owner.path().to_owned()).is_err());
    assert_eq!(std::fs::read_to_string(script).unwrap(), "original");
}

#[test]
fn temp_case_dir_preserves_exact_script_bytes_and_cleans_up_on_drop() {
    let payload = "@echo off\r\n\t\x0bif 1==1 echo MARKER:OK\r\n";
    let dir_path = {
        let dir = TempCaseDir::create("bytes_check").expect("create temp dir");
        let script_path = dir
            .write_script("bytes_check", payload)
            .expect("write script");
        assert_eq!(
            std::fs::read(&script_path).expect("read script bytes"),
            payload.as_bytes()
        );
        dir.path().to_path_buf()
    };
    assert!(!dir_path.exists());
}

#[cfg(windows)]
#[test]
fn real_cmd_exe_matches_every_case_and_enforces_expected_differences() {
    let mut failures = Vec::new();
    for case in cases::all_cases() {
        match windows_runner::run_case(&case) {
            Ok(outcome) => {
                if let Err(err) = evaluate_case(&case, &outcome) {
                    failures.push(err);
                }
            }
            Err(err) => failures.push(err),
        }
    }
    assert!(
        failures.is_empty(),
        "real cmd.exe failures ({}):\n\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}
