use std::collections::BTreeSet;

use codeint_lang_sql::{SQL_HAZARD_RULES, Sql, SqlDialect, hazard_line_rules};
use codeint_model::{HazardLine, LanguagePlugin, RepoPath};

fn repo_path(path: &str) -> RepoPath {
    RepoPath::new(path).unwrap()
}

fn hazards_for(dialect: SqlDialect, sql: &str) -> Vec<HazardLine> {
    Sql::with_dialect(dialect)
        .lower(&repo_path("query.sql"), sql, None)
        .unwrap_or_else(|err| panic!("failed to lower SQL ({dialect}): {err}"))
        .hazard_lines
}

fn rule_lines(dialect: SqlDialect, sql: &str, rule: &str) -> Vec<u32> {
    hazards_for(dialect, sql)
        .into_iter()
        .filter(|h| h.rule == rule)
        .map(|h| h.line)
        .collect()
}

fn check_rule(dialect: SqlDialect, rule: &str, hits: &[(&str, &[u32])], misses: &[&str]) {
    for &(sql, expected) in hits {
        let got = rule_lines(dialect, sql, rule);
        assert_eq!(got, expected, "rule {rule} ({dialect}) mismatch on:\n{sql}");
    }
    for &sql in misses {
        let got = rule_lines(dialect, sql, rule);
        assert!(
            got.is_empty(),
            "rule {rule} ({dialect}) unexpectedly matched at {got:?} on:\n{sql}"
        );
    }
}

#[test]
fn plugin_advertises_all_32_unique_hazard_rules_and_skips_rejected_statements() {
    let sql = Sql::new();
    assert!(sql.has_hazard_rules());
    let listed = sql.hazard_rules();
    let exported: Vec<String> = hazard_line_rules().map(str::to_owned).collect();
    assert_eq!(listed, exported);
    assert_eq!(SQL_HAZARD_RULES.len(), 32);
    let unique: BTreeSet<&str> = SQL_HAZARD_RULES.iter().copied().collect();
    assert_eq!(unique.len(), 32);
    for schema_rule in [
        "unknown-column",
        "text-compared-to-number",
        "filter-on-unindexed-column",
        "order-by-unindexed-column",
        "join-on-unindexed-column",
    ] {
        assert!(unique.contains(schema_rule));
    }

    let mixed = "\
SELECT * FROM users WHERE id = 1;

NOT VALID SQL SELECT * FROM users DELETE FROM users DROP TABLE users;

TRUNCATE TABLE logs;
";
    let out = sql
        .lower_with_details(&repo_path("mixed.sql"), mixed)
        .unwrap();
    assert_eq!(out.rejected_statements.len(), 1);
    assert_eq!(out.rejected_statements[0].line, 3);
    let pairs: Vec<(u32, &str)> = out
        .file_model
        .hazard_lines
        .iter()
        .map(|h| (h.line, h.rule.as_str()))
        .collect();
    assert_eq!(pairs, [(1, "select-star"), (5, "truncate")]);
}

#[test]
fn select_projection_and_set_operation_rules() {
    let g = SqlDialect::Generic;
    check_rule(
        g,
        "select-star",
        &[
            ("SELECT *\nFROM users\nWHERE id = 1;", &[1]),
            ("SELECT\n  u.*\nFROM users u\nWHERE u.id = 1;", &[2]),
            (
                "SELECT id\nFROM users\nWHERE id IN (\n  SELECT * FROM admins\n);",
                &[4],
            ),
        ],
        &[
            "SELECT COUNT(*) FROM users WHERE active = true;",
            "SELECT id FROM users u WHERE EXISTS (SELECT * FROM orders o WHERE o.id = 1);",
            "SELECT id, name FROM users WHERE id = 1;",
            "-- SELECT * FROM users\nSELECT 'SELECT * FROM users' FROM dual WHERE 1 < 2;",
        ],
    );
    check_rule(
        g,
        "subquery-in-select-list",
        &[
            (
                "SELECT\n  u.id,\n  (\n    SELECT COUNT(*) FROM orders o WHERE o.id = 1\n  ) AS cnt\nFROM users u\nWHERE u.active = true;",
                &[4],
            ),
            (
                "SELECT u.id,\n  COALESCE((SELECT MAX(total) FROM orders), 0)\nFROM users u\nWHERE u.id = 1;",
                &[2],
            ),
        ],
        &[
            "SELECT sub.id FROM (SELECT id FROM users WHERE active = true) sub WHERE sub.id > 0;",
            "SELECT id FROM users WHERE id IN (SELECT user_id FROM orders WHERE total > 10);",
            "-- SELECT (SELECT 1)\nSELECT '(SELECT 1)' FROM users WHERE id = 1;",
        ],
    );
    check_rule(
        g,
        "union-without-all",
        &[
            (
                "SELECT id FROM users WHERE active = true\nUNION\nSELECT id FROM archived_users WHERE active = true;",
                &[2],
            ),
            (
                "SELECT id FROM a WHERE x = 1\nUNION ALL\nSELECT id FROM b WHERE x = 1\nUNION DISTINCT\nSELECT id FROM c WHERE x = 1;",
                &[4],
            ),
        ],
        &[
            "SELECT id FROM a WHERE x = 1 UNION ALL SELECT id FROM b WHERE x = 1;",
            "SELECT id FROM a WHERE x = 1 INTERSECT SELECT id FROM b WHERE x = 1;",
            "SELECT id FROM a WHERE x = 1 EXCEPT SELECT id FROM b WHERE x = 1;",
            "-- SELECT 1 UNION SELECT 2\nSELECT 'UNION' FROM users WHERE id = 1;",
        ],
    );
    check_rule(
        g,
        "select-without-filter-or-limit",
        &[
            ("SELECT id\nFROM users;", &[1]),
            ("SELECT id\nFROM users\nOFFSET 5;", &[1]),
        ],
        &[
            "SELECT 1;",
            "SELECT id FROM users WHERE active = true;",
            "SELECT id FROM users LIMIT 10;",
            "SELECT id FROM users FETCH FIRST 10 ROWS ONLY;",
            "CREATE VIEW active_users AS SELECT id FROM users;",
            "CREATE MATERIALIZED VIEW mv_users AS SELECT id FROM users;",
            "-- SELECT id FROM users\nSELECT 'SELECT id FROM users';",
        ],
    );
    check_rule(
        g,
        "count-without-filter",
        &[("SELECT\n  COUNT(*)\nFROM users;", &[2])],
        &[
            "SELECT COUNT(*) FROM users WHERE active = true;",
            "SELECT COUNT(*) FILTER (WHERE active = true) FROM users;",
            "SELECT COUNT(id) FROM users;",
            "SELECT COUNT(*);",
            "CREATE VIEW user_totals AS SELECT COUNT(*) AS total FROM users;",
            "CREATE MATERIALIZED VIEW mv_user_totals AS SELECT COUNT(*) AS total FROM users;",
            "-- SELECT COUNT(*) FROM users\nSELECT 'COUNT(*)' FROM users WHERE id = 1;",
        ],
    );
}

#[test]
fn ordering_grouping_distinct_and_offset_rules() {
    let g = SqlDialect::Generic;
    check_rule(
        g,
        "large-offset",
        &[
            (
                "SELECT id\nFROM users\nWHERE active = true\nLIMIT 20\nOFFSET 1001;",
                &[5],
            ),
            (
                "SELECT id\nFROM users\nWHERE active = true\nOFFSET 5000 ROWS;",
                &[4],
            ),
        ],
        &[
            "SELECT id FROM users WHERE active = true LIMIT 20 OFFSET 1000;",
            "SELECT id FROM users WHERE active = true LIMIT 20 OFFSET 0;",
            "SELECT id FROM users WHERE active = true LIMIT 20 OFFSET $1;",
            "-- OFFSET 5000\nSELECT 'OFFSET 5000' FROM users WHERE id = 1;",
        ],
    );
    assert_eq!(
        rule_lines(
            SqlDialect::Mysql,
            "SELECT id\nFROM users\nWHERE active = 1\nLIMIT 2000, 10;",
            "large-offset",
        ),
        [4]
    );
    check_rule(
        g,
        "distinct-with-order-by",
        &[(
            "SELECT\n  DISTINCT name\nFROM users\nWHERE active = true\nORDER BY name;",
            &[2],
        )],
        &[
            "SELECT DISTINCT name FROM users WHERE active = true;",
            "SELECT name FROM users WHERE active = true ORDER BY name;",
            "SELECT ALL name FROM users WHERE active = true ORDER BY name;",
            "-- SELECT DISTINCT a ORDER BY a\nSELECT 'DISTINCT ORDER BY' FROM users WHERE id = 1;",
        ],
    );
    check_rule(
        g,
        "column-position",
        &[
            (
                "SELECT dept, COUNT(id)\nFROM emp\nWHERE active = true\nGROUP BY 1;",
                &[4],
            ),
            (
                "SELECT id, name\nFROM users\nWHERE active = true\nORDER BY 2 DESC;",
                &[4],
            ),
            (
                "SELECT id, name\nFROM users\nWHERE active = true\nORDER BY name,\n  1;",
                &[5],
            ),
        ],
        &[
            "SELECT dept, COUNT(id) FROM emp WHERE active = true GROUP BY dept;",
            "SELECT id, name FROM users WHERE active = true ORDER BY name DESC;",
            "SELECT id, a FROM items WHERE active = true ORDER BY a + 1;",
            "SELECT id, a FROM items WHERE active = true GROUP BY a + 1;",
            "-- ORDER BY 1 GROUP BY 2\nSELECT 'ORDER BY 1' FROM users WHERE id = 1;",
        ],
    );
    for (dialect, query) in [
        (
            SqlDialect::Postgresql,
            "SELECT id\nFROM users\nWHERE active = true\nORDER BY RANDOM()\nLIMIT 5;",
        ),
        (
            SqlDialect::Postgresql,
            "SELECT id\nFROM users\nWHERE active = true\nORDER BY gen_random_uuid()\nLIMIT 5;",
        ),
        (
            SqlDialect::Mysql,
            "SELECT id\nFROM users\nWHERE active = 1\nORDER BY RAND()\nLIMIT 5;",
        ),
        (
            SqlDialect::Sqlite,
            "SELECT id\nFROM users\nWHERE active = 1\nORDER BY random()\nLIMIT 5;",
        ),
        (
            SqlDialect::Duckdb,
            "SELECT id\nFROM users\nWHERE active = true\nORDER BY RANDOM()\nLIMIT 5;",
        ),
        (
            SqlDialect::Generic,
            "SELECT id\nFROM users\nWHERE active = true\nORDER BY NEWID();",
        ),
    ] {
        assert_eq!(rule_lines(dialect, query, "order-by-random"), [4]);
    }
    check_rule(
        g,
        "order-by-random",
        &[],
        &[
            "SELECT RANDOM() FROM users WHERE id = 1;",
            "SELECT id FROM users WHERE id = 1 ORDER BY created_at;",
            "SELECT id FROM users WHERE id = 1 ORDER BY random_seed;",
            "-- ORDER BY RANDOM()\nSELECT 'ORDER BY RANDOM()' FROM users WHERE id = 1;",
        ],
    );
}

#[test]
fn join_and_table_access_rules() {
    let g = SqlDialect::Generic;
    check_rule(
        g,
        "tables-without-join-condition",
        &[
            ("SELECT a.id, b.id\nFROM users a, orders b;", &[2]),
            (
                "SELECT a.id, b.id\nFROM users a\nCROSS JOIN orders b\nWHERE a.id = b.user_id;",
                &[3],
            ),
            (
                "SELECT a.id, b.id\nFROM users a, orders b\nWHERE a.active = true;",
                &[2],
            ),
            (
                "SELECT a.id, b.id, c.val\nFROM users a, orders b, LATERAL (SELECT 1 AS val) c;",
                &[2],
            ),
            (
                "SELECT sub.id, z.id\nFROM (\n  SELECT x.id\n  FROM x\n  LEFT JOIN y ON x.id = y.x_id\n) sub\nJOIN z;",
                &[7],
            ),
            (
                "SELECT\n  (SELECT id FROM lookup WHERE id = 1) AS ref_id,\n  a.id\nFROM users a, orders b;",
                &[4],
            ),
        ],
        &[
            "SELECT a.id, b.id FROM users a, orders b WHERE a.id = b.user_id;",
            "SELECT a.id, b.id FROM users a JOIN orders b ON a.id = b.user_id;",
            "SELECT a.id, b.id FROM users a JOIN orders b USING (id);",
            "SELECT a.id FROM users a NATURAL JOIN orders b;",
            "SELECT a.id, b.total FROM users a CROSS JOIN LATERAL (SELECT COUNT(*) AS total FROM orders o WHERE o.user_id = a.id) b;",
            "SELECT a.id, b.total FROM users a, LATERAL (SELECT COUNT(*) AS total FROM orders o WHERE o.user_id = a.id) b;",
            "SELECT a.id, b.elem FROM users a CROSS JOIN LATERAL jsonb_array_elements(a.tags) b;",
            "SELECT a.id, b.elem FROM users a, LATERAL jsonb_array_elements(a.tags) b;",
            "SELECT id FROM users WHERE id = 1;",
            "-- CROSS JOIN orders\nSELECT 'CROSS JOIN orders' FROM users WHERE id = 1;",
        ],
    );
    check_rule(
        g,
        "distinct-over-join",
        &[(
            "SELECT\n  DISTINCT u.id\nFROM users u\nJOIN orders o ON u.id = o.user_id\nWHERE u.active = true;",
            &[2],
        )],
        &[
            "SELECT DISTINCT id FROM users WHERE active = true;",
            "SELECT u.id FROM users u JOIN orders o ON u.id = o.user_id WHERE u.active = true;",
            "SELECT ALL u.id FROM users u JOIN orders o ON u.id = o.user_id WHERE u.active = true;",
            "-- SELECT DISTINCT a FROM x JOIN y\nSELECT 'DISTINCT JOIN' FROM users WHERE id = 1;",
        ],
    );
    check_rule(
        SqlDialect::Postgresql,
        "distinct-over-join",
        &[],
        &[
            "SELECT DISTINCT ON (u.id) u.id, o.id FROM users u JOIN orders o ON u.id = o.user_id WHERE u.active = true ORDER BY u.id, o.id;",
        ],
    );
    check_rule(
        g,
        "table-read-twice",
        &[
            (
                "SELECT a.id\nFROM users a\nJOIN users b ON a.manager_id = b.id\nWHERE a.active = true;",
                &[3],
            ),
            (
                "SELECT id\nFROM users\nWHERE manager_id IN (\n  SELECT id FROM users WHERE role = 'lead'\n);",
                &[4],
            ),
        ],
        &[
            "SELECT a.id FROM public.users a JOIN archive.users b ON a.id = b.id WHERE a.id = 1;",
            "WITH active_users AS (SELECT id FROM users WHERE active = true) SELECT a.id FROM active_users a JOIN active_users b ON a.id = b.id WHERE a.id = 1;",
            "SELECT a.id FROM users a JOIN orders b ON a.id = b.user_id WHERE a.id = 1;",
            "-- FROM users JOIN users\nSELECT 'users users' FROM users WHERE id = 1;",
        ],
    );
    check_rule(
        g,
        "join-without-aliases",
        &[
            (
                "SELECT users.id, orders.id\nFROM users\nJOIN orders ON users.id = orders.user_id\nWHERE users.active = true;",
                &[3],
            ),
            (
                "SELECT u.id, orders.id\nFROM users u\nJOIN orders ON u.id = orders.user_id\nWHERE u.active = true;",
                &[3],
            ),
        ],
        &[
            "SELECT u.id, o.id FROM users u JOIN orders o ON u.id = o.user_id WHERE u.active = true;",
            "SELECT u.id, o.id FROM users u, orders o WHERE u.id = o.user_id;",
            "SELECT id FROM users WHERE active = true;",
            "-- FROM users JOIN orders\nSELECT 'JOIN orders' FROM users WHERE id = 1;",
        ],
    );
}

#[test]
fn subquery_correlation_and_nesting_rules() {
    let g = SqlDialect::Generic;
    check_rule(
        g,
        "subquery-refers-to-outer-table",
        &[
            (
                "SELECT u.id\nFROM users u\nWHERE EXISTS (\n  SELECT 1\n  FROM orders o\n  WHERE o.user_id = u.id\n);",
                &[4],
            ),
            (
                "SELECT id\nFROM users\nWHERE EXISTS (\n  SELECT 1\n  FROM orders\n  WHERE orders.user_id = users.id\n);",
                &[4],
            ),
            (
                "UPDATE users u\nSET total = (\n  SELECT COUNT(*) FROM orders o WHERE o.user_id = u.id\n)\nWHERE u.id = 1;",
                &[3],
            ),
        ],
        &[
            "SELECT u.id FROM users u WHERE u.id IN (SELECT o.user_id FROM orders o WHERE o.total > 10);",
            "SELECT u.id FROM users u WHERE EXISTS (SELECT 1 FROM orders u WHERE u.total > 10);",
            "-- WHERE o.user_id = u.id\nSELECT 'u.id' FROM users u WHERE u.id = 1;",
        ],
    );
    check_rule(
        g,
        "deep-subquery-nesting",
        &[
            (
                "SELECT id\nFROM a\nWHERE x IN (\n  SELECT id FROM b WHERE y IN (\n    SELECT id FROM c WHERE z IN (\n      SELECT id FROM d WHERE k = 1\n    )\n  )\n);",
                &[6],
            ),
            (
                "SELECT t3.id\nFROM (\n  SELECT t2.id FROM (\n    SELECT t1.id FROM (\n      SELECT id FROM base WHERE id = 1\n    ) t1\n  ) t2\n) t3\nWHERE t3.id = 1;",
                &[5],
            ),
        ],
        &[
            "SELECT id FROM a WHERE x IN (SELECT id FROM b WHERE y IN (SELECT id FROM c WHERE k = 1));",
            "SELECT id FROM a WHERE x IN (SELECT id FROM b WHERE k = 1) AND y IN (SELECT id FROM c WHERE k = 1) AND z IN (SELECT id FROM d WHERE k = 1);",
            "-- (SELECT (SELECT (SELECT 1)))\nSELECT '(SELECT (SELECT (SELECT 1)))' FROM a WHERE id = 1;",
        ],
    );
}

#[test]
fn predicate_and_filter_rules() {
    let g = SqlDialect::Generic;
    check_rule(
        g,
        "leading-wildcard-like",
        &[
            ("SELECT id\nFROM users\nWHERE name LIKE '%smith';", &[3]),
            ("SELECT id\nFROM users\nWHERE code LIKE '_abc';", &[3]),
            (
                "SELECT id\nFROM users\nWHERE email\n  ILIKE '%@example.com';",
                &[4],
            ),
            ("SELECT id\nFROM users\nWHERE name NOT LIKE '%test%';", &[3]),
        ],
        &[
            "SELECT id FROM users WHERE name LIKE 'smith%';",
            "SELECT id FROM users WHERE code LIKE 'abc_';",
            "SELECT id FROM users WHERE name LIKE $1;",
            "SELECT id FROM users WHERE name LIKE ?;",
            "SELECT id FROM users WHERE name LIKE pattern_col;",
            "-- WHERE name LIKE '%foo'\nSELECT 'LIKE ''%foo''' FROM users WHERE id = 1;",
        ],
    );
    check_rule(
        g,
        "function-on-filter-column",
        &[
            (
                "SELECT id\nFROM users\nWHERE LOWER(email) = 'a@example.com';",
                &[3],
            ),
            (
                "SELECT a.id\nFROM users a\nJOIN orders b\n  ON DATE(a.created_at) = b.order_date\nWHERE a.id = 1;",
                &[4],
            ),
            (
                "SELECT dept\nFROM emp\nGROUP BY dept\nHAVING LOWER(dept) = 'sales';",
                &[4],
            ),
            (
                "SELECT id\nFROM users\nWHERE EXTRACT(YEAR FROM created_at) = 2026;",
                &[3],
            ),
            ("SELECT id\nFROM users\nWHERE TRIM(name) = 'alice';", &[3]),
        ],
        &[
            "SELECT LOWER(email) FROM users WHERE id = 1;",
            "SELECT id FROM users WHERE status = LOWER('ACTIVE');",
            "SELECT id FROM users WHERE created_at > NOW();",
            "SELECT dept FROM emp GROUP BY dept HAVING SUM(salary) > 100;",
            "-- WHERE LOWER(email) = 'x'\nSELECT 'LOWER(email)' FROM users WHERE id = 1;",
        ],
    );
    check_rule(
        g,
        "not-in-subquery",
        &[(
            "SELECT id\nFROM users\nWHERE id\n  NOT IN (SELECT user_id FROM banned WHERE active = true);",
            &[4],
        )],
        &[
            "SELECT id FROM users WHERE id NOT IN (1, 2, 3);",
            "SELECT id FROM users WHERE id IN (SELECT user_id FROM admins WHERE active = true);",
            "SELECT u.id FROM users u WHERE NOT EXISTS (SELECT 1 FROM banned b WHERE b.id = 1);",
            "-- NOT IN (SELECT id FROM t)\nSELECT 'NOT IN (SELECT 1)' FROM users WHERE id = 1;",
        ],
    );
    check_rule(
        g,
        "always-true-condition",
        &[
            ("SELECT id\nFROM users\nWHERE 1 = 1;", &[3]),
            (
                "SELECT id\nFROM users\nWHERE name = 'alice'\n   OR 1 = 1;",
                &[4],
            ),
            (
                "SELECT id\nFROM users\nWHERE name = 'alice'\n   OR 'a' = 'a';",
                &[4],
            ),
            ("SELECT id\nFROM users\nWHERE TRUE;", &[3]),
            (
                "SELECT id\nFROM users\nWHERE active = false\n   OR TRUE;",
                &[4],
            ),
            ("SELECT id\nFROM users\nWHERE NOT FALSE;", &[3]),
            (
                "SELECT a.id\nFROM users a\nLEFT JOIN orders b\n  ON 1 = 1;",
                &[4],
            ),
            (
                "SELECT a.id\nFROM users a\nINNER JOIN orders b\n  ON TRUE;",
                &[4],
            ),
            (
                "INSERT INTO archive (id)\nSELECT id FROM users\nWHERE TRUE;",
                &[3],
            ),
        ],
        &[
            "SELECT id FROM users WHERE 1 = 2;",
            "SELECT id FROM users WHERE 'a' = 'b';",
            "SELECT id FROM users WHERE a = a;",
            "SELECT id FROM users WHERE active = TRUE;",
            "SELECT id FROM users WHERE NULL = NULL;",
            "SELECT id FROM users WHERE $1 = $1;",
            "SELECT TRUE FROM users WHERE id = 1;",
            "SELECT a.id FROM users a LEFT JOIN LATERAL (SELECT 1 AS n) b ON TRUE;",
            "SELECT a.id FROM users a LEFT OUTER JOIN LATERAL (SELECT 1 AS n) b ON TRUE;",
            "-- WHERE 1 = 1\nSELECT 'OR 1 = 1' FROM users WHERE id = 1;",
        ],
    );
    check_rule(
        SqlDialect::Sqlite,
        "always-true-condition",
        &[(
            "INSERT INTO kv (k, v)\nSELECT k, v FROM staging\nWHERE k = 'a' OR TRUE\nON CONFLICT (k) DO UPDATE SET v = excluded.v;",
            &[3],
        )],
        &[
            "INSERT INTO kv (k, v) SELECT k, v FROM staging WHERE TRUE ON CONFLICT (k) DO UPDATE SET v = excluded.v;",
        ],
    );

    let items_101: String = (1..=101)
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    let items_100: String = (1..=100)
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    let hit_in = format!("SELECT id\nFROM users\nWHERE id IN ({items_101});");
    let miss_100 = format!("SELECT id\nFROM users\nWHERE id IN ({items_100});");
    let comment_in =
        format!("-- WHERE id IN ({items_101})\nSELECT 'IN ({items_101})' FROM users WHERE id = 1;");
    check_rule(
        g,
        "long-in-list",
        &[(&hit_in, &[3])],
        &[
            &miss_100,
            "SELECT id FROM users WHERE id IN (SELECT user_id FROM orders WHERE total > 0);",
            &comment_in,
        ],
    );
}

#[test]
fn destructive_dml_ddl_dcl_and_dynamic_sql_rules() {
    let g = SqlDialect::Generic;
    check_rule(
        g,
        "update-without-filter",
        &[("\nUPDATE users\nSET active = false;", &[2])],
        &[
            "UPDATE users SET active = false WHERE id = 1;",
            "-- UPDATE users SET active = false\nSELECT 'UPDATE users SET x = 1' FROM users WHERE id = 1;",
        ],
    );
    check_rule(
        SqlDialect::Mysql,
        "update-without-filter",
        &[
            (
                "\nUPDATE users u\nLEFT JOIN banned b ON u.id = b.user_id\nSET u.active = 0;",
                &[2],
            ),
            (
                "\nUPDATE users u\nCROSS JOIN flags f\nSET u.active = 0;",
                &[2],
            ),
        ],
        &[
            "UPDATE users u INNER JOIN banned b ON u.id = b.user_id SET u.active = 0;",
            "UPDATE users u JOIN banned b USING (id) SET u.active = 0;",
        ],
    );
    check_rule(
        g,
        "delete-without-filter",
        &[("\nDELETE FROM users;", &[2])],
        &[
            "DELETE FROM users WHERE id = 1;",
            "-- DELETE FROM users\nSELECT 'DELETE FROM users' FROM users WHERE id = 1;",
        ],
    );
    check_rule(
        SqlDialect::Mysql,
        "delete-without-filter",
        &[(
            "\nDELETE u FROM users u\nLEFT JOIN expired e ON u.id = e.user_id;",
            &[2],
        )],
        &[
            "DELETE u FROM users u INNER JOIN expired e ON u.id = e.user_id;",
            "DELETE FROM users USING users INNER JOIN expired ON users.id = expired.user_id;",
            "DELETE u FROM users u JOIN expired e USING (id);",
        ],
    );
    check_rule(
        g,
        "truncate",
        &[("\nTRUNCATE TABLE audit_log;", &[2])],
        &[
            "SELECT TRUNCATE(3.14, 1) FROM dual WHERE id = 1;",
            "-- TRUNCATE TABLE audit_log\nSELECT 'TRUNCATE TABLE audit_log' FROM users WHERE id = 1;",
        ],
    );
    check_rule(
        g,
        "drop",
        &[
            ("DROP TABLE legacy_users;", &[1]),
            ("\nDROP VIEW IF EXISTS old_report;", &[2]),
            ("DROP INDEX IF EXISTS idx_old;", &[1]),
            ("DROP FUNCTION IF EXISTS old_fn;", &[1]),
            ("DROP TRIGGER IF EXISTS trg_old ON users;", &[1]),
        ],
        &[
            "ALTER TABLE users DROP COLUMN legacy_col;",
            "ALTER TABLE users DROP CONSTRAINT fk_org;",
            "-- DROP TABLE users\nSELECT 'DROP TABLE users' FROM users WHERE id = 1;",
        ],
    );
    check_rule(
        g,
        "grant-or-revoke",
        &[
            ("GRANT SELECT ON users TO analyst;", &[1]),
            ("\nREVOKE INSERT ON users FROM analyst;", &[2]),
        ],
        &[
            "SELECT id FROM grants WHERE id = 1;",
            "-- GRANT ALL ON users TO public\nSELECT 'REVOKE ALL' FROM users WHERE id = 1;",
        ],
    );
    check_rule(
        g,
        "sql-built-at-run-time",
        &[
            ("EXECUTE IMMEDIATE 'SELECT id FROM users';", &[1]),
            ("\nEXECUTE ('SELECT id FROM ' || tbl_name);", &[2]),
            ("EXECUTE ('SELECT 1');", &[1]),
            ("EXEC sp_executesql 'SELECT 1';", &[1]),
        ],
        &[
            "EXECUTE my_stmt(1);",
            "EXECUTE my_stmt;",
            "PREPARE my_stmt AS SELECT id FROM users WHERE id = $1;",
            "-- EXECUTE IMMEDIATE 'SELECT 1'\nSELECT 'EXECUTE IMMEDIATE' FROM users WHERE id = 1;",
        ],
    );
    assert_eq!(
        rule_lines(
            SqlDialect::Postgresql,
            "EXECUTE format('SELECT * FROM %I', tbl);",
            "sql-built-at-run-time",
        ),
        [1]
    );
}

#[test]
fn plain_text_secret_rules_and_no_secret_leakage() {
    let sentinel = "s3cr3t_t0k3n_never_leak_98765";
    let pg_role = format!("CREATE ROLE app_user\nWITH LOGIN PASSWORD '{sentinel}';");
    let pg_alter = format!("ALTER USER app_user\nWITH PASSWORD '{sentinel}';");
    let pg_alter_role = format!("ALTER ROLE app_user\nWITH PASSWORD '{sentinel}';");
    let duck_secret = format!("CREATE SECRET my_s3 (\n  TYPE S3,\n  SECRET '{sentinel}'\n);");
    let insert_pw = format!("INSERT INTO users (name, password)\nVALUES ('alice', '{sentinel}');");
    let insert_api =
        format!("INSERT INTO integrations (service, api_key)\nVALUES ('stripe', '{sentinel}');");
    let update_token = format!("UPDATE sessions\nSET access_key = '{sentinel}'\nWHERE id = 1;");
    let update_priv = format!("UPDATE certs\nSET private_key = '{sentinel}'\nWHERE id = 1;");
    let update_passwd = format!(
        "UPDATE accounts\nSET user_passwd = '{sentinel}',\n    pwd_backup = '{sentinel}',\n    apikey = '{sentinel}',\n    auth_token = '{sentinel}'\nWHERE id = 1;"
    );

    check_rule(
        SqlDialect::Postgresql,
        "plain-text-secret",
        &[(&pg_role, &[2]), (&pg_alter, &[2]), (&pg_alter_role, &[2])],
        &[
            "CREATE ROLE app_user WITH PASSWORD NULL;",
            "CREATE ROLE app_user WITH PASSWORD '';",
            "ALTER USER app_user WITH PASSWORD NULL;",
            "ALTER USER app_user WITH PASSWORD '';",
            "INSERT INTO users (name, password) VALUES ('alice', '');",
            "INSERT INTO users (name, password) VALUES ('alice', $1);",
            "INSERT INTO users (name, password) VALUES ('alice', ?);",
            "INSERT INTO users (name, password) VALUES ('alice', :pwd);",
            "INSERT INTO users (name, password) VALUES ('alice', crypt($1, gen_salt('bf')));",
            "INSERT INTO users (name, password) VALUES ('alice', NULL);",
            "UPDATE users SET access_token = '' WHERE id = 1;",
            "UPDATE users SET password = $1 WHERE id = 1;",
            "UPDATE users SET api_key = sha256(seed) WHERE id = 1;",
            "UPDATE users SET display_name = 'alice' WHERE id = 1;",
            "-- UPDATE users SET password = 'abc'\nSELECT 'PASSWORD ''abc''' FROM users WHERE id = 1;",
        ],
    );
    assert_eq!(
        rule_lines(SqlDialect::Duckdb, &duck_secret, "plain-text-secret"),
        [3]
    );
    check_rule(
        SqlDialect::Generic,
        "plain-text-secret",
        &[
            (&insert_pw, &[2]),
            (&insert_api, &[2]),
            (&update_token, &[2]),
            (&update_priv, &[2]),
            (&update_passwd, &[2, 3, 4, 5]),
        ],
        &[],
    );

    for sql in [&pg_role, &insert_pw, &update_token] {
        let lines = hazards_for(SqlDialect::Postgresql, sql);
        assert!(!lines.is_empty());
        let debug_repr = format!("{lines:?}");
        assert!(!debug_repr.contains(sentinel));
    }
}

#[test]
fn function_on_filter_column_recognizes_full_having_aggregate_list() {
    check_rule(
        SqlDialect::Generic,
        "function-on-filter-column",
        &[],
        &[
            "SELECT region FROM orders WHERE active = 1 GROUP BY region HAVING SUM_IF(amount, active) > 100;",
            "SELECT region FROM orders WHERE active = 1 GROUP BY GROUPING SETS ((region), ()) HAVING GROUPING(region) = 0;",
            "SELECT region FROM orders WHERE active = 1 GROUP BY region HAVING JSON_GROUP_ARRAY(region) IS NOT NULL;",
        ],
    );
}

#[test]
fn large_union_and_operator_chains_do_not_overflow_two_mib_worker_stack() {
    let handle = std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(|| {
            let cases = [
                (
                    "u_small.sql",
                    "",
                    "SELECT 1",
                    "\nUNION ALL\n",
                    ";\n",
                    1_500,
                    1,
                    0,
                ),
                (
                    "u_huge.sql",
                    "",
                    "SELECT 1",
                    "\nUNION ALL\n",
                    ";\n",
                    13_000,
                    0,
                    1,
                ),
                (
                    "add_mid.sql",
                    "SELECT\n",
                    "1",
                    "\n+ ",
                    "\nFROM t;\n",
                    5_900,
                    1,
                    0,
                ),
                (
                    "add_bad.sql",
                    "SELECT\n",
                    "1",
                    "\n+ ",
                    "\nFROM ;\n",
                    25_000,
                    0,
                    1,
                ),
                (
                    "add_big.sql",
                    "SELECT\n",
                    "1",
                    "\n+ ",
                    "\nFROM t;\n",
                    100_000,
                    0,
                    1,
                ),
            ];
            for (name, prefix, item, sep, suffix, count, expected_parsed, expected_rejected) in
                cases
            {
                let joined = std::iter::repeat_n(item, count)
                    .collect::<Vec<_>>()
                    .join(sep);
                let sql = format!("{prefix}{joined}{suffix}");
                let out = Sql::new()
                    .lower_with_details(&RepoPath::new(name).unwrap(), &sql)
                    .unwrap();
                assert_eq!(out.parsed_statements.len(), expected_parsed, "{name}");
                assert_eq!(out.rejected_statements.len(), expected_rejected, "{name}");
                assert_eq!(out.file_model.functions.len(), 1, "{name}");
            }
        })
        .expect("spawn 2 MiB worker thread");
    handle
        .join()
        .expect("2 MiB worker thread completed cleanly");
}

fn check_mssql_rule(rule: &str, hits: &[(&str, &[u32])], misses: &[&str]) {
    check_rule(SqlDialect::Mssql, rule, hits, misses);
}

#[test]
fn mssql_row_limits_offset_fetch_random_and_dynamic_execute_rules() {
    check_mssql_rule(
        "select-without-filter-or-limit",
        &[
            ("SELECT [Id]\nFROM [dbo].[Orders]\n", &[1]),
            (
                "SELECT [Id]\nFROM [dbo].[Orders]\nORDER BY [Id]\nOFFSET 5 ROWS\n",
                &[1],
            ),
        ],
        &[
            "SELECT TOP 10 [Id] FROM [dbo].[Orders]\n",
            "SELECT TOP (10) [Id] FROM [dbo].[Orders]\n",
            "SELECT TOP 10 PERCENT [Id] FROM [dbo].[Orders]\n",
            "SELECT TOP (10) WITH TIES [Id] FROM [dbo].[Orders] ORDER BY [Id]\n",
            "SELECT [Id] FROM [dbo].[Orders] ORDER BY [Id] OFFSET 0 ROWS FETCH NEXT 10 ROWS ONLY\n",
            "SELECT [Id] FROM [dbo].[Orders] ORDER BY [Id] OFFSET 2000 ROWS FETCH NEXT 10 ROWS ONLY\n",
            "SELECT [Id] FROM [dbo].[Orders] WHERE [Active] = 1\n",
            "CREATE OR ALTER VIEW [dbo].[AllOrders] AS SELECT [Id] FROM [dbo].[Orders]\n",
        ],
    );

    check_mssql_rule(
        "large-offset",
        &[
            (
                "SELECT [Id]\nFROM [dbo].[Orders]\nWHERE [Active] = 1\nORDER BY [Id]\nOFFSET 2000 ROWS FETCH NEXT 10 ROWS ONLY\n",
                &[5],
            ),
            (
                "SELECT [Id]\nFROM [dbo].[Orders]\nORDER BY [Id]\nOFFSET 1001 ROWS\nFETCH NEXT 25 ROWS ONLY\n",
                &[4],
            ),
            (
                "SELECT [Id]\nFROM [dbo].[Orders]\nORDER BY [Id]\nOFFSET (1500) ROWS FETCH NEXT 10 ROWS ONLY\n",
                &[4],
            ),
        ],
        &[
            "SELECT [Id] FROM [dbo].[Orders] ORDER BY [Id] OFFSET 1000 ROWS FETCH NEXT 10 ROWS ONLY\n",
            "SELECT [Id] FROM [dbo].[Orders] ORDER BY [Id] OFFSET 0 ROWS FETCH NEXT 10 ROWS ONLY\n",
            "SELECT [Id] FROM [dbo].[Orders] ORDER BY [Id] OFFSET @Skip ROWS FETCH NEXT 10 ROWS ONLY\n",
        ],
    );

    check_mssql_rule(
        "order-by-random",
        &[
            (
                "SELECT TOP 10 [Id]\nFROM [dbo].[Orders]\nORDER BY NEWID()\n",
                &[3],
            ),
            (
                "SELECT [Id]\nFROM [dbo].[Orders]\nWHERE [Active] = 1\nORDER BY newid()\n",
                &[4],
            ),
            (
                "SELECT [Id]\nFROM [dbo].[Orders]\nWHERE [Active] = 1\nORDER BY RAND()\n",
                &[4],
            ),
            (
                "SELECT TOP 5 [Id]\nFROM [dbo].[Orders]\nORDER BY ABS(CHECKSUM(NEWID()))\n",
                &[3],
            ),
        ],
        &[
            "SELECT NEWID() AS [Token]\n",
            "SELECT TOP 10 [Id] FROM [dbo].[Orders] ORDER BY [CreatedAt] DESC\n",
        ],
    );

    check_mssql_rule(
        "sql-built-at-run-time",
        &[
            ("EXEC ('SELECT * FROM ' + @tbl)\n", &[1]),
            ("\nEXECUTE ('DELETE FROM ' + @tbl)\n", &[2]),
            ("EXEC (@sql)\n", &[1]),
            ("EXECUTE (@sql)\n", &[1]),
            ("EXEC sp_executesql @sql\n", &[1]),
            ("EXEC dbo.sp_executesql N'SELECT 1'\n", &[1]),
            ("EXEC sys.sp_executesql @stmt, N'@id INT', @id = 1\n", &[1]),
            ("EXEC [sys].[sp_executesql] @stmt\n", &[1]),
            ("EXEC @dynamicProc\n", &[1]),
            (
                "IF @Run = 1\nBEGIN\n    EXEC [dbo].[SafeLog];\n    EXEC ('SELECT * FROM ' + @tbl);\nEND\n",
                &[4],
            ),
            (
                "CREATE OR ALTER PROC [dbo].[RunDynamic] (@Sql NVARCHAR(MAX))\nAS\nBEGIN\n    EXECUTE [dbo].[LogStart];\n    EXEC sp_executesql @Sql;\nEND\n",
                &[5],
            ),
        ],
        &[
            "EXEC [dbo].[RefreshCache]\n",
            "EXECUTE [dbo].[GetOrders] @Status = N'open'\n",
            "EXEC dbo.SyncLedger 1, 2\n",
        ],
    );
}

#[test]
fn mssql_compound_blocks_dml_predicates_joins_and_secrets() {
    check_mssql_rule(
        "update-without-filter",
        &[
            ("\nUPDATE [dbo].[Orders]\nSET [Status] = N'done'\n", &[2]),
            (
                "\nUPDATE [o]\nSET [o].[Status] = N'done'\nFROM [dbo].[Orders] AS [o]\nLEFT JOIN [dbo].[Batch] AS [b] ON [b].[OrderId] = [o].[Id]\n",
                &[2],
            ),
            (
                "CREATE PROC [dbo].[ResetAll]\nAS\nBEGIN\n    UPDATE [dbo].[Orders] SET [Status] = N'reset';\nEND\n",
                &[4],
            ),
        ],
        &[
            "UPDATE [dbo].[Orders] SET [Status] = N'done' WHERE [Id] = @OrderId\n",
            "UPDATE [o] SET [o].[Status] = N'done' FROM [dbo].[Orders] AS [o] INNER JOIN [dbo].[Batch] AS [b] ON [b].[OrderId] = [o].[Id]\n",
        ],
    );

    check_mssql_rule(
        "delete-without-filter",
        &[
            ("\nDELETE FROM [dbo].[Orders]\n", &[2]),
            (
                "\nDELETE [o]\nFROM [dbo].[Orders] AS [o]\nLEFT JOIN [dbo].[Expired] AS [e] ON [e].[OrderId] = [o].[Id]\n",
                &[2],
            ),
            ("IF @Purge = 1\n    DELETE FROM [dbo].[Orders]\n", &[2]),
        ],
        &[
            "DELETE FROM [dbo].[Orders] WHERE [Id] = @OrderId\n",
            "DELETE [o] FROM [dbo].[Orders] AS [o] INNER JOIN [dbo].[Expired] AS [e] ON [e].[OrderId] = [o].[Id]\n",
        ],
    );

    check_mssql_rule(
        "drop",
        &[
            (
                "IF OBJECT_ID(N'[dbo].[TempOrders]', N'U') IS NOT NULL\n    DROP TABLE [dbo].[TempOrders]\n",
                &[2],
            ),
            (
                "IF @Reset = 1\nBEGIN\n    DROP TABLE [dbo].[FirstOld]\n    DROP VIEW [dbo].[SecondOld]\nEND\n",
                &[3, 4],
            ),
        ],
        &[],
    );

    check_mssql_rule(
        "truncate",
        &[(
            "IF @Clean = 1\nBEGIN\n    TRUNCATE TABLE [dbo].[Staging]\nEND\n",
            &[3],
        )],
        &[],
    );

    check_mssql_rule(
        "select-star",
        &[(
            "CREATE PROC [dbo].[FetchOrders] (@Id INT)\nAS\nBEGIN\n    SELECT * FROM [dbo].[Orders] WHERE [Id] = @Id;\nEND\n",
            &[4],
        )],
        &[],
    );

    check_mssql_rule(
        "leading-wildcard-like",
        &[(
            "SELECT [Id]\nFROM [dbo].[Customers]\nWHERE [Email] LIKE N'%@example.com'\n",
            &[3],
        )],
        &[
            "SELECT [Id] FROM [dbo].[Customers] WHERE [Email] LIKE N'alice%'\n",
            "SELECT [Id] FROM [dbo].[Customers] WHERE [Email] LIKE @Pattern\n",
        ],
    );

    check_mssql_rule(
        "function-on-filter-column",
        &[
            (
                "SELECT [Id]\nFROM [dbo].[Customers]\nWHERE LOWER([Email]) = @Email\n",
                &[3],
            ),
            (
                "SELECT [Id]\nFROM [dbo].[Orders]\nWHERE DATEDIFF(day, [CreatedAt], GETDATE()) > 7\n",
                &[3],
            ),
        ],
        &[
            "SELECT [Id] FROM [dbo].[Customers] WHERE [Email] = LOWER(@Email)\n",
            "SELECT [Id] FROM [dbo].[Orders] WHERE [CreatedAt] > DATEADD(day, -7, GETDATE())\n",
            "SELECT [Dept] FROM [dbo].[Emp] GROUP BY [Dept] HAVING COUNT_BIG(*) > 5\n",
        ],
    );

    check_mssql_rule(
        "table-read-twice",
        &[(
            "SELECT [a].[Id]\nFROM [dbo].[Orders] AS [a]\nJOIN orders AS [b] ON [a].[ParentId] = [b].[Id]\nWHERE [a].[Active] = 1\n",
            &[3],
        )],
        &[
            "SELECT [a].[Id] FROM [dbo].[Orders] AS [a] JOIN [sales].[Orders] AS [b] ON [a].[Id] = [b].[Id] WHERE [a].[Active] = 1\n",
            "CREATE PROC [dbo].[TouchTwice] (@Id INT)\nAS\nBEGIN\n    SELECT [Id] FROM [dbo].[Orders] WHERE [Id] = @Id;\n    UPDATE [dbo].[Orders] SET [Status] = N'done' WHERE [Id] = @Id;\nEND\n",
        ],
    );

    check_mssql_rule(
        "subquery-refers-to-outer-table",
        &[(
            "SELECT [Id]\nFROM [dbo].[Users]\nWHERE EXISTS (\n    SELECT 1\n    FROM [dbo].[Orders]\n    WHERE orders.userid = users.id\n)\n",
            &[4],
        )],
        &[],
    );

    check_mssql_rule(
        "plain-text-secret",
        &[(
            "UPDATE [dbo].[Users]\nSET [Password] = N'synthetic_plaintext_val'\nWHERE [Id] = 1\n",
            &[2],
        )],
        &[
            "UPDATE [dbo].[Users] SET [Password] = @Password WHERE [Id] = 1\n",
            "UPDATE [dbo].[Users] SET [Password] = N'' WHERE [Id] = 1\n",
        ],
    );

    check_mssql_rule(
        "always-true-condition",
        &[(
            "SELECT [Id]\nFROM [dbo].[Orders]\nWHERE [Status] = N'open'\n   OR 1 = 1\n",
            &[4],
        )],
        &["SELECT [Id] FROM [dbo].[Orders] WHERE [Id] = @Id\n"],
    );

    check_mssql_rule(
        "grant-or-revoke",
        &[
            ("GRANT SELECT ON [dbo].[Orders] TO [app_role]\n", &[1]),
            ("\nREVOKE DELETE ON [dbo].[Orders] FROM [app_role]\n", &[2]),
        ],
        &[],
    );
}

#[test]
fn mssql_corpus_regressions_drop_if_exists_and_sqlcmd_shell_escape() {
    let expected_spans = [(1, 1), (2, 2), (3, 3), (4, 4), (5, 5), (6, 7)];
    let drop_path = RepoPath::new("mssql/drop_if_exists.sql").expect("valid path");
    let drop_if_exists = Sql::with_dialect(SqlDialect::Mssql)
        .lower_with_details(
            &drop_path,
            concat!(
                "DROP TABLE IF EXISTS [dbo].[Orders];\n",
                "DROP TABLE IF EXISTS dbo.OldAudit\n",
                "SELECT [Id] FROM [dbo].[Items] WHERE [Id] = 1\n",
                "ALTER TABLE [dbo].[Items] DROP COLUMN IF EXISTS [LegacyNote]\n",
                "DROP TABLE dbo.Stale\n",
                "IF EXISTS (SELECT 1 FROM [dbo].[Items])\n",
                "    SELECT [Id] FROM [dbo].[Items] WHERE [Id] = 2\n",
            ),
        )
        .expect("lower mssql drop-if-exists");
    assert!(
        drop_if_exists.rejected_statements.is_empty(),
        "unexpected rejected statements: {:?}",
        drop_if_exists.rejected_statements
    );
    assert_eq!(
        drop_if_exists.file_model.functions.len(),
        expected_spans.len()
    );
    for (func, (start, end)) in drop_if_exists
        .file_model
        .functions
        .iter()
        .zip(expected_spans)
    {
        assert_eq!((func.line, func.end_line), (start, end));
    }
    let drop_lines: Vec<u32> = drop_if_exists
        .file_model
        .hazard_lines
        .iter()
        .filter(|h| h.rule == "drop")
        .map(|h| h.line)
        .collect();
    assert_eq!(drop_lines, [1, 2, 5]);

    let shell_path = RepoPath::new("mssql/sqlcmd_shell.sql").expect("valid path");
    let sqlcmd_shell = Sql::with_dialect(SqlDialect::Mssql)
        .lower_with_details(&shell_path, ":setvar db AppDb\n:!! echo build\nSELECT 1\n")
        .expect("lower mssql sqlcmd shell escape");
    assert!(
        sqlcmd_shell.rejected_statements.is_empty(),
        "unexpected rejected statements: {:?}",
        sqlcmd_shell.rejected_statements
    );
    assert_eq!(
        (
            sqlcmd_shell.file_model.source_lines,
            sqlcmd_shell.file_model.functions.len(),
            sqlcmd_shell.file_model.functions[0].line,
        ),
        (3, 1, 3)
    );
}

#[test]
fn mssql_function_bodies_grant_revoke_apply_and_variable_join_regressions() {
    check_mssql_rule(
        "select-star",
        &[
            (
                "CREATE FUNCTION dbo.F1(@Id INT)\nRETURNS TABLE\nAS\nRETURN (\n    SELECT * FROM dbo.Orders WHERE Id = @Id\n)\n",
                &[5],
            ),
            (
                "CREATE FUNCTION dbo.F2(@Id INT)\nRETURNS INT\nAS\nBEGIN\n    IF @Id > 0\n    BEGIN\n        SELECT * FROM dbo.Orders WHERE Id = @Id;\n    END;\n    RETURN 1;\nEND\n",
                &[7],
            ),
            (
                "CREATE FUNCTION dbo.F3(@Id INT)\nRETURNS @t TABLE (Id INT)\nAS\nBEGIN\n    INSERT INTO @t\n    SELECT * FROM dbo.Orders WHERE Id = @Id;\n    RETURN;\nEND\n",
                &[6],
            ),
        ],
        &[],
    );

    check_mssql_rule(
        "grant-or-revoke",
        &[
            (
                "IF @Admin = 1\nBEGIN\n    GRANT SELECT ON dbo.Orders TO app_role;\n    GRANT UPDATE ON dbo.Items TO app_role;\n    REVOKE DELETE ON dbo.Orders FROM app_role;\n    REVOKE INSERT ON dbo.Items FROM app_role;\nEND\n",
                &[3, 4, 5, 6],
            ),
            (
                "CREATE PROCEDURE dbo.ManagePerms\nAS\nBEGIN\n    GRANT SELECT ON dbo.Orders TO app_role;\n    GRANT UPDATE ON dbo.Items TO app_role;\n    REVOKE DELETE ON dbo.Orders FROM app_role;\n    REVOKE INSERT ON dbo.Items FROM app_role;\nEND\n",
                &[4, 5, 6, 7],
            ),
        ],
        &[],
    );

    check_mssql_rule(
        "subquery-refers-to-outer-table",
        &[
            (
                "SELECT c.Id, latest.Id\nFROM dbo.Customers AS c\nCROSS APPLY (\n    SELECT TOP 1 o.Id\n    FROM dbo.Orders AS o\n    WHERE o.CustomerId = c.Id\n) AS latest\n",
                &[4],
            ),
            (
                "SELECT c.Id, latest.Id\nFROM dbo.Customers AS c\nOUTER APPLY (\n    SELECT TOP 1 o.Id\n    FROM dbo.Orders AS o\n    WHERE o.CustomerId = c.Id\n) AS latest\n",
                &[4],
            ),
        ],
        &[
            "SELECT c.Id, latest.Id FROM dbo.Customers AS c CROSS APPLY (SELECT TOP 1 o.Id FROM dbo.Orders AS o WHERE o.Active = 1) AS latest\n",
            "SELECT c.Id, latest.Id FROM dbo.Customers AS c OUTER APPLY (SELECT TOP 1 o.Id FROM dbo.Orders AS o WHERE o.Active = 1) AS latest\n",
        ],
    );

    check_mssql_rule(
        "tables-without-join-condition",
        &[
            (
                "SELECT a.Id\nFROM dbo.A AS a, dbo.B AS b\nWHERE @flag = 1\n",
                &[2],
            ),
            (
                "SELECT a.Id\nFROM dbo.A AS a, dbo.B AS b\nWHERE @flag = @other\n",
                &[2],
            ),
            (
                "SELECT a.Id\nFROM dbo.A AS a, dbo.B AS b\nWHERE a.Id = @id\n",
                &[2],
            ),
            (
                "SELECT a.Id, b.Id\nFROM dbo.Orders AS a, dbo.Customers AS b\nWHERE a.CreatedAt > DATEADD(day, -7, GETDATE());\n",
                &[2],
            ),
            (
                "SELECT a.Id, b.Id\nFROM dbo.Orders AS a, dbo.Customers AS b\nWHERE DATEDIFF(day, a.CreatedAt, GETDATE()) > 7;\n",
                &[2],
            ),
        ],
        &[
            "SELECT a.Id FROM dbo.A AS a, dbo.B AS b WHERE a.Id = b.AId AND @flag = 1\n",
            "SELECT a.Id, b.Id FROM dbo.Orders AS a, dbo.Customers AS b WHERE DATEDIFF(day, a.CreatedAt, b.CreatedAt) > 1;\n",
            "SELECT a.Id, b.Id FROM dbo.Orders AS a, dbo.Customers AS b WHERE a.CreatedAt > DATEADD(day, -7, b.CreatedAt);\n",
        ],
    );
}

#[test]
fn mssql_join_qualifiers_datediff_date_bucket_and_postgres_invariance() {
    check_rule(
        SqlDialect::Postgresql,
        "tables-without-join-condition",
        &[
            (
                "SELECT a.id, b.id\nFROM orders AS a, customers AS b\nWHERE LEAST(a.score, b.score) > 10;\n",
                &[2],
            ),
            (
                "SELECT public.orders.id, public.customers.id\nFROM public.orders, public.customers\nWHERE public.orders.subtotal + orders.tax > 100;\n",
                &[2],
            ),
        ],
        &[],
    );

    let bucket_join = "SELECT a.Id, b.Id\nFROM dbo.Orders AS a, dbo.Customers AS b\nWHERE a.CreatedAt > DATE_BUCKET(day, 1, GETDATE());\n";
    check_mssql_rule(
        "tables-without-join-condition",
        &[
            (
                "SELECT dbo.Orders.Id, dbo.Customers.Id\nFROM dbo.Orders, dbo.Customers\nWHERE DATEDIFF(day, dbo.Orders.CreatedAt, Orders.UpdatedAt) > 1;\n",
                &[2],
            ),
            (bucket_join, &[2]),
        ],
        &[
            "SELECT dbo.Orders.Id, dbo.Customers.Id\nFROM dbo.Orders, dbo.Customers\nWHERE DATEDIFF(day, dbo.Orders.CreatedAt, dbo.Customers.CreatedAt) > 1;\n",
            "SELECT dbo.Orders.Id, dbo.Customers.Id\nFROM dbo.Orders, dbo.Customers\nWHERE dbo.Orders.CreatedAt > DATEADD(day, -7, dbo.Customers.CreatedAt);\n",
        ],
    );
    check_mssql_rule("function-on-filter-column", &[], &[bucket_join]);

    let bucket_single =
        "SELECT a.Id FROM dbo.Orders AS a WHERE a.CreatedAt > DATE_BUCKET(day, 1, GETDATE());\n";
    let hazards = hazards_for(SqlDialect::Mssql, bucket_single);
    assert!(
        hazards.is_empty(),
        "expected 0 hazards for DATE_BUCKET filter, got: {hazards:?}"
    );
}

#[test]
fn grant_with_grant_option_and_granted_by_preserves_non_mssql_and_mssql_lines() {
    let grant_sql = "GRANT ALL PRIVILEGES\nTO PUBLIC\nWITH GRANT OPTION\nGRANTED BY admin;\n";
    let non_mssql = [
        SqlDialect::Postgresql,
        SqlDialect::Generic,
        SqlDialect::Mysql,
        SqlDialect::Sqlite,
        SqlDialect::Duckdb,
    ];
    for dialect in non_mssql {
        assert_eq!(
            rule_lines(dialect, grant_sql, "grant-or-revoke"),
            [1],
            "expected line 1 for {dialect:?}"
        );
    }

    check_mssql_rule(
        "grant-or-revoke",
        &[
            (
                "IF @Admin = 1 BEGIN GRANT ALL PRIVILEGES TO PUBLIC WITH GRANT OPTION GRANTED BY admin; END\n",
                &[1],
            ),
            (
                "IF @Admin = 1\nBEGIN\n    GRANT ALL PRIVILEGES\n    TO PUBLIC\n    WITH GRANT OPTION\n    GRANTED BY admin;\nEND\n",
                &[3],
            ),
            (
                "IF @Admin = 1\nBEGIN\n    GRANT SELECT ON dbo.Orders TO app_role;\n    GRANT ALL PRIVILEGES\n    TO PUBLIC\n    WITH GRANT OPTION\n    GRANTED BY admin;\nEND\n",
                &[3, 4],
            ),
        ],
        &[],
    );
}

#[test]
fn mssql_canonical_schema_and_database_join_qualifiers_and_table_reads() {
    let cross_db_join = "SELECT db1.dbo.Orders.Id, db2.dbo.Orders.Id\nFROM db1.dbo.Orders, db2.dbo.Orders\nWHERE db1.dbo.Orders.Id = db2.dbo.Orders.Id;\n";
    check_mssql_rule(
        "tables-without-join-condition",
        &[
            (
                "SELECT dbo.Orders.Id, dbo.Customers.Id\nFROM dbo.Orders, dbo.Customers\nWHERE DATEDIFF(day, dbo.Orders.CreatedAt, Orders.UpdatedAt) > 1;\n",
                &[2],
            ),
            (
                "SELECT dbo.Orders.Id, dbo.Customers.Id\nFROM dbo.Orders, dbo.Customers\nWHERE dbo.Orders.Id = Orders.ParentId;\n",
                &[2],
            ),
        ],
        &[
            "SELECT sales.Orders.Id, archive.Orders.Id\nFROM sales.Orders, archive.Orders\nWHERE sales.Orders.Id = archive.Orders.Id;\n",
            "SELECT dbo.Orders.Id, staging.Orders.Id\nFROM dbo.Orders, staging.Orders\nWHERE dbo.Orders.Id = staging.Orders.Id;\n",
            "SELECT sales.Orders.Id, archive.Orders.Id\nFROM sales.Orders, archive.Orders\nWHERE DATEDIFF(day, sales.Orders.CreatedAt, archive.Orders.CreatedAt) > 1;\n",
            cross_db_join,
        ],
    );

    check_mssql_rule(
        "table-read-twice",
        &[(
            "SELECT a.Id\nFROM AppDb..Orders AS a\nJOIN AppDb.dbo.Orders AS b ON a.Id = b.Id\nWHERE a.Id = 1;\n",
            &[3],
        )],
        &[
            cross_db_join,
            "SELECT a.Id\nFROM db1..Orders AS a\nJOIN db2..Orders AS b ON a.Id = b.Id\nWHERE a.Id = 1;\n",
        ],
    );
}

#[test]
fn mssql_wrapped_datediff_expressions_link_distinct_tables() {
    check_mssql_rule(
        "tables-without-join-condition",
        &[
            (
                "SELECT a.Id, b.Id\nFROM dbo.Orders AS a, dbo.Customers AS b\nWHERE ABS(DATEDIFF(day, a.X + a.Y, a.Z)) <= 7;\n",
                &[2],
            ),
            (
                "SELECT a.Id, b.Id\nFROM dbo.Orders AS a, dbo.Customers AS b\nWHERE ISNULL((SELECT DATEDIFF(day, a.CreatedAt, b.CreatedAt) FROM dbo.Other), 0) <= 7;\n",
                &[2],
            ),
        ],
        &[
            "SELECT a.Id, b.Id\nFROM dbo.Orders AS a, dbo.Customers AS b\nWHERE ABS(DATEDIFF(day, a.CreatedAt, b.CreatedAt)) <= 7;\n",
            "SELECT a.Id, b.Id\nFROM dbo.Orders AS a, dbo.Customers AS b\nWHERE ISNULL(DATEDIFF(day, a.CreatedAt, b.CreatedAt), 0) <= 7;\n",
            "SELECT a.Id, b.Id\nFROM dbo.Orders AS a, dbo.Customers AS b\nWHERE CAST(DATEDIFF(day, a.CreatedAt, b.CreatedAt) AS INT) > 1;\n",
            "SELECT a.Id, b.Id\nFROM dbo.Orders AS a, dbo.Customers AS b\nWHERE -DATEDIFF(day, a.CreatedAt, b.CreatedAt) > 1;\n",
            "SELECT a.Id, b.Id\nFROM dbo.Orders AS a, dbo.Customers AS b\nWHERE DATEDIFF(day, a.CreatedAt, b.CreatedAt) + 1 <= 7;\n",
            "SELECT a.Id, b.Id\nFROM dbo.Orders AS a, dbo.Customers AS b\nWHERE COALESCE(DATEDIFF_BIG(day, a.CreatedAt, b.CreatedAt), 0) <= 7;\n",
        ],
    );
}

#[test]
fn non_mssql_dml_ddl_anchor_lines_preserve_first_keyword_behavior() {
    let non_mssql = [
        SqlDialect::Generic,
        SqlDialect::Postgresql,
        SqlDialect::Mysql,
        SqlDialect::Sqlite,
        SqlDialect::Duckdb,
    ];
    let cases = [
        (
            "EXEC sp_executesql\n(\n    execute\n);",
            "sql-built-at-run-time",
            3u32,
        ),
        ("PREPARE drop AS\nDROP TABLE users;", "drop", 1u32),
        (
            "PREPARE truncate AS\nTRUNCATE TABLE users;",
            "truncate",
            1u32,
        ),
        (
            "PREPARE execute AS\nEXECUTE IMMEDIATE 'SELECT 1';",
            "sql-built-at-run-time",
            1u32,
        ),
    ];
    for dialect in non_mssql {
        for (sql, rule, expected_line) in cases {
            assert_eq!(
                rule_lines(dialect, sql, rule),
                [expected_line],
                "expected {rule} at line {expected_line} for {dialect:?} on:\n{sql}"
            );
        }
    }

    assert_eq!(
        rule_lines(
            SqlDialect::Mssql,
            "EXEC sp_executesql\n(\n    execute\n);",
            "sql-built-at-run-time",
        ),
        [1]
    );
}

fn assert_mssql_parses_all(queries: &[&str]) {
    for &sql in queries {
        let out = Sql::with_dialect(SqlDialect::Mssql)
            .lower_with_details(&repo_path("query.sql"), sql)
            .unwrap();
        assert!(out.rejected_statements.is_empty(), "rejected:\n{sql}");
    }
}

#[test]
fn mssql_subquery_correlation_canonicalizes_dbo_and_four_part_table_refs() {
    let misses = [
        "SELECT dbo.Orders.Id\nFROM dbo.Orders\nWHERE EXISTS (\n    SELECT 1\n    FROM archive.Orders\n    WHERE Orders.Status = 1\n);\n",
        "SELECT db1.dbo.Orders.Id\nFROM db1.dbo.Orders\nWHERE EXISTS (\n    SELECT 1\n    FROM db1.dbo.Orders\n    WHERE db1.dbo.Orders.Status = 1\n);\n",
        "SELECT db1.dbo.Orders.Id\nFROM db1.dbo.Orders\nWHERE EXISTS (\n    SELECT 1\n    FROM db1..Orders\n    WHERE db1.dbo.Orders.Status = 1\n);\n",
    ];
    assert_mssql_parses_all(&misses);

    check_mssql_rule(
        "subquery-refers-to-outer-table",
        &[
            (
                "SELECT Orders.Id\nFROM Orders\nWHERE EXISTS (\n    SELECT 1\n    FROM archive.Orders\n    WHERE archive.Orders.ParentId = dbo.Orders.Id\n);\n",
                &[4],
            ),
            (
                "SELECT db1.dbo.Orders.Id\nFROM db1.dbo.Orders\nWHERE EXISTS (\n    SELECT 1\n    FROM db2.dbo.Orders\n    WHERE db2.dbo.Orders.ParentId = db1.dbo.Orders.Id\n);\n",
                &[4],
            ),
            (
                "SELECT db1.dbo.Orders.Id, latest.Id\nFROM db1.dbo.Orders\nCROSS APPLY (\n    SELECT TOP 1 db2.dbo.Orders.Id\n    FROM db2.dbo.Orders\n    WHERE db2.dbo.Orders.ParentId = db1.dbo.Orders.Id\n) AS latest;\n",
                &[4],
            ),
            (
                "SELECT Orders.Id\nFROM AppDb..Orders\nWHERE EXISTS (\n    SELECT 1\n    FROM OtherDb.dbo.Orders\n    WHERE OtherDb.dbo.Orders.ParentId = AppDb.dbo.Orders.Id\n);\n",
                &[4],
            ),
        ],
        &misses,
    );

    check_rule(
        SqlDialect::Postgresql,
        "subquery-refers-to-outer-table",
        &[],
        &[
            "SELECT orders.id\nFROM orders\nWHERE EXISTS (\n    SELECT 1\n    FROM archive.orders\n    WHERE archive.orders.parent_id = dbo.orders.id\n);\n",
        ],
    );
}

#[test]
fn mssql_update_from_same_target_and_inner_cte_correlation() {
    let update_misses = [
        "UPDATE dbo.Orders\nSET Status = 1\nFROM dbo.Orders\nINNER JOIN dbo.Customers AS c ON c.Id = dbo.Orders.CustomerId\nWHERE c.Active = 1;\n",
        "UPDATE Orders\nSET Status = 1\nFROM dbo.Orders\nINNER JOIN dbo.Customers AS c ON c.Id = dbo.Orders.CustomerId\nWHERE c.Active = 1;\n",
        "UPDATE dbo.Orders\nSET Status = 1\nFROM dbo.Orders AS o\nINNER JOIN dbo.Customers AS c ON c.Id = o.CustomerId\nWHERE c.Active = 1;\n",
        "UPDATE dbo.Orders\nSET Status = 1\nFROM dbo.Customers AS c\nINNER JOIN dbo.Orders AS o ON o.CustomerId = c.Id\nWHERE c.Active = 1;\n",
    ];
    assert_mssql_parses_all(&update_misses);
    check_mssql_rule(
        "table-read-twice",
        &[
            (
                "UPDATE dbo.Orders\nSET Status = 1\nFROM dbo.Orders AS a\nINNER JOIN dbo.Orders AS b ON a.ParentId = b.Id\nWHERE b.Active = 1;\n",
                &[4],
            ),
            (
                "UPDATE dbo.Orders\nSET Total = sub.Total\nFROM (SELECT CustomerId, SUM(Amount) AS Total FROM dbo.Orders GROUP BY CustomerId) AS sub\nWHERE dbo.Orders.CustomerId = sub.CustomerId;\n",
                &[3],
            ),
        ],
        &update_misses,
    );
    check_rule(
        SqlDialect::Postgresql,
        "table-read-twice",
        &[(
            "UPDATE orders\nSET status = 1\nFROM orders\nINNER JOIN customers AS c ON c.id = orders.customer_id\nWHERE c.active = true;\n",
            &[3],
        )],
        &[],
    );

    let cte_correlated = "SELECT Id\nFROM dbo.Orders\nWHERE EXISTS (\n    WITH Orders AS (SELECT 1 AS Id)\n    SELECT 1\n    FROM Orders\n    WHERE dbo.Orders.Id = Orders.Id\n);\n";
    let cte_uncorrelated = "SELECT Id\nFROM dbo.Orders\nWHERE EXISTS (\n    WITH Orders AS (SELECT 1 AS Id)\n    SELECT 1\n    FROM Orders\n    WHERE Orders.Id = 1\n);\n";
    let outer_cte_correlated = "WITH Orders AS (SELECT 1 AS Id)\nSELECT Id\nFROM dbo.Orders\nWHERE EXISTS (\n    SELECT 1\n    FROM Orders\n    WHERE dbo.Orders.Id = Orders.Id\n);\n";
    assert_mssql_parses_all(&[cte_correlated, cte_uncorrelated, outer_cte_correlated]);
    check_mssql_rule(
        "subquery-refers-to-outer-table",
        &[(cte_correlated, &[5]), (outer_cte_correlated, &[5])],
        &[cte_uncorrelated],
    );
    check_rule(
        SqlDialect::Postgresql,
        "subquery-refers-to-outer-table",
        &[(
            "SELECT id\nFROM public.orders\nWHERE EXISTS (\n    WITH orders AS (SELECT 1 AS id)\n    SELECT 1\n    FROM orders\n    WHERE public.orders.id = orders.id\n);\n",
            &[5],
        )],
        &[
            "SELECT id\nFROM public.orders\nWHERE EXISTS (\n    WITH orders AS (SELECT 1 AS id)\n    SELECT 1\n    FROM orders\n    WHERE orders.id = 1\n);\n",
        ],
    );
}

#[test]
fn mssql_recursive_cte_alter_view_and_update_alias_hazards() {
    let recursive_org_tree = "\
WITH OrgTree (Id, Depth) AS (
    SELECT 1, 0
    UNION ALL
    SELECT t.Id + 1, t.Depth + 1 FROM OrgTree AS t WHERE t.Depth < 5
    UNION ALL
    SELECT t2.Id + 2, t2.Depth + 1 FROM OrgTree AS t2 WHERE t2.Depth < 5
)
SELECT Id, Depth FROM OrgTree WHERE Depth > 0;
";
    let recursive_correlated = "\
WITH Orders (Id) AS (
    SELECT Id FROM dbo.Orders WHERE Id = 1
    UNION ALL
    SELECT Id FROM dbo.Orders
    WHERE EXISTS (SELECT 1 FROM Orders WHERE dbo.Orders.Id = Orders.Id)
)
SELECT Id FROM Orders WHERE Id > 0;
";
    let recursive_uncorrelated = "\
WITH Orders (Id) AS (
    SELECT Id FROM dbo.Orders WHERE Id = 1
    UNION ALL
    SELECT Id FROM dbo.Orders
    WHERE EXISTS (SELECT 1 FROM Orders WHERE Orders.Id = 1)
)
SELECT Id FROM Orders WHERE Id > 0;
";
    assert_mssql_parses_all(&[
        recursive_org_tree,
        recursive_correlated,
        recursive_uncorrelated,
    ]);
    check_mssql_rule("table-read-twice", &[], &[recursive_org_tree]);
    check_rule(
        SqlDialect::Postgresql,
        "table-read-twice",
        &[(recursive_org_tree, &[6])],
        &[],
    );
    check_mssql_rule(
        "subquery-refers-to-outer-table",
        &[(recursive_correlated, &[5])],
        &[recursive_uncorrelated],
    );

    let alter_view_star = "ALTER VIEW dbo.ActiveOrders AS\nSELECT * FROM dbo.Orders;\n";
    let alter_view_count =
        "ALTER VIEW dbo.OrderCount AS\nSELECT COUNT(*) AS Cnt FROM dbo.Orders;\n";
    assert_mssql_parses_all(&[alter_view_star, alter_view_count]);
    let star_hits: Vec<(u32, String)> = hazards_for(SqlDialect::Mssql, alter_view_star)
        .into_iter()
        .map(|h| (h.line, h.rule))
        .collect();
    assert_eq!(star_hits, [(2, "select-star".to_owned())]);
    assert!(hazards_for(SqlDialect::Mssql, alter_view_count).is_empty());
    assert!(
        hazards_for(
            SqlDialect::Mysql,
            "ALTER VIEW active_orders AS SELECT * FROM orders;\n",
        )
        .is_empty()
    );

    let alias_update = "\
UPDATE Orders
SET Status = N'x'
FROM dbo.OrdersArchive AS Orders
WHERE EXISTS (SELECT 1 FROM dbo.Orders AS live WHERE live.Id = Orders.Id);
";
    let nested_alias_update = "\
UPDATE Orders
SET Status = N'x'
FROM (dbo.Customers AS c INNER JOIN dbo.OrdersArchive AS Orders ON c.Id = Orders.CustomerId)
WHERE EXISTS (SELECT 1 FROM dbo.Orders AS live WHERE live.Id = Orders.Id);
";
    let derived_alias_update = "\
UPDATE Orders
SET Status = N'x'
FROM (SELECT Id FROM dbo.OrdersArchive) AS Orders
WHERE EXISTS (SELECT 1 FROM dbo.Orders AS live WHERE live.Id = Orders.Id);
";
    assert_mssql_parses_all(&[alias_update, nested_alias_update, derived_alias_update]);
    for sql in [alias_update, nested_alias_update] {
        let hits: Vec<(u32, String)> = hazards_for(SqlDialect::Mssql, sql)
            .into_iter()
            .map(|h| (h.line, h.rule))
            .collect();
        assert_eq!(
            hits,
            [(4, "subquery-refers-to-outer-table".to_owned())],
            "unexpected hazards on:\n{sql}"
        );
    }
    check_mssql_rule("table-read-twice", &[(derived_alias_update, &[4])], &[]);
}

#[test]
fn mssql_update_from_shadowing_cte_matches_renamed_cte_controls() {
    let case2 = |cte: &str| {
        format!(
            "\
WITH {cte} AS (
    SELECT Id FROM dbo.Orders WHERE Id = 1
)
UPDATE dbo.Orders
SET Status = N'done'
FROM {cte} AS c
WHERE dbo.Orders.Id = c.Id
  AND EXISTS (SELECT 1 FROM dbo.Audit AS a WHERE a.OrderId = dbo.Orders.Id);
"
        )
    };
    let case3 = |cte: &str| {
        format!(
            "\
WITH {cte} AS (
    SELECT Id, Status FROM dbo.Orders WHERE Id = 1
)
UPDATE {cte}
SET Status = N'done'
FROM dbo.Orders AS src
WHERE {cte}.Id = src.Id
  AND EXISTS (SELECT 1 FROM dbo.Audit AS a WHERE a.OrderId = {cte}.Id);
"
        )
    };

    let pairs = [
        (
            super::mssql_shadowing_cte_update_case1("Orders"),
            super::mssql_shadowing_cte_update_case1("AuditRows"),
            vec![(10, "subquery-refers-to-outer-table")],
        ),
        (
            case2("Orders"),
            case2("OrderIds"),
            vec![
                (4, "table-read-twice"),
                (8, "subquery-refers-to-outer-table"),
            ],
        ),
        (
            case3("Orders"),
            case3("OrderCte"),
            vec![
                (6, "table-read-twice"),
                (8, "subquery-refers-to-outer-table"),
            ],
        ),
    ];

    for (shadowing, control, expected) in &pairs {
        assert_mssql_exact_hazards(control, expected);
        assert_mssql_exact_hazards(shadowing, expected);
    }

    let alias_overrides_cte = "\
WITH Orders AS (
    SELECT Id FROM dbo.Audit WHERE Id = 1
)
UPDATE Orders
SET Status = N'done'
FROM dbo.OrdersArchive AS Orders
WHERE EXISTS (SELECT 1 FROM dbo.Orders AS live WHERE live.Id = Orders.Id);
";
    assert_mssql_exact_hazards(
        alias_overrides_cte,
        &[(7, "subquery-refers-to-outer-table")],
    );
}

fn assert_mssql_exact_hazards(sql: &str, expected: &[(u32, &str)]) {
    assert_mssql_parses_all(&[sql]);
    let hits: Vec<(u32, String)> = hazards_for(SqlDialect::Mssql, sql)
        .into_iter()
        .map(|h| (h.line, h.rule))
        .collect();
    let want: Vec<(u32, String)> = expected
        .iter()
        .map(|&(line, rule)| (line, rule.to_owned()))
        .collect();
    assert_eq!(hits, want, "hazard mismatch on:\n{sql}");
}

#[test]
fn mssql_tvf_alias_update_cross_db_update_and_delete_targets() {
    let assert_exact = assert_mssql_exact_hazards;

    assert_exact(
        super::mssql_tvf_update_sql(false),
        &[(5, "subquery-refers-to-outer-table")],
    );
    assert_exact(
        super::mssql_tvf_update_sql(true),
        &[(5, "subquery-refers-to-outer-table")],
    );

    for src in [
        "StagingDb.dbo.OrdersStaging",
        "StagingDb.dbo.Orders",
        "StagingDb..Orders",
        "Srv.StagingDb.dbo.Orders",
    ] {
        assert_exact(
            &super::mssql_cross_db_update_sql(src),
            &[(8, "subquery-refers-to-outer-table")],
        );
    }

    assert_exact(
        "UPDATE StagingDb.dbo.Orders\nSET Status = 1\nFROM StagingDb..Orders AS src\nWHERE src.Id = 1;\n",
        &[],
    );

    assert_exact(
        super::mssql_delete_target_from_audit_sql(),
        &[
            (7, "subquery-refers-to-outer-table"),
            (7, "table-read-twice"),
        ],
    );
    assert_exact(
        "DELETE o\nFROM dbo.Orders AS o\nINNER JOIN dbo.Audit AS a ON o.Id = a.OrderId\nWHERE o.Status = N'open';\n",
        &[],
    );
    assert_exact(
        "DELETE dbo.Orders\nFROM dbo.Orders AS o\nWHERE o.Status = N'open';\n",
        &[],
    );
    assert_exact(
        &super::mssql_delete_shadowing_cte_source_sql("AuditRows"),
        &[(8, "subquery-refers-to-outer-table")],
    );
    assert_exact(
        &super::mssql_delete_shadowing_cte_source_sql("Orders"),
        &[(8, "subquery-refers-to-outer-table")],
    );
    assert_exact(
        "\
WITH Orders AS (
    SELECT Id FROM dbo.Audit WHERE Id = 1
)
DELETE Orders
FROM dbo.Customers AS c
WHERE Orders.Id = c.Id
  AND EXISTS (SELECT 1 FROM dbo.Orders AS live WHERE live.Id = Orders.Id);
",
        &[(7, "subquery-refers-to-outer-table")],
    );
    assert_exact(
        super::mssql_delete_tvf_alias_sql(),
        &[(4, "subquery-refers-to-outer-table")],
    );
    assert_exact(
        &super::mssql_delete_cross_db_sql("StagingDb.dbo.Orders"),
        &[],
    );
    assert_exact(
        "\
DELETE dbo.Orders
FROM StagingDb.dbo.Orders AS src
WHERE dbo.Orders.Id = src.Id
  AND EXISTS (SELECT 1 FROM dbo.Orders AS o2 WHERE o2.Id = dbo.Orders.Id);
",
        &[
            (4, "subquery-refers-to-outer-table"),
            (4, "table-read-twice"),
        ],
    );
    assert_exact(
        "DELETE StagingDb.dbo.Orders\nFROM StagingDb..Orders AS src\nWHERE src.Id = 1;\n",
        &[],
    );

    let mysql_delete = "\
DELETE orders
FROM audit AS a
WHERE EXISTS (SELECT 1 FROM orders AS o2 WHERE o2.id = orders.id);
";
    assert!(hazards_for(SqlDialect::Mysql, mysql_delete).is_empty());
}

#[test]
fn mssql_openjson_pivot_and_unpivot_statement_hazards() {
    assert_mssql_exact_hazards(super::mssql_openjson_shadow_with_sql(), &[]);
    assert_mssql_exact_hazards(super::mssql_openjson_shadow_default_sql(), &[]);
    assert_mssql_exact_hazards(
        super::mssql_openjson_subquery_sql(),
        &[(3, "select-star"), (10, "table-read-twice")],
    );
    assert_mssql_exact_hazards(
        "\
SELECT o.Id, j.[value]
FROM dbo.Orders AS o
CROSS APPLY OPENJSON((
    SELECT a.OrderId FROM dbo.Audit AS a WHERE a.OrderId = o.Id
)) AS j
WHERE o.Id = 1;
",
        &[(4, "subquery-refers-to-outer-table")],
    );

    assert_mssql_exact_hazards(super::mssql_pivot_shadow_sql(), &[]);
    assert_mssql_exact_hazards(super::mssql_unpivot_shadow_sql(), &[]);

    let expected_full = &[
        (3, "select-star"),
        (12, "subquery-refers-to-outer-table"),
        (13, "table-read-twice"),
    ];
    assert_mssql_exact_hazards(super::mssql_pivot_full_sql(), expected_full);
    assert_mssql_exact_hazards(super::mssql_unpivot_full_sql(), expected_full);

    let direct_table_pivot = "\
SELECT p.CustomerId, p.[Open]
FROM dbo.Orders
PIVOT (COUNT(Id) FOR Status IN ([Open], [Closed])) AS p
WHERE EXISTS (
    SELECT 1
    FROM dbo.Orders AS o2
    WHERE o2.Id = p.CustomerId
);
";
    assert_mssql_exact_hazards(
        direct_table_pivot,
        &[
            (5, "subquery-refers-to-outer-table"),
            (6, "table-read-twice"),
        ],
    );

    assert!(hazards_for(SqlDialect::Duckdb, super::duckdb_pivot_invariance_sql()).is_empty());
    let duck_shadow_hits: Vec<(u32, String)> =
        hazards_for(SqlDialect::Duckdb, super::duckdb_pivot_shadow_sql())
            .into_iter()
            .map(|h| (h.line, h.rule))
            .collect();
    assert_eq!(
        duck_shadow_hits,
        [(4, "subquery-refers-to-outer-table".to_owned())]
    );
}

#[test]
fn mssql_merge_statement_hazards_and_non_mssql_invariance() {
    let merge_full = "\
MERGE dbo.Orders AS t
USING (
    SELECT *
    FROM dbo.Orders
    WHERE Notes LIKE N'%urgent%'
) AS s
ON t.Id = s.Id
WHEN MATCHED THEN
    UPDATE SET t.Status = (
        SELECT *
        FROM dbo.Audit AS a
        WHERE a.OrderId = t.Id
    );
";
    assert_mssql_exact_hazards(
        merge_full,
        &[
            (3, "select-star"),
            (4, "table-read-twice"),
            (5, "leading-wildcard-like"),
            (10, "select-star"),
            (10, "subquery-refers-to-outer-table"),
        ],
    );

    let merge_same_table = "\
MERGE dbo.Orders AS t
USING dbo.Orders AS s
ON t.Id = s.CustomerId
WHEN MATCHED THEN
    UPDATE SET t.Status = N'done';
";
    assert_mssql_exact_hazards(merge_same_table, &[(2, "table-read-twice")]);

    let merge_cte_source = "\
WITH Orders AS (
    SELECT Id FROM dbo.Audit WHERE Id = 1
)
MERGE dbo.Orders AS t
USING Orders AS s
ON t.Id = s.Id
WHEN MATCHED THEN
    UPDATE SET t.Status = N'done';
";
    assert_mssql_exact_hazards(merge_cte_source, &[]);

    assert_mssql_exact_hazards(
        super::MSSQL_MERGE_INSERT_SUBQUERY_SQL,
        &[
            (7, "select-star"),
            (7, "subquery-refers-to-outer-table"),
            (8, "table-read-twice"),
        ],
    );

    let pg_merge = "\
MERGE INTO orders AS t
USING (
    SELECT *
    FROM orders
    WHERE notes LIKE '%urgent%'
) AS s
ON t.id = s.id
WHEN MATCHED THEN
    UPDATE SET status = (
        SELECT *
        FROM audit AS a
        WHERE a.order_id = t.id
    );
";
    assert!(hazards_for(SqlDialect::Postgresql, pg_merge).is_empty());
}

#[test]
fn mssql_openjson_and_tvf_subquery_correlation_and_table_hints() {
    let correlated_cases = [
        "\
SELECT o.Id
FROM dbo.Orders AS o
WHERE EXISTS (
    SELECT 1
    FROM OPENJSON(o.Notes) AS j
    WHERE j.[value] = N'urgent'
);
",
        "\
SELECT o.Id
FROM dbo.Orders AS o
WHERE EXISTS (
    SELECT 1
    FROM OPENJSON(o.Notes) AS o
    WHERE o.[value] = N'urgent'
);
",
        "\
SELECT o.Id
FROM dbo.Orders AS o
WHERE EXISTS (
    SELECT 1
    FROM dbo.Audit AS a
    CROSS APPLY OPENJSON(o.Notes) AS j
    WHERE j.[value] = N'urgent'
);
",
        "\
SELECT o.Id
FROM dbo.Orders AS o
WHERE EXISTS (
    SELECT 1
    FROM dbo.Audit AS a
    CROSS APPLY OPENJSON(o.Notes) AS o
    WHERE o.[value] = N'urgent'
);
",
        "\
SELECT o.Id
FROM dbo.Orders AS o
WHERE EXISTS (
    SELECT 1
    FROM STRING_SPLIT(o.Notes, N',') AS s
    WHERE s.[value] = N'urgent'
);
",
        "\
SELECT o.Id
FROM dbo.Orders AS o
WHERE EXISTS (
    SELECT 1
    FROM STRING_SPLIT(o.Notes, N',') AS o
    WHERE o.[value] = N'urgent'
);
",
    ];
    for sql in correlated_cases {
        assert_mssql_exact_hazards(sql, &[(4, "subquery-refers-to-outer-table")]);
    }

    assert_mssql_exact_hazards(
        "\
SELECT o.Id
FROM dbo.Orders AS o
WHERE o.Status IN (
    SELECT j.[value]
    FROM OPENJSON(o.Notes) AS j
    WHERE j.[value] = N'urgent'
);
",
        &[(4, "subquery-refers-to-outer-table")],
    );
    assert_mssql_exact_hazards(
        "\
SELECT o.Id, (
    SELECT TOP 1 j.[value]
    FROM OPENJSON(o.Notes) AS j
)
FROM dbo.Orders AS o
WHERE o.Id = 1;
",
        &[
            (2, "subquery-in-select-list"),
            (2, "subquery-refers-to-outer-table"),
        ],
    );

    let uncorrelated_cases = [
        "\
SELECT o.Id
FROM dbo.Orders AS o
WHERE EXISTS (
    SELECT 1
    FROM dbo.Audit AS a
    CROSS APPLY OPENJSON(a.Notes) AS j
    WHERE j.[value] = N'urgent'
);
",
        "\
SELECT o.Id
FROM dbo.Orders AS o
WHERE EXISTS (
    SELECT 1
    FROM dbo.Audit AS a
    CROSS APPLY STRING_SPLIT(a.Notes, N',') AS s
    WHERE s.[value] = N'urgent'
);
",
        super::MSSQL_TABLE_HINT_DIRECT_SQL,
        super::MSSQL_TABLE_HINT_SUBQUERY_SQL,
    ];
    for sql in uncorrelated_cases {
        assert_mssql_exact_hazards(sql, &[]);
    }

    assert_mssql_exact_hazards(
        super::MSSQL_TVF_SUBQUERY_SQL,
        &[(3, "select-star"), (10, "table-read-twice")],
    );

    let pg_tvf = "\
SELECT f.val
FROM get_items((SELECT * FROM orders WHERE id = 1)) AS f
WHERE EXISTS (SELECT 1 FROM orders AS o2 WHERE o2.id = 1);
";
    assert!(hazards_for(SqlDialect::Postgresql, pg_tvf).is_empty());
}

#[test]
fn mssql_pivot_unpivot_and_unaliased_openjson_join_anchor_lines() {
    let cross_join_pivot = "\
WITH c AS (
    SELECT a.Id
    FROM dbo.Audit AS a
    CROSS JOIN dbo.Customers AS c2 WHERE a.Id = 1
)
SELECT p.Id
FROM dbo.Orders AS o
CROSS JOIN (SELECT Id, Status FROM dbo.OrdersArchive WHERE Id = 1) AS src
    PIVOT (COUNT(Id) FOR Status IN ([Open], [Closed])) AS p
WHERE o.Id = 1;
";
    assert_mssql_exact_hazards(
        cross_join_pivot,
        &[
            (4, "tables-without-join-condition"),
            (8, "tables-without-join-condition"),
        ],
    );

    let cross_join_openjson = "\
WITH c AS (
    SELECT a.Id
    FROM dbo.Audit AS a
    CROSS JOIN dbo.Customers AS c2 WHERE a.Id = 1
)
SELECT o.Id
FROM dbo.Orders AS o
CROSS JOIN OPENJSON(N'[\"a\"]')
WHERE o.Id = 1;
";
    assert_mssql_exact_hazards(
        cross_join_openjson,
        &[
            (4, "tables-without-join-condition"),
            (8, "join-without-aliases"),
            (8, "tables-without-join-condition"),
        ],
    );

    let comma_join_pivot = "\
WITH c AS (
    SELECT a.Id
    FROM dbo.Audit AS a
    WHERE a.Id = 1
)
SELECT p.CustomerId
FROM dbo.Orders PIVOT (COUNT(Id) FOR Status IN ([Open], [Closed])) AS p, dbo.Customers AS c2
WHERE c2.Id = 1;
";
    assert_mssql_exact_hazards(comma_join_pivot, &[(7, "tables-without-join-condition")]);

    let comma_join_unpivot = "\
WITH c AS (
    SELECT a.Id
    FROM dbo.Audit AS a
    WHERE a.Id = 1
)
SELECT u.Id
FROM dbo.Orders UNPIVOT (Val FOR ColName IN (Status, Notes)) AS u, dbo.Customers AS c2
WHERE c2.Id = 1;
";
    assert_mssql_exact_hazards(comma_join_unpivot, &[(7, "tables-without-join-condition")]);

    let comma_join_openjson = "\
WITH c AS (
    SELECT a.Id
    FROM dbo.Audit AS a
    WHERE a.Id = 1
)
SELECT c2.Id
FROM OPENJSON(N'[\"a\"]'), dbo.Customers AS c2
WHERE c2.Id = 1;
";
    assert_mssql_exact_hazards(
        comma_join_openjson,
        &[
            (7, "join-without-aliases"),
            (7, "tables-without-join-condition"),
        ],
    );

    let duck_comma_pivot = "\
WITH c AS (
    SELECT a.id
    FROM audit AS a
    WHERE a.id = 1
)
SELECT p.customer_id
FROM orders PIVOT (COUNT(id) FOR status IN ('open', 'closed')) AS p, customers AS c2
WHERE c2.id = 1;
";
    let duck_hits: Vec<(u32, String)> = hazards_for(SqlDialect::Duckdb, duck_comma_pivot)
        .into_iter()
        .map(|h| (h.line, h.rule))
        .collect();
    assert_eq!(duck_hits, [(3, "tables-without-join-condition".to_owned())]);
}

#[test]
fn mssql_bare_hints_values_correlation_and_openjson_convert_anchors() {
    assert_mssql_exact_hazards(
        super::MSSQL_MERGE_BARE_HINTS_SELF_SQL,
        &[(2, "table-read-twice")],
    );

    let update_hint_self = "\
UPDATE dbo.Orders (ROWLOCK)
SET Status = N'x'
FROM dbo.Orders (NOLOCK)
WHERE dbo.Orders.Id = 1;
";
    assert_mssql_exact_hazards(update_hint_self, &[]);

    assert_mssql_exact_hazards(
        super::MSSQL_CROSS_APPLY_VALUES_SQL,
        &[(4, "subquery-refers-to-outer-table")],
    );

    let exists_cross_apply_values = "\
SELECT o.Id
FROM dbo.Orders AS o
WHERE EXISTS (
    SELECT 1
    FROM dbo.Audit AS a
    CROSS APPLY (VALUES (o.Id)) AS v(Val)
    WHERE a.OrderId = v.Val
);
";
    assert_mssql_exact_hazards(
        exists_cross_apply_values,
        &[
            (4, "subquery-refers-to-outer-table"),
            (6, "subquery-refers-to-outer-table"),
        ],
    );

    assert_mssql_exact_hazards(
        super::MSSQL_MERGE_USING_VALUES_SUBQUERY_SQL,
        &[(3, "select-star"), (4, "table-read-twice")],
    );

    let comma_openjson_convert = "\
WITH Cte AS (
    SELECT a.Id
    FROM dbo.Audit AS a
    WHERE a.Id = 1
)
SELECT j.[value], o.Id
FROM
    OPENJSON(CONVERT(NVARCHAR(MAX), N'[1,2]')) AS j,
    dbo.Orders AS o
WHERE o.Id = 1;
";
    assert_mssql_exact_hazards(
        comma_openjson_convert,
        &[(7, "tables-without-join-condition")],
    );

    let comma_openjson_coalesce = "\
WITH Cte AS (
    SELECT a.Id
    FROM dbo.Audit AS a
    WHERE a.Id = 1
)
SELECT j.[value], o.Id
FROM
    OPENJSON(COALESCE(N'[1]', N'[2]')) AS j,
    dbo.Orders AS o
WHERE o.Id = 1;
";
    assert_mssql_exact_hazards(
        comma_openjson_coalesce,
        &[(7, "tables-without-join-condition")],
    );

    let comma_openjson_after_cte_openjson = "\
WITH Cte AS (
    SELECT j0.[value]
    FROM OPENJSON(N'[0]') AS j0
    WHERE j0.[value] = N'0'
)
SELECT j.[value], o.Id
FROM
    OPENJSON(TRY_CONVERT(NVARCHAR(MAX), COALESCE(N'[1]', N'[2]'))) AS j,
    dbo.Orders AS o
WHERE o.Id = 1;
";
    assert_mssql_exact_hazards(
        comma_openjson_after_cte_openjson,
        &[(7, "tables-without-join-condition")],
    );

    let pg_lateral_values = "\
SELECT o.id, v.val
FROM orders AS o
CROSS JOIN LATERAL (VALUES (o.id)) AS v(val)
WHERE o.id = 1;
";
    assert!(hazards_for(SqlDialect::Postgresql, pg_lateral_values).is_empty());
}

#[test]
fn mssql_subquery_values_and_apply_nested_join_correlation() {
    assert_mssql_exact_hazards(
        super::MSSQL_APPLY_SELECT_VALUES_SQL,
        &[
            (4, "select-without-filter-or-limit"),
            (4, "subquery-refers-to-outer-table"),
        ],
    );
    assert_mssql_exact_hazards(
        super::MSSQL_SCALAR_SUBQUERY_VALUES_SQL,
        &[
            (2, "select-without-filter-or-limit"),
            (2, "subquery-in-select-list"),
            (2, "subquery-refers-to-outer-table"),
        ],
    );
    assert_mssql_exact_hazards(
        super::MSSQL_EXISTS_VALUES_SQL,
        &[(4, "subquery-refers-to-outer-table")],
    );
    assert_mssql_exact_hazards(super::MSSQL_UNCORRELATED_VALUES_SQL, &[]);

    let exists_uncorrelated_values = "\
SELECT o.Id
FROM dbo.Orders AS o
WHERE EXISTS (
    SELECT 1
    FROM (VALUES (1), (2)) AS v(Val)
    WHERE v.Val = 1
);
";
    assert_mssql_exact_hazards(exists_uncorrelated_values, &[]);

    let exists_local_apply_values = "\
SELECT o.Id
FROM dbo.Orders AS o
WHERE EXISTS (
    SELECT 1
    FROM dbo.Audit AS a
    CROSS APPLY (VALUES (a.OrderId)) AS v(Val)
    WHERE v.Val = 1
);
";
    assert_mssql_exact_hazards(
        exists_local_apply_values,
        &[(6, "subquery-refers-to-outer-table")],
    );

    let exists_apply_nested_values = "\
SELECT o.Id
FROM dbo.Orders AS o
WHERE EXISTS (
    SELECT 1
    FROM dbo.Customers AS c
    CROSS APPLY (
        dbo.Audit AS a
        INNER JOIN (VALUES (o.GhostCol)) AS v(Val) ON v.Val = a.OrderId
    )
    WHERE c.Id = 1
);
";
    assert_mssql_exact_hazards(
        exists_apply_nested_values,
        &[
            (4, "subquery-refers-to-outer-table"),
            (8, "subquery-refers-to-outer-table"),
        ],
    );

    assert_mssql_exact_hazards(
        super::MSSQL_APPLY_NESTED_LEADING_SELECT_SQL,
        &[(4, "subquery-refers-to-outer-table")],
    );
    assert_mssql_exact_hazards(
        super::MSSQL_APPLY_NESTED_LEADING_VALUES_SQL,
        &[(4, "subquery-refers-to-outer-table")],
    );
    assert_mssql_exact_hazards(
        super::MSSQL_APPLY_NESTED_JOINED_SELECT_SQL,
        &[(5, "subquery-refers-to-outer-table")],
    );

    let outer_apply_nested_joined_select = "\
SELECT o.Id, d.x
FROM dbo.Orders AS o
OUTER APPLY (
    dbo.Audit AS a
    INNER JOIN (SELECT o.GhostCol AS x) AS d ON d.x = a.OrderId
)
WHERE o.Id = 1;
";
    assert_mssql_exact_hazards(
        outer_apply_nested_joined_select,
        &[(5, "subquery-refers-to-outer-table")],
    );

    let left_join_nested_select_isolated = "\
SELECT o.Id, d.x
FROM dbo.Orders AS o
LEFT JOIN (
    dbo.Audit AS a
    INNER JOIN (SELECT o.GhostCol AS x) AS d ON d.x = a.OrderId
) ON a.OrderId = o.Id
WHERE o.Id = 1;
";
    assert_mssql_exact_hazards(left_join_nested_select_isolated, &[]);

    let pg_exists_values = "\
SELECT o.id
FROM orders AS o
WHERE EXISTS (
    SELECT 1
    FROM (VALUES (o.id)) AS v(val)
    WHERE v.val = 1
);
";
    assert!(hazards_for(SqlDialect::Postgresql, pg_exists_values).is_empty());
}

#[test]
fn mssql_niladic_keywords_not_treated_as_columns_in_hazards() {
    for niladic in ["SYSTEM_USER", "CURRENT_USER", "SESSION_USER", "USER"] {
        let sql = format!("SELECT o.Id FROM dbo.Orders AS o WHERE o.Status = LOWER({niladic});\n");
        assert_mssql_exact_hazards(&sql, &[]);
    }

    assert_mssql_exact_hazards(
        "SELECT o.Id FROM dbo.Orders AS o WHERE o.Status = LOWER([SYSTEM_USER]);\n",
        &[(1, "function-on-filter-column")],
    );
    assert_mssql_exact_hazards(
        "SELECT o.Id, c.Id FROM dbo.Orders AS o, dbo.Customers AS c WHERE o.Status = SYSTEM_USER;\n",
        &[(1, "tables-without-join-condition")],
    );
    assert_mssql_exact_hazards(
        "SELECT o.Id, c.Id FROM dbo.Orders AS o, dbo.Customers AS c WHERE o.Status = [SYSTEM_USER];\n",
        &[],
    );

    assert_eq!(
        rule_lines(
            SqlDialect::Postgresql,
            "SELECT o.id FROM orders AS o WHERE o.status = LOWER(system_user);\n",
            "function-on-filter-column",
        ),
        vec![1]
    );
    assert!(
        hazards_for(
            SqlDialect::Postgresql,
            "SELECT o.id, c.id FROM orders AS o, customers AS c WHERE o.status = system_user;\n",
        )
        .is_empty()
    );
}

#[test]
fn mssql_nested_join_on_clause_detects_outer_correlation() {
    let apply_nested_on = |cust_alias: &str, rhs_expr: &str| {
        format!(
            "\
SELECT o.Id
FROM dbo.Orders AS o
WHERE EXISTS (
    SELECT 1
    FROM dbo.Customers AS {cust_alias}
    CROSS APPLY (
        dbo.Audit AS a
        INNER JOIN dbo.OrdersArchive AS oa
            ON oa.Id = a.OrderId AND oa.Status = {rhs_expr}
    )
    WHERE {cust_alias}.Id = 1
);
"
        )
    };

    assert_mssql_exact_hazards(
        &apply_nested_on("c", "o.Status"),
        &[(4, "subquery-refers-to-outer-table")],
    );
    assert_mssql_exact_hazards(&apply_nested_on("c", "c.Region"), &[]);
    assert_mssql_exact_hazards(&apply_nested_on("o", "o.Region"), &[]);

    let inner_nested_on = "\
SELECT o.Id
FROM dbo.Orders AS o
WHERE EXISTS (
    SELECT 1
    FROM dbo.Customers AS c
    INNER JOIN (
        dbo.Audit AS a
        INNER JOIN dbo.OrdersArchive AS oa
            ON oa.Id = a.OrderId AND oa.Status = o.Status
    ) ON a.OrderId = c.Id
    WHERE c.Id = 1
);
";
    assert_mssql_exact_hazards(inner_nested_on, &[(4, "subquery-refers-to-outer-table")]);

    let pg_nested_on = "\
SELECT o.id
FROM orders AS o
WHERE EXISTS (
    SELECT 1
    FROM customers AS c
    INNER JOIN (
        audit AS a
        INNER JOIN orders_archive AS oa
            ON oa.id = a.order_id AND oa.status = o.status
    ) ON a.order_id = c.id
    WHERE c.id = 1
);
";
    assert!(hazards_for(SqlDialect::Postgresql, pg_nested_on).is_empty());
}

#[test]
fn mssql_variable_property_access_not_treated_as_column_in_hazards() {
    assert_mssql_exact_hazards(
        "SELECT o.Id FROM dbo.Orders AS o WHERE o.Latitude = ROUND(@p.Lat, 2);\n",
        &[],
    );
    assert_mssql_exact_hazards(
        "SELECT o.Id FROM dbo.Orders AS o WHERE o.Srid = ABS(@g.STSrid);\n",
        &[],
    );
    assert_mssql_exact_hazards(
        "SELECT o.Id FROM dbo.Orders AS o WHERE o.Latitude = ROUND(o.Location.Lat, 2);\n",
        &[(1, "function-on-filter-column")],
    );
    assert_mssql_exact_hazards(
        "SELECT o.Id FROM dbo.Orders AS o WHERE o.Srid = ABS([@g].STSrid);\n",
        &[(1, "function-on-filter-column")],
    );
    assert_mssql_exact_hazards(
        "SELECT o.Id, c.Id FROM dbo.Orders AS o, dbo.Customers AS c WHERE o.Srid = @g.STSrid;\n",
        &[(1, "tables-without-join-condition")],
    );
    assert_mssql_exact_hazards(
        "SELECT o.Id, c.Id FROM dbo.Orders AS o, dbo.Customers AS c WHERE DATEDIFF(day, o.CreatedAt, @u.CutoffDate) < 7;\n",
        &[
            (1, "function-on-filter-column"),
            (1, "tables-without-join-condition"),
        ],
    );
    assert_mssql_exact_hazards(
        "SELECT o.Id, [@g].Id FROM dbo.Orders AS o, dbo.Geoms AS [@g] WHERE o.Srid = [@g].STSrid;\n",
        &[],
    );
    assert_mssql_exact_hazards(
        "SELECT [@g].Id FROM dbo.Orders AS [@g] WHERE EXISTS (SELECT 1 FROM dbo.Audit AS a WHERE a.Id = @g.STSrid);\n",
        &[],
    );
    assert_mssql_exact_hazards(
        "SELECT [@g].Id FROM dbo.Orders AS [@g] WHERE EXISTS (SELECT 1 FROM dbo.Audit AS a WHERE a.Id = [@g].STSrid);\n",
        &[(1, "subquery-refers-to-outer-table")],
    );
    assert_eq!(
        rule_lines(
            SqlDialect::Generic,
            "SELECT o.id FROM orders AS o WHERE o.srid = ABS(@g.srid);\n",
            "function-on-filter-column",
        ),
        vec![1]
    );
    let generic_join =
        "SELECT o.id, c.id FROM orders AS o, customers AS c WHERE o.srid = @g.srid;\n";
    let generic_join_out = Sql::with_dialect(SqlDialect::Generic)
        .lower_with_details(&repo_path("query.sql"), generic_join)
        .unwrap();
    assert!(generic_join_out.rejected_statements.is_empty());
    assert!(generic_join_out.file_model.hazard_lines.is_empty());
}

#[test]
fn mssql_routine_headers_preserve_body_hazards_and_locations() {
    let sql = "ALTER PROCEDURE dbo.P AS BEGIN
SELECT * FROM Users;
UPDATE Users SET Active = 0;
END
GO
ALTER FUNCTION dbo.F() RETURNS INT AS BEGIN RETURN (SELECT COUNT(*) FROM Users); END
GO
CREATE PROCEDURE dbo.Q @id INT NULL AS BEGIN SELECT * FROM Users WHERE Id=@id; END
GO
CREATE PROCEDURE dbo.R WITH ENCRYPTION AS BEGIN SELECT * FROM Users; END
GO
ALTER PROCEDURE dbo.S WITH EXECUTE AS OWNER AS BEGIN DELETE FROM Users; END";
    let dialect = SqlDialect::Mssql;
    let output = Sql::with_dialect(dialect)
        .lower_with_details(&repo_path("query.sql"), sql)
        .unwrap();
    assert!(
        output.rejected_statements.is_empty(),
        "{:?}",
        output.rejected_statements
    );
    assert_eq!(rule_lines(dialect, sql, "select-star"), [2, 8, 10]);
    assert_eq!(rule_lines(dialect, sql, "count-without-filter"), [6]);
    assert_eq!(rule_lines(dialect, sql, "update-without-filter"), [3]);
    assert_eq!(rule_lines(dialect, sql, "delete-without-filter"), [12]);
}

#[test]
fn mssql_principal_guards_keep_queries_and_reject_incomplete_definitions() {
    let sql = "IF NOT EXISTS (SELECT * FROM sys.database_principals) CREATE USER [reader] FOR LOGIN [reader];
GO
IF NOT EXISTS (SELECT * FROM sys.server_principals) BEGIN CREATE LOGIN [reader] FROM WINDOWS; END
GO
IF NOT EXISTS (SELECT 1 FROM sys.database_principals) CREATE USER [reader] FOR LOGIN;";
    let output = Sql::with_dialect(SqlDialect::Mssql)
        .lower_with_details(&repo_path("query.sql"), sql)
        .unwrap();
    assert_eq!(
        output
            .rejected_statements
            .iter()
            .map(|s| s.line)
            .collect::<Vec<_>>(),
        [5]
    );
    assert_eq!(rule_lines(SqlDialect::Mssql, sql, "select-star"), [1, 3]);
}

#[test]
fn unwrapped_mssql_procedure_keeps_each_statement() {
    let sql =
        "ALTER PROCEDURE dbo.P @x INT AS\nSELECT * FROM dbo.T;\nUPDATE dbo.T SET active = 1;\nGO";
    assert_eq!(rule_lines(SqlDialect::Mssql, sql, "select-star"), [2]);
    assert_eq!(
        rule_lines(SqlDialect::Mssql, sql, "update-without-filter"),
        [3]
    );
}

const GUARDED_LOGIN: &str = "IF NOT EXISTS (
  SELECT 1 FROM sys.server_principals WHERE name = 'probe_login'
)
CREATE LOGIN [probe_login]
WITH PASSWORD = 'example-only-not-a-real-secret';";

fn mssql_rejected_lines(sql: &str) -> Vec<u32> {
    Sql::with_dialect(SqlDialect::Mssql)
        .lower_with_details(&repo_path("query.sql"), sql)
        .unwrap()
        .rejected_statements
        .iter()
        .map(|statement| statement.line)
        .collect()
}

#[test]
fn mssql_guarded_login_reports_its_plain_text_password_on_the_literal_line() {
    let wrapped = "IF NOT EXISTS (SELECT 1 FROM sys.server_principals)
BEGIN
  CREATE LOGIN [probe_login] WITH PASSWORD = N'example-only-not-a-real-secret';
END";
    let dialect = SqlDialect::Mssql;
    assert_eq!(rule_lines(dialect, GUARDED_LOGIN, "plain-text-secret"), [5]);
    assert_eq!(rule_lines(dialect, wrapped, "plain-text-secret"), [3]);
    assert_eq!(mssql_rejected_lines(GUARDED_LOGIN), Vec::<u32>::new());
}

#[test]
fn mssql_guarded_login_with_empty_password_or_windows_login_reports_no_secret() {
    for sql in [
        "IF NOT EXISTS (SELECT 1 FROM sys.server_principals)\nCREATE LOGIN [probe_login] WITH PASSWORD = '';",
        "IF NOT EXISTS (SELECT 1 FROM sys.server_principals)\nCREATE LOGIN [probe_login] FROM WINDOWS;",
    ] {
        assert_eq!(
            rule_lines(SqlDialect::Mssql, sql, "plain-text-secret"),
            Vec::<u32>::new(),
            "{sql}"
        );
        assert_eq!(mssql_rejected_lines(sql), Vec::<u32>::new(), "{sql}");
    }
}

#[test]
fn mssql_guarded_login_with_unrecognized_options_stays_rejected() {
    let sql = "IF NOT EXISTS (SELECT 1 FROM sys.server_principals)
CREATE LOGIN [probe_login] WITH PASSWORD = 'example-only', CHECK_POLICY = OFF;";
    assert_eq!(mssql_rejected_lines(sql), [1]);
}

#[test]
fn mssql_alter_and_create_or_alter_triggers_preserve_body_hazards_and_locations() {
    let dialect = SqlDialect::Mssql;
    for header in [
        "CREATE TRIGGER dbo.t ON dbo.x AFTER INSERT AS",
        "ALTER TRIGGER dbo.t ON dbo.x AFTER INSERT AS",
        "CREATE OR ALTER TRIGGER dbo.t ON dbo.x AFTER INSERT AS",
        "ALTER TRIGGER dbo.t ON dbo.x WITH EXECUTE AS OWNER AFTER INSERT AS",
        "CREATE OR ALTER TRIGGER dbo.t ON dbo.x WITH EXECUTE AS OWNER AFTER INSERT AS",
    ] {
        let sql =
            format!("{header}\nBEGIN\n  DROP TABLE dbo.orders;\n  SELECT * FROM dbo.audit;\nEND\n");
        let output = Sql::with_dialect(dialect)
            .lower_with_details(&repo_path("trigger.sql"), &sql)
            .unwrap();
        assert!(
            output.rejected_statements.is_empty(),
            "{header}: {:?}",
            output.rejected_statements
        );
        assert_eq!(rule_lines(dialect, &sql, "drop"), [3], "{header}");
        assert_eq!(rule_lines(dialect, &sql, "select-star"), [4], "{header}");
    }

    let unwrapped = "ALTER TRIGGER dbo.t ON dbo.x AFTER INSERT AS\nDROP TABLE dbo.orders;\nSELECT * FROM dbo.audit;\n";
    assert_eq!(mssql_rejected_lines(unwrapped), Vec::<u32>::new());
    assert_eq!(rule_lines(dialect, unwrapped, "drop"), [2]);
    assert_eq!(rule_lines(dialect, unwrapped, "select-star"), [3]);
}
