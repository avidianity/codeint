use std::collections::{BTreeMap, BTreeSet};

use sqlparser::ast::{
    BinaryOperator, Distinct, Expr, FunctionArguments, Ident, Join, JoinConstraint, JoinOperator,
    Select, TableFactor, TableWithJoins,
};
use sqlparser::keywords::Keyword;

use crate::SqlDialect;
use crate::ast_loc::{
    is_mssql_datepart_function, is_mssql_variable, object_name_start_loc, push_expr_children_rev,
    table_factor_start_loc, table_with_joins_start_loc,
};

use super::HazardCtx;
use super::expr_util::{
    canonicalize_mssql_table_parts, function_arg_expr, is_cte_in_scope, join_constraint,
    last_ident_lower, normalize_ident, object_name_key, peel_nested,
    push_mssql_datepart_children_rev,
};
use super::locate::{
    first_keyword_line, keyword_line_at_or_after, keyword_line_before, keyword_pair_line_before,
    select_line, select_start_loc,
};

pub(super) fn check_tables_without_join_condition(ctx: &mut HazardCtx<'_>, select: &Select) {
    let where_links = select
        .selection
        .as_ref()
        .is_some_and(|expr| expr_links_tables(expr, ctx.dialect));
    let non_lateral_from: Vec<&TableWithJoins> = select
        .from
        .iter()
        .filter(|twj| !is_lateral_factor(&twj.relation))
        .collect();

    if non_lateral_from.len() >= 2 && !where_links {
        let first_loc = table_with_joins_start_loc(&select.from[0]);
        let from_line = keyword_line_before(ctx.tokens, Keyword::FROM, first_loc);
        let line = if from_line > 0 {
            from_line
        } else {
            let second_line = table_with_joins_start_loc(non_lateral_from[1]).line as u32;
            if second_line > 0 {
                second_line
            } else {
                table_with_joins_start_loc(non_lateral_from[0]).line as u32
            }
        };
        ctx.emit(line, "tables-without-join-condition");
    }

    for twj in &select.from {
        check_joins_for_missing_condition(ctx, twj, where_links);
    }
}

fn is_lateral_factor(factor: &TableFactor) -> bool {
    matches!(
        factor,
        TableFactor::Derived { lateral: true, .. } | TableFactor::Function { lateral: true, .. }
    )
}

fn check_joins_for_missing_condition(
    ctx: &mut HazardCtx<'_>,
    twj: &TableWithJoins,
    where_links: bool,
) {
    if let TableFactor::NestedJoin {
        table_with_joins, ..
    } = &twj.relation
    {
        check_joins_for_missing_condition(ctx, table_with_joins, where_links);
    }
    for join in &twj.joins {
        if let TableFactor::NestedJoin {
            table_with_joins, ..
        } = &join.relation
        {
            check_joins_for_missing_condition(ctx, table_with_joins, where_links);
        }
        check_single_join_condition(ctx, join, where_links);
    }
}

fn check_single_join_condition(ctx: &mut HazardCtx<'_>, join: &Join, where_links: bool) {
    if is_lateral_factor(&join.relation) {
        return;
    }
    let rel_loc = table_factor_start_loc(&join.relation);
    if matches!(join.join_operator, JoinOperator::CrossJoin(_)) {
        let cross = keyword_pair_line_before(ctx.tokens, Keyword::CROSS, Keyword::JOIN, rel_loc);
        let line = if cross > 0 {
            cross
        } else {
            rel_loc.line as u32
        };
        ctx.emit(line, "tables-without-join-condition");
        return;
    }
    if join_has_no_constraint(&join.join_operator) && !where_links {
        let join_kw = keyword_line_before(ctx.tokens, Keyword::JOIN, rel_loc);
        let kw_line = if join_kw > 0 {
            join_kw
        } else {
            keyword_line_before(ctx.tokens, Keyword::STRAIGHT_JOIN, rel_loc)
        };
        let line = if kw_line > 0 {
            kw_line
        } else {
            rel_loc.line as u32
        };
        ctx.emit(line, "tables-without-join-condition");
    }
}

fn join_has_no_constraint(op: &JoinOperator) -> bool {
    !matches!(op, JoinOperator::CrossJoin(_) | JoinOperator::AsOf { .. })
        && matches!(join_constraint(op), Some(JoinConstraint::None))
}

fn expr_links_tables(root: &Expr, dialect: SqlDialect) -> bool {
    let mut stack = vec![root];
    while let Some(expr) = stack.pop() {
        match peel_nested(expr) {
            Expr::BinaryOp {
                left,
                op: BinaryOperator::And | BinaryOperator::Or,
                right,
            } => {
                stack.push(right);
                stack.push(left);
            }
            Expr::BinaryOp {
                left,
                op:
                    BinaryOperator::Eq
                    | BinaryOperator::NotEq
                    | BinaryOperator::Lt
                    | BinaryOperator::LtEq
                    | BinaryOperator::Gt
                    | BinaryOperator::GtEq
                    | BinaryOperator::Spaceship,
                right,
            } => {
                if sides_link_tables(left, right, dialect) {
                    return true;
                }
            }
            Expr::IsDistinctFrom(left, right) | Expr::IsNotDistinctFrom(left, right) => {
                if sides_link_tables(left, right, dialect) {
                    return true;
                }
            }
            Expr::UnaryOp { expr: inner, .. } => stack.push(inner),
            _ => {}
        }
    }
    false
}

fn sides_link_tables(left: &Expr, right: &Expr, dialect: SqlDialect) -> bool {
    if dialect == SqlDialect::Mssql && mssql_datediff_side_links_tables(left, right) {
        return true;
    }
    columns_link_tables(left, right, dialect)
}

fn columns_link_tables(left: &Expr, right: &Expr, dialect: SqlDialect) -> bool {
    let mut left_quals = BTreeSet::new();
    let mut right_quals = BTreeSet::new();
    let left_has_col = collect_column_qualifiers(left, dialect, &mut left_quals);
    let right_has_col = collect_column_qualifiers(right, dialect, &mut right_quals);
    if !left_has_col || !right_has_col {
        return false;
    }
    !(left_quals.len() == 1 && left_quals == right_quals)
}

fn mssql_datediff_side_links_tables(left: &Expr, right: &Expr) -> bool {
    mssql_datediff_links_tables(left) || mssql_datediff_links_tables(right)
}

fn mssql_datediff_links_tables(root: &Expr) -> bool {
    let mut stack = vec![root];
    while let Some(expr) = stack.pop() {
        let unwrapped = peel_nested(expr);
        match unwrapped {
            Expr::Subquery(_) | Expr::Exists { .. } => {}
            other => {
                if let Some((start, end)) = mssql_datediff_date_args(other)
                    && columns_link_tables(start, end, SqlDialect::Mssql)
                {
                    return true;
                }
                push_expr_children_rev(other, &mut stack);
            }
        }
    }
    false
}

fn mssql_datediff_date_args(expr: &Expr) -> Option<(&Expr, &Expr)> {
    let Expr::Function(func) = expr else {
        return None;
    };
    if !matches!(
        last_ident_lower(&func.name).as_deref(),
        Some("datediff" | "datediff_big")
    ) {
        return None;
    }
    let FunctionArguments::List(list) = &func.args else {
        return None;
    };
    let [_, start, end] = list.args.as_slice() else {
        return None;
    };
    Some((function_arg_expr(start)?, function_arg_expr(end)?))
}

fn qualifier_key(idents: &[Ident], dialect: SqlDialect) -> Vec<String> {
    if dialect != SqlDialect::Mssql {
        return vec![normalize_ident(&idents[0], dialect)];
    }
    let parts = idents[..idents.len() - 1]
        .iter()
        .map(|ident| normalize_ident(ident, dialect))
        .collect();
    canonicalize_mssql_table_parts(parts)
}

fn collect_column_qualifiers(
    root: &Expr,
    dialect: SqlDialect,
    quals: &mut BTreeSet<Vec<String>>,
) -> bool {
    let mut found = false;
    let mut stack = vec![root];
    while let Some(expr) = stack.pop() {
        let unwrapped = peel_nested(expr);
        match unwrapped {
            Expr::Identifier(ident) if !is_mssql_variable(ident, dialect) => found = true,
            Expr::Identifier(_) => {}
            Expr::CompoundIdentifier(idents) if idents.len() >= 2 => {
                quals.insert(qualifier_key(idents, dialect));
                found = true;
            }
            Expr::Subquery(_) | Expr::Exists { .. } => {}
            Expr::Function(func) if is_mssql_datepart_function(func, dialect) => {
                push_mssql_datepart_children_rev(func, &mut stack);
            }
            other => push_expr_children_rev(other, &mut stack),
        }
    }
    found
}

pub(super) fn check_distinct_over_join(ctx: &mut HazardCtx<'_>, select: &Select) {
    if !matches!(select.distinct, Some(Distinct::Distinct)) {
        return;
    }
    let table_count = count_from_tables(&select.from);
    if table_count < 2 {
        return;
    }
    let kw = keyword_line_at_or_after(ctx.tokens, Keyword::DISTINCT, select_start_loc(select));
    let line = if kw > 0 {
        kw
    } else {
        select_line(select, ctx.tokens)
    };
    ctx.emit(line, "distinct-over-join");
}

pub(super) fn check_join_without_aliases(ctx: &mut HazardCtx<'_>, select: &Select) {
    let mut total = 0usize;
    let mut missing_alias = false;
    let mut has_explicit_join = false;

    for twj in &select.from {
        if !twj.joins.is_empty() {
            has_explicit_join = true;
        }
        inspect_twj_aliases(twj, &mut total, &mut missing_alias);
    }

    if total < 2 || !missing_alias {
        return;
    }
    let start = select_start_loc(select);
    let kw = if has_explicit_join {
        keyword_line_at_or_after(ctx.tokens, Keyword::JOIN, start)
    } else {
        keyword_line_at_or_after(ctx.tokens, Keyword::FROM, start)
    };
    let line = if kw > 0 {
        kw
    } else {
        table_with_joins_start_loc(&select.from[0]).line as u32
    };
    ctx.emit(line, "join-without-aliases");
}

fn inspect_twj_aliases(twj: &TableWithJoins, total: &mut usize, missing_alias: &mut bool) {
    inspect_factor_alias(&twj.relation, total, missing_alias);
    for join in &twj.joins {
        inspect_factor_alias(&join.relation, total, missing_alias);
    }
}

fn inspect_factor_alias(factor: &TableFactor, total: &mut usize, missing_alias: &mut bool) {
    if let TableFactor::NestedJoin {
        table_with_joins, ..
    } = factor
    {
        inspect_twj_aliases(table_with_joins, total, missing_alias);
        return;
    }
    *total += 1;
    if !table_factor_has_alias(factor) {
        *missing_alias = true;
    }
}

fn table_factor_has_alias(factor: &TableFactor) -> bool {
    match factor {
        TableFactor::Table { alias, .. }
        | TableFactor::Derived { alias, .. }
        | TableFactor::TableFunction { alias, .. }
        | TableFactor::Function { alias, .. }
        | TableFactor::UNNEST { alias, .. }
        | TableFactor::JsonTable { alias, .. }
        | TableFactor::OpenJsonTable { alias, .. }
        | TableFactor::NestedJoin { alias, .. }
        | TableFactor::Pivot { alias, .. }
        | TableFactor::Unpivot { alias, .. }
        | TableFactor::MatchRecognize { alias, .. } => alias.is_some(),
        _ => true,
    }
}

fn count_from_tables(from: &[TableWithJoins]) -> usize {
    from.iter().map(count_twj_tables).sum()
}

fn count_twj_tables(twj: &TableWithJoins) -> usize {
    let base = count_factor_tables(&twj.relation);
    let joined: usize = twj
        .joins
        .iter()
        .map(|j| count_factor_tables(&j.relation))
        .sum();
    base + joined
}

fn count_factor_tables(factor: &TableFactor) -> usize {
    match factor {
        TableFactor::NestedJoin {
            table_with_joins, ..
        } => count_twj_tables(table_with_joins),
        _ => 1,
    }
}

pub(super) fn record_table_factor_read(
    factor: &TableFactor,
    dialect: SqlDialect,
    cte_scopes: &[BTreeSet<String>],
    reads: &mut BTreeMap<Vec<String>, Vec<u32>>,
) {
    let TableFactor::Table {
        name, args: None, ..
    } = factor
    else {
        return;
    };
    let Some(raw_key) = object_name_key(name, dialect) else {
        return;
    };
    if raw_key.len() == 1 && is_cte_in_scope(&raw_key[0], cte_scopes) {
        return;
    }
    let key = canonicalize_table_read_key(raw_key, dialect);
    let line = object_name_start_loc(name).line as u32;
    reads.entry(key).or_default().push(line);
}

fn canonicalize_table_read_key(parts: Vec<String>, dialect: SqlDialect) -> Vec<String> {
    if dialect != SqlDialect::Mssql {
        return parts;
    }
    canonicalize_mssql_table_parts(parts)
}

struct MssqlUpdateTarget<'a> {
    key: Vec<String>,
    alias: Option<String>,
    is_cte: bool,
    cte_scopes: &'a [BTreeSet<String>],
}

pub(super) fn is_mssql_update_target_bound_in_from(
    target: &TableWithJoins,
    from_tables: &[TableWithJoins],
    cte_scopes: &[BTreeSet<String>],
) -> bool {
    if !target.joins.is_empty() {
        return false;
    }
    let TableFactor::Table {
        name,
        alias: None,
        args: None,
        ..
    } = &target.relation
    else {
        return false;
    };
    let Some(raw_target) = object_name_key(name, SqlDialect::Mssql) else {
        return false;
    };
    let is_cte = raw_target.len() == 1 && is_cte_in_scope(&raw_target[0], cte_scopes);
    let alias = (raw_target.len() == 1).then(|| raw_target[0].clone());
    let bound_target = MssqlUpdateTarget {
        key: canonicalize_mssql_table_parts(raw_target),
        alias,
        is_cte,
        cte_scopes,
    };
    from_tables
        .iter()
        .any(|twj| twj_binds_mssql_update_target(twj, &bound_target))
}

fn twj_binds_mssql_update_target(twj: &TableWithJoins, target: &MssqlUpdateTarget<'_>) -> bool {
    factor_binds_mssql_update_target(&twj.relation, target)
        || twj
            .joins
            .iter()
            .any(|join| factor_binds_mssql_update_target(&join.relation, target))
}

fn factor_binds_mssql_update_target(factor: &TableFactor, target: &MssqlUpdateTarget<'_>) -> bool {
    match factor {
        TableFactor::NestedJoin {
            table_with_joins, ..
        } => twj_binds_mssql_update_target(table_with_joins, target),
        TableFactor::Table {
            name,
            alias,
            args: None,
            ..
        } => {
            if let Some(target_alias) = target.alias.as_deref()
                && alias
                    .as_ref()
                    .is_some_and(|a| normalize_ident(&a.name, SqlDialect::Mssql) == target_alias)
            {
                return true;
            }
            let Some(raw_from) = object_name_key(name, SqlDialect::Mssql) else {
                return false;
            };
            let from_is_cte =
                raw_from.len() == 1 && is_cte_in_scope(&raw_from[0], target.cte_scopes);
            target.is_cte == from_is_cte
                && canonicalize_mssql_table_parts(raw_from).as_slice() == target.key.as_slice()
        }
        _ => false,
    }
}

pub(super) fn emit_table_read_twice(
    ctx: &mut HazardCtx<'_>,
    reads: &BTreeMap<Vec<String>, Vec<u32>>,
) {
    for lines in reads.values() {
        if lines.len() > 1 {
            let line = lines[1];
            let resolved = if line > 0 {
                line
            } else {
                first_keyword_line(ctx.tokens, Keyword::FROM)
            };
            ctx.emit(resolved, "table-read-twice");
        }
    }
}
