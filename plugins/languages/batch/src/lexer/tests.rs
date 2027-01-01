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
            .any(|t| t.is_keyword("echo") && t.at_suppressed)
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
