use std::collections::{BTreeMap, BTreeSet};

use codeint_model::TestCounts;
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, BindingIdentifier, CallExpression, ChainElement, Decorator,
    Expression, ImportDeclaration, MemberExpression, NewExpression, ObjectExpression,
    ObjectProperty, ObjectPropertyKind, TaggedTemplateExpression, TemplateLiteral,
};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;
use oxc_span::GetSpan;

use crate::members::LineIndex;
use crate::{nesting, sfc, source_type};

const FUNCTIONS: [(&str, Role); 7] = [
    ("it", Role::Case),
    ("test", Role::Case),
    ("specify", Role::Case),
    ("describe", Role::Group),
    ("suite", Role::Group),
    ("context", Role::Group),
    ("bench", Role::Benchmark),
];
const MODIFIERS: [(&str, Modifier); 12] = [
    ("concurrent", Modifier::Fixed(Outcome::Runs)),
    ("sequential", Modifier::Fixed(Outcome::Runs)),
    (FOCUS, Modifier::Fixed(Outcome::Runs)),
    ("each", Modifier::Table),
    ("for", Modifier::Table),
    ("skipIf", Modifier::Condition),
    ("runIf", Modifier::Condition),
    ("skip", Modifier::Fixed(Outcome::Stopped)),
    ("todo", Modifier::Fixed(Outcome::Stopped)),
    ("fails", Modifier::Fixed(Outcome::Stopped)),
    ("fixme", Modifier::Fixed(Outcome::Stopped)),
    ("failing", Modifier::Fixed(Outcome::Unknown)),
];
const STOPPING_OPTIONS: [&str; 3] = ["skip", "todo", "fails"];
const FOCUS: &str = "only";
const ASSERTION_STARTERS: [&str; 3] = ["soft", "poll", "element"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Case,
    Group,
    Benchmark,
}

#[derive(Clone, Copy)]
enum Modifier {
    Fixed(Outcome),
    Table,
    Condition,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Outcome {
    Runs,
    Unknown,
    Stopped,
}

fn role_of(function: &str) -> Option<Role> {
    FUNCTIONS
        .iter()
        .find_map(|(name, role)| (*name == function).then_some(*role))
}

fn modifier_of(member: &str) -> Option<Modifier> {
    MODIFIERS
        .iter()
        .find_map(|(name, modifier)| (*name == member).then_some(*modifier))
}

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
        cases_with_later_function: BTreeSet::new(),
        cases_without_function: BTreeMap::new(),
        local_names: BTreeSet::new(),
    };
    counter.visit_program(&parsed.program);
    counter.count_calls_of_local_helpers();
    Some(counter.counts)
}

struct Counter<'a> {
    counts: TestCounts,
    lines: LineIndex,
    stopped_groups: usize,
    cases_with_later_function: BTreeSet<u32>,
    cases_without_function: BTreeMap<&'a str, usize>,
    local_names: BTreeSet<&'a str>,
}

impl<'a> Counter<'a> {
    fn visit_applied(
        &mut self,
        callee: &Expression<'a>,
        input: Input<'_, '_>,
        walk_children: impl FnOnce(&mut Self),
    ) {
        let chain = Chain::of(callee);
        self.record_focus_modifiers(&chain);
        let is_template = matches!(input, Input::Template(_));
        self.counts.assertions += usize::from(!is_template && chain.starts_assertion());
        if chain.continues_a_case() && input.may_hold_function() {
            self.cases_with_later_function.insert(chain.start);
        }
        match self.registered(&chain, input) {
            Some((Role::Case, Outcome::Runs)) => self.count_case(&chain, input),
            Some((Role::Group, Outcome::Stopped)) => {
                self.stopped_groups += 1;
                walk_children(self);
                self.stopped_groups -= 1;
                return;
            }
            _ => {}
        }
        walk_children(self);
    }

    fn registered(
        &mut self,
        chain: &Chain<'_, '_>,
        input: Input<'_, '_>,
    ) -> Option<(Role, Outcome)> {
        let (role, outcome) = chain.registration()?;
        if let Some(focus) = input.enabled_option(FOCUS) {
            self.record_focus(focus.span.start);
        }
        let is_stopped = self.stopped_groups > 0
            || STOPPING_OPTIONS
                .iter()
                .any(|name| input.enabled_option(name).is_some());
        Some((
            role,
            if is_stopped {
                Outcome::Stopped
            } else {
                outcome
            },
        ))
    }

    fn count_case(&mut self, chain: &Chain<'a, '_>, input: Input<'_, '_>) {
        if input.may_hold_function() || self.cases_with_later_function.contains(&chain.start) {
            self.counts.test_cases += 1;
        } else if let Some(name) = chain.root {
            *self.cases_without_function.entry(name).or_default() += 1;
        }
    }

    fn count_calls_of_local_helpers(&mut self) {
        self.counts.test_cases += self
            .cases_without_function
            .iter()
            .filter(|(name, _)| self.local_names.contains(*name))
            .map(|(_, calls)| calls)
            .sum::<usize>();
    }

    fn record_focus_modifiers(&mut self, chain: &Chain<'_, '_>) {
        let mut names = chain
            .root
            .into_iter()
            .chain(chain.links.iter().filter_map(Link::member_name));
        if !names.any(|name| role_of(name).is_some()) {
            return;
        }
        let last_modifiers = chain.links.iter().rev().map_while(|link| match link {
            Link::Member(name, start) if modifier_of(name).is_some() => Some((*name, *start)),
            _ => None,
        });
        for (name, start) in last_modifiers {
            if name == FOCUS {
                self.record_focus(start);
            }
        }
    }

    fn record_focus(&mut self, offset: u32) {
        self.counts.focus_lines.push(self.lines.line_of(offset));
    }
}

impl<'a> Visit<'a> for Counter<'a> {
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

    fn visit_import_declaration(&mut self, import: &ImportDeclaration<'a>) {
        if import.source.value.starts_with('.') {
            walk::walk_import_declaration(self, import);
        }
    }

    fn visit_binding_identifier(&mut self, binding: &BindingIdentifier<'a>) {
        self.local_names.insert(binding.name.as_str());
    }

    fn visit_decorator(&mut self, decorator: &Decorator<'a>) {
        let Some((Some(Link::Applied(Input::Arguments(arguments))), callee)) =
            last_link(decorator.expression.get_inner_expression())
        else {
            walk::walk_decorator(self, decorator);
            return;
        };
        self.visit_applied(callee, Input::Decorator(arguments), |counter| {
            counter.visit_expression(callee);
            for argument in arguments {
                counter.visit_argument(argument);
            }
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

    fn may_hold_function(self) -> bool {
        matches!(self, Self::Decorator(_))
            || self.arguments().iter().any(argument_may_hold_function)
    }

    fn outcome_as_table(self) -> Outcome {
        let may_hold_rows = match self {
            Self::Arguments(arguments) | Self::Decorator(arguments) => arguments
                .first()
                .is_some_and(|table| table.as_expression().is_none_or(expression_may_hold_rows)),
            Self::Template(table) => !table.expressions.is_empty(),
        };
        if may_hold_rows {
            Outcome::Runs
        } else {
            Outcome::Stopped
        }
    }

    fn is_options_position(self, position: usize) -> bool {
        let (before, rest) = self.arguments().split_at(position);
        let after = rest.get(1..).unwrap_or_default();
        let function_may_follow =
            matches!(self, Self::Decorator(_)) || after.iter().any(argument_may_hold_function);
        is_inline_function(before.last())
            || is_inline_function(after.first())
            || (function_may_follow && !before.iter().any(argument_may_hold_function))
    }

    fn enabled_option(self, name: &str) -> Option<&'b ObjectProperty<'a>> {
        self.arguments()
            .iter()
            .enumerate()
            .filter(|(position, _)| self.is_options_position(*position))
            .filter_map(|(_, argument)| match inner_expression(argument) {
                Some(Expression::ObjectExpression(options)) => last_property(options, name),
                _ => None,
            })
            .find(|property| is_truthy_literal(&property.value))
    }
}

fn last_property<'a, 'b>(
    options: &'b ObjectExpression<'a>,
    name: &str,
) -> Option<&'b ObjectProperty<'a>> {
    for property in options.properties.iter().rev() {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return None;
        };
        if property.key.is_specific_static_name(name) {
            return Some(property);
        }
        property.key.static_name()?;
    }
    None
}

fn is_inline_function(argument: Option<&Argument<'_>>) -> bool {
    matches!(
        argument.and_then(inner_expression),
        Some(Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_))
    )
}

fn inner_expression<'a, 'b>(argument: &'b Argument<'a>) -> Option<&'b Expression<'a>> {
    argument
        .as_expression()
        .map(Expression::get_inner_expression)
}

fn argument_may_hold_function(argument: &Argument<'_>) -> bool {
    argument
        .as_expression()
        .is_none_or(expression_may_hold_function)
}

fn expression_may_hold_function(expression: &Expression<'_>) -> bool {
    let expression = expression.get_inner_expression();
    match expression {
        Expression::ObjectExpression(object) => {
            object.properties.iter().any(|property| match property {
                ObjectPropertyKind::ObjectProperty(property) => {
                    expression_may_hold_function(&property.value)
                }
                ObjectPropertyKind::SpreadProperty(_) => true,
            })
        }
        Expression::ArrayExpression(array) => {
            array
                .elements
                .iter()
                .any(|element| match element.as_expression() {
                    Some(element) => expression_may_hold_function(element),
                    None => matches!(element, ArrayExpressionElement::SpreadElement(_)),
                })
        }
        Expression::TemplateLiteral(_)
        | Expression::UnaryExpression(_)
        | Expression::UpdateExpression(_)
        | Expression::BinaryExpression(_) => false,
        _ => !expression.is_literal() && !expression.is_undefined(),
    }
}

fn expression_may_hold_rows(table: &Expression<'_>) -> bool {
    let table = table.get_inner_expression();
    match table {
        Expression::ArrayExpression(rows) => rows.elements.iter().any(|row| match row {
            ArrayExpressionElement::SpreadElement(rows) => expression_may_hold_rows(&rows.argument),
            _ => true,
        }),
        Expression::TemplateLiteral(rows) => {
            rows.single_quasi().is_none_or(|text| !text.is_empty())
        }
        _ if table.is_literal() => is_truthy_literal(table),
        _ => !table.is_undefined(),
    }
}

fn is_truthy_literal(value: &Expression<'_>) -> bool {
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

fn outcome_of(mut links: &[Link<'_, '_>]) -> Option<Outcome> {
    let mut outcome = Outcome::Runs;
    while let [Link::Member(name, _), rest @ ..] = links {
        let (link_outcome, rest) = match (modifier_of(name), rest) {
            (Some(Modifier::Fixed(outcome)), rest) => (outcome, rest),
            (Some(Modifier::Table), [Link::Applied(table), rest @ ..]) => {
                (table.outcome_as_table(), rest)
            }
            (Some(Modifier::Condition), [Link::Applied(_), rest @ ..]) => (Outcome::Unknown, rest),
            _ => (Outcome::Unknown, rest),
        };
        outcome = outcome.max(link_outcome);
        links = rest;
    }
    links.is_empty().then_some(outcome)
}

struct Chain<'a, 'b> {
    root: Option<&'a str>,
    start: u32,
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
        Self {
            root,
            start: current.span().start,
            links,
        }
    }

    fn registration(&self) -> Option<(Role, Outcome)> {
        let role = role_of(self.root?)?;
        let (role, links) = match self.links.as_slice() {
            [Link::Member(name, _), links @ ..] if role_of(name) == Some(Role::Group) => {
                (Role::Group, links)
            }
            links => (role, links),
        };
        Some((role, outcome_of(links)?))
    }

    fn continues_a_case(&self) -> bool {
        self.root.and_then(role_of) == Some(Role::Case)
            && self
                .links
                .iter()
                .any(|link| matches!(link, Link::Applied(_)))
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
