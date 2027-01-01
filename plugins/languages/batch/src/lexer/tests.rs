use super::{BatchTokenKind, scan};

#[test]
fn lexes_comments_continuations_variables_and_labels() {
    let src = "\u{feff}@echo off\r\nREM header comment\r\n:: another comment\r\nsetlocal enabledelayedexpansion\r\nset \"DIR=%~dp0build\"\r\necho first ^\r\nsecond ^& literal\r\nfor /f \"tokens=1\" %%i in (items.txt) do (\r\n    echo !DIR! %%i\r\n)\r\ncall :Helper arg1\r\ngoto :eof\r\n\r\n:Helper\r\necho %1\r\ngoto :eof\r\n";
    let lexed = scan(src).expect("valid batch script");
    assert_eq!(lexed.header_comments.len(), 2);
    assert!(lexed.double_colon_in_block_lines.is_empty());
    assert!(
        lexed
            .tokens
            .iter()
            .any(|t| t.is_keyword("echo") && t.cmd_start)
    );
    assert!(
        lexed
            .tokens
            .iter()
            .any(|t| t.kind == BatchTokenKind::Label && t.text == ":Helper")
    );
    assert!(
        lexed
            .tokens
            .iter()
            .any(|t| t.has_percent_var && t.text.contains("%~dp0"))
    );
    assert!(
        lexed
            .tokens
            .iter()
            .any(|t| t.has_delayed_var && t.text == "!DIR!")
    );
    assert!(
        lexed
            .tokens
            .iter()
            .any(|t| t.has_percent_var && t.text == "%%i")
    );
    assert!(!lexed.code_lines.contains(&2));
    assert!(!lexed.code_lines.contains(&3));
    assert!(lexed.code_lines.contains(&1));
    assert!(lexed.code_lines.contains(&14));
}

#[test]
fn records_double_colon_inside_parenthesized_block() {
    let src = "@echo off\nif exist foo.txt (\n  :: broken comment\n  echo ok\n)\n";
    let lexed = scan(src).expect("lexes script with double colon in block");
    assert_eq!(
        lexed
            .double_colon_in_block_lines
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        vec![3]
    );
}

#[test]
fn splits_equality_operator_and_keeps_rem_prefix_commands_as_words() {
    let src = "@echo off\nif /i \"%A%\"==\"yes\" (\n  REMOVE old.tmp\n  @REM inline comment\n)\n";
    let lexed = scan(src).expect("lexes if equality and REMOVE command");
    assert!(lexed.tokens.iter().any(|t| t.is_op("==")));
    assert!(lexed.tokens.iter().any(|t| t.is_keyword("remove")));
    assert!(!lexed.code_lines.contains(&4));
}

#[test]
fn rejects_unclosed_parenthesized_block() {
    let src = "@echo off\nif exist a.txt (\n  echo hi\n";
    let err = scan(src).err().expect("unclosed block must fail");
    assert!(matches!(
        err,
        codeint_model::language::LowerError::Unparsable(_)
    ));
}

#[test]
fn extends_rem_comments_across_caret_continuations_and_keeps_caret_literal_in_quotes() {
    let src = "@echo off\nREM line one ^\nstill a comment\necho \"a^b\"\n";
    let lexed = scan(src).expect("valid batch");
    assert!(!lexed.code_lines.contains(&2));
    assert!(!lexed.code_lines.contains(&3));
    assert!(lexed.code_lines.contains(&4));
    assert!(lexed.tokens.iter().any(|t| t.text == "\"a^b\""));
}

#[test]
fn handles_for_f_command_list_with_quotes_and_parens() {
    let src = "@echo off\nfor /f \"usebackq tokens=1\" %%a in ('echo (ok)') do (\n  echo %%a\n)\n";
    let lexed = scan(src).expect("valid for /f");
    assert!(lexed.tokens.iter().any(|t| t.is_keyword("do")));
    assert!(lexed.tokens.iter().any(|t| t.text == "%%a"));
}

#[test]
fn lone_cr_and_trailing_continuations_stay_within_host_line_bounds() {
    let cases = [
        "@echo off\r\r\necho hi\r\r\nset A=1\r\r\n",
        "@echo off\nsetlocal\necho hello\rworld\n:: comment\rrest\nREM note\rrest\n:Sub\rrest\necho ok\n",
        "@echo off\recho hi\rset A=1",
        "echo \"inside\rquote\"\n",
        "echo foo^\n",
        "echo foo^\n\n",
    ];
    for src in cases {
        let max_line = u32::try_from(src.lines().count().max(1)).expect("line count fits u32");
        let lexed = scan(src).expect("batch script with lone CR lexes");
        for tok in &lexed.tokens {
            assert!(
                (1..=max_line).contains(&tok.line) && (1..=max_line).contains(&tok.end_line),
                "token {:?} on lines {}..={} exceeded {max_line} for {src:?}",
                tok.text,
                tok.line,
                tok.end_line
            );
        }
        for &line in &lexed.code_lines {
            assert!(
                (1..=max_line).contains(&line),
                "code line {line} exceeded {max_line} for {src:?}"
            );
        }
    }
    let doubled_cr = scan("@echo off\r\r\necho hi\r\r\nset A=1\r\r\n").expect("lexes");
    assert_eq!(
        doubled_cr.code_lines.iter().copied().collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
}

fn assert_has_cmd(tokens: &[super::BatchToken], kw: &str) {
    assert!(
        tokens.iter().any(|t| t.cmd_start && t.is_keyword(kw)),
        "expected cmd_start keyword {kw:?}"
    );
}

fn assert_has_word_at_depth(tokens: &[super::BatchToken], kw: &str, depth: usize) {
    assert!(
        tokens
            .iter()
            .any(|t| t.is_keyword(kw) && t.paren_depth == depth),
        "expected keyword {kw:?} at depth {depth}"
    );
}

#[test]
fn splits_glued_builtin_commands_at_command_start() {
    let src = "\
@echo off
setlocal
call:Sub
if/i \"%A%\"==\"yes\" (
  cd/d C:\\build
  cd..
  set/p \"NAME=Enter:\"
  exit/b 0
)
goto:eof
:Sub
echo ok
goto:eof
";
    let lexed = scan(src).expect("glued batch commands lex");
    for kw in ["call", "if", "cd", "set", "exit", "goto"] {
        assert_has_cmd(&lexed.tokens, kw);
    }
    for text in [":Sub", "/i", "/d", "..", "/p", "/b", ":eof"] {
        assert!(
            lexed
                .tokens
                .iter()
                .any(|t| t.text.eq_ignore_ascii_case(text) && !t.cmd_start),
            "expected split argument {text:?}"
        );
    }
}

#[test]
fn honors_caret_continuations_in_for_f_quotes_and_backticks() {
    for src in [
        "@echo off\nfor /f \"delims=\" %%i in ('dir /b ^\n  *.txt') do (\n  echo %%i\n)\n",
        "@echo off\nfor /f \"usebackq delims=\" %%i in (`git status ^\n  --short`) do (\n  echo %%i\n)\n",
    ] {
        let lexed = scan(src).expect("for /f continuation lexes");
        assert!(lexed.tokens.iter().any(|t| t.is_keyword("do")));
    }
}

#[test]
fn preserves_command_start_after_leading_redirections() {
    let lexed_if =
        scan("@echo off\n>out.txt if exist a (\n  echo hi\n)\n").expect("redirect before if");
    assert_has_cmd(&lexed_if.tokens, "if");
    assert_has_word_at_depth(&lexed_if.tokens, "echo", 1);

    let lexed_nested = scan("@echo off\nif exist a (\n  > out.txt (\n    echo hi\n  )\n)\n")
        .expect("redirect before nested block");
    assert_has_word_at_depth(&lexed_nested.tokens, "echo", 2);
}

#[test]
fn ignores_close_paren_after_first_rem_argument_in_block() {
    let src = "@echo off\nif exist a.txt (\n  REM step 1) copy\n  echo inside\n)\n";
    let lexed = scan(src).expect("REM with paren after first arg inside block lexes");
    assert!(!lexed.code_lines.contains(&3));
    assert_has_word_at_depth(&lexed.tokens, "echo", 1);
}

#[test]
fn handles_odd_apostrophes_in_for_lists_and_for_f_commands() {
    let plain = scan("for %%d in (C:\\Bob's\\a.txt) do echo %%d\n")
        .expect("for list with apostrophe in path lexes");
    assert!(plain.tokens.iter().any(|t| t.text == "C:\\Bob's\\a.txt"));
    assert!(plain.tokens.iter().any(|t| t.is_keyword("do")));
    assert_has_cmd(&plain.tokens, "echo");

    let quoted = scan("for %%d in (\"C:\\Bob's Dir\\a.txt\") do echo %%d\n")
        .expect("for list with double-quoted apostrophe lexes");
    assert!(quoted.tokens.iter().any(|t| t.is_keyword("do")));

    let for_f = scan("for /f %%a in ('echo it's') do (\n  rd /s /q %FOO%\n)\n")
        .expect("for /f command containing apostrophe lexes");
    assert!(for_f.tokens.iter().any(|t| t.is_keyword("do")));
    assert_has_word_at_depth(&for_f.tokens, "rd", 1);
}
