use std::ops::Range;

use codeint_model::RepoPath;
use oxc_ast::ast::{
    Argument, CallExpression, Declaration, Expression, FormalParameters, FunctionBody, Statement,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::{GetSpan, Span};

use super::reach::{Reach, reach_of};
use super::script::{Script, has_only_side_effects, is_plain_function, read_program, text_of};

const SETUP_CODE: &str = "its Test file runs setup code outside the test";
const CASES: [&str; 6] = ["it", "test", "specify", "fit", "xit", "xtest"];
const GROUPS: [&str; 5] = ["describe", "context", "suite", "fdescribe", "xdescribe"];
const ASSERTIONS: [&str; 2] = ["expect", "assert"];
const MODIFIERS: [&str; 8] = [
    "only",
    "skip",
    "todo",
    "each",
    "concurrent",
    "sequential",
    "failing",
    "fails",
];
const MATCHERS: [&str; 33] = [
    "not",
    "resolves",
    "rejects",
    "toBe",
    "toBeCloseTo",
    "toBeDefined",
    "toBeFalsy",
    "toBeGreaterThan",
    "toBeGreaterThanOrEqual",
    "toBeInstanceOf",
    "toBeLessThan",
    "toBeLessThanOrEqual",
    "toBeNaN",
    "toBeNull",
    "toBeTruthy",
    "toBeTypeOf",
    "toBeUndefined",
    "toContain",
    "toContainEqual",
    "toEqual",
    "toHaveLength",
    "toHaveProperty",
    "toMatch",
    "toMatchObject",
    "toStrictEqual",
    "toThrow",
    "toThrowError",
    "equal",
    "notEqual",
    "strictEqual",
    "deepEqual",
    "deepStrictEqual",
    "throws",
];
pub(super) const RUNNERS: [&str; 4] = ["vitest", "@jest/globals", "bun:test", "node:test"];

pub(super) fn is_test_primitive(name: &str) -> bool {
    CASES.contains(&name) || GROUPS.contains(&name) || ASSERTIONS.contains(&name)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TestCall {
    Case,
    Group,
    Assertion,
}

pub(super) struct TestItem {
    pub(super) span: Range<usize>,
    pub(super) title: String,
    pub(super) code: String,
    pub(super) case: Option<usize>,
    pub(super) reach: Reach,
    pub(super) setup: Option<String>,
}

pub(super) struct TestFile {
    pub(super) script: Script,
    pub(super) cases: Vec<TestItem>,
    pub(super) assertions: Vec<TestItem>,
}

impl TestFile {
    pub(super) fn read(path: &RepoPath, text: &str) -> Option<TestFile> {
        let script = Script::read_module(path, text)?;
        read_program(path, text, |program, _| {
            let mut collector = TestCollector {
                text,
                titles: Vec::new(),
                setup: setup_of(&program.body),
                case: None,
                cases: Vec::new(),
                assertions: Vec::new(),
            };
            collector.visit_program(program);
            TestFile {
                script,
                cases: collector.cases,
                assertions: collector.assertions,
            }
        })
    }
}

struct TestCollector<'t> {
    text: &'t str,
    titles: Vec<String>,
    setup: Option<String>,
    case: Option<usize>,
    cases: Vec<TestItem>,
    assertions: Vec<TestItem>,
}

impl TestCollector<'_> {
    fn code(&self, span: Span) -> String {
        self.text[span.start as usize..span.end as usize]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn title_of(&self, call: &CallExpression<'_>) -> String {
        call.arguments
            .first()
            .map(|title| self.code(title.span()))
            .unwrap_or_default()
    }

    fn item(&self, call: &CallExpression<'_>) -> TestItem {
        TestItem {
            span: call.span.start as usize..call.span.end as usize,
            title: [self.titles.as_slice(), &[self.title_of(call)]]
                .concat()
                .join("\n"),
            code: self.code(call.span),
            case: self.case,
            reach: reach_of(call.span, |walker| walker.visit_call_expression(call)),
            setup: self.setup.clone(),
        }
    }

    fn enter_group(&mut self, call: &CallExpression<'_>) {
        let outer_setup = self.setup.clone();
        self.titles.push(self.title_of(call));
        if self.setup.is_none() {
            self.setup = callback(call).and_then(|callback| callback.setup());
        }
        walk::walk_call_expression(self, call);
        self.titles.pop();
        self.setup = outer_setup;
    }

    fn enter_assertion(&mut self, call: &CallExpression<'_>) {
        let mut assertion = self.item(call);
        let custom = custom_matcher(call);
        if let Some(case) = self.case {
            let case = &mut self.cases[case];
            case.setup = case.setup.take().or_else(|| custom.clone());
        } else {
            assertion.setup =
                Some("it is not inside a test case that codeint recognizes".to_owned());
        }
        assertion.setup = assertion.setup.or(custom);
        self.assertions.push(assertion);
    }

    fn enter_case(&mut self, call: &CallExpression<'_>) {
        let mut case = self.item(call);
        if case.setup.is_none() && !is_parameterized(call) {
            case.setup = callback(call)
                .filter(Callback::takes_values)
                .map(|_| "the test runner passes values to it".to_owned());
        }
        let outer = self.case.replace(self.cases.len());
        self.cases.push(case);
        walk::walk_call_expression(self, call);
        self.case = outer;
    }
}

impl<'a> Visit<'a> for TestCollector<'_> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        match classify(call) {
            Some(TestCall::Assertion) => self.enter_assertion(call),
            Some(TestCall::Group) => self.enter_group(call),
            Some(TestCall::Case) => self.enter_case(call),
            None => walk::walk_call_expression(self, call),
        }
    }
}

fn setup_of(statements: &[Statement<'_>]) -> Option<String> {
    statements.iter().find_map(|statement| match statement {
        Statement::ImportDeclaration(import) if has_only_side_effects(import) => Some(format!(
            "its Test file imports `{}` for its side effects",
            text_of(&import.source)
        )),
        Statement::ImportDeclaration(_) => None,
        _ if is_inert(statement) => None,
        _ => Some(SETUP_CODE.to_owned()),
    })
}

fn is_test_or_group(expression: &Expression<'_>) -> bool {
    matches!(
        expression,
        Expression::CallExpression(call)
            if matches!(classify(call), Some(TestCall::Case | TestCall::Group))
    )
}

fn is_inert(statement: &Statement<'_>) -> bool {
    if let Statement::ExpressionStatement(expression) = statement {
        return is_test_or_group(&expression.expression);
    }
    match statement.as_declaration() {
        Some(
            Declaration::FunctionDeclaration(_)
            | Declaration::TSTypeAliasDeclaration(_)
            | Declaration::TSInterfaceDeclaration(_),
        ) => true,
        Some(Declaration::VariableDeclaration(variables)) => {
            variables.declarations.iter().all(|declarator| {
                declarator
                    .init
                    .as_ref()
                    .is_none_or(|init| init.is_literal() || is_plain_function(&declarator.id, init))
            })
        }
        _ => false,
    }
}

fn members_and_root<'a>(call: &CallExpression<'a>) -> Option<(Vec<&'a str>, &'a str)> {
    let mut members = Vec::new();
    let mut current = &call.callee;
    loop {
        current = match current {
            Expression::Identifier(root) => return Some((members, root.name.as_str())),
            Expression::StaticMemberExpression(member) => {
                members.push(member.property.name.as_str());
                &member.object
            }
            Expression::CallExpression(inner) => &inner.callee,
            _ => return None,
        };
    }
}

fn classify(call: &CallExpression<'_>) -> Option<TestCall> {
    let (members, root) = members_and_root(call)?;
    if ASSERTIONS.contains(&root) {
        return Some(TestCall::Assertion);
    }
    if !members.iter().all(|member| MODIFIERS.contains(member)) {
        return None;
    }
    if CASES.contains(&root) {
        Some(TestCall::Case)
    } else {
        GROUPS.contains(&root).then_some(TestCall::Group)
    }
}

fn custom_matcher(call: &CallExpression<'_>) -> Option<String> {
    let (members, _) = members_and_root(call)?;
    let custom = members.iter().find(|member| !MATCHERS.contains(member))?;
    Some(format!(
        "it uses the matcher `{custom}`, which codeint does not know"
    ))
}

fn is_parameterized(call: &CallExpression<'_>) -> bool {
    members_and_root(call).is_some_and(|(members, _)| members.contains(&"each"))
}

struct Callback<'b, 'a> {
    params: &'b FormalParameters<'a>,
    statements: &'b [Statement<'a>],
    result: Option<&'b Expression<'a>>,
}

impl Callback<'_, '_> {
    fn takes_values(&self) -> bool {
        !self.params.items.is_empty() || self.params.rest.is_some()
    }

    fn setup(&self) -> Option<String> {
        match self.result {
            Some(result) if !is_test_or_group(result) => Some(SETUP_CODE.to_owned()),
            _ => setup_of(self.statements),
        }
    }
}

fn callback<'b, 'a>(call: &'b CallExpression<'a>) -> Option<Callback<'b, 'a>> {
    call.arguments.iter().find_map(|argument| match argument {
        Argument::ArrowFunctionExpression(arrow) => Some(Callback {
            params: &arrow.params,
            statements: statements_of(arrow.body.as_function_body()),
            result: arrow.body.as_expression(),
        }),
        Argument::FunctionExpression(function) => Some(Callback {
            params: &function.params,
            statements: statements_of(function.body.as_deref()),
            result: None,
        }),
        _ => None,
    })
}

fn statements_of<'b, 'a>(body: Option<&'b FunctionBody<'a>>) -> &'b [Statement<'a>] {
    body.map_or(&[], |body| body.statements.as_slice())
}
