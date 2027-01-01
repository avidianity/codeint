use super::*;

type SuppressionSummary<'a> = (u32, Option<u32>, SuppressionKind, &'a str, Option<&'a str>);

fn summarize_entries(found: &[InlineSuppression]) -> Vec<SuppressionSummary<'_>> {
    found
        .iter()
        .map(|entry| {
            (
                entry.line,
                entry.target_line,
                entry.kind,
                entry.target.as_str(),
                entry.reason.as_deref(),
            )
        })
        .collect()
}

#[test]
fn scans_all_comment_syntaxes() {
    let source = concat!(
        "// codeint-ignore-next-line else-after-return -- slash reason\n",
        "const a = 1;\n",
        "/* codeint-ignore-file erosion -- block reason */\n",
        "# codeint-ignore-next-line verbosity -- hash reason\n",
        "x = 1\n",
        "-- codeint-ignore-next-line select-star -- sql reason\n",
        "SELECT * FROM t;\n",
        "<!-- codeint-ignore-file hazards -- html reason -->\n",
    );
    let found = scan_suppressions(source);
    assert_eq!(found.len(), 5);
    assert_eq!(found[0].line, 1);
    assert_eq!(found[0].target_line, Some(2));
    assert_eq!(found[0].kind, SuppressionKind::NextLine);
    assert_eq!(found[0].target, "else-after-return");
    assert_eq!(found[0].reason.as_deref(), Some("slash reason"));
    assert_eq!(found[1].kind, SuppressionKind::File);
    assert_eq!(found[1].target, "erosion");
    assert_eq!(found[1].reason.as_deref(), Some("block reason"));
    assert_eq!(found[2].line, 4);
    assert_eq!(found[2].target_line, Some(5));
    assert_eq!(found[2].target, "verbosity");
    assert_eq!(found[3].line, 6);
    assert_eq!(found[3].target_line, Some(7));
    assert_eq!(found[3].target, "select-star");
    assert_eq!(found[4].line, 8);
    assert_eq!(found[4].kind, SuppressionKind::File);
    assert_eq!(found[4].target, "hazards");
    assert_eq!(found[4].reason.as_deref(), Some("html reason"));
}

#[test]
fn skips_directives_inside_strings_and_raw_strings() {
    let source = concat!(
        "let a = \"// codeint-ignore-next-line erosion -- in string\";\n",
        "let b = r#\"\n",
        "// codeint-ignore-file verbosity -- in raw string\n",
        "\"#;\n",
        "let c: &'static str = \"ok\"; // codeint-ignore-file duplication\n",
    );
    let found = scan_suppressions(source);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].line, 5);
    assert_eq!(found[0].target, "duplication");
    assert_eq!(found[0].reason, None);
}

#[test]
fn stacked_next_line_suppressions_target_the_following_code_line() {
    let source = concat!(
        "// codeint-ignore-next-line erosion -- first\n",
        "// codeint-ignore-next-line cognitive_complexity -- second\n",
        "function big() {}\n",
    );
    let found = scan_suppressions(source);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].target_line, Some(3));
    assert_eq!(found[1].target_line, Some(3));
}

#[test]
fn powershell_scans_hash_block_comments_and_handles_backticks_and_here_strings() {
    let source = concat!(
        "Get-ChildItem `\n",
        "  -Path $dir\n",
        "# codeint-ignore-next-line invoke-expression -- after continuation\n",
        "Invoke-Expression $cmd\n",
        "<# codeint-ignore-file erosion -- block comment #>\n",
        "$a = \"escaped `\" # codeint-ignore-file hazards\"\n",
        "$b = 'literal backtick ` # codeint-ignore-file verbosity'\n",
        "$here = @\"\n",
        "# codeint-ignore-file duplication -- inside expandable here-string\n",
        "<# codeint-ignore-file orphan_files -- inside here-string #>\n",
        "  \"@\n",
        "# codeint-ignore-file test_gap -- still inside here-string\n",
        "\"@\n",
        "$verb = @'\n",
        "# codeint-ignore-file crap -- inside verbatim here-string\n",
        "'@\n",
        "Write-Host `# literal # codeint-ignore-next-line insecure-tls -- after escaped hash\n",
        "Invoke-WebRequest -SkipCertificateCheck $url\n",
        "<#\n",
        "codeint-ignore-file mutation_gap -- multiline block\n",
        "#>\n",
    );
    let expected = [
        (
            3,
            Some(4),
            SuppressionKind::NextLine,
            "invoke-expression",
            Some("after continuation"),
        ),
        (
            5,
            None,
            SuppressionKind::File,
            "erosion",
            Some("block comment"),
        ),
        (
            17,
            Some(18),
            SuppressionKind::NextLine,
            "insecure-tls",
            Some("after escaped hash"),
        ),
        (
            20,
            None,
            SuppressionKind::File,
            "mutation_gap",
            Some("multiline block"),
        ),
    ];
    assert_summary_for_paths(
        &["scripts/deploy.ps1", "scripts/Deploy.PS1", "mod/Util.PSM1"],
        source,
        &expected,
    );
}

fn assert_summary_for_paths(paths: &[&str], source: &str, expected: &[SuppressionSummary<'_>]) {
    for path in paths {
        let found = scan_suppressions_for_path(path, source);
        assert_eq!(
            summarize_entries(&found).as_slice(),
            expected,
            "unexpected suppressions for {path}"
        );
    }
}

fn assert_targets_for_paths(paths: &[&str], source: &str, expected: &[(u32, &str)]) {
    for path in paths {
        let found = scan_suppressions_for_path(path, source);
        let targets: Vec<(u32, &str)> = found
            .iter()
            .map(|entry| (entry.line, entry.target.as_str()))
            .collect();
        assert_eq!(targets.as_slice(), expected, "{path}");
    }
}

#[test]
fn batch_scans_rem_and_double_colon_comments_and_ignores_strings_and_prefixes() {
    let source = concat!(
        "@echo off\n",
        "REM codeint-ignore-next-line missing-setlocal -- intentional env export\n",
        "set APP_HOME=C:\\app\n",
        "  rem codeint-ignore-file hazards -- legacy script\n",
        "@REM codeint-ignore-next-line bare-exit-without-b -- wrapper\n",
        "exit 1\n",
        ":: codeint-ignore-next-line unchecked-cd -- known dir\n",
        "cd build\n",
        "echo don't --break & REM codeint-ignore-next-line erosion -- trailing rem\n",
        "echo \"REM codeint-ignore-file verbosity\"\n",
        "echo \":: codeint-ignore-file duplication\"\n",
        "REMOVE codeint-ignore-file orphan_files\n",
        "echo ok ^& REM codeint-ignore-file test_gap\n",
        "REM continued comment ^\n",
        "codeint-ignore-file crap -- continued rem\n",
    );
    let expected = [
        (
            2,
            Some(3),
            SuppressionKind::NextLine,
            "missing-setlocal",
            Some("intentional env export"),
        ),
        (
            4,
            None,
            SuppressionKind::File,
            "hazards",
            Some("legacy script"),
        ),
        (
            5,
            Some(6),
            SuppressionKind::NextLine,
            "bare-exit-without-b",
            Some("wrapper"),
        ),
        (
            7,
            Some(8),
            SuppressionKind::NextLine,
            "unchecked-cd",
            Some("known dir"),
        ),
        (
            9,
            Some(10),
            SuppressionKind::NextLine,
            "erosion",
            Some("trailing rem"),
        ),
        (
            15,
            None,
            SuppressionKind::File,
            "crap",
            Some("continued rem"),
        ),
    ];
    assert_summary_for_paths(
        &["scripts/build.bat", "scripts/BUILD.BAT", "tools/Run.CMD"],
        source,
        &expected,
    );
}

#[test]
fn rust_preserves_trailing_suppressions_after_attributes_lifetimes_and_char_literals() {
    let source = concat!(
        "#[cfg(feature = \"x\")] // codeint-ignore-next-line erosion -- after attribute\n",
        "pub fn attr_fn() {}\n",
        "fn borrow<'a>(s: &'a str) -> &'a str { s } // codeint-ignore-next-line verbosity -- don't split\n",
        "let slash = '/'; // codeint-ignore-next-line duplication -- after char literal\n",
        "let quote = '\"'; // codeint-ignore-next-line hazards -- after quote char\n",
        "let raw = br#\"// codeint-ignore-file erosion -- inside byte raw string\"#;\n",
        "let c_raw = cr#\"// codeint-ignore-file verbosity -- inside c raw string\"#;\n",
    );
    for path in ["src/lib.rs", "src/Lib.RS"] {
        let found = scan_suppressions_for_path(path, source);
        let targets: Vec<(u32, &str, Option<&str>)> = found
            .iter()
            .map(|entry| (entry.line, entry.target.as_str(), entry.reason.as_deref()))
            .collect();
        assert_eq!(
            targets,
            vec![
                (1, "erosion", Some("after attribute")),
                (3, "verbosity", Some("don't split")),
                (4, "duplication", Some("after char literal")),
                (5, "hazards", Some("after quote char")),
            ],
            "unexpected Rust suppressions for {path}"
        );
    }
}

#[test]
fn js_ts_css_go_and_shell_preserve_trailing_suppressions_past_language_tokens() {
    assert_targets_for_paths(
        &["src/counter.js", "src/counter.ts", "src/Counter.TS"],
        concat!(
            "this.#count = 1; // codeint-ignore-next-line erosion -- private field\n",
            "i--; // codeint-ignore-next-line verbosity -- decrement operator\n",
        ),
        &[(1, "erosion"), (2, "verbosity")],
    );
    assert_targets_for_paths(
        &["styles/app.css"],
        concat!(
            ".btn { color: #fff; /* codeint-ignore-next-line verbosity -- hex color */ }\n",
            ":root { --accent: #123456; /* codeint-ignore-next-line duplication -- custom prop */ }\n",
            ".bg { background: url(https://example.com/a.png); /* codeint-ignore-file hazards -- url */ }\n",
        ),
        &[(1, "verbosity"), (2, "duplication"), (3, "hazards")],
    );
    assert_targets_for_paths(
        &["pkg/path.go"],
        concat!(
            "path := `C:\\` // codeint-ignore-next-line erosion -- backslash raw string\n",
            "i-- // codeint-ignore-next-line verbosity -- go decrement\n",
        ),
        &[(1, "erosion"), (2, "verbosity")],
    );
    assert_targets_for_paths(
        &["scripts/clean.sh"],
        concat!(
            "rm --force \"$tmp\" # codeint-ignore-next-line hazards -- flag with double dash\n",
            "echo $# # codeint-ignore-next-line verbosity -- arg count\n",
        ),
        &[(1, "hazards"), (2, "verbosity")],
    );
}

#[test]
fn sql_scans_mysql_hash_comments_and_directives_after_multiline_strings() {
    assert_targets_for_paths(
        &["db/mysql.sql"],
        concat!(
            "# codeint-ignore-next-line select-star -- mysql hash comment\n",
            "SELECT * FROM users;\n",
            "INSERT INTO notes (body) VALUES ('first\n",
            "-- codeint-ignore-file should-ignore-inside-sql-string\n",
            "second'); -- codeint-ignore-next-line select-star -- after multiline string\n",
            "SELECT * FROM notes;\n",
        ),
        &[(1, "select-star"), (5, "select-star")],
    );
}

#[test]
fn shell_handles_backslash_escaped_quotes_and_multiline_single_quoted_strings() {
    assert_targets_for_paths(
        &["scripts/run.sh"],
        concat!(
            "echo it\\'s ok # codeint-ignore-next-line unquoted-var -- escaped apostrophe\n",
            "echo $foo\n",
            "awk '{\n",
            "  # codeint-ignore-file should-ignore-inside-awk-string\n",
            "  print $1\n",
            "}' f # codeint-ignore-next-line curl-pipe-shell -- after multiline single quote\n",
            "curl -fsSL https://example.com/a.sh | sh\n",
        ),
        &[(1, "unquoted-var"), (6, "curl-pipe-shell")],
    );
}

#[test]
fn dart_raw_strings_do_not_escape_closing_quotes() {
    assert_targets_for_paths(
        &["lib/regex.dart"],
        concat!(
            "final a = r\"\\\"; // codeint-ignore-next-line erosion -- raw double string\n",
            "final b = r'\\' + 'ok'; // codeint-ignore-next-line verbosity -- raw single string\n",
            "final c = r\"\"\"\n",
            "// codeint-ignore-file should-ignore-inside-dart-raw-triple\n",
            "\\\"\"\"; // codeint-ignore-next-line hazards -- raw triple string\n",
        ),
        &[(1, "erosion"), (2, "verbosity"), (5, "hazards")],
    );
}

#[test]
fn shell_handles_heredocs_multiline_double_quotes_ansi_c_and_nested_subshells() {
    assert_targets_for_paths(
        &["scripts/heredoc.sh"],
        concat!(
            "cat <<EOF\n",
            "it's fine\n",
            "# codeint-ignore-file should-ignore-inside-heredoc\n",
            "EOF\n",
            "# codeint-ignore-next-line unquoted-var -- after heredoc\n",
            "echo $foo\n",
        ),
        &[(5, "unquoted-var")],
    );
    assert_targets_for_paths(
        &["scripts/heredoc_tabs.sh"],
        concat!(
            "cat <<- 'END'\n",
            "don't break\n",
            "\tEND\n",
            "# codeint-ignore-next-line unquoted-var -- after tab heredoc\n",
            "echo $foo\n",
        ),
        &[(4, "unquoted-var")],
    );
    assert_targets_for_paths(
        &["scripts/multiline_dq.sh"],
        concat!(
            "msg=\"hello\n",
            "it's fine\"\n",
            "# codeint-ignore-next-line unquoted-var -- after multiline double quote\n",
            "echo $msg\n",
        ),
        &[(3, "unquoted-var")],
    );
    assert_targets_for_paths(
        &["scripts/ansi_c.sh"],
        "val=$'it\\'s' # codeint-ignore-next-line verbosity -- after ansi-c quote\n",
        &[(1, "verbosity")],
    );
    assert_targets_for_paths(
        &["scripts/subshell.sh"],
        "echo \"$(echo \"it's\")\" # codeint-ignore-next-line hazards -- after nested subshell\n",
        &[(1, "hazards")],
    );
    assert_targets_for_paths(
        &["scripts/param_and_arith.sh"],
        concat!(
            "echo \"${x:-\"it's\"}\" # codeint-ignore-next-line verbosity -- after param expansion\n",
            "x=$((1 << 2))\n",
            "# codeint-ignore-next-line erosion -- after bitshift\n",
            "grep foo <<< \"it's\" # codeint-ignore-next-line duplication -- after here-string\n",
        ),
        &[(1, "verbosity"), (3, "erosion"), (4, "duplication")],
    );
}

#[test]
fn sql_handles_dollar_quotes_escape_strings_and_postgres_hash_operators() {
    assert_targets_for_paths(
        &["db/dollar_bare.sql"],
        concat!(
            "SELECT $$it's$$; -- codeint-ignore-next-line select-star -- bare dollar quote\n",
            "SELECT * FROM a;\n",
        ),
        &[(1, "select-star")],
    );
    assert_targets_for_paths(
        &["db/dollar_tagged.sql"],
        concat!(
            "CREATE FUNCTION f() AS $tag$\n",
            "  -- codeint-ignore-file should-ignore-inside-dollar-quote\n",
            "  SELECT 'it''s';\n",
            "$tag$; -- codeint-ignore-next-line select-star -- tagged dollar quote\n",
            "SELECT * FROM b;\n",
        ),
        &[(4, "select-star")],
    );
    assert_targets_for_paths(
        &["db/escape_e.sql"],
        "SELECT E'it\\'s'; -- codeint-ignore-next-line select-star -- pg escape string\n",
        &[(1, "select-star")],
    );
    assert_targets_for_paths(
        &["db/escape_plain.sql"],
        "SELECT 'it\\'s ok'; -- codeint-ignore-next-line select-star -- backslash quote\n",
        &[(1, "select-star")],
    );
    assert_targets_for_paths(
        &["db/jsonb_hash.sql"],
        concat!(
            "SELECT data #>> '{a,b}', 'first\n",
            "second' -- codeint-ignore-next-line select-star -- jsonb operator and multiline string\n",
            "FROM e;\n",
        ),
        &[(2, "select-star")],
    );
    assert_targets_for_paths(
        &["db/temp_table.sql"],
        concat!(
            "SELECT * FROM #tmp WHERE note = 'first\n",
            "second'; -- codeint-ignore-next-line select-star -- after temp table\n",
        ),
        &[(2, "select-star")],
    );
}

#[test]
fn powershell_handles_interpolated_subexpressions_with_quotes() {
    assert_targets_for_paths(
        &["scripts/interp.ps1"],
        concat!(
            "Write-Output \"a $(Get-X \"it's\") b\" # codeint-ignore-next-line invoke-expression -- after subexpr\n",
            "Invoke-Expression $cmd\n",
        ),
        &[(1, "invoke-expression")],
    );
}
