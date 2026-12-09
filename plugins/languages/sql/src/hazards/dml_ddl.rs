use sqlparser::ast::{
    Delete, Expr, FromTable, GrantObjects, Grantee, GranteeName, Ident, JoinConstraint,
    JoinOperator, ObjectName, Statement, TableFactor, TableWithJoins, Update, UpdateTableFromKind,
};
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::Location;

use crate::SqlDialect;
use crate::ast_loc::{expr_start_loc, object_name_start_loc};

use super::HazardCtx;
use super::expr_util::last_ident_lower;
use super::locate::{
    first_keyword_line, last_any_keyword_line_before, last_keyword_line_before,
    last_statement_grant_line_before,
};

pub(super) fn check_statement(ctx: &mut HazardCtx<'_>, stmt: &Statement) {
    match stmt {
        Statement::Update(update) => check_update(ctx, update),
        Statement::Delete(delete) => check_delete(ctx, delete),
        Statement::Truncate(trunc) => check_truncate(ctx, trunc),
        Statement::Grant(_)
        | Statement::GrantRole(_)
        | Statement::Revoke(_)
        | Statement::RevokeRole(_) => check_grant_or_revoke(ctx, stmt),
        Statement::Execute {
            name,
            parameters,
            immediate,
            ..
        } => check_execute(ctx, name.as_ref(), parameters, *immediate),
        _ if is_drop_statement(stmt) => check_drop(ctx, stmt),
        _ => {}
    }
}

fn check_truncate(ctx: &mut HazardCtx<'_>, trunc: &sqlparser::ast::Truncate) {
    let line = if ctx.dialect == SqlDialect::Mssql {
        let anchor = trunc
            .table_names
            .first()
            .map_or(Location::empty(), |t| object_name_start_loc(&t.name));
        last_keyword_line_before(ctx.tokens, Keyword::TRUNCATE, anchor)
    } else {
        first_keyword_line(ctx.tokens, Keyword::TRUNCATE)
    };
    ctx.emit(line, "truncate");
}

fn check_drop(ctx: &mut HazardCtx<'_>, stmt: &Statement) {
    let line = if ctx.dialect == SqlDialect::Mssql {
        let anchor = drop_target_loc(stmt);
        last_keyword_line_before(ctx.tokens, Keyword::DROP, anchor)
    } else {
        first_keyword_line(ctx.tokens, Keyword::DROP)
    };
    ctx.emit(line, "drop");
}

fn check_grant_or_revoke(ctx: &mut HazardCtx<'_>, stmt: &Statement) {
    let kw = match stmt {
        Statement::Grant(_) | Statement::GrantRole(_) => Keyword::GRANT,
        Statement::Revoke(_) | Statement::RevokeRole(_) => Keyword::REVOKE,
        _ => return,
    };
    let line = if ctx.dialect == SqlDialect::Mssql {
        mssql_grant_or_revoke_line(ctx.tokens, kw, stmt)
    } else {
        first_keyword_line(ctx.tokens, kw)
    };
    ctx.emit(line, "grant-or-revoke");
}

fn mssql_grant_or_revoke_line(
    tokens: &[sqlparser::tokenizer::TokenWithSpan],
    kw: Keyword,
    stmt: &Statement,
) -> u32 {
    let anchor = grant_or_revoke_stmt_anchor(stmt);
    if kw == Keyword::GRANT {
        last_statement_grant_line_before(tokens, anchor)
    } else {
        last_keyword_line_before(tokens, kw, anchor)
    }
}

fn grant_or_revoke_stmt_anchor(stmt: &Statement) -> Location {
    match stmt {
        Statement::Grant(grant) => grant_or_revoke_anchor(
            grant.objects.as_ref(),
            &grant.grantees,
            grant.as_grantor.as_ref().or(grant.granted_by.as_ref()),
        ),
        Statement::GrantRole(grant) => role_grant_anchor(
            None,
            &grant.roles,
            &grant.grantees,
            grant.granted_by.as_ref(),
        ),
        Statement::Revoke(revoke) => grant_or_revoke_anchor(
            revoke.objects.as_ref(),
            &revoke.grantees,
            revoke.granted_by.as_ref(),
        ),
        Statement::RevokeRole(revoke) => role_grant_anchor(
            revoke.option_for.as_ref(),
            &revoke.roles,
            &revoke.grantees,
            revoke.granted_by.as_ref(),
        ),
        _ => Location::empty(),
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

fn grant_or_revoke_anchor(
    objects: Option<&GrantObjects>,
    grantees: &[Grantee],
    fallback_ident: Option<&Ident>,
) -> Location {
    objects
        .map(grant_objects_start_loc)
        .filter(|loc| loc.line > 0)
        .or_else(|| grantees_start_loc(grantees))
        .or_else(|| {
            fallback_ident
                .map(|id| id.span.start)
                .filter(|loc| loc.line > 0)
        })
        .unwrap_or_else(Location::empty)
}

fn role_grant_anchor(
    option_for: Option<&Ident>,
    roles: &[Ident],
    grantees: &[Grantee],
    granted_by: Option<&Ident>,
) -> Location {
    option_for
        .into_iter()
        .chain(roles.iter())
        .map(|id| id.span.start)
        .find(|loc| loc.line > 0)
        .or_else(|| grantees_start_loc(grantees))
        .or_else(|| {
            granted_by
                .map(|id| id.span.start)
                .filter(|loc| loc.line > 0)
        })
        .unwrap_or_else(Location::empty)
}

fn grantees_start_loc(grantees: &[Grantee]) -> Option<Location> {
    grantees
        .iter()
        .filter_map(|grantee| match grantee.name.as_ref()? {
            GranteeName::ObjectName(obj) => Some(object_name_start_loc(obj)),
            GranteeName::UserHost { user, .. } => Some(user.span.start),
        })
        .find(|loc| loc.line > 0)
}

fn grant_objects_start_loc(objects: &GrantObjects) -> Location {
    match objects {
        GrantObjects::AllSequencesInSchema { schemas }
        | GrantObjects::AllTablesInSchema { schemas }
        | GrantObjects::AllViewsInSchema { schemas }
        | GrantObjects::AllMaterializedViewsInSchema { schemas }
        | GrantObjects::AllExternalTablesInSchema { schemas }
        | GrantObjects::AllFunctionsInSchema { schemas }
        | GrantObjects::AllProceduresInSchema { schemas }
        | GrantObjects::AllRoutinesInSchema { schemas }
        | GrantObjects::FutureTablesInSchema { schemas }
        | GrantObjects::FutureViewsInSchema { schemas }
        | GrantObjects::FutureExternalTablesInSchema { schemas }
        | GrantObjects::FutureMaterializedViewsInSchema { schemas }
        | GrantObjects::FutureSequencesInSchema { schemas } => first_object_name_loc(schemas),
        GrantObjects::FutureSchemasInDatabase { databases } => first_object_name_loc(databases),
        GrantObjects::Databases(objs)
        | GrantObjects::Schemas(objs)
        | GrantObjects::Sequences(objs)
        | GrantObjects::Tables(objs)
        | GrantObjects::Views(objs)
        | GrantObjects::Warehouses(objs)
        | GrantObjects::Integrations(objs)
        | GrantObjects::ResourceMonitors(objs)
        | GrantObjects::Users(objs)
        | GrantObjects::ComputePools(objs)
        | GrantObjects::Connections(objs)
        | GrantObjects::FailoverGroup(objs)
        | GrantObjects::ReplicationGroup(objs)
        | GrantObjects::ExternalVolumes(objs) => first_object_name_loc(objs),
        GrantObjects::Procedures(descs)
        | GrantObjects::Functions(descs)
        | GrantObjects::Routines(descs) => descs
            .first()
            .map_or(Location::empty(), |d| object_name_start_loc(&d.name)),
    }
}

fn first_object_name_loc(names: &[ObjectName]) -> Location {
    names
        .first()
        .map_or(Location::empty(), object_name_start_loc)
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
    if !is_dynamic_execute(name, parameters, immediate, ctx.dialect) {
        return;
    }
    let line = if ctx.dialect == SqlDialect::Mssql {
        let anchor = execute_anchor(name, parameters);
        last_any_keyword_line_before(ctx.tokens, &[Keyword::EXECUTE, Keyword::EXEC], anchor)
    } else {
        first_execute_keyword_line(ctx.tokens)
    };
    ctx.emit(line, "sql-built-at-run-time");
}

fn execute_anchor(name: Option<&ObjectName>, parameters: &[Expr]) -> Location {
    name.map(object_name_start_loc)
        .filter(|loc| loc.line > 0)
        .or_else(|| {
            parameters
                .first()
                .map(expr_start_loc)
                .filter(|loc| loc.line > 0)
        })
        .unwrap_or_else(Location::empty)
}

fn first_execute_keyword_line(tokens: &[sqlparser::tokenizer::TokenWithSpan]) -> u32 {
    let line = first_keyword_line(tokens, Keyword::EXECUTE);
    if line > 0 {
        line
    } else {
        first_keyword_line(tokens, Keyword::EXEC)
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
