use codeint_lang_batch::Batch;
use codeint_model::language::Function;
use codeint_model::{FileModel, LanguagePlugin, RepoPath};

const MARKER_PREFIX: &str = "MARKER:";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CmdOutcome {
    pub(crate) exit_code: Option<i32>,
    pub(crate) stdout: String,
    pub(crate) stderr: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CmdExpectation {
    Markers {
        markers: Vec<&'static str>,
        require_success: bool,
    },
    ParseRejected {
        forbidden_markers: Vec<&'static str>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CodeintFact {
    DecisionPoints(u32),
    SubroutineCalled {
        called: bool,
    },
    SubroutineAtLine {
        name_lower: &'static str,
        line: Option<u32>,
    },
    SubroutineDecisions {
        name_lower: &'static str,
        decision_points: u32,
    },
    LowersWithoutPanic,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ExpectedDifference {
    pub(crate) ticket: u32,
    pub(crate) codeint_actual: CodeintFact,
    pub(crate) note: &'static str,
}

#[derive(Clone, Debug)]
pub(crate) struct BatchCmdCase {
    pub(crate) id: &'static str,
    pub(crate) script: String,
    pub(crate) expected_cmd: CmdExpectation,
    pub(crate) cmd_fact: CodeintFact,
    pub(crate) expected_difference: Option<ExpectedDifference>,
}

pub(crate) fn extract_markers(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .map(str::trim_end)
        .filter(|line| line.starts_with(MARKER_PREFIX))
        .map(str::to_owned)
        .collect()
}

pub(crate) fn evaluate_case(case: &BatchCmdCase, outcome: &CmdOutcome) -> Result<(), String> {
    verify_cmd_outcome(case, outcome)?;
    verify_codeint_snapshot(case)
}

pub(crate) fn verify_codeint_snapshot(case: &BatchCmdCase) -> Result<(), String> {
    let actual = observe_codeint(case)?;
    compare_codeint_fact(case, &actual)
}

fn verify_cmd_outcome(case: &BatchCmdCase, outcome: &CmdOutcome) -> Result<(), String> {
    let markers = extract_markers(&outcome.stdout);
    match &case.expected_cmd {
        CmdExpectation::Markers {
            markers: expected,
            require_success,
        } => verify_expected_markers(case, outcome, &markers, expected, *require_success),
        CmdExpectation::ParseRejected { forbidden_markers } => {
            verify_parse_rejected(case, outcome, &markers, forbidden_markers)
        }
    }
}

fn verify_expected_markers(
    case: &BatchCmdCase,
    outcome: &CmdOutcome,
    actual_markers: &[String],
    expected: &[&str],
    require_success: bool,
) -> Result<(), String> {
    let expected_owned: Vec<String> = expected.iter().map(|m| (*m).to_owned()).collect();
    let status_ok = !require_success || outcome.exit_code == Some(0);
    if actual_markers == expected_owned && status_ok {
        return Ok(());
    }
    Err(format!(
        "case `{}` cmd.exe mismatch\n  input: {:?}\n  expected markers: {:?} (require_success={require_success})\n  cmd.exe markers: {:?}\n  cmd.exe exit_code: {:?}\n  cmd.exe stdout: {:?}\n  cmd.exe stderr: {:?}",
        case.id,
        case.script,
        expected,
        actual_markers,
        outcome.exit_code,
        outcome.stdout,
        outcome.stderr,
    ))
}

fn verify_parse_rejected(
    case: &BatchCmdCase,
    outcome: &CmdOutcome,
    actual_markers: &[String],
    forbidden: &[&str],
) -> Result<(), String> {
    let leaked: Vec<&String> = actual_markers
        .iter()
        .filter(|m| forbidden.contains(&m.as_str()))
        .collect();
    if outcome.exit_code != Some(0) && leaked.is_empty() {
        return Ok(());
    }
    Err(format!(
        "case `{}` expected cmd.exe parse rejection\n  input: {:?}\n  expected: non-zero exit and none of {:?}\n  cmd.exe exit_code: {:?}\n  cmd.exe markers: {:?}\n  cmd.exe stdout: {:?}\n  cmd.exe stderr: {:?}",
        case.id,
        case.script,
        forbidden,
        outcome.exit_code,
        actual_markers,
        outcome.stdout,
        outcome.stderr,
    ))
}

fn observe_codeint(case: &BatchCmdCase) -> Result<CodeintFact, String> {
    let path = RepoPath::new(format!("cases/{}.bat", case.id))
        .map_err(|err| format!("case `{}` invalid path: {err}", case.id))?;
    if matches!(case.cmd_fact, CodeintFact::LowersWithoutPanic) {
        let _ = Batch.lower(&path, &case.script, None);
        return Ok(CodeintFact::LowersWithoutPanic);
    }
    let model = Batch.lower(&path, &case.script, None).map_err(|err| {
        format!(
            "case `{}` codeint failed to lower\n  input: {:?}\n  error: {err}",
            case.id, case.script
        )
    })?;
    Ok(extract_codeint_fact(&model, &case.cmd_fact))
}

fn extract_codeint_fact(model: &FileModel, shape: &CodeintFact) -> CodeintFact {
    match *shape {
        CodeintFact::DecisionPoints(_) => {
            let total = model.functions.iter().map(|f| f.decision_points).sum();
            CodeintFact::DecisionPoints(total)
        }
        CodeintFact::SubroutineCalled { .. } => {
            let called = model
                .functions
                .iter()
                .any(|f| f.name.as_deref() != Some("<script>"));
            CodeintFact::SubroutineCalled { called }
        }
        CodeintFact::SubroutineAtLine { name_lower, .. } => {
            let line = find_subroutine(model, name_lower).map(|f| f.line);
            CodeintFact::SubroutineAtLine { name_lower, line }
        }
        CodeintFact::SubroutineDecisions { name_lower, .. } => {
            let decision_points = find_subroutine(model, name_lower)
                .map(|f| f.decision_points)
                .unwrap_or(0);
            CodeintFact::SubroutineDecisions {
                name_lower,
                decision_points,
            }
        }
        CodeintFact::LowersWithoutPanic => CodeintFact::LowersWithoutPanic,
    }
}

fn find_subroutine<'a>(model: &'a FileModel, name_lower: &str) -> Option<&'a Function> {
    model.functions.iter().find(|f| {
        f.name
            .as_deref()
            .is_some_and(|name| name.eq_ignore_ascii_case(name_lower))
    })
}

fn compare_codeint_fact(case: &BatchCmdCase, actual: &CodeintFact) -> Result<(), String> {
    match &case.expected_difference {
        None if actual == &case.cmd_fact => Ok(()),
        None => Err(format!(
            "case `{}` unlisted difference between cmd.exe and codeint\n  input: {:?}\n  expected (cmd.exe): {:?}\n  actual (codeint): {:?}",
            case.id, case.script, case.cmd_fact, actual,
        )),
        Some(diff) if actual == &case.cmd_fact => Err(format!(
            "case `{}` listed expected difference (#{} - {}) now matches cmd.exe; remove it from expected_difference\n  input: {:?}\n  matched value: {:?}",
            case.id, diff.ticket, diff.note, case.script, actual,
        )),
        Some(diff) if actual == &diff.codeint_actual => Ok(()),
        Some(diff) => Err(format!(
            "case `{}` listed expected difference (#{} - {}) drifted\n  input: {:?}\n  expected codeint mistake: {:?}\n  actual codeint: {:?}\n  cmd.exe truth: {:?}",
            case.id,
            diff.ticket,
            diff.note,
            case.script,
            diff.codeint_actual,
            actual,
            case.cmd_fact,
        )),
    }
}
