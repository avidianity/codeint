use codeint_model::TestCounts;
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Argument, CallExpression, ChainElement, Decorator, Expression, MemberExpression, NewExpression,
    ObjectProperty, ObjectPropertyKind, TaggedTemplateExpression, TemplateLiteral,
};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;

use crate::members::LineIndex;
use crate::{nesting, sfc, source_type};

const CASES: [&str; 3] = ["it", "test", "specify"];
const TEST_FUNCTIONS: [&str; 7] = [
    "it", "test", "specify", "describe", "suite", "context", "bench",
];
const RUNNING_MODIFIERS: [&str; 3] = ["concurrent", "sequential", FOCUS];
const TABLE_MODIFIERS: [&str; 2] = ["each", "for"];
const STOPPING_NAMES: [&str; 3] = ["skip", "todo", "fails"];
const FOCUS: &str = "only";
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
        stopped_groups: 0,
    };
    counter.visit_program(&parsed.program);
    Some(counter.counts)
}

struct Counter {
    counts: TestCounts,
    lines: LineIndex,
    stopped_groups: usize,
}

impl Counter {
    fn visit_applied(
        &mut self,
        callee: &Expression<'_>,
        input: Input<'_, '_>,
        walk_children: impl FnOnce(&mut Self),
    ) {
        let chain = Chain::of(callee);
        self.record_focus_modifiers(&chain);
        if chain.starts_assertion() {
            self.counts.assertions += 1;
        }
        let mut is_stopped_group = false;
        if let Some(registration) = chain.registration() {
            if let Some(focus) = input.enabled_option(FOCUS) {
                self.record_focus(focus.span.start);
            }
            if !CASES.contains(&registration.function) {
                is_stopped_group = registration.is_stopped(input);
            } else if self.stopped_groups == 0
                && registration.has_only_running_modifiers()
                && !registration.is_stopped(input)
                && input.may_hold_body()
            {
                self.counts.test_cases += 1;
            }
        }
        self.stopped_groups += usize::from(is_stopped_group);
        walk_children(self);
        self.stopped_groups -= usize::from(is_stopped_group);
    }

    fn record_focus_modifiers(&mut self, chain: &Chain<'_, '_>) {
        let mut names = chain
            .root
            .into_iter()
            .chain(chain.links.iter().filter_map(Link::member_name));
        if !names.any(|name| TEST_FUNCTIONS.contains(&name)) {
            return;
        }
        let since_last_call = chain
            .links
            .iter()
            .rev()
            .take_while(|link| !matches!(link, Link::Applied(_)));
        for link in since_last_call {
            if let Link::Member(FOCUS, start) = link {
                self.record_focus(*start);
            }
        }
    }

    fn record_focus(&mut self, offset: u32) {
        self.counts.focus_lines.push(self.lines.line_of(offset));
    }
}

impl<'a> Visit<'a> for Counter {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.visit_applied(&call.callee, Input::Arguments(&call.arguments), |counter| {
            walk::walk_call_expression(counter, call)
        });
    }

    fn visit_new_expression(&mut self, call: &NewExpression<'a>) {
        self.visit_applied(&call.callee, Input::Arguments(&call.arguments), |counter| {
            walk::walk_new_expression(counter, call)
        });
    }

    fn visit_tagged_template_expression(&mut self, call: &TaggedTemplateExpression<'a>) {
        self.visit_applied(&call.tag, Input::Template(&call.quasi), |counter| {
            walk::walk_tagged_template_expression(counter, call)
        });
    }

    fn visit_decorator(&mut self, decorator: &Decorator<'a>) {
        let Expression::CallExpression(call) = &decorator.expression else {
            walk::walk_decorator(self, decorator);
            return;
        };
        self.visit_applied(&call.callee, Input::Decorator(&call.arguments), |counter| {
            walk::walk_call_expression(counter, call);
        });
    }

    fn visit_member_expression(&mut self, member: &MemberExpression<'a>) {
        if !Chain::of(member.object()).is_assert_object() {
            walk::walk_member_expression(self, member);
            return;
        }
        self.counts.assertions += 1;
        if let MemberExpression::ComputedMemberExpression(member) = member {
            self.visit_expression(&member.expression);
        }
    }
}

#[derive(Clone, Copy)]
enum Input<'a, 'b> {
    Arguments(&'b [Argument<'a>]),
    Decorator(&'b [Argument<'a>]),
    Template(&'b TemplateLiteral<'a>),
}

impl<'a, 'b> Input<'a, 'b> {
    fn arguments(self) -> &'b [Argument<'a>] {
        match self {
            Self::Arguments(arguments) | Self::Decorator(arguments) => arguments,
            Self::Template(_) => &[],
        }
    }

    fn may_hold_body(self) -> bool {
        matches!(self, Self::Decorator(_))
            || self.arguments().iter().any(|argument| {
                argument
                    .as_expression()
                    .is_none_or(|argument| may_be_body(argument.get_inner_expression()))
            })
    }

    fn may_hold_rows(self) -> bool {
        match self {
            Self::Arguments([]) | Self::Decorator([]) => false,
            Self::Arguments([first, ..]) | Self::Decorator([first, ..]) => !matches!(
                first.as_expression().map(Expression::get_inner_expression),
                Some(Expression::ArrayExpression(rows)) if rows.elements.is_empty()
            ),
            Self::Template(table) => !table.expressions.is_empty(),
        }
    }

    fn enabled_option(self, name: &str) -> Option<&'b ObjectProperty<'a>> {
        self.arguments()
            .iter()
            .filter_map(Argument::as_expression)
            .filter_map(|argument| match argument.get_inner_expression() {
                Expression::ObjectExpression(options) => Some(options),
                _ => None,
            })
            .filter_map(|options| {
                options
                    .properties
                    .iter()
                    .rev()
                    .find_map(|property| match property {
                        ObjectPropertyKind::ObjectProperty(property)
                            if property.key.is_specific_static_name(name) =>
                        {
                            Some(&**property)
                        }
                        _ => None,
                    })
            })
            .find(|property| is_true_literal(&property.value))
    }
}

fn may_be_body(argument: &Expression<'_>) -> bool {
    match argument {
        Expression::ObjectExpression(options) => {
            options.properties.iter().any(|property| match property {
                ObjectPropertyKind::ObjectProperty(property) => {
                    property.key.is_specific_static_name("fn")
                }
                ObjectPropertyKind::SpreadProperty(_) => true,
            })
        }
        Expression::TemplateLiteral(_) => false,
        _ => !argument.is_literal() && !argument.is_undefined(),
    }
}

fn is_true_literal(value: &Expression<'_>) -> bool {
    match value.get_inner_expression() {
        Expression::BooleanLiteral(value) => value.value,
        Expression::NumericLiteral(value) => value.value != 0.0,
        Expression::StringLiteral(value) => !value.value.is_empty(),
        Expression::TemplateLiteral(value) => {
            value.single_quasi().is_some_and(|text| !text.is_empty())
        }
        _ => false,
    }
}

enum Link<'a, 'b> {
    Member(&'a str, u32),
    UnknownMember,
    Applied(Input<'a, 'b>),
}

impl<'a, 'b> Link<'a, 'b> {
    fn member(member: &MemberExpression<'a>) -> Self {
        match member.static_property_info() {
            Some((span, name)) => match name.as_str() {
                Some(name) => Self::Member(name, span.start),
                None => Self::UnknownMember,
            },
            None => Self::UnknownMember,
        }
    }

    fn member_name(&self) -> Option<&'a str> {
        match self {
            Self::Member(name, _) => Some(name),
            _ => None,
        }
    }
}

struct Registration<'a, 'b> {
    function: &'a str,
    modifiers: Vec<&'a str>,
    table: Option<Input<'a, 'b>>,
}

impl Registration<'_, '_> {
    fn has_only_running_modifiers(&self) -> bool {
        self.modifiers
            .iter()
            .all(|modifier| RUNNING_MODIFIERS.contains(modifier))
    }

    fn is_stopped(&self, input: Input<'_, '_>) -> bool {
        self.table.is_some_and(|table| !table.may_hold_rows())
            || STOPPING_NAMES
                .iter()
                .any(|name| self.modifiers.contains(name) || input.enabled_option(name).is_some())
    }
}

struct Chain<'a, 'b> {
    root: Option<&'a str>,
    links: Vec<Link<'a, 'b>>,
}

impl<'a, 'b> Chain<'a, 'b> {
    fn of(expression: &'b Expression<'a>) -> Self {
        let mut links = Vec::new();
        let mut current = expression.get_inner_expression();
        while let Some((link, inner)) = last_link(current) {
            links.extend(link);
            current = inner.get_inner_expression();
        }
        links.reverse();
        let root = match current {
            Expression::Identifier(root) => Some(root.name.as_str()),
            _ => None,
        };
        Self { root, links }
    }

    fn registration(&self) -> Option<Registration<'a, 'b>> {
        let function = self.root.filter(|root| TEST_FUNCTIONS.contains(root))?;
        let (modifiers, table) = match self.links.as_slice() {
            [modifiers @ .., Link::Member(table, _), Link::Applied(input)]
                if TABLE_MODIFIERS.contains(table) =>
            {
                (modifiers, Some(*input))
            }
            modifiers => (modifiers, None),
        };
        let modifiers = modifiers
            .iter()
            .map(Link::member_name)
            .collect::<Option<Vec<_>>>()?;
        Some(Registration {
            function,
            modifiers,
            table,
        })
    }

    fn starts_assertion(&self) -> bool {
        match (self.root, self.links.as_slice()) {
            (Some("assert" | "expect"), []) => true,
            (Some("expect"), [Link::Member(starter, _)]) => ASSERTION_STARTERS.contains(starter),
            _ => false,
        }
    }

    fn is_assert_object(&self) -> bool {
        self.root == Some("assert")
            && !self
                .links
                .iter()
                .any(|link| matches!(link, Link::Applied(_)))
    }
}

fn last_link<'a, 'b>(
    expression: &'b Expression<'a>,
) -> Option<(Option<Link<'a, 'b>>, &'b Expression<'a>)> {
    let applied = |arguments| Some(Link::Applied(Input::Arguments(arguments)));
    match expression {
        Expression::CallExpression(call) => Some((applied(&call.arguments), &call.callee)),
        Expression::NewExpression(call) => Some((applied(&call.arguments), &call.callee)),
        Expression::TaggedTemplateExpression(call) => {
            Some((Some(Link::Applied(Input::Template(&call.quasi))), &call.tag))
        }
        Expression::ChainExpression(chain) => match &chain.expression {
            ChainElement::CallExpression(call) => Some((applied(&call.arguments), &call.callee)),
            ChainElement::TSNonNullExpression(inner) => Some((None, &inner.expression)),
            element => element
                .as_member_expression()
                .map(|member| (Some(Link::member(member)), member.object())),
        },
        _ => expression
            .as_member_expression()
            .map(|member| (Some(Link::member(member)), member.object())),
    }
}
