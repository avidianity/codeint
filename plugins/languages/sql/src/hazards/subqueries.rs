use std::collections::BTreeSet;

use sqlparser::ast::{
    Expr, GroupByExpr, Join, JoinConstraint, JoinOperator, ObjectName, OrderByKind, Query, Select,
    SelectItem, SetExpr, TableFactor, TableWithJoins,
};

use crate::SqlDialect;
use crate::ast_loc::{is_mssql_variable_compound, mssql_tvf_arg_exprs, push_expr_children_rev};

use super::HazardCtx;
use super::expr_util::{
    canonicalize_mssql_table_parts, is_cte_in_scope, join_constraint, normalize_ident,
    object_name_key, select_item_expr,
};
use super::query_shape::query_first_line;

pub(super) fn collect_twj_bindings(
    twj: &TableWithJoins,
    dialect: SqlDialect,
    cte_scopes: &[BTreeSet<String>],
    out: &mut BTreeSet<String>,
) {
    collect_factor_bindings(&twj.relation, dialect, cte_scopes, out);
    for join in &twj.joins {
        collect_factor_bindings(&join.relation, dialect, cte_scopes, out);
    }
}

pub(super) fn collect_factor_bindings(
    factor: &TableFactor,
    dialect: SqlDialect,
    cte_scopes: &[BTreeSet<String>],
    out: &mut BTreeSet<String>,
) {
    match factor {
        TableFactor::Table { name, alias, .. } => {
            if let Some(a) = alias {
                out.insert(normalize_ident(&a.name, dialect));
            } else {
                collect_table_name_bindings(name, dialect, cte_scopes, out);
            }
        }
        TableFactor::Derived { alias: Some(a), .. }
        | TableFactor::TableFunction { alias: Some(a), .. }
        | TableFactor::Function { alias: Some(a), .. }
        | TableFactor::UNNEST { alias: Some(a), .. }
        | TableFactor::JsonTable { alias: Some(a), .. }
        | TableFactor::OpenJsonTable { alias: Some(a), .. } => {
            out.insert(normalize_ident(&a.name, dialect));
        }
        TableFactor::Pivot { alias: Some(a), .. } | TableFactor::Unpivot { alias: Some(a), .. }
            if dialect == SqlDialect::Mssql =>
        {
            out.insert(normalize_ident(&a.name, dialect));
        }
        TableFactor::NestedJoin {
            table_with_joins,
            alias,
        } => {
            if let Some(a) = alias {
                out.insert(normalize_ident(&a.name, dialect));
            }
            collect_twj_bindings(table_with_joins, dialect, cte_scopes, out);
        }
        _ => {}
    }
}

pub(super) fn collect_table_name_bindings(
    name: &ObjectName,
    dialect: SqlDialect,
    cte_scopes: &[BTreeSet<String>],
    out: &mut BTreeSet<String>,
) {
    if let Some(parts) = object_name_key(name, dialect) {
        insert_table_binding_keys(parts, dialect, cte_scopes, out);
    }
}

fn insert_table_binding_keys(
    parts: Vec<String>,
    dialect: SqlDialect,
    cte_scopes: &[BTreeSet<String>],
    out: &mut BTreeSet<String>,
) {
    if let Some(last) = parts.last() {
        out.insert(last.clone());
    }
    if dialect == SqlDialect::Mssql {
        if parts.len() == 1 && is_cte_in_scope(&parts[0], cte_scopes) {
            return;
        }
        let canonical = canonicalize_mssql_table_parts(parts);
        if canonical.len() >= 2 {
            out.insert(canonical.join("."));
        }
    } else if parts.len() >= 2 {
        out.insert(parts.join("."));
    }
}

pub(super) fn collect_select_bindings(
    select: &Select,
    dialect: SqlDialect,
    cte_scopes: &[BTreeSet<String>],
) -> BTreeSet<String> {
    let mut bindings = BTreeSet::new();
    for twj in &select.from {
        collect_twj_bindings(twj, dialect, cte_scopes, &mut bindings);
    }
    bindings
}

pub(super) fn check_correlated_subquery(
    ctx: &mut HazardCtx<'_>,
    subquery: &Query,
    outer_scopes: &[BTreeSet<String>],
    cte_scopes: &mut Vec<BTreeSet<String>>,
) {
    if outer_scopes.is_empty() {
        return;
    }
    if query_refers_to_outer(subquery, outer_scopes, cte_scopes, ctx.dialect) {
        let line = query_first_line(ctx, subquery, ctx.stmt_start_line);
        ctx.emit(line, "subquery-refers-to-outer-table");
    }
}

pub(super) fn emit_deep_nesting(ctx: &mut HazardCtx<'_>, subquery: &Query) {
    let line = query_first_line(ctx, subquery, ctx.stmt_start_line);
    ctx.emit(line, "deep-subquery-nesting");
}

fn push_query_ctes(
    query: &Query,
    dialect: SqlDialect,
    cte_scopes: &mut Vec<BTreeSet<String>>,
) -> bool {
    if dialect != SqlDialect::Mssql {
        return false;
    }
    let Some(with) = &query.with else {
        return false;
    };
    let names = with
        .cte_tables
        .iter()
        .map(|cte| normalize_ident(&cte.alias.name, dialect))
        .collect();
    cte_scopes.push(names);
    true
}

fn query_refers_to_outer(
    query: &Query,
    outer_scopes: &[BTreeSet<String>],
    cte_scopes: &mut Vec<BTreeSet<String>>,
    dialect: SqlDialect,
) -> bool {
    let pushed_cte = push_query_ctes(query, dialect, cte_scopes);
    let refers = query_body_or_order_refers_to_outer(query, outer_scopes, cte_scopes, dialect);
    if pushed_cte {
        cte_scopes.pop();
    }
    refers
}

fn query_body_or_order_refers_to_outer(
    query: &Query,
    outer_scopes: &[BTreeSet<String>],
    cte_scopes: &mut Vec<BTreeSet<String>>,
    dialect: SqlDialect,
) -> bool {
    if set_expr_refers_to_outer(&query.body, outer_scopes, cte_scopes, dialect) {
        return true;
    }
    let Some(order_by) = &query.order_by else {
        return false;
    };
    let OrderByKind::Expressions(exprs) = &order_by.kind else {
        return false;
    };
    let body_bindings = set_expr_bindings(&query.body, dialect, cte_scopes);
    exprs
        .iter()
        .any(|o| expr_refers_to_outer(&o.expr, &body_bindings, outer_scopes, dialect))
}

fn set_expr_bindings(
    mut body: &SetExpr,
    dialect: SqlDialect,
    cte_scopes: &mut Vec<BTreeSet<String>>,
) -> BTreeSet<String> {
    let mut pushed = 0usize;
    while let SetExpr::Query(q) = body {
        if push_query_ctes(q, dialect, cte_scopes) {
            pushed += 1;
        }
        body = &q.body;
    }
    let bindings = match body {
        SetExpr::Select(sel) => collect_select_bindings(sel, dialect, cte_scopes),
        _ => BTreeSet::new(),
    };
    for _ in 0..pushed {
        cte_scopes.pop();
    }
    bindings
}

fn set_expr_refers_to_outer(
    body: &SetExpr,
    outer_scopes: &[BTreeSet<String>],
    cte_scopes: &mut Vec<BTreeSet<String>>,
    dialect: SqlDialect,
) -> bool {
    let mut stack = vec![body];
    while let Some(current) = stack.pop() {
        match current {
            SetExpr::Select(select) => {
                if select_refers_to_outer(select, outer_scopes, cte_scopes, dialect) {
                    return true;
                }
            }
            SetExpr::Query(inner) => {
                if query_refers_to_outer(inner, outer_scopes, cte_scopes, dialect) {
                    return true;
                }
            }
            SetExpr::SetOperation { left, right, .. } => {
                stack.push(right);
                stack.push(left);
            }
            SetExpr::Values(values) if dialect == SqlDialect::Mssql => {
                let empty = BTreeSet::new();
                if values
                    .rows
                    .iter()
                    .flat_map(|row| row.iter())
                    .any(|expr| expr_refers_to_outer(expr, &empty, outer_scopes, dialect))
                {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

fn select_refers_to_outer(
    select: &Select,
    outer_scopes: &[BTreeSet<String>],
    cte_scopes: &[BTreeSet<String>],
    dialect: SqlDialect,
) -> bool {
    let local = collect_select_bindings(select, dialect, cte_scopes);
    if projection_refers_to_outer(&select.projection, &local, outer_scopes, dialect) {
        return true;
    }
    if join_ons_refer_to_outer(&select.from, &local, outer_scopes, dialect) {
        return true;
    }
    if dialect == SqlDialect::Mssql {
        let ctx = MssqlOuterScopeCtx {
            select_local: &local,
            outer_scopes,
            cte_scopes,
            in_apply: false,
            in_nested: false,
        };
        if mssql_from_factors_refer_to_outer(&select.from, ctx) {
            return true;
        }
    }
    let opt_exprs = [
        select.prewhere.as_ref(),
        select.selection.as_ref(),
        select.having.as_ref(),
        select.qualify.as_ref(),
    ];
    if opt_exprs
        .into_iter()
        .flatten()
        .any(|e| expr_refers_to_outer(e, &local, outer_scopes, dialect))
    {
        return true;
    }
    if let GroupByExpr::Expressions(exprs, _) = &select.group_by
        && exprs
            .iter()
            .any(|e| expr_refers_to_outer(e, &local, outer_scopes, dialect))
    {
        return true;
    }
    false
}

fn projection_refers_to_outer(
    projection: &[SelectItem],
    local: &BTreeSet<String>,
    outer_scopes: &[BTreeSet<String>],
    dialect: SqlDialect,
) -> bool {
    for item in projection {
        if let Some(e) = select_item_expr(item) {
            if expr_refers_to_outer(e, local, outer_scopes, dialect) {
                return true;
            }
        } else if let SelectItem::QualifiedWildcard(kind, _) = item {
            let text = kind.to_string().to_ascii_lowercase();
            if !local.contains(&text) && in_outer_scopes(&text, outer_scopes) {
                return true;
            }
        }
    }
    false
}

fn join_ons_refer_to_outer(
    from: &[TableWithJoins],
    local: &BTreeSet<String>,
    outer_scopes: &[BTreeSet<String>],
    dialect: SqlDialect,
) -> bool {
    for twj in from {
        for join in &twj.joins {
            if let Some(JoinConstraint::On(expr)) = join_constraint(&join.join_operator)
                && expr_refers_to_outer(expr, local, outer_scopes, dialect)
            {
                return true;
            }
        }
    }
    false
}

#[derive(Clone, Copy)]
struct MssqlOuterScopeCtx<'a> {
    select_local: &'a BTreeSet<String>,
    outer_scopes: &'a [BTreeSet<String>],
    cte_scopes: &'a [BTreeSet<String>],
    in_apply: bool,
    in_nested: bool,
}

fn mssql_from_factors_refer_to_outer(from: &[TableWithJoins], ctx: MssqlOuterScopeCtx<'_>) -> bool {
    let empty = BTreeSet::new();
    from.iter()
        .any(|twj| mssql_twj_factors_refer_to_outer(twj, &empty, ctx))
}

fn mssql_twj_factors_refer_to_outer(
    twj: &TableWithJoins,
    inherited_apply: &BTreeSet<String>,
    ctx: MssqlOuterScopeCtx<'_>,
) -> bool {
    let mut preceding = BTreeSet::new();
    if mssql_factor_exprs_refer_to_outer(&twj.relation, inherited_apply, ctx) {
        return true;
    }
    collect_factor_bindings(
        &twj.relation,
        SqlDialect::Mssql,
        ctx.cte_scopes,
        &mut preceding,
    );
    for join in &twj.joins {
        if mssql_join_refers_to_outer(join, inherited_apply, &preceding, ctx) {
            return true;
        }
        collect_factor_bindings(
            &join.relation,
            SqlDialect::Mssql,
            ctx.cte_scopes,
            &mut preceding,
        );
    }
    false
}

fn mssql_join_refers_to_outer(
    join: &Join,
    inherited_apply: &BTreeSet<String>,
    preceding: &BTreeSet<String>,
    ctx: MssqlOuterScopeCtx<'_>,
) -> bool {
    if ctx.in_nested
        && let Some(JoinConstraint::On(on_expr)) = join_constraint(&join.join_operator)
        && expr_refers_to_outer(
            on_expr,
            ctx.select_local,
            ctx.outer_scopes,
            SqlDialect::Mssql,
        )
    {
        return true;
    }
    if matches!(
        join.join_operator,
        JoinOperator::CrossApply | JoinOperator::OuterApply
    ) {
        let mut combined = inherited_apply.clone();
        combined.extend(preceding.iter().cloned());
        let apply_ctx = MssqlOuterScopeCtx {
            in_apply: true,
            ..ctx
        };
        mssql_factor_exprs_refer_to_outer(&join.relation, &combined, apply_ctx)
    } else {
        mssql_factor_exprs_refer_to_outer(&join.relation, inherited_apply, ctx)
    }
}

fn mssql_factor_exprs_refer_to_outer(
    factor: &TableFactor,
    local: &BTreeSet<String>,
    ctx: MssqlOuterScopeCtx<'_>,
) -> bool {
    match factor {
        TableFactor::OpenJsonTable { json_expr, .. } => {
            expr_refers_to_outer(json_expr, local, ctx.outer_scopes, SqlDialect::Mssql)
        }
        TableFactor::Table {
            args: Some(table_args),
            ..
        } => mssql_tvf_arg_exprs(table_args)
            .into_iter()
            .any(|expr| expr_refers_to_outer(expr, local, ctx.outer_scopes, SqlDialect::Mssql)),
        TableFactor::Derived { subquery, .. } => {
            mssql_values_query(subquery).is_some_and(|values| {
                values.rows.iter().flat_map(|row| row.iter()).any(|expr| {
                    expr_refers_to_outer(expr, local, ctx.outer_scopes, SqlDialect::Mssql)
                })
            })
        }
        TableFactor::Pivot { table, .. } | TableFactor::Unpivot { table, .. } => {
            mssql_factor_exprs_refer_to_outer(table, local, ctx)
        }
        TableFactor::NestedJoin {
            table_with_joins, ..
        } => {
            let empty = BTreeSet::new();
            let nested_inherited = if ctx.in_apply { local } else { &empty };
            let nested_ctx = MssqlOuterScopeCtx {
                in_nested: true,
                ..ctx
            };
            mssql_twj_factors_refer_to_outer(table_with_joins, nested_inherited, nested_ctx)
        }
        _ => false,
    }
}

fn mssql_values_query(query: &Query) -> Option<&sqlparser::ast::Values> {
    let mut body = query.body.as_ref();
    while let SetExpr::Query(inner) = body {
        body = inner.body.as_ref();
    }
    match body {
        SetExpr::Values(values) => Some(values),
        _ => None,
    }
}

fn expr_refers_to_outer(
    root: &Expr,
    local: &BTreeSet<String>,
    outer_scopes: &[BTreeSet<String>],
    dialect: SqlDialect,
) -> bool {
    let mut stack = vec![root];
    while let Some(expr) = stack.pop() {
        match expr {
            Expr::Subquery(_) | Expr::Exists { .. } => {}
            Expr::CompoundIdentifier(idents) if idents.len() >= 2 => {
                if compound_refers_to_outer(idents, local, outer_scopes, dialect) {
                    return true;
                }
            }
            other => push_expr_children_rev(other, &mut stack),
        }
    }
    false
}

fn compound_refers_to_outer(
    idents: &[sqlparser::ast::Ident],
    local: &BTreeSet<String>,
    outer_scopes: &[BTreeSet<String>],
    dialect: SqlDialect,
) -> bool {
    if is_mssql_variable_compound(idents, dialect) {
        return false;
    }
    if dialect == SqlDialect::Mssql {
        return mssql_compound_refers_to_outer(idents, local, outer_scopes);
    }
    if idents.len() >= 3 {
        let two_part = format!(
            "{}.{}",
            normalize_ident(&idents[0], dialect),
            normalize_ident(&idents[1], dialect)
        );
        if local.contains(&two_part) {
            return false;
        }
        if in_outer_scopes(&two_part, outer_scopes) {
            return true;
        }
        let table_part = normalize_ident(&idents[1], dialect);
        return !local.contains(&table_part) && in_outer_scopes(&table_part, outer_scopes);
    }
    let qual = normalize_ident(&idents[0], dialect);
    !local.contains(&qual) && in_outer_scopes(&qual, outer_scopes)
}

fn mssql_compound_refers_to_outer(
    idents: &[sqlparser::ast::Ident],
    local: &BTreeSet<String>,
    outer_scopes: &[BTreeSet<String>],
) -> bool {
    let table_parts: Vec<String> = idents[..idents.len() - 1]
        .iter()
        .map(|ident| normalize_ident(ident, SqlDialect::Mssql))
        .collect();
    let bare = table_parts[table_parts.len() - 1].clone();
    let full = canonicalize_mssql_table_parts(table_parts).join(".");
    if idents.len() == 2 {
        if local.contains(&bare) || local.contains(&full) {
            return false;
        }
        return in_outer_scopes(&bare, outer_scopes) || in_outer_scopes(&full, outer_scopes);
    }
    if local.contains(&full) {
        return false;
    }
    if in_outer_scopes(&full, outer_scopes) {
        return true;
    }
    !local.contains(&bare) && in_outer_scopes(&bare, outer_scopes)
}

fn in_outer_scopes(name: &str, outer_scopes: &[BTreeSet<String>]) -> bool {
    outer_scopes.iter().any(|scope| scope.contains(name))
}
