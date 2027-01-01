use std::collections::BTreeSet;

use codeint_model::TestCounts;
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, BindingIdentifier, BlockStatement, CallExpression,
    ChainElement, Decorator, Expression, FunctionBody, ImportDeclaration, MemberExpression,
    NewExpression, ObjectExpression, ObjectProperty, ObjectPropertyKind, Program, Statement,
    TaggedTemplateExpression, TemplateLiteral, UnaryExpression, UnaryOperator,
};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::{ParseOptions, Parser};
use oxc_span::GetSpan;

use crate::members::LineIndex;
use crate::{nesting, sfc, source_type};

const FUNCTIONS: [(&str, Role, MarkerKind); 19] = [
    ("it", Role::Case, MarkerKind::None),
    ("test", Role::Case, MarkerKind::None),
    ("specify", Role::Case, MarkerKind::None),
    ("describe", Role::Group, MarkerKind::None),
    ("suite", Role::Group, MarkerKind::None),
    ("context", Role::Group, MarkerKind::None),
    ("bench", Role::Benchmark, MarkerKind::None),
    ("fit", Role::Case, MarkerKind::Focus),
    ("ftest", Role::Case, MarkerKind::Focus),
    ("fspecify", Role::Case, MarkerKind::Focus),
    ("fdescribe", Role::Group, MarkerKind::Focus),
    ("fsuite", Role::Group, MarkerKind::Focus),
    ("fcontext", Role::Group, MarkerKind::Focus),
    ("xit", Role::Case, MarkerKind::Skip),
    ("xtest", Role::Case, MarkerKind::Skip),
    ("xspecify", Role::Case, MarkerKind::Skip),
    ("xdescribe", Role::Group, MarkerKind::Skip),
    ("xsuite", Role::Group, MarkerKind::Skip),
    ("xcontext", Role::Group, MarkerKind::Skip),
];
const MODIFIERS: [(&str, Modifier); 15] = [
    ("concurrent", Modifier::Fixed(Outcome::Runs)),
    ("sequential", Modifier::Fixed(Outcome::Runs)),
    (FOCUS, Modifier::Fixed(Outcome::Runs)),
    ("each", Modifier::Table),
    ("for", Modifier::Table),
    ("skipIf", Modifier::SkipIf),
    ("runIf", Modifier::RunIf),
    (SKIP, Modifier::Fixed(Outcome::Stopped)),
    ("todo", Modifier::Fixed(Outcome::Stopped)),
    ("fails", Modifier::Fixed(Outcome::Stopped)),
    (FIXME, Modifier::Fixed(Outcome::Stopped)),
    ("failing", Modifier::Fixed(Outcome::Unknown)),
    ("shuffle", Modifier::Fixed(Outcome::Unknown)),
    ("serial", Modifier::Fixed(Outcome::Unknown)),
    ("parallel", Modifier::Fixed(Outcome::Unknown)),
];
const STOPPING_OPTIONS: [&str; 4] = [SKIP, "todo", "fails", FIXME];
const FOCUS: &str = "only";
const SKIP: &str = "skip";
const FIXME: &str = "fixme";
const ASSERTION_STARTERS: [&str; 3] = ["soft", "poll", "element"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Case,
    Group,
    Benchmark,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MarkerKind {
    None,
    Focus,
    Skip,
}

#[derive(Clone, Copy)]
enum Modifier {
    Fixed(Outcome),
    Table,
    SkipIf,
    RunIf,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Outcome {
    Runs,
    Unknown,
    Stopped,
}

fn function_info(function: &str) -> Option<(Role, MarkerKind)> {
    FUNCTIONS
        .iter()
        .find_map(|&(name, role, marker)| (name == function).then_some((role, marker)))
}

fn modifier_of(member: &str) -> Option<Modifier> {
    MODIFIERS
        .iter()
        .find_map(|(name, modifier)| (*name == member).then_some(*modifier))
}

fn is_fixed_modifier(member: &str) -> bool {
    matches!(modifier_of(member), Some(Modifier::Fixed(_)))
}

pub(crate) fn count(path: &str, text: &str) -> Option<TestCounts> {
    if sfc::is_sfc(path) {
        return None;
    }
    let source_type = source_type(path).ok()?;
    nesting::check_nesting_depth(text).ok()?;
    let allocator = Allocator::default();
    let options = ParseOptions {
        allow_return_outside_function: true,
        ..ParseOptions::default()
    };
    let parsed = Parser::new(&allocator, text, source_type)
        .with_options(options)
        .parse();
    if !parsed.diagnostics.is_empty() {
        return None;
    }
    let mut counter = Counter {
        counts: TestCounts::default(),
        lines: LineIndex::new(text),
        stopped_groups: 0,
        cases_with_later_function: BTreeSet::new(),
    };
    counter.visit_program(&parsed.program);
    Some(counter.counts)
}

struct Counter {
    counts: TestCounts,
    lines: LineIndex,
    stopped_groups: usize,
    cases_with_later_function: BTreeSet<u32>,
}

impl Counter {
    fn visit_statements<'a>(&mut self, statements: &[Statement<'a>]) {
        let mut returned = false;
        for statement in statements {
            self.visit_statement(statement);
            if !returned && statement_always_returns(statement) {
                returned = true;
                self.stopped_groups += 1;
            }
        }
        if returned {
            self.stopped_groups -= 1;
        }
    }

    fn visit_applied<'a>(
        &mut self,
        callee: &Expression<'a>,
        input: Input<'_, '_>,
        walk_children: impl FnOnce(&mut Self),
    ) {
        let chain = Chain::of(callee);
        self.record_markers(&chain, input);
        let is_template = matches!(input, Input::Template(_));
        self.counts.assertions += usize::from(!is_template && chain.starts_assertion());
        if chain.continues_a_case() && input.may_hold_function() {
            self.cases_with_later_function.insert(chain.start);
        }
        match self.registered(&chain, input) {
            Some((Role::Case, Outcome::Runs, is_direct_table)) => {
                self.count_case(&chain, input, is_direct_table);
            }
            Some((Role::Group, Outcome::Stopped, _)) => {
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
    ) -> Option<(Role, Outcome, bool)> {
        let (role, outcome, is_direct_table) = chain.registration(input)?;
        let option_stopped = !is_direct_table && self.record_option_markers(input);
        let is_stopped = self.stopped_groups > 0 || option_stopped;
        Some((
            role,
            if is_stopped {
                Outcome::Stopped
            } else {
                outcome
            },
            is_direct_table,
        ))
    }

    fn record_option_markers(&mut self, input: Input<'_, '_>) -> bool {
        if let Some(focus) = input.enabled_option(FOCUS) {
            self.record_marker(MarkerKind::Focus, focus.span.start);
        }
        for name in [SKIP, FIXME] {
            if let Some(skip) = input.enabled_option(name) {
                self.record_marker(MarkerKind::Skip, skip.span.start);
            }
        }
        STOPPING_OPTIONS
            .iter()
            .any(|name| input.enabled_option(name).is_some())
    }

    fn count_case(&mut self, chain: &Chain<'_, '_>, input: Input<'_, '_>, is_direct_table: bool) {
        let has_function = if is_direct_table {
            input.direct_table_may_hold_function()
        } else {
            input.may_hold_function() || self.cases_with_later_function.contains(&chain.start)
        };
        if has_function {
            self.counts.cases += 1;
        } else {
            self.counts.calls_without_function += 1;
        }
    }

    fn record_markers(&mut self, chain: &Chain<'_, '_>, input: Input<'_, '_>) {
        if !chain_has_known_test_name(chain) {
            return;
        }
        let mut links = strip_direct_table_suffix(&chain.links, input);
        while let Some(before) = self.consume_marker_link(links) {
            links = before;
        }
        let target = match links {
            [] => chain.root.map(|name| (name, chain.start)),
            [Link::Member(name, start)] if chain.root.and_then(function_info).is_some() => {
                Some((*name, *start))
            }
            _ => None,
        };
        if let Some((name, start)) = target
            && let Some((_, marker)) = function_info(name)
        {
            self.record_marker(marker, start);
        }
    }

    fn consume_marker_link<'s, 'a, 'b>(
        &mut self,
        links: &'s [Link<'a, 'b>],
    ) -> Option<&'s [Link<'a, 'b>]> {
        match links {
            [before @ .., Link::Member(name, start)] if is_fixed_modifier(name) => {
                self.record_member_marker(name, *start);
                Some(before)
            }
            [before @ .., Link::Member(..), Link::Applied(_)] => Some(before),
            _ => None,
        }
    }

    fn record_member_marker(&mut self, name: &str, offset: u32) {
        match name {
            FOCUS => self.record_marker(MarkerKind::Focus, offset),
            SKIP | FIXME => self.record_marker(MarkerKind::Skip, offset),
            _ => {}
        }
    }

    fn record_marker(&mut self, kind: MarkerKind, offset: u32) {
        match kind {
            MarkerKind::None => {}
            MarkerKind::Focus => self.counts.focus_lines.push(self.lines.line_of(offset)),
            MarkerKind::Skip => self.counts.skip_lines.push(self.lines.line_of(offset)),
        }
    }
}

fn chain_has_known_test_name(chain: &Chain<'_, '_>) -> bool {
    chain
        .root
        .into_iter()
        .chain(chain.links.iter().filter_map(Link::member_name))
        .any(|name| function_info(name).is_some())
}

fn strip_direct_table_suffix<'s, 'a, 'b>(
    links: &'s [Link<'a, 'b>],
    input: Input<'_, '_>,
) -> &'s [Link<'a, 'b>] {
    if input.is_direct_table_call()
        && let [before @ .., Link::Member(name, _)] = links
        && matches!(modifier_of(name), Some(Modifier::Table))
    {
        return before;
    }
    links
}

impl<'a> Visit<'a> for Counter {
    fn visit_program(&mut self, program: &Program<'a>) {
        self.visit_statements(&program.body);
    }

    fn visit_function_body(&mut self, body: &FunctionBody<'a>) {
        self.visit_statements(&body.statements);
    }

    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        self.visit_statements(&block.body);
    }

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
        self.counts.binds_a_test_function |= matches!(
            function_info(binding.name.as_str()),
            Some((Role::Case, MarkerKind::None))
        );
    }

    fn visit_decorator(&mut self, decorator: &Decorator<'a>) {
        let expression = decorator.expression.get_inner_expression();
        let Some((Some(Link::Applied(Input::Arguments(arguments))), callee)) =
            last_link(expression)
        else {
            self.visit_applied(expression, Input::Decorator(&[]), |counter| {
                walk::walk_decorator(counter, decorator)
            });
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

fn statement_always_returns(statement: &Statement<'_>) -> bool {
    match statement {
        Statement::ReturnStatement(_) => true,
        Statement::BlockStatement(block) => block.body.iter().any(statement_always_returns),
        Statement::IfStatement(if_stmt) => if_statement_always_returns(if_stmt),
        _ => false,
    }
}

fn if_statement_always_returns(if_stmt: &oxc_ast::ast::IfStatement<'_>) -> bool {
    if is_truthy_literal(&if_stmt.test) {
        return statement_always_returns(&if_stmt.consequent);
    }
    if is_falsy_literal(&if_stmt.test) {
        return if_stmt
            .alternate
            .as_ref()
            .is_some_and(statement_always_returns);
    }
    if_stmt.alternate.as_ref().is_some_and(|alternate| {
        statement_always_returns(&if_stmt.consequent) && statement_always_returns(alternate)
    })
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

    fn is_direct_table_call(self) -> bool {
        !matches!(self, Self::Template(_)) && self.arguments().len() >= 3
    }

    fn direct_table_may_hold_function(self) -> bool {
        self.arguments()
            .get(2..)
            .is_some_and(|rest| rest.iter().any(argument_may_hold_function))
    }

    fn outcome_as_direct_table(self) -> Outcome {
        let may_hold_rows = self
            .arguments()
            .get(1)
            .is_some_and(|table| table.as_expression().is_none_or(direct_table_may_hold_rows));
        if may_hold_rows {
            Outcome::Runs
        } else {
            Outcome::Stopped
        }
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

    fn outcome_as_skip_if(self) -> Outcome {
        let always_skips = self
            .arguments()
            .first()
            .and_then(Argument::as_expression)
            .is_some_and(is_truthy_literal);
        if always_skips {
            Outcome::Stopped
        } else {
            Outcome::Unknown
        }
    }

    fn outcome_as_run_if(self) -> Outcome {
        if matches!(self, Self::Template(_)) {
            return Outcome::Unknown;
        }
        let always_skips = match self.arguments().first() {
            None => true,
            Some(arg) => arg.as_expression().is_some_and(is_falsy_literal),
        };
        if always_skips {
            Outcome::Stopped
        } else {
            Outcome::Unknown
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

fn direct_table_may_hold_rows(table: &Expression<'_>) -> bool {
    match table.get_inner_expression() {
        Expression::ObjectExpression(rows) => !rows.properties.is_empty(),
        _ => expression_may_hold_rows(table),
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
    literal_truthiness(value) == Some(true)
}

fn is_falsy_literal(value: &Expression<'_>) -> bool {
    literal_truthiness(value) == Some(false)
}

fn literal_truthiness(mut value: &Expression<'_>) -> Option<bool> {
    let mut negate = false;
    loop {
        value = value.get_inner_expression();
        match value {
            Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::LogicalNot => {
                negate = !negate;
                value = &unary.argument;
            }
            _ => break,
        }
    }
    let truthy = atom_truthiness(value)?;
    Some(if negate { !truthy } else { truthy })
}

fn is_nonzero_number(value: f64) -> bool {
    value != 0.0 && !value.is_nan()
}

fn atom_truthiness(value: &Expression<'_>) -> Option<bool> {
    match value {
        Expression::UnaryExpression(unary) => unary_literal_truthiness(unary),
        _ if value.is_undefined() || value.is_nan() => Some(false),
        _ => literal_atom_truthiness(value),
    }
}

fn literal_atom_truthiness(value: &Expression<'_>) -> Option<bool> {
    match value {
        Expression::BooleanLiteral(value) => Some(value.value),
        Expression::NumericLiteral(value) => Some(is_nonzero_number(value.value)),
        Expression::BigIntLiteral(value) => Some(!value.is_zero()),
        Expression::StringLiteral(value) => Some(!value.value.is_empty()),
        Expression::TemplateLiteral(value) => value.single_quasi().map(|text| !text.is_empty()),
        Expression::NullLiteral(_) => Some(false),
        _ => None,
    }
}

fn unary_literal_truthiness(unary: &UnaryExpression<'_>) -> Option<bool> {
    if unary.operator == UnaryOperator::Void {
        return Some(false);
    }
    unary_numeric_truthiness(unary)
}

fn unary_numeric_truthiness(mut current: &UnaryExpression<'_>) -> Option<bool> {
    let mut allow_bigint = true;
    loop {
        match current.operator {
            UnaryOperator::UnaryPlus => allow_bigint = false,
            UnaryOperator::UnaryNegation => {}
            _ => return None,
        }
        match current.argument.get_inner_expression() {
            Expression::UnaryExpression(inner) => current = inner,
            expr => return numeric_operand_truthiness(expr, allow_bigint),
        }
    }
}

fn numeric_operand_truthiness(value: &Expression<'_>, allow_bigint: bool) -> Option<bool> {
    match value {
        Expression::NumericLiteral(value) => Some(is_nonzero_number(value.value)),
        Expression::BigIntLiteral(value) if allow_bigint => Some(!value.is_zero()),
        _ => value.is_nan().then_some(false),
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

fn outcome_of(mut links: &[Link<'_, '_>], input: Input<'_, '_>) -> Option<(Outcome, bool)> {
    let mut outcome = Outcome::Runs;
    let mut is_direct_table = false;
    while let [Link::Member(name, _), rest @ ..] = links {
        let (link_outcome, rest) = match (modifier_of(name), rest) {
            (Some(Modifier::Fixed(outcome)), rest) => (outcome, rest),
            (Some(Modifier::Table), [Link::Applied(table), rest @ ..]) => {
                (table.outcome_as_table(), rest)
            }
            (Some(Modifier::Table), []) if input.is_direct_table_call() => {
                is_direct_table = true;
                (input.outcome_as_direct_table(), rest)
            }
            (Some(Modifier::SkipIf), [Link::Applied(args), rest @ ..]) => {
                (args.outcome_as_skip_if(), rest)
            }
            (Some(Modifier::RunIf), [Link::Applied(args), rest @ ..]) => {
                (args.outcome_as_run_if(), rest)
            }
            (None, [Link::Applied(_), rest @ ..]) => (Outcome::Unknown, rest),
            _ => return None,
        };
        outcome = outcome.max(link_outcome);
        links = rest;
    }
    links.is_empty().then_some((outcome, is_direct_table))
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

    fn registration(&self, input: Input<'_, '_>) -> Option<(Role, Outcome, bool)> {
        let (root_role, root_marker) = function_info(self.root?)?;
        let root_outcome = marker_outcome(root_marker, Outcome::Runs);
        let member = match self.links.as_slice() {
            [Link::Member(name, _), links @ ..] => {
                function_info(name).map(|(role, marker)| (role, marker, links))
            }
            _ => None,
        };
        match member {
            Some((Role::Group, marker, links)) => {
                let (outcome, is_direct_table) = outcome_of(links, input)?;
                let member_outcome = marker_outcome(marker, Outcome::Runs);
                Some((
                    Role::Group,
                    root_outcome.max(member_outcome).max(outcome),
                    is_direct_table,
                ))
            }
            Some((role, marker, links)) => {
                let (outcome, is_direct_table) = outcome_of(links, input)?;
                let member_outcome = marker_outcome(marker, Outcome::Unknown);
                Some((
                    role,
                    root_outcome
                        .max(member_outcome)
                        .max(outcome)
                        .max(Outcome::Unknown),
                    is_direct_table,
                ))
            }
            None => {
                let (outcome, is_direct_table) = outcome_of(&self.links, input)?;
                Some((root_role, root_outcome.max(outcome), is_direct_table))
            }
        }
    }

    fn continues_a_case(&self) -> bool {
        matches!(
            self.root.and_then(function_info),
            Some((Role::Case, MarkerKind::None | MarkerKind::Focus))
        ) && self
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

fn marker_outcome(marker: MarkerKind, default: Outcome) -> Outcome {
    if marker == MarkerKind::Skip {
        Outcome::Stopped
    } else {
        default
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
