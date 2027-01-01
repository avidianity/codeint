use std::collections::BTreeSet;

use codeint_model::TestCounts;
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, BindingIdentifier, BlockStatement, CallExpression,
    ChainElement, Declaration, Decorator, ExportDefaultDeclarationKind, Expression, FunctionBody,
    ImportDeclaration, MemberExpression, NewExpression, ObjectExpression, ObjectProperty,
    ObjectPropertyKind, Program, Statement, TSType, TSTypeParameterInstantiation,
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
            if returned && is_hoisted_function_declaration(statement) {
                self.stopped_groups -= 1;
                self.visit_statement(statement);
                self.stopped_groups += 1;
                continue;
            }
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

    fn visit_call_spine<'a, 'b>(
        &mut self,
        input: Input<'a, 'b>,
        type_arguments: Option<&'b TSTypeParameterInstantiation<'a>>,
        callee: &'b Expression<'a>,
    ) {
        self.visit_spine(
            SpineNode::Call {
                input,
                type_arguments,
                link_len: 0,
            },
            callee,
        );
    }

    fn visit_spine<'a, 'b>(&mut self, initial: SpineNode<'a, 'b>, next_expr: &'b Expression<'a>) {
        let (spine, nodes, root_expr) = ChainSpine::collect(initial, next_expr);
        let mut emitted_markers = vec![false; spine.links.len()];
        let mut node_stopped = vec![false; nodes.len()];
        let mut reached = nodes.len();
        let mut visit_root = true;
        for (index, node) in nodes.iter().enumerate() {
            match node {
                SpineNode::Call {
                    input, link_len, ..
                } => {
                    if self.enter_applied_in_spine(&spine, *link_len, *input, &mut emitted_markers)
                    {
                        self.stopped_groups += 1;
                        node_stopped[index] = true;
                    }
                }
                SpineNode::Member { link_len, .. } if spine.is_assert_object(*link_len) => {
                    self.counts.assertions += 1;
                    reached = index + 1;
                    visit_root = false;
                    break;
                }
                _ => {}
            }
        }
        if visit_root {
            self.visit_expression(root_expr);
        }
        for index in (0..reached).rev() {
            self.visit_spine_side_children(&nodes[index]);
            if node_stopped[index] {
                self.stopped_groups -= 1;
            }
        }
    }

    fn visit_spine_side_children<'a>(&mut self, node: &SpineNode<'a, '_>) {
        match node {
            SpineNode::Call {
                input,
                type_arguments,
                ..
            } => {
                if let Some(type_arguments) = type_arguments {
                    self.visit_ts_type_parameter_instantiation(type_arguments);
                }
                match input {
                    Input::Arguments(arguments) | Input::Decorator(arguments) => {
                        for argument in *arguments {
                            self.visit_argument(argument);
                        }
                    }
                    Input::Template(template) => self.visit_template_literal(template),
                }
            }
            SpineNode::Member {
                computed: Some(expression),
                ..
            } => self.visit_expression(expression),
            SpineNode::TypeAnnotation(ty) => self.visit_ts_type(ty),
            SpineNode::TypeInstantiation(type_arguments) => {
                self.visit_ts_type_parameter_instantiation(type_arguments);
            }
            SpineNode::Member { computed: None, .. } => {}
        }
    }

    fn enter_applied_in_spine(
        &mut self,
        spine: &ChainSpine<'_, '_>,
        link_len: usize,
        input: Input<'_, '_>,
        emitted_markers: &mut [bool],
    ) -> bool {
        self.record_markers(spine, link_len, input, emitted_markers);
        let is_template = matches!(input, Input::Template(_));
        self.counts.assertions += usize::from(!is_template && spine.starts_assertion(link_len));
        if spine.continues_a_case(link_len) && input.may_hold_function() {
            self.cases_with_later_function.insert(spine.start);
        }
        match self.registered(spine, link_len, input) {
            Some((Role::Case, Outcome::Runs, is_direct_table)) => {
                self.count_case(spine, input, is_direct_table);
                false
            }
            Some((Role::Group, Outcome::Stopped, _)) => true,
            _ => false,
        }
    }

    fn registered(
        &mut self,
        spine: &ChainSpine<'_, '_>,
        link_len: usize,
        input: Input<'_, '_>,
    ) -> Option<(Role, Outcome, bool)> {
        let (role, outcome, is_direct_table) = spine.registration(link_len, input)?;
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

    fn count_case(
        &mut self,
        spine: &ChainSpine<'_, '_>,
        input: Input<'_, '_>,
        is_direct_table: bool,
    ) {
        let has_function = if is_direct_table {
            input.direct_table_may_hold_function()
        } else {
            input.may_hold_function() || self.cases_with_later_function.contains(&spine.start)
        };
        if has_function {
            self.counts.cases += 1;
        } else {
            self.counts.calls_without_function += 1;
        }
    }

    fn record_markers(
        &mut self,
        spine: &ChainSpine<'_, '_>,
        link_len: usize,
        input: Input<'_, '_>,
        emitted_markers: &mut [bool],
    ) {
        if !spine.has_known_test_name(link_len) {
            return;
        }
        let mut pos = strip_direct_table_suffix_len(&spine.links[..link_len], input);
        let stop_len = loop {
            match spine.marker_steps[pos] {
                MarkerStep::Stop(stop) => break stop,
                MarkerStep::Emit { kind, offset, next } => {
                    if emitted_markers[next] {
                        return;
                    }
                    emitted_markers[next] = true;
                    self.record_marker(kind, offset);
                    pos = next;
                }
            }
        };
        let target = match &spine.links[..stop_len] {
            [] => spine.root.map(|name| (name, spine.start)),
            [Link::Member(name, start)] if spine.root.and_then(function_info).is_some() => {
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

    fn record_marker(&mut self, kind: MarkerKind, offset: u32) {
        match kind {
            MarkerKind::None => {}
            MarkerKind::Focus => self.counts.focus_lines.push(self.lines.line_of(offset)),
            MarkerKind::Skip => self.counts.skip_lines.push(self.lines.line_of(offset)),
        }
    }
}

fn member_marker_kind(name: &str) -> MarkerKind {
    match name {
        FOCUS => MarkerKind::Focus,
        SKIP | FIXME => MarkerKind::Skip,
        _ => MarkerKind::None,
    }
}

fn strip_direct_table_suffix_len(links: &[Link<'_, '_>], input: Input<'_, '_>) -> usize {
    if input.is_direct_table_call()
        && let [before @ .., Link::Member(name, _)] = links
        && matches!(modifier_of(name), Some(Modifier::Table))
    {
        return before.len();
    }
    links.len()
}

fn computed_property_expr<'a, 'b>(member: &'b MemberExpression<'a>) -> Option<&'b Expression<'a>> {
    match member {
        MemberExpression::ComputedMemberExpression(member) => Some(&member.expression),
        _ => None,
    }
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
        self.visit_call_spine(
            Input::Arguments(&call.arguments),
            call.type_arguments.as_deref(),
            &call.callee,
        );
    }

    fn visit_new_expression(&mut self, call: &NewExpression<'a>) {
        self.visit_call_spine(
            Input::Arguments(&call.arguments),
            call.type_arguments.as_deref(),
            &call.callee,
        );
    }

    fn visit_tagged_template_expression(&mut self, call: &TaggedTemplateExpression<'a>) {
        self.visit_call_spine(
            Input::Template(&call.quasi),
            call.type_arguments.as_deref(),
            &call.tag,
        );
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
            self.visit_call_spine(Input::Decorator(&[]), None, &decorator.expression);
            return;
        };
        self.visit_call_spine(Input::Decorator(arguments), None, callee);
    }

    fn visit_member_expression(&mut self, member: &MemberExpression<'a>) {
        self.visit_spine(
            SpineNode::Member {
                computed: computed_property_expr(member),
                link_len: 0,
            },
            member.object(),
        );
    }
}

fn is_hoisted_function_declaration(statement: &Statement<'_>) -> bool {
    match statement {
        Statement::FunctionDeclaration(_) => true,
        Statement::ExportDeclaration(decl) => {
            matches!(decl.declaration, Declaration::FunctionDeclaration(_))
        }
        Statement::ExportDefaultDeclaration(decl) => {
            matches!(
                decl.declaration,
                ExportDefaultDeclarationKind::FunctionDeclaration(_)
            )
        }
        _ => false,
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

enum SpineNode<'a, 'b> {
    Call {
        input: Input<'a, 'b>,
        type_arguments: Option<&'b TSTypeParameterInstantiation<'a>>,
        link_len: usize,
    },
    Member {
        computed: Option<&'b Expression<'a>>,
        link_len: usize,
    },
    TypeAnnotation(&'b TSType<'a>),
    TypeInstantiation(&'b TSTypeParameterInstantiation<'a>),
}

impl SpineNode<'_, '_> {
    fn finalize_link_len(&mut self, total_links: usize) {
        match self {
            Self::Call { link_len, .. } | Self::Member { link_len, .. } => {
                *link_len = total_links - *link_len;
            }
            Self::TypeAnnotation(_) | Self::TypeInstantiation(_) => {}
        }
    }
}

#[derive(Clone, Copy)]
enum MarkerStep {
    Stop(usize),
    Emit {
        kind: MarkerKind,
        offset: u32,
        next: usize,
    },
}

struct ChainSpine<'a, 'b> {
    root: Option<&'a str>,
    start: u32,
    links: Vec<Link<'a, 'b>>,
    first_applied: usize,
    first_test_name: usize,
    member_info: Option<(Role, MarkerKind)>,
    prefix_outcomes: Vec<Option<Outcome>>,
    marker_steps: Vec<MarkerStep>,
}

impl<'a, 'b> ChainSpine<'a, 'b> {
    fn collect(
        initial: SpineNode<'a, 'b>,
        first_expr: &'b Expression<'a>,
    ) -> (Self, Vec<SpineNode<'a, 'b>>, &'b Expression<'a>) {
        let mut nodes = vec![initial];
        let mut links = Vec::new();
        let mut current = first_expr;
        loop {
            current = unwrap_spine_wrappers(current, &mut nodes);
            let Some((link, node, inner)) = peel_spine_step(current, links.len()) else {
                break;
            };
            links.extend(link);
            if let Some(node) = node {
                nodes.push(node);
            }
            current = inner;
        }
        links.reverse();
        let total_links = links.len();
        for node in &mut nodes {
            node.finalize_link_len(total_links);
        }
        let root = match current {
            Expression::Identifier(root) => Some(root.name.as_str()),
            _ => None,
        };
        let spine = Self::from_parts(root, current.span().start, links);
        (spine, nodes, current)
    }

    fn from_parts(root: Option<&'a str>, start: u32, links: Vec<Link<'a, 'b>>) -> Self {
        let first_applied = links
            .iter()
            .position(|link| matches!(link, Link::Applied(_)))
            .unwrap_or(usize::MAX);
        let first_test_name = if root.and_then(function_info).is_some() {
            0
        } else {
            links
                .iter()
                .position(|link| link.member_name().and_then(function_info).is_some())
                .map_or(usize::MAX, |index| index + 1)
        };
        let (member_info, prefix_outcomes) = build_prefix_outcomes(root, &links);
        let marker_steps = build_marker_steps(&links);
        Self {
            root,
            start,
            links,
            first_applied,
            first_test_name,
            member_info,
            prefix_outcomes,
            marker_steps,
        }
    }

    fn has_known_test_name(&self, link_len: usize) -> bool {
        self.first_test_name <= link_len
    }

    fn outcome_at(&self, link_len: usize, input: Input<'_, '_>) -> Option<(Outcome, bool)> {
        if link_len == 0 {
            return Some((Outcome::Runs, false));
        }
        if let Some(outcome) = self.prefix_outcomes[link_len] {
            return Some((outcome, false));
        }
        let start_idx = usize::from(self.member_info.is_some());
        if link_len > start_idx
            && input.is_direct_table_call()
            && matches!(
                self.links[link_len - 1],
                Link::Member(name, _) if matches!(modifier_of(name), Some(Modifier::Table))
            )
            && let Some(prev_outcome) = self.prefix_outcomes[link_len - 1]
        {
            return Some((prev_outcome.max(input.outcome_as_direct_table()), true));
        }
        None
    }

    fn registration(&self, link_len: usize, input: Input<'_, '_>) -> Option<(Role, Outcome, bool)> {
        let (root_role, root_marker) = function_info(self.root?)?;
        let root_outcome = marker_outcome(root_marker, Outcome::Runs);
        let (outcome, is_direct_table) = self.outcome_at(link_len, input)?;
        match self.member_info.filter(|_| link_len >= 1) {
            Some((Role::Group, marker)) => {
                let member_outcome = marker_outcome(marker, Outcome::Runs);
                Some((
                    Role::Group,
                    root_outcome.max(member_outcome).max(outcome),
                    is_direct_table,
                ))
            }
            Some((role, marker)) => {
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
            None => Some((root_role, root_outcome.max(outcome), is_direct_table)),
        }
    }

    fn continues_a_case(&self, link_len: usize) -> bool {
        matches!(
            self.root.and_then(function_info),
            Some((Role::Case, MarkerKind::None | MarkerKind::Focus))
        ) && self.first_applied < link_len
    }

    fn starts_assertion(&self, link_len: usize) -> bool {
        match (self.root, &self.links[..link_len]) {
            (Some("assert" | "expect"), []) => true,
            (Some("expect"), [Link::Member(starter, _)]) => ASSERTION_STARTERS.contains(starter),
            _ => false,
        }
    }

    fn is_assert_object(&self, link_len: usize) -> bool {
        self.root == Some("assert") && self.first_applied >= link_len
    }
}

fn unwrap_spine_wrappers<'a, 'b>(
    mut expression: &'b Expression<'a>,
    nodes: &mut Vec<SpineNode<'a, 'b>>,
) -> &'b Expression<'a> {
    loop {
        match expression {
            Expression::ParenthesizedExpression(inner) => expression = &inner.expression,
            Expression::TSNonNullExpression(inner) => expression = &inner.expression,
            Expression::TSAsExpression(inner) => {
                nodes.push(SpineNode::TypeAnnotation(&inner.type_annotation));
                expression = &inner.expression;
            }
            Expression::TSSatisfiesExpression(inner) => {
                nodes.push(SpineNode::TypeAnnotation(&inner.type_annotation));
                expression = &inner.expression;
            }
            Expression::TSTypeAssertion(inner) => {
                nodes.push(SpineNode::TypeAnnotation(&inner.type_annotation));
                expression = &inner.expression;
            }
            Expression::TSInstantiationExpression(inner) => {
                nodes.push(SpineNode::TypeInstantiation(&inner.type_arguments));
                expression = &inner.expression;
            }
            _ => return expression,
        }
    }
}

fn peel_spine_step<'a, 'b>(
    expression: &'b Expression<'a>,
    pushed_links: usize,
) -> Option<(
    Option<Link<'a, 'b>>,
    Option<SpineNode<'a, 'b>>,
    &'b Expression<'a>,
)> {
    let next_depth = pushed_links + 1;
    match expression {
        Expression::CallExpression(call) => Some(peel_call_step(call, next_depth)),
        Expression::NewExpression(call) => Some((
            Some(Link::Applied(Input::Arguments(&call.arguments))),
            Some(SpineNode::Call {
                input: Input::Arguments(&call.arguments),
                type_arguments: call.type_arguments.as_deref(),
                link_len: next_depth,
            }),
            &call.callee,
        )),
        Expression::TaggedTemplateExpression(call) => Some((
            Some(Link::Applied(Input::Template(&call.quasi))),
            Some(SpineNode::Call {
                input: Input::Template(&call.quasi),
                type_arguments: call.type_arguments.as_deref(),
                link_len: next_depth,
            }),
            &call.tag,
        )),
        Expression::ChainExpression(chain) => match &chain.expression {
            ChainElement::CallExpression(call) => Some(peel_call_step(call, next_depth)),
            ChainElement::TSNonNullExpression(inner) => Some((None, None, &inner.expression)),
            element => element
                .as_member_expression()
                .map(|member| peel_member_step(member, next_depth)),
        },
        _ => expression
            .as_member_expression()
            .map(|member| peel_member_step(member, next_depth)),
    }
}

fn peel_call_step<'a, 'b>(
    call: &'b CallExpression<'a>,
    next_depth: usize,
) -> (
    Option<Link<'a, 'b>>,
    Option<SpineNode<'a, 'b>>,
    &'b Expression<'a>,
) {
    (
        Some(Link::Applied(Input::Arguments(&call.arguments))),
        Some(SpineNode::Call {
            input: Input::Arguments(&call.arguments),
            type_arguments: call.type_arguments.as_deref(),
            link_len: next_depth,
        }),
        &call.callee,
    )
}

fn peel_member_step<'a, 'b>(
    member: &'b MemberExpression<'a>,
    next_depth: usize,
) -> (
    Option<Link<'a, 'b>>,
    Option<SpineNode<'a, 'b>>,
    &'b Expression<'a>,
) {
    (
        Some(Link::member(member)),
        Some(SpineNode::Member {
            computed: computed_property_expr(member),
            link_len: next_depth,
        }),
        member.object(),
    )
}

fn build_prefix_outcomes(
    root: Option<&str>,
    links: &[Link<'_, '_>],
) -> (Option<(Role, MarkerKind)>, Vec<Option<Outcome>>) {
    if root.and_then(function_info).is_none() {
        return (None, Vec::new());
    }
    let member_info = match links.first() {
        Some(Link::Member(name, _)) => function_info(name),
        _ => None,
    };
    let start_idx = usize::from(member_info.is_some());
    let mut outcomes = vec![None; links.len() + 1];
    outcomes[0] = Some(Outcome::Runs);
    let mut idx = start_idx;
    let mut current = Outcome::Runs;
    outcomes[idx] = Some(current);
    while let [Link::Member(name, _), rest @ ..] = &links[idx..] {
        let (link_outcome, step) = match (modifier_of(name), rest) {
            (Some(Modifier::Fixed(o)), _) => (o, 1),
            (Some(Modifier::Table), [Link::Applied(table), ..]) => (table.outcome_as_table(), 2),
            (Some(Modifier::SkipIf), [Link::Applied(args), ..]) => (args.outcome_as_skip_if(), 2),
            (Some(Modifier::RunIf), [Link::Applied(args), ..]) => (args.outcome_as_run_if(), 2),
            (None, [Link::Applied(_), ..]) => (Outcome::Unknown, 2),
            _ => break,
        };
        current = current.max(link_outcome);
        idx += step;
        outcomes[idx] = Some(current);
    }
    (member_info, outcomes)
}

fn build_marker_steps(links: &[Link<'_, '_>]) -> Vec<MarkerStep> {
    let mut steps = Vec::with_capacity(links.len() + 1);
    steps.push(MarkerStep::Stop(0));
    for pos in 1..=links.len() {
        let step = match &links[..pos] {
            [.., Link::Member(name, offset)] if is_fixed_modifier(name) => {
                let kind = member_marker_kind(name);
                if kind == MarkerKind::None {
                    steps[pos - 1]
                } else {
                    MarkerStep::Emit {
                        kind,
                        offset: *offset,
                        next: pos - 1,
                    }
                }
            }
            [.., Link::Member(..), Link::Applied(_)] => steps[pos - 2],
            _ => MarkerStep::Stop(pos),
        };
        steps.push(step);
    }
    steps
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
