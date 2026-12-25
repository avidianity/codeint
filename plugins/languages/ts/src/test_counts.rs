use codeint_model::TestCounts;
use oxc_allocator::Allocator;
use oxc_ast::ast::{CallExpression, Expression, StaticMemberExpression, TaggedTemplateExpression};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;

use crate::members::LineIndex;
use crate::{nesting, sfc, source_type};

const CASES: [&str; 3] = ["it", "test", "specify"];
const RUNNING_MODIFIERS: [&str; 3] = ["concurrent", "sequential", "only"];
const TABLE_MODIFIERS: [&str; 2] = ["each", "for"];
const TEST_FUNCTIONS: [&str; 7] = [
    "it", "test", "specify", "describe", "suite", "context", "bench",
];
const FOCUS_MODIFIER: &str = "only";
const ASSERTION_STARTERS: [&str; 3] = ["soft", "poll", "element"];

pub(crate) fn count(path: &str, text: &str) -> Option<TestCounts> {
    if sfc::is_sfc(path) {
        return None;
    }
    let source_type = source_type(path).ok()?;
    nesting::check_nesting_depth(text).ok()?;
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, text, source_type).parse();
    if !parsed.diagnostics.is_empty() {
        return None;
    }
    let mut counter = Counter {
        counts: TestCounts::default(),
        lines: LineIndex::new(text),
    };
    counter.visit_program(&parsed.program);
    Some(counter.counts)
}

struct Counter {
    counts: TestCounts,
    lines: LineIndex,
}

impl Counter {
    fn record_focus(&mut self, callee: &Expression<'_>) {
        let (root, members) = root_and_member_spans(callee);
        let root_name = root
            .get_identifier_reference()
            .map(|root| root.name.as_str());
        let names = root_name
            .into_iter()
            .chain(members.iter().map(|&(name, _)| name));
        if !names.clone().any(|name| TEST_FUNCTIONS.contains(&name)) {
            return;
        }
        for (name, start) in members {
            if name == FOCUS_MODIFIER {
                self.counts.focus_lines.push(self.lines.line_of(start));
            }
        }
    }
}

impl<'a> Visit<'a> for Counter {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.record_focus(&call.callee);
        if is_running_case(&call.callee) {
            self.counts.test_cases += 1;
        } else if is_assertion_call(&call.callee) {
            self.counts.assertions += 1;
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_tagged_template_expression(&mut self, template: &TaggedTemplateExpression<'a>) {
        self.record_focus(&template.tag);
        walk::walk_tagged_template_expression(self, template);
    }

    fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
        if matches!(root_and_members(&member.object), Some(("assert", _))) {
            self.counts.assertions += 1;
        } else {
            walk::walk_static_member_expression(self, member);
        }
    }
}

fn root_and_member_spans<'a, 'b>(
    callee: &'b Expression<'a>,
) -> (&'b Expression<'a>, Vec<(&'a str, u32)>) {
    let mut members = Vec::new();
    let mut current = callee.get_inner_expression();
    while let Some(member) = current.as_member_expression() {
        let Some((span, name)) = member.static_property_info() else {
            break;
        };
        let Some(name) = name.as_str() else {
            break;
        };
        members.push((name, span.start));
        current = member.object().get_inner_expression();
    }
    members.reverse();
    (current, members)
}

fn root_and_members<'a>(callee: &Expression<'a>) -> Option<(&'a str, Vec<&'a str>)> {
    let (root, members) = root_and_member_spans(callee);
    let Expression::Identifier(root) = root else {
        return None;
    };
    let names = members.into_iter().map(|(name, _)| name).collect();
    Some((root.name.as_str(), names))
}

fn is_running_case(callee: &Expression<'_>) -> bool {
    let table_callee = match callee {
        Expression::CallExpression(table) => Some(&table.callee),
        Expression::TaggedTemplateExpression(table) => Some(&table.tag),
        _ => None,
    };
    let Some((root, mut members)) = root_and_members(table_callee.unwrap_or(callee)) else {
        return false;
    };
    let is_complete = table_callee.is_none()
        || members
            .pop()
            .is_some_and(|last| TABLE_MODIFIERS.contains(&last));
    is_complete
        && CASES.contains(&root)
        && members
            .iter()
            .all(|member| RUNNING_MODIFIERS.contains(member))
}

fn is_assertion_call(callee: &Expression<'_>) -> bool {
    match root_and_members(callee) {
        Some(("assert", members)) => members.is_empty(),
        Some(("expect", members)) => match members.as_slice() {
            [] => true,
            [starter] => ASSERTION_STARTERS.contains(starter),
            _ => false,
        },
        _ => false,
    }
}
