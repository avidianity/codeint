use std::collections::BTreeMap;

use sqlparser::ast::{
    AlterColumnOperation, AlterTable, AlterTableOperation, ColumnDef, ColumnOption, CreateIndex,
    CreateTable, DataType, Expr, Ident, IndexColumn, ObjectName, ObjectType, RenameTableNameKind,
    Statement, TableConstraint,
};

use crate::ast_loc::{MssqlCompoundPart, collect_mssql_compound_parts};
use crate::schema::artifact::{AlterOp, ColumnAlterOp, DdlOp, TableAlterOp};
use crate::schema::types::{
    ColumnTypeClass, IndexSchema, SqlSchema, TableKey, TableSchema, normalize_ident,
    object_name_last_ident, split_object_name,
};
use crate::{ParsedSqlStatement, SqlDialect, SqlStatementOrigin};

impl SqlSchema {
    pub fn build<'a>(
        files_in_path_order: impl IntoIterator<Item = &'a [ParsedSqlStatement]>,
    ) -> SqlSchema {
        SqlSchema::build_for_dialect(SqlDialect::Generic, files_in_path_order)
    }

    pub fn build_for_dialect<'a>(
        dialect: SqlDialect,
        files_in_path_order: impl IntoIterator<Item = &'a [ParsedSqlStatement]>,
    ) -> SqlSchema {
        let mut schema = SqlSchema::with_dialect(dialect);
        for statements in files_in_path_order {
            let ops = extract_ddl_ops(statements, dialect);
            schema.apply_ddl_ops(&ops);
        }
        schema
    }

    pub(crate) fn apply_ddl_ops(&mut self, ops: &[DdlOp]) {
        for op in ops {
            apply_ddl_op(self, op);
        }
    }
}

pub(crate) fn extract_ddl_ops(
    statements: &[ParsedSqlStatement],
    dialect: SqlDialect,
) -> Vec<DdlOp> {
    let mut ops = Vec::new();
    for parsed in statements
        .iter()
        .filter(|parsed| parsed.origin == SqlStatementOrigin::TopLevel)
    {
        extract_statement_ddl(&parsed.statement, dialect, &mut ops);
    }
    ops
}

fn extract_statement_ddl(stmt: &Statement, dialect: SqlDialect, out: &mut Vec<DdlOp>) {
    match stmt {
        Statement::CreateTable(create_table) => {
            out.extend(extract_create_table(create_table, dialect));
        }
        Statement::CreateIndex(create_index) => {
            out.extend(extract_create_index(create_index, dialect));
        }
        Statement::AlterTable(alter_table) => {
            out.extend(extract_alter_table(alter_table, dialect));
        }
        Statement::Drop {
            object_type,
            names,
            table,
            ..
        } => extract_drop(*object_type, names, table.as_ref(), dialect, out),
        Statement::If(_) | Statement::StartTransaction { .. } if dialect == SqlDialect::Mssql => {
            extract_mssql_compound_ddl(stmt, dialect, out);
        }
        _ => {}
    }
}

fn extract_mssql_compound_ddl(stmt: &Statement, dialect: SqlDialect, out: &mut Vec<DdlOp>) {
    for part in collect_mssql_compound_parts(stmt) {
        if let MssqlCompoundPart::Statement(inner) = part {
            extract_statement_ddl(inner, dialect, out);
        }
    }
}

fn is_non_persistent_create_table(create: &CreateTable) -> bool {
    create.temporary || (create.columns.is_empty() && create.query.is_some())
}

fn is_mssql_temp_table(table_name: &str, dialect: SqlDialect) -> bool {
    dialect == SqlDialect::Mssql && table_name.starts_with('#')
}

fn populate_table_schema(table: &mut TableSchema, create: &CreateTable, dialect: SqlDialect) {
    for column in &create.columns {
        apply_column_def(table, column, dialect);
    }
    for constraint in &create.constraints {
        apply_table_constraint(table, constraint, dialect);
    }
    if table.primary_key.is_empty()
        && let Some(expr) = &create.primary_key
    {
        table.primary_key = extract_pk_expr_columns(expr, dialect);
    }
}

fn extract_create_table(create: &CreateTable, dialect: SqlDialect) -> Option<DdlOp> {
    if is_non_persistent_create_table(create) {
        return None;
    }
    let (table_schema, table_name) = split_object_name(&create.name, dialect)?;
    if is_mssql_temp_table(&table_name, dialect) {
        return None;
    }
    let mut table = TableSchema {
        schema: table_schema,
        name: table_name,
        columns: BTreeMap::new(),
        primary_key: Vec::new(),
        indexes: Vec::new(),
    };
    populate_table_schema(&mut table, create, dialect);
    Some(DdlOp::CreateTable {
        if_not_exists: create.if_not_exists,
        table,
    })
}

fn extract_create_index(create: &CreateIndex, dialect: SqlDialect) -> Option<DdlOp> {
    let (table_schema, table_name) = split_object_name(&create.table_name, dialect)?;
    let columns = extract_index_columns(&create.columns, dialect);
    if columns.is_empty() {
        return None;
    }
    let name = create
        .name
        .as_ref()
        .and_then(|obj| object_name_last_ident(obj, dialect));
    Some(DdlOp::CreateIndex {
        table_schema,
        table_name,
        index: IndexSchema { name, columns },
    })
}

fn extract_alter_table(alter: &AlterTable, dialect: SqlDialect) -> Option<DdlOp> {
    let (table_schema, table_name) = split_object_name(&alter.name, dialect)?;
    let mut ops = Vec::new();
    for operation in &alter.operations {
        extract_alter_operation(operation, dialect, &mut ops);
    }
    (!ops.is_empty()).then_some(DdlOp::AlterTable {
        table_schema,
        table_name,
        ops,
    })
}

fn extract_column_flags(
    options: &[ColumnOption],
    constraint_names: &[Option<String>],
    dialect: SqlDialect,
) -> (bool, Option<Option<String>>) {
    let mut is_pk = false;
    let mut unique_index = None;
    for (idx, option) in options.iter().enumerate() {
        match option {
            ColumnOption::PrimaryKey(_) => is_pk = true,
            ColumnOption::Unique(unique) => {
                let name = unique
                    .name
                    .as_ref()
                    .or(unique.index_name.as_ref())
                    .map(|ident| normalize_ident(ident, dialect))
                    .or_else(|| constraint_names.get(idx).cloned().flatten());
                unique_index = Some(name);
            }
            _ => {}
        }
    }
    (is_pk, unique_index)
}

fn extract_alter_operation(
    operation: &AlterTableOperation,
    dialect: SqlDialect,
    out: &mut Vec<AlterOp>,
) {
    match operation {
        AlterTableOperation::RenameTable { table_name } => {
            let target_name = match table_name {
                RenameTableNameKind::As(name) | RenameTableNameKind::To(name) => name,
            };
            if let Some((new_schema, new_name)) = split_object_name(target_name, dialect) {
                out.push(AlterOp::Table(TableAlterOp::RenameTable {
                    new_schema,
                    new_name,
                }));
            }
        }
        AlterTableOperation::AddColumn { column_def, .. } => {
            let opts: Vec<ColumnOption> = column_def
                .options
                .iter()
                .map(|o| o.option.clone())
                .collect();
            let cnames: Vec<Option<String>> = column_def
                .options
                .iter()
                .map(|o| o.name.as_ref().map(|ident| normalize_ident(ident, dialect)))
                .collect();
            let (is_pk, unique_index) = extract_column_flags(&opts, &cnames, dialect);
            out.push(AlterOp::Column(ColumnAlterOp::AddColumn {
                name: normalize_ident(&column_def.name, dialect),
                ty: classify_data_type(&column_def.data_type, dialect),
                is_pk,
                unique_index,
            }));
        }
        AlterTableOperation::DropColumn { column_names, .. } => {
            for ident in column_names {
                out.push(AlterOp::Column(ColumnAlterOp::DropColumn {
                    name: normalize_ident(ident, dialect),
                }));
            }
        }
        AlterTableOperation::RenameColumn {
            old_column_name,
            new_column_name,
        } => out.push(AlterOp::Column(ColumnAlterOp::RenameColumn {
            old: normalize_ident(old_column_name, dialect),
            new: normalize_ident(new_column_name, dialect),
        })),
        AlterTableOperation::ChangeColumn {
            old_name,
            new_name,
            data_type,
            options,
            ..
        } => {
            let (is_pk, unique_index) = extract_column_flags(options, &[], dialect);
            out.push(AlterOp::Column(ColumnAlterOp::ChangeColumn {
                old: normalize_ident(old_name, dialect),
                new: normalize_ident(new_name, dialect),
                ty: classify_data_type(data_type, dialect),
                is_pk,
                unique_index,
            }));
        }
        AlterTableOperation::ModifyColumn {
            col_name,
            data_type,
            options,
            ..
        } => {
            let (is_pk, unique_index) = extract_column_flags(options, &[], dialect);
            out.push(AlterOp::Column(ColumnAlterOp::ModifyColumn {
                name: normalize_ident(col_name, dialect),
                ty: classify_data_type(data_type, dialect),
                is_pk,
                unique_index,
            }));
        }
        AlterTableOperation::AlterColumn {
            column_name,
            op: AlterColumnOperation::SetDataType { data_type, .. },
        } => out.push(AlterOp::Column(ColumnAlterOp::SetColumnType {
            name: normalize_ident(column_name, dialect),
            ty: classify_data_type(data_type, dialect),
        })),
        _ => extract_constraint_alter(operation, dialect, out),
    }
}

fn extract_constraint_alter(
    operation: &AlterTableOperation,
    dialect: SqlDialect,
    out: &mut Vec<AlterOp>,
) {
    match operation {
        AlterTableOperation::AddConstraint { constraint, .. } => {
            extract_table_constraint_alter(constraint, dialect, out);
        }
        AlterTableOperation::DropConstraint { name, .. }
        | AlterTableOperation::DropIndex { name } => {
            out.push(AlterOp::Table(TableAlterOp::DropNamedIndex {
                name: normalize_ident(name, dialect),
            }))
        }
        AlterTableOperation::DropPrimaryKey { .. } => {
            out.push(AlterOp::Table(TableAlterOp::DropPrimaryKey))
        }
        _ => {}
    }
}

fn extract_table_constraint_alter(
    constraint: &TableConstraint,
    dialect: SqlDialect,
    out: &mut Vec<AlterOp>,
) {
    match constraint {
        TableConstraint::PrimaryKey(pk) => {
            let columns = extract_index_columns(&pk.columns, dialect);
            if !columns.is_empty() {
                out.push(AlterOp::Table(TableAlterOp::SetPrimaryKey { columns }));
            }
        }
        TableConstraint::Unique(unique) => {
            let columns = extract_index_columns(&unique.columns, dialect);
            if !columns.is_empty() {
                let name = unique
                    .name
                    .as_ref()
                    .or(unique.index_name.as_ref())
                    .map(|ident| normalize_ident(ident, dialect));
                out.push(AlterOp::Table(TableAlterOp::AddIndex {
                    index: IndexSchema { name, columns },
                }));
            }
        }
        TableConstraint::Index(index) => {
            let columns = extract_index_columns(&index.columns, dialect);
            if !columns.is_empty() {
                out.push(AlterOp::Table(TableAlterOp::AddIndex {
                    index: IndexSchema {
                        name: index
                            .name
                            .as_ref()
                            .map(|ident| normalize_ident(ident, dialect)),
                        columns,
                    },
                }));
            }
        }
        TableConstraint::FulltextOrSpatial(index) => {
            let columns = extract_index_columns(&index.columns, dialect);
            if !columns.is_empty() {
                out.push(AlterOp::Table(TableAlterOp::AddIndex {
                    index: IndexSchema {
                        name: index
                            .opt_index_name
                            .as_ref()
                            .map(|ident| normalize_ident(ident, dialect)),
                        columns,
                    },
                }));
            }
        }
        TableConstraint::PrimaryKeyUsingIndex(using_idx) => {
            out.push(AlterOp::Table(TableAlterOp::PromoteIndexToPk {
                index_name: normalize_ident(&using_idx.index_name, dialect),
            }));
        }
        _ => {}
    }
}

fn extract_drop(
    object_type: ObjectType,
    names: &[ObjectName],
    table_target: Option<&ObjectName>,
    dialect: SqlDialect,
    out: &mut Vec<DdlOp>,
) {
    match object_type {
        ObjectType::Table => extract_drop_tables(names, dialect, out),
        ObjectType::Index => extract_drop_indexes(names, table_target, dialect, out),
        _ => {}
    }
}

fn extract_drop_tables(names: &[ObjectName], dialect: SqlDialect, out: &mut Vec<DdlOp>) {
    for (schema, name) in names
        .iter()
        .filter_map(|obj| split_object_name(obj, dialect))
    {
        out.push(DdlOp::DropTable { schema, name });
    }
}

fn extract_drop_indexes(
    names: &[ObjectName],
    table_target: Option<&ObjectName>,
    dialect: SqlDialect,
    out: &mut Vec<DdlOp>,
) {
    if let Some(target) = table_target {
        let Some((table_schema, table_name)) = split_object_name(target, dialect) else {
            return;
        };
        for index_name in names
            .iter()
            .filter_map(|obj| object_name_last_ident(obj, dialect))
        {
            out.push(DdlOp::DropIndexOnTable {
                table_schema: table_schema.clone(),
                table_name: table_name.clone(),
                index_name,
            });
        }
        return;
    }
    for (index_schema, index_name) in names
        .iter()
        .filter_map(|obj| split_object_name(obj, dialect))
    {
        out.push(DdlOp::DropIndexAcrossTables {
            index_schema,
            index_name,
        });
    }
}

fn apply_ddl_op(schema: &mut SqlSchema, op: &DdlOp) {
    match op {
        DdlOp::CreateTable {
            if_not_exists,
            table,
        } => apply_create_table_op(schema, *if_not_exists, table),
        DdlOp::CreateIndex {
            table_schema,
            table_name,
            index,
        } => apply_create_index_op(schema, table_schema.as_deref(), table_name, index),
        DdlOp::AlterTable {
            table_schema,
            table_name,
            ops,
        } => apply_alter_table_op(schema, table_schema.as_deref(), table_name, ops),
        DdlOp::DropTable { schema: s, name } => apply_drop_table_op(schema, s.as_deref(), name),
        DdlOp::DropIndexOnTable {
            table_schema,
            table_name,
            index_name,
        } => apply_drop_index_on_table_op(schema, table_schema.as_deref(), table_name, index_name),
        DdlOp::DropIndexAcrossTables {
            index_schema,
            index_name,
        } => apply_drop_index_across_tables_op(schema, index_schema, index_name),
    }
}

fn apply_create_table_op(schema: &mut SqlSchema, if_not_exists: bool, table: &TableSchema) {
    let canonical_schema = schema.canonicalize_table_schema(table.schema.clone());
    let key = (canonical_schema.clone(), table.name.clone());
    if !(if_not_exists && schema.tables.contains_key(&key)) {
        let mut stored = table.clone();
        stored.schema = canonical_schema;
        schema.tables.insert(key, stored);
    }
}

fn apply_create_index_op(
    schema: &mut SqlSchema,
    table_schema: Option<&str>,
    table_name: &str,
    index: &IndexSchema,
) {
    if let Some(key) = schema.resolve_table_key(table_schema, table_name)
        && let Some(table) = schema.tables.get_mut(&key)
    {
        upsert_index(&mut table.indexes, index.clone());
    }
}

fn apply_alter_table_op(
    schema: &mut SqlSchema,
    table_schema: Option<&str>,
    table_name: &str,
    ops: &[AlterOp],
) {
    let Some(mut key) = schema.resolve_table_key(table_schema, table_name) else {
        return;
    };
    for alter_op in ops {
        key = apply_extracted_alter(schema, key, alter_op);
    }
}

fn apply_drop_table_op(schema: &mut SqlSchema, table_schema: Option<&str>, name: &str) {
    if let Some(key) = schema.resolve_table_key(table_schema, name) {
        schema.tables.remove(&key);
    }
}

fn apply_drop_index_on_table_op(
    schema: &mut SqlSchema,
    table_schema: Option<&str>,
    table_name: &str,
    index_name: &str,
) {
    if let Some(key) = schema.resolve_table_key(table_schema, table_name)
        && let Some(table) = schema.tables.get_mut(&key)
    {
        remove_named_index(table, index_name);
    }
}

fn apply_drop_index_across_tables_op(
    schema: &mut SqlSchema,
    index_schema: &Option<String>,
    index_name: &str,
) {
    for table in schema.tables.values_mut() {
        if index_schema.is_none() || table.schema == *index_schema {
            remove_named_index(table, index_name);
        }
    }
}

fn apply_extracted_alter(schema: &mut SqlSchema, key: TableKey, op: &AlterOp) -> TableKey {
    if let AlterOp::Table(TableAlterOp::RenameTable {
        new_schema,
        new_name,
    }) = op
    {
        let Some(mut table) = schema.tables.remove(&key) else {
            return key;
        };
        let effective_schema =
            schema.canonicalize_table_schema(new_schema.clone().or(table.schema.clone()));
        table.schema = effective_schema.clone();
        table.name = new_name.clone();
        let new_key = (effective_schema, new_name.clone());
        schema.tables.insert(new_key.clone(), table);
        return new_key;
    }
    let Some(table) = schema.tables.get_mut(&key) else {
        return key;
    };
    match op {
        AlterOp::Column(col_op) => apply_column_alter_op(table, col_op),
        AlterOp::Table(table_op) => apply_table_alter_op(table, table_op),
    }
    key
}

fn apply_column_flags(
    table: &mut TableSchema,
    col: &str,
    ty: ColumnTypeClass,
    is_pk: bool,
    unique_index: &Option<Option<String>>,
) {
    table.columns.insert(col.to_owned(), ty);
    if is_pk {
        table.primary_key = vec![col.to_owned()];
    }
    if let Some(name) = unique_index {
        upsert_index(
            &mut table.indexes,
            IndexSchema {
                name: name.clone(),
                columns: vec![col.to_owned()],
            },
        );
    }
}

fn apply_column_alter_op(table: &mut TableSchema, op: &ColumnAlterOp) {
    match op {
        ColumnAlterOp::AddColumn {
            name,
            ty,
            is_pk,
            unique_index,
        }
        | ColumnAlterOp::ModifyColumn {
            name,
            ty,
            is_pk,
            unique_index,
        } => apply_column_flags(table, name, *ty, *is_pk, unique_index),
        ColumnAlterOp::DropColumn { name } => drop_column_from_table(table, name),
        ColumnAlterOp::RenameColumn { old, new } => rename_column_in_table(table, old, new),
        ColumnAlterOp::ChangeColumn {
            old,
            new,
            ty,
            is_pk,
            unique_index,
        } => {
            rename_column_in_table(table, old, new);
            apply_column_flags(table, new, *ty, *is_pk, unique_index);
        }
        ColumnAlterOp::SetColumnType { name, ty } => {
            if table.columns.contains_key(name) {
                table.columns.insert(name.clone(), *ty);
            }
        }
    }
}

fn apply_table_alter_op(table: &mut TableSchema, op: &TableAlterOp) {
    match op {
        TableAlterOp::SetPrimaryKey { columns } => table.primary_key = columns.clone(),
        TableAlterOp::AddIndex { index } => upsert_index(&mut table.indexes, index.clone()),
        TableAlterOp::PromoteIndexToPk { index_name } => promote_index_to_pk(table, index_name),
        TableAlterOp::DropNamedIndex { name } => remove_named_index(table, name),
        TableAlterOp::DropPrimaryKey => table.primary_key.clear(),
        TableAlterOp::RenameTable { .. } => {}
    }
}

fn apply_column_def(table: &mut TableSchema, column: &ColumnDef, dialect: SqlDialect) {
    let col_name = normalize_ident(&column.name, dialect);
    table.columns.insert(
        col_name.clone(),
        classify_data_type(&column.data_type, dialect),
    );
    for opt_def in &column.options {
        apply_column_option(
            table,
            &col_name,
            opt_def
                .name
                .as_ref()
                .map(|ident| normalize_ident(ident, dialect)),
            &opt_def.option,
            dialect,
        );
    }
}

fn apply_column_option(
    table: &mut TableSchema,
    col_name: &str,
    constraint_name: Option<String>,
    option: &ColumnOption,
    dialect: SqlDialect,
) {
    match option {
        ColumnOption::PrimaryKey(_) => {
            table.primary_key = vec![col_name.to_owned()];
        }
        ColumnOption::Unique(unique) => {
            let name = unique
                .name
                .as_ref()
                .or(unique.index_name.as_ref())
                .map(|ident| normalize_ident(ident, dialect))
                .or(constraint_name);
            upsert_index(
                &mut table.indexes,
                IndexSchema {
                    name,
                    columns: vec![col_name.to_owned()],
                },
            );
        }
        _ => {}
    }
}

fn apply_table_constraint(
    table: &mut TableSchema,
    constraint: &TableConstraint,
    dialect: SqlDialect,
) {
    match constraint {
        TableConstraint::PrimaryKey(pk) => {
            set_primary_key_from_columns(table, &pk.columns, dialect)
        }
        TableConstraint::Unique(unique) => {
            let name = unique.name.as_ref().or(unique.index_name.as_ref());
            add_index_from_columns(table, name, &unique.columns, dialect);
        }
        TableConstraint::Index(index) => {
            add_index_from_columns(table, index.name.as_ref(), &index.columns, dialect);
        }
        TableConstraint::FulltextOrSpatial(index) => {
            add_index_from_columns(
                table,
                index.opt_index_name.as_ref(),
                &index.columns,
                dialect,
            );
        }
        TableConstraint::PrimaryKeyUsingIndex(using_idx) => {
            promote_index_to_pk(table, &normalize_ident(&using_idx.index_name, dialect));
        }
        _ => {}
    }
}

fn set_primary_key_from_columns(
    table: &mut TableSchema,
    columns: &[IndexColumn],
    dialect: SqlDialect,
) {
    let cols = extract_index_columns(columns, dialect);
    if !cols.is_empty() {
        table.primary_key = cols;
    }
}

fn add_index_from_columns(
    table: &mut TableSchema,
    name: Option<&Ident>,
    columns: &[IndexColumn],
    dialect: SqlDialect,
) {
    let cols = extract_index_columns(columns, dialect);
    if !cols.is_empty() {
        upsert_index(
            &mut table.indexes,
            IndexSchema {
                name: name.map(|ident| normalize_ident(ident, dialect)),
                columns: cols,
            },
        );
    }
}

fn promote_index_to_pk(table: &mut TableSchema, idx_name: &str) {
    if let Some(found) = table
        .indexes
        .iter()
        .find(|idx| idx.name.as_deref() == Some(idx_name))
    {
        table.primary_key = found.columns.clone();
    }
}

fn remove_named_index(table: &mut TableSchema, target: &str) {
    table
        .indexes
        .retain(|idx| idx.name.as_deref() != Some(target));
}

fn drop_column_from_table(table: &mut TableSchema, col: &str) {
    table.columns.remove(col);
    table.primary_key.retain(|c| c != col);
    for idx in &mut table.indexes {
        idx.columns.retain(|c| c != col);
    }
    table.indexes.retain(|idx| !idx.columns.is_empty());
}

fn rename_column_in_table(table: &mut TableSchema, old: &str, new: &str) {
    if let Some(ty) = table.columns.remove(old) {
        table.columns.insert(new.to_owned(), ty);
    }
    for col in &mut table.primary_key {
        if col == old {
            *col = new.to_owned();
        }
    }
    for idx in &mut table.indexes {
        for col in &mut idx.columns {
            if col == old {
                *col = new.to_owned();
            }
        }
    }
}

fn upsert_index(indexes: &mut Vec<IndexSchema>, entry: IndexSchema) {
    if let Some(ref name) = entry.name
        && let Some(existing) = indexes
            .iter_mut()
            .find(|idx| idx.name.as_deref() == Some(name.as_str()))
    {
        *existing = entry;
        return;
    }
    indexes.push(entry);
}

fn extract_index_columns(columns: &[IndexColumn], dialect: SqlDialect) -> Vec<String> {
    let mut out = Vec::with_capacity(columns.len());
    for col in columns {
        let Some(name) = extract_expr_column_ident(&col.column.expr, dialect) else {
            break;
        };
        out.push(name);
    }
    out
}

fn extract_pk_expr_columns(expr: &Expr, dialect: SqlDialect) -> Vec<String> {
    match expr {
        Expr::Tuple(items) => items
            .iter()
            .filter_map(|item| extract_expr_column_ident(item, dialect))
            .collect(),
        _ => extract_expr_column_ident(expr, dialect)
            .into_iter()
            .collect(),
    }
}

fn extract_expr_column_ident(mut expr: &Expr, dialect: SqlDialect) -> Option<String> {
    loop {
        match expr {
            Expr::Nested(inner) | Expr::Collate { expr: inner, .. } => expr = inner,
            Expr::Identifier(ident) => return Some(normalize_ident(ident, dialect)),
            Expr::CompoundIdentifier(idents) => {
                return idents.last().map(|ident| normalize_ident(ident, dialect));
            }
            _ => return None,
        }
    }
}

pub(crate) fn classify_data_type(data_type: &DataType, dialect: SqlDialect) -> ColumnTypeClass {
    match data_type {
        DataType::Nullable(inner)
        | DataType::LowCardinality(inner)
        | DataType::Collate(inner, _)
        | DataType::Zerofill(inner) => classify_data_type(inner, dialect),
        DataType::Custom(name, _) => classify_custom_type(name, dialect),
        other => classify_primitive_data_type(other, dialect),
    }
}

fn classify_primitive_data_type(data_type: &DataType, dialect: SqlDialect) -> ColumnTypeClass {
    if is_text_data_type(data_type) {
        return ColumnTypeClass::Text;
    }
    if is_boolean_data_type(data_type, dialect) {
        return ColumnTypeClass::Boolean;
    }
    if is_temporal_data_type(data_type) {
        return ColumnTypeClass::Temporal;
    }
    if is_binary_data_type(data_type) {
        return ColumnTypeClass::Binary;
    }
    if is_numeric_data_type(data_type) {
        return ColumnTypeClass::Numeric;
    }
    ColumnTypeClass::Other
}

fn is_text_data_type(data_type: &DataType) -> bool {
    matches!(
        data_type,
        DataType::Character(_)
            | DataType::Char(_)
            | DataType::CharacterVarying(_)
            | DataType::CharVarying(_)
            | DataType::Varchar(_)
            | DataType::Nvarchar(_)
            | DataType::CharacterLargeObject(_)
            | DataType::CharLargeObject(_)
            | DataType::Clob(_)
            | DataType::Text
            | DataType::TinyText
            | DataType::MediumText
            | DataType::LongText
            | DataType::String(_)
            | DataType::FixedString(_)
    )
}

fn is_boolean_data_type(data_type: &DataType, dialect: SqlDialect) -> bool {
    matches!(data_type, DataType::Bool | DataType::Boolean)
        || (dialect == SqlDialect::Mssql && matches!(data_type, DataType::Bit(None)))
}

fn is_temporal_data_type(data_type: &DataType) -> bool {
    matches!(
        data_type,
        DataType::Date
            | DataType::Date32
            | DataType::Time(_, _)
            | DataType::Datetime(_)
            | DataType::Datetime64(_, _)
            | DataType::Timestamp(_, _)
            | DataType::TimestampNtz(_)
            | DataType::Interval { .. }
    )
}

fn is_binary_data_type(data_type: &DataType) -> bool {
    matches!(
        data_type,
        DataType::Binary(_)
            | DataType::Varbinary(_)
            | DataType::Blob(_)
            | DataType::TinyBlob
            | DataType::MediumBlob
            | DataType::LongBlob
            | DataType::Bytes(_)
            | DataType::Bytea
    )
}

fn is_numeric_data_type(data_type: &DataType) -> bool {
    matches!(
        data_type,
        DataType::Numeric(_)
            | DataType::Decimal(_)
            | DataType::DecimalUnsigned(_)
            | DataType::BigNumeric(_)
            | DataType::BigDecimal(_)
            | DataType::Dec(_)
            | DataType::DecUnsigned(_)
            | DataType::Float(_)
            | DataType::FloatUnsigned(_)
            | DataType::Float4
            | DataType::Float32
            | DataType::Float64
            | DataType::Float8
            | DataType::Real
            | DataType::RealUnsigned
            | DataType::Double(_)
            | DataType::DoubleUnsigned(_)
            | DataType::DoublePrecision
            | DataType::DoublePrecisionUnsigned
            | DataType::TinyInt(_)
            | DataType::TinyIntUnsigned(_)
            | DataType::UTinyInt
            | DataType::Int2(_)
            | DataType::Int2Unsigned(_)
            | DataType::SmallInt(_)
            | DataType::SmallIntUnsigned(_)
            | DataType::USmallInt
            | DataType::MediumInt(_)
            | DataType::MediumIntUnsigned(_)
            | DataType::Int(_)
            | DataType::IntUnsigned(_)
            | DataType::Int4(_)
            | DataType::Int4Unsigned(_)
            | DataType::Integer(_)
            | DataType::IntegerUnsigned(_)
            | DataType::Int8(_)
            | DataType::Int8Unsigned(_)
            | DataType::Int16
            | DataType::Int32
            | DataType::Int64
            | DataType::Int128
            | DataType::Int256
            | DataType::HugeInt
            | DataType::UHugeInt
            | DataType::UInt8
            | DataType::UInt16
            | DataType::UInt32
            | DataType::UInt64
            | DataType::UInt128
            | DataType::UInt256
            | DataType::BigInt(_)
            | DataType::BigIntUnsigned(_)
            | DataType::UBigInt
            | DataType::Signed
            | DataType::SignedInteger
            | DataType::Unsigned
            | DataType::UnsignedInteger
    )
}

fn classify_custom_type(name: &ObjectName, dialect: SqlDialect) -> ColumnTypeClass {
    let Some(last) = object_name_last_ident(name, SqlDialect::Generic) else {
        return ColumnTypeClass::Other;
    };
    match last.as_str() {
        "citext" | "bpchar" | "varchar2" | "nvarchar2" | "nchar" | "ntext" | "tinytext"
        | "mediumtext" | "longtext" | "text" | "string" | "varchar" | "char" | "character"
        | "clob" => ColumnTypeClass::Text,
        "serial" | "bigserial" | "smallserial" | "serial2" | "serial4" | "serial8" | "money"
        | "smallmoney" | "number" | "int" | "integer" | "bigint" | "smallint" | "tinyint"
        | "mediumint" | "decimal" | "numeric" | "float" | "double" | "real" => {
            ColumnTypeClass::Numeric
        }
        "bool" | "boolean" => ColumnTypeClass::Boolean,
        "date" | "time" | "timetz" | "timestamp" | "timestamptz" | "datetime" | "smalldatetime"
        | "interval" | "year" => ColumnTypeClass::Temporal,
        "blob" | "bytea" | "binary" | "varbinary" | "tinyblob" | "mediumblob" | "longblob" => {
            ColumnTypeClass::Binary
        }
        other if dialect == SqlDialect::Mssql => classify_mssql_custom_type(other),
        _ => ColumnTypeClass::Other,
    }
}

fn classify_mssql_custom_type(name: &str) -> ColumnTypeClass {
    match name {
        "nvarchar" | "sysname" => ColumnTypeClass::Text,
        "bit" => ColumnTypeClass::Boolean,
        "datetime2" | "datetimeoffset" => ColumnTypeClass::Temporal,
        "image" | "rowversion" => ColumnTypeClass::Binary,
        _ => ColumnTypeClass::Other,
    }
}
