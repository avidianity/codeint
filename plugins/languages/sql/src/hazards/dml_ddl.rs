use sqlparser::ast::{
    Delete, Expr, FromTable, JoinConstraint, JoinOperator, ObjectName, Statement, TableFactor,
    TableWithJoins, Update, UpdateTableFromKind,
};
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::Location;

use crate::SqlDialect;
use crate::ast_loc::{expr_start_loc, object_name_start_loc};

use super::HazardCtx;
use super::expr_util::last_ident_lower;
use super::locate::{first_keyword_line, last_any_keyword_line_before, last_keyword_line_before};

pub(super) fn check_statement(ctx: &mut HazardCtx<'_>, stmt: &Statement) {
    match stmt {
        Statement::Update(update) => check_update(ctx, update),
        Statement::Delete(delete) => check_delete(ctx, delete),
        Statement::Truncate(trunc) => {
            let anchor = trunc
                .table_names
                .first()
                .map_or(Location::empty(), |t| object_name_start_loc(&t.name));
            let line = last_keyword_line_before(ctx.tokens, Keyword::TRUNCATE, anchor);
            ctx.emit(line, "truncate");
        }
        Statement::Grant(_) | Statement::GrantRole(_) => {
            let line = first_keyword_line(ctx.tokens, Keyword::GRANT);
            ctx.emit(line, "grant-or-revoke");
        }
        Statement::Revoke(_) | Statement::RevokeRole(_) => {
            let line = first_keyword_line(ctx.tokens, Keyword::REVOKE);
            ctx.emit(line, "grant-or-revoke");
        }
        Statement::Execute {
            name,
            parameters,
            immediate,
            ..
        } => check_execute(ctx, name.as_ref(), parameters, *immediate),
        _ if is_drop_statement(stmt) => {
            let anchor = drop_target_loc(stmt);
            let line = last_keyword_line_before(ctx.tokens, Keyword::DROP, anchor);
            ctx.emit(line, "drop");
        }
        _ => {}
    }
}

fn check_update(ctx: &mut HazardCtx<'_>, update: &Update) {
    if update.selection.is_some()
        || twj_has_filtering_inner_join(&update.table)
        || (ctx.dialect == SqlDialect::Mssql && update_from_has_filtering_inner_join(update))
    {
        return;
    }
    let tok_line = update.update_token.0.span.start.line as u32;
    let line = if tok_line > 0 {
        tok_line
    } else {
        first_keyword_line(ctx.tokens, Keyword::UPDATE)
    };
    ctx.emit(line, "update-without-filter");
}

fn update_from_has_filtering_inner_join(update: &Update) -> bool {
    let Some(from_kind) = &update.from else {
        return false;
    };
    let tables = match from_kind {
        UpdateTableFromKind::BeforeSet(t) | UpdateTableFromKind::AfterSet(t) => t,
    };
    tables.iter().any(twj_has_filtering_inner_join)
}

fn check_delete(ctx: &mut HazardCtx<'_>, delete: &Delete) {
    if delete.selection.is_some() || delete_has_filtering_inner_join(delete) {
        return;
    }
    let tok_line = delete.delete_token.0.span.start.line as u32;
    let line = if tok_line > 0 {
        tok_line
    } else {
        first_keyword_line(ctx.tokens, Keyword::DELETE)
    };
    ctx.emit(line, "delete-without-filter");
}

fn delete_has_filtering_inner_join(delete: &Delete) -> bool {
    let from_tables = match &delete.from {
        FromTable::WithFromKeyword(tables) | FromTable::WithoutKeyword(tables) => tables,
    };
    if from_tables.iter().any(twj_has_filtering_inner_join) {
        return true;
    }
    delete
        .using
        .as_deref()
        .is_some_and(|tables| tables.iter().any(twj_has_filtering_inner_join))
}

fn twj_has_filtering_inner_join(twj: &TableWithJoins) -> bool {
    if let TableFactor::NestedJoin {
        table_with_joins, ..
    } = &twj.relation
        && twj_has_filtering_inner_join(table_with_joins)
    {
        return true;
    }
    twj.joins.iter().any(|join| {
        is_filtering_inner_join(&join.join_operator)
            || matches!(
                &join.relation,
                TableFactor::NestedJoin { table_with_joins, .. }
                    if twj_has_filtering_inner_join(table_with_joins)
            )
    })
}

fn is_filtering_inner_join(op: &JoinOperator) -> bool {
    matches!(
        op,
        JoinOperator::Inner(constraint)
            | JoinOperator::Join(constraint)
            | JoinOperator::StraightJoin(constraint)
            if matches!(
                constraint,
                JoinConstraint::On(_)
                    | JoinConstraint::Using(_)
                    | JoinConstraint::UsingAlias(_, _)
            )
    )
}

fn is_drop_statement(stmt: &Statement) -> bool {
    matches!(
        stmt,
        Statement::Drop { .. }
            | Statement::DropFunction(_)
            | Statement::DropDomain(_)
            | Statement::DropProcedure { .. }
            | Statement::DropSecret { .. }
            | Statement::DropPolicy(_)
            | Statement::DropRule(_)
            | Statement::DropConnector { .. }
            | Statement::DropExtension(_)
            | Statement::DropOperator(_)
            | Statement::DropOperatorFamily(_)
            | Statement::DropOperatorClass(_)
            | Statement::DropTrigger(_)
    )
}

fn drop_target_loc(stmt: &Statement) -> Location {
    match stmt {
        Statement::Drop { names, .. } => names
            .first()
            .map_or(Location::empty(), object_name_start_loc),
        Statement::DropFunction(df) => df
            .func_desc
            .first()
            .map_or(Location::empty(), |d| object_name_start_loc(&d.name)),
        Statement::DropProcedure { proc_desc, .. } => proc_desc
            .first()
            .map_or(Location::empty(), |d| object_name_start_loc(&d.name)),
        Statement::DropTrigger(dt) => object_name_start_loc(&dt.trigger_name),
        Statement::DropDomain(dd) => object_name_start_loc(&dd.name),
        Statement::DropExtension(de) => de
            .names
            .first()
            .map_or(Location::empty(), |id| id.span.start),
        _ => Location::empty(),
    }
}

fn check_execute(
    ctx: &mut HazardCtx<'_>,
    name: Option<&ObjectName>,
    parameters: &[Expr],
    immediate: bool,
) {
    if is_dynamic_execute(name, parameters, immediate, ctx.dialect) {
        let anchor = name
            .map(object_name_start_loc)
            .filter(|loc| loc.line > 0)
            .or_else(|| {
                parameters
                    .first()
                    .map(expr_start_loc)
                    .filter(|loc| loc.line > 0)
            })
            .unwrap_or_else(Location::empty);
        let line =
            last_any_keyword_line_before(ctx.tokens, &[Keyword::EXECUTE, Keyword::EXEC], anchor);
        ctx.emit(line, "sql-built-at-run-time");
    }
}

fn is_dynamic_execute(
    name: Option<&ObjectName>,
    parameters: &[Expr],
    immediate: bool,
    dialect: SqlDialect,
) -> bool {
    if immediate {
        return true;
    }
    let Some(obj) = name else {
        return !parameters.is_empty();
    };
    if obj.0.len() == 1
        && obj.0[0].as_ident().is_some_and(|id| {
            id.quote_style == Some('\'')
                || (dialect == SqlDialect::Mssql
                    && id.quote_style.is_none()
                    && id.value.starts_with('@'))
        })
    {
        return true;
    }
    if parameters.is_empty() {
        return false;
    }
    let Some(last) = last_ident_lower(obj) else {
        return false;
    };
    matches!(last.as_str(), "immediate" | "sp_executesql" | "format")
}
