mod blocks;
mod commands;
mod secrets;

use std::collections::BTreeSet;

use codeint_model::HazardLine;
use codeint_model::scan::{emit_hazard_line, finalize_hazards};

use crate::commands::ParsedCommands;
use crate::lexer::BatchToken;

pub const BATCH_HAZARD_RULES: &[&str] = &[
    "missing-setlocal",
    "double-colon-in-block",
    "bare-exit-without-b",
    "if-errorlevel-zero",
    "percent-var-in-block",
    "unguarded-destructive-delete",
    "unchecked-cd",
    "hardcoded-secret",
    "insecure-tls-download",
    "pipe-download-to-shell",
];

type HazardCheck =
    fn(&[BatchToken], &ParsedCommands<'_>, &BTreeSet<u32>, &mut BTreeSet<(u32, &'static str)>);

pub(crate) fn evaluate(
    tokens: &[BatchToken],
    parsed: &ParsedCommands<'_>,
    code_lines: &BTreeSet<u32>,
    double_colon_in_block_lines: &BTreeSet<u32>,
) -> Vec<HazardLine> {
    let mut hits: BTreeSet<(u32, &'static str)> = BTreeSet::new();
    for &line in double_colon_in_block_lines {
        emit_code_line(line, "double-colon-in-block", code_lines, &mut hits);
    }
    let checks: [HazardCheck; 3] = [blocks::check, commands::check, secrets::check];
    for run in checks {
        run(tokens, parsed, code_lines, &mut hits);
    }
    finalize_hazards(hits)
}

pub fn hazard_line_rules() -> impl Iterator<Item = &'static str> {
    BATCH_HAZARD_RULES.iter().copied()
}

pub(super) fn emit_code_line(
    line: u32,
    rule: &'static str,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    emit_hazard_line(line, rule, code_lines, hits);
}
