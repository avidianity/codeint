use std::collections::BTreeSet;

use codeint_model::language::{FlaggedLine, LowerError};
use oxc_ast::ast::Program;
use oxc_span::Span;

use crate::functions::CodeLines;

macro_rules! ast_visit_rule {
    ($id:literal, $finder:ident, $method:ident, $node:ident, $walk:path, $check:expr) => {
        pub(super) const RULE: super::Rule = super::Rule {
            id: $id,
            find: find_matches,
        };

        fn find_matches(program: &oxc_ast::ast::Program<'_>, _code: &str) -> Vec<oxc_span::Span> {
            let mut finder = $finder { spans: Vec::new() };
            oxc_ast_visit::Visit::visit_program(&mut finder, program);
            finder.spans
        }

        struct $finder {
            spans: Vec<oxc_span::Span>,
        }

        impl<'a> oxc_ast_visit::Visit<'a> for $finder {
            fn $method(&mut self, node: &$node<'a>) {
                if let Some(span) = ($check)(node) {
                    self.spans.push(span);
                }
                $walk(self, node);
            }
        }
    };
}

mod catch_only_rethrows;
mod conditional_yields_boolean;
mod constructor_only_forwards;
mod else_after_return;
mod if_else_returns_boolean;
mod trailing_bare_return;

struct Rule {
    id: &'static str,
    find: fn(&Program<'_>, &str) -> Vec<Span>,
}

const RULES: [Rule; 6] = [
    else_after_return::RULE,
    if_else_returns_boolean::RULE,
    catch_only_rethrows::RULE,
    conditional_yields_boolean::RULE,
    trailing_bare_return::RULE,
    constructor_only_forwards::RULE,
];

pub fn flagged_line_rules() -> impl Iterator<Item = &'static str> {
    RULES.iter().map(|rule| rule.id)
}

pub(crate) fn flag(
    program: &Program<'_>,
    code: &str,
    code_lines: &CodeLines,
) -> Result<Vec<FlaggedLine>, LowerError> {
    let mut flagged = BTreeSet::new();
    for rule in &RULES {
        for span in (rule.find)(program, code) {
            for line_index in code_lines.source_line_indexes_in(span) {
                flagged.insert((line_index, rule.id));
            }
        }
    }
    flagged
        .into_iter()
        .map(|(line_index, rule)| {
            Ok(FlaggedLine {
                line: u32::try_from(line_index + 1).map_err(|_| LowerError::TooLarge)?,
                rule: rule.to_owned(),
            })
        })
        .collect()
}
