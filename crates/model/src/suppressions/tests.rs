use super::*;

type SuppressionSummary<'a> = (u32, Option<u32>, SuppressionKind, &'a str, Option<&'a str>);

fn next_line_entry<'a>(
    line: u32,
    target_line: u32,
    target: &'a str,
    reason: &'a str,
) -> SuppressionSummary<'a> {
    (
        line,
        Some(target_line),
        SuppressionKind::NextLine,
        target,
        Some(reason),
    )
}

fn file_entry<'a>(line: u32, target: &'a str, reason: &'a str) -> SuppressionSummary<'a> {
    (line, None, SuppressionKind::File, target, Some(reason))
}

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

type PathTargetCase<'a> = (&'a [&'a str], &'a str, &'a [(u32, &'a str)]);

fn assert_path_target_cases(cases: &[PathTargetCase<'_>]) {
    for (paths, source, expected) in cases {
        assert_targets_for_paths(paths, source, expected);
    }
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
    assert_eq!(
        summarize_entries(&found),
        vec![
            next_line_entry(1, 2, "else-after-return", "slash reason"),
            file_entry(3, "erosion", "block reason"),
            next_line_entry(4, 5, "verbosity", "hash reason"),
            next_line_entry(6, 7, "select-star", "sql reason"),
            file_entry(8, "hazards", "html reason"),
        ]
    );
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
    let source = r#"Get-ChildItem `
  -Path $dir
# codeint-ignore-next-line invoke-expression -- after continuation
Invoke-Expression $cmd
<# codeint-ignore-file erosion -- block comment #>
$a = "escaped `" # codeint-ignore-file hazards"
$b = 'literal backtick ` # codeint-ignore-file verbosity'
$here = @"
# codeint-ignore-file duplication -- inside expandable here-string
<# codeint-ignore-file orphan_files -- inside here-string #>
  "@
# codeint-ignore-file test_gap -- still inside here-string
"@
$verb = @'
# codeint-ignore-file crap -- inside verbatim here-string
'@
Write-Host `# literal # codeint-ignore-next-line insecure-tls -- after escaped hash
Invoke-WebRequest -SkipCertificateCheck $url
<#
codeint-ignore-file mutation_gap -- multiline block
#>
"#;
    assert_summary_for_paths(
        &["scripts/deploy.ps1", "scripts/Deploy.PS1", "mod/Util.PSM1"],
        source,
        &[
            next_line_entry(3, 4, "invoke-expression", "after continuation"),
            file_entry(5, "erosion", "block comment"),
            next_line_entry(17, 18, "insecure-tls", "after escaped hash"),
            file_entry(20, "mutation_gap", "multiline block"),
        ],
    );
}

#[test]
fn batch_scans_rem_and_double_colon_comments_and_ignores_strings_and_prefixes() {
    let source = r#"@echo off
REM codeint-ignore-next-line missing-setlocal -- intentional env export
set APP_HOME=C:\app
  rem codeint-ignore-file hazards -- legacy script
@REM codeint-ignore-next-line bare-exit-without-b -- wrapper
exit 1
:: codeint-ignore-next-line unchecked-cd -- known dir
cd build
echo don't --break & REM codeint-ignore-next-line erosion -- trailing rem
echo "REM codeint-ignore-file verbosity"
echo ":: codeint-ignore-file duplication"
REMOVE codeint-ignore-file orphan_files
echo ok ^& REM codeint-ignore-file test_gap
REM continued comment ^
codeint-ignore-file crap -- continued rem
"#;
    assert_summary_for_paths(
        &["scripts/build.bat", "scripts/BUILD.BAT", "tools/Run.CMD"],
        source,
        &[
            next_line_entry(2, 3, "missing-setlocal", "intentional env export"),
            file_entry(4, "hazards", "legacy script"),
            next_line_entry(5, 6, "bare-exit-without-b", "wrapper"),
            next_line_entry(7, 8, "unchecked-cd", "known dir"),
            next_line_entry(9, 10, "erosion", "trailing rem"),
            file_entry(15, "crap", "continued rem"),
        ],
    );
}

#[test]
fn rust_preserves_trailing_suppressions_after_attributes_lifetimes_and_char_literals() {
    let source = r##"#[cfg(feature = "x")] // codeint-ignore-next-line erosion -- after attribute
pub fn attr_fn() {}
fn borrow<'a>(s: &'a str) -> &'a str { s } // codeint-ignore-next-line verbosity -- don't split
let slash = '/'; // codeint-ignore-next-line duplication -- after char literal
let quote = '"'; // codeint-ignore-next-line hazards -- after quote char
let raw = br#"// codeint-ignore-file erosion -- inside byte raw string"#;
let c_raw = cr#"// codeint-ignore-file verbosity -- inside c raw string"#;
/* outer /* inner */
codeint-ignore-file crap -- inside nested block
*/
"##;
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
                (9, "crap", Some("inside nested block")),
            ],
            "unexpected Rust suppressions for {path}"
        );
    }
}

#[test]
fn js_ts_css_go_and_shell_preserve_trailing_suppressions_past_language_tokens() {
    assert_path_target_cases(&[
        (
            &["src/counter.js", "src/counter.ts", "src/Counter.TS"],
            concat!(
                "this.#count = 1; // codeint-ignore-next-line erosion -- private field\n",
                "i--; // codeint-ignore-next-line verbosity -- decrement operator\n",
                "const tpl = `\n",
                "// codeint-ignore-file should-ignore-inside-template\n",
                "`; // codeint-ignore-next-line duplication -- after template\n",
            ),
            &[(1, "erosion"), (2, "verbosity"), (5, "duplication")],
        ),
        (
            &["styles/app.css"],
            concat!(
                ".btn { color: #fff; /* codeint-ignore-next-line verbosity -- hex color */ }\n",
                ":root { --accent: #123456; /* codeint-ignore-next-line duplication -- custom prop */ }\n",
                ".bg { background: url(https://example.com/a.png); /* codeint-ignore-file hazards -- url */ }\n",
            ),
            &[(1, "verbosity"), (2, "duplication"), (3, "hazards")],
        ),
        (
            &["pkg/path.go"],
            concat!(
                "path := `C:\\` // codeint-ignore-next-line erosion -- backslash raw string\n",
                "i-- // codeint-ignore-next-line verbosity -- go decrement\n",
            ),
            &[(1, "erosion"), (2, "verbosity")],
        ),
        (
            &["scripts/clean.sh"],
            concat!(
                "rm --force \"$tmp\" # codeint-ignore-next-line hazards -- flag with double dash\n",
                "echo $# # codeint-ignore-next-line verbosity -- arg count\n",
            ),
            &[(1, "hazards"), (2, "verbosity")],
        ),
    ]);
}

#[test]
fn sql_scans_mysql_hash_comments_and_directives_after_multiline_strings() {
    assert_targets_for_paths(
        &["db/mysql.sql"],
        concat!(
            "# codeint-ignore-next-line select-star -- mysql hash comment\n",
            "SELECT * FROM users;\n",
            "SELECT '-- codeint-ignore-file should-ignore-inside-single-line-sql-string';\n",
            "INSERT INTO notes (body) VALUES ('first\n",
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
            "echo '# codeint-ignore-file should-ignore-inside-single-line-shell-string'\n",
            "awk '{\n",
            "  print $1\n",
            "}' f # codeint-ignore-next-line curl-pipe-shell -- after multiline single quote\n",
            "curl -fsSL https://example.com/a.sh | sh\n",
        ),
        &[(1, "unquoted-var"), (6, "curl-pipe-shell")],
    );
}

#[test]
fn dart_csharp_python_and_php_handle_raw_verbatim_triple_and_attribute_syntaxes() {
    assert_path_target_cases(&[
        (
            &["lib/regex.dart"],
            concat!(
                "final a = r\"\\\"; // codeint-ignore-next-line erosion -- raw double string\n",
                "final b = r'\\' + 'ok'; // codeint-ignore-next-line verbosity -- raw single string\n",
                "final c = r\"\"\"\n",
                "// codeint-ignore-file should-ignore-inside-dart-raw-triple\n",
                "\\\"\"\"; // codeint-ignore-next-line hazards -- raw triple string\n",
            ),
            &[(1, "erosion"), (2, "verbosity"), (5, "hazards")],
        ),
        (
            &["src/Paths.cs"],
            concat!(
                "var a = @\"C:\\\"; // codeint-ignore-next-line erosion -- verbatim backslash\n",
                "var b = @\"\"\" // codeint-ignore-file fake\";\n",
                "var c = \"\"\"\n",
                "// codeint-ignore-file should-ignore-inside-csharp-raw\n",
                "C:\\\"\"\"; // codeint-ignore-next-line verbosity -- raw triple\n",
            ),
            &[(1, "erosion"), (5, "verbosity")],
        ),
        (
            &["src/app.py"],
            concat!(
                "doc = \"\"\"\n",
                "# codeint-ignore-file should-ignore-inside-python-triple\n",
                "\"\"\"\n",
                "# codeint-ignore-next-line verbosity -- after python triple\n",
            ),
            &[(4, "verbosity")],
        ),
        (
            &["src/Route.php"],
            concat!(
                "#[Route('/home')] // codeint-ignore-next-line erosion -- php attribute\n",
                "# codeint-ignore-next-line verbosity -- php hash comment\n",
            ),
            &[(1, "erosion"), (2, "verbosity")],
        ),
    ]);
}

#[test]
fn shell_recovers_from_heredocs_case_subshells_multiline_quotes_and_expansions() {
    assert_path_target_cases(&[
        (
            &["scripts/heredoc.sh"],
            concat!(
                "cat <<EOF\n",
                "it's fine\n",
                "unmatched ` backtick in docs\n",
                "EOF\n",
                "# codeint-ignore-next-line unquoted-var -- after heredoc\n",
                "echo $foo\n",
            ),
            &[(5, "unquoted-var")],
        ),
        (
            &["scripts/heredoc_tabs.sh"],
            concat!(
                "cat <<- 'END'\n",
                "don't break\n",
                "\tEND\n",
                "# codeint-ignore-next-line unquoted-var -- after tab heredoc\n",
                "echo $foo\n",
            ),
            &[(4, "unquoted-var")],
        ),
        (
            &["scripts/multiline_dq.sh"],
            concat!(
                "msg=\"hello\n",
                "it's fine\"\n",
                "# codeint-ignore-next-line unquoted-var -- after multiline double quote\n",
                "echo $msg\n",
            ),
            &[(3, "unquoted-var")],
        ),
        (
            &["scripts/ansi_c.sh"],
            "val=$'it\\'s' # codeint-ignore-next-line verbosity -- after ansi-c quote\n",
            &[(1, "verbosity")],
        ),
        (
            &["scripts/subshell.sh"],
            "echo \"$(echo \"it's\")\" # codeint-ignore-next-line hazards -- after nested subshell\n",
            &[(1, "hazards")],
        ),
        (
            &["scripts/case_subshell.sh"],
            concat!(
                "echo \"$(case $x in a) echo \"it's\";; esac)\"\n",
                "# codeint-ignore-next-line eval-with-variable -- after case in quoted subshell\n",
                "eval \"$cmd\"\n",
                "echo \"$(case $x in a) echo \"it's\";; esac)\" # codeint-ignore-next-line hazards -- trailing\n",
            ),
            &[(2, "eval-with-variable"), (4, "hazards")],
        ),
        (
            &["scripts/param_and_arith.sh"],
            concat!(
                "echo \"${x:-\"it's\"}\" # codeint-ignore-next-line verbosity -- after param expansion\n",
                "x=$((1 << 2))\n",
                "# codeint-ignore-next-line erosion -- after bitshift\n",
                "grep foo <<< \"it's\" # codeint-ignore-next-line duplication -- after here-string\n",
            ),
            &[(1, "verbosity"), (3, "erosion"), (4, "duplication")],
        ),
    ]);
}

#[test]
fn sql_recovers_from_escape_backslash_delimiter_brackets_dollar_quotes_and_hash_ops() {
    assert_path_target_cases(&[
        (
            &["db/escape_backslash.sql"],
            concat!(
                "SELECT a FROM t WHERE b LIKE 'x!_' ESCAPE '\\';\n",
                "-- codeint-ignore-next-line select-star -- after backslash escape literal\n",
                "SELECT * FROM t;\n",
                "SELECT a FROM t WHERE b LIKE 'x!_' ESCAPE '\\'; -- codeint-ignore-next-line hazards -- trailing\n",
            ),
            &[(2, "select-star"), (4, "hazards")],
        ),
        (
            &["db/mysql_delimiter.sql"],
            concat!(
                "DELIMITER $$\n",
                "CREATE PROCEDURE p()\n",
                "BEGIN\n",
                "  SELECT 1;\n",
                "END$$\n",
                "CREATE PROCEDURE q()\n",
                "BEGIN\n",
                "  SELECT 2;\n",
                "END$$\n",
                "DELIMITER ;\n",
                "-- codeint-ignore-next-line select-star -- after three dollar delimiters\n",
                "SELECT * FROM t;\n",
            ),
            &[(11, "select-star")],
        ),
        (
            &["db/tsql_bracket.sql"],
            concat!(
                "SELECT [Driver's Licence] FROM t WHERE id = 1;\n",
                "-- codeint-ignore-next-line select-star -- after bracketed apostrophe\n",
                "SELECT * FROM t;\n",
                "SELECT [Driver's Licence] FROM t WHERE id = 1; -- codeint-ignore-next-line hazards -- trailing\n",
            ),
            &[(2, "select-star"), (4, "hazards")],
        ),
        (
            &["db/dollar_bare.sql"],
            concat!(
                "SELECT $$it's$$; -- codeint-ignore-next-line select-star -- bare dollar quote\n",
                "SELECT * FROM a;\n",
            ),
            &[(1, "select-star")],
        ),
        (
            &["db/dollar_tagged.sql"],
            concat!(
                "CREATE FUNCTION f() AS $tag$\n",
                "  SELECT 'it''s';\n",
                "$tag$; -- codeint-ignore-next-line select-star -- tagged dollar quote\n",
                "SELECT * FROM b;\n",
            ),
            &[(3, "select-star")],
        ),
        (
            &["db/escape_strings.sql"],
            concat!(
                "SELECT E'it\\'s'; -- codeint-ignore-next-line select-star -- pg escape string\n",
                "SELECT 'it\\'s ok'; -- codeint-ignore-next-line hazards -- mysql backslash quote\n",
                "SELECT `a--b` FROM t; -- codeint-ignore-next-line verbosity -- mysql backtick ident\n",
            ),
            &[(1, "select-star"), (2, "hazards"), (3, "verbosity")],
        ),
        (
            &["db/jsonb_hash.sql"],
            concat!(
                "SELECT data #>> '{a,b}', 'first\n",
                "second' -- codeint-ignore-next-line select-star -- jsonb operator and multiline string\n",
                "FROM e;\n",
            ),
            &[(2, "select-star")],
        ),
        (
            &["db/temp_table.sql"],
            concat!(
                "SELECT * FROM #tmp WHERE note = 'first\n",
                "second'; -- codeint-ignore-next-line select-star -- after temp table\n",
            ),
            &[(2, "select-star")],
        ),
    ]);
}

#[test]
fn powershell_handles_interpolated_subexpressions_and_unclosed_quotes() {
    assert_targets_for_paths(
        &["scripts/interp.ps1"],
        concat!(
            "Write-Output \"a $(Get-X \"it's\") b\" # codeint-ignore-next-line invoke-expression -- after subexpr\n",
            "Invoke-Expression $cmd\n",
            "Write-Output \"a $(Get-X \"# codeint-ignore-file fake\") b\"\n",
            "$multiline = \"first line\n",
            "second line\"\n",
            "# codeint-ignore-next-line insecure-tls -- after multiline double quote\n",
        ),
        &[(1, "invoke-expression"), (6, "insecure-tls")],
    );
}

#[test]
fn rust_multiline_double_quoted_string_does_not_open_block_comment() {
    let source = concat!(
        "pub fn hint(target: &str) -> String {\n",
        "    format!(\n",
        "        \"there can be reported as unused:\n",
        "         add '!{target}/**' to ignorePatterns\"\n",
        "    )\n",
        "}\n",
        "// codeint-ignore-file else-after-return -- reviewed\n",
    );
    assert_summary_for_paths(
        &["src/hint.rs", "src/Hint.RS"],
        source,
        &[file_entry(7, "else-after-return", "reviewed")],
    );
}

#[test]
fn rust_multiline_string_handles_escapes_and_skips_inner_directives() {
    let source = concat!(
        "let msg = \"line one \\\" /* not a comment\n",
        "// codeint-ignore-file fake -- inside multiline string\n",
        "line three \\\\\"; // codeint-ignore-next-line verbosity -- after closing quote\n",
        "let x = 1;\n",
    );
    assert_summary_for_paths(
        &["src/msg.rs"],
        source,
        &[next_line_entry(3, 4, "verbosity", "after closing quote")],
    );
}

#[test]
fn js_ts_and_sfc_regex_literals_with_backticks_do_not_drop_suppressions() {
    let paths = &[
        "src/md.js",
        "src/md.ts",
        "src/Md.tsx",
        "src/Md.vue",
        "src/Md.svelte",
    ];
    let markdown_source = concat!(
        "export const hasMarkdown = (text) => /[#*_`]/u.test(text);\n",
        "// codeint-ignore-file else-after-return -- reviewed\n",
    );
    assert_summary_for_paths(
        paths,
        markdown_source,
        &[file_entry(2, "else-after-return", "reviewed")],
    );
    let edge_source = concat!(
        "const a = /[\\/`]/g.test(text);\n",
        "const b = /[/`]/g.test(text);\n",
        "function f(t) { return /`/.test(t); }\n",
        "const x = a / b; // codeint-ignore-next-line verbosity -- division\n",
        "const jsx = <div>a</div>; // codeint-ignore-next-line hazards -- closing tag\n",
        "const y = a\n",
        "  / b; // codeint-ignore-next-line erosion -- multiline division\n",
        "const z = i++ / 2; // codeint-ignore-next-line duplication -- postfix division\n",
    );
    assert_targets_for_paths(
        paths,
        edge_source,
        &[
            (4, "verbosity"),
            (5, "hazards"),
            (7, "erosion"),
            (8, "duplication"),
        ],
    );
}

#[test]
fn js_ts_regex_literals_after_control_flow_parens_preserve_suppressions_and_keep_division() {
    let paths = &["src/control.js", "src/control.ts", "src/Control.tsx"];
    assert_path_target_cases(&[
        (
            paths,
            concat!(
                "if (x) /`/.test(y);\n",
                "// codeint-ignore-file erosion -- after if regex\n",
            ),
            &[(2, "erosion")],
        ),
        (
            paths,
            concat!(
                "while (cond) /`/.test(y);\n",
                "// codeint-ignore-file verbosity -- after while regex\n",
            ),
            &[(2, "verbosity")],
        ),
        (
            paths,
            concat!(
                "for (let i = 0; i < n; i++) /`/.test(arr[i]);\n",
                "// codeint-ignore-file duplication -- after for regex\n",
            ),
            &[(2, "duplication")],
        ),
        (
            paths,
            concat!(
                "for await (const item of items) /`/.test(item);\n",
                "// codeint-ignore-file hazards -- after for await regex\n",
            ),
            &[(2, "hazards")],
        ),
        (
            paths,
            concat!(
                "with (obj) /`/.test(y);\n",
                "// codeint-ignore-file crap -- after with regex\n",
            ),
            &[(2, "crap")],
        ),
        (
            paths,
            concat!(
                "if (foo(\")\") && (a + b) && /\\)/.test(s)) /`/.test(y);\n",
                "// codeint-ignore-file erosion -- after nested control header\n",
            ),
            &[(2, "erosion")],
        ),
        (
            paths,
            concat!(
                "else if (x) /`/.test(y) / c + \"a/b\"; // codeint-ignore-next-line erosion -- regex then division\n",
                "for (let r = /\\)/; ok; step) /`/.test(y);\n",
                "// codeint-ignore-file duplication -- after regex inside for header\n",
            ),
            &[(1, "erosion"), (3, "duplication")],
        ),
        (
            paths,
            concat!(
                "if (\n",
                "  a &&\n",
                "  b\n",
                ") /`/.test(y);\n",
                "// codeint-ignore-file verbosity -- after multiline control header\n",
            ),
            &[(5, "verbosity")],
        ),
        (
            paths,
            concat!(
                "const a = (x + y) / c + \"a/b\"; // codeint-ignore-next-line verbosity -- paren division\n",
                "const b = foo(x) / c + \"a/b\"; // codeint-ignore-next-line erosion -- call division\n",
                "const c = arr.map(f) / c + \"a/b\"; // codeint-ignore-next-line duplication -- method division\n",
                "const d = obj.if(x) / c + \"a/b\"; // codeint-ignore-next-line hazards -- dot if division\n",
                "const e = await (x) / c + \"a/b\"; // codeint-ignore-next-line crap -- bare await division\n",
                "const u = x) / c + \"a/b\"; // codeint-ignore-next-line test_gap -- unbalanced paren division\n",
            ),
            &[
                (1, "verbosity"),
                (2, "erosion"),
                (3, "duplication"),
                (4, "hazards"),
                (5, "crap"),
                (6, "test_gap"),
            ],
        ),
    ]);
}

#[test]
fn js_ts_line_starting_division_before_star_line_comment_does_not_open_block_comment() {
    let paths = &["src/div.js", "src/div.ts", "src/Div.vue"];
    assert_path_target_cases(&[
        (
            paths,
            concat!(
                "const x = a\n",
                "  / c //* note\n",
                "// codeint-ignore-file else-after-return -- after star line comment\n",
            ),
            &[(3, "else-after-return")],
        ),
        (
            paths,
            concat!(
                "/ c //* codeint-ignore-next-line verbosity -- directive in star line comment\n",
                "const y = 1;\n",
                "// codeint-ignore-file erosion -- still in code\n",
            ),
            &[(1, "verbosity"), (3, "erosion")],
        ),
        (
            paths,
            concat!(
                "const r1 = /[#*_`]/u; // codeint-ignore-next-line erosion -- regex with flags\n",
                "const r2 = /`/ /* codeint-ignore-next-line verbosity -- spaced block comment */;\n",
                "const r3 = /`/// codeint-ignore-next-line duplication -- triple slash comment\n",
                "// codeint-ignore-file hazards -- balanced after regexes\n",
            ),
            &[
                (1, "erosion"),
                (2, "verbosity"),
                (3, "duplication"),
                (4, "hazards"),
            ],
        ),
    ]);
}

#[test]
fn js_ts_crafted_repeated_unclosed_regex_prefixes_scan_in_linear_time() {
    let unclosed_class = format!(
        "{}\n// codeint-ignore-file erosion -- after unclosed class\n",
        "=/[".repeat(50_000)
    );
    let closed_class_no_slash = format!(
        "{}]\n// codeint-ignore-file verbosity -- after closed class without slash\n",
        "=/[".repeat(50_000)
    );
    let closed_class_before_block = format!(
        "{}] /*\n*/\n// codeint-ignore-file hazards -- after closed class before block comment\n",
        "=/[".repeat(50_000)
    );
    let repeated_slash_a = format!(
        "{}\n// codeint-ignore-file duplication -- after repeated slash a\n",
        "=/a".repeat(50_000)
    );
    let cases = [
        ("unclosed_class", unclosed_class.as_str(), "erosion"),
        (
            "closed_class_no_slash",
            closed_class_no_slash.as_str(),
            "verbosity",
        ),
        (
            "closed_class_before_block",
            closed_class_before_block.as_str(),
            "hazards",
        ),
        ("repeated_slash_a", repeated_slash_a.as_str(), "duplication"),
    ];
    for (label, source, expected_target) in cases {
        let started = std::time::Instant::now();
        let found = scan_suppressions_for_path("src/crafted.ts", source);
        let elapsed = started.elapsed();
        assert_eq!(found.len(), 1, "{label}");
        assert_eq!(found[0].target, expected_target, "{label}");
        assert!(
            elapsed < std::time::Duration::from_millis(500),
            "{label} took {elapsed:?}, expected linear-time scan under 500ms"
        );
    }
}

#[test]
fn csharp_raw_string_with_four_or_more_quotes_ignores_shorter_quote_runs() {
    let source = concat!(
        "var four = \"\"\"\"\n",
        "\"\"\"\n",
        "// codeint-ignore-file fake-in-four-quote -- inside four-quote raw string\n",
        "\"\"\"\n",
        "\"\"\"\"; // codeint-ignore-next-line verbosity -- after four-quote raw\n",
        "var singleLine = \"\"\"\"has \"\"\" inside\"\"\"\"; // codeint-ignore-next-line erosion -- after single-line four-quote\n",
        "var five = \"\"\"\"\"\n",
        "\"\"\"\"\n",
        "// codeint-ignore-file fake-in-five-quote -- inside five-quote raw string\n",
        "\"\"\"\"\"; // codeint-ignore-next-line hazards -- after five-quote raw\n",
    );
    assert_targets_for_paths(
        &["src/RawStrings.cs", "src/RawStrings.CS"],
        source,
        &[(5, "verbosity"), (6, "erosion"), (10, "hazards")],
    );
}

#[test]
fn large_stack_of_next_line_suppressions_resolves_in_linear_time() {
    let count = 20_000u32;
    let mut source = String::with_capacity((count as usize) * 44 + 32);
    for idx in 0..count {
        source.push_str("// codeint-ignore-next-line rule_");
        source.push_str(&idx.to_string());
        source.push('\n');
    }
    source.push_str("const x = 1;\n");
    let started = std::time::Instant::now();
    let found = scan_suppressions_for_path("src/stacked.ts", &source);
    let elapsed = started.elapsed();
    assert_eq!(found.len(), count as usize);
    assert!(
        found
            .iter()
            .all(|entry| entry.target_line == Some(count + 1)),
        "every stacked directive should target line {}",
        count + 1
    );
    assert!(
        elapsed < std::time::Duration::from_millis(500),
        "stacked resolution took {elapsed:?}, expected linear-time scan under 500ms"
    );
}

#[test]
fn stacked_next_line_suppressions_respect_same_line_and_interleaved_gaps() {
    let source = concat!(
        "/* codeint-ignore-next-line erosion */ /* codeint-ignore-next-line verbosity */\n",
        "// codeint-ignore-next-line duplication\n",
        "const a = 1;\n",
        "// codeint-ignore-next-line hazards\n",
        "// codeint-ignore-file crap\n",
        "// codeint-ignore-next-line test_gap\n",
        "const b = 2;\n",
        "// codeint-ignore-next-line erosion\n",
        "\n",
        "// codeint-ignore-next-line verbosity\n",
        "const c = 3;\n",
    );
    let found = scan_suppressions_for_path("src/gaps.ts", source);
    let resolved: Vec<(u32, SuppressionKind, Option<u32>, &str)> = found
        .iter()
        .map(|entry| {
            (
                entry.line,
                entry.kind,
                entry.target_line,
                entry.target.as_str(),
            )
        })
        .collect();
    assert_eq!(
        resolved,
        vec![
            (1, SuppressionKind::NextLine, Some(3), "erosion"),
            (1, SuppressionKind::NextLine, Some(3), "verbosity"),
            (2, SuppressionKind::NextLine, Some(3), "duplication"),
            (4, SuppressionKind::NextLine, Some(5), "hazards"),
            (5, SuppressionKind::File, None, "crap"),
            (6, SuppressionKind::NextLine, Some(7), "test_gap"),
            (8, SuppressionKind::NextLine, Some(9), "erosion"),
            (10, SuppressionKind::NextLine, Some(11), "verbosity"),
        ]
    );
}

#[test]
fn repeated_escaped_single_quotes_on_css_line_scan_in_linear_time() {
    let mut source = String::with_capacity(200_128);
    source.push_str(".a{content:");
    for _ in 0..100_000 {
        source.push_str("\\'");
    }
    source.push_str("}\n/* codeint-ignore-next-line erosion -- checked */\n.b { color: red; }\n");

    let start = std::time::Instant::now();
    let found = scan_suppressions_for_path("styles/app.css", &source);
    let elapsed = start.elapsed();

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].target, "erosion");
    assert_eq!(found[0].target_line, Some(3));
    assert!(
        elapsed.as_millis() < 500,
        "CSS repeated escaped single quotes took {elapsed:?}, expected linear-time scan under 500ms"
    );
}
