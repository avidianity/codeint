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
    for path in ["scripts/deploy.ps1", "scripts/Deploy.PS1", "mod/Util.PSM1"] {
        let found = scan_suppressions_for_path(path, source);
        let summary = summarize_entries(&found);
        assert_eq!(
            summary,
            vec![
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
            ],
            "unexpected PowerShell suppressions for {path}"
        );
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
    for path in ["scripts/build.bat", "scripts/BUILD.BAT", "tools/Run.CMD"] {
        let found = scan_suppressions_for_path(path, source);
        let summary = summarize_entries(&found);
        assert_eq!(
            summary,
            vec![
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
            ],
            "unexpected Batch suppressions for {path}"
        );
    }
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
    let js_source = concat!(
        "this.#count = 1; // codeint-ignore-next-line erosion -- private field\n",
        "i--; // codeint-ignore-next-line verbosity -- decrement operator\n",
    );
    for path in ["src/counter.js", "src/counter.ts", "src/Counter.TS"] {
        let found = scan_suppressions_for_path(path, js_source);
        let targets: Vec<(u32, &str)> = found
            .iter()
            .map(|entry| (entry.line, entry.target.as_str()))
            .collect();
        assert_eq!(targets, vec![(1, "erosion"), (2, "verbosity")], "{path}");
    }

    let css_source = concat!(
        ".btn { color: #fff; /* codeint-ignore-next-line verbosity -- hex color */ }\n",
        ":root { --accent: #123456; /* codeint-ignore-next-line duplication -- custom prop */ }\n",
        ".bg { background: url(https://example.com/a.png); /* codeint-ignore-file hazards -- url */ }\n",
    );
    let css_found = scan_suppressions_for_path("styles/app.css", css_source);
    let css_targets: Vec<(u32, &str)> = css_found
        .iter()
        .map(|entry| (entry.line, entry.target.as_str()))
        .collect();
    assert_eq!(
        css_targets,
        vec![(1, "verbosity"), (2, "duplication"), (3, "hazards")]
    );

    let go_source = concat!(
        "path := `C:\\` // codeint-ignore-next-line erosion -- backslash raw string\n",
        "i-- // codeint-ignore-next-line verbosity -- go decrement\n",
    );
    let go_found = scan_suppressions_for_path("pkg/path.go", go_source);
    let go_targets: Vec<(u32, &str)> = go_found
        .iter()
        .map(|entry| (entry.line, entry.target.as_str()))
        .collect();
    assert_eq!(go_targets, vec![(1, "erosion"), (2, "verbosity")]);

    let sh_source = concat!(
        "rm --force \"$tmp\" # codeint-ignore-next-line hazards -- flag with double dash\n",
        "echo $# # codeint-ignore-next-line verbosity -- arg count\n",
    );
    let sh_found = scan_suppressions_for_path("scripts/clean.sh", sh_source);
    let sh_targets: Vec<(u32, &str)> = sh_found
        .iter()
        .map(|entry| (entry.line, entry.target.as_str()))
        .collect();
    assert_eq!(sh_targets, vec![(1, "hazards"), (2, "verbosity")]);
}
