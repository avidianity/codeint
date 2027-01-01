use codeint_lang_sql::{RejectedSqlStatement, Sql, SqlDialect, SqlLowerOutput, flagged_line_rules};
use codeint_model::{
    FileScopeArtifact, LanguagePlugin, LowerError, RepoPath, SourceSet, TokenKind,
};

fn repo_path(path: &str) -> RepoPath {
    RepoPath::new(path).unwrap()
}

fn lower_generic(path: &str, src: &str) -> SqlLowerOutput {
    Sql::new()
        .lower_with_details(&repo_path(path), src)
        .unwrap_or_else(|err| panic!("expected {path} to lower cleanly: {err}"))
}

fn lower_dialect(dialect: SqlDialect, path: &str, src: &str) -> SqlLowerOutput {
    Sql::with_dialect(dialect)
        .lower_with_details(&repo_path(path), src)
        .unwrap_or_else(|err| panic!("expected {path} ({dialect}) to lower cleanly: {err}"))
}

#[test]
fn sql_plugin_shell_dialects_empty_comments_and_unparsable_files() {
    let sql = Sql::default();
    assert_eq!(sql.name(), "sql");
    assert_eq!(sql.dialect(), SqlDialect::Generic);
    assert_eq!(sql.extensions(), ["sql"]);
    assert!(!sql.has_imports());
    assert!(sql.has_hazard_rules());
    assert_eq!(sql.hazard_rules().len(), 32);
    let ranges = sql.reference_ranges().unwrap();
    for (metric, low, high) in [
        ("erosion", 0.000, 0.918),
        ("cognitive_complexity", 0.000, 0.902),
        ("verbosity", 0.000, 0.000),
        ("duplication", 0.000, 0.955),
    ] {
        let range = ranges
            .for_metric(metric)
            .unwrap_or_else(|| panic!("missing SQL reference range for {metric}"));
        assert_eq!(range.low, low);
        assert_eq!(range.high, high);
        assert_eq!(
            range.source,
            "codeint stratified panel of 77 SQL repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651"
        );
    }
    assert!(ranges.for_metric("import_cycles").is_none());
    assert!(
        sql.manifest_paths(&[repo_path("schema.sql")])
            .expect("manifest paths")
            .is_empty()
    );
    assert!(
        sql.analyze_manifests(Vec::new())
            .unwrap()
            .workspace_packages
            .is_empty()
    );
    assert!(
        sql.resolve_imports(&[], Vec::new(), Vec::new(), &[])
            .unwrap()
            .is_empty()
    );
    assert!(
        sql.analyze_manifests(Vec::new())
            .unwrap()
            .declared_dependencies
            .is_empty()
    );
    assert!(sql.entry_points(&[], Vec::new()).unwrap().is_empty());

    let dialect_labels: Vec<(&str, &str, String)> = [
        SqlDialect::Generic,
        SqlDialect::Postgresql,
        SqlDialect::Mysql,
        SqlDialect::Sqlite,
        SqlDialect::Duckdb,
    ]
    .into_iter()
    .map(|d| (d.as_str(), d.display_name(), d.to_string()))
    .collect();
    assert_eq!(
        dialect_labels,
        [
            ("generic", "generic SQL", "generic SQL".to_owned()),
            ("postgresql", "postgresql", "postgresql".to_owned()),
            ("mysql", "mysql", "mysql".to_owned()),
            ("sqlite", "sqlite", "sqlite".to_owned()),
            ("duckdb", "duckdb", "duckdb".to_owned()),
        ]
    );

    let unsupported = sql.lower(&repo_path("notes.txt"), "SELECT 1;\n", None);
    assert!(matches!(
        unsupported,
        Err(LowerError::UnsupportedFile { .. })
    ));

    let empty = lower_generic("empty.sql", "");
    assert_eq!(empty.file_model.source_lines, 0);
    assert!(empty.file_model.functions.is_empty());
    assert!(empty.file_model.tokens.is_empty());
    assert_eq!(empty.file_model.source_set, SourceSet::Production);
    assert!(!empty.file_model.program_start);
    assert!(empty.rejected_statements.is_empty());
    assert!(empty.parsed_statements.is_empty());

    let comment_only = lower_generic(
        "comments.sql",
        "-- leading comment\n\n/* multi\n   line\n   comment */\n",
    );
    assert_eq!(comment_only.file_model.source_lines, 0);
    assert!(comment_only.file_model.functions.is_empty());
    assert!(comment_only.file_model.tokens.is_empty());

    let unclosed = sql.lower(&repo_path("broken.sql"), "SELECT 'unclosed string", None);
    assert!(matches!(unclosed, Err(LowerError::Unparsable { .. })));

    let lf_src = "-- header\n\nSELECT a,\n       b\nFROM items;\n";
    let lf = lower_generic("q.sql", lf_src);
    let crlf = lower_generic("q.sql", &lf_src.replace('\n', "\r\n"));
    assert_eq!(lf.file_model.source_lines, 3);
    assert_eq!(crlf.file_model, lf.file_model);
}

#[test]
fn sql_statements_as_functions_and_object_naming() {
    let src = "\
CREATE TABLE users (
    id INT PRIMARY KEY,
    email TEXT
);

CREATE TABLE IF NOT EXISTS public.orders (
    id INT PRIMARY KEY
);

CREATE TEMP TABLE scratch (x INT);
CREATE UNLOGGED TABLE cache (k TEXT);
CREATE OR REPLACE VIEW analytics.monthly_totals AS SELECT 1;
CREATE MATERIALIZED VIEW mv_sales AS SELECT 1;
CREATE UNIQUE INDEX CONCURRENTLY IF NOT EXISTS public.idx_users_email ON users (email);
CREATE INDEX ON users (id);
CREATE TYPE mood AS ENUM ('sad', 'ok', 'happy');

BEGIN;
INSERT INTO users VALUES (1, 'a@b.com;still-in-string');
COMMIT;

SELECT id FROM users
";
    let out = lower_generic("schema.sql", src);
    let names: Vec<Option<&str>> = out
        .file_model
        .functions
        .iter()
        .map(|f| f.name.as_deref())
        .collect();
    assert_eq!(
        names,
        [
            Some("users"),
            Some("public.orders"),
            Some("scratch"),
            Some("cache"),
            Some("analytics.monthly_totals"),
            Some("mv_sales"),
            Some("public.idx_users_email"),
            None,
            Some("mood"),
            None,
            None,
            None,
            None,
        ]
    );
    assert_eq!(out.file_model.functions[0].line, 1);
    assert_eq!(out.file_model.functions[0].end_line, 4);
    assert_eq!(out.file_model.functions[0].source_lines, 4);
    assert_eq!(out.file_model.functions.last().unwrap().line, 22);
    assert_eq!(out.file_model.functions.last().unwrap().end_line, 22);

    let quoted = lower_generic("quoted.sql", "CREATE TABLE \"public\".\"Users\" (id INT);");
    assert_eq!(
        quoted.file_model.functions[0].name.as_deref(),
        Some("public.Users")
    );
}

#[test]
fn sql_decision_points_cognitive_complexity_and_duplication_tokens() {
    let src = "\
SELECT id,
       ROW_NUMBER() OVER (PARTITION BY dept ORDER BY salary DESC) AS rn,
       COUNT(*) AS total
FROM employees
GROUP BY id, dept, salary;

SELECT CASE
           WHEN score >= 90 THEN 'A'
           WHEN score >= 80 THEN 'B'
           ELSE 'C'
       END AS grade
FROM results
WHERE created_at BETWEEN '2026-01-01' AND '2026-12-31'
  AND active = true
  OR override = true;

SELECT a.id
FROM a
INNER JOIN b ON a.id = b.a_id
LEFT OUTER JOIN c ON b.id = c.b_id
UNION ALL
SELECT d.id FROM d
INTERSECT
SELECT e.id FROM e
EXCEPT
SELECT f.id FROM f;

SELECT id FROM a WHERE x IN (SELECT id FROM b) AND y IN (SELECT id FROM c);

SELECT id FROM a WHERE x IN (SELECT id FROM b WHERE z IN (SELECT id FROM c WHERE k = 1 AND m = 2));
";
    let out = lower_generic("metrics.sql", src);
    let scores: Vec<(u32, u32)> = out
        .file_model
        .functions
        .iter()
        .map(|f| (f.decision_points, f.cognitive_complexity))
        .collect();
    assert_eq!(scores, [(0, 0), (4, 4), (5, 5), (3, 3), (3, 6),]);
    assert!(scores[4].1 > scores[3].1);

    let create_or_replace =
        lower_generic("view.sql", "CREATE OR REPLACE VIEW v AS SELECT 1 FROM t;");
    assert_eq!(create_or_replace.file_model.functions[0].decision_points, 0);

    let upper_q = lower_generic("u.sql", "SELECT col_a FROM tbl_a WHERE col_a = 1;");
    let lower_q = lower_generic("l.sql", "select col_b from tbl_b where col_b = 2;");
    assert_eq!(
        upper_q.file_model.tokens.len(),
        lower_q.file_model.tokens.len()
    );
    for (u, l) in upper_q
        .file_model
        .tokens
        .iter()
        .zip(lower_q.file_model.tokens.iter())
    {
        assert_eq!(u.kind, l.kind);
        if u.kind == TokenKind::Other {
            assert_eq!(u.text_hash, l.text_hash);
        }
    }
    assert!(
        upper_q
            .file_model
            .tokens
            .iter()
            .any(|t| t.kind == TokenKind::Identifier)
    );
    assert!(
        upper_q
            .file_model
            .tokens
            .iter()
            .any(|t| t.kind == TokenKind::Literal)
    );
}

#[test]
fn sql_rejected_statement_keeps_token_metrics_and_does_not_affect_neighbors() {
    let src = "\
SELECT id
FROM orders
WHERE status = 'a'
   OR status = 'b'
   OR status = 'c';

THIS IS NOT VALID SQL SYNTAX AT ALL WHERE x = 1 AND y = 2;

SELECT dept
FROM employees
GROUP BY dept
HAVING dept = 'sales';
";
    let out = lower_generic("mixed.sql", src);
    assert_eq!(out.file_model.functions.len(), 3);
    assert_eq!(out.file_model.functions[1].line, 7);
    assert_eq!(out.file_model.functions[1].decision_points, 1);
    assert_eq!(out.file_model.functions[1].cognitive_complexity, 1);
    assert_eq!(out.parsed_statements.len(), 2);
    assert_eq!(
        out.rejected_statements,
        [RejectedSqlStatement {
            path: repo_path("mixed.sql"),
            line: 7,
            dialect: SqlDialect::Generic,
        }]
    );
    let flagged: Vec<(u32, &str)> = out
        .file_model
        .flagged_lines
        .iter()
        .map(|f| (f.line, f.rule.as_str()))
        .collect();
    assert_eq!(
        flagged,
        [
            (3, "or-chain-collapses-to-in"),
            (12, "having-without-aggregate"),
        ]
    );
}

#[test]
fn sql_flagged_line_rules_hits_and_near_misses() {
    let rules: Vec<&str> = flagged_line_rules().collect();
    assert_eq!(
        rules,
        ["or-chain-collapses-to-in", "having-without-aggregate"]
    );

    let or_hits = [
        (
            "SELECT id\nFROM t\nWHERE status = 'a'\n   OR status = 'b'\n   OR status = 'c';\n",
            3u32,
        ),
        (
            "SELECT id\nFROM t\nWHERE 1 = code OR 2 = code OR 3 = code;\n",
            3u32,
        ),
        (
            "SELECT id\nFROM t\nWHERE t.kind = -1 OR t.kind = 0 OR t.kind = 1;\n",
            3u32,
        ),
        (
            "UPDATE t\nSET active = false\nWHERE role = 'guest' OR role = 'trial' OR role = 'demo';\n",
            3u32,
        ),
    ];
    for (src, expected_line) in or_hits {
        let out = lower_generic("or_hit.sql", src);
        let matches: Vec<u32> = out
            .file_model
            .flagged_lines
            .iter()
            .filter(|f| f.rule == "or-chain-collapses-to-in")
            .map(|f| f.line)
            .collect();
        assert_eq!(matches, [expected_line], "expected hit on:\n{src}");
    }

    let or_misses = [
        "SELECT id FROM t WHERE status = 'a' OR status = 'b';",
        "SELECT id FROM t WHERE a = 1 OR b = 2 OR c = 3;",
        "SELECT id FROM t WHERE a = 1 OR a = 2 OR b = 3;",
        "SELECT id FROM t WHERE a = b OR a = c OR a = d;",
        "SELECT id FROM t WHERE a = f() OR a = g() OR a = h();",
        "SELECT id FROM t WHERE a = $1 OR a = $2 OR a = $3;",
        "SELECT id FROM t WHERE a = NULL OR a = NULL OR a = NULL;",
        "-- WHERE a = 1 OR a = 2 OR a = 3\nSELECT 'a = 1 OR a = 2 OR a = 3' FROM t;",
    ];
    for src in or_misses {
        let out = lower_generic("or_miss.sql", src);
        assert!(
            out.file_model.flagged_lines.is_empty(),
            "expected no flagged lines for:\n{src}\ngot: {:?}",
            out.file_model.flagged_lines
        );
    }

    let having_multiline = "\
SELECT dept
FROM emp
GROUP BY dept
HAVING
    dept = 'sales';
";
    let having_out = lower_generic("having_hit.sql", having_multiline);
    assert_eq!(having_out.file_model.flagged_lines.len(), 1);
    assert_eq!(having_out.file_model.flagged_lines[0].line, 4);
    assert_eq!(
        having_out.file_model.flagged_lines[0].rule,
        "having-without-aggregate"
    );

    let having_misses = [
        "SELECT dept FROM emp GROUP BY dept HAVING COUNT(*) > 5;",
        "SELECT dept FROM emp GROUP BY dept HAVING SUM(salary) > 100 AND dept = 'eng';",
        "SELECT dept FROM emp GROUP BY dept HAVING COALESCE(AVG(salary), 0) > 50;",
        "SELECT dept FROM emp GROUP BY dept HAVING ARRAY_AGG(id) IS NOT NULL;",
        "SELECT dept FROM emp GROUP BY dept HAVING GROUP_CONCAT(name) LIKE '%a%';",
        "SELECT dept FROM emp GROUP BY dept HAVING custom_agg(DISTINCT id) > 1;",
        "-- HAVING dept = 'sales'\nSELECT 'HAVING dept = 1' FROM emp;",
    ];
    for src in having_misses {
        let out = lower_generic("having_miss.sql", src);
        assert!(
            out.file_model.flagged_lines.is_empty(),
            "expected no flagged lines for:\n{src}\ngot: {:?}",
            out.file_model.flagged_lines
        );
    }
}

#[test]
fn sql_source_set_classification_and_templated_sql() {
    let generated_headers = [
        "-- PostgreSQL database dump\nCREATE TABLE a (id INT);\n",
        "-- Dumped by pg_dump version 16.0\nCREATE TABLE a (id INT);\n",
        "-- MySQL dump 10.13\nCREATE TABLE a (id INT);\n",
        "-- MariaDB database dump\nCREATE TABLE a (id INT);\n",
        "-- MariaDB dump 10.19\nCREATE TABLE a (id INT);\n",
        "-- Code generated by sqlc. DO NOT EDIT.\nSELECT 1;\n",
        "-- code generated by atlas; do not edit.\nSELECT 1;\n",
        "-- CODE GENERATED BY TOOL\n-- DO NOT EDIT.\nSELECT 1;\n",
    ];
    for src in generated_headers {
        let out = lower_generic("db/dump.sql", src);
        assert_eq!(out.file_model.source_set, SourceSet::Generated);
    }

    for late_header in [
        "-- PostgreSQL database dump",
        "-- Code generated by sqlc. DO NOT EDIT.",
    ] {
        let late = format!("{}{late_header}\nSELECT 1;\n", "\n".repeat(25));
        assert_eq!(
            lower_generic("db/late.sql", &late).file_model.source_set,
            SourceSet::Production
        );
    }
    assert_eq!(
        lower_generic(
            "db/string_only.sql",
            "SELECT '-- Code generated. DO NOT EDIT.';\n"
        )
        .file_model
        .source_set,
        SourceSet::Production
    );

    for marker in [
        "CREATE TABLE a (id INT);\n--> statement-breakpoint\nCREATE TABLE b (id INT);\n",
        "-- atlas:txmode none\nCREATE TABLE a (id INT);\n",
        "-- atlas:nolint DS103\nDROP TABLE a;\n",
    ] {
        assert_eq!(
            lower_generic("migrations/001.sql", marker)
                .file_model
                .source_set,
            SourceSet::Generated
        );
    }

    for (path, expected) in [
        (
            "prisma/migrations/20260101_init/migration.sql",
            SourceSet::Generated,
        ),
        (
            "apps/web/prisma/migrations/001/migration.sql",
            SourceSet::Generated,
        ),
        ("drizzle/0000_init.sql", SourceSet::Generated),
        ("packages/db/drizzle/0001_add.sql", SourceSet::Generated),
        ("migrations/001_init.sql", SourceSet::Production),
        ("db/migrations/002_users.sql", SourceSet::Production),
        ("test/seed.sql", SourceSet::Test),
        ("db/tests/queries.sql", SourceSet::Test),
        ("sql/fixtures/users.sql", SourceSet::Test),
        ("pkg/testdata/case.sql", SourceSet::Test),
        ("queries/users.test.sql", SourceSet::Test),
        ("smoke.test.sql", SourceSet::Test),
        ("queries/test_users.sql", SourceSet::Test),
        ("test_root.sql", SourceSet::Test),
        ("sql/test.sql", SourceSet::Production),
    ] {
        let out = lower_generic(path, "SELECT 1;\n");
        assert_eq!(out.file_model.source_set, expected, "path {path}");
    }

    for templated in [
        "SELECT * FROM {{ ref('users') }};",
        "{% if target.name == 'prod' %}SELECT 1;{% endif %}",
        "SELECT * FROM <%= table_name %>;",
    ] {
        let err = Sql::new()
            .lower(&repo_path("models/m.sql"), templated, None)
            .expect_err("expected templated SQL to be rejected");
        assert!(
            matches!(err, LowerError::Unparsable { ref message } if message == "templated SQL"),
            "unexpected error for {templated}: {err:?}"
        );
    }

    let safe_braces = "\
-- {{ comment template }}
/* {% block comment %} */
SELECT '{{ single_quoted }}',
       \"{{ double_quoted }}\",
       $$ {{ dollar_quoted }} $$
FROM items;
";
    let safe_out = lower_dialect(SqlDialect::Postgresql, "safe.sql", safe_braces);
    assert_eq!(safe_out.file_model.functions.len(), 1);

    let safe_backtick = "SELECT `{{ col }}` FROM items;";
    let mysql_safe = lower_dialect(SqlDialect::Mysql, "safe.sql", safe_backtick);
    assert_eq!(mysql_safe.file_model.functions.len(), 1);
}

fn fn_summary(out: &SqlLowerOutput) -> Vec<(Option<&str>, u32, u32, u32, u32)> {
    out.file_model
        .functions
        .iter()
        .map(|f| {
            (
                f.name.as_deref(),
                f.line,
                f.end_line,
                f.decision_points,
                f.cognitive_complexity,
            )
        })
        .collect()
}

#[test]
fn postgresql_dialect_routines_and_backslash_commands() {
    let src = "\
\\set ON_ERROR_STOP on
\\echo 'deploying function'

CREATE OR REPLACE FUNCTION public.compute_tier(p_total INT, p_active BOOLEAN)
RETURNS TEXT
LANGUAGE plpgsql
AS $$
-- comment inside body

DECLARE
    v_i INT := 0;
BEGIN
    IF p_active AND p_total > 100 THEN
        IF p_total > 500 THEN
            RETURN 'platinum';
        END IF;
        RETURN 'gold';
    ELSIF p_total > 50 THEN
        WHILE v_i < 3 LOOP
            v_i := v_i + 1;
        END LOOP;
        RETURN 'silver';
    END IF;
    FOR v_i IN 1..2 LOOP
        PERFORM 1;
    END LOOP;
    RETURN 'bronze';
EXCEPTION
    WHEN division_by_zero THEN
        RETURN 'error';
END;
$$;

DO $block$
BEGIN
    CREATE TEMP TABLE IF NOT EXISTS scratch_pg (id INT);
    PERFORM id FROM users FOR UPDATE;
    IF EXISTS (SELECT 1 FROM users) THEN
        RAISE NOTICE 'ok';
    END IF;
    DROP TABLE IF EXISTS scratch_pg;
END;
$block$;

SELECT id::int, name FROM users WHERE code ~ '^A' AND active;
";
    let out = lower_dialect(SqlDialect::Postgresql, "pg/routines.sql", src);
    assert_eq!(
        fn_summary(&out),
        [
            (Some("public.compute_tier"), 4, 32, 7, 10),
            (None, 34, 43, 2, 3),
            (None, 45, 45, 1, 1),
        ]
    );
    assert_eq!(out.file_model.functions[0].source_lines, 27);
    assert_eq!(out.parsed_statements.len(), 2);
    assert_eq!(
        out.rejected_statements,
        [RejectedSqlStatement {
            path: repo_path("pg/routines.sql"),
            line: 34,
            dialect: SqlDialect::Postgresql,
        }]
    );
    assert_eq!(out.file_model.source_lines, 40);
}

#[test]
fn mysql_dialect_delimiters_routines_and_syntax() {
    let src = "\
# mysql hash comment
DELIMITER //
CREATE DEFINER = 'admin'@'localhost' PROCEDURE refresh_stats(IN p_limit INT)
BEGIN
    DECLARE v_done INT DEFAULT 0;
    DECLARE CONTINUE HANDLER FOR NOT FOUND SET v_done = 1;
    IF p_limit > 0 THEN
        WHILE v_done = 0 DO
            INSERT INTO stats SET total = 1;
            SET v_done = 1;
        END WHILE;
    ELSEIF p_limit = 0 THEN
        DELETE FROM stats WHERE total = 0;
    END IF;
END //
DELIMITER ;

SELECT `id`, `name` FROM `users` LIMIT 10, 20;
";
    let out = lower_dialect(SqlDialect::Mysql, "mysql/proc.sql", src);
    assert_eq!(
        fn_summary(&out),
        [(Some("refresh_stats"), 3, 15, 4, 5), (None, 18, 18, 0, 0),]
    );
    assert_eq!(out.parsed_statements.len(), 1);
    assert_eq!(
        out.rejected_statements,
        [RejectedSqlStatement {
            path: repo_path("mysql/proc.sql"),
            line: 3,
            dialect: SqlDialect::Mysql,
        }]
    );
}

#[test]
fn sqlite_dialect_untyped_tables_and_triggers() {
    let src = "\
CREATE TABLE notes (id, body);

CREATE TEMP TRIGGER notes_after_insert
AFTER INSERT ON notes
FOR EACH ROW
BEGIN
    UPDATE audit
    SET label = CASE
        WHEN NEW.body GLOB 'err*' THEN 'error'
        ELSE 'ok'
    END
    WHERE note_id = NEW.id;
    INSERT OR REPLACE INTO [search_index] VALUES (NEW.id, NEW.body);
END;

SELECT [id] FROM notes WHERE body GLOB 'a*';
";
    let out = lower_dialect(SqlDialect::Sqlite, "sqlite/app.sql", src);
    assert_eq!(
        fn_summary(&out),
        [
            (Some("notes"), 1, 1, 0, 0),
            (Some("notes_after_insert"), 3, 14, 1, 1),
            (None, 16, 16, 0, 0),
        ]
    );
    assert_eq!(out.parsed_statements.len(), 3);
    assert!(out.rejected_statements.is_empty());
}

#[test]
fn duckdb_dialect_macros_dot_commands_and_syntax() {
    let src = "\
.mode box
.headers on
.timer on

CREATE OR REPLACE TEMP MACRO add_one(x) AS x + 1;

CREATE MACRO analytics.top_sales(min_amt) AS TABLE
SELECT * EXCLUDE (internal_notes),
       {'nested': {'k': 1}} AS meta,
FROM sales
WHERE amount > min_amt AND active = true
ORDER BY ALL;

FROM sales SELECT id, amount;
";
    let out = lower_dialect(SqlDialect::Duckdb, "duck/report.sql", src);
    assert_eq!(
        fn_summary(&out),
        [
            (Some("add_one"), 5, 5, 0, 0),
            (Some("analytics.top_sales"), 7, 12, 1, 1),
            (None, 14, 14, 0, 0),
        ]
    );
    assert_eq!(out.parsed_statements.len(), 3);
    assert!(out.rejected_statements.is_empty());
    assert_eq!(out.file_model.source_lines, 11);
}

#[test]
fn bare_cr_bytes_preserve_line_bounds_matching_str_lines() {
    let src = "CREATE TABLE t (\r\rid INT\r\n);\r\r\nSELECT * FROM t;\r\nDROP TABLE t;\r\n";
    let line_count = u32::try_from(src.lines().count()).expect("line count fits u32");
    let out = lower_dialect(SqlDialect::Postgresql, "mixed/bare_cr.sql", src);
    assert_eq!(line_count, 4);
    assert!(
        out.file_model
            .hazard_lines
            .iter()
            .any(|h| h.rule == "select-star" && h.line == 3)
    );
    assert!(
        out.file_model
            .hazard_lines
            .iter()
            .any(|h| h.rule == "drop" && h.line == 4)
    );
    for hazard in &out.file_model.hazard_lines {
        assert!(
            hazard.line >= 1 && hazard.line <= line_count,
            "hazard line {} outside 1..={line_count}",
            hazard.line
        );
    }
    for func in &out.file_model.functions {
        assert!(func.line >= 1 && func.end_line <= line_count);
    }
}

#[test]
fn dollar_ident_at_eof_and_eol_does_not_panic() {
    for dialect in [
        SqlDialect::Generic,
        SqlDialect::Postgresql,
        SqlDialect::Mysql,
        SqlDialect::Sqlite,
        SqlDialect::Duckdb,
    ] {
        let out = lower_dialect(dialect, "eof_dollar.sql", "SELECT $SENTINEL_TOK_3");
        assert_eq!(out.file_model.functions.len(), 1);
    }
    for dialect in [SqlDialect::Postgresql, SqlDialect::Duckdb] {
        let out = lower_dialect(dialect, "eol_dollar.sql", "SELECT $user_id\nFROM users;\n");
        assert_eq!(out.file_model.functions.len(), 1);
    }
}

#[test]
fn deep_left_leaning_binary_expressions_do_not_overflow_stack() {
    let sum_terms = vec!["1"; 2500].join(" + ");
    let sum_sql = format!("SELECT {sum_terms} FROM t;\n");
    let sum_out = lower_generic("deep_sum.sql", &sum_sql);
    assert_eq!(sum_out.parsed_statements.len(), 1);
    assert!(sum_out.rejected_statements.is_empty());

    let concat_terms = vec!["'x'"; 2500].join(" || ");
    let concat_sql = format!("SELECT {concat_terms} FROM t;\n");
    let concat_out = lower_generic("deep_concat.sql", &concat_sql);
    assert_eq!(concat_out.parsed_statements.len(), 1);
    assert!(concat_out.rejected_statements.is_empty());

    let or_terms: Vec<String> = (1..=2500).map(|i| format!("a = {i}")).collect();
    let or_sql = format!("SELECT a FROM t WHERE {};\n", or_terms.join(" OR "));
    let or_out = lower_generic("deep_or.sql", &or_sql);
    assert_eq!(or_out.parsed_statements.len(), 1);
    assert!(or_out.rejected_statements.is_empty());
    assert!(
        or_out
            .file_model
            .flagged_lines
            .iter()
            .any(|f| f.rule == "or-chain-collapses-to-in")
    );
}

#[test]
fn create_view_with_begin_and_trigger_columns_splits_next_statement() {
    let src = "\
CREATE VIEW v AS SELECT begin, trigger FROM events WHERE id = 1;
DELETE FROM users;
";
    let out = lower_generic("view_then_delete.sql", src);
    assert_eq!(out.file_model.functions.len(), 2);
    assert_eq!(out.parsed_statements.len(), 2);
    assert!(out.rejected_statements.is_empty());
    assert!(
        out.file_model
            .hazard_lines
            .iter()
            .any(|h| h.line == 2 && h.rule == "delete-without-filter")
    );
}

#[test]
fn having_referencing_aggregate_select_alias_is_not_flagged() {
    let aliased_agg = "\
SELECT user_id, COUNT(*) AS cnt
FROM orders
WHERE active = 1
GROUP BY user_id
HAVING cnt > 5;
";
    let out = lower_generic("having_agg_alias.sql", aliased_agg);
    assert!(
        !out.file_model
            .flagged_lines
            .iter()
            .any(|f| f.rule == "having-without-aggregate")
    );

    let aliased_non_agg = "\
SELECT user_id, name AS n
FROM orders
GROUP BY user_id, name
HAVING n = 'a';
";
    let out_non_agg = lower_generic("having_non_agg_alias.sql", aliased_non_agg);
    assert!(
        out_non_agg
            .file_model
            .flagged_lines
            .iter()
            .any(|f| f.rule == "having-without-aggregate")
    );
}

#[test]
fn having_on_implicit_aggregate_group_is_not_flagged() {
    let implicit_group_queries = [
        "SELECT COUNT(*) FROM (SELECT 1) AS t HAVING 1 = 0;\n",
        "SELECT COUNT(*) AS n FROM (SELECT 1) AS t HAVING 1 = 0;\n",
        "SELECT COUNT(*) FROM (SELECT 1 WHERE 0) AS t HAVING 1 = 0;\n",
        "SELECT COUNT(*) FROM emp WHERE 1 = 0 HAVING 1 = 0;\n",
        "SELECT SUM(salary) FROM emp HAVING 1 = 0;\n",
    ];
    for src in implicit_group_queries {
        let out = lower_generic("implicit_group_having.sql", src);
        assert!(
            !out.file_model
                .flagged_lines
                .iter()
                .any(|f| f.rule == "having-without-aggregate"),
            "expected implicit aggregate group HAVING to stay unflagged for:\n{src}\ngot: {:?}",
            out.file_model.flagged_lines
        );
    }

    let redundant_having_queries = [
        "SELECT dept, COUNT(*) FROM emp GROUP BY dept HAVING dept = 'sales';\n",
        "SELECT dept FROM emp GROUP BY dept HAVING 1 = 0;\n",
        "SELECT COUNT(*) OVER () FROM emp HAVING 1 = 0;\n",
        "SELECT (SELECT COUNT(*) FROM other) FROM emp HAVING 1 = 0;\n",
    ];
    for src in redundant_having_queries {
        let out = lower_generic("grouped_having.sql", src);
        assert!(
            out.file_model
                .flagged_lines
                .iter()
                .any(|f| f.rule == "having-without-aggregate"),
            "expected redundant HAVING to be flagged for:\n{src}\ngot: {:?}",
            out.file_model.flagged_lines
        );
    }
}

#[test]
fn pg_routine_body_expansion_aligns_when_preceded_by_dollar_default() {
    let src = "\
CREATE FUNCTION greet(prefix TEXT DEFAULT $$hi$$)
RETURNS TEXT
AS $body$
-- comment inside body

BEGIN
  IF prefix = 'a' THEN
    RETURN 'b';
  END IF;
  RETURN prefix;
END;
$body$ LANGUAGE plpgsql;
";
    let out = lower_dialect(SqlDialect::Postgresql, "pg_dollar_default.sql", src);
    assert_eq!(out.file_model.source_lines, 10);
    assert_eq!(out.file_model.functions.len(), 1);
    assert_eq!(out.file_model.functions[0].source_lines, 10);
}

#[test]
fn pg_cli_scanner_respects_escaped_quotes_in_e_strings() {
    let src = "SELECT E'hello\\'\n\\dt' FROM users WHERE id = 1;\n";
    let out = lower_dialect(SqlDialect::Postgresql, "pg_e_string.sql", src);
    assert_eq!(out.parsed_statements.len(), 1);
    assert!(out.rejected_statements.is_empty());
}

#[test]
fn plpgsql_cursor_for_select_does_not_leak_routine_block_depth() {
    let src = "\
CREATE FUNCTION scan_items() RETURNS INT AS $$
DECLARE
  cur CURSOR FOR SELECT id FROM items WHERE id = 1;
BEGIN
  IF 1 = 1 THEN
    RETURN 1;
  END IF;
  RETURN 0;
END;
$$ LANGUAGE plpgsql;
";
    let out = lower_dialect(SqlDialect::Postgresql, "pg_cursor.sql", src);
    assert_eq!(out.file_model.functions.len(), 1);
    assert_eq!(out.file_model.functions[0].cognitive_complexity, 1);
    assert_eq!(out.file_model.functions[0].decision_points, 1);

    let open_src = "\
CREATE FUNCTION open_items() RETURNS INT AS $$
DECLARE
  cur REFCURSOR;
BEGIN
  OPEN cur FOR SELECT id FROM items WHERE id = 1;
  IF 1 = 1 THEN
    RETURN 1;
  END IF;
  RETURN 0;
END;
$$ LANGUAGE plpgsql;
";
    let open_out = lower_dialect(SqlDialect::Postgresql, "pg_open_cursor.sql", open_src);
    assert_eq!(open_out.file_model.functions.len(), 1);
    assert_eq!(open_out.file_model.functions[0].cognitive_complexity, 1);
    assert_eq!(open_out.file_model.functions[0].decision_points, 1);
}

#[test]
fn mssql_dialect_registration_lexing_scope_and_template_markers() {
    let sql = Sql::new();
    assert_eq!(
        sql.known_dialects(),
        vec!["postgresql", "mysql", "sqlite", "duckdb", "mssql"]
    );
    assert_eq!(SqlDialect::Mssql.as_str(), "mssql");
    assert_eq!(SqlDialect::Mssql.display_name(), "mssql");
    assert_eq!(SqlDialect::Mssql.to_string(), "mssql");

    let unknown = sql.lower(&repo_path("q.sql"), "SELECT 1;\n", Some("oracle"));
    assert!(matches!(unknown, Err(LowerError::UnsupportedFile { .. })));

    let tsql_syntax = "\
/* outer /* nested {{ ignored }} */ still comment {{ ignored }} */
SELECT TOP 5
    [Id],
    [Label]]{{ok}}] AS [Label],
    CONVERT(INT, '42') AS [Num],
    TRY_CONVERT(DATE, '2026-01-01') AS [Dt],
    N'hello {{ not_template }}' AS [Greeting],
    $19.95 AS [Price],
    @@ROWCOUNT AS [Rows]
FROM [dbo].[Orders]
WHERE [Owner] = @Owner AND [Bucket] IN (SELECT [Id] FROM #TempIds);
";
    let lowered = sql
        .lower(&repo_path("mssql/query.sql"), tsql_syntax, Some("mssql"))
        .expect("mssql query lowers cleanly");
    assert_eq!(lowered.functions.len(), 1);
    assert!(lowered.diagnostics.is_empty(), "{:?}", lowered.diagnostics);

    let templated = sql.lower(
        &repo_path("mssql/templated.sql"),
        "SELECT [Id] FROM {{ ref('orders') }};\n",
        Some("mssql"),
    );
    assert!(matches!(
        templated,
        Err(LowerError::Unparsable { ref message }) if message == "templated SQL"
    ));

    let ddl = sql
        .lower(
            &repo_path("mssql/schema.sql"),
            "CREATE TABLE [dbo].[Orders] ([Id] INT PRIMARY KEY, [Total] MONEY);\n",
            Some("mssql"),
        )
        .expect("mssql ddl lowers");
    let scope = sql
        .analyze_scope(
            "",
            Some("mssql"),
            vec![FileScopeArtifact {
                path: "mssql/schema.sql".to_owned(),
                source_set: ddl.source_set,
                artifact: ddl.scope_artifact.expect("scope artifact"),
            }],
        )
        .expect("mssql scope analysis succeeds");
    assert_eq!(scope.summaries.len(), 1);
    assert!(
        scope.summaries[0]
            .fields
            .iter()
            .any(|field| field.key == "dialect" && field.value == "mssql")
    );
    assert!(
        scope.summaries[0]
            .fields
            .iter()
            .any(|field| field.key == "tables" && field.value == "1")
    );
}

fn check_mssql_case(
    path: &str,
    src: &str,
    expected: &[(Option<&str>, u32, u32, u32, u32)],
    expected_parsed: usize,
) -> SqlLowerOutput {
    let out = lower_dialect(SqlDialect::Mssql, path, src);
    assert_eq!(fn_summary(&out), expected, "unexpected summary for {path}");
    assert_eq!(
        out.parsed_statements.len(),
        expected_parsed,
        "unexpected parsed count for {path}; rejected: {:?}",
        out.rejected_statements
    );
    out
}

#[test]
fn mssql_go_batches_and_sqlcmd_directives() {
    let out = check_mssql_case(
        "mssql/batches.sql",
        "\
:setvar db AppDb
:on error exit
:r ./seed.sql
USE [AppDb]
GO
SELECT 'line 1
GO
line 3' AS [MultiLine]
go 3 -- repeat three times
/* outer
/* inner */
GO
:setvar ignored_inside_comment 1
*/
SELECT [Id] FROM [dbo].[Items] WHERE [Id] = 1
:out stdout
GO -- trailing comment
SELECT [Name] FROM [dbo].[Items] WHERE [Id] = 2
",
        &[
            (None, 4, 4, 0, 0),
            (None, 6, 8, 0, 0),
            (None, 15, 15, 0, 0),
            (None, 18, 18, 0, 0),
        ],
        4,
    );
    assert!(out.rejected_statements.is_empty());
    assert_eq!(out.file_model.source_lines, 10);

    let bracket_out = lower_dialect(
        SqlDialect::Mssql,
        "mssql/bracket_go.sql",
        "SELECT [col\nGO\nname] FROM [dbo].[Items] WHERE [Id] = 1\n",
    );
    assert_eq!(bracket_out.file_model.functions.len(), 1);
    assert!(bracket_out.rejected_statements.is_empty());

    let scope_out = lower_dialect(
        SqlDialect::Mssql,
        "mssql/double_colon.sql",
        "SELECT ::fn_helpcollations() AS [C]\nGO\nSELECT 1\n",
    );
    assert_eq!(scope_out.file_model.functions.len(), 2);
}

#[test]
fn mssql_go_lines_with_block_comments_separate_batches_and_keep_line_numbers() {
    let out = check_mssql_case(
        "mssql/go_comments.sql",
        "\
SELECT [Id] FROM [dbo].[A] WHERE [Id] = 1
GO /* trailing */
SELECT [Id] FROM [dbo].[B] WHERE [Id] = 2
/* leading */ GO
SELECT [Id] FROM [dbo].[C] WHERE [Id] = 3
/* opens before
   closes */ go 2
SELECT [Id] FROM [dbo].[D] WHERE [Id] = 4
GO /* opens after
   closes */ SELECT [Id] FROM [dbo].[E] WHERE [Id] = 5
GO
SELECT 'GO /* not a comment */' AS [Text]
GO /* a */ /* b */
SELECT [Id] FROM [dbo].[F] WHERE [Id] = 6
",
        &[
            (None, 1, 1, 0, 0),
            (None, 3, 3, 0, 0),
            (None, 5, 5, 0, 0),
            (None, 8, 8, 0, 0),
            (None, 10, 10, 0, 0),
            (None, 12, 12, 0, 0),
            (None, 14, 14, 0, 0),
        ],
        7,
    );
    assert!(
        out.rejected_statements.is_empty(),
        "{:?}",
        out.rejected_statements
    );
}

#[test]
fn mssql_go_inside_a_multi_line_bracket_or_string_does_not_separate_batches() {
    for source in [
        "SELECT [Id] AS [col\nGO /* c */\nname] FROM [dbo].[A] WHERE [Id] = 1\n",
        "SELECT 'text\n/* c */ GO\nmore' AS [Text] FROM [dbo].[A] WHERE [Id] = 1\n",
    ] {
        let out = lower_dialect(SqlDialect::Mssql, "mssql/quoted_go.sql", source);
        assert_eq!(fn_summary(&out), [(None, 1, 3, 0, 0)], "{source}");
        assert!(out.rejected_statements.is_empty(), "{source}");
    }
}

#[test]
fn mssql_statement_on_a_go_line_does_not_separate_batches() {
    let out = lower_dialect(
        SqlDialect::Mssql,
        "mssql/go_statement.sql",
        "SELECT [Id] FROM [dbo].[A] WHERE [Id] = 1\nGO /* c */ SELECT 2\n",
    );
    let first_batch_spans_the_go_line = (None, 1, 2, 0, 0);
    assert_eq!(
        fn_summary(&out).first(),
        Some(&first_batch_spans_the_go_line)
    );
}

#[test]
fn mssql_semicolon_optional_statements_split_within_batch() {
    let batch_dml = "\
USE [SalesDb]
SET NOCOUNT ON
DECLARE @Cutoff INT = 10
CREATE TABLE [dbo].[Items] ([Id] INT PRIMARY KEY, [Qty] INT, [Legacy] INT)
CREATE NONCLUSTERED INDEX [IX_Items_Qty] ON [dbo].[Items] ([Qty])
CREATE INDEX [IX_Items_Id] ON [dbo].[Items] ([Id])
INSERT INTO [dbo].[Items] ([Id], [Qty], [Legacy]) VALUES (1, 5, 0)
INSERT INTO [dbo].[Items] ([Id], [Qty], [Legacy]) SELECT [Id], [Qty], [Legacy] FROM [dbo].[Items]
UPDATE [dbo].[Items] SET [Qty] = 20 WHERE [Id] = 1
SET @Cutoff = @@ROWCOUNT
DELETE FROM [dbo].[Items] WHERE [Qty] < @Cutoff
SELECT [Id] FROM [dbo].[Items] UNION ALL SELECT [Id] FROM [dbo].[Items]
SELECT [Id] FROM [dbo].[Items] ORDER BY [Id] OFFSET 0 ROWS FETCH NEXT 5 ROWS ONLY
;WITH [TopItems] AS (SELECT [Id] FROM [dbo].[Items])
SELECT [Id] FROM [TopItems]
ALTER TABLE [dbo].[Items] DROP COLUMN [Legacy]
ALTER TABLE [dbo].[Items] ALTER COLUMN [Qty] BIGINT
TRUNCATE TABLE [dbo].[Items]
GRANT SELECT, INSERT, UPDATE, DELETE ON [dbo].[Items] TO [app_role]
REVOKE DELETE ON [dbo].[Items] FROM [app_role]
MERGE INTO [dbo].[Items] AS [t] USING [dbo].[Items] AS [s] ON [t].[Id] = [s].[Id] WHEN MATCHED THEN UPDATE SET [Qty] = [s].[Qty] WHEN NOT MATCHED BY SOURCE THEN DELETE
PRINT N'done'
EXEC [dbo].[RefreshCache]
BEGIN TRAN
UPDATE [dbo].[Items] SET [Qty] = 1 WHERE [Id] = 1
ROLLBACK TRAN
COMMIT TRAN
DROP TABLE [dbo].[Items]
";
    let out = lower_dialect(SqlDialect::Mssql, "mssql/no_semicolons.sql", batch_dml);
    assert_eq!(out.file_model.functions.len(), 27);
    assert_eq!(out.parsed_statements.len(), 25);
    assert_eq!(
        out.rejected_statements,
        [
            RejectedSqlStatement {
                path: repo_path("mssql/no_semicolons.sql"),
                line: 5,
                dialect: SqlDialect::Mssql,
            },
            RejectedSqlStatement {
                path: repo_path("mssql/no_semicolons.sql"),
                line: 17,
                dialect: SqlDialect::Mssql,
            },
        ]
    );
    assert_eq!(out.file_model.functions[3].line, 4);
    assert_eq!(out.file_model.functions[13].line, 14);
    assert_eq!(out.file_model.functions[13].end_line, 15);
    assert_eq!(out.file_model.functions[26].line, 28);
}

#[test]
fn mssql_control_flow_and_try_catch_blocks_stay_coherent_in_batch() {
    check_mssql_case(
        "mssql/blocks.sql",
        "\
IF OBJECT_ID('dbo.TempItems', 'U') IS NOT NULL
    DROP TABLE [dbo].[TempItems]
CREATE TABLE [dbo].[TempItems] ([Id] INT PRIMARY KEY)
IF EXISTS (SELECT 1 FROM [dbo].[TempItems])
BEGIN
    UPDATE [dbo].[TempItems] SET [Id] = 2 WHERE [Id] = 1
    DELETE FROM [dbo].[TempItems] WHERE [Id] = 2
END
ELSE
BEGIN
    INSERT INTO [dbo].[TempItems] ([Id]) VALUES (1)
END
WHILE @i < 3
BEGIN
    SET @i = @i + 1
END
BEGIN TRY
    INSERT INTO [dbo].[TempItems] ([Id]) VALUES (2)
    UPDATE [dbo].[TempItems] SET [Id] = 3 WHERE [Id] = 2
END TRY
BEGIN CATCH
    SELECT ERROR_MESSAGE()
END CATCH
SELECT [Id] FROM [dbo].[TempItems] WHERE [Id] = 1
",
        &[
            (None, 1, 2, 1, 1),
            (Some("dbo.TempItems"), 3, 3, 0, 0),
            (None, 4, 12, 2, 3),
            (None, 13, 16, 1, 1),
            (None, 17, 23, 1, 1),
            (None, 24, 24, 0, 0),
        ],
        4,
    );
}

#[test]
fn mssql_named_objects_and_routines_create_alter_and_brackets() {
    let out = lower_dialect(
        SqlDialect::Mssql,
        "mssql/objects.sql",
        "\
CREATE TABLE [dbo].[Orders] ([Id] INT PRIMARY KEY, [Status] NVARCHAR(20))
CREATE NONCLUSTERED INDEX [IX_Orders_Status] ON [dbo].[Orders] ([Status])
CREATE TYPE [dbo].[IdList] AS TABLE ([Id] INT)
ALTER TABLE [dbo].[Orders] ADD [Notes] NVARCHAR(100)
GO
CREATE OR ALTER VIEW [dbo].[ActiveOrders] AS
SELECT [Id] FROM [dbo].[Orders] WHERE [Status] = N'Active'
GO
CREATE PROC [dbo].[GetOrders] @Status NVARCHAR(20)
AS
SET NOCOUNT ON
SELECT [Id] FROM [dbo].[Orders] WHERE [Status] = @Status
GO
CREATE OR ALTER PROCEDURE dbo.SyncUsers
AS
BEGIN
    UPDATE [dbo].[Orders] SET [Status] = N'Synced' WHERE [Id] = 1
END
GO
ALTER PROC [dbo].[ArchiveOrders]
AS
BEGIN
    DELETE FROM [dbo].[Orders] WHERE [Status] = N'Old'
END
GO
CREATE FUNCTION [dbo].[CalcTax](@Amt MONEY) RETURNS MONEY
AS
BEGIN
    RETURN @Amt
END
GO
ALTER FUNCTION dbo.CalcDiscount(@Amt MONEY) RETURNS MONEY
AS
BEGIN
    RETURN @Amt
END
GO
CREATE OR ALTER TRIGGER [dbo].[TrOrders] ON [dbo].[Orders] FOR INSERT, UPDATE
AS
BEGIN
    UPDATE [dbo].[Orders] SET [Status] = N'Touched' WHERE [Id] = 1
END
GO
ALTER TRIGGER dbo.TrAudit ON [dbo].[Orders] AFTER DELETE
AS
BEGIN
    PRINT N'deleted'
END
",
    );
    let expected = [
        ("dbo.Orders", 1, 1),
        ("IX_Orders_Status", 2, 2),
        ("dbo.IdList", 3, 3),
        ("", 4, 4),
        ("dbo.ActiveOrders", 6, 7),
        ("dbo.GetOrders", 9, 12),
        ("dbo.SyncUsers", 14, 18),
        ("dbo.ArchiveOrders", 20, 24),
        ("dbo.CalcTax", 26, 30),
        ("dbo.CalcDiscount", 32, 36),
        ("dbo.TrOrders", 38, 42),
        ("dbo.TrAudit", 44, 48),
    ];
    let actual: Vec<(&str, u32, u32)> = out
        .file_model
        .functions
        .iter()
        .map(|f| (f.name.as_deref().unwrap_or(""), f.line, f.end_line))
        .collect();
    assert_eq!(actual, expected);
    assert!(
        out.file_model
            .functions
            .iter()
            .all(|f| f.decision_points == 0 && f.cognitive_complexity == 0)
    );
}

#[test]
fn mssql_routine_complexity_try_catch_if_while_and_rejected_diagnostics() {
    let out = check_mssql_case(
        "mssql/routines.sql",
        "\
CREATE OR ALTER PROCEDURE [dbo].[ProcessOrder] @Id INT, @Total INT
AS
BEGIN
    IF (@Total > 100 AND @Id > 0)
    BEGIN
        BEGIN TRAN
        IF @Total > 500
        BEGIN
            SELECT N'platinum'
        END
        COMMIT TRAN
    END
    ELSE IF @Total > 50
    BEGIN
        WHILE @Id > 0
        BEGIN
            SET @Id = @Id - 1
        END
    END
    BEGIN TRY
        UPDATE [dbo].[Orders] SET [Status] = N'done' WHERE [Id] = @Id
    END TRY
    BEGIN CATCH
        IF @@TRANCOUNT > 0
            ROLLBACK TRAN
        IF ERROR_NUMBER() = 1205
        BEGIN
            SELECT ERROR_MESSAGE()
        END
    END CATCH
    SELECT [o].[Id]
    FROM [dbo].[Orders] AS [o]
    INNER LOOP JOIN [dbo].[Customers] AS [c] ON [c].[Id] = [o].[CustomerId]
    FOR JSON PATH
END
GO
ALTER PROC [dbo].[RetrySafe] @Code INT
AS
BEGIN
    BEGIN TRY
        SELECT @Code
    END TRY
    BEGIN CATCH
        SELECT CASE WHEN @Code = 1 THEN N'a' ELSE N'b' END
    END CATCH
END
GO
THIS IS BROKEN TSQL WHERE [a] = 1 AND [b] = 2
GO
SELECT [Id] FROM [dbo].[Orders] WHERE [Id] = 1
",
        &[
            (Some("dbo.ProcessOrder"), 1, 35, 9, 14),
            (Some("dbo.RetrySafe"), 37, 46, 2, 3),
            (None, 48, 48, 1, 1),
            (None, 50, 50, 0, 0),
        ],
        1,
    );
    assert!(
        out.file_model
            .diagnostics
            .iter()
            .any(|d| d.line == 48 && d.kind == "rejected-statement" && d.message.contains("mssql")),
        "diagnostics: {:?}",
        out.file_model.diagnostics
    );

    let shape = |src: &str| {
        lower_dialect(SqlDialect::Mssql, "mssql/dup.sql", src)
            .file_model
            .tokens
            .into_iter()
            .map(|t| (t.kind, (t.kind == TokenKind::Other).then_some(t.text_hash)))
            .collect::<Vec<_>>()
    };
    let shape_a = shape(
        "CREATE PROC [dbo].[FirstProc] AS BEGIN SELECT [ColA] FROM [dbo].[TableA] WHERE [ColA] = 1 END\n",
    );
    let shape_b = shape(
        "create proc [dbo].[SecondProc] as begin select [ColB] from [dbo].[TableB] where [ColB] = 2 end\n",
    );
    assert_eq!(shape_a, shape_b);
}

#[test]
fn mssql_edge_cases_backslash_strings_semicolon_else_and_ddl_if_guard() {
    check_mssql_case(
        "mssql/edge_cases.sql",
        "\
SELECT N'C:\\data\\dir\\' AS [Path]
GO
IF @Flag = 1
    PRINT N'yes';
ELSE
    PRINT N'no';
SELECT 1
GO
CREATE PROC [dbo].[CleanupTemp]
AS
BEGIN
    DROP TABLE IF EXISTS #Stage
    IF EXISTS (SELECT 1 FROM [dbo].[Orders])
    BEGIN
        DELETE FROM [dbo].[Orders] WHERE [Id] = 1
    END
END
",
        &[
            (None, 1, 1, 0, 0),
            (None, 3, 6, 1, 1),
            (None, 7, 7, 0, 0),
            (Some("dbo.CleanupTemp"), 9, 17, 2, 3),
        ],
        3,
    );
}

fn flagged_pairs(out: &SqlLowerOutput) -> Vec<(u32, &str)> {
    out.file_model
        .flagged_lines
        .iter()
        .map(|f| (f.line, f.rule.as_str()))
        .collect()
}

#[test]
fn mssql_generated_source_sets_and_flagged_line_rules() {
    let ssms_block = "\
USE [AppDb]
GO
/****** Object:  Table [dbo].[Orders]    Script Date: 2026-01-15 14:30:00 ******/
SET ANSI_NULLS ON
GO
CREATE TABLE [dbo].[Orders] ([Id] INT PRIMARY KEY)
";
    assert_eq!(
        lower_dialect(SqlDialect::Mssql, "db/ssms_export.sql", ssms_block)
            .file_model
            .source_set,
        SourceSet::Generated
    );

    let ssms_line_comment = "\
-- Object: Table [dbo].[Orders] Script Date: 2026-01-15 14:30:00
CREATE TABLE [dbo].[Orders] ([Id] INT PRIMARY KEY)
";
    assert_eq!(
        lower_dialect(SqlDialect::Mssql, "db/ssms_line.sql", ssms_line_comment)
            .file_model
            .source_set,
        SourceSet::Generated
    );

    let ssms_late = format!(
        "{}/****** Object: Table [dbo].[Orders] Script Date: 2026-01-15 ******/\nSELECT 1\n",
        "\n".repeat(22)
    );
    assert_eq!(
        lower_dialect(SqlDialect::Mssql, "db/late_ssms.sql", &ssms_late)
            .file_model
            .source_set,
        SourceSet::Production
    );

    let ssms_string = "SELECT N'café /* Script Date: 2026-01-15 */' AS [Note]\n";
    assert_eq!(
        lower_dialect(SqlDialect::Mssql, "db/string_ssms.sql", ssms_string)
            .file_model
            .source_set,
        SourceSet::Production
    );

    let ef_core_idempotent = "\
IF OBJECT_ID(N'[__EFMigrationsHistory]') IS NULL
BEGIN
    CREATE TABLE [__EFMigrationsHistory] (
        [MigrationId] nvarchar(150) NOT NULL,
        [ProductVersion] nvarchar(32) NOT NULL,
        CONSTRAINT [PK___EFMigrationsHistory] PRIMARY KEY ([MigrationId])
    );
END;
GO
IF NOT EXISTS (
    SELECT * FROM [__EFMigrationsHistory]
    WHERE [MigrationId] = N'20260115_Init'
)
BEGIN
    CREATE TABLE [dbo].[Orders] ([Id] INT PRIMARY KEY);
END;
GO
";
    assert_eq!(
        lower_dialect(
            SqlDialect::Mssql,
            "migrations/ef_all.sql",
            ef_core_idempotent
        )
        .file_model
        .source_set,
        SourceSet::Generated
    );

    let ef_core_dbo = "\
IF OBJECT_ID(N'[dbo].[__EFMigrationsHistory]') IS NULL
BEGIN
    CREATE TABLE [dbo].[__EFMigrationsHistory] ([MigrationId] nvarchar(150) NOT NULL);
END;
";
    assert_eq!(
        lower_dialect(SqlDialect::Mssql, "migrations/ef_dbo.sql", ef_core_dbo)
            .file_model
            .source_set,
        SourceSet::Generated
    );

    let ef_core_check_only = "\
IF NOT EXISTS (SELECT * FROM [__EFMigrationsHistory] WHERE [MigrationId] = N'20260115_AddCol')
BEGIN
    ALTER TABLE [dbo].[Orders] ADD [Notes] NVARCHAR(100);
END;
";
    assert_eq!(
        lower_dialect(
            SqlDialect::Mssql,
            "migrations/ef_step.sql",
            ef_core_check_only
        )
        .file_model
        .source_set,
        SourceSet::Generated
    );

    let handwritten_migration = "\
IF OBJECT_ID(N'[dbo].[Orders]', N'U') IS NULL
BEGIN
    CREATE TABLE [dbo].[Orders] ([Id] INT PRIMARY KEY, [Status] NVARCHAR(20));
END;
GO
";
    assert_eq!(
        lower_dialect(
            SqlDialect::Mssql,
            "migrations/001_handwritten.sql",
            handwritten_migration,
        )
        .file_model
        .source_set,
        SourceSet::Production
    );

    let handwritten_history_query =
        "SELECT [MigrationId] FROM [__EFMigrationsHistory] ORDER BY [MigrationId]\n";
    assert_eq!(
        lower_dialect(
            SqlDialect::Mssql,
            "queries/check_migrations.sql",
            handwritten_history_query,
        )
        .file_model
        .source_set,
        SourceSet::Production
    );

    let flagged_src = "\
CREATE PROC [dbo].[VerboseReport]
AS
BEGIN
    SELECT [Id]
    FROM [dbo].[Orders]
    WHERE [Status] = N'a'
       OR status = N'b'
       OR [STATUS] = N'c';
    SELECT [Dept]
    FROM [dbo].[Emp]
    GROUP BY [Dept]
    HAVING [Dept] = N'sales';
    SELECT [Dept]
    FROM [dbo].[Emp]
    GROUP BY [Dept]
    HAVING COUNT_BIG(*) > 5;
END
";
    let flagged_out = lower_dialect(SqlDialect::Mssql, "mssql/verbose.sql", flagged_src);
    assert_eq!(
        flagged_pairs(&flagged_out),
        [
            (6, "or-chain-collapses-to-in"),
            (12, "having-without-aggregate"),
        ]
    );
}

#[test]
fn mssql_source_set_classifiers_are_dialect_gated_and_ignore_string_literals() {
    let non_mssql_dialects = [
        SqlDialect::Postgresql,
        SqlDialect::Mysql,
        SqlDialect::Sqlite,
        SqlDialect::Duckdb,
        SqlDialect::Generic,
    ];
    let common_samples = [
        "-- Migration Script Date: 2026-01-15\nSELECT 1;\n",
        "SELECT 'CREATE TABLE [__EFMigrationsHistory]';\n",
        "IF OBJECT_ID(N'[__EFMigrationsHistory]') IS NULL\nCREATE TABLE [__EFMigrationsHistory] ([MigrationId] nvarchar(150));\n",
    ];
    for dialect in non_mssql_dialects {
        for sample in common_samples {
            assert_eq!(
                lower_dialect(dialect, "db/handwritten.sql", sample)
                    .file_model
                    .source_set,
                SourceSet::Production,
                "expected Production for {dialect:?} on:\n{sample}"
            );
        }
    }

    let dialect_specific_non_mssql = [
        (
            SqlDialect::Postgresql,
            "SELECT $$-- Script Date: 2026-01-15$$;\n",
        ),
        (
            SqlDialect::Mysql,
            "SELECT 'it\\'s -- Script Date: 2026-01-15';\n",
        ),
        (
            SqlDialect::Mysql,
            "/* /* */\nSELECT '-- Script Date: 2026-01-15';\n",
        ),
        (
            SqlDialect::Sqlite,
            "/* /* */\nSELECT '-- Script Date: 2026-01-15';\n",
        ),
    ];
    for (dialect, sample) in dialect_specific_non_mssql {
        assert_eq!(
            lower_dialect(dialect, "db/dialect_literal.sql", sample)
                .file_model
                .source_set,
            SourceSet::Production,
            "expected Production for {dialect:?} on:\n{sample}"
        );
    }

    let mssql_production_samples = [
        "SELECT 'CREATE TABLE [__EFMigrationsHistory]'\n",
        "SELECT 'IF OBJECT_ID(N''[__EFMigrationsHistory]'') IS NULL'\n",
        "SELECT N'IF NOT EXISTS (SELECT * FROM [__EFMigrationsHistory])'\n",
        "IF OBJECT_ID(N'[dbo].[Orders]') IS NULL SELECT N'[__EFMigrationsHistory]'\n",
        "SELECT N'it''s -- Script Date: 2026-01-15'\n",
        "SELECT [col]] /* Script Date: 2026-01-15 */] FROM [dbo].[Orders]\n",
        "SELECT \"col\"\" -- Script Date: 2026-01-15\" FROM [dbo].[Orders]\n",
    ];
    for sample in mssql_production_samples {
        assert_eq!(
            lower_dialect(SqlDialect::Mssql, "mssql/literal.sql", sample)
                .file_model
                .source_set,
            SourceSet::Production,
            "expected Production for mssql on:\n{sample}"
        );
    }

    let mssql_generated_samples = [
        "/* outer /* inner */ Script Date: 2026-01-15 09:00:00 */\nSELECT 1\n",
        "IF OBJECT_ID(N'[__EFMigrationsHistory]') IS NULL\n    PRINT N'missing'\n",
    ];
    for sample in mssql_generated_samples {
        assert_eq!(
            lower_dialect(SqlDialect::Mssql, "mssql/generated.sql", sample)
                .file_model
                .source_set,
            SourceSet::Generated,
            "expected Generated for mssql on:\n{sample}"
        );
    }
}

#[test]
fn mssql_if_update_predicate_and_alter_drop_period_splitting() {
    check_mssql_case(
        "mssql/if_update.sql",
        "IF UPDATE(Status)\n    SELECT Id FROM dbo.Orders WHERE Id = 1\n",
        &[(None, 1, 2, 1, 1)],
        1,
    );
    check_mssql_case(
        "mssql/if_and_update.sql",
        "IF @a = 1 AND UPDATE(Status)\n    SELECT Id FROM dbo.Orders WHERE Id = 1\n",
        &[(None, 1, 2, 2, 3)],
        1,
    );
    check_mssql_case(
        "mssql/if_update_body.sql",
        "IF @a = 1\n    UPDATE dbo.Orders SET Status = 1 WHERE Id = 1\n",
        &[(None, 1, 2, 1, 1)],
        1,
    );
    let period_out = lower_dialect(
        SqlDialect::Mssql,
        "mssql/drop_period.sql",
        "ALTER TABLE dbo.Orders DROP PERIOD FOR SYSTEM_TIME\n",
    );
    assert_eq!(fn_summary(&period_out), [(None, 1, 1, 0, 0)]);
}

#[test]
fn mssql_else_block_nesting_else_if_and_linear_chained_if_scaling() {
    let else_nested = "\
CREATE PROCEDURE dbo.ElseNested @a INT, @b INT
AS
BEGIN
    IF @a = 1
    BEGIN
        SELECT 1
    END
    ELSE
    BEGIN
        IF @b = 1
        BEGIN
            SELECT 1
        END
    END
END
";
    let else_nested_out = lower_dialect(SqlDialect::Mssql, "mssql/else_nested.sql", else_nested);
    assert_eq!(
        fn_summary(&else_nested_out),
        [(Some("dbo.ElseNested"), 1, 15, 2, 3)]
    );

    let else_if_chain = "\
CREATE PROCEDURE dbo.ElseIfChain @a INT, @b INT, @c INT
AS
BEGIN
    IF @a = 1
    BEGIN
        SELECT 1
    END
    ELSE IF @b = 1
    BEGIN
        SELECT 2
    END
    ELSE
    BEGIN
        SELECT 3
    END
END
";
    let else_if_chain_out =
        lower_dialect(SqlDialect::Mssql, "mssql/else_if_chain.sql", else_if_chain);
    assert_eq!(
        fn_summary(&else_if_chain_out),
        [(Some("dbo.ElseIfChain"), 1, 16, 2, 2)]
    );

    let else_if_with_nested = "\
CREATE PROCEDURE dbo.ElseIfNested @a INT, @b INT, @c INT
AS
BEGIN
    IF @a = 1
    BEGIN
        SELECT 1
    END
    ELSE IF @b = 1
    BEGIN
        SELECT 2
    END
    ELSE
    BEGIN
        IF @c = 1
        BEGIN
            SELECT 3
        END
    END
END
";
    let else_if_nested_out = lower_dialect(
        SqlDialect::Mssql,
        "mssql/else_if_nested.sql",
        else_if_with_nested,
    );
    assert_eq!(
        fn_summary(&else_if_nested_out),
        [(Some("dbo.ElseIfNested"), 1, 19, 3, 4)]
    );

    let chain_len = 5_000usize;
    let mut big_if = String::from("CREATE PROCEDURE dbo.BigIf @a INT AS BEGIN\n");
    for _ in 0..chain_len {
        big_if.push_str("IF @a = 1 ");
    }
    big_if.push_str("SELECT 1\nEND\n");
    let start = std::time::Instant::now();
    let big_out = lower_dialect(SqlDialect::Mssql, "mssql/big_if.sql", &big_if);
    let elapsed = start.elapsed();
    assert!(
        elapsed < std::time::Duration::from_secs(2),
        "expected linear O(N) scoring for {chain_len} chained IFs, took {elapsed:?}"
    );
    assert_eq!(big_out.file_model.functions.len(), 1);
    assert_eq!(
        big_out.file_model.functions[0].decision_points,
        chain_len as u32
    );
    assert_eq!(
        big_out.file_model.functions[0].cognitive_complexity,
        (chain_len * (chain_len + 1) / 2) as u32
    );
}

#[test]
fn mssql_alter_naming_only_applies_to_routines_and_create_or_alter_is_dialect_gated() {
    let out = lower_dialect(
        SqlDialect::Mssql,
        "mssql/alter_naming.sql",
        "\
ALTER PROCEDURE dbo.Foo AS BEGIN SELECT 1 END
GO
ALTER FUNCTION dbo.Bar(@x INT) RETURNS INT AS BEGIN RETURN @x END
GO
ALTER TRIGGER dbo.Baz ON dbo.Orders AFTER INSERT AS BEGIN SELECT 1 END
GO
ALTER TABLE dbo.Orders ADD Notes NVARCHAR(50)
GO
ALTER INDEX IX_Orders ON dbo.Orders REBUILD
",
    );
    let names: Vec<Option<&str>> = out
        .file_model
        .functions
        .iter()
        .map(|f| f.name.as_deref())
        .collect();
    assert_eq!(
        names,
        [
            Some("dbo.Foo"),
            Some("dbo.Bar"),
            Some("dbo.Baz"),
            None,
            None,
        ]
    );

    let generic_view = lower_dialect(
        SqlDialect::Generic,
        "generic/create_or_alter.sql",
        "CREATE OR ALTER VIEW v AS SELECT 1;\n",
    );
    assert_eq!(generic_view.file_model.functions[0].decision_points, 1);

    let mssql_view = lower_dialect(
        SqlDialect::Mssql,
        "mssql/create_or_alter.sql",
        "CREATE OR ALTER VIEW v AS SELECT 1\n",
    );
    assert_eq!(mssql_view.file_model.functions[0].decision_points, 0);
}

#[test]
fn mssql_create_function_bodies_report_flagged_lines() {
    let cases = [
        (
            "mssql/tvf_flagged.sql",
            "\
CREATE FUNCTION dbo.F1(@Id INT)
RETURNS TABLE
AS
RETURN (
    SELECT [Id]
    FROM [dbo].[Orders]
    WHERE [Status] = N'a'
       OR [Status] = N'b'
       OR [Status] = N'c'
)
",
            (7, "or-chain-collapses-to-in"),
        ),
        (
            "mssql/scalar_flagged.sql",
            "\
CREATE FUNCTION dbo.F2(@Id INT)
RETURNS INT
AS
BEGIN
    IF @Id > 0
    BEGIN
        SELECT [Id]
        FROM [dbo].[Orders]
        WHERE [Status] = N'a'
           OR [Status] = N'b'
           OR [Status] = N'c';
    END;
    RETURN 1;
END
",
            (9, "or-chain-collapses-to-in"),
        ),
    ];
    for (path, sql, expected) in cases {
        let out = lower_dialect(SqlDialect::Mssql, path, sql);
        assert!(out.rejected_statements.is_empty(), "{path}");
        assert_eq!(flagged_pairs(&out), [expected], "{path}");
    }
}

#[test]
fn mssql_bulk_insert_stays_single_statement_and_preserves_if_nesting() {
    let standalone = lower_dialect(
        SqlDialect::Mssql,
        "mssql/bulk_insert.sql",
        "BULK INSERT dbo.Orders FROM 'c:\\data.csv' WITH (FIELDTERMINATOR = ',')\n",
    );
    assert_eq!(fn_summary(&standalone), [(None, 1, 1, 0, 0)]);

    let followed = lower_dialect(
        SqlDialect::Mssql,
        "mssql/bulk_insert_followed.sql",
        "BULK INSERT dbo.Orders FROM 'c:\\data.csv' WITH (FIELDTERMINATOR = ',')\nSELECT 1\n",
    );
    assert_eq!(
        fn_summary(&followed),
        [(None, 1, 1, 0, 0), (None, 2, 2, 0, 0)]
    );

    let with_bulk = lower_dialect(
        SqlDialect::Mssql,
        "mssql/bulk_nested.sql",
        "\
CREATE PROCEDURE dbo.BulkNested @outer INT, @a INT, @b INT
AS
BEGIN
    IF @outer = 1
        IF @a = 1
            BULK INSERT dbo.Orders FROM 'c:\\data.csv' WITH (FIELDTERMINATOR = ',')
        ELSE IF @b = 1
            SELECT 1
END
",
    );
    let with_insert = lower_dialect(
        SqlDialect::Mssql,
        "mssql/insert_nested.sql",
        "\
CREATE PROCEDURE dbo.InsertNested @outer INT, @a INT, @b INT
AS
BEGIN
    IF @outer = 1
        IF @a = 1
            INSERT INTO dbo.Orders VALUES (1)
        ELSE IF @b = 1
            SELECT 1
END
",
    );
    assert_eq!(with_bulk.file_model.functions.len(), 1);
    assert_eq!(with_insert.file_model.functions.len(), 1);
    assert_eq!(
        with_bulk.file_model.functions[0].cognitive_complexity,
        with_insert.file_model.functions[0].cognitive_complexity
    );
    assert_eq!(
        with_bulk.file_model.functions[0].decision_points,
        with_insert.file_model.functions[0].decision_points
    );
    assert_eq!(with_bulk.file_model.functions[0].cognitive_complexity, 5);
}

type MssqlSpanCase<'a> = (&'a str, &'a str, &'a [(u32, u32)]);

fn assert_mssql_spans(cases: &[MssqlSpanCase<'_>]) {
    for &(path, sql, expected_spans) in cases {
        let out = lower_dialect(SqlDialect::Mssql, path, sql);
        let actual: Vec<(u32, u32)> = out
            .file_model
            .functions
            .iter()
            .map(|f| (f.line, f.end_line))
            .collect();
        assert_eq!(actual, expected_spans, "{path}");
    }
}

#[test]
fn mssql_alter_database_and_index_do_not_swallow_following_set_statements() {
    assert_mssql_spans(&[
        (
            "mssql/alter_db_set_seq.sql",
            "\
ALTER DATABASE [AppDb] SET RECOVERY SIMPLE
SET NOCOUNT ON
SET ANSI_NULLS ON
SELECT [Id] FROM [dbo].[Orders] WHERE [Id] = 1
",
            &[(1, 1), (2, 2), (3, 3), (4, 4)],
        ),
        (
            "mssql/alter_index_rebuild_set.sql",
            "\
ALTER INDEX [IX_Orders_Status] ON [dbo].[Orders] REBUILD
SET NOCOUNT ON
SELECT [Id] FROM [dbo].[Orders] WHERE [Id] = 1
",
            &[(1, 1), (2, 2), (3, 3)],
        ),
        (
            "mssql/alter_db_single.sql",
            "ALTER DATABASE [AppDb] SET RECOVERY SIMPLE\n",
            &[(1, 1)],
        ),
        (
            "mssql/alter_db_multi_opt.sql",
            "ALTER DATABASE [AppDb] SET RECOVERY SIMPLE, AUTO_CLOSE OFF\n",
            &[(1, 1)],
        ),
        (
            "mssql/alter_index_set_then_set.sql",
            "\
ALTER INDEX [IX_Orders_Status] ON [dbo].[Orders] SET (ALLOW_PAGE_LOCKS = OFF)
SET NOCOUNT ON
",
            &[(1, 1), (2, 2)],
        ),
    ]);
}

#[test]
fn mssql_alter_resource_workload_scoped_and_ag_split_before_set() {
    let tail = "\nSET NOCOUNT ON\nSELECT [Id] FROM [dbo].[Orders] WHERE [Id] = 1\n";
    let pool = format!("ALTER RESOURCE POOL [default] WITH (MAX_CPU_PERCENT = 50){tail}");
    let workload = format!("ALTER WORKLOAD GROUP [default] WITH (IMPORTANCE = HIGH){tail}");
    let scoped = format!("ALTER DATABASE SCOPED CONFIGURATION CLEAR PROCEDURE_CACHE{tail}");
    let failover = format!("ALTER AVAILABILITY GROUP [AG1] FAILOVER{tail}");
    assert_mssql_spans(&[
        (
            "mssql/alter_resource_pool.sql",
            &pool,
            &[(1, 1), (2, 2), (3, 3)],
        ),
        (
            "mssql/alter_workload_group.sql",
            &workload,
            &[(1, 1), (2, 2), (3, 3)],
        ),
        (
            "mssql/alter_scoped_clear.sql",
            &scoped,
            &[(1, 1), (2, 2), (3, 3)],
        ),
        (
            "mssql/alter_ag_failover.sql",
            &failover,
            &[(1, 1), (2, 2), (3, 3)],
        ),
        (
            "mssql/alter_ag_grant.sql",
            "ALTER AVAILABILITY GROUP [AG1] GRANT CREATE ANY DATABASE\nSET NOCOUNT ON\n",
            &[(1, 1), (2, 2)],
        ),
        (
            "mssql/alter_ag_deny.sql",
            "ALTER AVAILABILITY GROUP [AG1] DENY CREATE ANY DATABASE\nSET NOCOUNT ON\n",
            &[(1, 1), (2, 2)],
        ),
        (
            "mssql/alter_ag_revoke.sql",
            "ALTER AVAILABILITY GROUP [AG1] REVOKE CREATE ANY DATABASE\nSET NOCOUNT ON\n",
            &[(1, 1), (2, 2)],
        ),
        (
            "mssql/alter_ag_force_failover.sql",
            "ALTER AVAILABILITY GROUP [AG1] FORCE_FAILOVER_ALLOW_DATA_LOSS\nSET NOCOUNT ON\n",
            &[(1, 1), (2, 2)],
        ),
        (
            "mssql/alter_ag_join.sql",
            "ALTER AVAILABILITY GROUP [AG1] JOIN\nSET NOCOUNT ON\n",
            &[(1, 1), (2, 2)],
        ),
        (
            "mssql/alter_ag_offline.sql",
            "ALTER AVAILABILITY GROUP [AG1] OFFLINE\nSET NOCOUNT ON\n",
            &[(1, 1), (2, 2)],
        ),
        (
            "mssql/alter_ag_restart.sql",
            "ALTER AVAILABILITY GROUP [AG1] RESTART LISTENER N'ag1_lst'\nSET NOCOUNT ON\n",
            &[(1, 1), (2, 2)],
        ),
    ]);
}

#[test]
fn mssql_ef_if_not_exists_guard_is_scoped_to_predicate_parens() {
    let cases = [
        (
            "migrations/ef_single_line.sql",
            "IF NOT EXISTS (SELECT * FROM [__EFMigrationsHistory] WHERE [MigrationId] = N'20260101_Init')\nBEGIN\n    CREATE TABLE [dbo].[Orders] ([Id] INT PRIMARY KEY)\nEND\n",
            SourceSet::Generated,
        ),
        (
            "migrations/ef_multi_line.sql",
            "\
IF NOT EXISTS (
    SELECT * FROM [__EFMigrationsHistory]
    WHERE [MigrationId] = N'20260101_Init'
)
BEGIN
    CREATE TABLE [dbo].[Orders] ([Id] INT PRIMARY KEY)
END
",
            SourceSet::Generated,
        ),
        (
            "queries/handwritten_insert_then_history.sql",
            "\
IF NOT EXISTS (SELECT 1 FROM [dbo].[Users] WHERE [Id] = 1)
    INSERT INTO [dbo].[Users] ([Id]) VALUES (1)

SELECT [MigrationId] FROM [__EFMigrationsHistory]
",
            SourceSet::Production,
        ),
        (
            "queries/handwritten_begin_same_line_then_history.sql",
            "\
IF NOT EXISTS (SELECT 1 FROM [dbo].[Users] WHERE [Id] = 1) BEGIN
    PRINT N'no users'
END
SELECT TOP 10 [MigrationId] FROM [__EFMigrationsHistory]
",
            SourceSet::Production,
        ),
        (
            "queries/handwritten_nested_parens_then_history.sql",
            "\
IF NOT EXISTS (SELECT 1 FROM [dbo].[Users] WHERE [Id] IN (1, 2))
    INSERT INTO [dbo].[Users] ([Id]) VALUES (1)
SELECT [MigrationId] FROM [__EFMigrationsHistory]
",
            SourceSet::Production,
        ),
    ];
    for (path, sql, expected) in cases {
        assert_eq!(
            lower_dialect(SqlDialect::Mssql, path, sql)
                .file_model
                .source_set,
            expected,
            "{path}"
        );
    }
}

type MssqlSummaryRow<'a> = (Option<&'a str>, u32, u32, u32, u32);
type MssqlSummaryCase<'a> = (&'a str, &'a str, &'a [MssqlSummaryRow<'a>]);

#[test]
fn mssql_alter_availability_group_join_does_not_score_as_query_join() {
    let cases: &[MssqlSummaryCase<'_>] = &[
        (
            "mssql/ag_join_only.sql",
            "ALTER AVAILABILITY GROUP [AG1] JOIN\n",
            &[(None, 1, 1, 0, 0)],
        ),
        (
            "mssql/ag_join_top_level.sql",
            "IF @a = 1 ALTER AVAILABILITY GROUP [AG1] JOIN\nSET ROWCOUNT (10)\nIF @b = 1 IF @c = 1 SELECT 1\n",
            &[(None, 1, 1, 1, 1), (None, 2, 2, 0, 0), (None, 3, 3, 2, 3)],
        ),
        (
            "mssql/ag_join_proc.sql",
            "CREATE PROCEDURE dbo.AgJoinCheck @a INT, @b INT, @c INT\nAS\nBEGIN\n    IF @a = 1 ALTER AVAILABILITY GROUP [AG1] JOIN\n    SET ROWCOUNT (10)\n    IF @b = 1 IF @c = 1 SELECT 1\nEND\n",
            &[(Some("dbo.AgJoinCheck"), 1, 7, 3, 4)],
        ),
    ];
    for &(path, sql, expected) in cases {
        let out = lower_dialect(SqlDialect::Mssql, path, sql);
        assert_eq!(fn_summary(&out), expected, "{path}");
    }
}

#[test]
fn mssql_alter_session_set_drop_parens_and_merge_range_splitting() {
    let tail_sel = "\nSET NOCOUNT ON\nSELECT [Id] FROM [dbo].[Orders] WHERE [Id] = 1\n";
    let tail_set = "\nSET NOCOUNT ON\n";
    let three_stmt_alters = [
        (
            "mssql/alter_dek_regen.sql",
            "ALTER DATABASE ENCRYPTION KEY REGENERATE WITH ALGORITHM = AES_256",
        ),
        (
            "mssql/alter_dek_cert.sql",
            "ALTER DATABASE ENCRYPTION KEY ENCRYPTION BY SERVER CERTIFICATE MyCert",
        ),
        (
            "mssql/alter_audit_state.sql",
            "ALTER DATABASE AUDIT SPECIFICATION [AuditSpec] WITH (STATE = OFF)",
        ),
        (
            "mssql/alter_scoped_cred.sql",
            "ALTER DATABASE SCOPED CREDENTIAL [MyCred] WITH IDENTITY = 'user', SECRET = 'pass'",
        ),
        (
            "mssql/alter_server_cfg.sql",
            "ALTER SERVER CONFIGURATION SET PROCESS AFFINITY AUTO",
        ),
    ];
    for (path, alter_stmt) in three_stmt_alters {
        let sql = format!("{alter_stmt}{tail_sel}");
        assert_mssql_spans(&[(path, &sql, &[(1, 1), (2, 2), (3, 3)])]);
    }

    let two_stmt_alters = [
        (
            "mssql/alter_fulltext.sql",
            "ALTER FULLTEXT INDEX ON dbo.Orders SET CHANGE_TRACKING AUTO",
        ),
        (
            "mssql/alter_ext_ds.sql",
            "ALTER EXTERNAL DATA SOURCE [ds] SET LOCATION = 'https://example.com'",
        ),
        (
            "mssql/alter_part_fn.sql",
            "ALTER PARTITION FUNCTION [pf]() MERGE RANGE (10)",
        ),
        (
            "mssql/alter_audit_drop.sql",
            "ALTER DATABASE AUDIT SPECIFICATION [AuditSpec] DROP (SELECT ON dbo.Orders BY public)",
        ),
    ];
    for (path, alter_stmt) in two_stmt_alters {
        let sql = format!("{alter_stmt}{tail_set}");
        assert_mssql_spans(&[(path, &sql, &[(1, 1), (2, 2)])]);
    }

    assert_mssql_spans(&[
        (
            "mssql/alter_db_ansi_nulls.sql",
            "ALTER DATABASE [AppDb] SET ANSI_NULLS OFF\nSET ANSI_NULLS ON\n",
            &[(1, 1), (2, 2)],
        ),
        (
            "mssql/alter_server_cfg_if_else.sql",
            "IF @a = 1\n    ALTER SERVER CONFIGURATION SET PROCESS AFFINITY AUTO\nELSE\n    SELECT 1\nSET NOCOUNT ON\n",
            &[(1, 4), (5, 5)],
        ),
    ]);

    for (path, alter_stmt) in three_stmt_alters {
        let proc_sql = format!(
            "CREATE PROCEDURE dbo.CheckAlter @a INT, @b INT\nAS\nBEGIN\n    IF @a = 1\n        {alter_stmt}\n    SET ROWCOUNT (CASE WHEN @b = 1 THEN 10 ELSE 20 END)\nEND\n"
        );
        let out = lower_dialect(SqlDialect::Mssql, path, &proc_sql);
        assert_eq!(
            fn_summary(&out),
            [(Some("dbo.CheckAlter"), 1, 7, 2, 2)],
            "leaked IF depth for {path}"
        );
    }

    let if_else_proc = "\
CREATE PROCEDURE dbo.AlterCfgIfElse @a INT, @b INT
AS
BEGIN
    IF @a = 1
        ALTER SERVER CONFIGURATION SET PROCESS AFFINITY AUTO
    ELSE
        SELECT 1
    IF @b = 1
        SELECT 2
END
";
    let if_else_out = lower_dialect(SqlDialect::Mssql, "mssql/alter_cfg_proc.sql", if_else_proc);
    assert_eq!(
        fn_summary(&if_else_out),
        [(Some("dbo.AlterCfgIfElse"), 1, 10, 2, 2)]
    );
}

#[test]
fn mssql_security_policy_and_alter_drop_clauses_stay_intact() {
    let single_clauses = [
        "ALTER SECURITY POLICY [Pol] DROP FILTER PREDICATE ON dbo.Orders",
        "ALTER SECURITY POLICY [Pol] DROP BLOCK PREDICATE ON dbo.Orders",
        "ALTER SECURITY POLICY [Pol] ADD BLOCK PREDICATE dbo.fn(TenantId) ON dbo.Orders AFTER INSERT",
        "CREATE SECURITY POLICY [Pol] ADD BLOCK PREDICATE dbo.fn(TenantId) ON dbo.Orders AFTER INSERT",
        "ALTER SECURITY POLICY [Pol] ADD BLOCK PREDICATE dbo.fn(TenantId) ON dbo.Orders AFTER UPDATE",
        "CREATE SECURITY POLICY [Pol] ADD BLOCK PREDICATE dbo.fn(TenantId) ON dbo.Orders BEFORE UPDATE",
        "ALTER SECURITY POLICY [Pol] ADD BLOCK PREDICATE dbo.fn(TenantId) ON dbo.Orders BEFORE DELETE",
        "ALTER EVENT SESSION [ES1] ON SERVER DROP EVENT sqlserver.sql_statement_completed",
        "ALTER EVENT SESSION [ES1] ON SERVER DROP TARGET package0.ring_buffer",
        "ALTER SYMMETRIC KEY [K1] DROP ENCRYPTION BY CERTIFICATE [Cert1]",
        "ALTER MASTER KEY DROP ENCRYPTION BY SERVICE MASTER KEY",
        "ALTER ASSEMBLY [MyAsm] DROP FILE ALL",
        "ALTER FULLTEXT STOPLIST [MyList] DROP 'the' LANGUAGE 'English'",
        "ALTER FULLTEXT STOPLIST [MyList] DROP N'the' LANGUAGE 'English'",
        "ALTER FULLTEXT STOPLIST [MyList] DROP ALL LANGUAGE 'English'",
        "ALTER COLUMN ENCRYPTION KEY [CEK1] DROP VALUE (COLUMN_MASTER_KEY = [CMK1])",
    ];
    for (idx, stmt) in single_clauses.iter().enumerate() {
        let path = format!("mssql/alter_drop_clause_{idx}.sql");
        let sql = format!("{stmt}\nSET NOCOUNT ON\n");
        assert_mssql_spans(&[(&path, &sql, &[(1, 1), (2, 2)])]);
    }

    assert_mssql_spans(&[
        (
            "mssql/standalone_drop_event_session.sql",
            "SELECT 1\nDROP EVENT SESSION [ES1] ON SERVER\n",
            &[(1, 1), (2, 2)],
        ),
        (
            "mssql/standalone_drop_event_notif.sql",
            "SELECT 1\nDROP EVENT NOTIFICATION [EN1] ON SERVER\n",
            &[(1, 1), (2, 2)],
        ),
        (
            "mssql/if_else_semi_after_insert.sql",
            "IF @a = 1\n    ALTER SECURITY POLICY [Pol] ADD BLOCK PREDICATE dbo.fn(TenantId) ON dbo.Orders AFTER INSERT;\nELSE\n    SELECT 1\nSET NOCOUNT ON\n",
            &[(1, 4), (5, 5)],
        ),
        (
            "mssql/if_else_semi_drop_filter.sql",
            "IF @a = 1\n    ALTER SECURITY POLICY [Pol] DROP FILTER PREDICATE ON dbo.Orders;\nELSE\n    SELECT 1\nSET NOCOUNT ON\n",
            &[(1, 4), (5, 5)],
        ),
        (
            "mssql/set_on_then_dml.sql",
            "SET NOCOUNT ON\nINSERT INTO dbo.Orders VALUES (1)\nSET NOCOUNT ON\nUPDATE dbo.Orders SET Status = 1 WHERE Id = 1\nSET NOCOUNT ON\nDELETE FROM dbo.Orders WHERE Id = 1\n",
            &[(1, 1), (2, 2), (3, 3), (4, 4), (5, 5), (6, 6)],
        ),
    ]);

    for (path, name, body_stmt) in [
        (
            "mssql/sec_pol_nested_after_insert.sql",
            "dbo.SecPolAfterInsert",
            "ALTER SECURITY POLICY [Pol] ADD BLOCK PREDICATE dbo.fn(TenantId) ON dbo.Orders AFTER INSERT",
        ),
        (
            "mssql/sec_pol_nested_drop_filter.sql",
            "dbo.SecPolDropFilter",
            "ALTER SECURITY POLICY [Pol] DROP FILTER PREDICATE ON dbo.Orders",
        ),
    ] {
        let proc_sql = format!(
            "CREATE PROCEDURE {name} @outer INT, @a INT, @b INT\nAS\nBEGIN\n    IF @outer = 1\n        IF @a = 1\n            {body_stmt}\n        ELSE IF @b = 1\n            SELECT 1\nEND\n"
        );
        let out = lower_dialect(SqlDialect::Mssql, path, &proc_sql);
        assert_eq!(fn_summary(&out), [(Some(name), 1, 9, 3, 5)], "{path}");
    }
}

#[test]
fn mssql_trigger_toggle_revert_reconfigure_and_no_browsetable_splitting() {
    let split_cases: &[(&str, &[(u32, u32)])] = &[
        (
            "SELECT 1\nENABLE TRIGGER dbo.TrgOrders ON dbo.Orders\nSELECT 2\n",
            &[(1, 1), (2, 2), (3, 3)],
        ),
        (
            "SELECT 1\nDISABLE TRIGGER dbo.TrgOrders ON dbo.Orders\nSELECT 2\n",
            &[(1, 1), (2, 2), (3, 3)],
        ),
        (
            "SELECT 1\nDISABLE TRIGGER ALL ON DATABASE\nENABLE TRIGGER ALL ON ALL SERVER\n",
            &[(1, 1), (2, 2), (3, 3)],
        ),
        (
            "EXECUTE AS USER = 'app_user'\nSELECT SUSER_NAME()\nREVERT\nSELECT SUSER_NAME()\n",
            &[(1, 1), (2, 2), (3, 3), (4, 4)],
        ),
        (
            "EXECUTE AS USER = 'app_user'\nREVERT WITH COOKIE = @cookie\nSELECT 1\n",
            &[(1, 1), (2, 2), (3, 3)],
        ),
        (
            "EXEC sp_configure 'show advanced options', 1\nRECONFIGURE\n",
            &[(1, 1), (2, 2)],
        ),
        (
            "EXEC sp_configure 'max server memory', 4096\nRECONFIGURE WITH OVERRIDE\nSELECT 1\n",
            &[(1, 1), (2, 2), (3, 3)],
        ),
        (
            "ALTER INDEX [IX_Orders] ON [dbo].[Orders] REBUILD\nSET NO_BROWSETABLE ON\nSELECT 1\n",
            &[(1, 1), (2, 2), (3, 3)],
        ),
        (
            "ALTER TABLE dbo.Orders ADD Notes NVARCHAR(50)\nDISABLE TRIGGER dbo.TrgOrders ON dbo.Orders\n",
            &[(1, 1), (2, 2)],
        ),
        ("ALTER TABLE dbo.Orders DISABLE TRIGGER ALL\n", &[(1, 1)]),
        ("ALTER TABLE dbo.Orders ENABLE TRIGGER ALL\n", &[(1, 1)]),
        (
            "ALTER TABLE dbo.Orders DISABLE TRIGGER ALL\nSET NOCOUNT ON\n",
            &[(1, 1), (2, 2)],
        ),
        (
            "ALTER TABLE dbo.Orders ENABLE TRIGGER dbo.Trg1, dbo.Trg2\nCREATE INDEX IX_Foo ON dbo.Orders (Id)\n",
            &[(1, 1), (2, 2)],
        ),
        (
            "ALTER INDEX [IX_Orders] ON [dbo].[Orders] DISABLE\nSET NOCOUNT ON\n",
            &[(1, 1), (2, 2)],
        ),
        ("ALTER RESOURCE GOVERNOR RECONFIGURE\n", &[(1, 1)]),
        (
            "ALTER RESOURCE GOVERNOR RECONFIGURE\nSET NOCOUNT ON\n",
            &[(1, 1), (2, 2)],
        ),
    ];
    for (idx, &(sql, expected)) in split_cases.iter().enumerate() {
        let path = format!("mssql/starter_case_{idx}.sql");
        assert_mssql_spans(&[(&path, sql, expected)]);
    }
}

#[test]
fn mssql_block_popping_and_semicolon_runs_scale_linearly() {
    let n = 20_000usize;
    let mismatched_try = format!("{}SELECT 1 {}\n", "BEGIN ".repeat(n), "END TRY ".repeat(n));
    let mismatched_catch = format!(
        "{}SELECT 1 {}\n",
        "BEGIN ".repeat(n),
        "END CATCH ".repeat(n)
    );
    let nested_try_begin = format!(
        "{}{}SELECT 1 {}\n",
        "BEGIN TRY ".repeat(n / 2),
        "BEGIN ".repeat(n / 2),
        "END TRY ".repeat(n / 2)
    );
    let semi_if_else = format!("IF @a = 1 SELECT 1 {} ELSE SELECT 2\n", ";".repeat(n));
    let proc_semi_child_else = format!(
        "CREATE PROCEDURE dbo.SemiChild @a INT, @b INT AS BEGIN IF @a = 1 IF @b = 1 SELECT 1 {} ELSE SELECT 2 END\n",
        ";".repeat(n)
    );
    let proc_block_end_semi_else = format!(
        "CREATE PROCEDURE dbo.BlockSemi @a INT, @b INT AS BEGIN IF @a = 1 IF @b = 1 BEGIN SELECT 1 END {} ELSE SELECT 2 END\n",
        ";".repeat(n)
    );
    let cases: &[(&str, &str, u32, u32)] = &[
        ("mssql/mismatched_begin_end_try.sql", &mismatched_try, 0, 0),
        (
            "mssql/mismatched_begin_end_catch.sql",
            &mismatched_catch,
            0,
            0,
        ),
        ("mssql/nested_try_begin.sql", &nested_try_begin, 0, 0),
        ("mssql/semi_if_else.sql", &semi_if_else, 1, 1),
        (
            "mssql/proc_semi_child_else.sql",
            &proc_semi_child_else,
            2,
            3,
        ),
        (
            "mssql/proc_block_end_semi_else.sql",
            &proc_block_end_semi_else,
            2,
            3,
        ),
    ];
    for &(path, sql, expected_dp, expected_cc) in cases {
        let start = std::time::Instant::now();
        let out = lower_dialect(SqlDialect::Mssql, path, sql);
        let elapsed = start.elapsed();
        assert!(
            elapsed < std::time::Duration::from_secs(2),
            "expected linear O(N) lowering for {path}, took {elapsed:?}"
        );
        assert_eq!(out.file_model.functions.len(), 1, "{path}");
        assert_eq!(
            out.file_model.functions[0].decision_points, expected_dp,
            "{path}"
        );
        assert_eq!(
            out.file_model.functions[0].cognitive_complexity, expected_cc,
            "{path}"
        );
    }

    let multi_semi = lower_dialect(
        SqlDialect::Mssql,
        "mssql/multi_semi_if_else.sql",
        "IF @a = 1 SELECT 1 ;;; ELSE SELECT 2\nSELECT 3\n",
    );
    assert_eq!(
        fn_summary(&multi_semi),
        [(None, 1, 1, 1, 1), (None, 2, 2, 0, 0)]
    );
}

#[test]
fn mssql_drop_column_keys_alter_column_drop_and_alter_login_credential() {
    let cek_sql = "SELECT * FROM dbo.Orders\nDROP COLUMN ENCRYPTION KEY [CEK_Auto1]\n";
    let cmk_sql = "SELECT * FROM dbo.Orders\nDROP COLUMN MASTER KEY [CMK_Auto1]\n";
    for (path, sql) in [
        ("mssql/drop_cek.sql", cek_sql),
        ("mssql/drop_cmk.sql", cmk_sql),
    ] {
        let out = lower_dialect(SqlDialect::Mssql, path, sql);
        assert_eq!(
            fn_summary(&out),
            [(None, 1, 1, 0, 0), (None, 2, 2, 0, 0)],
            "{path}"
        );
        let rules: Vec<(u32, &str)> = out
            .file_model
            .hazard_lines
            .iter()
            .map(|h| (h.line, h.rule.as_str()))
            .collect();
        assert_eq!(
            rules,
            [(1, "select-star"), (1, "select-without-filter-or-limit")],
            "{path}"
        );
    }

    let proc_cek = lower_dialect(
        SqlDialect::Mssql,
        "mssql/proc_drop_cek.sql",
        "CREATE PROCEDURE dbo.P @a INT, @b INT\nAS\nBEGIN\n    IF @a = 1\n        DROP COLUMN ENCRYPTION KEY [CEK_Auto1]\n    IF @b = 2\n        SELECT 1\nEND\n",
    );
    assert_eq!(fn_summary(&proc_cek), [(Some("dbo.P"), 1, 8, 2, 2)]);

    let alter_drops = [
        "ALTER TABLE dbo.Users ALTER COLUMN Email DROP MASKED",
        "ALTER TABLE dbo.Users ALTER COLUMN FullName DROP PERSISTED",
        "ALTER TABLE dbo.Users ALTER COLUMN Notes DROP SPARSE",
        "ALTER TABLE dbo.Users ALTER COLUMN RowId DROP ROWGUIDCOL",
        "ALTER TABLE dbo.Users ALTER COLUMN ValidFrom DROP HIDDEN",
        "ALTER TABLE dbo.Users ALTER COLUMN Id DROP NOT FOR REPLICATION",
        "ALTER LOGIN [app_user] DROP CREDENTIAL",
    ];
    for (idx, stmt) in alter_drops.iter().enumerate() {
        let seq_sql = format!("{stmt}\nSELECT 1\n");
        let if_else_sql = format!("IF @a = 1\n    {stmt};\nELSE\n    SELECT 1\nSET NOCOUNT ON\n");
        let nested_sql = format!(
            "CREATE PROCEDURE dbo.AlterDrop{idx} @outer INT, @a INT, @b INT\nAS\nBEGIN\n    IF @outer = 1\n        IF @a = 1\n            {stmt}\n        ELSE IF @b = 1\n            SELECT 1\nEND\n"
        );
        assert_mssql_spans(&[
            (
                &format!("mssql/alter_drop_seq_{idx}.sql"),
                &seq_sql,
                &[(1, 1), (2, 2)],
            ),
            (
                &format!("mssql/alter_drop_if_else_{idx}.sql"),
                &if_else_sql,
                &[(1, 4), (5, 5)],
            ),
        ]);
        let nested_out = lower_dialect(
            SqlDialect::Mssql,
            &format!("mssql/alter_drop_nested_{idx}.sql"),
            &nested_sql,
        );
        let expected_name = format!("dbo.AlterDrop{idx}");
        assert_eq!(
            fn_summary(&nested_out),
            [(Some(expected_name.as_str()), 1, 9, 3, 5)],
            "nested IF depth mismatch for {stmt}"
        );
    }

    assert_mssql_spans(&[
        (
            "mssql/standalone_drop_cred.sql",
            "SELECT 1\nDROP CREDENTIAL [MyCred]\n",
            &[(1, 1), (2, 2)],
        ),
        (
            "mssql/alter_drop_column_master.sql",
            "ALTER TABLE dbo.Orders DROP COLUMN Master\nSELECT 1\n",
            &[(1, 1), (2, 2)],
        ),
    ]);
}

#[test]
fn mssql_merge_join_end_conversation_and_with_xmlnamespaces() {
    assert_mssql_spans(&[
        (
            "mssql/inner_merge_join.sql",
            "SELECT o.Id\nFROM dbo.Orders AS o\nINNER MERGE JOIN dbo.Customers AS c ON c.Id = o.CustomerId\nSELECT 1\n",
            &[(1, 3), (4, 4)],
        ),
        (
            "mssql/left_outer_merge_join.sql",
            "SELECT o.Id\nFROM dbo.Orders AS o\nLEFT OUTER MERGE JOIN dbo.Customers AS c ON c.Id = o.CustomerId\n",
            &[(1, 3)],
        ),
        (
            "mssql/update_merge_join.sql",
            "UPDATE o\nSET o.Status = 1\nFROM dbo.Orders AS o\nINNER MERGE JOIN dbo.Customers AS c ON c.Id = o.CustomerId\nSELECT 1\n",
            &[(1, 4), (5, 5)],
        ),
        (
            "mssql/standalone_merge_still_splits.sql",
            "SELECT 1\nMERGE dbo.Orders AS t USING dbo.Stage AS s ON t.Id = s.Id WHEN MATCHED THEN DELETE\n",
            &[(1, 1), (2, 2)],
        ),
        (
            "mssql/begin_end_conversation.sql",
            "BEGIN\n    BEGIN DIALOG CONVERSATION @h FROM SERVICE [S1] TO SERVICE 'S2';\n    END CONVERSATION @h;\n    SELECT * FROM dbo.Orders WHERE Id = 1;\nEND\n",
            &[(1, 5)],
        ),
        (
            "mssql/top_level_end_conversation.sql",
            "SELECT 1\nEND CONVERSATION @h\nSELECT 2\n",
            &[(1, 1), (2, 2), (3, 3)],
        ),
        (
            "mssql/if_single_end_conversation.sql",
            "IF @done = 1\n    END CONVERSATION @h\nSELECT 1\n",
            &[(1, 2), (3, 3)],
        ),
        (
            "mssql/case_end_conversation_alias.sql",
            "SELECT CASE WHEN x = 1 THEN 1 END conversation FROM dbo.Orders\nSELECT 1\n",
            &[(1, 1), (2, 2)],
        ),
        (
            "mssql/with_xmlnamespaces_cte.sql",
            "WITH XMLNAMESPACES ('http://example.com' AS ns), Cte AS (SELECT 1 AS Id) SELECT Id FROM Cte\n",
            &[(1, 1)],
        ),
    ]);

    let merge_proc = lower_dialect(
        SqlDialect::Mssql,
        "mssql/merge_join_proc.sql",
        "CREATE PROCEDURE dbo.MergeJoinProc @a INT, @b INT\nAS\nBEGIN\n    IF @a = 1\n        SELECT o.Id\n        FROM dbo.Orders AS o\n        INNER MERGE JOIN dbo.Customers AS c ON c.Id = o.CustomerId\n        WHERE o.Status = 1 AND o.Total > 0\n    IF @b = 2\n        SELECT 1\nEND\n",
    );
    assert_eq!(
        fn_summary(&merge_proc),
        [(Some("dbo.MergeJoinProc"), 1, 11, 4, 6)]
    );

    let queue_proc = lower_dialect(
        SqlDialect::Mssql,
        "mssql/process_queue.sql",
        "CREATE PROCEDURE dbo.ProcessQueue @done INT, @audit INT\nAS\nBEGIN\n    IF @done = 1\n    BEGIN\n        END CONVERSATION @h;\n        IF @audit = 1\n            SELECT 1;\n    END\nEND\n",
    );
    assert_eq!(
        fn_summary(&queue_proc),
        [(Some("dbo.ProcessQueue"), 1, 10, 2, 3)]
    );

    let xml_ns = lower_dialect(
        SqlDialect::Mssql,
        "mssql/with_xmlnamespaces.sql",
        "SELECT * FROM dbo.Orders\nWITH XMLNAMESPACES ('http://example.com' AS ns)\nSELECT Id FROM dbo.Orders WHERE Id = 1\n",
    );
    assert_eq!(
        fn_summary(&xml_ns),
        [(None, 1, 1, 0, 0), (None, 2, 3, 0, 0)]
    );
    let xml_hazards: Vec<(u32, &str)> = xml_ns
        .file_model
        .hazard_lines
        .iter()
        .map(|h| (h.line, h.rule.as_str()))
        .collect();
    assert_eq!(
        xml_hazards,
        [(1, "select-star"), (1, "select-without-filter-or-limit")]
    );
}

fn assert_mssql_try_catch_parity(path: &str, sql: &str, expected: &[MssqlSummaryRow<'_>]) {
    let ctrl_sql = sql
        .replace("END try", "END try_alias")
        .replace("END catch", "END catch_alias");
    let out = lower_dialect(SqlDialect::Mssql, path, sql);
    let ctrl = lower_dialect(SqlDialect::Mssql, path, &ctrl_sql);
    assert_eq!(fn_summary(&out), expected, "{path}");
    assert_eq!(fn_summary(&out), fn_summary(&ctrl), "{path}");
    assert_eq!(
        out.parsed_statements.len(),
        ctrl.parsed_statements.len(),
        "{path}"
    );
    assert_eq!(
        out.rejected_statements.len(),
        ctrl.rejected_statements.len(),
        "{path}"
    );
}

#[test]
fn mssql_case_end_try_catch_alias_alter_view_flagged_and_option_hints() {
    let top_try_catch = "\
BEGIN TRY
    SELECT CASE WHEN @x = 1 THEN 1 END try
    SELECT 2
END TRY
BEGIN CATCH
    SELECT CASE WHEN @x = 1 THEN 1 END catch
    SELECT 3
END CATCH
";
    let if_try_catch = format!("IF @a = 1\n{top_try_catch}");
    assert_mssql_try_catch_parity(
        "mssql/case_end_try_catch.sql",
        top_try_catch,
        &[(None, 1, 8, 3, 4)],
    );
    assert_mssql_try_catch_parity(
        "mssql/if_case_end_try_catch.sql",
        &if_try_catch,
        &[(None, 1, 9, 4, 8)],
    );

    let proc_with_kw_alias = "\
CREATE PROCEDURE dbo.CaseTryCatch @x INT
AS
BEGIN
    BEGIN TRY
        SELECT CASE WHEN @x = 1 THEN 1 END try
        IF @x = 2 SELECT 2
    END TRY
    BEGIN CATCH
        SELECT CASE WHEN @x = 1 THEN 1 END catch
        IF @x = 3 SELECT 3
    END CATCH
END
";
    assert_mssql_try_catch_parity(
        "mssql/proc_case_try_catch.sql",
        proc_with_kw_alias,
        &[(Some("dbo.CaseTryCatch"), 1, 12, 5, 7)],
    );

    let standalone_case_alias = lower_dialect(
        SqlDialect::Mssql,
        "mssql/case_end_try_standalone.sql",
        "SELECT CASE WHEN @x = 1 THEN 1 END try, CASE WHEN @x = 2 THEN 2 END catch\nSELECT 2\n",
    );
    assert_eq!(standalone_case_alias.parsed_statements.len(), 2);
    assert!(standalone_case_alias.rejected_statements.is_empty());
    assert_eq!(
        fn_summary(&standalone_case_alias),
        [(None, 1, 1, 2, 2), (None, 2, 2, 0, 0)]
    );

    let alter_view_flagged = "\
ALTER VIEW dbo.FlaggedView AS
SELECT Id
FROM dbo.Orders
WHERE Status = 'a' OR Status = 'b' OR Status = 'c'
GROUP BY Id
HAVING Id > 0
";
    let alter_out = lower_dialect(
        SqlDialect::Mssql,
        "mssql/alter_view_flagged.sql",
        alter_view_flagged,
    );
    assert_eq!(
        flagged_pairs(&alter_out),
        [
            (4, "or-chain-collapses-to-in"),
            (6, "having-without-aggregate"),
        ]
    );
    let mysql_alter = lower_dialect(
        SqlDialect::Mysql,
        "mysql/alter_view_flagged.sql",
        "ALTER VIEW flagged_view AS SELECT id FROM orders WHERE status = 'a' OR status = 'b' OR status = 'c' GROUP BY id HAVING id > 0;\n",
    );
    assert!(mysql_alter.file_model.flagged_lines.is_empty());

    let option_join_cases = [
        "SELECT a.Id FROM dbo.A AS a INNER JOIN dbo.B AS b ON a.Id = b.Id WHERE a.Id > 0 OPTION (HASH JOIN)\n",
        "SELECT a.Id FROM dbo.A AS a INNER JOIN dbo.B AS b ON a.Id = b.Id WHERE a.Id > 0 OPTION (MERGE JOIN)\n",
        "SELECT a.Id FROM dbo.A AS a INNER JOIN dbo.B AS b ON a.Id = b.Id WHERE a.Id > 0 OPTION (LOOP JOIN)\n",
        "SELECT a.Id FROM dbo.A AS a INNER JOIN dbo.B AS b ON a.Id = b.Id WHERE a.Id > 0 OPTION (FORCE ORDER, HASH JOIN)\n",
        "SELECT a.Id FROM dbo.A AS a INNER JOIN dbo.B AS b ON a.Id = b.Id WHERE a.Id > 0 OPTION (OPTIMIZE FOR (@id = 1), HASH JOIN)\n",
        "SELECT Id FROM dbo.Orders WHERE Id = 1 UNION ALL SELECT Id FROM dbo.Orders WHERE Id = 2 OPTION (MERGE UNION)\n",
        "SELECT Id FROM dbo.Orders WHERE Id = 1 UNION ALL SELECT Id FROM dbo.Orders WHERE Id = 2 OPTION (HASH UNION)\n",
        "SELECT Id FROM dbo.Orders WHERE Id = 1 UNION ALL SELECT Id FROM dbo.Orders WHERE Id = 2 OPTION (CONCAT UNION)\n",
    ];
    for (idx, sql) in option_join_cases.iter().enumerate() {
        let out = lower_dialect(SqlDialect::Mssql, &format!("mssql/option_{idx}.sql"), sql);
        assert_eq!(fn_summary(&out), [(None, 1, 1, 1, 1)], "{sql}");
    }

    let grant_then_join = lower_dialect(
        SqlDialect::Mssql,
        "mssql/grant_option_then_join.sql",
        "GRANT SELECT ON dbo.Orders TO app_role WITH GRANT OPTION\nSELECT a.Id FROM dbo.A AS a INNER JOIN dbo.B AS b ON a.Id = b.Id WHERE a.Id > 0\n",
    );
    assert_eq!(
        fn_summary(&grant_then_join),
        [(None, 1, 1, 0, 0), (None, 2, 2, 1, 1)]
    );

    let proc_option_hints = "\
CREATE PROCEDURE dbo.HintedProc @id INT
AS
BEGIN
    IF @id > 0
        SELECT a.Id
        FROM dbo.A AS a
        INNER JOIN dbo.B AS b ON a.Id = b.Id
        WHERE a.Id = @id
        OPTION (FORCE ORDER, HASH JOIN)
    SELECT Id FROM dbo.Orders WHERE Id = 1
    UNION ALL
    SELECT Id FROM dbo.Orders WHERE Id = 2
    OPTION (MERGE UNION)
    SELECT a.Id FROM dbo.A AS a INNER JOIN dbo.B AS b ON a.Id = b.Id
END
";
    let proc_option_out = lower_dialect(
        SqlDialect::Mssql,
        "mssql/proc_option_hints.sql",
        proc_option_hints,
    );
    assert_eq!(
        fn_summary(&proc_option_out),
        [(Some("dbo.HintedProc"), 1, 15, 4, 5)]
    );

    let pg_option = lower_dialect(
        SqlDialect::Postgresql,
        "pg/option_invariance.sql",
        "SELECT a.id FROM a INNER JOIN b ON a.id = b.id OPTION (HASH JOIN);\n",
    );
    assert_eq!(fn_summary(&pg_option), [(None, 1, 1, 2, 2)]);
}

type FlaggedCase<'a> = (SqlDialect, &'a str, &'a str, &'a [(u32, &'a str)]);

#[test]
fn mssql_pivot_unpivot_openjson_delete_from_and_merge_flagged_lines() {
    let cases: &[FlaggedCase<'_>] = &[
        (
            SqlDialect::Mssql,
            "mssql/pivot_flagged.sql",
            super::mssql_pivot_full_sql(),
            &[(8, "or-chain-collapses-to-in")],
        ),
        (
            SqlDialect::Mssql,
            "mssql/unpivot_flagged.sql",
            super::mssql_unpivot_full_sql(),
            &[(8, "or-chain-collapses-to-in")],
        ),
        (
            SqlDialect::Mssql,
            "mssql/openjson_flagged.sql",
            super::mssql_openjson_subquery_sql(),
            &[(8, "or-chain-collapses-to-in")],
        ),
        (
            SqlDialect::Duckdb,
            "duckdb/pivot_flagged_invariance.sql",
            super::duckdb_pivot_invariance_sql(),
            &[],
        ),
        (
            SqlDialect::Mssql,
            "mssql/delete_from_subquery_or.sql",
            "\
DELETE o
FROM dbo.Orders AS o
INNER JOIN (
    SELECT Id FROM dbo.Audit WHERE Id = 1 OR Id = 2 OR Id = 3 OR Id = 4
) AS s ON s.Id = o.Id
WHERE o.Id = 1;
",
            &[(4, "or-chain-collapses-to-in")],
        ),
        (
            SqlDialect::Mssql,
            "mssql/delete_from_join_on_or.sql",
            "\
DELETE o
FROM dbo.Orders AS o
INNER JOIN dbo.Audit AS a
    ON a.OrderId = o.Id AND (a.Id = 1 OR a.Id = 2 OR a.Id = 3 OR a.Id = 4)
WHERE o.Id = 1;
",
            &[(4, "or-chain-collapses-to-in")],
        ),
        (
            SqlDialect::Mssql,
            "mssql/delete_from_subquery_having.sql",
            "\
DELETE o
FROM dbo.Orders AS o
INNER JOIN (
    SELECT CustomerId
    FROM dbo.Orders
    GROUP BY CustomerId
    HAVING CustomerId > 10
) AS s ON s.CustomerId = o.CustomerId
WHERE o.Id = 1;
",
            &[(7, "having-without-aggregate")],
        ),
        (
            SqlDialect::Mssql,
            "mssql/merge_flagged.sql",
            "\
MERGE dbo.Orders AS t
USING (
    SELECT Id, OrderId
    FROM dbo.Audit
    WHERE Id = 1 OR Id = 2 OR Id = 3 OR Id = 4
    GROUP BY Id, OrderId
    HAVING OrderId > 0
) AS s
ON t.Id = s.OrderId
WHEN MATCHED AND (t.Status = N'a' OR t.Status = N'b' OR t.Status = N'c')
    THEN UPDATE SET Status = CASE WHEN s.Id = 10 OR s.Id = 20 OR s.Id = 30 THEN N'x' ELSE N'y' END;
",
            &[
                (5, "or-chain-collapses-to-in"),
                (7, "having-without-aggregate"),
                (10, "or-chain-collapses-to-in"),
                (11, "or-chain-collapses-to-in"),
            ],
        ),
        (
            SqlDialect::Mysql,
            "mysql/delete_from_invariance.sql",
            "\
DELETE o
FROM orders AS o
INNER JOIN (
    SELECT id FROM audit WHERE id = 1 OR id = 2 OR id = 3 OR id = 4
) AS s ON s.id = o.id
WHERE o.id = 1;
",
            &[],
        ),
        (
            SqlDialect::Postgresql,
            "pg/merge_invariance.sql",
            "\
MERGE INTO orders AS t
USING (
    SELECT id FROM audit WHERE id = 1 OR id = 2 OR id = 3 OR id = 4
) AS s
ON t.id = s.id
WHEN MATCHED THEN UPDATE SET status = CASE WHEN s.id = 10 OR s.id = 20 OR s.id = 30 THEN 'x' ELSE 'y' END;
",
            &[],
        ),
        (
            SqlDialect::Mssql,
            "mssql/tvf_args_flagged.sql",
            super::MSSQL_TVF_SUBQUERY_SQL,
            &[(8, "or-chain-collapses-to-in")],
        ),
        (
            SqlDialect::Postgresql,
            "pg/tvf_args_invariance.sql",
            "\
SELECT f.val
FROM get_items((
    SELECT id FROM orders WHERE id = 1 OR id = 2 OR id = 3
)) AS f
WHERE f.val = 1;
",
            &[],
        ),
        (
            SqlDialect::Mssql,
            "mssql/cross_apply_values_or.sql",
            "\
SELECT o.Id, v.Val
FROM dbo.Orders AS o
CROSS APPLY (VALUES (
    CASE WHEN o.Id = 1 OR o.Id = 2 OR o.Id = 3 THEN N'a' ELSE N'b' END
)) AS v(Val)
WHERE o.Id = 1;
",
            &[(4, "or-chain-collapses-to-in")],
        ),
        (
            SqlDialect::Mssql,
            "mssql/merge_using_values_or.sql",
            super::MSSQL_MERGE_USING_VALUES_SUBQUERY_SQL,
            &[(7, "or-chain-collapses-to-in")],
        ),
        (
            SqlDialect::Postgresql,
            "pg/lateral_values_or_invariance.sql",
            "\
SELECT o.id, v.val
FROM orders AS o
CROSS JOIN LATERAL (VALUES (
    CASE WHEN o.id = 1 OR o.id = 2 OR o.id = 3 THEN 'a' ELSE 'b' END
)) AS v(val)
WHERE o.id = 1;
",
            &[],
        ),
    ];

    for &(dialect, path, sql, expected) in cases {
        let out = lower_dialect(dialect, path, sql);
        if dialect == SqlDialect::Mssql {
            assert!(out.rejected_statements.is_empty(), "rejected: {path}");
        }
        assert_eq!(flagged_pairs(&out), expected, "{path}");
    }
}

#[test]
fn literal_seed_rows_score_like_values_but_table_queries_still_branch() {
    let score = |source: &str| {
        let sql = format!(
            "IF NOT EXISTS (SELECT 1 FROM Items) BEGIN INSERT INTO Items (Id,Code) {source}; END"
        );
        let out = lower_dialect(SqlDialect::Mssql, "seed.sql", &sql);
        let f = &out.file_model.functions[0];
        (f.decision_points, f.cognitive_complexity)
    };
    let baseline = score("VALUES (1,N'a'),(2,NULL)");
    for count in [2, 5000] {
        let rows = vec!["SELECT 1,N'a'"; count].join(" UNION ALL ");
        assert_eq!(score(&rows), baseline);
    }
    for query in [
        "SELECT 1,NULL UNION ALL SELECT Id,Code FROM Items",
        "SELECT Id,Code FROM A UNION SELECT Id,Code FROM B",
        "SELECT 1,NULL UNION ALL SELECT 2,NULL WHERE 1=1",
    ] {
        let actual = score(query);
        assert!(actual.0 > baseline.0 && actual.1 > baseline.1);
    }
}

#[test]
fn aliased_literal_seed_rows_score_like_values_but_aliased_queries_still_branch() {
    let score = |dialect: SqlDialect, source: &str| {
        let sql = format!("INSERT INTO Items (Id, Code) {source};");
        let out = lower_dialect(dialect, "seed.sql", &sql);
        let f = &out.file_model.functions[0];
        (f.decision_points, f.cognitive_complexity)
    };
    for dialect in [
        SqlDialect::Mssql,
        SqlDialect::Postgresql,
        SqlDialect::Mysql,
        SqlDialect::Generic,
    ] {
        let baseline = score(dialect, "VALUES (1, 'a'), (2, NULL)");
        for seed in [
            "SELECT 1 AS Id, 'a' AS Code UNION ALL SELECT 2, NULL",
            "SELECT 1 Id, 'a' Code UNION ALL SELECT 2 Id, NULL Code",
            "SELECT -1 AS \"Id\", ('a') Code UNION ALL SELECT 2, NULL",
        ] {
            assert_eq!(score(dialect, seed), baseline, "{dialect:?}: {seed}");
        }
        for query in [
            "SELECT 1 AS Id, 'a' AS Code UNION ALL SELECT Id, Code FROM Items",
            "SELECT 1 AS Id, 'a' AS Code UNION ALL SELECT 2 AS Id, NULL AS Code WHERE 1 = 1",
            "SELECT 1 + 1 AS Id, 'a' AS Code UNION ALL SELECT 2, NULL",
            "SELECT 1 AS Id, 'a' AS Code FROM Items UNION ALL SELECT 2, NULL",
        ] {
            let actual = score(dialect, query);
            assert!(
                actual.0 > baseline.0 && actual.1 > baseline.1,
                "{dialect:?}: {query} scored {actual:?}"
            );
        }
    }
}

#[test]
fn mssql_unterminated_aliased_seed_before_else_or_a_new_statement_scores_like_values() {
    let score = |seed: &str, next: &str| {
        let sql = format!(
            "IF 1 = 1\n INSERT INTO dbo.Items (Id) {seed}\nELSE IF 2 = 2\n PRINT 'a'\n{next}\n"
        );
        let out = lower_dialect(SqlDialect::Mssql, "seed.sql", &sql);
        let f = &out.file_model.functions[0];
        (f.decision_points, f.cognitive_complexity)
    };
    let next_statements = ["", "GO", "INSERT INTO dbo.Items (Id) VALUES (3)"];
    for next in next_statements {
        let baseline = score("VALUES (1), (2)", next);
        for seed in [
            "SELECT 1 UNION ALL SELECT 2",
            "SELECT 1 AS Id UNION ALL SELECT 2 Id",
            "SELECT 1 [Id] UNION ALL SELECT 2 \"Id\"",
        ] {
            assert_eq!(score(seed, next), baseline, "{seed} before {next:?}");
        }
    }
}

#[test]
fn literal_rows_followed_by_reserved_words_or_clauses_still_branch() {
    let score = |dialect: SqlDialect, source: &str| {
        let sql = format!("INSERT INTO Items (Id) {source};");
        let out = lower_dialect(dialect, "seed.sql", &sql);
        out.file_model.functions[0].cognitive_complexity
    };
    for dialect in [
        SqlDialect::Mssql,
        SqlDialect::Postgresql,
        SqlDialect::Mysql,
        SqlDialect::Sqlite,
        SqlDialect::Duckdb,
        SqlDialect::Generic,
    ] {
        let baseline = score(dialect, "VALUES (1), (2)");
        for query in [
            "SELECT 1 AS FROM UNION ALL SELECT 2",
            "SELECT 1 Id UNION ALL SELECT 2 Id ORDER BY Id",
            "SELECT 1 Id UNION ALL SELECT 2 Id FOR UPDATE",
            "SELECT 1 Id UNION ALL SELECT 2 Id WINDOW w AS ()",
        ] {
            assert!(
                score(dialect, query) > baseline,
                "{dialect:?}: {query} must not score like VALUES"
            );
        }
    }
}

#[test]
fn mssql_seed_literals_allow_parentheses_and_optional_terminators() {
    for seed in [
        "SELECT (1) UNION ALL SELECT (2);",
        "SELECT 1 UNION ALL SELECT 2",
    ] {
        let sql = format!(
            "IF NOT EXISTS (SELECT 1 FROM dbo.Items) BEGIN INSERT INTO dbo.Items (Id) {seed}\nINSERT INTO dbo.Items (Id) VALUES (3); END"
        );
        let out = lower_dialect(SqlDialect::Mssql, "seed.sql", &sql);
        assert_eq!(out.file_model.functions[0].cognitive_complexity, 3);
    }
}

#[test]
fn postgresql_copy_from_stdin_multiline_comments_and_crlf_preserve_following_statements() {
    let multiline = "\
CREATE TABLE public.users (id INT PRIMARY KEY, name TEXT);
COPY public.users (
    id,
    name
) FROM stdin;
1\talice
\\N\tbob
\\.
\\set ON_ERROR_STOP on
SELECT * FROM public.users;
DROP TABLE public.users;
";
    let out = lower_dialect(SqlDialect::Postgresql, "pg/copy_multiline.sql", multiline);
    assert!(out.rejected_statements.is_empty());
    assert_eq!(out.parsed_statements.len(), 4);
    assert!(
        out.file_model
            .hazard_lines
            .iter()
            .any(|h| h.rule == "select-star" && h.line == 10)
    );
    assert!(
        out.file_model
            .hazard_lines
            .iter()
            .any(|h| h.rule == "drop" && h.line == 11)
    );

    let trailing_comment = "\
COPY public.users (id, name) FROM stdin; -- dump payload
1\talice
\\.
DELETE FROM public.users;
";
    let comment_out = lower_dialect(
        SqlDialect::Postgresql,
        "pg/copy_comment.sql",
        trailing_comment,
    );
    assert!(comment_out.rejected_statements.is_empty());
    assert_eq!(comment_out.parsed_statements.len(), 2);
    assert!(
        comment_out
            .file_model
            .hazard_lines
            .iter()
            .any(|h| h.rule == "delete-without-filter" && h.line == 4)
    );

    let crlf = multiline.replace('\n', "\r\n");
    let crlf_out = lower_dialect(SqlDialect::Postgresql, "pg/copy_crlf.sql", &crlf);
    assert_eq!(
        crlf_out.parsed_statements.len(),
        out.parsed_statements.len()
    );
    assert_eq!(
        crlf_out.file_model.hazard_lines,
        out.file_model.hazard_lines
    );
}
