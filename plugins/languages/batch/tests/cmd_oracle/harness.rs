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
    Lowered,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Probe {
    Branch,
    Help(&'static str),
    Chain,
    FixedDecisionPoints(u32),
    Call,
    DuplicateLabel {
        name_lower: &'static str,
        first_line: u32,
        second_line: u32,
    },
    SubroutineBranch(&'static str),
    Rejected,
}

impl Probe {
    fn fact(&self, markers: &[&str]) -> CodeintFact {
        let branch = u32::from(markers.iter().any(|marker| *marker != "MARKER:DONE"));
        match self {
            Self::Branch | Self::Help(_) => CodeintFact::DecisionPoints(branch),
            Self::Chain => CodeintFact::DecisionPoints(
                u32::from(markers.contains(&"MARKER:AND_OK"))
                    + u32::from(markers.contains(&"MARKER:OR_OK")),
            ),
            Self::FixedDecisionPoints(count) => CodeintFact::DecisionPoints(*count),
            Self::Call => CodeintFact::SubroutineCalled {
                called: markers.contains(&"MARKER:CALLED") || markers.contains(&"MARKER:FOUND"),
            },
            Self::DuplicateLabel {
                name_lower,
                first_line,
                second_line,
            } => CodeintFact::SubroutineAtLine {
                name_lower,
                line: match markers {
                    ["MARKER:FIRST"] => Some(*first_line),
                    ["MARKER:SECOND"] => Some(*second_line),
                    _ => None,
                },
            },
            Self::SubroutineBranch(name_lower) => CodeintFact::SubroutineDecisions {
                name_lower,
                decision_points: branch,
            },
            Self::Rejected => CodeintFact::Lowered,
        }
    }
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
    pub(crate) probe: Probe,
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
    let markers = extract_markers(&outcome.stdout);
    verify_cmd_outcome(case, outcome, &markers)?;
    let observed: Vec<_> = markers.iter().map(String::as_str).collect();
    compare_with_codeint(case, &observed)
}

pub(crate) fn verify_codeint_snapshot(case: &BatchCmdCase) -> Result<(), String> {
    match &case.expected_cmd {
        CmdExpectation::Markers { markers } => compare_with_codeint(case, markers),
        CmdExpectation::ParseRejected { .. } => compare_with_codeint(case, &[]),
    }
}

fn verify_cmd_outcome(
    case: &BatchCmdCase,
    outcome: &CmdOutcome,
    markers: &[String],
) -> Result<(), String> {
    match &case.expected_cmd {
        CmdExpectation::Markers { markers: expected } => {
            verify_expected_markers(case, outcome, markers, expected)
        }
        CmdExpectation::ParseRejected { forbidden_markers } => {
            verify_parse_rejected(case, outcome, markers, forbidden_markers)
        }
    }
}

fn verify_expected_markers(
    case: &BatchCmdCase,
    outcome: &CmdOutcome,
    actual_markers: &[String],
    expected: &[&str],
) -> Result<(), String> {
    if actual_markers == expected && outcome.exit_code == Some(0) {
        if let Probe::Help(command) = case.probe
            && !outcome
                .stdout
                .lines()
                .take_while(|line| !line.starts_with(MARKER_PREFIX))
                .any(|line| line.split_whitespace().next() == Some(command))
        {
            return Err(format!(
                "case `{}` missing {command} help before {expected:?}\n  input: {:?}\n  cmd.exe stdout: {:?}",
                case.id, case.script, outcome.stdout
            ));
        }
        return Ok(());
    }
    Err(format!(
        "case `{}` cmd.exe mismatch\n  input: {:?}\n  expected markers: {:?} and exit 0\n  cmd.exe markers: {:?}\n  cmd.exe exit_code: {:?}\n  cmd.exe stdout: {:?}\n  cmd.exe stderr: {:?}",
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

fn compare_with_codeint(case: &BatchCmdCase, markers: &[&str]) -> Result<(), String> {
    let path = RepoPath::new(format!("cases/{}.bat", case.id))
        .map_err(|err| format!("case `{}` invalid path: {err}", case.id))?;
    let model = Batch.lower(&path, &case.script, None).map_err(|err| {
        format!(
            "case `{}` codeint failed to lower\n  input: {:?}\n  error: {err}",
            case.id, case.script
        )
    })?;
    let cmd = case.probe.fact(markers);
    compare_codeint_fact(case, &cmd, &extract_codeint_fact(&model, &cmd))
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
        CodeintFact::Lowered => CodeintFact::Lowered,
    }
}

fn find_subroutine<'a>(model: &'a FileModel, name_lower: &str) -> Option<&'a Function> {
    model.functions.iter().find(|f| {
        f.name
            .as_deref()
            .is_some_and(|name| name.eq_ignore_ascii_case(name_lower))
    })
}

fn compare_codeint_fact(
    case: &BatchCmdCase,
    cmd: &CodeintFact,
    actual: &CodeintFact,
) -> Result<(), String> {
    match &case.expected_difference {
        None if actual == cmd => Ok(()),
        None => Err(format!(
            "case `{}` unlisted difference between cmd.exe and codeint\n  input: {:?}\n  expected (cmd.exe): {:?}\n  actual (codeint): {:?}",
            case.id, case.script, cmd, actual,
        )),
        Some(diff) if actual == cmd => Err(format!(
            "case `{}` listed expected difference (#{} - {}) now matches cmd.exe; remove it from expected_difference\n  input: {:?}\n  matched value: {:?}",
            case.id, diff.ticket, diff.note, case.script, actual,
        )),
        Some(diff) if actual == &diff.codeint_actual => Ok(()),
        Some(diff) => Err(format!(
            "case `{}` listed expected difference (#{} - {}) drifted\n  input: {:?}\n  expected codeint mistake: {:?}\n  actual codeint: {:?}\n  cmd.exe truth: {:?}",
            case.id, diff.ticket, diff.note, case.script, diff.codeint_actual, actual, cmd,
        )),
    }
}
