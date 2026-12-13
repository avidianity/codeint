use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use crate::common::{
    assert_doctor_counts_language_files, assert_import_metrics_absent, check_json_with_config,
    finding_names, init_git_repo, init_git_repo_with, run_check_json as check_json,
    run_codeint_stdout as run_stdout, run_codeint_text,
};

const WORKSPACE_FILES: [(&str, &str); 3] = [
    (
        "package.json",
        r#"{"private":true,"workspaces":["packages/*"]}"#,
    ),
    ("packages/billing/package.json", r#"{"name":"billing"}"#),
    ("packages/analytics/package.json", r#"{"name":"analytics"}"#),
];

fn init_workspace_repo(extra: &[(&str, &str)]) -> tempfile::TempDir {
    init_git_repo_with(&WORKSPACE_FILES, extra)
}

fn assert_format_contains(dir: &Path, format: &str, needles: &[&str]) {
    let output = run_stdout(dir, &["check", "--format", format], 0);
    for needle in needles {
        assert!(
            output.contains(needle),
            "expected {needle:?} in {format} output: {output}"
        );
    }
}

fn dialects_config(entries: &[(&str, &[&str])], disabled_rules: &[&str]) -> String {
    let dialects: Vec<Value> = entries
        .iter()
        .map(|(dialect, include)| json!({ "dialect": dialect, "include": include }))
        .collect();
    if disabled_rules.is_empty() {
        json!({ "dialects": { "sql": dialects } }).to_string()
    } else {
        json!({
            "dialects": { "sql": dialects },
            "hazards": { "disabled_rules": disabled_rules }
        })
        .to_string()
    }
}

fn prod_hazard_findings(report: &Value) -> &[Value] {
    report["source_sets"]["production"]["hazards"]["findings"]
        .as_array()
        .expect("hazard findings")
}

fn has_rejected(report: &Value, path: &str, dialect: Option<&str>) -> bool {
    report["file_diagnostics"]
        .as_array()
        .expect("file diagnostics")
        .iter()
        .any(|entry| {
            entry["path"].as_str() == Some(path)
                && entry["kind"].as_str() == Some("rejected-statement")
                && dialect.is_none_or(|d| {
                    entry["message"]
                        .as_str()
                        .is_some_and(|message| message.contains(d))
                })
        })
}

fn repeated_report_query() -> &'static str {
    concat!(
        "SELECT o.customer_id, o.region, o.channel, o.currency, o.status, ",
        "SUM(o.subtotal), SUM(o.tax_amount), SUM(o.shipping_fee), SUM(o.discount_amount), COUNT(o.id)\n",
        "FROM orders AS o\n",
        "JOIN customers AS c ON c.id = o.customer_id\n",
        "WHERE o.status = 'completed' AND o.region = 'north' AND o.subtotal > 50 AND c.tier = 'gold'\n",
        "GROUP BY o.customer_id, o.region, o.channel, o.currency, o.status\n",
        "ORDER BY o.customer_id;\n",
    )
}

fn eroded_monthly_totals_view() -> &'static str {
    concat!(
        "CREATE VIEW monthly_totals AS\n",
        "SELECT o.id,\n",
        "  CASE\n",
        "    WHEN o.status = 'a' THEN 1\n",
        "    WHEN o.status = 'b' THEN 2\n",
        "    WHEN o.status = 'c' THEN 3\n",
        "    WHEN o.status = 'd' THEN 4\n",
        "    WHEN o.status = 'e' THEN 5\n",
        "    WHEN o.status = 'f' THEN 6\n",
        "    ELSE 0\n",
        "  END AS bucket\n",
        "FROM orders AS o\n",
        "JOIN accounts AS a ON a.id = o.account_id\n",
        "JOIN regions AS r ON r.id = a.region_id\n",
        "WHERE o.total > 0 AND o.active = 1 AND o.kind = 'web' AND a.tier = 'pro' AND r.enabled = 1;\n",
    )
}

#[test]
fn generic_sql_measures_metrics_object_names_absent_imports_workspaces_and_languages_filter() {
    let verbose_sql = concat!(
        "SELECT id, status\n",
        "FROM orders\n",
        "WHERE status = 'a' OR status = 'b' OR status = 'c' OR status = 'd';\n",
        "SELECT id\n",
        "FROM orders\n",
        "GROUP BY id\n",
        "HAVING id > 10;\n",
    );
    let repo = init_workspace_repo(&[
        (
            "packages/billing/queries/views.sql",
            eroded_monthly_totals_view(),
        ),
        ("packages/billing/queries/verbose.sql", verbose_sql),
        (
            "packages/billing/queries/dup_a.sql",
            repeated_report_query(),
        ),
        (
            "packages/analytics/queries/dup_b.sql",
            repeated_report_query(),
        ),
    ]);

    let report = check_json(repo.path());
    assert_eq!(report["files"], 4, "report: {report}");
    assert_import_metrics_absent(&report);

    let prod = &report["source_sets"]["production"];
    let eroded_names = finding_names(&prod["erosion"]["findings"]);
    assert!(
        eroded_names.contains(&"monthly_totals"),
        "expected monthly_totals in erosion findings: {report}"
    );
    assert!(
        prod["cognitive_complexity"]["total_cognitive_complexity"]
            .as_u64()
            .unwrap_or(0)
            > 0,
        "report: {report}"
    );
    assert!(
        prod["duplication"]["clone_lines"].as_u64().unwrap_or(0) > 0,
        "expected duplication clone lines: {report}"
    );
    let flagged_rules: Vec<&str> = prod["verbosity"]["findings"]
        .as_array()
        .expect("verbosity findings")
        .iter()
        .filter_map(|f| f["rule"].as_str())
        .collect();
    assert!(
        flagged_rules.contains(&"or-chain-collapses-to-in")
            && flagged_rules.contains(&"having-without-aggregate"),
        "expected SQL verbosity rules, got: {flagged_rules:?}"
    );

    let package_paths: Vec<&str> = prod["packages"]
        .as_array()
        .expect("packages")
        .iter()
        .filter_map(|p| p["path"].as_str())
        .collect();
    assert_eq!(
        package_paths,
        [".", "packages/analytics", "packages/billing"]
    );

    let filtered = check_json_with_config(
        repo.path(),
        r#"{"languages":[{"plugin":"sql","include":["packages/billing"],"exclude":["packages/billing/queries/dup_a.sql"]}]}"#,
    );
    assert_eq!(filtered["files"], 2, "filtered: {filtered}");
}

#[test]
fn sql_source_set_rules_and_overrides_classify_dumps_migrations_tests_and_production() {
    let repo = init_git_repo(&[
        (
            "dumps/pg.sql",
            "-- PostgreSQL database dump\nSELECT id FROM accounts WHERE id = 1;\n",
        ),
        (
            "dumps/mysql.sql",
            "-- MySQL dump 10.13\nSELECT id FROM accounts WHERE id = 1;\n",
        ),
        (
            "db/drizzle_marked.sql",
            "CREATE TABLE t1 (id INT);\n--> statement-breakpoint\nCREATE TABLE t2 (id INT);\n",
        ),
        ("drizzle/0001_init.sql", "CREATE TABLE t3 (id INT);\n"),
        (
            "db/atlas.sql",
            "-- atlas:txmode none\nCREATE TABLE t4 (id INT);\n",
        ),
        (
            "prisma/migrations/0001_init/migration.sql",
            "CREATE TABLE t5 (id INT);\n",
        ),
        (
            "migrations/0001_handwritten.sql",
            "CREATE TABLE users (id INT PRIMARY KEY);\n",
        ),
        ("test/seed.sql", "SELECT id FROM users WHERE id = 1;\n"),
        ("tests/verify.sql", "SELECT id FROM users WHERE id = 2;\n"),
        (
            "fixtures/sample.sql",
            "SELECT id FROM users WHERE id = 3;\n",
        ),
    ]);

    let report = check_json(repo.path());
    assert_eq!(report["source_sets"]["production"]["files"], 1, "{report}");
    assert_eq!(report["source_sets"]["generated"]["files"], 6, "{report}");
    assert_eq!(report["source_sets"]["test"]["files"], 3, "{report}");

    let overridden = check_json_with_config(
        repo.path(),
        r#"{"source_sets":{"production":["fixtures/**"]}}"#,
    );
    assert_eq!(
        overridden["source_sets"]["production"]["files"], 2,
        "{overridden}"
    );
    assert_eq!(
        overridden["source_sets"]["test"]["files"], 2,
        "{overridden}"
    );
}

#[test]
fn templated_sql_skipped_and_rejected_statements_render_in_all_formats() {
    let repo = init_git_repo(&[
        (
            "queries/template.sql",
            "SELECT id FROM {{ table_name }} WHERE active = 1;\n",
        ),
        (
            "queries/mixed.sql",
            "SELECT id FROM accounts WHERE id = 1;\nSELECT FROM ???;\n",
        ),
    ]);

    let json = check_json(repo.path());
    assert_eq!(json["files"], 1, "{json}");
    assert_eq!(json["skipped"][0]["path"], "queries/template.sql");
    assert_eq!(json["skipped"][0]["reason"], "cannot parse: templated SQL");
    assert_eq!(json["file_diagnostics"][0]["path"], "queries/mixed.sql");
    assert_eq!(json["file_diagnostics"][0]["line"], 2);
    assert_eq!(json["file_diagnostics"][0]["kind"], "rejected-statement");
    assert!(
        json["file_diagnostics"][0]["message"]
            .as_str()
            .is_some_and(|m| m.contains("generic SQL")),
        "diagnostic: {}",
        json["file_diagnostics"][0]
    );

    assert_format_contains(
        repo.path(),
        "toon",
        &["templated SQL", "file_diagnostics", "generic SQL"],
    );
    assert_format_contains(
        repo.path(),
        "markdown",
        &[
            "templated SQL",
            "## File diagnostics",
            "`queries/mixed.sql:2`",
            "`rejected-statement`",
            "generic SQL",
        ],
    );

    let sarif: Value =
        serde_json::from_str(&run_stdout(repo.path(), &["check", "--format", "sarif"], 0))
            .expect("valid sarif");
    assert!(sarif["runs"][0]["results"].is_array());
}

#[test]
fn sql_dialects_monorepo_handles_all_four_dialects_generic_fallback_and_doctor() {
    let pg_sql = concat!(
        "\\dt\n",
        "CREATE FUNCTION compute_tier(val INT) RETURNS INT AS $$\n",
        "BEGIN\n",
        "  IF val > 10 THEN\n",
        "    RETURN 2;\n",
        "  ELSIF val > 5 THEN\n",
        "    RETURN 1;\n",
        "  END IF;\n",
        "  RETURN 0;\n",
        "END;\n",
        "$$ LANGUAGE plpgsql;\n",
        "SELECT FROM ???;\n",
    );
    let mysql_sql = concat!(
        "DELIMITER //\n",
        "CREATE PROCEDURE refresh_totals()\n",
        "BEGIN\n",
        "  IF 1 = 1 THEN\n",
        "    SELECT id FROM orders WHERE id = 1;\n",
        "  END IF;\n",
        "END//\n",
        "DELIMITER ;\n",
    );
    let sqlite_sql = concat!(
        "CREATE TRIGGER audit_insert AFTER INSERT ON orders\n",
        "BEGIN\n",
        "  INSERT INTO audit_log(order_id) VALUES (NEW.id);\n",
        "END;\n",
    );
    let duckdb_sql = concat!(".mode csv\n", "CREATE MACRO double_val(x) AS x * 2;\n",);
    let generic_sql = "SELECT id FROM items WHERE id = 1;\n";

    let config = dialects_config(
        &[
            ("postgresql", &["pg/**"]),
            ("mysql", &["mysql/**"]),
            ("sqlite", &["sqlite/**"]),
            ("duckdb", &["duckdb/**"]),
        ],
        &[],
    );
    let repo = init_git_repo(&[
        ("codeint.json", config.as_str()),
        ("pg/routine.sql", pg_sql),
        ("mysql/proc.sql", mysql_sql),
        ("sqlite/trigger.sql", sqlite_sql),
        ("duckdb/macro.sql", duckdb_sql),
        ("shared/generic.sql", generic_sql),
    ]);

    let report = check_json(repo.path());
    assert_eq!(report["files"], 5, "{report}");
    assert!(
        has_rejected(&report, "pg/routine.sql", Some("postgresql")),
        "expected pg/routine.sql rejected with postgresql dialect: {report}"
    );
    assert!(
        !has_rejected(&report, "duckdb/macro.sql", None),
        "duckdb dot-command + macro should not be rejected: {report}"
    );
    assert!(
        !has_rejected(&report, "sqlite/trigger.sql", None),
        "sqlite trigger should not be rejected: {report}"
    );

    let mut dialects: Vec<&str> = scope_summaries(&report)
        .iter()
        .filter_map(|s| s["fields"]["dialect"].as_str())
        .collect();
    dialects.sort_unstable();
    assert_eq!(
        dialects,
        ["duckdb", "generic SQL", "mysql", "postgresql", "sqlite"]
    );

    assert_doctor_counts_language_files(repo.path(), "sql: 5");
}

#[test]
fn sql_dialects_errors_and_init_behavior() {
    let sql_repo =
        |config: &str| init_git_repo(&[("codeint.json", config), ("db/query.sql", "SELECT 1;\n")]);
    let unknown_repo =
        sql_repo(r#"{"dialects":{"sql":[{"dialect":"oracle","include":["db/**"]}]}}"#);
    let (_, unknown_stderr) = run_codeint_text(unknown_repo.path(), &["check"], 2);
    assert!(
        unknown_stderr.contains("postgresql")
            && unknown_stderr.contains("mysql")
            && unknown_stderr.contains("sqlite")
            && unknown_stderr.contains("duckdb")
            && unknown_stderr.contains("mssql")
            && !unknown_stderr.contains("generic"),
        "stderr: {unknown_stderr}"
    );
    let (doctor_stdout, _) = run_codeint_text(unknown_repo.path(), &["doctor"], 1);
    assert!(
        doctor_stdout.contains("[ERROR] config") && doctor_stdout.contains("oracle"),
        "doctor stdout: {doctor_stdout}"
    );
    let (_, config_stderr) = run_codeint_text(unknown_repo.path(), &["config", "--resolved"], 2);
    assert!(config_stderr.contains("oracle"), "stderr: {config_stderr}");

    let generic_repo =
        sql_repo(r#"{"dialects":{"sql":[{"dialect":"generic","include":["db/**"]}]}}"#);
    let (_, generic_stderr) = run_codeint_text(generic_repo.path(), &["check"], 2);
    assert!(
        generic_stderr.contains("generic") && generic_stderr.contains("postgresql"),
        "stderr: {generic_stderr}"
    );

    let unknown_lang_repo = sql_repo(r#"{"dialects":{"cobol":[]}}"#);
    let (unknown_lang_doctor, _) = run_codeint_text(unknown_lang_repo.path(), &["doctor"], 1);
    assert!(
        unknown_lang_doctor.contains("[ERROR] config") && unknown_lang_doctor.contains("cobol"),
        "doctor stdout: {unknown_lang_doctor}"
    );
    let (_, unknown_lang_config) =
        run_codeint_text(unknown_lang_repo.path(), &["config", "--resolved"], 2);
    assert!(
        unknown_lang_config.contains("cobol"),
        "stderr: {unknown_lang_config}"
    );

    let overlap_config = dialects_config(
        &[("postgresql", &["db/**"]), ("duckdb", &["db/analytics/**"])],
        &[],
    );
    let overlap_repo = init_git_repo(&[
        ("codeint.json", overlap_config.as_str()),
        ("db/analytics/report.sql", "SELECT 1;\n"),
    ]);
    let (_, overlap_stderr) = run_codeint_text(overlap_repo.path(), &["check"], 2);
    for expected in [
        "dialects.sql",
        "db/analytics/report.sql",
        "postgresql",
        "duckdb",
        "db/**",
        "db/analytics/**",
    ] {
        assert!(
            overlap_stderr.contains(expected),
            "expected {expected:?} in stderr: {overlap_stderr}"
        );
    }

    let with_sql = init_git_repo(&[("queries/a.sql", "SELECT 1;\n")]);
    run_stdout(with_sql.path(), &["init"], 0);
    let sql_config =
        fs::read_to_string(with_sql.path().join("codeint.jsonc")).expect("read codeint.jsonc");
    assert!(
        sql_config.contains("dialects.sql") && sql_config.contains("\"plugin\": \"sql\""),
        "config: {sql_config}"
    );
    assert!(
        sql_config.contains("dialects.sql (postgresql, mysql, sqlite, duckdb, mssql)"),
        "config: {sql_config}"
    );
    assert!(
        !sql_config.contains("\"dialect\":"),
        "init must not guess a dialect: {sql_config}"
    );
    check_json(with_sql.path());

    let without_sql = init_git_repo(&[("src/app.ts", "export const x = 1;\n")]);
    run_stdout(without_sql.path(), &["init"], 0);
    let ts_config =
        fs::read_to_string(without_sql.path().join("codeint.jsonc")).expect("read codeint.jsonc");
    assert!(
        !ts_config.contains("dialects.sql"),
        "config without sql must not mention dialects.sql: {ts_config}"
    );
}

#[test]
fn sql_schema_pass_handles_migrations_source_sets_scopes_all_five_rules_and_disabled_rules() {
    let schema_dialects: &[(&str, &[&str])] = &[
        (
            "postgresql",
            &["packages/billing/pg/**", "packages/analytics/pg/**"],
        ),
        ("sqlite", &["packages/billing/sqlite/**"]),
        ("duckdb", &["packages/analytics/duckdb/**"]),
    ];
    let config = dialects_config(schema_dialects, &[]);
    let repo = init_workspace_repo(&[
        ("codeint.json", config.as_str()),
        (
            "packages/billing/pg/drizzle/001_create.sql",
            concat!(
                "CREATE TABLE customers (id INT PRIMARY KEY, code TEXT, email TEXT, legacy TEXT);\n",
                "CREATE TABLE invoices (id INT PRIMARY KEY, customer_id INT, status TEXT, total INT);\n",
                "CREATE TABLE temp_notes (id INT PRIMARY KEY);\n",
            ),
        ),
        (
            "packages/billing/pg/migrations/002_alter.sql",
            concat!(
                "ALTER TABLE customers DROP COLUMN legacy;\n",
                "CREATE INDEX idx_customers_email ON customers (email);\n",
                "DROP TABLE temp_notes;\n",
            ),
        ),
        (
            "packages/billing/pg/vendor/000_vendored.sql",
            "CREATE TABLE vendored_only (id INT PRIMARY KEY, name TEXT);\n",
        ),
        (
            "packages/billing/pg/queries.sql",
            concat!(
                "SELECT c.id FROM customers AS c WHERE c.code = 'abc';\n",
                "SELECT c.id FROM customers AS c ORDER BY c.code;\n",
                "SELECT c.id FROM customers AS c JOIN invoices AS i ON i.customer_id = c.id WHERE c.id = 1;\n",
                "SELECT c.legacy FROM customers AS c WHERE c.id = 1;\n",
                "SELECT c.id FROM customers AS c WHERE c.email = 42;\n",
                "SELECT v.missing_col FROM vendored_only AS v WHERE v.name = 'x';\n",
                "SELECT g.whatever FROM unknown_table AS g WHERE g.col = 1;\n",
                "SELECT c.id FROM customers AS c JOIN invoices AS i ON c.id = i.id WHERE id = 1;\n",
            ),
        ),
        (
            "packages/billing/sqlite/schema.sql",
            "CREATE TABLE local_cache (k TEXT PRIMARY KEY);\n",
        ),
        (
            "packages/analytics/pg/schema.sql",
            "CREATE TABLE events (id INT PRIMARY KEY);\nCREATE TABLE sessions (id INT PRIMARY KEY);\nCREATE TABLE metrics (id INT PRIMARY KEY);\n",
        ),
        (
            "packages/analytics/duckdb/schema.sql",
            "CREATE TABLE rollups (id INT PRIMARY KEY);\n",
        ),
    ]);

    let report = check_json(repo.path());
    let schemas: Vec<(Option<&str>, &str, &str)> = scope_summaries(&report)
        .iter()
        .map(|s| {
            (
                s.get("package").and_then(Value::as_str),
                s["fields"]["dialect"].as_str().expect("dialect"),
                s["fields"]["tables"].as_str().expect("tables"),
            )
        })
        .collect();
    assert_eq!(
        schemas,
        [
            (Some("packages/analytics"), "duckdb", "1"),
            (Some("packages/analytics"), "postgresql", "3"),
            (Some("packages/billing"), "postgresql", "2"),
            (Some("packages/billing"), "sqlite", "1"),
        ],
        "report: {report}"
    );

    let query_hits: Vec<(u64, &str)> = prod_hazard_findings(&report)
        .iter()
        .filter(|f| f["path"] == "packages/billing/pg/queries.sql")
        .map(|f| {
            (
                f["line"].as_u64().expect("line"),
                f["rule"].as_str().expect("rule"),
            )
        })
        .collect();
    for expected in [
        (1, "filter-on-unindexed-column"),
        (2, "order-by-unindexed-column"),
        (3, "join-on-unindexed-column"),
        (4, "unknown-column"),
        (5, "text-compared-to-number"),
    ] {
        assert!(
            query_hits.contains(&expected),
            "expected {expected:?} in query_hits: {query_hits:?}"
        );
    }
    for silent_line in [6u64, 7, 8] {
        assert!(
            !query_hits.iter().any(|(line, rule)| {
                *line == silent_line
                    && matches!(
                        *rule,
                        "filter-on-unindexed-column"
                            | "order-by-unindexed-column"
                            | "join-on-unindexed-column"
                            | "unknown-column"
                            | "text-compared-to-number"
                    )
            }),
            "expected schema silence on line {silent_line}, got: {query_hits:?}"
        );
    }

    assert_format_contains(
        repo.path(),
        "markdown",
        &["## Scope summaries", "`packages/billing`"],
    );
    assert_format_contains(repo.path(), "toon", &["scope_summaries"]);

    fs::write(
        repo.path().join("codeint.json"),
        dialects_config(
            schema_dialects,
            &["unknown-column", "text-compared-to-number"],
        ),
    )
    .expect("update config");
    let disabled = check_json(repo.path());
    let disabled_rules: Vec<&str> = prod_hazard_findings(&disabled)
        .iter()
        .filter_map(|f| f["rule"].as_str())
        .collect();
    assert!(!disabled_rules.contains(&"unknown-column"));
    assert!(!disabled_rules.contains(&"text-compared-to-number"));
    assert!(disabled_rules.contains(&"filter-on-unindexed-column"));
}

#[test]
fn sql_schema_skips_down_migration_files_while_still_running_rules_on_them() {
    let repo = init_git_repo(&[
        (
            "migrations/001_init/up.sql",
            "CREATE TABLE accounts (id INT PRIMARY KEY, email TEXT NOT NULL);\n",
        ),
        ("migrations/001_init/down.sql", "DROP TABLE accounts;\n"),
        (
            "migrations/002_add_handle.up.sql",
            "ALTER TABLE accounts ADD COLUMN handle TEXT;\n",
        ),
        (
            "migrations/002_add_handle.down.sql",
            "ALTER TABLE accounts DROP COLUMN handle;\nDROP TABLE IF EXISTS legacy_audit;\n",
        ),
        (
            "queries/fetch.sql",
            "SELECT id, handle FROM accounts WHERE id = 1;\n",
        ),
    ]);

    let report = check_json(repo.path());
    assert_eq!(
        report["scope_summaries"][0]["fields"]["tables"], "1",
        "report: {report}"
    );

    let findings = prod_hazard_findings(&report);
    let query_findings: Vec<&Value> = findings
        .iter()
        .filter(|f| f["path"] == "queries/fetch.sql")
        .collect();
    assert!(
        query_findings.is_empty(),
        "down migrations must not drop forward schema columns: {query_findings:?}"
    );
    let down_drops: Vec<&str> = findings
        .iter()
        .filter(|f| f["rule"] == "drop")
        .filter_map(|f| f["path"].as_str())
        .collect();
    assert!(
        down_drops.contains(&"migrations/001_init/down.sql")
            && down_drops.contains(&"migrations/002_add_handle.down.sql"),
        "down migrations must still run statement hazard rules: {down_drops:?}"
    );
}

fn scope_summaries(report: &Value) -> &[Value] {
    report["scope_summaries"]
        .as_array()
        .expect("scope_summaries")
}

fn render_saved_report(dir: &Path, saved_path: &Path, format: &str) -> String {
    let saved_str = saved_path.to_str().expect("utf8 path");
    run_stdout(dir, &["report", saved_str, "--format", format], 0)
}

#[test]
fn codeint_report_loads_legacy_saved_json_with_sql_schemas_and_rejected_statements() {
    let repo = init_git_repo(&[("README.md", "legacy report test\n")]);
    let historical = json!({
        "files": 1,
        "source_lines": 4,
        "source_sets": {},
        "rejected_statements": [
            { "path": "queries/mixed.sql", "line": 2, "dialect": "postgresql" }
        ],
        "sql_schemas": [
            { "package": "packages/billing", "dialect": "postgresql", "tables": 2 }
        ]
    })
    .to_string();
    let saved_path = repo.path().join("legacy-report.json");
    fs::write(&saved_path, historical).expect("write legacy report");

    let markdown = render_saved_report(repo.path(), &saved_path, "markdown");
    assert!(
        markdown.contains("## Scope summaries")
            && markdown.contains("`packages/billing`")
            && markdown.contains("## File diagnostics")
            && markdown.contains("`queries/mixed.sql:2`"),
        "markdown: {markdown}"
    );

    let json_out = render_saved_report(repo.path(), &saved_path, "json");
    let parsed: Value = serde_json::from_str(&json_out).expect("valid json");
    assert_eq!(parsed["file_diagnostics"][0]["path"], "queries/mixed.sql");
    assert_eq!(parsed["scope_summaries"][0]["fields"]["tables"], "2");
}

#[test]
fn sql_having_on_implicit_aggregate_group_stays_unflagged_while_grouped_having_is_flagged() {
    let repo = init_git_repo(&[
        (
            "queries/implicit_group.sql",
            "SELECT COUNT(*) FROM (SELECT 1) AS t HAVING 1 = 0;\n",
        ),
        (
            "queries/empty_input.sql",
            "SELECT COUNT(*) FROM (SELECT 1 WHERE 0) AS t HAVING 1 = 0;\n",
        ),
        (
            "queries/grouped.sql",
            "SELECT dept, COUNT(*) FROM emp GROUP BY dept HAVING dept = 'sales';\n",
        ),
    ]);

    let report = check_json(repo.path());
    let verbosity_findings = report["source_sets"]["production"]["verbosity"]["findings"]
        .as_array()
        .expect("verbosity findings");
    let having_paths: Vec<&str> = verbosity_findings
        .iter()
        .filter(|f| f["rule"] == "having-without-aggregate")
        .filter_map(|f| f["path"].as_str())
        .collect();
    assert_eq!(
        having_paths,
        vec!["queries/grouped.sql"],
        "expected only grouped HAVING to be flagged, got: {verbosity_findings:?}"
    );
}

#[test]
fn postgresql_quoted_column_names_do_not_collide_with_lowercase_columns() {
    let repo = init_git_repo(&[(
        "queries/prices.sql",
        "CREATE TABLE t (\"Price\" INTEGER PRIMARY KEY, price TEXT);\nSELECT \"Price\" FROM t WHERE \"Price\" = 1;\nSELECT price FROM t WHERE price = 1;\n",
    )]);

    let report = check_json_with_config(
        repo.path(),
        r#"{"dialects":{"sql":[{"dialect":"postgresql","include":["**/*.sql"]}]}}"#,
    );
    let findings = prod_hazard_findings(&report);
    let hits: Vec<(u64, &str)> = findings
        .iter()
        .filter(|f| f["path"] == "queries/prices.sql")
        .map(|f| {
            (
                f["line"].as_u64().expect("line"),
                f["rule"].as_str().expect("rule"),
            )
        })
        .collect();
    assert_eq!(
        hits,
        vec![
            (3, "filter-on-unindexed-column"),
            (3, "text-compared-to-number"),
        ],
        "expected hazards only on lowercase text column price (line 3), got: {findings:?}"
    );
}

fn eroded_mssql_rebuild_proc() -> &'static str {
    concat!(
        "CREATE OR ALTER PROCEDURE [dbo].[RebuildLedger] @AccountId INT, @Limit INT\n",
        "AS\n",
        "BEGIN\n",
        "    IF @Limit > 100 AND @AccountId > 0\n",
        "    BEGIN\n",
        "        IF @Limit > 500 OR @Limit = 250\n",
        "        BEGIN\n",
        "            WHILE @AccountId > 0\n",
        "            BEGIN\n",
        "                SET @AccountId = @AccountId - 1\n",
        "            END\n",
        "        END\n",
        "    END\n",
        "    ELSE IF @Limit > 10\n",
        "    BEGIN\n",
        "        SELECT [o].[Id]\n",
        "        FROM [dbo].[Orders] AS [o]\n",
        "        JOIN [dbo].[Accounts] AS [a] ON [a].[Id] = [o].[AccountId]\n",
        "        WHERE [o].[Status] = N'open' AND [a].[Active] = 1 OR [o].[Priority] = 1\n",
        "    END\n",
        "    BEGIN TRY\n",
        "        UPDATE [dbo].[Orders] SET [Status] = N'rebuilt' WHERE [Id] = @AccountId\n",
        "    END TRY\n",
        "    BEGIN CATCH\n",
        "        IF @@TRANCOUNT > 0\n",
        "            ROLLBACK TRAN\n",
        "    END CATCH\n",
        "END\n",
        "GO\n",
        "THIS IS BROKEN TSQL WHERE [a] = 1 AND [b] = 2\n",
    )
}

#[test]
fn mssql_dialect_runs_check_end_to_end_with_batches_routines_and_scope_summary() {
    let schema_sql = concat!(
        ":setvar db AppDb\n",
        ":r ./seed.sql\n",
        "USE [AppDb]\n",
        "GO\n",
        "CREATE TABLE [dbo].[Orders] ([Id] INT PRIMARY KEY, [AccountId] INT, [Status] NVARCHAR(20))\n",
        "INSERT INTO [dbo].[Orders] ([Id], [AccountId], [Status]) VALUES (1, 1, N'open')\n",
        "UPDATE [dbo].[Orders] SET [Status] = N'done' WHERE [Id] = 1\n",
        "GO\n",
        "SELECT [Id] FROM [dbo].[Orders] WHERE [Id] = 1\n",
    );
    let config = dialects_config(&[("mssql", &["mssql/**"]), ("postgresql", &["pg/**"])], &[]);
    let repo = init_git_repo(&[
        ("codeint.json", config.as_str()),
        ("mssql/schema.sql", schema_sql),
        ("mssql/routines.sql", eroded_mssql_rebuild_proc()),
        (
            "pg/users.sql",
            "CREATE TABLE users (id INT PRIMARY KEY);\nSELECT id FROM users WHERE id = 1;\n",
        ),
        ("shared/generic.sql", "SELECT 1;\n"),
    ]);

    let report = check_json(repo.path());
    assert_eq!(report["files"], 4, "{report}");
    assert!(
        !has_rejected(&report, "mssql/schema.sql", None),
        "mssql schema + sqlcmd + GO batches should parse cleanly: {report}"
    );
    assert!(
        has_rejected(&report, "mssql/routines.sql", Some("mssql")),
        "expected rejected-statement diagnostic for mssql/routines.sql: {report}"
    );

    let prod = &report["source_sets"]["production"];
    let eroded = finding_names(&prod["erosion"]["findings"]);
    assert!(
        eroded.contains(&"dbo.RebuildLedger"),
        "expected dbo.RebuildLedger in erosion findings: {report}"
    );

    let mut summary_pairs: Vec<(&str, &str)> = scope_summaries(&report)
        .iter()
        .map(|s| {
            (
                s["fields"]["dialect"].as_str().expect("dialect"),
                s["fields"]["tables"].as_str().expect("tables"),
            )
        })
        .collect();
    summary_pairs.sort_unstable();
    assert_eq!(
        summary_pairs,
        [("generic SQL", "0"), ("mssql", "1"), ("postgresql", "1")],
        "scope summaries: {report}"
    );
    assert_doctor_counts_language_files(repo.path(), "sql: 4");

    assert_check_fails_with_stderr(
        &[
            (
                "codeint.json",
                &dialects_config(&[("oracle", &["mssql/**"])], &[]),
            ),
            ("mssql/q.sql", "SELECT 1;\n"),
        ],
        "mssql",
    );
}

fn assert_check_fails_with_stderr(files: &[(&str, &str)], expected_substring: &str) {
    let repo = init_git_repo(files);
    let (_, stderr) = run_codeint_text(repo.path(), &["check"], 2);
    assert!(stderr.contains(expected_substring), "stderr: {stderr}");
}

fn assert_path_hazards<'a>(
    report: &'a Value,
    path: &str,
    expected: &[(u64, &str)],
) -> Vec<(u64, &'a str)> {
    let mut hits = Vec::new();
    for finding in prod_hazard_findings(report) {
        if finding["path"].as_str() == Some(path) {
            hits.push((
                finding["line"].as_u64().expect("line"),
                finding["rule"].as_str().expect("rule"),
            ));
        }
    }
    for entry in expected {
        assert!(
            hits.contains(entry),
            "expected {entry:?} in query_hits: {hits:?}"
        );
    }
    hits
}

#[test]
fn mssql_hazards_dbo_cross_file_schema_and_generated_source_sets_end_to_end() {
    let config = dialects_config(&[("mssql", &["mssql/**"])], &[]);
    let repo = init_git_repo(&[
        ("codeint.json", config.as_str()),
        (
            "mssql/migrations/001_init.sql",
            concat!(
                "CREATE TABLE [dbo].[Customers] (\n",
                "    [Id] INT PRIMARY KEY,\n",
                "    [Email] [nvarchar](255) NOT NULL\n",
                ")\n",
                "GO\n",
                "CREATE TABLE [dbo].[Orders] (\n",
                "    [Id] INT PRIMARY KEY,\n",
                "    [CustomerId] INT NOT NULL,\n",
                "    [Status] NVARCHAR(32) NOT NULL,\n",
                "    [Notes] NVARCHAR(200)\n",
                ")\n",
            ),
        ),
        (
            "mssql/migrations/002_index.sql",
            concat!(
                "CREATE INDEX [IX_Orders_Status] ON orders ([status])\n",
                "ALTER TABLE DBO.orders ADD [Code] NVARCHAR(16)\n",
            ),
        ),
        (
            "mssql/exports/ssms_dump.sql",
            concat!(
                "USE [AppDb]\n",
                "GO\n",
                "/****** Object:  Table [dbo].[Audit]    Script Date: 2026-01-15 10:00:00 ******/\n",
                "CREATE TABLE [dbo].[Audit] ([Id] INT PRIMARY KEY)\n",
            ),
        ),
        (
            "mssql/migrations/ef_idempotent.sql",
            concat!(
                "IF OBJECT_ID(N'[__EFMigrationsHistory]') IS NULL\n",
                "BEGIN\n",
                "    CREATE TABLE [__EFMigrationsHistory] ([MigrationId] nvarchar(150) NOT NULL);\n",
                "END;\n",
                "GO\n",
            ),
        ),
        (
            "mssql/queries.sql",
            concat!(
                "SELECT TOP 10 [Id] FROM orders\n",
                "SELECT [Id] FROM [dbo].[Orders] ORDER BY [Id] OFFSET 2000 ROWS FETCH NEXT 10 ROWS ONLY\n",
                "SELECT TOP 5 [Id] FROM orders ORDER BY NEWID()\n",
                "EXEC sp_executesql @sql\n",
                "SELECT [MissingCol] FROM orders WHERE [Id] = 1\n",
                "SELECT [Id] FROM dbo.orders WHERE [Status] = 42\n",
                "SELECT [Id] FROM orders WHERE [Notes] = N'urgent'\n",
                "SELECT [Id] FROM [dbo].[Orders] WHERE [Id] = 1 ORDER BY [Notes]\n",
                "SELECT [c].[Id], [o].[Id] FROM customers AS [c] JOIN [dbo].[Orders] AS [o] ON [o].[CustomerId] = [c].[Id]\n",
                "SELECT [Id], [Code] FROM orders WHERE [Status] = N'open' AND [Id] = @OrderId\n",
            ),
        ),
    ]);

    let report = check_json(repo.path());
    assert_eq!(report["source_sets"]["production"]["files"], 3, "{report}");
    assert_eq!(report["source_sets"]["generated"]["files"], 2, "{report}");

    let expected_hits = [
        (2, "large-offset"),
        (3, "order-by-random"),
        (4, "sql-built-at-run-time"),
        (5, "unknown-column"),
        (6, "text-compared-to-number"),
        (7, "filter-on-unindexed-column"),
        (8, "order-by-unindexed-column"),
        (9, "join-on-unindexed-column"),
    ];
    let query_hits = assert_path_hazards(&report, "mssql/queries.sql", &expected_hits);

    assert!(
        !query_hits
            .iter()
            .any(|&(line, rule)| line == 1 && rule == "select-without-filter-or-limit"),
        "SELECT TOP 10 must not trigger select-without-filter-or-limit: {query_hits:?}"
    );
    assert!(
        !query_hits
            .iter()
            .any(|&(line, rule)| line == 2 && rule == "select-without-filter-or-limit"),
        "OFFSET ... FETCH NEXT must not trigger select-without-filter-or-limit: {query_hits:?}"
    );
    assert!(
        !query_hits.iter().any(|&(line, _)| line == 10),
        "valid indexed dbo query with @OrderId must stay clean: {query_hits:?}"
    );
}

#[test]
fn mssql_check_renders_json_toon_markdown_and_text_formats() {
    let config = dialects_config(&[("mssql", &["mssql/**"])], &[]);
    let repo = init_git_repo(&[
        ("codeint.json", config.as_str()),
        (
            "mssql/schema.sql",
            "CREATE TABLE [dbo].[Orders] ([Id] INT PRIMARY KEY, [Status] NVARCHAR(32))\n",
        ),
        (
            "mssql/queries.sql",
            concat!(
                "CREATE OR ALTER PROCEDURE [dbo].[FindOrders] (@Id INT)\n",
                "AS\n",
                "BEGIN\n",
                "    SELECT * FROM [dbo].[Orders] WHERE [Id] = @Id AND [Status] = 42;\n",
                "END\n",
            ),
        ),
    ]);

    let json_report = check_json(repo.path());
    assert_eq!(json_report["files"], 2, "{json_report}");
    assert_eq!(
        scope_summaries(&json_report)[0]["fields"]["dialect"],
        "mssql"
    );
    assert_eq!(scope_summaries(&json_report)[0]["fields"]["tables"], "1");
    assert_path_hazards(
        &json_report,
        "mssql/queries.sql",
        &[(4, "select-star"), (4, "text-compared-to-number")],
    );

    assert_format_contains(
        repo.path(),
        "toon",
        &[
            "scope_summaries",
            "mssql",
            "select-star",
            "text-compared-to-number",
        ],
    );
    assert_format_contains(
        repo.path(),
        "markdown",
        &[
            "## Scope summaries",
            "mssql",
            "select-star",
            "text-compared-to-number",
        ],
    );
    assert_format_contains(
        repo.path(),
        "text",
        &["PASS", "select-star", "text-compared-to-number"],
    );
}

#[test]
fn mssql_guarded_login_reports_plain_text_password_end_to_end() {
    let guarded_login = "IF NOT EXISTS (
  SELECT 1 FROM sys.server_principals WHERE name = 'probe_login'
)
CREATE LOGIN [probe_login]
WITH PASSWORD = 'example-only-not-a-real-secret';
";
    let config = dialects_config(&[("mssql", &["db/**"])], &[]);
    let repo = init_git_repo(&[
        ("codeint.json", config.as_str()),
        ("db/guard_login.sql", guarded_login),
    ]);
    let report = check_json(repo.path());
    assert!(report.get("file_diagnostics").is_none(), "{report}");
    let secrets: Vec<(&str, u64)> = prod_hazard_findings(&report)
        .iter()
        .filter(|finding| finding["rule"] == "plain-text-secret")
        .map(|finding| {
            (
                finding["path"].as_str().expect("path"),
                finding["line"].as_u64().expect("line"),
            )
        })
        .collect();
    assert_eq!(secrets, [("db/guard_login.sql", 5)], "{report}");
}

fn union_all_seed_sql(first_row: &str, row: impl Fn(usize) -> String) -> String {
    let mut sql = format!("INSERT INTO dbo.labels (id, label)\n{first_row}\n");
    for index in 1..50 {
        sql.push_str(&format!("UNION ALL {}\n", row(index)));
    }
    sql.push_str(";\n");
    sql
}

#[test]
fn mssql_aliased_literal_seed_rows_measure_like_values() {
    let values = format!(
        "INSERT INTO dbo.labels (id, label) VALUES\n{};\n",
        (0..50)
            .map(|index| format!("({index}, 'label{index}')"))
            .collect::<Vec<_>>()
            .join(",\n")
    );
    let plain_row = |index| format!("SELECT {index}, 'label{index}'");
    let seeds = [
        ("mssql/values.sql", values),
        (
            "mssql/plain.sql",
            union_all_seed_sql("SELECT 0, 'label0'", plain_row),
        ),
        (
            "mssql/as_alias.sql",
            union_all_seed_sql("SELECT 0 AS id, 'label0' AS label", plain_row),
        ),
        (
            "mssql/bare_alias.sql",
            union_all_seed_sql("SELECT 0 id, N'label0' [label]", plain_row),
        ),
        (
            "mssql/every_row_aliased.sql",
            union_all_seed_sql("SELECT 0 AS id, 'label0' AS \"label\"", |index| {
                format!("SELECT {index} AS id, 'label{index}' label")
            }),
        ),
    ];
    let config = dialects_config(&[("mssql", &["mssql/**"])], &[]);
    let measure = |path: &str, sql: &str| {
        let repo = init_git_repo(&[("codeint.json", config.as_str()), (path, sql)]);
        let report = check_json(repo.path());
        let production = &report["source_sets"]["production"];
        (
            report["file_diagnostics"].clone(),
            production["erosion"]["findings"].clone(),
            production["cognitive_complexity"]["total_cognitive_complexity"].clone(),
        )
    };
    let (values_path, values_sql) = &seeds[0];
    let values_outcome = measure(values_path, values_sql);
    assert_eq!(
        (&values_outcome.0, &values_outcome.1),
        (&Value::Null, &json!([]))
    );
    for (path, sql) in &seeds[1..] {
        assert_eq!(measure(path, sql), values_outcome, "{path}");
    }
}

fn go_separator_outcome(separator: &str) -> (Value, Vec<(u64, String)>) {
    let source = format!(
        "CREATE OR ALTER PROCEDURE dbo.ReportOrders AS\nBEGIN\n  SELECT * FROM dbo.orders;\nEND\n{separator}\nSELECT * FROM dbo.accounts;\n"
    );
    let config = dialects_config(&[("mssql", &["mssql/**"])], &[]);
    let repo = init_git_repo(&[
        ("codeint.json", config.as_str()),
        ("mssql/report.sql", source.as_str()),
    ]);
    let report = check_json(repo.path());
    let mut hazards: Vec<(u64, String)> = prod_hazard_findings(&report)
        .iter()
        .map(|finding| {
            (
                finding["line"].as_u64().expect("line"),
                finding["rule"].as_str().expect("rule").to_owned(),
            )
        })
        .collect();
    hazards.sort_unstable();
    (report["file_diagnostics"].clone(), hazards)
}

#[test]
fn mssql_go_line_with_comments_separates_batches_like_plain_go() {
    let plain = go_separator_outcome("GO");
    let (plain_diagnostics, plain_hazards) = &plain;
    assert_eq!(
        plain_diagnostics,
        &Value::Null,
        "plain GO must not reject a statement"
    );
    let two_selects_with_two_hazards_each = 4;
    assert_eq!(
        plain_hazards.len(),
        two_selects_with_two_hazards_each,
        "{plain:?}"
    );
    for separator in [
        "GO -- next batch",
        "GO /* next batch */",
        "/* before */ GO",
        "go/* tight */",
        "GO 1 /* once */ -- and a line comment",
    ] {
        assert_eq!(go_separator_outcome(separator), plain, "{separator}");
    }
    let go_line = 5;
    let shifted = (
        Value::Null,
        plain_hazards
            .iter()
            .map(|(line, rule)| {
                let shifted_line = if *line > go_line { line + 1 } else { *line };
                (shifted_line, rule.clone())
            })
            .collect::<Vec<_>>(),
    );
    for separator in [
        "/* opens before\n   closes */ GO",
        "GO /* opens after\n   still a comment */",
    ] {
        assert_eq!(go_separator_outcome(separator), shifted, "{separator}");
    }
}

#[test]
fn mssql_trigger_bodies_report_hazards_and_never_change_sql_schema_end_to_end() {
    let config = dialects_config(&[("mssql", &["mssql/**"])], &[]);
    let repo = init_git_repo(&[
        ("codeint.json", config.as_str()),
        (
            "mssql/01_schema.sql",
            "CREATE TABLE dbo.orders (id INT PRIMARY KEY, name VARCHAR(100));\n",
        ),
        (
            "mssql/02_create_trigger.sql",
            concat!(
                "CREATE TRIGGER dbo.t_create ON dbo.x AFTER INSERT AS\n",
                "BEGIN\n",
                "  DROP TABLE dbo.orders;\n",
                "END\n",
            ),
        ),
        (
            "mssql/03_alter_trigger.sql",
            concat!(
                "ALTER TRIGGER dbo.t_alter ON dbo.x AFTER INSERT AS\n",
                "BEGIN\n",
                "  DROP TABLE dbo.orders;\n",
                "END\n",
            ),
        ),
        (
            "mssql/04_create_or_alter_trigger.sql",
            concat!(
                "CREATE OR ALTER TRIGGER dbo.t_upsert ON dbo.x AFTER INSERT AS\n",
                "BEGIN\n",
                "  DROP TABLE dbo.orders;\n",
                "END\n",
            ),
        ),
        (
            "mssql/05_query.sql",
            "SELECT missing FROM dbo.orders WHERE id = 1;\n",
        ),
    ]);

    let report = check_json(repo.path());
    assert!(report.get("file_diagnostics").is_none(), "{report}");
    assert_eq!(scope_summaries(&report)[0]["fields"]["tables"], "1");
    assert_path_hazards(&report, "mssql/02_create_trigger.sql", &[(3, "drop")]);
    assert_path_hazards(&report, "mssql/03_alter_trigger.sql", &[(3, "drop")]);
    assert_path_hazards(
        &report,
        "mssql/04_create_or_alter_trigger.sql",
        &[(3, "drop")],
    );
    assert_path_hazards(&report, "mssql/05_query.sql", &[(1, "unknown-column")]);
}
