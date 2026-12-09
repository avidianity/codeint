use std::collections::BTreeSet;

use codeint_model::language::FlaggedLine;
use codeint_model::scan::{check_c_style_if_else, finalize_flagged};

use crate::lexer::CSharpToken;

pub fn flagged_line_rules() -> impl Iterator<Item = &'static str> {
    ["else-after-return", "if-else-returns-boolean"].into_iter()
}

pub(crate) fn evaluate(tokens: &[CSharpToken], code_lines: &BTreeSet<u32>) -> Vec<FlaggedLine> {
    let mut hits = BTreeSet::new();
    let exits = ["return", "throw", "break", "continue"];
    tokens
        .iter()
        .enumerate()
        .filter(|(_, tok)| tok.is_kw("if"))
        .for_each(|(idx, _)| {
            check_c_style_if_else(tokens, idx, &exits, code_lines, &mut hits);
        });
    finalize_flagged(hits)
}
