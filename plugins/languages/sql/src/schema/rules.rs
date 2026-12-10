use std::collections::BTreeSet;

use codeint_model::HazardLine;
use sqlparser::ast::{
    Assignment, AssignmentTarget, BinaryOperator, Delete, Expr, ExprWithAlias, FromTable,
    GroupByExpr, Insert, Join, JoinConstraint, JoinOperator, Merge, MergeAction, MergeClauseKind,
    MergeInsertExpr, MergeInsertKind, MergeUpdateKind, ObjectName, OrderBy, OrderByExpr,
    OrderByKind, Query, Select, SelectItem, SetExpr, Statement, TableFactor, TableFunctionArgs,
    TableObject, TableWithJoins, Update, UpdateTableFromKind, Values,
};
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::TokenWithSpan;

use crate::ast_loc::{
    MssqlCompoundPart, collect_mssql_compound_parts, is_mssql_tvf_args, is_mssql_variable,
    mssql_alter_view_query, mssql_tvf_arg_exprs, peel_nested,
};
use crate::flagged::{projection_contains_aggregate, select_has_group_by};
use crate::mssql_target::{
    MssqlDmlTargetInFrom, resolve_mssql_dml_target_in_from, resolve_mssql_update_target_in_from,
};
use crate::schema::artifact::{
    ClauseKind, ConstrainedRef, SchemaCheck, ScopeDef, SqlFileArtifact, TableBindingDef,
    evaluate_artifact_checks,
};
use crate::schema::expr::{
    ExprContext, ExprExtractor, collect_conjunct_refs, extract_expr, extract_filter_expr,
    push_constrained_ref, resolve_expr_line, resolve_fallback_line,
};
use crate::schema::scope::collect_select_aliases;
use crate::schema::types::{SqlSchema, normalize_ident, object_name_last_ident, split_object_name};
use crate::{ParsedSqlStatement, SqlDialect};

const SCHEMA_RULES: &[&str] = &[
    "filter-on-unindexed-column",
    "join-on-unindexed-column",
    "order-by-unindexed-column",
    "text-compared-to-number",
    "unknown-column",
];

pub fn schema_hazard_rules() -> impl Iterator<Item = &'static str> {
    SCHEMA_RULES.iter().copied()
}

pub fn collect_schema_hazards(
    statements: &[ParsedSqlStatement],
    schema: &SqlSchema,
    dialect: SqlDialect,
) -> Vec<HazardLine> {
    if schema.is_empty() {
        return Vec::new();
    }
    let (scopes, checks) = extract_scopes_and_checks(statements, dialect);
    let artifact = SqlFileArtifact {
        is_down_migration: false,
        ddl_ops: Vec::new(),
        scopes,
        checks,
    };
    evaluate_artifact_checks(&artifact, schema)
}

pub(crate) fn extract_scopes_and_checks(
    statements: &[ParsedSqlStatement],
    dialect: SqlDialect,
) -> (Vec<ScopeDef>, Vec<SchemaCheck>) {
    let mut scopes = Vec::new();
    let mut checks = Vec::new();
    for parsed in statements {
        let mut extractor = SchemaCheckExtractor {
            dialect,
            tokens: &parsed.tokens,
            stmt_start_line: parsed.start_line,
            scopes: &mut scopes,
            checks: &mut checks,
        };
        extractor.visit_statement(&parsed.statement);
    }
    (scopes, checks)
}

struct SchemaCheckExtractor<'a> {
    dialect: SqlDialect,
    tokens: &'a [TokenWithSpan],
    stmt_start_line: u32,
    scopes: &'a mut Vec<ScopeDef>,
    checks: &'a mut Vec<SchemaCheck>,
}

impl ExprExtractor for SchemaCheckExtractor<'_> {
    fn tokens(&self) -> &[TokenWithSpan] {
        self.tokens
    }

    fn stmt_start_line(&self) -> u32 {
        self.stmt_start_line
    }

    fn dialect(&self) -> SqlDialect {
        self.dialect
    }

    fn push_check(&mut self, check: SchemaCheck) {
        self.checks.push(check);
    }

    fn visit_subquery(&mut self, query: &Query, parent_scope: u32, parent_ctes: &BTreeSet<String>) {
        self.visit_query_in_parent(query, parent_scope, parent_ctes);
    }
}

fn statement_root_query(stmt: &Statement, dialect: SqlDialect) -> Option<&Query> {
    match stmt {
        Statement::Query(query) => Some(query),
        Statement::CreateView(view) => Some(&view.query),
        Statement::CreateTable(table) => table.query.as_deref(),
        _ if dialect == SqlDialect::Mssql => mssql_alter_view_query(stmt),
        _ => None,
    }
}

impl SchemaCheckExtractor<'_> {
    fn alloc_scope(&mut self, parent: Option<u32>, bindings: Vec<TableBindingDef>) -> u32 {
        let depth = parent
            .and_then(|idx| self.scopes.get(idx as usize))
            .map_or(0, |scope| scope.depth + 1);
        let id = self.scopes.len() as u32;
        self.scopes.push(ScopeDef {
            depth,
            parent,
            bindings,
        });
        id
    }

    fn visit_statement(&mut self, stmt: &Statement) {
        if let Some(query) = statement_root_query(stmt, self.dialect) {
            self.visit_query(query, BTreeSet::new());
            return;
        }
        match stmt {
            Statement::Explain { statement, .. } => self.visit_statement(statement),
            Statement::Insert(insert) => self.visit_insert(insert),
            Statement::Update(update) => self.visit_update(update),
            Statement::Delete(delete) => self.visit_delete(delete),
            Statement::Merge(merge) => self.visit_merge(merge),
            _ if self.dialect == SqlDialect::Mssql => self.visit_mssql_compound(stmt),
            _ => {}
        }
    }

    fn visit_mssql_compound(&mut self, stmt: &Statement) {
        for part in collect_mssql_compound_parts(stmt) {
            match part {
                MssqlCompoundPart::Condition(expr) => {
                    let empty = BTreeSet::new();
                    let scope_id = self.alloc_scope(None, Vec::new());
                    extract_expr(
                        self,
                        expr,
                        ExprContext::new(scope_id, &empty, &empty, ClauseKind::General, &[]),
                    );
                }
                MssqlCompoundPart::Statement(inner) => self.visit_statement(inner),
                MssqlCompoundPart::ReturnSelect(select) => {
                    let empty = BTreeSet::new();
                    self.visit_select(select, None, &empty, None);
                }
                MssqlCompoundPart::ReturnQuery(query) => {
                    self.visit_query(query, BTreeSet::new());
                }
            }
        }
    }

    fn visit_insert(&mut self, insert: &Insert) {
        let empty = BTreeSet::new();
        self.visit_insert_with_ctes(insert, &empty);
    }

    fn visit_insert_with_ctes(&mut self, insert: &Insert, cte_names: &BTreeSet<String>) {
        if let TableObject::TableName(table_name) = &insert.table
            && let Some((table_schema, name)) = split_object_name(table_name, self.dialect)
            && !is_cte_table_ref(table_name, &table_schema, &name, cte_names, self.dialect)
        {
            for col_obj in &insert.columns {
                self.record_target_column(&table_schema, &name, col_obj);
            }
        }
        if let Some(source) = &insert.source {
            self.visit_query(source, cte_names.clone());
        }
    }

    fn visit_update(&mut self, update: &Update) {
        let empty = BTreeSet::new();
        self.visit_update_with_ctes(update, &empty);
    }

    fn visit_update_with_ctes(&mut self, update: &Update, cte_names: &BTreeSet<String>) {
        let from_tables = update_from_tables(update);
        let (scope_id, target_table) = self.build_update_scope(update, from_tables, cte_names);
        self.visit_table_with_joins_subqueries(&update.table, scope_id, cte_names);
        self.check_table_with_joins_conditions(&update.table, scope_id, cte_names);
        if self.dialect == SqlDialect::Mssql {
            for twj in from_tables {
                self.visit_table_with_joins_subqueries(twj, scope_id, cte_names);
                self.check_table_with_joins_conditions(twj, scope_id, cte_names);
            }
        }

        for assign in &update.assignments {
            self.visit_assignment(assign, target_table.as_ref(), scope_id, cte_names);
        }
        self.check_dml_tail(
            update.selection.as_ref(),
            update.returning.as_deref(),
            &update.order_by,
            scope_id,
            cte_names,
        );
    }

    fn visit_assignment(
        &mut self,
        assign: &Assignment,
        target_table: Option<&(Option<String>, String)>,
        scope_id: u32,
        cte_names: &BTreeSet<String>,
    ) {
        if self.dialect == SqlDialect::Mssql
            && is_mssql_var_assignment_target(&assign.target, self.dialect)
            && let Some((col_expr, rhs)) =
                extract_mssql_chained_assignment(&assign.value, self.dialect)
        {
            if let Some((table_schema, table_name)) = target_table
                && let Some(target_col_expr) = col_expr
            {
                self.record_expr_target_column(table_schema, table_name, target_col_expr);
            }
            self.extract_general_expr(rhs, scope_id, cte_names);
            return;
        }
        if let Some((table_schema, table_name)) = target_table {
            self.record_assignment_target(table_schema, table_name, &assign.target);
        }
        self.extract_general_expr(&assign.value, scope_id, cte_names);
    }

    fn extract_general_expr(&mut self, expr: &Expr, scope_id: u32, cte_names: &BTreeSet<String>) {
        let empty = BTreeSet::new();
        extract_expr(
            self,
            expr,
            ExprContext::new(scope_id, cte_names, &empty, ClauseKind::General, &[]),
        );
    }

    fn build_update_scope(
        &mut self,
        update: &Update,
        from_tables: &[TableWithJoins],
        cte_names: &BTreeSet<String>,
    ) -> (u32, Option<(Option<String>, String)>) {
        let mut from_bindings = Vec::new();
        for twj in from_tables {
            collect_table_with_joins_bindings(twj, cte_names, self.dialect, &mut from_bindings);
        }
        let target_in_from = if self.dialect == SqlDialect::Mssql && update.from.is_some() {
            resolve_mssql_update_target_in_from(&update.table, from_tables, &|name| {
                cte_names.contains(name)
            })
        } else {
            MssqlDmlTargetInFrom::NotBound
        };

        let mut bindings = Vec::new();
        if !target_in_from.is_bound() {
            collect_table_with_joins_bindings(
                &update.table,
                cte_names,
                self.dialect,
                &mut bindings,
            );
        }
        bindings.extend(from_bindings);

        let scope_id = self.alloc_scope(None, bindings);
        let target_table = match target_in_from {
            MssqlDmlTargetInFrom::AliasTable(schema, table) => Some((schema, table)),
            MssqlDmlTargetInFrom::AliasUnresolvable => None,
            MssqlDmlTargetInFrom::SameTable | MssqlDmlTargetInFrom::NotBound => {
                extract_single_factor_table(&update.table.relation, cte_names, self.dialect)
            }
        };
        (scope_id, target_table)
    }

    fn visit_delete(&mut self, delete: &Delete) {
        let empty = BTreeSet::new();
        self.visit_delete_with_ctes(delete, &empty);
    }

    fn visit_delete_with_ctes(&mut self, delete: &Delete, cte_names: &BTreeSet<String>) {
        let mut bindings = Vec::new();
        let from_tables = match &delete.from {
            FromTable::WithFromKeyword(tables) | FromTable::WithoutKeyword(tables) => tables,
        };
        if self.dialect == SqlDialect::Mssql {
            collect_mssql_delete_target_bindings(
                &delete.tables,
                from_tables,
                cte_names,
                &mut bindings,
            );
        }
        for twj in from_tables {
            collect_table_with_joins_bindings(twj, cte_names, self.dialect, &mut bindings);
        }
        if let Some(using) = &delete.using {
            for twj in using {
                collect_table_with_joins_bindings(twj, cte_names, self.dialect, &mut bindings);
            }
        }
        let scope_id = self.alloc_scope(None, bindings);
        for twj in from_tables {
            self.visit_table_with_joins_subqueries(twj, scope_id, cte_names);
            self.check_table_with_joins_conditions(twj, scope_id, cte_names);
        }
        self.check_dml_tail(
            delete.selection.as_ref(),
            delete.returning.as_deref(),
            &delete.order_by,
            scope_id,
            cte_names,
        );
    }

    fn check_dml_tail(
        &mut self,
        selection: Option<&Expr>,
        returning: Option<&[SelectItem]>,
        order_by: &[OrderByExpr],
        scope_id: u32,
        cte_names: &BTreeSet<String>,
    ) {
        let empty = BTreeSet::new();
        let mut order_prefix = Vec::new();
        if let Some(filter) = selection {
            extract_filter_expr(
                self,
                filter,
                ExprContext::new(scope_id, cte_names, &empty, ClauseKind::Filter, &[]),
            );
            collect_conjunct_refs(filter, &empty, true, self.dialect, &mut order_prefix);
        }
        if let Some(items) = returning {
            self.check_select_items(items, scope_id, cte_names, &empty);
        }
        self.check_order_by_exprs(order_by, scope_id, cte_names, &empty, order_prefix, false);
    }

    fn visit_merge(&mut self, merge: &Merge) {
        let empty = BTreeSet::new();
        self.visit_merge_with_ctes(merge, &empty);
    }

    fn visit_merge_with_ctes(&mut self, merge: &Merge, cte_names: &BTreeSet<String>) {
        let empty = BTreeSet::new();
        let mut target_bindings = Vec::new();
        collect_table_factor_bindings(&merge.table, cte_names, self.dialect, &mut target_bindings);
        let mut source_bindings = Vec::new();
        collect_table_factor_bindings(&merge.source, cte_names, self.dialect, &mut source_bindings);
        let mut combined_bindings = target_bindings.clone();
        combined_bindings.extend(source_bindings.iter().cloned());
        let scope_id = self.alloc_scope(None, combined_bindings);
        if self.dialect == SqlDialect::Mssql {
            self.visit_mssql_merge_with_ctes(
                merge,
                cte_names,
                scope_id,
                target_bindings,
                source_bindings,
            );
            return;
        }
        self.visit_table_factor_subqueries(&merge.table, scope_id, cte_names);
        self.visit_table_factor_subqueries(&merge.source, scope_id, cte_names);
        extract_filter_expr(
            self,
            &merge.on,
            ExprContext::new(scope_id, cte_names, &empty, ClauseKind::JoinOn, &[]),
        );
        for clause in &merge.clauses {
            if let Some(predicate) = &clause.predicate {
                extract_filter_expr(
                    self,
                    predicate,
                    ExprContext::new(scope_id, cte_names, &empty, ClauseKind::Filter, &[]),
                );
            }
        }
    }

    fn visit_mssql_merge_with_ctes(
        &mut self,
        merge: &Merge,
        cte_names: &BTreeSet<String>,
        combined_scope_id: u32,
        target_bindings: Vec<TableBindingDef>,
        source_bindings: Vec<TableBindingDef>,
    ) {
        let empty = BTreeSet::new();
        let target_scope_id = self.alloc_scope(None, target_bindings);
        let source_scope_id = self.alloc_scope(None, source_bindings);
        self.visit_mssql_table_factor(&merge.table, MssqlJoinScope::default(), None, cte_names);
        self.visit_mssql_table_factor(&merge.source, MssqlJoinScope::default(), None, cte_names);
        extract_filter_expr(
            self,
            &merge.on,
            ExprContext::new(
                combined_scope_id,
                cte_names,
                &empty,
                ClauseKind::JoinOn,
                &[],
            ),
        );
        let target_table = extract_single_factor_table(&merge.table, cte_names, self.dialect);
        for clause in &merge.clauses {
            let clause_scope_id = match clause.clause_kind {
                MergeClauseKind::Matched => combined_scope_id,
                MergeClauseKind::NotMatchedBySource => target_scope_id,
                MergeClauseKind::NotMatched | MergeClauseKind::NotMatchedByTarget => {
                    source_scope_id
                }
            };
            if let Some(predicate) = &clause.predicate {
                extract_filter_expr(
                    self,
                    predicate,
                    ExprContext::new(clause_scope_id, cte_names, &empty, ClauseKind::Filter, &[]),
                );
            }
            self.visit_mssql_merge_action(
                &clause.action,
                target_table.as_ref(),
                clause_scope_id,
                cte_names,
            );
        }
    }

    fn visit_mssql_merge_action(
        &mut self,
        action: &MergeAction,
        target_table: Option<&(Option<String>, String)>,
        scope_id: u32,
        cte_names: &BTreeSet<String>,
    ) {
        match action {
            MergeAction::Update(update) => {
                if let MergeUpdateKind::Set(assignments) = &update.kind {
                    for assign in assignments {
                        self.visit_assignment(assign, target_table, scope_id, cte_names);
                    }
                }
            }
            MergeAction::Insert(insert) => {
                self.visit_mssql_merge_insert(insert, target_table, scope_id, cte_names);
            }
            MergeAction::Delete { .. } | MergeAction::DoNothing { .. } => {}
        }
    }

    fn visit_mssql_merge_insert(
        &mut self,
        insert: &MergeInsertExpr,
        target_table: Option<&(Option<String>, String)>,
        scope_id: u32,
        cte_names: &BTreeSet<String>,
    ) {
        if let Some((table_schema, table_name)) = target_table {
            for col_obj in &insert.columns {
                self.record_target_column(table_schema, table_name, col_obj);
            }
        }
        let MergeInsertKind::Values(values) = &insert.kind else {
            return;
        };
        for expr in values.rows.iter().flat_map(|row| row.iter()) {
            self.extract_general_expr(expr, scope_id, cte_names);
        }
    }

    fn visit_mssql_dml_with_ctes(&mut self, stmt: &Statement, cte_names: &BTreeSet<String>) {
        match stmt {
            Statement::Insert(insert) => self.visit_insert_with_ctes(insert, cte_names),
            Statement::Update(update) => self.visit_update_with_ctes(update, cte_names),
            Statement::Delete(delete) => self.visit_delete_with_ctes(delete, cte_names),
            Statement::Merge(merge) => self.visit_merge_with_ctes(merge, cte_names),
            _ => self.visit_statement(stmt),
        }
    }

    fn visit_query(&mut self, query: &Query, outer_ctes: BTreeSet<String>) {
        let cte_names = self.collect_and_visit_ctes(query, outer_ctes);
        self.visit_set_expr(&query.body, query.order_by.as_ref(), cte_names, None);
    }

    fn visit_query_in_parent(
        &mut self,
        query: &Query,
        parent_scope: u32,
        parent_ctes: &BTreeSet<String>,
    ) {
        let cte_names = self.collect_and_visit_ctes(query, parent_ctes.clone());
        self.visit_set_expr(
            &query.body,
            query.order_by.as_ref(),
            cte_names,
            Some(parent_scope),
        );
    }

    fn collect_and_visit_ctes(
        &mut self,
        query: &Query,
        mut cte_names: BTreeSet<String>,
    ) -> BTreeSet<String> {
        if let Some(with) = &query.with {
            for cte in &with.cte_tables {
                let name = normalize_ident(&cte.alias.name, self.dialect);
                let mut visible = cte_names.clone();
                if with.recursive || self.dialect == SqlDialect::Mssql {
                    visible.insert(name.clone());
                }
                self.visit_query(&cte.query, visible);
                cte_names.insert(name);
            }
        }
        cte_names
    }

    fn visit_set_expr(
        &mut self,
        set_expr: &SetExpr,
        order_by: Option<&OrderBy>,
        cte_names: BTreeSet<String>,
        parent_scope: Option<u32>,
    ) {
        let mut stack = vec![(set_expr, order_by)];
        while let Some((current, current_order_by)) = stack.pop() {
            match current {
                SetExpr::Select(select) => {
                    self.visit_select(select, current_order_by, &cte_names, parent_scope);
                }
                SetExpr::Query(inner) => self.visit_nested_query(inner, &cte_names, parent_scope),
                SetExpr::SetOperation { left, right, .. } => {
                    stack.push((right, None));
                    stack.push((left, None));
                }
                SetExpr::Values(values) if self.dialect == SqlDialect::Mssql => {
                    self.visit_mssql_values(values, parent_scope, &cte_names);
                }
                SetExpr::Insert(stmt)
                | SetExpr::Update(stmt)
                | SetExpr::Delete(stmt)
                | SetExpr::Merge(stmt) => self.visit_set_expr_dml(stmt, &cte_names),
                _ => {}
            }
        }
    }

    fn visit_nested_query(
        &mut self,
        inner: &Query,
        cte_names: &BTreeSet<String>,
        parent_scope: Option<u32>,
    ) {
        match parent_scope {
            Some(parent) => self.visit_query_in_parent(inner, parent, cte_names),
            None => self.visit_query(inner, cte_names.clone()),
        }
    }

    fn visit_mssql_values(
        &mut self,
        values: &Values,
        parent_scope: Option<u32>,
        cte_names: &BTreeSet<String>,
    ) {
        let scope_id = parent_scope.unwrap_or_else(|| self.alloc_scope(None, Vec::new()));
        for expr in values.rows.iter().flat_map(|row| row.iter()) {
            self.extract_general_expr(expr, scope_id, cte_names);
        }
    }

    fn visit_set_expr_dml(&mut self, stmt: &Statement, cte_names: &BTreeSet<String>) {
        if self.dialect == SqlDialect::Mssql {
            self.visit_mssql_dml_with_ctes(stmt, cte_names);
        } else {
            self.visit_statement(stmt);
        }
    }

    fn visit_select(
        &mut self,
        select: &Select,
        order_by: Option<&OrderBy>,
        cte_names: &BTreeSet<String>,
        parent_scope: Option<u32>,
    ) {
        let mut bindings = Vec::new();
        for twj in &select.from {
            collect_table_with_joins_bindings(twj, cte_names, self.dialect, &mut bindings);
        }
        let scope_id = self.alloc_scope(parent_scope, bindings);
        let empty = BTreeSet::new();
        let select_aliases = collect_select_aliases(&select.projection, self.dialect);

        for twj in &select.from {
            self.visit_table_with_joins_subqueries(twj, scope_id, cte_names);
            self.check_table_with_joins_conditions(twj, scope_id, cte_names);
        }
        self.check_select_items(&select.projection, scope_id, cte_names, &empty);
        if let Some(prewhere) = &select.prewhere {
            extract_filter_expr(
                self,
                prewhere,
                ExprContext::new(scope_id, cte_names, &empty, ClauseKind::Filter, &[]),
            );
        }
        if let Some(selection) = &select.selection {
            extract_filter_expr(
                self,
                selection,
                ExprContext::new(scope_id, cte_names, &empty, ClauseKind::Filter, &[]),
            );
        }
        self.check_select_post_clauses(select, order_by, scope_id, cte_names, &select_aliases);
    }

    fn check_select_post_clauses(
        &mut self,
        select: &Select,
        order_by: Option<&OrderBy>,
        scope_id: u32,
        cte_names: &BTreeSet<String>,
        select_aliases: &BTreeSet<String>,
    ) {
        if let GroupByExpr::Expressions(exprs, _) = &select.group_by {
            let ctx = ExprContext::new(
                scope_id,
                cte_names,
                select_aliases,
                ClauseKind::General,
                &[],
            );
            for expr in exprs {
                extract_expr(self, expr, ctx);
            }
        }
        if let Some(having) = &select.having {
            extract_expr(
                self,
                having,
                ExprContext::new(
                    scope_id,
                    cte_names,
                    select_aliases,
                    ClauseKind::General,
                    &[],
                ),
            );
        }
        if let Some(qualify) = &select.qualify {
            extract_expr(
                self,
                qualify,
                ExprContext::new(
                    scope_id,
                    cte_names,
                    select_aliases,
                    ClauseKind::General,
                    &[],
                ),
            );
        }
        if let Some(order) = order_by
            && let OrderByKind::Expressions(exprs) = &order.kind
        {
            let order_prefix = collect_select_order_prefix(select, self.dialect);
            let grouped = select_has_grouping_or_aggregates(select, self.dialect);
            self.check_order_by_exprs(
                exprs,
                scope_id,
                cte_names,
                select_aliases,
                order_prefix,
                grouped,
            );
        }
    }

    fn check_select_items(
        &mut self,
        items: &[SelectItem],
        scope_id: u32,
        cte_names: &BTreeSet<String>,
        excluded: &BTreeSet<String>,
    ) {
        let ctx = ExprContext::new(scope_id, cte_names, excluded, ClauseKind::General, &[]);
        for item in items {
            match item {
                SelectItem::UnnamedExpr(expr)
                | SelectItem::ExprWithAlias { expr, .. }
                | SelectItem::ExprWithAliases { expr, .. } => {
                    extract_expr(self, expr, ctx);
                }
                SelectItem::QualifiedWildcard(_, _) | SelectItem::Wildcard(_) => {}
            }
        }
    }

    fn check_order_by_exprs(
        &mut self,
        exprs: &[OrderByExpr],
        scope_id: u32,
        cte_names: &BTreeSet<String>,
        excluded: &BTreeSet<String>,
        mut prefix: Vec<ConstrainedRef>,
        in_grouped_query: bool,
    ) {
        for order_expr in exprs {
            let ctx =
                ExprContext::order_by(scope_id, cte_names, excluded, &prefix, in_grouped_query);
            extract_expr(self, &order_expr.expr, ctx);
            push_constrained_ref(&order_expr.expr, excluded, self.dialect, &mut prefix);
        }
    }

    fn visit_table_with_joins_subqueries(
        &mut self,
        twj: &TableWithJoins,
        scope_id: u32,
        cte_names: &BTreeSet<String>,
    ) {
        if self.dialect == SqlDialect::Mssql {
            let parent_scope = self
                .scopes
                .get(scope_id as usize)
                .and_then(|scope| scope.parent);
            let mut left_bindings = Vec::new();
            self.visit_mssql_twj_subqueries(
                twj,
                MssqlJoinScope::from_parent(parent_scope),
                &mut left_bindings,
                cte_names,
            );
            return;
        }
        self.visit_table_factor_subqueries(&twj.relation, scope_id, cte_names);
        for join in &twj.joins {
            self.visit_table_factor_subqueries(&join.relation, scope_id, cte_names);
        }
    }

    fn visit_table_factor_subqueries(
        &mut self,
        factor: &TableFactor,
        scope_id: u32,
        cte_names: &BTreeSet<String>,
    ) {
        match factor {
            TableFactor::Derived {
                lateral, subquery, ..
            } => {
                if *lateral {
                    self.visit_query_in_parent(subquery, scope_id, cte_names);
                } else {
                    self.visit_query(subquery, cte_names.clone());
                }
            }
            TableFactor::NestedJoin {
                table_with_joins, ..
            } => self.visit_table_with_joins_subqueries(table_with_joins, scope_id, cte_names),
            _ => {}
        }
    }

    fn visit_mssql_twj_subqueries(
        &mut self,
        twj: &TableWithJoins,
        scope: MssqlJoinScope,
        left_bindings: &mut Vec<TableBindingDef>,
        cte_names: &BTreeSet<String>,
    ) {
        self.visit_mssql_factor_and_collect(&twj.relation, scope, None, left_bindings, cte_names);
        for join in &twj.joins {
            let lateral_scope = matches!(
                join.join_operator,
                JoinOperator::CrossApply | JoinOperator::OuterApply
            )
            .then(|| self.alloc_scope(scope.parent, left_bindings.clone()));
            self.visit_mssql_factor_and_collect(
                &join.relation,
                scope,
                lateral_scope,
                left_bindings,
                cte_names,
            );
        }
    }

    fn visit_mssql_factor_and_collect(
        &mut self,
        factor: &TableFactor,
        scope: MssqlJoinScope,
        lateral_scope: Option<u32>,
        left_bindings: &mut Vec<TableBindingDef>,
        cte_names: &BTreeSet<String>,
    ) {
        if let TableFactor::NestedJoin {
            table_with_joins, ..
        } = factor
        {
            let mut nested_left = Vec::new();
            self.visit_mssql_twj_subqueries(
                table_with_joins,
                scope.nested(lateral_scope),
                &mut nested_left,
                cte_names,
            );
            left_bindings.extend(nested_left);
            return;
        }
        self.visit_mssql_table_factor(factor, scope, lateral_scope, cte_names);
        collect_table_factor_bindings(factor, cte_names, self.dialect, left_bindings);
    }

    fn visit_mssql_table_factor(
        &mut self,
        factor: &TableFactor,
        scope: MssqlJoinScope,
        lateral_scope: Option<u32>,
        cte_names: &BTreeSet<String>,
    ) {
        match factor {
            TableFactor::Derived {
                lateral, subquery, ..
            } => {
                self.visit_mssql_derived_factor(subquery, *lateral, scope, lateral_scope, cte_names)
            }
            TableFactor::NestedJoin {
                table_with_joins, ..
            } => {
                let mut nested_left = Vec::new();
                self.visit_mssql_twj_subqueries(
                    table_with_joins,
                    scope.nested(lateral_scope),
                    &mut nested_left,
                    cte_names,
                );
            }
            TableFactor::Pivot {
                table,
                aggregate_functions,
                value_column,
                ..
            } => {
                self.visit_mssql_table_factor(table, scope, lateral_scope, cte_names);
                self.check_mssql_pivot_columns(table, aggregate_functions, value_column, cte_names);
            }
            TableFactor::Unpivot { table, columns, .. } => {
                self.visit_mssql_table_factor(table, scope, lateral_scope, cte_names);
                self.check_mssql_unpivot_columns(table, columns, cte_names);
            }
            TableFactor::OpenJsonTable { json_expr, .. } => {
                let expr_scope = self.mssql_factor_expr_scope(scope.parent, lateral_scope);
                self.extract_general_expr(json_expr, expr_scope, cte_names);
            }
            TableFactor::Table {
                args: Some(table_args),
                ..
            } => self.visit_mssql_tvf_args(table_args, scope.parent, lateral_scope, cte_names),
            _ => {}
        }
    }

    fn visit_mssql_derived_factor(
        &mut self,
        subquery: &Query,
        lateral: bool,
        scope: MssqlJoinScope,
        lateral_scope: Option<u32>,
        cte_names: &BTreeSet<String>,
    ) {
        let derived_parent = if lateral || is_mssql_values_query(subquery) {
            lateral_scope.or(scope.parent)
        } else {
            lateral_scope.or(scope.apply)
        };
        if let Some(parent) = derived_parent {
            self.visit_query_in_parent(subquery, parent, cte_names);
        } else {
            self.visit_query(subquery, cte_names.clone());
        }
    }

    fn visit_mssql_tvf_args(
        &mut self,
        table_args: &TableFunctionArgs,
        parent_scope: Option<u32>,
        lateral_scope: Option<u32>,
        cte_names: &BTreeSet<String>,
    ) {
        let exprs = mssql_tvf_arg_exprs(table_args);
        if exprs.is_empty() {
            return;
        }
        let expr_scope = self.mssql_factor_expr_scope(parent_scope, lateral_scope);
        for expr in exprs {
            self.extract_general_expr(expr, expr_scope, cte_names);
        }
    }

    fn mssql_factor_expr_scope(
        &mut self,
        parent_scope: Option<u32>,
        lateral_scope: Option<u32>,
    ) -> u32 {
        lateral_scope
            .or(parent_scope)
            .unwrap_or_else(|| self.alloc_scope(None, Vec::new()))
    }

    fn alloc_direct_table_scope(
        &mut self,
        table: &TableFactor,
        cte_names: &BTreeSet<String>,
    ) -> Option<u32> {
        extract_single_factor_table(table, cte_names, self.dialect)?;
        let mut bindings = Vec::new();
        collect_table_factor_bindings(table, cte_names, self.dialect, &mut bindings);
        Some(self.alloc_scope(None, bindings))
    }

    fn check_mssql_pivot_columns(
        &mut self,
        table: &TableFactor,
        aggregate_functions: &[ExprWithAlias],
        value_column: &[Expr],
        cte_names: &BTreeSet<String>,
    ) {
        let Some(pivot_scope) = self.alloc_direct_table_scope(table, cte_names) else {
            return;
        };
        for agg in aggregate_functions {
            self.extract_general_expr(&agg.expr, pivot_scope, cte_names);
        }
        for col_expr in value_column {
            self.extract_general_expr(col_expr, pivot_scope, cte_names);
        }
    }

    fn check_mssql_unpivot_columns(
        &mut self,
        table: &TableFactor,
        columns: &[ExprWithAlias],
        cte_names: &BTreeSet<String>,
    ) {
        let Some(unpivot_scope) = self.alloc_direct_table_scope(table, cte_names) else {
            return;
        };
        for col in columns {
            self.extract_general_expr(&col.expr, unpivot_scope, cte_names);
        }
    }

    fn check_table_with_joins_conditions(
        &mut self,
        twj: &TableWithJoins,
        scope_id: u32,
        cte_names: &BTreeSet<String>,
    ) {
        if let TableFactor::NestedJoin {
            table_with_joins, ..
        } = &twj.relation
        {
            self.check_table_with_joins_conditions(table_with_joins, scope_id, cte_names);
        }
        let mut left_bindings = Vec::new();
        collect_table_factor_bindings(&twj.relation, cte_names, self.dialect, &mut left_bindings);
        for join in &twj.joins {
            if let TableFactor::NestedJoin {
                table_with_joins, ..
            } = &join.relation
            {
                self.check_table_with_joins_conditions(table_with_joins, scope_id, cte_names);
            }
            self.check_join(join, &left_bindings, scope_id, cte_names);
            collect_table_factor_bindings(
                &join.relation,
                cte_names,
                self.dialect,
                &mut left_bindings,
            );
        }
    }

    fn check_join(
        &mut self,
        join: &Join,
        left_bindings: &[TableBindingDef],
        full_scope: u32,
        cte_names: &BTreeSet<String>,
    ) {
        let empty = BTreeSet::new();
        match &join.join_operator {
            JoinOperator::Join(constraint)
            | JoinOperator::Inner(constraint)
            | JoinOperator::Left(constraint)
            | JoinOperator::LeftOuter(constraint)
            | JoinOperator::Right(constraint)
            | JoinOperator::RightOuter(constraint)
            | JoinOperator::FullOuter(constraint)
            | JoinOperator::CrossJoin(constraint)
            | JoinOperator::Semi(constraint)
            | JoinOperator::LeftSemi(constraint)
            | JoinOperator::RightSemi(constraint)
            | JoinOperator::Anti(constraint)
            | JoinOperator::LeftAnti(constraint)
            | JoinOperator::RightAnti(constraint) => {
                self.check_join_constraint(
                    constraint,
                    &join.relation,
                    left_bindings,
                    full_scope,
                    cte_names,
                );
            }
            JoinOperator::AsOf {
                match_condition,
                constraint,
            } => {
                extract_filter_expr(
                    self,
                    match_condition,
                    ExprContext::new(full_scope, cte_names, &empty, ClauseKind::JoinOn, &[]),
                );
                self.check_join_constraint(
                    constraint,
                    &join.relation,
                    left_bindings,
                    full_scope,
                    cte_names,
                );
            }
            _ => {}
        }
    }

    fn check_join_constraint(
        &mut self,
        constraint: &JoinConstraint,
        right_relation: &TableFactor,
        left_bindings: &[TableBindingDef],
        full_scope: u32,
        cte_names: &BTreeSet<String>,
    ) {
        let empty = BTreeSet::new();
        match constraint {
            JoinConstraint::On(expr) => {
                extract_filter_expr(
                    self,
                    expr,
                    ExprContext::new(full_scope, cte_names, &empty, ClauseKind::JoinOn, &[]),
                );
            }
            JoinConstraint::Using(columns) | JoinConstraint::UsingAlias(columns, _) => {
                let left_scope = self.alloc_scope(None, left_bindings.to_vec());
                let right_table =
                    extract_single_factor_table(right_relation, cte_names, self.dialect);
                let using_cols: Vec<String> = columns
                    .iter()
                    .filter_map(|col_obj| object_name_last_ident(col_obj, self.dialect))
                    .collect();
                for col_obj in columns {
                    let Some(column) = object_name_last_ident(col_obj, self.dialect) else {
                        continue;
                    };
                    let line =
                        self.resolve_object_name_line(col_obj, &column, Some(Keyword::USING));
                    self.checks.push(SchemaCheck::UsingColumn {
                        left_scope,
                        right_table: right_table.clone(),
                        column,
                        using_cols: using_cols.clone(),
                        line,
                    });
                }
            }
            JoinConstraint::Natural | JoinConstraint::None => {}
        }
    }

    fn record_assignment_target(
        &mut self,
        table_schema: &Option<String>,
        table_name: &str,
        target: &AssignmentTarget,
    ) {
        match target {
            AssignmentTarget::ColumnName(col_obj) => {
                self.record_target_column(table_schema, table_name, col_obj);
            }
            AssignmentTarget::Tuple(cols) => {
                for col_obj in cols {
                    self.record_target_column(table_schema, table_name, col_obj);
                }
            }
        }
    }

    fn record_target_column(
        &mut self,
        table_schema: &Option<String>,
        table_name: &str,
        col_obj: &ObjectName,
    ) {
        if col_obj.0.len() == 1
            && col_obj.0[0]
                .as_ident()
                .is_some_and(|ident| is_mssql_variable(ident, self.dialect))
        {
            return;
        }
        let Some(column) = object_name_last_ident(col_obj, self.dialect) else {
            return;
        };
        let line = self.resolve_object_name_line(col_obj, &column, None);
        self.checks.push(SchemaCheck::TargetColumn {
            table_schema: table_schema.clone(),
            table_name: table_name.to_owned(),
            column,
            line,
        });
    }

    fn record_expr_target_column(
        &mut self,
        table_schema: &Option<String>,
        table_name: &str,
        col_expr: &Expr,
    ) {
        let column = match peel_nested(col_expr) {
            Expr::Identifier(ident) => normalize_ident(ident, self.dialect),
            Expr::CompoundIdentifier(idents) => {
                let Some(last) = idents.last() else {
                    return;
                };
                normalize_ident(last, self.dialect)
            }
            _ => return,
        };
        let line = resolve_expr_line(self, col_expr, Some(&column), None);
        self.checks.push(SchemaCheck::TargetColumn {
            table_schema: table_schema.clone(),
            table_name: table_name.to_owned(),
            column,
            line,
        });
    }

    fn resolve_object_name_line(
        &self,
        obj: &ObjectName,
        ident_hint: &str,
        keyword_hint: Option<Keyword>,
    ) -> u32 {
        let span_line = crate::ast_loc::object_name_start_loc(obj).line as u32;
        if span_line > 0 {
            return span_line;
        }
        resolve_fallback_line(
            self.tokens,
            self.stmt_start_line,
            Some(ident_hint),
            keyword_hint,
        )
    }
}

#[derive(Clone, Copy, Default)]
struct MssqlJoinScope {
    parent: Option<u32>,
    apply: Option<u32>,
}

impl MssqlJoinScope {
    fn from_parent(parent: Option<u32>) -> Self {
        Self {
            parent,
            apply: None,
        }
    }

    fn nested(self, lateral_scope: Option<u32>) -> Self {
        Self {
            parent: lateral_scope.or(self.parent),
            apply: lateral_scope.or(self.apply),
        }
    }
}

fn is_mssql_values_query(query: &Query) -> bool {
    let mut body = query.body.as_ref();
    while let SetExpr::Query(inner) = body {
        body = inner.body.as_ref();
    }
    matches!(body, SetExpr::Values(_))
}

fn is_mssql_var_assignment_target(target: &AssignmentTarget, dialect: SqlDialect) -> bool {
    matches!(
        target,
        AssignmentTarget::ColumnName(col_obj)
            if col_obj.0.len() == 1
                && col_obj.0[0]
                    .as_ident()
                    .is_some_and(|ident| is_mssql_variable(ident, dialect))
    )
}

fn is_mssql_var_expr(expr: &Expr, dialect: SqlDialect) -> bool {
    matches!(peel_nested(expr), Expr::Identifier(ident) if is_mssql_variable(ident, dialect))
}

fn is_assignment_column_expr(expr: &Expr, dialect: SqlDialect) -> bool {
    match peel_nested(expr) {
        Expr::Identifier(ident) => !is_mssql_variable(ident, dialect),
        Expr::CompoundIdentifier(idents) => !idents.is_empty(),
        _ => false,
    }
}

fn extract_mssql_chained_assignment(
    value: &Expr,
    dialect: SqlDialect,
) -> Option<(Option<&Expr>, &Expr)> {
    let Expr::BinaryOp {
        left,
        op: BinaryOperator::Eq,
        right,
    } = peel_nested(value)
    else {
        return None;
    };
    let mut lhs_parts = Vec::new();
    let mut cursor = peel_nested(left);
    while let Expr::BinaryOp {
        left: inner_left,
        op: BinaryOperator::Eq,
        right: inner_right,
    } = cursor
    {
        lhs_parts.push(peel_nested(inner_right));
        cursor = peel_nested(inner_left);
    }
    lhs_parts.push(cursor);
    lhs_parts.reverse();
    let (last, prefix) = lhs_parts.split_last()?;
    if !prefix.iter().all(|expr| is_mssql_var_expr(expr, dialect)) {
        return None;
    }
    if is_mssql_var_expr(last, dialect) {
        Some((None, right))
    } else if is_assignment_column_expr(last, dialect) {
        Some((Some(last), right))
    } else {
        None
    }
}

fn collect_table_with_joins_bindings(
    twj: &TableWithJoins,
    cte_names: &BTreeSet<String>,
    dialect: SqlDialect,
    out: &mut Vec<TableBindingDef>,
) {
    collect_table_factor_bindings(&twj.relation, cte_names, dialect, out);
    for join in &twj.joins {
        collect_table_factor_bindings(&join.relation, cte_names, dialect, out);
    }
}

fn collect_table_factor_bindings(
    factor: &TableFactor,
    cte_names: &BTreeSet<String>,
    dialect: SqlDialect,
    out: &mut Vec<TableBindingDef>,
) {
    match factor {
        TableFactor::Table {
            name, alias, args, ..
        } => {
            let alias_name = alias.as_ref().map(|a| normalize_ident(&a.name, dialect));
            if is_mssql_tvf_args(args.as_ref(), dialect) {
                out.push(TableBindingDef {
                    schema: None,
                    table_name: None,
                    alias: alias_name,
                    resolvable: false,
                });
                return;
            }
            collect_object_name_binding(name, alias_name, cte_names, dialect, out);
        }
        TableFactor::Derived { alias, .. } => {
            out.push(TableBindingDef {
                schema: None,
                table_name: None,
                alias: alias.as_ref().map(|a| normalize_ident(&a.name, dialect)),
                resolvable: false,
            });
        }
        TableFactor::OpenJsonTable { alias, .. }
        | TableFactor::Pivot { alias, .. }
        | TableFactor::Unpivot { alias, .. }
        | TableFactor::TableFunction { alias, .. }
        | TableFactor::Function { alias, .. }
            if dialect == SqlDialect::Mssql =>
        {
            out.push(TableBindingDef {
                schema: None,
                table_name: None,
                alias: alias.as_ref().map(|a| normalize_ident(&a.name, dialect)),
                resolvable: false,
            });
        }
        TableFactor::NestedJoin {
            table_with_joins, ..
        } => collect_table_with_joins_bindings(table_with_joins, cte_names, dialect, out),
        _ => {
            out.push(TableBindingDef {
                schema: None,
                table_name: None,
                alias: None,
                resolvable: false,
            });
        }
    }
}

fn collect_object_name_binding(
    name: &ObjectName,
    alias_name: Option<String>,
    cte_names: &BTreeSet<String>,
    dialect: SqlDialect,
    out: &mut Vec<TableBindingDef>,
) {
    let Some((table_schema, table_name)) = split_object_name(name, dialect) else {
        out.push(TableBindingDef {
            schema: None,
            table_name: None,
            alias: alias_name,
            resolvable: false,
        });
        return;
    };
    let is_cte = is_cte_table_ref(name, &table_schema, &table_name, cte_names, dialect);
    out.push(TableBindingDef {
        schema: table_schema,
        table_name: Some(table_name),
        alias: alias_name,
        resolvable: !is_cte,
    });
}

fn collect_mssql_delete_target_bindings(
    targets: &[ObjectName],
    from_tables: &[TableWithJoins],
    cte_names: &BTreeSet<String>,
    out: &mut Vec<TableBindingDef>,
) {
    for target in targets {
        let in_from =
            resolve_mssql_dml_target_in_from(target, from_tables, &|name| cte_names.contains(name));
        if !in_from.is_bound() {
            collect_object_name_binding(target, None, cte_names, SqlDialect::Mssql, out);
        }
    }
}

fn extract_single_factor_table(
    factor: &TableFactor,
    cte_names: &BTreeSet<String>,
    dialect: SqlDialect,
) -> Option<(Option<String>, String)> {
    let TableFactor::Table { name, args, .. } = factor else {
        return None;
    };
    if is_mssql_tvf_args(args.as_ref(), dialect) {
        return None;
    }
    let (table_schema, table_name) = split_object_name(name, dialect)?;
    if is_cte_table_ref(name, &table_schema, &table_name, cte_names, dialect) {
        return None;
    }
    Some((table_schema, table_name))
}

fn is_cte_table_ref(
    name: &ObjectName,
    table_schema: &Option<String>,
    table_name: &str,
    cte_names: &BTreeSet<String>,
    dialect: SqlDialect,
) -> bool {
    table_schema.is_none()
        && (dialect != SqlDialect::Mssql || name.0.len() == 1)
        && cte_names.contains(table_name)
}

fn update_from_tables(update: &Update) -> &[TableWithJoins] {
    match &update.from {
        Some(UpdateTableFromKind::BeforeSet(tables) | UpdateTableFromKind::AfterSet(tables)) => {
            tables
        }
        None => &[],
    }
}

fn select_has_grouping_or_aggregates(select: &Select, dialect: SqlDialect) -> bool {
    select_has_group_by(select) || projection_contains_aggregate(&select.projection, dialect)
}

fn collect_select_order_prefix(select: &Select, dialect: SqlDialect) -> Vec<ConstrainedRef> {
    let empty = BTreeSet::new();
    let mut prefix = Vec::new();
    if let Some(prewhere) = &select.prewhere {
        collect_conjunct_refs(prewhere, &empty, true, dialect, &mut prefix);
    }
    if let Some(selection) = &select.selection {
        collect_conjunct_refs(selection, &empty, true, dialect, &mut prefix);
    }
    for twj in &select.from {
        collect_inner_join_order_prefix(twj, &empty, dialect, &mut prefix);
    }
    prefix
}

fn collect_inner_join_order_prefix(
    twj: &TableWithJoins,
    excluded: &BTreeSet<String>,
    dialect: SqlDialect,
    prefix: &mut Vec<ConstrainedRef>,
) {
    if let TableFactor::NestedJoin {
        table_with_joins, ..
    } = &twj.relation
    {
        collect_inner_join_order_prefix(table_with_joins, excluded, dialect, prefix);
    }
    for join in &twj.joins {
        if let TableFactor::NestedJoin {
            table_with_joins, ..
        } = &join.relation
        {
            collect_inner_join_order_prefix(table_with_joins, excluded, dialect, prefix);
        }
        if let JoinOperator::Inner(JoinConstraint::On(expr))
        | JoinOperator::Join(JoinConstraint::On(expr))
        | JoinOperator::StraightJoin(JoinConstraint::On(expr)) = &join.join_operator
        {
            collect_conjunct_refs(expr, excluded, true, dialect, prefix);
        }
    }
}
