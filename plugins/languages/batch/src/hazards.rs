mod blocks;
mod commands;
mod secrets;

use std::collections::BTreeSet;

use codeint_model::HazardLine;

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

pub fn hazard_line_rules() -> impl Iterator<Item = &'static str> {
    BATCH_HAZARD_RULES.iter().copied()
}

pub(crate) fn evaluate(
    tokens: &[BatchToken],
    code_lines: &BTreeSet<u32>,
    double_colon_in_block_lines: &BTreeSet<u32>,
) -> Vec<HazardLine> {
    let mut hits: BTreeSet<(u32, &'static str)> = BTreeSet::new();
    for &line in double_colon_in_block_lines {
        if line >= 1 {
            hits.insert((line, "double-colon-in-block"));
        }
    }
    blocks::check(tokens, code_lines, &mut hits);
    commands::check(tokens, code_lines, &mut hits);
    secrets::check(tokens, code_lines, &mut hits);
    hits.into_iter()
        .map(|(line, rule)| HazardLine {
            line,
            rule: rule.to_owned(),
        })
        .collect()
}

pub(super) fn emit_code_line(
    line: u32,
    rule: &'static str,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    if code_lines.contains(&line) {
        hits.insert((line, rule));
    }
}
