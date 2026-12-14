use oxc_ast::ast::{ConditionalExpression, Expression};
use oxc_ast_visit::walk;
use oxc_span::GetSpan;

ast_visit_rule!(
    "conditional-yields-boolean",
    BooleanConditionalFinder,
    visit_conditional_expression,
    ConditionalExpression,
    walk::walk_conditional_expression,
    |conditional: &ConditionalExpression<'_>| {
        yields_opposite_booleans(conditional).then(|| conditional.span())
    }
);

fn yields_opposite_booleans(conditional: &ConditionalExpression<'_>) -> bool {
    match (&conditional.consequent, &conditional.alternate) {
        (Expression::BooleanLiteral(consequent), Expression::BooleanLiteral(alternate)) => {
            consequent.value != alternate.value
        }
        _ => false,
    }
}
