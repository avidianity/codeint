use oxc_ast::ast::{BindingPattern, CatchClause, Expression, Statement, TryStatement};
use oxc_ast_visit::walk;

ast_visit_rule!(
    "catch-only-rethrows",
    RethrowingCatchFinder,
    visit_try_statement,
    TryStatement,
    walk::walk_try_statement,
    |statement: &TryStatement<'_>| {
        if statement.finalizer.is_none()
            && let Some(handler) = &statement.handler
            && only_rethrows(handler)
        {
            Some(handler.span)
        } else {
            None
        }
    }
);

fn only_rethrows(handler: &CatchClause<'_>) -> bool {
    let Some(BindingPattern::BindingIdentifier(caught)) =
        handler.param.as_ref().map(|param| &param.pattern)
    else {
        return false;
    };
    let [Statement::ThrowStatement(throw)] = handler.body.body.as_slice() else {
        return false;
    };
    matches!(
        throw.argument.without_parentheses(),
        Expression::Identifier(thrown) if thrown.name == caught.name
    )
}
