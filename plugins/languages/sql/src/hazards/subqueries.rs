use std::collections::BTreeSet;

use sqlparser::ast::{
    Expr, GroupByExpr, JoinConstraint, OrderByKind, Query, Select, SelectItem, SetExpr,
    TableFactor, TableWithJoins,
};

use crate::SqlDialect;
use crate::ast_loc::push_expr_children_rev;

use super::HazardCtx;
use super::expr_util::{
    canonicalize_mssql_table_parts, join_constraint, normalize_ident, object_name_key,
    select_item_expr,
};
use super::query_shape::query_first_line;

pub(super) fn collect_twj_bindings(
    twj: &TableWithJoins,
    dialect: SqlDialect,
    out: &mut BTreeSet<String>,
) {
    collect_factor_bindings(&twj.relation, dialect, out);
    for join in &twj.joins {
        collect_factor_bindings(&join.relation, dialect, out);
    }
}

pub(super) fn collect_factor_bindings(
    factor: &TableFactor,
    dialect: SqlDialect,
    out: &mut BTreeSet<String>,
) {
    match factor {
        TableFactor::Table { name, alias, .. } => {
            if let Some(a) = alias {
                out.insert(normalize_ident(&a.name, dialect));
            } else if let Some(parts) = object_name_key(name, dialect) {
                insert_table_binding_keys(parts, dialect, out);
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
        TableFactor::NestedJoin {
            table_with_joins,
            alias,
        } => {
            if let Some(a) = alias {
                out.insert(normalize_ident(&a.name, dialect));
            }
            collect_twj_bindings(table_with_joins, dialect, out);
        }
        _ => {}
    }
}

fn insert_table_binding_keys(parts: Vec<String>, dialect: SqlDialect, out: &mut BTreeSet<String>) {
    if let Some(last) = parts.last() {
        out.insert(last.clone());
    }
    if dialect == SqlDialect::Mssql {
        let canonical = canonicalize_mssql_table_parts(parts);
        if canonical.len() >= 2 {
            out.insert(canonical.join("."));
        }
    } else if parts.len() >= 2 {
        out.insert(parts.join("."));
    }
}

pub(super) fn collect_select_bindings(select: &Select, dialect: SqlDialect) -> BTreeSet<String> {
    let mut bindings = BTreeSet::new();
    for twj in &select.from {
        collect_twj_bindings(twj, dialect, &mut bindings);
    }
    bindings
}

pub(super) fn check_correlated_subquery(
    ctx: &mut HazardCtx<'_>,
    subquery: &Query,
    outer_scopes: &[BTreeSet<String>],
) {
    if outer_scopes.is_empty() {
        return;
    }
    if query_refers_to_outer(subquery, outer_scopes, ctx.dialect) {
        let line = query_first_line(ctx, subquery, ctx.stmt_start_line);
        ctx.emit(line, "subquery-refers-to-outer-table");
    }
}

pub(super) fn emit_deep_nesting(ctx: &mut HazardCtx<'_>, subquery: &Query) {
    let line = query_first_line(ctx, subquery, ctx.stmt_start_line);
    ctx.emit(line, "deep-subquery-nesting");
}

fn query_refers_to_outer(
    query: &Query,
    outer_scopes: &[BTreeSet<String>],
    dialect: SqlDialect,
) -> bool {
    if set_expr_refers_to_outer(&query.body, outer_scopes, dialect) {
        return true;
    }
    let Some(order_by) = &query.order_by else {
        return false;
    };
    let OrderByKind::Expressions(exprs) = &order_by.kind else {
        return false;
    };
    let body_bindings = set_expr_bindings(&query.body, dialect);
    exprs
        .iter()
        .any(|o| expr_refers_to_outer(&o.expr, &body_bindings, outer_scopes, dialect))
}

fn set_expr_bindings(mut body: &SetExpr, dialect: SqlDialect) -> BTreeSet<String> {
    while let SetExpr::Query(q) = body {
        body = &q.body;
    }
    match body {
        SetExpr::Select(sel) => collect_select_bindings(sel, dialect),
        _ => BTreeSet::new(),
    }
}

fn set_expr_refers_to_outer(
    body: &SetExpr,
    outer_scopes: &[BTreeSet<String>],
    dialect: SqlDialect,
) -> bool {
    let mut stack = vec![body];
    while let Some(current) = stack.pop() {
        match current {
            SetExpr::Select(select) => {
                if select_refers_to_outer(select, outer_scopes, dialect) {
                    return true;
                }
            }
            SetExpr::Query(inner) => {
                if query_refers_to_outer(inner, outer_scopes, dialect) {
                    return true;
                }
            }
            SetExpr::SetOperation { left, right, .. } => {
                stack.push(right);
                stack.push(left);
            }
            _ => {}
        }
    }
    false
}

fn select_refers_to_outer(
    select: &Select,
    outer_scopes: &[BTreeSet<String>],
    dialect: SqlDialect,
) -> bool {
    let local = collect_select_bindings(select, dialect);
    if projection_refers_to_outer(&select.projection, &local, outer_scopes, dialect) {
        return true;
    }
    if join_ons_refer_to_outer(&select.from, &local, outer_scopes, dialect) {
        return true;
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
