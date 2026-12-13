use oxc_ast::ast::{Expression, IfStatement, Statement};
use oxc_ast_visit::walk;
use oxc_span::GetSpan;

ast_visit_rule!(
    "if-else-returns-boolean",
    BooleanIfElseFinder,
    visit_if_statement,
    IfStatement,
    walk::walk_if_statement,
    |if_statement: &IfStatement<'_>| {
        returns_opposite_booleans(if_statement).then(|| if_statement.span())
    }
);

fn returns_opposite_booleans(if_statement: &IfStatement<'_>) -> bool {
    let Some(alternate) = &if_statement.alternate else {
        return false;
    };
    match (
        returned_boolean(&if_statement.consequent),
        returned_boolean(alternate),
    ) {
        (Some(consequent), Some(alternate)) => consequent != alternate,
        _ => false,
    }
}

fn returned_boolean(statement: &Statement<'_>) -> Option<bool> {
    match statement {
        Statement::ReturnStatement(return_statement) => match &return_statement.argument {
            Some(Expression::BooleanLiteral(literal)) => Some(literal.value),
            _ => None,
        },
        Statement::BlockStatement(block) => match block.body.as_slice() {
            [only] => returned_boolean(only),
            _ => None,
        },
        _ => None,
    }
}
