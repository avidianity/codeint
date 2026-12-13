use codeint_lang_sql::schema::{SqlSchema, collect_schema_hazards, schema_hazard_rules};
use codeint_lang_sql::{ParsedSqlStatement, Sql, SqlDialect};
use codeint_model::{FileScopeArtifact, HazardLine, LanguagePlugin, RepoPath};

fn parse(dialect: SqlDialect, source: &str) -> Vec<ParsedSqlStatement> {
    let path = RepoPath::new("queries/test.sql").expect("valid path");
    Sql::with_dialect(dialect)
        .lower_with_details(&path, source)
        .expect("lower succeeds")
        .parsed_statements
}

fn assert_hits_dialect(
    dialect: SqlDialect,
    schema_sql: &str,
    query_sql: &str,
    expected: &[(u32, &str)],
) {
    let ddl = parse(dialect, schema_sql);
    let schema = SqlSchema::build_for_dialect(dialect, [ddl.as_slice()]);
    let stmts = parse(dialect, query_sql);
    let actual = collect_schema_hazards(&stmts, &schema, dialect);
    let expected_lines: Vec<HazardLine> = expected
        .iter()
        .map(|&(line, rule)| HazardLine {
            line,
            rule: rule.to_owned(),
        })
        .collect();
    assert_eq!(actual, expected_lines);
}

fn assert_hits(schema_sql: &str, query_sql: &str, expected: &[(u32, &str)]) {
    assert_hits_dialect(SqlDialect::Generic, schema_sql, query_sql, expected);
}

fn base_schema() -> &'static str {
    r#"
    CREATE TABLE users (
        id INT PRIMARY KEY,
        email VARCHAR(255) NOT NULL,
        code TEXT NOT NULL,
        age INT NOT NULL,
        tenant_id INT NOT NULL,
        created_at TIMESTAMP NOT NULL
    );
    CREATE INDEX idx_users_tenant_created ON users (tenant_id, created_at);

    CREATE TABLE orders (
        id INT PRIMARY KEY,
        user_id INT NOT NULL,
        status TEXT NOT NULL,
        amount NUMERIC(10, 2) NOT NULL
    );
    CREATE INDEX idx_orders_status ON orders (status);
    "#
}

#[test]
fn lists_all_five_schema_hazard_rules() {
    let rules: Vec<&str> = schema_hazard_rules().collect();
    assert_eq!(
        rules,
        vec![
            "filter-on-unindexed-column",
            "join-on-unindexed-column",
            "order-by-unindexed-column",
            "text-compared-to-number",
            "unknown-column",
        ]
    );
}

#[test]
fn unknown_column_matches_missing_column_and_respects_valid_columns() {
    assert_hits(
        base_schema(),
        "SELECT id,\n  nonexistent_col\nFROM users\nWHERE id = 1;",
        &[(2, "unknown-column")],
    );
    assert_hits(
        base_schema(),
        "SELECT id, email FROM users WHERE id = 1;",
        &[],
    );
}

#[test]
fn unknown_column_matches_insert_update_and_delete_targets() {
    assert_hits(
        base_schema(),
        "INSERT INTO users (id, ghost_col) VALUES (1, 'x');\nUPDATE users SET missing_field = 'y' WHERE id = 1;\nDELETE FROM users WHERE bogus = 1;",
        &[
            (1, "unknown-column"),
            (2, "unknown-column"),
            (3, "unknown-column"),
        ],
    );
}

#[test]
fn text_compared_to_number_matches_bare_numbers_and_ignores_strings() {
    assert_hits(
        base_schema(),
        "SELECT id\nFROM orders\nWHERE status = 42\n  AND 7 < status\n  AND status <> -1;",
        &[
            (3, "text-compared-to-number"),
            (4, "text-compared-to-number"),
            (5, "text-compared-to-number"),
        ],
    );
    assert_hits(
        base_schema(),
        "SELECT id FROM orders WHERE status = '42' AND id = 42;",
        &[],
    );
}

#[test]
fn filter_on_unindexed_column_matches_unindexed_and_second_composite_column() {
    assert_hits(
        base_schema(),
        "SELECT id\nFROM users\nWHERE email = 'a@b.com';",
        &[(3, "filter-on-unindexed-column")],
    );
    assert_hits(
        base_schema(),
        "SELECT id\nFROM users\nWHERE created_at > '2026-01-01';",
        &[(3, "filter-on-unindexed-column")],
    );
    assert_hits(
        base_schema(),
        "SELECT id FROM users WHERE id = 1 AND tenant_id = 5;",
        &[],
    );
}

#[test]
fn order_by_unindexed_column_matches_unindexed_and_stays_silent_on_aliases() {
    assert_hits(
        base_schema(),
        "SELECT id\nFROM users\nWHERE id = 1\nORDER BY email DESC;",
        &[(4, "order-by-unindexed-column")],
    );
    assert_hits(
        base_schema(),
        "SELECT id\nFROM users\nORDER BY created_at;",
        &[(3, "order-by-unindexed-column")],
    );
    assert_hits(
        base_schema(),
        "SELECT id, age + 1 AS next_age FROM users ORDER BY id;\nSELECT id, age + 1 AS next_age FROM users ORDER BY tenant_id;\nSELECT id, age + 1 AS next_age FROM users ORDER BY next_age;\nSELECT id FROM users ORDER BY 1;",
        &[],
    );
}

#[test]
fn join_on_unindexed_column_matches_on_and_using_and_respects_pk_and_first_index() {
    assert_hits(
        base_schema(),
        "SELECT u.id, o.id\nFROM users u\nJOIN orders o\n  ON o.user_id = u.id;",
        &[
            (4, "filter-on-unindexed-column"),
            (4, "join-on-unindexed-column"),
        ],
    );
    assert_hits(
        "CREATE TABLE users (id INT PRIMARY KEY);\nCREATE TABLE orders (id INT PRIMARY KEY, user_id INT NOT NULL);\nCREATE INDEX idx_orders_user ON orders (user_id);",
        "SELECT u.id, o.id FROM users u JOIN orders o ON o.user_id = u.id;",
        &[],
    );
    assert_hits(
        "CREATE TABLE a (id INT PRIMARY KEY, shared_key INT NOT NULL);\nCREATE TABLE b (id INT PRIMARY KEY, shared_key INT NOT NULL);",
        "SELECT a.id\nFROM a\nJOIN b USING (shared_key);",
        &[(3, "join-on-unindexed-column")],
    );
}

#[test]
fn stays_silent_on_unknown_tables_ctes_and_derived_subqueries() {
    assert_hits(
        base_schema(),
        "SELECT bogus FROM mystery_table WHERE fake = 123 ORDER BY whatever;",
        &[],
    );
    assert_hits(
        base_schema(),
        "WITH users AS (SELECT 1 AS custom_col)\nSELECT custom_col FROM users WHERE custom_col = 1 ORDER BY custom_col;",
        &[],
    );
    assert_hits(
        base_schema(),
        "SELECT sub.derived_col\nFROM (SELECT id AS derived_col FROM users WHERE id = 1) sub\nWHERE sub.derived_col = 1\nORDER BY sub.derived_col;",
        &[],
    );
}

#[test]
fn stays_silent_on_ambiguous_or_mixed_known_unknown_unqualified_columns() {
    assert_hits(
        "CREATE TABLE a (id INT PRIMARY KEY, status TEXT NOT NULL);\nCREATE TABLE b (id INT PRIMARY KEY, status TEXT NOT NULL);",
        "SELECT id FROM a JOIN b ON a.id = b.id WHERE status = 1 ORDER BY status;",
        &[],
    );
    assert_hits(
        base_schema(),
        "SELECT id\nFROM users\nJOIN external_audit ON users.id = external_audit.user_id\nWHERE email = 'a@b.com'\n  AND unknown_maybe_audit = 1\nORDER BY email;",
        &[],
    );
    assert_hits(
        base_schema(),
        "SELECT users.id\nFROM users\nJOIN external_audit ON users.id = external_audit.user_id\nWHERE users.email = 'a@b.com';",
        &[(4, "filter-on-unindexed-column")],
    );
}

#[test]
fn follows_migration_order_for_schema_backed_hazards() {
    let m1 = parse(
        SqlDialect::Postgresql,
        "CREATE TABLE users (id INT PRIMARY KEY, handle TEXT NOT NULL);",
    );
    let m2 = parse(
        SqlDialect::Postgresql,
        "CREATE INDEX idx_users_handle ON users (handle);",
    );
    let m3 = parse(
        SqlDialect::Postgresql,
        "DROP INDEX idx_users_handle;\nALTER TABLE users DROP COLUMN handle;",
    );
    let query = parse(
        SqlDialect::Postgresql,
        "SELECT id FROM users WHERE handle = 'ada';",
    );

    let s1 = SqlSchema::build([m1.as_slice()]);
    assert_eq!(
        collect_schema_hazards(&query, &s1, SqlDialect::Postgresql),
        vec![HazardLine {
            line: 1,
            rule: "filter-on-unindexed-column".to_owned(),
        }]
    );

    let s2 = SqlSchema::build([m1.as_slice(), m2.as_slice()]);
    assert!(collect_schema_hazards(&query, &s2, SqlDialect::Postgresql).is_empty());

    let s3 = SqlSchema::build([m1.as_slice(), m2.as_slice(), m3.as_slice()]);
    assert_eq!(
        collect_schema_hazards(&query, &s3, SqlDialect::Postgresql),
        vec![HazardLine {
            line: 1,
            rule: "unknown-column".to_owned(),
        }]
    );
}

#[test]
fn deduplicates_and_sorts_findings_by_line_and_rule() {
    assert_hits(
        base_schema(),
        "SELECT u.id\nFROM users u\nWHERE u.code = 10 OR u.code = 20\nORDER BY u.email;",
        &[
            (3, "filter-on-unindexed-column"),
            (3, "text-compared-to-number"),
            (4, "order-by-unindexed-column"),
        ],
    );
}

#[test]
fn correlated_subquery_resolves_outer_column_without_false_unknown() {
    assert_hits(
        "CREATE TABLE users (id INT PRIMARY KEY, name TEXT);\nCREATE TABLE orders (order_id INT PRIMARY KEY, user_id INT NOT NULL);\nCREATE INDEX idx_orders_user ON orders (user_id);",
        "SELECT name FROM users WHERE EXISTS (SELECT 1 FROM orders WHERE user_id = id);",
        &[],
    );
}

#[test]
fn handles_sqlite_and_duckdb_dialects() {
    assert_hits_dialect(
        SqlDialect::Sqlite,
        "CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT);",
        "SELECT rowid, id FROM notes WHERE body = 99;",
        &[
            (1, "filter-on-unindexed-column"),
            (1, "text-compared-to-number"),
        ],
    );
    assert_hits_dialect(
        SqlDialect::Duckdb,
        "CREATE TABLE metrics (id INT PRIMARY KEY, tag VARCHAR);",
        "SELECT id FROM metrics ORDER BY tag;",
        &[(1, "order-by-unindexed-column")],
    );
}

#[test]
fn ignores_temporary_tables_in_schema_builder() {
    let persistent = parse(
        SqlDialect::Postgresql,
        "CREATE TABLE sessions (id INT PRIMARY KEY, user_id INT NOT NULL);",
    );
    let temp = parse(
        SqlDialect::Postgresql,
        "CREATE TEMPORARY TABLE sessions (scratch TEXT);\nCREATE TEMP TABLE ephemeral (x INT);",
    );
    let schema = SqlSchema::build([persistent.as_slice(), temp.as_slice()]);
    assert_eq!(schema.table_count(), 1);
    let sessions = schema.get_table(None, "sessions").expect("sessions exists");
    assert!(sessions.has_column("user_id"));
    assert!(!sessions.has_column("scratch"));
    assert!(schema.get_table(None, "ephemeral").is_none());
}

#[test]
fn unknown_column_handles_pg_named_params_duckdb_row_vars_subscripts_and_sqlite_dqs() {
    assert_hits_dialect(
        SqlDialect::Postgresql,
        "CREATE TABLE users (id INT PRIMARY KEY, name TEXT);",
        "SELECT id, name FROM users WHERE id = @user_id;",
        &[],
    );
    assert_hits_dialect(
        SqlDialect::Duckdb,
        "CREATE TABLE users (id INT PRIMARY KEY, name TEXT);",
        "SELECT u FROM users AS u WHERE u.id = 1;\nSELECT users FROM users WHERE id = 1;",
        &[],
    );
    assert_hits_dialect(
        SqlDialect::Postgresql,
        "CREATE TABLE spans (id INT PRIMARY KEY, attributes JSONB);",
        "SELECT s.attributes['env'], s.attributes[$2], attributes[$2]\nFROM spans s\nWHERE s.id = 1;",
        &[],
    );
    assert_hits_dialect(
        SqlDialect::Postgresql,
        "CREATE TABLE spans (id INT PRIMARY KEY, attributes JSONB);",
        "SELECT s.missing_map[$2]\nFROM spans s\nWHERE s.id = 1;",
        &[(1, "unknown-column")],
    );
    assert_hits_dialect(
        SqlDialect::Sqlite,
        "CREATE TABLE links (id INTEGER PRIMARY KEY, url TEXT);",
        "SELECT id FROM links WHERE id = 1 AND url <> \"\" AND url <> \"https://example.com\";",
        &[],
    );
    assert_hits_dialect(
        SqlDialect::Sqlite,
        "CREATE TABLE links (id INTEGER PRIMARY KEY, url TEXT);",
        "SELECT \"missing_col\" FROM links WHERE id = 1;",
        &[(1, "unknown-column")],
    );
}

#[test]
fn order_by_respects_aggregates_grouped_case_and_composite_prefixes() {
    assert_hits(
        base_schema(),
        "SELECT status, COUNT(*)\nFROM orders\nGROUP BY status\nORDER BY MAX(amount) DESC, CASE WHEN status = 'open' THEN 0 ELSE 1 END;",
        &[],
    );
    assert_hits(
        base_schema(),
        "SELECT COUNT(*)\nFROM orders\nORDER BY CASE WHEN amount > 10 THEN 0 ELSE 1 END;",
        &[],
    );
    assert_hits(
        base_schema(),
        "SELECT id\nFROM orders\nORDER BY CASE WHEN amount > 10 THEN 0 ELSE 1 END;",
        &[(3, "order-by-unindexed-column")],
    );
    assert_hits(
        base_schema(),
        "SELECT status\nFROM orders\nGROUP BY status\nORDER BY MAX(bogus_col);",
        &[(4, "unknown-column")],
    );
    assert_hits(
        base_schema(),
        "SELECT id\nFROM users\nWHERE tenant_id = 5\nORDER BY created_at DESC;",
        &[],
    );
    assert_hits(
        base_schema(),
        "SELECT id\nFROM users\nORDER BY tenant_id, created_at;",
        &[],
    );
    assert_hits(
        base_schema(),
        "SELECT id\nFROM users\nWHERE tenant_id > 5\nORDER BY created_at;",
        &[(4, "order-by-unindexed-column")],
    );
    assert_hits(
        "CREATE TABLE events (tenant_id INT, bucket INT, seq INT, payload TEXT, PRIMARY KEY (tenant_id, bucket, seq));",
        "SELECT payload FROM events WHERE tenant_id = 1 AND bucket = 2 ORDER BY seq;",
        &[],
    );
}

#[test]
fn filter_and_join_respect_composite_prefixes_and_leading_index_in_and_chains() {
    assert_hits(
        base_schema(),
        "SELECT id\nFROM users\nWHERE tenant_id = 5\n  AND created_at > '2026-01-01';",
        &[],
    );
    assert_hits(
        base_schema(),
        "SELECT id\nFROM users\nWHERE id = 1\n  AND email = 'a@b.com';",
        &[],
    );
    assert_hits(
        base_schema(),
        "SELECT id\nFROM users\nWHERE id = 1\n  AND email = 42;",
        &[(4, "text-compared-to-number")],
    );
    assert_hits(
        base_schema(),
        "SELECT id\nFROM users\nWHERE id = 1\n   OR email = 'a@b.com';",
        &[(4, "filter-on-unindexed-column")],
    );
    assert_hits(
        base_schema(),
        "SELECT id\nFROM users\nWHERE id <> 1\n  AND email = 'a@b.com';",
        &[(4, "filter-on-unindexed-column")],
    );
    assert_hits(
        base_schema(),
        "SELECT u.id, o.id\nFROM users u\nJOIN orders o\n  ON o.id = u.id\n AND o.user_id = u.id;",
        &[],
    );
    assert_hits(
        base_schema(),
        "SELECT u.id, o.id\nFROM users u\nJOIN orders o ON o.id = u.id\nWHERE u.id = 1\n  AND o.user_id = 5;",
        &[(5, "filter-on-unindexed-column")],
    );
    assert_hits(
        base_schema(),
        "SELECT a.id, b.id\nFROM users a\nJOIN users b\n  ON a.id = 1\n AND b.email = 'x@y.com';",
        &[
            (5, "filter-on-unindexed-column"),
            (5, "join-on-unindexed-column"),
        ],
    );
    assert_hits(
        "CREATE TABLE left_t (a INT, b INT, PRIMARY KEY (a, b));\nCREATE TABLE right_t (a INT, b INT, PRIMARY KEY (a, b));",
        "SELECT l.a\nFROM left_t l\nJOIN right_t r\n  ON r.a = l.a AND r.b = l.b;",
        &[],
    );
}

#[test]
fn create_table_if_not_exists_does_not_overwrite_existing_table_schema() {
    let migration_files = [
        "CREATE TABLE users (id INT PRIMARY KEY, email TEXT);",
        "ALTER TABLE users ADD COLUMN role TEXT; CREATE INDEX idx_email ON users (email);",
        "CREATE TABLE IF NOT EXISTS users (id INT PRIMARY KEY, email TEXT);",
    ]
    .map(|sql| parse(SqlDialect::Generic, sql));
    let schema = SqlSchema::build(migration_files.iter().map(Vec::as_slice));
    let queries = parse(
        SqlDialect::Generic,
        "SELECT role FROM users WHERE email = 'a@b.com';",
    );
    let hazards = collect_schema_hazards(&queries, &schema, SqlDialect::Generic);
    assert!(hazards.is_empty(), "unexpected schema hazards: {hazards:?}");
}

#[test]
fn schema_rules_handle_deep_left_leaning_expressions_without_stack_overflow() {
    let ddl = parse(SqlDialect::Generic, base_schema());
    let schema = SqlSchema::build([ddl.as_slice()]);

    let sum_terms = vec!["1"; 2500].join(" + ");
    let sum_query = parse(
        SqlDialect::Generic,
        &format!("SELECT {sum_terms} FROM users WHERE id = 1;"),
    );
    let sum_hazards = collect_schema_hazards(&sum_query, &schema, SqlDialect::Generic);
    assert!(sum_hazards.is_empty());

    let or_terms: Vec<String> = (1..=2500)
        .map(|i| format!("email = 'u{i}@x.com'"))
        .collect();
    let or_query = parse(
        SqlDialect::Generic,
        &format!("SELECT id FROM users WHERE {};", or_terms.join(" OR ")),
    );
    let or_hazards = collect_schema_hazards(&or_query, &schema, SqlDialect::Generic);
    assert!(
        or_hazards
            .iter()
            .any(|h| h.rule == "filter-on-unindexed-column")
    );
}

#[test]
fn postgresql_quoted_identifiers_preserve_case_while_other_dialects_fold() {
    let pg_schema = r#"
        CREATE TABLE t ("Price" INTEGER PRIMARY KEY, price TEXT);
        CREATE TABLE "Items" ("Id" INTEGER PRIMARY KEY, id TEXT);
        CREATE TABLE items (id INTEGER PRIMARY KEY);
    "#;

    assert_hits_dialect(
        SqlDialect::Postgresql,
        pg_schema,
        "SELECT \"Price\" FROM t WHERE \"Price\" = 1;",
        &[],
    );
    assert_hits_dialect(
        SqlDialect::Postgresql,
        pg_schema,
        "SELECT price FROM t WHERE price = 1;",
        &[
            (1, "filter-on-unindexed-column"),
            (1, "text-compared-to-number"),
        ],
    );
    assert_hits_dialect(
        SqlDialect::Postgresql,
        pg_schema,
        "SELECT PRICE FROM t WHERE PRICE = 1;",
        &[
            (1, "filter-on-unindexed-column"),
            (1, "text-compared-to-number"),
        ],
    );
    assert_hits_dialect(
        SqlDialect::Postgresql,
        pg_schema,
        "SELECT \"PRICE\" FROM t WHERE \"Price\" = 1;",
        &[(1, "unknown-column")],
    );
    assert_hits_dialect(
        SqlDialect::Postgresql,
        pg_schema,
        "SELECT \"Id\" FROM \"Items\" WHERE \"Id\" = 1;",
        &[],
    );
    assert_hits_dialect(
        SqlDialect::Postgresql,
        pg_schema,
        "SELECT id FROM \"Items\" WHERE id = 1;",
        &[
            (1, "filter-on-unindexed-column"),
            (1, "text-compared-to-number"),
        ],
    );
    assert_hits_dialect(
        SqlDialect::Postgresql,
        pg_schema,
        "SELECT id FROM items WHERE id = 1;",
        &[],
    );

    let folded_double_quote_schema = r#"CREATE TABLE t ("Price" INTEGER PRIMARY KEY, note TEXT);"#;
    for dialect in [SqlDialect::Sqlite, SqlDialect::Duckdb, SqlDialect::Generic] {
        assert_hits_dialect(
            dialect,
            folded_double_quote_schema,
            "SELECT price FROM t WHERE price = 1;",
            &[],
        );
    }

    let mysql_schema = "CREATE TABLE t (`Price` INT PRIMARY KEY, note TEXT);";
    assert_hits_dialect(
        SqlDialect::Mysql,
        mysql_schema,
        "SELECT price FROM t WHERE price = 1;",
        &[],
    );
}

#[test]
fn mssql_dbo_default_schema_and_bracket_case_folding_across_all_five_schema_rules() {
    let m1 = parse(
        SqlDialect::Mssql,
        r#"
        CREATE TABLE [dbo].[Customers] (
            [Id] INT PRIMARY KEY,
            [Email] [nvarchar](255) NOT NULL
        )
        CREATE TABLE [dbo].[Orders] (
            [Id] INT PRIMARY KEY,
            [CustomerId] INT NOT NULL,
            [Status] NVARCHAR(32) NOT NULL,
            [Notes] NCHAR(64),
            [Amount] MONEY NOT NULL,
            [IsActive] BIT NOT NULL,
            [CreatedAt] DATETIME2(7) NOT NULL
        )
        CREATE TABLE UnqualifiedAudit (
            [AuditId] INT PRIMARY KEY,
            [Label] NTEXT NOT NULL
        )
        "#,
    );
    let m2 = parse(
        SqlDialect::Mssql,
        r#"
        ALTER TABLE orders ADD [LegacyTag] NVARCHAR(50)
        CREATE INDEX [IX_Orders_Status] ON orders ([status])
        CREATE INDEX [IX_Audit_Label] ON [DBO].[UNQUALIFIEDAUDIT] ([label])
        "#,
    );
    let schema = SqlSchema::build_for_dialect(SqlDialect::Mssql, [m1.as_slice(), m2.as_slice()]);

    let query = parse(
        SqlDialect::Mssql,
        "\
SELECT [Id], [MissingCol] FROM orders WHERE [ID] = @OrderId
SELECT [id] FROM DBO.orders WHERE [STATUS] = 42
SELECT [id] FROM [dbo].[Orders] WHERE [notes] = N'urgent'
SELECT [id] FROM orders WHERE [Id] = 1 ORDER BY [Notes]
SELECT [c].[Id], [o].[Id]
FROM customers AS [c]
JOIN [dbo].[Orders] AS [o]
  ON [o].[customerid] = [c].[id]
SELECT [AuditId] FROM [dbo].[UnqualifiedAudit] WHERE [label] = 7
SELECT [dbo].[Orders].[MissingQualified] FROM orders WHERE [dbo].[Orders].[Id] = 1
UPDATE [o] SET [o].[GhostField] = N'x' FROM [dbo].[Orders] AS [o] WHERE [o].[Id] = 1
",
    );

    let actual = collect_schema_hazards(&query, &schema, SqlDialect::Mssql);
    let expected: Vec<HazardLine> = [
        (1, "unknown-column"),
        (2, "text-compared-to-number"),
        (3, "filter-on-unindexed-column"),
        (4, "order-by-unindexed-column"),
        (8, "filter-on-unindexed-column"),
        (8, "join-on-unindexed-column"),
        (9, "text-compared-to-number"),
        (10, "unknown-column"),
        (11, "unknown-column"),
    ]
    .into_iter()
    .map(|(line, rule)| HazardLine {
        line,
        rule: rule.to_owned(),
    })
    .collect();
    assert_eq!(actual, expected);

    let clean = parse(
        SqlDialect::Mssql,
        "\
SELECT [o].[Id], [o].[LegacyTag], @@ROWCOUNT AS [Cnt]
FROM [dbo].[Orders] AS [o]
WHERE [o].[Status] = N'open'
  AND [o].[Amount] = 100
  AND [o].[IsActive] = 1
  AND [o].[CreatedAt] > DATEADD(day, -7, GETDATE())
  AND [o].[Id] = @OrderId
SELECT [c].[Id], [latest].[Id]
FROM [dbo].[Customers] AS [c]
CROSS APPLY (
    SELECT TOP 1 [o].[Id]
    FROM orders AS [o]
    WHERE [o].[Id] = [c].[Id]
) AS [latest]
",
    );
    assert_eq!(
        collect_schema_hazards(&clean, &schema, SqlDialect::Mssql),
        []
    );
}

#[test]
fn mssql_non_dbo_schema_isolation_and_proc_body_schema_checks() {
    let ddl = parse(
        SqlDialect::Mssql,
        r#"
        CREATE TABLE [dbo].[Orders] ([Id] INT PRIMARY KEY, [DboCode] NVARCHAR(20))
        CREATE TABLE [sales].[Orders] ([Id] INT PRIMARY KEY, [SalesCode] NVARCHAR(20))
        CREATE TABLE [reporting].[Metrics] ([Id] INT PRIMARY KEY, [Label] NVARCHAR(20))
        "#,
    );
    let schema = SqlSchema::build_for_dialect(SqlDialect::Mssql, [ddl.as_slice()]);

    let query = parse(
        SqlDialect::Mssql,
        "\
SELECT [DboCode] FROM orders WHERE [Id] = 1
SELECT [SalesCode] FROM orders WHERE [Id] = 1
SELECT [SalesCode] FROM [sales].[Orders] WHERE [Id] = 1
SELECT [DboCode] FROM [sales].[Orders] WHERE [Id] = 1
SELECT [Label] FROM metrics WHERE [Id] = 1
SELECT [Ghost] FROM [dbo].[Metrics] WHERE [Id] = 1
CREATE PROC [dbo].[CheckProc] (@Id INT)
AS
BEGIN
    SELECT [NoSuchCol] FROM [dbo].[Orders] WHERE [Id] = @Id;
END
",
    );
    let actual = collect_schema_hazards(&query, &schema, SqlDialect::Mssql);
    let expected: Vec<HazardLine> = [
        (2, "unknown-column"),
        (4, "unknown-column"),
        (10, "unknown-column"),
    ]
    .into_iter()
    .map(|(line, rule)| HazardLine {
        line,
        rule: rule.to_owned(),
    })
    .collect();
    assert_eq!(actual, expected);
}

#[test]
fn mssql_function_bodies_check_schema_rules_and_pg_sysname_is_not_text() {
    let mssql_ddl =
        "CREATE TABLE dbo.Orders (Id INT PRIMARY KEY, Status NVARCHAR(20), Label SYSNAME)\n";
    let mssql_funcs = "\
CREATE FUNCTION dbo.F1(@Id INT)
RETURNS TABLE
AS
RETURN (
    SELECT NoSuchCol FROM dbo.Orders WHERE Id = @Id
)
GO
CREATE FUNCTION dbo.F2(@Id INT)
RETURNS INT
AS
BEGIN
    SELECT NoSuchCol FROM dbo.Orders WHERE Id = @Id;
    RETURN 1;
END
GO
CREATE FUNCTION dbo.F3(@Id INT)
RETURNS @t TABLE (Id INT)
AS
BEGIN
    INSERT INTO @t
    SELECT NoSuchCol FROM dbo.Orders WHERE Id = @Id;
    RETURN;
END
GO
SELECT Id FROM dbo.Orders WHERE Id = 1 AND Label = 42
";
    assert_hits_dialect(
        SqlDialect::Mssql,
        mssql_ddl,
        mssql_funcs,
        &[
            (5, "unknown-column"),
            (12, "unknown-column"),
            (21, "unknown-column"),
            (25, "text-compared-to-number"),
        ],
    );

    let pg_ddl = "CREATE TABLE pg_items (id INT PRIMARY KEY, label sysname);\n";
    assert_hits_dialect(
        SqlDialect::Postgresql,
        pg_ddl,
        "SELECT id FROM pg_items WHERE id = 1 AND label = 42;\n",
        &[],
    );
}

#[test]
fn mssql_update_from_same_target_matches_alias_form_hazards() {
    let ddl = "\
CREATE TABLE [dbo].[Customers] ([Id] INT PRIMARY KEY, [Region] NVARCHAR(32) NOT NULL)
CREATE TABLE [dbo].[Orders] (
    [Id] INT PRIMARY KEY,
    [CustomerId] INT NOT NULL,
    [Status] NVARCHAR(32) NOT NULL,
    [Notes] NVARCHAR(64)
)
CREATE INDEX [IX_Orders_Status] ON [dbo].[Orders] ([Status])
";
    let expected_single = &[
        (2, "unknown-column"),
        (4, "filter-on-unindexed-column"),
        (4, "text-compared-to-number"),
        (4, "unknown-column"),
    ];
    for sql in [
        "UPDATE o\nSET GhostField = N'x'\nFROM dbo.Orders AS o\nWHERE Status = 42 OR Notes = N'urgent' OR MissingCol = 1\n",
        "UPDATE dbo.Orders\nSET GhostField = N'x'\nFROM dbo.Orders\nWHERE Status = 42 OR Notes = N'urgent' OR MissingCol = 1\n",
        "UPDATE Orders\nSET GhostField = N'x'\nFROM dbo.Orders\nWHERE Status = 42 OR Notes = N'urgent' OR MissingCol = 1\n",
        "UPDATE dbo.Orders\nSET GhostField = N'x'\nFROM dbo.Orders AS o\nWHERE Status = 42 OR Notes = N'urgent' OR MissingCol = 1\n",
    ] {
        assert_hits_dialect(SqlDialect::Mssql, ddl, sql, expected_single);
    }

    let expected_joined = &[
        (2, "unknown-column"),
        (4, "filter-on-unindexed-column"),
        (4, "join-on-unindexed-column"),
        (5, "filter-on-unindexed-column"),
        (5, "text-compared-to-number"),
    ];
    for sql in [
        "UPDATE o\nSET GhostField = N'x'\nFROM dbo.Orders AS o\nINNER JOIN dbo.Customers AS c ON o.CustomerId = c.Id\nWHERE Status = 42 OR Notes = N'urgent'\n",
        "UPDATE dbo.Orders\nSET GhostField = N'x'\nFROM dbo.Orders\nINNER JOIN dbo.Customers AS c ON dbo.Orders.CustomerId = c.Id\nWHERE Status = 42 OR Notes = N'urgent'\n",
        "UPDATE Orders\nSET GhostField = N'x'\nFROM dbo.Orders\nINNER JOIN dbo.Customers AS c ON Orders.CustomerId = c.Id\nWHERE Status = 42 OR Notes = N'urgent'\n",
        "UPDATE dbo.Orders\nSET GhostField = N'x'\nFROM dbo.Orders AS o\nINNER JOIN dbo.Customers AS c ON o.CustomerId = c.Id\nWHERE Status = 42 OR Notes = N'urgent'\n",
    ] {
        assert_hits_dialect(SqlDialect::Mssql, ddl, sql, expected_joined);
    }
}

#[test]
fn mssql_recursive_cte_and_alter_view_schema_rules() {
    let nodes_ddl = "CREATE TABLE dbo.Nodes (Id INT PRIMARY KEY, ParentId INT)\n";
    let recursive_clean = "\
WITH Nodes (Id, ParentId, Depth) AS (
    SELECT Id, ParentId, 0
    FROM dbo.Nodes
    WHERE Id = 1
    UNION ALL
    SELECT n.Id, n.ParentId, p.Depth + 1
    FROM dbo.Nodes AS n
    JOIN Nodes AS p ON n.Id = p.ParentId
)
SELECT Id, Depth FROM Nodes WHERE Id = 1
";
    assert_hits_dialect(SqlDialect::Mssql, nodes_ddl, recursive_clean, &[]);

    let recursive_real_err = "\
WITH Nodes (Id, ParentId, Depth) AS (
    SELECT Id, ParentId, 0
    FROM dbo.Nodes
    WHERE Id = 1
    UNION ALL
    SELECT n.MissingCol, n.ParentId, p.Depth + 1
    FROM dbo.Nodes AS n
    JOIN Nodes AS p ON n.Id = p.ParentId
)
SELECT Id, Depth FROM Nodes WHERE Id = 1
";
    assert_hits_dialect(
        SqlDialect::Mssql,
        nodes_ddl,
        recursive_real_err,
        &[(6, "unknown-column")],
    );

    let pg_nodes_ddl = "CREATE TABLE nodes (id INT PRIMARY KEY, parent_id INT);\n";
    let pg_non_recursive = "\
WITH nodes (id, parent_id, depth) AS (
    SELECT id, parent_id, 0
    FROM nodes
    WHERE id = 1
    UNION ALL
    SELECT n.id, n.parent_id, p.depth + 1
    FROM nodes AS n
    JOIN nodes AS p ON n.id = p.parent_id
)
SELECT id, depth FROM nodes WHERE id = 1;
";
    assert_hits_dialect(
        SqlDialect::Postgresql,
        pg_nodes_ddl,
        pg_non_recursive,
        &[
            (6, "unknown-column"),
            (8, "filter-on-unindexed-column"),
            (8, "join-on-unindexed-column"),
        ],
    );

    let orders_ddl =
        "CREATE TABLE dbo.Orders (Id INT PRIMARY KEY, Status NVARCHAR(32), Notes NVARCHAR(64))\n";
    let alter_view = "\
ALTER VIEW dbo.ActiveOrders AS
SELECT Id, MissingCol
FROM dbo.Orders
WHERE Status = 42
  AND Notes = N'open'
";
    assert_hits_dialect(
        SqlDialect::Mssql,
        orders_ddl,
        alter_view,
        &[
            (2, "unknown-column"),
            (4, "filter-on-unindexed-column"),
            (4, "text-compared-to-number"),
            (5, "filter-on-unindexed-column"),
        ],
    );

    let mysql_ddl = "CREATE TABLE orders (id INT PRIMARY KEY, status VARCHAR(32), notes TEXT);\n";
    let mysql_alter_view = "ALTER VIEW active_orders AS SELECT id, missing_col FROM orders WHERE status = 42 AND notes = 'open';\n";
    assert_hits_dialect(SqlDialect::Mysql, mysql_ddl, mysql_alter_view, &[]);
}

#[test]
fn mssql_update_from_shadowing_cte_preserves_target_schema_hazards() {
    let ddl = super::mssql_orders_schema();
    let expected_case1 = &[
        (5, "unknown-column"),
        (7, "filter-on-unindexed-column"),
        (8, "text-compared-to-number"),
        (9, "unknown-column"),
        (10, "filter-on-unindexed-column"),
    ];
    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        &super::mssql_shadowing_cte_update_case1("AuditRows"),
        expected_case1,
    );
    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        &super::mssql_shadowing_cte_update_case1("Orders"),
        expected_case1,
    );

    let case3 = |cte: &str| {
        format!(
            "\
WITH {cte} AS (
    SELECT Id, Status, 1 AS CteOnly FROM dbo.Orders WHERE Id = 1
)
UPDATE {cte}
SET CteOnly = 2
FROM dbo.Orders AS src
WHERE CteOnly = 1
   OR src.Notes = N'urgent';
"
        )
    };
    let expected_case3 = &[(8, "filter-on-unindexed-column")];
    assert_hits_dialect(SqlDialect::Mssql, ddl, &case3("OrderCte"), expected_case3);
    assert_hits_dialect(SqlDialect::Mssql, ddl, &case3("Orders"), expected_case3);

    let alias_on_cte = "\
WITH Orders AS (
    SELECT 1 AS CteOnly
)
UPDATE Orders
SET CteOnly = 2
FROM Orders AS Orders
WHERE Orders.CteOnly = 1;
";
    assert_hits_dialect(SqlDialect::Mssql, ddl, alias_on_cte, &[]);

    let alias_on_archive = "\
WITH Orders AS (
    SELECT Id FROM dbo.Audit WHERE Id = 1
)
UPDATE Orders
SET GhostField = N'done'
FROM dbo.OrdersArchive AS Orders
WHERE Orders.Id = 1;
";
    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        alias_on_archive,
        &[(5, "unknown-column")],
    );

    let pg_ddl = "\
CREATE TABLE audit (id INT PRIMARY KEY);
CREATE TABLE orders (id INT PRIMARY KEY, status TEXT NOT NULL);
";
    let pg_update = "\
WITH orders AS (
    SELECT id FROM audit WHERE id = 1
)
UPDATE orders
SET ghost_field = 'done'
FROM orders AS c
WHERE orders.id = c.id;
";
    assert_hits_dialect(
        SqlDialect::Postgresql,
        pg_ddl,
        pg_update,
        &[(5, "unknown-column")],
    );
}

#[test]
fn mssql_cte_scopes_apply_to_insert_delete_and_merge() {
    let ddl = super::mssql_orders_schema();
    let insert_sql = |cte: &str| {
        format!(
            "\
WITH {cte} AS (
    SELECT Id, 1 AS Status, 2 AS Notes, 3 AS CteOnly FROM dbo.Audit WHERE Id = 1
)
INSERT INTO dbo.Audit (Id, OrderId)
SELECT Id, CteOnly
FROM {cte}
WHERE Status = 42 OR Notes = N'urgent' OR CteOnly = 1;
"
        )
    };
    let delete_sql = |cte: &str| {
        format!(
            "\
WITH {cte} AS (
    SELECT Id, 1 AS Status, 2 AS Notes, 3 AS CteOnly FROM dbo.Audit WHERE Id = 1
)
DELETE FROM {cte}
WHERE Status = 42 OR Notes = N'urgent' OR CteOnly = 1;
"
        )
    };
    let merge_sql = |cte: &str| {
        format!(
            "\
WITH {cte} AS (
    SELECT Id, 1 AS Status, 2 AS Notes, 3 AS CteOnly FROM dbo.Audit WHERE Id = 1
)
MERGE dbo.Orders AS target
USING {cte} AS src
ON target.Id = src.CteOnly
WHEN MATCHED AND (src.Status = 42 OR src.Notes = N'urgent') THEN DELETE;
"
        )
    };

    for name in ["AuditRows", "Orders"] {
        assert_hits_dialect(SqlDialect::Mssql, ddl, &insert_sql(name), &[]);
        assert_hits_dialect(SqlDialect::Mssql, ddl, &delete_sql(name), &[]);
        assert_hits_dialect(SqlDialect::Mssql, ddl, &merge_sql(name), &[]);
    }

    let insert_into_cte = "\
WITH Orders AS (
    SELECT Id, 1 AS CteOnly FROM dbo.Audit WHERE Id = 1
)
INSERT INTO Orders (Id, CteOnly)
SELECT Id, CteOnly FROM Orders WHERE Id = 1;
";
    assert_hits_dialect(SqlDialect::Mssql, ddl, insert_into_cte, &[]);

    let insert_into_qualified = "\
WITH Orders AS (
    SELECT Id, 1 AS CteOnly FROM dbo.Audit WHERE Id = 1
)
INSERT INTO dbo.Orders (Id, GhostCol)
SELECT Id, CteOnly FROM Orders WHERE Id = 1;
";
    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        insert_into_qualified,
        &[(4, "unknown-column")],
    );

    let chained_cte_delete = "\
WITH BaseRows AS (
    SELECT Id, 1 AS Status, 2 AS Notes, 3 AS CteOnly FROM dbo.Audit WHERE Id = 1
),
Orders AS (
    SELECT Id, Status, Notes, CteOnly FROM BaseRows
)
DELETE FROM Orders
WHERE Status = 42 OR Notes = N'urgent' OR CteOnly = 1;
";
    assert_hits_dialect(SqlDialect::Mssql, ddl, chained_cte_delete, &[]);

    let pg_ddl = "\
CREATE TABLE audit (id INT PRIMARY KEY);
CREATE TABLE orders (id INT PRIMARY KEY, status TEXT NOT NULL);
CREATE INDEX idx_orders_status ON orders (status);
";
    let pg_delete = "\
WITH orders AS (
    SELECT id, 1 AS status FROM audit WHERE id = 1
)
DELETE FROM orders
WHERE status = 42;
";
    assert_hits_dialect(
        SqlDialect::Postgresql,
        pg_ddl,
        pg_delete,
        &[(5, "text-compared-to-number")],
    );
}

#[test]
fn mssql_inline_tvf_alias_update_and_cross_db_update_schema_rules() {
    let ddl = super::mssql_orders_schema();
    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        super::mssql_tvf_update_sql(false),
        &[],
    );
    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        super::mssql_tvf_update_sql(true),
        &[],
    );

    let expected_cross_db = &[
        (2, "unknown-column"),
        (6, "text-compared-to-number"),
        (7, "unknown-column"),
        (8, "filter-on-unindexed-column"),
    ];
    for src in [
        "StagingDb.dbo.OrdersStaging",
        "StagingDb.dbo.Orders",
        "StagingDb..Orders",
        "Srv.StagingDb.dbo.Orders",
    ] {
        assert_hits_dialect(
            SqlDialect::Mssql,
            ddl,
            &super::mssql_cross_db_update_sql(src),
            expected_cross_db,
        );
    }

    let cross_db_unindexed_notes = "\
UPDATE dbo.Orders
SET GhostField = N'done'
FROM StagingDb.dbo.Orders AS src
WHERE dbo.Orders.Notes = N'urgent'
   OR dbo.Orders.Status = 42
   OR dbo.Orders.MissingCol = 1;
";
    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        cross_db_unindexed_notes,
        &[
            (2, "unknown-column"),
            (4, "filter-on-unindexed-column"),
            (5, "text-compared-to-number"),
            (6, "unknown-column"),
        ],
    );

    let symmetric_three_part_target = "\
UPDATE StagingDb.dbo.Orders
SET GhostField = N'done'
FROM dbo.Orders AS src
WHERE src.Status = 42
   OR src.Notes = N'urgent'
   OR Orders.MissingCol = 1;
";
    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        symmetric_three_part_target,
        &[
            (2, "unknown-column"),
            (4, "text-compared-to-number"),
            (5, "filter-on-unindexed-column"),
            (6, "unknown-column"),
        ],
    );

    let same_three_part_target = "\
UPDATE StagingDb.dbo.Orders
SET GhostField = N'done'
FROM StagingDb..Orders AS src
WHERE Status = 42 OR Notes = N'urgent' OR MissingCol = 1;
";
    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        same_three_part_target,
        &[
            (2, "unknown-column"),
            (4, "filter-on-unindexed-column"),
            (4, "text-compared-to-number"),
            (4, "unknown-column"),
        ],
    );
}

#[test]
fn mssql_delete_target_tables_schema_rules() {
    let ddl = super::mssql_orders_schema();
    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        super::mssql_delete_target_from_audit_sql(),
        &[
            (3, "filter-on-unindexed-column"),
            (5, "text-compared-to-number"),
            (6, "unknown-column"),
            (7, "filter-on-unindexed-column"),
        ],
    );

    let delete_unindexed_notes = "\
DELETE dbo.Orders
FROM dbo.Audit AS a
WHERE a.Id = 1
  AND (dbo.Orders.Notes = N'urgent'
    OR dbo.Orders.Status = 42
    OR dbo.Orders.MissingCol = 1);
";
    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        delete_unindexed_notes,
        &[
            (4, "filter-on-unindexed-column"),
            (5, "text-compared-to-number"),
            (6, "unknown-column"),
        ],
    );

    let delete_same_target = "\
DELETE dbo.Orders
FROM dbo.Orders AS o
WHERE Status = 42 OR Notes = N'urgent' OR MissingCol = 1;
";
    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        delete_same_target,
        &[
            (3, "filter-on-unindexed-column"),
            (3, "text-compared-to-number"),
            (3, "unknown-column"),
        ],
    );

    let expected_shadow_source = &[
        (7, "text-compared-to-number"),
        (8, "filter-on-unindexed-column"),
    ];
    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        &super::mssql_delete_shadowing_cte_source_sql("AuditRows"),
        expected_shadow_source,
    );
    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        &super::mssql_delete_shadowing_cte_source_sql("Orders"),
        expected_shadow_source,
    );

    let delete_cte_target = "\
WITH Orders AS (
    SELECT Id, 1 AS CteOnly FROM dbo.Audit WHERE Id = 1
)
DELETE Orders
FROM dbo.Audit AS a
WHERE a.Id = 1 AND Orders.CteOnly = 1;
";
    assert_hits_dialect(SqlDialect::Mssql, ddl, delete_cte_target, &[]);

    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        super::mssql_delete_tvf_alias_sql(),
        &[],
    );

    for src in ["StagingDb.dbo.Orders", "StagingDb..Orders"] {
        assert_hits_dialect(
            SqlDialect::Mssql,
            ddl,
            &super::mssql_delete_cross_db_sql(src),
            &[(4, "text-compared-to-number")],
        );
    }

    let mysql_ddl = "\
CREATE TABLE audit (id INT PRIMARY KEY);
CREATE TABLE orders (id INT PRIMARY KEY, status VARCHAR(32) NOT NULL);
";
    let mysql_delete = "DELETE orders FROM audit AS a WHERE orders.status = 42;\n";
    assert_hits_dialect(SqlDialect::Mysql, mysql_ddl, mysql_delete, &[]);
}

#[test]
fn mssql_update_variable_assignment_openjson_and_pivot_schema_rules() {
    let ddl = super::mssql_orders_schema();

    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        "UPDATE dbo.Orders\nSET @last_status = Status, Status = N'done'\nWHERE Id = 1;\n",
        &[],
    );
    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        "UPDATE o\nSET @last_status = o.Status, o.Status = N'done'\nFROM dbo.Orders AS o\nWHERE o.Id = 1;\n",
        &[],
    );
    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        "UPDATE dbo.Orders\nSET @last_status = Status = N'done'\nWHERE Id = 1;\n",
        &[],
    );
    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        "UPDATE dbo.Orders\nSET [@not_a_var] = N'done'\nWHERE Id = 1;\n",
        &[(2, "unknown-column")],
    );
    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        "UPDATE dbo.Orders\nSET @last_status = GhostCol\nWHERE Id = 1;\n",
        &[(2, "unknown-column")],
    );
    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        "\
MERGE dbo.Orders AS t
USING dbo.Audit AS s
ON t.Id = s.Id
WHEN MATCHED THEN UPDATE SET @last_status = t.Status, t.Status = N'done';
",
        &[],
    );

    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        super::mssql_openjson_shadow_with_sql(),
        &[],
    );
    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        super::mssql_openjson_shadow_default_sql(),
        &[],
    );
    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        super::mssql_openjson_subquery_sql(),
        &[
            (5, "filter-on-unindexed-column"),
            (6, "text-compared-to-number"),
            (7, "unknown-column"),
        ],
    );
    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        "SELECT o.Id, j.[value]\nFROM dbo.Orders AS o\nCROSS APPLY OPENJSON(o.Notes) AS j\nWHERE o.Id = 1;\n",
        &[],
    );
    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        "SELECT o.Id, j.[value]\nFROM dbo.Orders AS o\nCROSS APPLY OPENJSON(o.GhostCol) AS j\nWHERE o.Id = 1;\n",
        &[(3, "unknown-column")],
    );

    assert_hits_dialect(SqlDialect::Mssql, ddl, super::mssql_pivot_shadow_sql(), &[]);
    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        super::mssql_unpivot_shadow_sql(),
        &[],
    );
    let expected_inner_schema = &[
        (5, "filter-on-unindexed-column"),
        (6, "text-compared-to-number"),
        (7, "unknown-column"),
    ];
    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        super::mssql_pivot_full_sql(),
        expected_inner_schema,
    );
    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        super::mssql_unpivot_full_sql(),
        expected_inner_schema,
    );

    let duck_ddl = "\
CREATE TABLE audit (id INT PRIMARY KEY, order_id INT NOT NULL);
CREATE TABLE orders (id INT PRIMARY KEY, customer_id INT NOT NULL, status VARCHAR NOT NULL, notes VARCHAR);
CREATE INDEX idx_orders_status ON orders (status);
";
    assert_hits_dialect(
        SqlDialect::Duckdb,
        duck_ddl,
        super::duckdb_pivot_invariance_sql(),
        &[],
    );
    assert_hits_dialect(
        SqlDialect::Duckdb,
        duck_ddl,
        super::duckdb_pivot_shadow_sql(),
        &[(7, "unknown-column")],
    );
}

#[test]
fn mssql_merge_actions_chained_vars_apply_scope_pivot_and_tvf_schema_rules() {
    let ddl = super::mssql_orders_schema();

    let merge_update_checks = "\
MERGE dbo.Orders AS t
USING dbo.Orders AS s
ON t.Id = s.Id
WHEN MATCHED THEN
    UPDATE SET
        t.GhostTarget = N'done',
        t.Status = s.GhostSource,
        t.Notes = CASE WHEN s.Notes = 42 THEN N'a' ELSE N'b' END;
";
    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        merge_update_checks,
        &[
            (6, "unknown-column"),
            (7, "unknown-column"),
            (8, "text-compared-to-number"),
        ],
    );

    let merge_var_cases: &[(&str, &[(u32, &str)])] = &[
        (
            "\
MERGE dbo.Orders AS t
USING dbo.Audit AS s
ON t.Id = s.Id
WHEN MATCHED THEN
    UPDATE SET @last_status = t.GhostCol;
",
            &[(5, "unknown-column")],
        ),
        (
            "\
MERGE dbo.Orders AS t
USING dbo.Audit AS s
ON t.Id = s.Id
WHEN MATCHED THEN
    UPDATE SET [@not_a_var] = N'done';
",
            &[(5, "unknown-column")],
        ),
        (
            super::MSSQL_MERGE_INSERT_SUBQUERY_SQL,
            &[(5, "unknown-column"), (9, "unknown-column")],
        ),
        (
            "\
WITH Orders AS (
    SELECT Id, 1 AS CteOnly FROM dbo.Audit WHERE Id = 1
)
MERGE Orders AS t
USING dbo.Audit AS s
ON t.Id = s.Id
WHEN MATCHED THEN
    UPDATE SET t.CteOnly = s.OrderId
WHEN NOT MATCHED THEN
    INSERT (Id, CteOnly) VALUES (s.Id, s.OrderId);
",
            &[],
        ),
        (
            "\
MERGE dbo.Orders AS t
USING dbo.Audit AS s
ON t.Id = s.Id
WHEN MATCHED THEN
    UPDATE SET @last_status = t.Status = 42;
",
            &[],
        ),
        (
            "\
MERGE dbo.Orders AS t
USING dbo.Audit AS s
ON t.Id = s.Id
WHEN MATCHED THEN
    UPDATE SET @last_status = OrderId = 1;
",
            &[(5, "unknown-column")],
        ),
    ];
    for &(sql, expected) in merge_var_cases {
        assert_hits_dialect(SqlDialect::Mssql, ddl, sql, expected);
    }

    let apply_and_chained_cases: &[(&str, &[(u32, &str)])] = &[
        (
            "\
SELECT o.Id, j.[value]
FROM dbo.Orders AS o
CROSS APPLY OPENJSON(GhostCol) AS j
WHERE o.Id = 1;
",
            &[(3, "unknown-column")],
        ),
        (
            "\
SELECT o.Id, j.[value]
FROM dbo.Orders AS o
CROSS APPLY OPENJSON(CASE WHEN Notes = 42 THEN Notes END) AS j
WHERE o.Id = 1;
",
            &[(3, "text-compared-to-number")],
        ),
        (
            "\
SELECT o.Id
FROM dbo.Orders AS o
WHERE EXISTS (
    SELECT 1
    FROM dbo.Audit AS a
    CROSS APPLY OPENJSON(o.GhostCol) AS o
    WHERE o.[value] = N'x'
);
",
            &[(6, "unknown-column")],
        ),
        (
            "\
SELECT o.Id, x.v
FROM dbo.Orders AS o
CROSS APPLY (SELECT GhostCol AS v) AS x
WHERE o.Id = 1;
",
            &[(3, "unknown-column")],
        ),
        (
            "\
SELECT o.Id, j.[value]
FROM dbo.Orders AS o
CROSS APPLY OPENJSON(Notes) AS j
WHERE o.Id = 1;
",
            &[],
        ),
        (
            "\
UPDATE dbo.Orders
SET @last_status = Status = 42
WHERE Id = 1;
",
            &[],
        ),
        (
            "\
UPDATE o
SET @x = OrderId = 1
FROM dbo.Orders AS o
INNER JOIN dbo.Audit AS a ON a.OrderId = o.Id
WHERE o.Id = 1;
",
            &[
                (2, "unknown-column"),
                (4, "filter-on-unindexed-column"),
                (4, "join-on-unindexed-column"),
            ],
        ),
        (
            "\
UPDATE dbo.Orders
SET @last_status = Status = GhostCol
WHERE Id = 1;
",
            &[(2, "unknown-column")],
        ),
        (
            "\
UPDATE dbo.Orders
SET @a = @b = Status = 42
WHERE Id = 1;
",
            &[],
        ),
    ];
    for &(sql, expected) in apply_and_chained_cases {
        assert_hits_dialect(SqlDialect::Mssql, ddl, sql, expected);
    }

    let pivot_and_tvf_cases: &[(&str, &[(u32, &str)])] = &[
        (
            "\
SELECT p.CustomerId, p.[Open]
FROM dbo.Orders
PIVOT (COUNT(GhostCol)
    FOR GhostStatus IN ([Open], [Closed])) AS p
WHERE p.CustomerId = 1;
",
            &[(3, "unknown-column"), (4, "unknown-column")],
        ),
        (
            "\
SELECT u.Id, u.Val
FROM dbo.Orders
UNPIVOT (Val FOR ColName IN (
    GhostA,
    GhostB
)) AS u
WHERE u.Id = 1;
",
            &[(4, "unknown-column"), (5, "unknown-column")],
        ),
        (
            "\
SELECT p.CustomerId, p.[Open]
FROM dbo.Orders
PIVOT (COUNT(Id) FOR Status IN ([Open], [Closed])) AS p
WHERE p.CustomerId = 1;
",
            &[],
        ),
        (
            "\
SELECT u.Id, u.Val
FROM dbo.Orders
UNPIVOT (Val FOR ColName IN (Status, Notes)) AS u
WHERE u.Id = 1;
",
            &[],
        ),
        (
            "\
WITH Orders AS (
    SELECT Id, 1 AS CteCol, 2 AS CteStatus FROM dbo.Audit WHERE Id = 1
)
SELECT p.Id
FROM Orders
PIVOT (COUNT(CteCol) FOR CteStatus IN ([1], [2])) AS p
WHERE p.Id = 1;
",
            &[],
        ),
        (
            "\
SELECT o.Id, s.[value]
FROM dbo.Orders AS o
CROSS APPLY STRING_SPLIT(o.GhostCol, N',') AS s
WHERE o.Id = 1;
",
            &[(3, "unknown-column")],
        ),
        (
            "\
SELECT o.Id, s.[value]
FROM dbo.Orders AS o
CROSS APPLY STRING_SPLIT(GhostCol, N',') AS s
WHERE o.Id = 1;
",
            &[(3, "unknown-column")],
        ),
        (
            super::MSSQL_TVF_SUBQUERY_SQL,
            &[
                (5, "filter-on-unindexed-column"),
                (6, "text-compared-to-number"),
                (7, "unknown-column"),
            ],
        ),
        (super::MSSQL_TABLE_HINT_DIRECT_SQL, &[]),
        (super::MSSQL_TABLE_HINT_SUBQUERY_SQL, &[]),
        (
            "\
SELECT o.Id
FROM dbo.Orders AS o
WHERE EXISTS (
    SELECT 1
    FROM dbo.Audit (NOLOCK, READPAST) AS a
    WHERE a.Id = 1
);
",
            &[],
        ),
        (
            "\
SELECT o.Id
FROM dbo.Orders AS o
WHERE EXISTS (
    SELECT 1
    FROM dbo.Audit (INDEX(IX_Orders_Status)) AS a
    WHERE a.Id = 1
);
",
            &[],
        ),
        (
            "\
SELECT o.Id
FROM dbo.Orders AS o
WHERE EXISTS (
    SELECT 1
    FROM dbo.Audit (INDEX = 0) AS a
    WHERE a.Id = 1
);
",
            &[],
        ),
    ];
    for &(sql, expected) in pivot_and_tvf_cases {
        assert_hits_dialect(SqlDialect::Mssql, ddl, sql, expected);
    }

    let pg_ddl = "\
CREATE TABLE audit (id INT PRIMARY KEY, order_id INT NOT NULL);
CREATE TABLE orders (id INT PRIMARY KEY, status TEXT NOT NULL);
";
    let pg_merge = "\
MERGE INTO orders AS t
USING audit AS s
ON t.id = s.id
WHEN MATCHED THEN UPDATE SET ghost_target = 'done', status = s.ghost_source;
";
    assert_hits_dialect(SqlDialect::Postgresql, pg_ddl, pg_merge, &[]);

    let pg_tvf = "\
SELECT f.val
FROM get_items((SELECT id FROM orders WHERE status = 42 OR missing_col = 1)) AS f
WHERE f.val = 1;
";
    assert_hits_dialect(SqlDialect::Postgresql, pg_ddl, pg_tvf, &[]);
}

#[test]
fn mssql_bare_hints_nested_joins_merge_clause_and_values_scoping() {
    let check = |sql: &str, expected: &[(u32, &str)]| {
        assert_hits_dialect(
            SqlDialect::Mssql,
            super::mssql_orders_schema(),
            sql,
            expected,
        );
    };

    check(
        "\
SELECT p.CustomerId, p.[Open]
FROM dbo.Orders (NOLOCK)
PIVOT (COUNT(GhostCol)
    FOR GhostStatus IN ([Open], [Closed])) AS p
WHERE p.CustomerId = 1;
",
        &[(3, "unknown-column"), (4, "unknown-column")],
    );
    check(
        "\
SELECT u.Id, u.Val
FROM dbo.Orders (NOLOCK)
UNPIVOT (Val FOR ColName IN (
    GhostA,
    GhostB
)) AS u
WHERE u.Id = 1;
",
        &[(4, "unknown-column"), (5, "unknown-column")],
    );
    check(
        "\
SELECT o.Id, o.GhostCol
FROM dbo.Orders (NOLOCK) AS o
WHERE o.Status = 42
   OR o.Notes = N'urgent';
",
        &[
            (1, "unknown-column"),
            (3, "text-compared-to-number"),
            (4, "filter-on-unindexed-column"),
        ],
    );
    check(
        "\
SELECT o.Id
FROM dbo.Orders AS o
WHERE EXISTS (
    SELECT 1
    FROM dbo.Audit (NOLOCK) AS a
    WHERE a.GhostCol = 1
);
",
        &[(6, "unknown-column")],
    );
    check(
        "\
MERGE dbo.Orders (HOLDLOCK)
USING dbo.Audit AS s
ON dbo.Orders.Id = s.OrderId
WHEN MATCHED AND dbo.Orders.GhostPred = 1 THEN
    UPDATE SET GhostTarget = N'x';
",
        &[
            (3, "filter-on-unindexed-column"),
            (3, "join-on-unindexed-column"),
            (4, "unknown-column"),
            (5, "unknown-column"),
        ],
    );
    check(
        super::MSSQL_MERGE_BARE_HINTS_SELF_SQL,
        &[
            (3, "filter-on-unindexed-column"),
            (3, "join-on-unindexed-column"),
            (6, "unknown-column"),
        ],
    );
    check(
        "UPDATE dbo.Orders (ROWLOCK)\nSET GhostTarget = N'x'\nWHERE Id = 1;\n",
        &[(2, "unknown-column")],
    );
    check(
        "UPDATE o\nSET GhostTarget = N'x'\nFROM dbo.Orders (ROWLOCK) AS o\nWHERE o.Id = 1;\n",
        &[(2, "unknown-column")],
    );
    check(
        "DELETE FROM dbo.Orders (ROWLOCK)\nWHERE GhostCol = 1;\n",
        &[(2, "unknown-column")],
    );
    check(
        "\
SELECT o.Id
FROM dbo.Orders AS o
WHERE EXISTS (
    SELECT 1
    FROM dbo.Audit (FORCE_ANN_ONLY) AS a
    WHERE a.Id = 1
);
",
        &[],
    );
    check(
        "\
SELECT o.Id
FROM dbo.Orders AS o
WHERE EXISTS (
    SELECT 1
    FROM dbo.Audit (FORCE_ANN_ONLY) AS a
    WHERE a.GhostCol = 1
);
",
        &[(6, "unknown-column")],
    );
    check(
        "\
SELECT src.Id, j.[value]
FROM (SELECT Id FROM dbo.Audit WHERE Id = 1) AS src
LEFT JOIN (dbo.Orders AS o
    CROSS APPLY OPENJSON(CASE WHEN Notes = 42 THEN N'[]' ELSE Notes END) AS j)
ON o.Id = src.Id
WHERE o.Id = 1;
",
        &[(4, "text-compared-to-number")],
    );
    check(
        "\
SELECT o.Id, j.[value]
FROM dbo.Orders AS o
LEFT JOIN (dbo.Audit AS a
    CROSS APPLY OPENJSON(Notes) AS j)
ON a.OrderId = o.Id
WHERE o.Id = 1;
",
        &[
            (4, "unknown-column"),
            (5, "filter-on-unindexed-column"),
            (5, "join-on-unindexed-column"),
        ],
    );
    check(
        "\
SELECT o.Id, j.[value]
FROM dbo.Orders AS o
CROSS APPLY (dbo.Audit AS a
    CROSS APPLY OPENJSON(Notes) AS j)
WHERE o.Id = 1;
",
        &[],
    );
    check(
        "\
MERGE dbo.Orders AS t
USING (SELECT Id FROM dbo.Audit WHERE Id = 1) AS s
ON t.Id = s.Id
WHEN NOT MATCHED BY SOURCE
    AND Notes = N'stale'
    AND Status = 42
    AND GhostPred = 1
THEN UPDATE SET Status = CASE
    WHEN Notes = 42 THEN N'x'
    ELSE GhostRhs
END;
",
        &[
            (6, "text-compared-to-number"),
            (7, "unknown-column"),
            (9, "text-compared-to-number"),
            (10, "unknown-column"),
        ],
    );
    check(
        "\
MERGE dbo.Orders AS t
USING (SELECT Id FROM dbo.Audit WHERE Id = 1) AS s
ON t.Id = s.Id
WHEN NOT MATCHED BY SOURCE
    AND Notes = N'stale'
THEN DELETE;
",
        &[(5, "filter-on-unindexed-column")],
    );
    check(
        "\
WITH TargetCte AS (
    SELECT Id, CustomerId, Status FROM dbo.Orders WHERE Id = 1
)
MERGE TargetCte AS t
USING dbo.Customers AS s
ON t.CustomerId = s.Id
WHEN NOT MATCHED BY TARGET
    AND Region = 42
    AND GhostPred = 1
THEN INSERT (Id, CustomerId, Status)
VALUES (Id, Id, CASE
    WHEN Region = 42 THEN N'a'
    ELSE GhostVal
END);
",
        &[
            (8, "filter-on-unindexed-column"),
            (8, "text-compared-to-number"),
            (9, "unknown-column"),
            (12, "text-compared-to-number"),
            (13, "unknown-column"),
        ],
    );
    check(
        "\
MERGE dbo.Orders AS t
USING dbo.Customers AS s
ON t.Id = s.Id
WHEN NOT MATCHED BY TARGET
    AND GhostPred = 1
THEN INSERT (Id, CustomerId, Status, Notes)
VALUES (s.Id, s.Id, N'new', GhostVal);
",
        &[(5, "unknown-column"), (7, "unknown-column")],
    );
    check(
        super::MSSQL_CROSS_APPLY_VALUES_SQL,
        &[(4, "unknown-column"), (5, "text-compared-to-number")],
    );
    check(
        super::MSSQL_MERGE_USING_VALUES_SUBQUERY_SQL,
        &[(5, "text-compared-to-number"), (6, "unknown-column")],
    );

    let pg_ddl =
        "CREATE TABLE orders (id INT PRIMARY KEY, status TEXT NOT NULL, notes TEXT NOT NULL);";
    assert_hits_dialect(
        SqlDialect::Postgresql,
        pg_ddl,
        "SELECT o.ghost FROM orders(nolock) AS o WHERE o.status = 42;",
        &[],
    );
    assert_hits_dialect(
        SqlDialect::Postgresql,
        pg_ddl,
        "SELECT o.id, v.val FROM orders AS o CROSS JOIN LATERAL (VALUES (o.ghost_col), (CASE WHEN o.notes = 42 THEN 'a' ELSE 'b' END)) AS v(val) WHERE o.id = 1;",
        &[],
    );
}

#[test]
fn mssql_subquery_values_apply_nested_joins_and_niladic_keywords() {
    let check = |sql: &str, expected: &[(u32, &str)]| {
        assert_hits_dialect(
            SqlDialect::Mssql,
            super::mssql_orders_schema(),
            sql,
            expected,
        );
    };

    check(
        super::MSSQL_APPLY_SELECT_VALUES_SQL,
        &[(6, "unknown-column"), (7, "text-compared-to-number")],
    );
    check(
        super::MSSQL_SCALAR_SUBQUERY_VALUES_SQL,
        &[(4, "unknown-column"), (5, "text-compared-to-number")],
    );
    check(
        super::MSSQL_EXISTS_VALUES_SQL,
        &[(6, "unknown-column"), (7, "text-compared-to-number")],
    );
    check(super::MSSQL_UNCORRELATED_VALUES_SQL, &[]);
    check(
        super::MSSQL_APPLY_NESTED_LEADING_SELECT_SQL,
        &[
            (4, "unknown-column"),
            (5, "filter-on-unindexed-column"),
            (5, "join-on-unindexed-column"),
        ],
    );
    check(
        super::MSSQL_APPLY_NESTED_LEADING_VALUES_SQL,
        &[
            (4, "unknown-column"),
            (5, "filter-on-unindexed-column"),
            (5, "join-on-unindexed-column"),
        ],
    );
    check(
        super::MSSQL_APPLY_NESTED_JOINED_SELECT_SQL,
        &[
            (5, "filter-on-unindexed-column"),
            (5, "join-on-unindexed-column"),
            (5, "unknown-column"),
        ],
    );
    check(
        "\
SELECT o.Id
FROM dbo.Orders AS o
WHERE EXISTS (
    SELECT 1
    FROM (SELECT o.GhostCol AS x) AS d
    WHERE d.x = 1
);
",
        &[],
    );
    check(
        "UPDATE dbo.Orders SET Status = DEFAULT WHERE Id = 1;\n",
        &[],
    );
    check(
        "\
MERGE dbo.Orders AS t
USING (SELECT Id FROM dbo.Audit WHERE Id = 1) AS s
ON t.Id = s.Id
WHEN NOT MATCHED BY SOURCE THEN
    UPDATE SET Status = DEFAULT;
",
        &[],
    );
    for niladic in ["SYSTEM_USER", "CURRENT_USER", "SESSION_USER", "USER"] {
        let merge_sql = format!(
            "\
MERGE dbo.Orders AS t
USING dbo.Customers AS s
ON t.Id = s.Id
WHEN NOT MATCHED BY TARGET THEN
    INSERT (Id, CustomerId, Status)
    VALUES (s.Id, s.Id, {niladic});
"
        );
        check(&merge_sql, &[]);
    }
    check(
        "UPDATE dbo.Orders SET Status = [DEFAULT] WHERE Id = 1;\n",
        &[(1, "unknown-column")],
    );
    check(
        "UPDATE dbo.Orders SET Status = [USER] WHERE Id = 1;\n",
        &[(1, "unknown-column")],
    );

    let pg_ddl =
        "CREATE TABLE orders (id INT PRIMARY KEY, status TEXT NOT NULL, notes TEXT NOT NULL);";
    assert_hits_dialect(
        SqlDialect::Postgresql,
        pg_ddl,
        "UPDATE orders SET status = DEFAULT WHERE id = 1;\n",
        &[(1, "unknown-column")],
    );
    assert_hits_dialect(
        SqlDialect::Postgresql,
        pg_ddl,
        "SELECT o.id FROM orders AS o WHERE EXISTS (SELECT 1 FROM (VALUES (o.ghost_col)) AS v(val) WHERE v.val = 1);\n",
        &[],
    );
}

#[test]
fn mssql_niladic_keywords_do_not_satisfy_composite_index_prefix() {
    let ddl = "\
CREATE TABLE [dbo].[Logs] (
    [Id] INT PRIMARY KEY,
    [User] NVARCHAR(64) NOT NULL,
    [Status] NVARCHAR(32) NOT NULL
)
CREATE INDEX [IX_Logs_User_Status] ON [dbo].[Logs] ([User], [Status])
CREATE TABLE [dbo].[Events] (
    [Id] INT PRIMARY KEY,
    [System_User] NVARCHAR(64) NOT NULL,
    [Status] NVARCHAR(32) NOT NULL
)
CREATE INDEX [IX_Events_SystemUser_Status] ON [dbo].[Events] ([System_User], [Status])
CREATE TABLE [dbo].[Orders] (
    [Id] INT PRIMARY KEY,
    [Status] NVARCHAR(32) NOT NULL
)
CREATE INDEX [IX_Orders_Status] ON [dbo].[Orders] ([Status])
";
    let check = |sql: &str, expected: &[(u32, &str)]| {
        assert_hits_dialect(SqlDialect::Mssql, ddl, sql, expected);
    };

    check(
        "SELECT Id FROM dbo.Logs WHERE USER = N'dbo' AND Status = N'open';\n",
        &[(1, "filter-on-unindexed-column")],
    );
    check(
        "SELECT Id FROM dbo.Logs WHERE USER = N'dbo' ORDER BY Status;\n",
        &[(1, "order-by-unindexed-column")],
    );
    check(
        "SELECT Id FROM dbo.Logs WHERE Id > 0 ORDER BY USER, Status;\n",
        &[(1, "order-by-unindexed-column")],
    );
    check(
        "SELECT l.Id FROM dbo.Orders AS o INNER JOIN dbo.Logs AS l ON USER = N'dbo' AND l.Status = o.Status WHERE o.Id = 1;\n",
        &[
            (1, "filter-on-unindexed-column"),
            (1, "join-on-unindexed-column"),
        ],
    );
    check(
        "SELECT Id FROM dbo.Logs WHERE [User] = N'dbo' AND Status = N'open';\n",
        &[],
    );
    check(
        "SELECT Id FROM dbo.Events WHERE SYSTEM_USER = N'dbo' AND Status = N'open';\n",
        &[(1, "filter-on-unindexed-column")],
    );
    check(
        "SELECT Id FROM dbo.Events WHERE [System_User] = N'dbo' AND Status = N'open';\n",
        &[],
    );
    check("SELECT Id FROM dbo.Logs WHERE Id = 1 AND USER = 42;\n", &[]);
    check(
        "SELECT Id FROM dbo.Logs WHERE Id = 1 AND [User] = 42;\n",
        &[(1, "text-compared-to-number")],
    );

    let pg_ddl = "\
CREATE TABLE logs (id INT PRIMARY KEY, system_user TEXT NOT NULL, status TEXT NOT NULL);
CREATE INDEX ix_logs_su_status ON logs (system_user, status);
";
    assert_hits_dialect(
        SqlDialect::Postgresql,
        pg_ddl,
        "SELECT id FROM logs WHERE system_user = 'dbo' AND status = 'open';\n",
        &[],
    );
}

#[test]
fn mssql_variable_property_access_not_treated_as_table_column_in_schema_rules() {
    let ddl = "\
CREATE TABLE [dbo].[@g] (
    [Id] INT PRIMARY KEY,
    [STSrid] NVARCHAR(32) NOT NULL,
    [Status] NVARCHAR(32) NOT NULL
);
CREATE INDEX [IX_AtG_Srid_Status] ON [dbo].[@g] ([STSrid], [Status]);
";
    let check = |sql: &str, expected: &[(u32, &str)]| {
        let details = Sql::with_dialect(SqlDialect::Mssql)
            .lower_with_details(&RepoPath::new("queries/test.sql").unwrap(), sql)
            .unwrap();
        assert!(
            details.rejected_statements.is_empty(),
            "unexpected rejected MSSQL statement in:\n{sql}"
        );
        assert_hits_dialect(SqlDialect::Mssql, ddl, sql, expected);
    };

    check(
        "SELECT Id FROM dbo.[@g] WHERE @g.STSrid = N'4326' AND Status = N'open';\n",
        &[(1, "filter-on-unindexed-column")],
    );
    check(
        "SELECT Id FROM dbo.[@g] WHERE Id = 1 AND @g.STSrid = 4326;\n",
        &[],
    );
    check(
        "SELECT Id FROM dbo.[@g] WHERE Id = 1 AND @g.Lat = 4326;\n",
        &[],
    );
    check(
        "SELECT Id FROM dbo.[@g] WHERE [@g].STSrid = 4326 AND Status = N'open';\n",
        &[(1, "text-compared-to-number")],
    );
    check(
        "SELECT Id FROM dbo.[@g] WHERE Id = 1 AND (@g).Lat = N'x';\n",
        &[],
    );
    check(
        "SELECT Id FROM dbo.[@g] WHERE Id = 1 AND ([@g]).Lat = N'x';\n",
        &[(1, "unknown-column")],
    );
    let generic_ddl = "CREATE TABLE \"@g\" (id INT PRIMARY KEY, srid TEXT NOT NULL, status TEXT NOT NULL);\nCREATE INDEX ix_g ON \"@g\" (srid, status);\n";
    let generic_sql = "SELECT id FROM \"@g\" WHERE @g.srid = 4326 AND status = 'open';\n";
    let generic_details = Sql::with_dialect(SqlDialect::Generic)
        .lower_with_details(&RepoPath::new("queries/test.sql").unwrap(), generic_sql)
        .unwrap();
    assert!(generic_details.rejected_statements.is_empty());
    assert_hits_dialect(
        SqlDialect::Generic,
        generic_ddl,
        generic_sql,
        &[(1, "text-compared-to-number")],
    );
}

#[test]
fn guarded_mssql_storage_options_register_table() {
    let ddl = "IF NOT EXISTS (SELECT 1 FROM sys.tables WHERE name='Items')
CREATE TABLE [dbo].[Items] ([Id] INT, CONSTRAINT [PK_Items] PRIMARY KEY CLUSTERED ([Id] ASC) WITH (PAD_INDEX = OFF) ON [PRIMARY]) ON [PRIMARY]";
    assert_hits_dialect(
        SqlDialect::Mssql,
        ddl,
        "SELECT Missing FROM dbo.Items;",
        &[(1, "unknown-column")],
    );
}

fn mssql_scope_hazards(files: &[(&str, &str)]) -> Vec<(String, u32, String)> {
    let sql = Sql::new();
    let artifacts = files
        .iter()
        .map(|&(path, source)| {
            let lowered = sql
                .lower(
                    &RepoPath::new(path).expect("valid path"),
                    source,
                    Some("mssql"),
                )
                .expect("mssql file lowers");
            FileScopeArtifact {
                path: path.to_owned(),
                source_set: lowered.source_set,
                artifact: lowered.scope_artifact.expect("scope artifact"),
            }
        })
        .collect();
    let scope = sql
        .analyze_scope("", Some("mssql"), artifacts)
        .expect("mssql scope analysis succeeds");
    scope
        .extra_hazards
        .into_iter()
        .flat_map(|file| {
            file.hazard_lines
                .into_iter()
                .map(move |hit| (file.path.clone(), hit.line, hit.rule))
        })
        .collect()
}

const ROUTINE_HEADERS: [&str; 9] = [
    "CREATE PROCEDURE dbo.Reset AS",
    "ALTER PROCEDURE dbo.Reset AS",
    "CREATE OR ALTER PROCEDURE dbo.Reset AS",
    "CREATE FUNCTION dbo.Reset() RETURNS INT AS",
    "ALTER FUNCTION dbo.Reset() RETURNS INT AS",
    "CREATE OR ALTER FUNCTION dbo.Reset() RETURNS INT AS",
    "CREATE TRIGGER dbo.Reset ON dbo.x AFTER INSERT AS",
    "ALTER TRIGGER dbo.Reset ON dbo.x AFTER INSERT AS",
    "CREATE OR ALTER TRIGGER dbo.Reset ON dbo.x AFTER INSERT AS",
];

const ORDERS_SCHEMA: &str = "CREATE TABLE dbo.orders (id INT PRIMARY KEY, name VARCHAR(100));\n";

fn hazards_with_ddl_file(query: &str, ddl_file: &str) -> Vec<(String, u32, String)> {
    let mut hits = mssql_scope_hazards(&[
        ("db/a_schema.sql", ORDERS_SCHEMA),
        ("db/q.sql", query),
        ("db/z_ddl.sql", ddl_file),
    ]);
    hits.sort();
    hits
}

fn query_hits(line: u32, rules: &[&str]) -> Vec<(String, u32, String)> {
    rules
        .iter()
        .map(|rule| ("db/q.sql".to_owned(), line, (*rule).to_owned()))
        .collect()
}

#[test]
fn mssql_routine_body_ddl_never_changes_the_schema_seen_by_other_files() {
    let query = "SELECT missing FROM dbo.orders WHERE name = 42;\n";
    let expected = query_hits(
        1,
        &[
            "filter-on-unindexed-column",
            "text-compared-to-number",
            "unknown-column",
        ],
    );
    assert_eq!(
        hazards_with_ddl_file(query, "DROP TABLE dbo.orders;\n"),
        Vec::new(),
        "top-level DROP TABLE removes the table"
    );
    for header in ROUTINE_HEADERS {
        let routine = format!("{header}\nBEGIN\n  DROP TABLE dbo.orders;\n  RETURN 1;\nEND\nGO\n");
        assert_eq!(hazards_with_ddl_file(query, &routine), expected, "{header}");
    }
}

#[test]
fn mssql_routine_body_that_recreates_a_table_adds_no_false_unknown_column() {
    let query = "SELECT name FROM dbo.orders WHERE id = 1;\n";
    let recreate = "DROP TABLE dbo.orders;\nCREATE TABLE dbo.orders (id INT PRIMARY KEY);\n";
    assert_eq!(
        hazards_with_ddl_file(query, recreate),
        query_hits(1, &["unknown-column"]),
        "top-level recreation narrows the table"
    );
    for header in ROUTINE_HEADERS {
        let routine = format!("{header}\nBEGIN\n{recreate}  RETURN 1;\nEND\nGO\n");
        assert_eq!(
            hazards_with_ddl_file(query, &routine),
            Vec::new(),
            "{header}"
        );
    }
}
