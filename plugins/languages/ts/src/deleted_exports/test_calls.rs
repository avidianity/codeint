use oxc_ast::ast::{Argument, CallExpression, Expression, FunctionBody};
use oxc_span::GetSpan;

const CASE_ROOTS: [&str; 9] = [
    "it", "test", "specify", "fit", "xit", "ftest", "xtest", "fspecify", "xspecify",
];
const GROUP_ROOTS: [&str; 7] = [
    "describe",
    "context",
    "suite",
    "fdescribe",
    "xdescribe",
    "fcontext",
    "xcontext",
];
const MODIFIERS: [&str; 20] = [
    "only",
    "skip",
    "each",
    "for",
    "concurrent",
    "sequential",
    "serial",
    "parallel",
    "shuffle",
    "failing",
    "fails",
    "fail",
    "todo",
    "fixme",
    "slow",
    "skipIf",
    "runIf",
    "scoped",
    "configure",
    "if",
];
const MOCK_REGISTRATIONS: [&str; 8] = [
    "mock",
    "doMock",
    "unmock",
    "doUnmock",
    "setMock",
    "dontMock",
    "deepUnmock",
    "unstable_mockModule",
];
const MODULE_LOADERS: [&str; 5] = [
    "importActual",
    "importMock",
    "requireActual",
    "requireMock",
    "createRequire",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TestCall {
    Case,
    Group,
    Assertion,
}

struct CallChain<'a> {
    root: &'a str,
    members: Vec<&'a str>,
}

fn chain_of<'a>(call: &CallExpression<'a>) -> Option<CallChain<'a>> {
    let mut members = Vec::new();
    let mut current = call.callee.get_inner_expression();
    loop {
        current = match current {
            Expression::Identifier(identifier) => {
                members.reverse();
                return Some(CallChain {
                    root: identifier.name.as_str(),
                    members,
                });
            }
            Expression::StaticMemberExpression(member) => {
                members.push(member.property.name.as_str());
                member.object.get_inner_expression()
            }
            Expression::CallExpression(inner) => inner.callee.get_inner_expression(),
            Expression::TaggedTemplateExpression(tagged) => tagged.tag.get_inner_expression(),
            _ => return None,
        };
    }
}

pub(super) fn classify(call: &CallExpression<'_>) -> Option<TestCall> {
    let chain = chain_of(call)?;
    if matches!(chain.root, "expect" | "assert") {
        return Some(TestCall::Assertion);
    }
    let is_case_root = CASE_ROOTS.contains(&chain.root);
    let grouped = is_case_root && chain.members.first() == Some(&"describe");
    let modifiers = &chain.members[usize::from(grouped)..];
    if !modifiers.iter().all(|member| MODIFIERS.contains(member)) || !names_a_test(call, &chain) {
        return None;
    }
    if grouped || GROUP_ROOTS.contains(&chain.root) {
        Some(TestCall::Group)
    } else {
        is_case_root.then_some(TestCall::Case)
    }
}

fn names_a_test(call: &CallExpression<'_>, chain: &CallChain<'_>) -> bool {
    match call.arguments.first() {
        None => false,
        Some(_) if chain.members.is_empty() => true,
        Some(first) => {
            matches!(
                first,
                Argument::StringLiteral(_) | Argument::TemplateLiteral(_)
            ) || callback(call).is_some()
        }
    }
}

pub(super) fn title(call: &CallExpression<'_>, text: &str) -> String {
    call.arguments
        .first()
        .map(|argument| {
            let span = argument.span();
            text[span.start as usize..span.end as usize].to_owned()
        })
        .unwrap_or_default()
}

fn callback<'call, 'a>(call: &'call CallExpression<'a>) -> Option<&'call Argument<'a>> {
    call.arguments.iter().find(|argument| {
        matches!(
            argument,
            Argument::ArrowFunctionExpression(_) | Argument::FunctionExpression(_)
        )
    })
}

pub(super) fn callback_body<'call, 'a>(
    call: &'call CallExpression<'a>,
) -> Option<&'call FunctionBody<'a>> {
    match callback(call)? {
        Argument::ArrowFunctionExpression(arrow) => match &arrow.body {
            oxc_ast::ast::ArrowFunctionBody::FunctionBody(body) => Some(body),
            _ => None,
        },
        Argument::FunctionExpression(function) => function.body.as_deref(),
        _ => None,
    }
}

pub(super) fn registers_mock(call: &CallExpression<'_>) -> bool {
    called_member(call).is_some_and(|name| MOCK_REGISTRATIONS.contains(&name))
}

pub(super) fn loads_module(call: &CallExpression<'_>) -> bool {
    called_member(call).is_some_and(|name| name == "require" || MODULE_LOADERS.contains(&name))
}

pub(super) fn loads_matching_modules(call: &CallExpression<'_>) -> bool {
    let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
        return false;
    };
    match member.object.get_inner_expression() {
        Expression::ImportMeta(_) => member.property.name.as_str().starts_with("glob"),
        Expression::Identifier(object) => {
            object.name.as_str() == "require" && member.property.name.as_str() == "context"
        }
        _ => false,
    }
}

fn called_member<'a>(call: &CallExpression<'a>) -> Option<&'a str> {
    match call.callee.get_inner_expression() {
        Expression::StaticMemberExpression(member) => Some(member.property.name.as_str()),
        Expression::Identifier(identifier) => Some(identifier.name.as_str()),
        _ => None,
    }
}
