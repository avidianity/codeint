use sqlparser::ast::{
    AlterViewOperation, BinaryOperator, CaseWhen, ConditionalStatementBlock, CreateFunctionBody,
    CreateProcedureBody, ExceptionWhen, Expr, Function, FunctionArg, FunctionArgExpr,
    FunctionArguments, Ident, IfStatement, InTarget, MergeAction, MergeInsertKind, MergeUpdateKind,
    ObjectName, ObjectNamePart, Query, ReturnStatementValue, Select, SelectItem,
    SelectItemQualifiedWildcardKind, SetExpr, Statement, TableFactor, TableFunctionArgs,
    TableWithJoins,
};
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Location, Token, TokenWithSpan};

use crate::SqlDialect;

pub(crate) enum MssqlCompoundPart<'a> {
    Condition(&'a Expr),
    Statement(&'a Statement),
    ReturnSelect(&'a Select),
    ReturnQuery(&'a Query),
}

pub(crate) fn mssql_alter_view_query(stmt: &Statement) -> Option<&Query> {
    if let Statement::AlterView(view) = stmt
        && let AlterViewOperation::As { query, .. } = &view.operation
    {
        Some(query)
    } else {
        None
    }
}

pub(crate) fn collect_mssql_compound_parts(stmt: &Statement) -> Vec<MssqlCompoundPart<'_>> {
    let mut parts = Vec::new();
    match stmt {
        Statement::If(if_stmt) => push_if_parts(if_stmt, &mut parts),
        Statement::While(while_stmt) => push_conditional_block(&while_stmt.while_block, &mut parts),
        Statement::StartTransaction {
            statements,
            exception,
            ..
        } => push_transaction_parts(statements, exception.as_deref(), &mut parts),
        Statement::Return(ret) => {
            if let Some(ReturnStatementValue::Expr(expr)) = &ret.value {
                parts.push(MssqlCompoundPart::Condition(expr));
            }
        }
        _ => push_routine_compound_parts(stmt, &mut parts),
    }
    parts
}

fn push_routine_compound_parts<'a>(stmt: &'a Statement, out: &mut Vec<MssqlCompoundPart<'a>>) {
    match stmt {
        Statement::CreateProcedure { body, .. } => push_procedure_parts(body, out),
        Statement::CreateTrigger(trigger) => {
            if let Some(cond) = &trigger.statements {
                push_statements(cond.statements(), out);
            }
        }
        Statement::CreateFunction(func) => match &func.function_body {
            Some(CreateFunctionBody::AsReturnSelect(select)) => {
                out.push(MssqlCompoundPart::ReturnSelect(select));
            }
            Some(CreateFunctionBody::AsReturnExpr(expr)) => match peel_nested(expr) {
                Expr::Subquery(query) => out.push(MssqlCompoundPart::ReturnQuery(query)),
                _ => out.push(MssqlCompoundPart::Condition(expr)),
            },
            Some(
                CreateFunctionBody::AsBeginEnd(block) | CreateFunctionBody::BeginAtomic(block),
            ) => {
                push_statements(&block.statements, out);
            }
            _ => {}
        },
        _ => {}
    }
}

fn push_if_parts<'a>(if_stmt: &'a IfStatement, out: &mut Vec<MssqlCompoundPart<'a>>) {
    push_conditional_block(&if_stmt.if_block, out);
    for block in &if_stmt.elseif_blocks {
        push_conditional_block(block, out);
    }
    if let Some(block) = &if_stmt.else_block {
        push_conditional_block(block, out);
    }
}

fn push_transaction_parts<'a>(
    statements: &'a [Statement],
    exception: Option<&'a [ExceptionWhen]>,
    out: &mut Vec<MssqlCompoundPart<'a>>,
) {
    push_statements(statements, out);
    if let Some(arms) = exception {
        for arm in arms {
            push_statements(&arm.statements, out);
        }
    }
}

fn push_procedure_parts<'a>(body: &'a CreateProcedureBody, out: &mut Vec<MssqlCompoundPart<'a>>) {
    match body {
        CreateProcedureBody::As(cond) => push_statements(cond.statements(), out),
        CreateProcedureBody::BeginAtomic(block) => push_statements(&block.statements, out),
    }
}

fn push_statements<'a>(statements: &'a [Statement], out: &mut Vec<MssqlCompoundPart<'a>>) {
    out.extend(statements.iter().map(MssqlCompoundPart::Statement));
}

fn push_conditional_block<'a>(
    block: &'a ConditionalStatementBlock,
    out: &mut Vec<MssqlCompoundPart<'a>>,
) {
    if let Some(cond) = &block.condition {
        out.push(MssqlCompoundPart::Condition(cond));
    }
    push_statements(block.statements(), out);
}

pub(crate) fn is_mssql_variable(ident: &Ident, dialect: SqlDialect) -> bool {
    dialect == SqlDialect::Mssql && ident.quote_style.is_none() && ident.value.starts_with('@')
}

pub(crate) fn is_mssql_variable_compound(idents: &[Ident], dialect: SqlDialect) -> bool {
    idents
        .first()
        .is_some_and(|ident| is_mssql_variable(ident, dialect))
}

pub(crate) fn is_mssql_niladic_or_default(ident: &Ident, dialect: SqlDialect) -> bool {
    dialect == SqlDialect::Mssql
        && ident.quote_style.is_none()
        && matches!(
            ident.value.to_ascii_lowercase().as_str(),
            "default" | "current_user" | "session_user" | "system_user" | "user"
        )
}

pub(crate) fn is_mssql_non_column_ident(ident: &Ident, dialect: SqlDialect) -> bool {
    is_mssql_variable(ident, dialect) || is_mssql_niladic_or_default(ident, dialect)
}

const MSSQL_TABLE_HINTS: &[&str] = &[
    "fastfirstrow",
    "force_ann_only",
    "forcescan",
    "forceseek",
    "holdlock",
    "ignore_constraints",
    "ignore_triggers",
    "index",
    "keepdefaults",
    "keepidentity",
    "noexpand",
    "nolock",
    "nowait",
    "paglock",
    "readcommitted",
    "readcommittedlock",
    "readpast",
    "readuncommitted",
    "repeatableread",
    "rowlock",
    "serializable",
    "snapshot",
    "spatial_window_max_cells",
    "tablock",
    "tablockx",
    "updlock",
    "xlock",
];

pub(crate) fn is_mssql_tvf_args(args: Option<&TableFunctionArgs>, dialect: SqlDialect) -> bool {
    match args {
        None => false,
        Some(table_args) if dialect == SqlDialect::Mssql => {
            !is_mssql_bare_table_hint_args(table_args)
        }
        Some(_) => true,
    }
}

pub(crate) fn mssql_tvf_arg_exprs(args: &TableFunctionArgs) -> Vec<&Expr> {
    if is_mssql_bare_table_hint_args(args) {
        return Vec::new();
    }
    args.args.iter().filter_map(function_arg_expr).collect()
}

fn is_mssql_bare_table_hint_args(args: &TableFunctionArgs) -> bool {
    !args.args.is_empty() && args.args.iter().all(is_mssql_table_hint_arg)
}

pub(crate) fn collect_merge_action_exprs(action: &MergeAction) -> Vec<&Expr> {
    let mut exprs = Vec::new();
    match action {
        MergeAction::Update(update) => {
            if let MergeUpdateKind::Set(assignments) = &update.kind {
                exprs.extend(assignments.iter().map(|assign| &assign.value));
            }
        }
        MergeAction::Insert(insert) => {
            if let MergeInsertKind::Values(values) = &insert.kind {
                exprs.extend(values.rows.iter().flat_map(|row| row.iter()));
            }
        }
        MergeAction::Delete { .. } | MergeAction::DoNothing { .. } => {}
    }
    exprs
}

fn is_mssql_table_hint_arg(arg: &FunctionArg) -> bool {
    match arg {
        FunctionArg::Named { name, .. } => is_unquoted_mssql_table_hint(name),
        FunctionArg::Unnamed(FunctionArgExpr::Expr(expr)) => match peel_nested(expr) {
            Expr::Identifier(ident) => is_unquoted_mssql_table_hint(ident),
            Expr::Function(func) => {
                func.name.0.len() == 1
                    && func.name.0[0]
                        .as_ident()
                        .is_some_and(is_unquoted_mssql_table_hint)
            }
            Expr::BinaryOp {
                left,
                op: BinaryOperator::Eq,
                ..
            } => matches!(
                peel_nested(left),
                Expr::Identifier(ident) if is_unquoted_mssql_table_hint(ident)
            ),
            _ => false,
        },
        _ => false,
    }
}

fn is_unquoted_mssql_table_hint(ident: &Ident) -> bool {
    ident.quote_style.is_none()
        && MSSQL_TABLE_HINTS
            .binary_search(&ident.value.to_ascii_lowercase().as_str())
            .is_ok()
}

pub(crate) fn is_mssql_datepart_function(func: &Function, dialect: SqlDialect) -> bool {
    if dialect != SqlDialect::Mssql {
        return false;
    }
    func.name
        .0
        .last()
        .and_then(|part| part.as_ident())
        .is_some_and(|ident| {
            matches!(
                ident.value.to_ascii_lowercase().as_str(),
                "dateadd"
                    | "datediff"
                    | "datediff_big"
                    | "datepart"
                    | "datename"
                    | "datetrunc"
                    | "date_bucket"
            )
        })
}

pub(crate) fn peel_nested(mut expr: &Expr) -> &Expr {
    while let Expr::Nested(inner) = expr {
        expr = inner;
    }
    expr
}

pub(crate) fn function_arg_expr(arg: &FunctionArg) -> Option<&Expr> {
    let slot = match arg {
        FunctionArg::Unnamed(s)
        | FunctionArg::Named { arg: s, .. }
        | FunctionArg::ExprNamed { arg: s, .. } => s,
    };
    match slot {
        FunctionArgExpr::Expr(expr) => Some(expr),
        _ => None,
    }
}

pub(crate) fn object_name_start_loc(name: &ObjectName) -> Location {
    for part in &name.0 {
        let loc = match part {
            ObjectNamePart::Identifier(ident) => ident.span.start,
            ObjectNamePart::Function(func) => func.name.span.start,
        };
        if loc.line > 0 {
            return loc;
        }
    }
    Location::empty()
}

pub(crate) fn expr_start_line(expr: &Expr) -> u32 {
    expr_start_loc(expr).line as u32
}

pub(crate) fn expr_start_loc(expr: &Expr) -> Location {
    let mut stack = vec![expr];
    while let Some(current) = stack.pop() {
        if let Some(loc) = direct_expr_start_loc(current)
            && loc.line > 0
        {
            return loc;
        }
        push_expr_children_rev(current, &mut stack);
    }
    Location::empty()
}

fn direct_expr_start_loc(expr: &Expr) -> Option<Location> {
    if let Some(loc) = direct_leaf_start_loc(expr) {
        return Some(loc);
    }
    match expr {
        Expr::Function(func) => Some(object_name_start_loc(&func.name)),
        Expr::Case { case_token, .. } => Some(case_token.0.span.start),
        Expr::Subquery(q) | Expr::Exists { subquery: q, .. } => Some(query_start_loc(q)),
        _ => None,
    }
}

fn direct_leaf_start_loc(expr: &Expr) -> Option<Location> {
    match expr {
        Expr::Identifier(ident) => Some(ident.span.start),
        Expr::CompoundIdentifier(idents) => {
            idents.iter().map(|i| i.span.start).find(|l| l.line > 0)
        }
        Expr::Value(val) => Some(val.span.start),
        Expr::TypedString(typed) => Some(typed.value.span.start),
        Expr::Wildcard(tok) => Some(tok.0.span.start),
        Expr::QualifiedWildcard(obj, tok) => {
            let loc = object_name_start_loc(obj);
            Some(if loc.line > 0 { loc } else { tok.0.span.start })
        }
        _ => None,
    }
}

pub(crate) fn select_item_start_loc(item: &SelectItem) -> Location {
    match item {
        SelectItem::UnnamedExpr(expr) => expr_start_loc(expr),
        SelectItem::ExprWithAlias { expr, alias } => {
            let loc = expr_start_loc(expr);
            if loc.line > 0 { loc } else { alias.span.start }
        }
        SelectItem::ExprWithAliases { expr, aliases } => {
            let loc = expr_start_loc(expr);
            if loc.line > 0 {
                loc
            } else {
                aliases.first().map_or(Location::empty(), |a| a.span.start)
            }
        }
        SelectItem::Wildcard(opts) => opts.wildcard_token.0.span.start,
        SelectItem::QualifiedWildcard(kind, opts) => {
            let loc = match kind {
                SelectItemQualifiedWildcardKind::ObjectName(obj) => object_name_start_loc(obj),
                SelectItemQualifiedWildcardKind::Expr(expr) => expr_start_loc(expr),
            };
            if loc.line > 0 {
                loc
            } else {
                opts.wildcard_token.0.span.start
            }
        }
    }
}

pub(crate) fn select_start_loc(select: &Select) -> Location {
    let tok_loc = select.select_token.0.span.start;
    if tok_loc.line > 0 {
        return tok_loc;
    }
    if let Some(item) = select.projection.first() {
        let loc = select_item_start_loc(item);
        if loc.line > 0 {
            return loc;
        }
    }
    select
        .from
        .first()
        .map_or(Location::empty(), table_with_joins_start_loc)
}

pub(crate) fn query_start_loc(query: &Query) -> Location {
    if let Some(with) = &query.with {
        let loc = with.with_token.0.span.start;
        if loc.line > 0 {
            return loc;
        }
    }
    set_expr_start_loc(&query.body)
}

pub(crate) fn set_expr_start_loc(mut body: &SetExpr) -> Location {
    loop {
        match body {
            SetExpr::Select(select) => return select_start_loc(select),
            SetExpr::Query(inner) => {
                if let Some(with) = &inner.with {
                    let loc = with.with_token.0.span.start;
                    if loc.line > 0 {
                        return loc;
                    }
                }
                body = &inner.body;
            }
            SetExpr::SetOperation { left, .. } => body = left,
            SetExpr::Values(values) => {
                return values
                    .rows
                    .first()
                    .and_then(|row| row.first())
                    .map_or(Location::empty(), expr_start_loc);
            }
            _ => return Location::empty(),
        }
    }
}

pub(crate) fn table_with_joins_start_loc(twj: &TableWithJoins) -> Location {
    table_factor_start_loc(&twj.relation)
}

pub(crate) fn table_with_joins_start_loc_for_dialect(
    twj: &TableWithJoins,
    tokens: &[TokenWithSpan],
    dialect: SqlDialect,
) -> Location {
    table_factor_start_loc_for_dialect(&twj.relation, tokens, dialect)
}

pub(crate) fn table_factor_start_loc_for_dialect(
    mut factor: &TableFactor,
    tokens: &[TokenWithSpan],
    dialect: SqlDialect,
) -> Location {
    if dialect != SqlDialect::Mssql {
        return table_factor_start_loc(factor);
    }
    loop {
        match factor {
            TableFactor::Pivot { table, .. } | TableFactor::Unpivot { table, .. } => factor = table,
            TableFactor::NestedJoin {
                table_with_joins, ..
            } => factor = &table_with_joins.relation,
            TableFactor::OpenJsonTable {
                json_expr, alias, ..
            } => {
                let loc = expr_start_loc(json_expr);
                if let Some(openjson_loc) = enclosing_openjson_loc(tokens, loc) {
                    return openjson_loc;
                }
                return if loc.line > 0 {
                    loc
                } else {
                    alias
                        .as_ref()
                        .map_or(Location::empty(), |a| a.name.span.start)
                };
            }
            _ => return table_factor_start_loc(factor),
        }
    }
}

fn enclosing_openjson_loc(tokens: &[TokenWithSpan], inner_loc: Location) -> Option<Location> {
    if inner_loc.line == 0 {
        return None;
    }
    let code: Vec<&TokenWithSpan> = tokens
        .iter()
        .filter(|t| {
            !matches!(t.token, Token::Whitespace(_) | Token::EOF) && t.span.start < inner_loc
        })
        .collect();
    let mut depth = 0usize;
    for idx in (0..code.len()).rev() {
        match &code[idx].token {
            Token::RParen => depth += 1,
            Token::LParen if depth > 0 => depth -= 1,
            Token::LParen if idx > 0 && is_openjson_keyword(&code[idx - 1].token) => {
                return Some(code[idx - 1].span.start);
            }
            _ => {}
        }
    }
    None
}

fn is_openjson_keyword(token: &Token) -> bool {
    matches!(
        token,
        Token::Word(w) if w.quote_style.is_none() && w.keyword == Keyword::OPENJSON
    )
}

pub(crate) fn table_factor_start_loc(mut factor: &TableFactor) -> Location {
    loop {
        match factor {
            TableFactor::Table { name, .. } | TableFactor::Function { name, .. } => {
                return object_name_start_loc(name);
            }
            TableFactor::Derived { subquery, .. } => return query_start_loc(subquery),
            TableFactor::NestedJoin {
                table_with_joins, ..
            } => factor = &table_with_joins.relation,
            TableFactor::TableFunction { expr, .. } => return expr_start_loc(expr),
            TableFactor::UNNEST { alias: Some(a), .. }
            | TableFactor::JsonTable { alias: Some(a), .. }
            | TableFactor::OpenJsonTable { alias: Some(a), .. } => return a.name.span.start,
            _ => return Location::empty(),
        }
    }
}

pub(crate) fn push_expr_children_rev<'a>(expr: &'a Expr, stack: &mut Vec<&'a Expr>) {
    if let Some(child) = single_child_expr(expr) {
        stack.push(child);
        return;
    }
    if let Some((left, right)) = pair_child_exprs(expr) {
        stack.push(right);
        stack.push(left);
        return;
    }
    push_structured_expr_children_rev(expr, stack);
}

fn single_child_expr(expr: &Expr) -> Option<&Expr> {
    match expr {
        Expr::Nested(e)
        | Expr::UnaryOp { expr: e, .. }
        | Expr::Cast { expr: e, .. }
        | Expr::Convert { expr: e, .. }
        | Expr::Extract { expr: e, .. }
        | Expr::Ceil { expr: e, .. }
        | Expr::Floor { expr: e, .. }
        | Expr::Collate { expr: e, .. }
        | Expr::JsonAccess { value: e, .. }
        | Expr::CompoundFieldAccess { root: e, .. }
        | Expr::IsNull(e)
        | Expr::IsNotNull(e)
        | Expr::IsTrue(e)
        | Expr::IsNotTrue(e)
        | Expr::IsFalse(e)
        | Expr::IsNotFalse(e)
        | Expr::IsUnknown(e)
        | Expr::IsNotUnknown(e) => Some(e),
        Expr::Interval(iv) => Some(&iv.value),
        _ => None,
    }
}

fn pair_child_exprs(expr: &Expr) -> Option<(&Expr, &Expr)> {
    match expr {
        Expr::BinaryOp { left, right, .. }
        | Expr::IsDistinctFrom(left, right)
        | Expr::IsNotDistinctFrom(left, right)
        | Expr::AnyOp { left, right, .. }
        | Expr::AllOp { left, right, .. }
        | Expr::Like {
            expr: left,
            pattern: right,
            ..
        }
        | Expr::ILike {
            expr: left,
            pattern: right,
            ..
        }
        | Expr::SimilarTo {
            expr: left,
            pattern: right,
            ..
        }
        | Expr::RLike {
            expr: left,
            pattern: right,
            ..
        }
        | Expr::Position {
            expr: left,
            r#in: right,
        } => Some((left, right)),
        _ => None,
    }
}

fn push_structured_expr_children_rev<'a>(expr: &'a Expr, stack: &mut Vec<&'a Expr>) {
    match expr {
        Expr::Function(func) => push_function_children_rev(func, stack),
        Expr::Between {
            expr: target,
            low,
            high,
            ..
        } => {
            stack.push(high);
            stack.push(low);
            stack.push(target);
        }
        Expr::Case {
            operand,
            conditions,
            else_result,
            ..
        } => push_case_children_rev(
            operand.as_deref(),
            conditions,
            else_result.as_deref(),
            stack,
        ),
        Expr::In {
            expr: lhs, target, ..
        } => push_in_children_rev(lhs, target, stack),
        Expr::Tuple(items) => stack.extend(items.iter().rev()),
        Expr::Array(array) => stack.extend(array.elem.iter().rev()),
        _ => push_string_expr_children_rev(expr, stack),
    }
}

fn push_string_expr_children_rev<'a>(expr: &'a Expr, stack: &mut Vec<&'a Expr>) {
    match expr {
        Expr::Substring {
            expr: target,
            substring_from,
            substring_for,
            ..
        } => {
            if let Some(for_len) = substring_for.as_deref() {
                stack.push(for_len);
            }
            if let Some(from) = substring_from.as_deref() {
                stack.push(from);
            }
            stack.push(target);
        }
        Expr::Trim {
            expr: target,
            trim_what,
            ..
        } => {
            if let Some(what) = trim_what.as_deref() {
                stack.push(what);
            }
            stack.push(target);
        }
        Expr::Overlay {
            expr: target,
            overlay_what,
            overlay_from,
            overlay_for,
        } => {
            if let Some(for_len) = overlay_for.as_deref() {
                stack.push(for_len);
            }
            stack.push(overlay_from);
            stack.push(overlay_what);
            stack.push(target);
        }
        _ => {}
    }
}

fn push_function_children_rev<'a>(func: &'a Function, stack: &mut Vec<&'a Expr>) {
    if let Some(filter) = &func.filter {
        stack.push(filter);
    }
    if let FunctionArguments::List(list) = &func.args {
        stack.extend(list.args.iter().rev().filter_map(function_arg_expr));
    }
}

fn push_case_children_rev<'a>(
    operand: Option<&'a Expr>,
    conditions: &'a [CaseWhen],
    else_result: Option<&'a Expr>,
    stack: &mut Vec<&'a Expr>,
) {
    if let Some(els) = else_result {
        stack.push(els);
    }
    for when in conditions.iter().rev() {
        stack.push(&when.result);
        stack.push(&when.condition);
    }
    if let Some(op) = operand {
        stack.push(op);
    }
}

fn push_in_children_rev<'a>(lhs: &'a Expr, target: &'a InTarget, stack: &mut Vec<&'a Expr>) {
    match target {
        InTarget::List(items) => stack.extend(items.iter().rev()),
        InTarget::Unnest(inner) => stack.push(inner),
        InTarget::Subquery(_) | InTarget::Table { .. } => {}
    }
    stack.push(lhs);
}
