use std::borrow::Cow;

use codeint_model::language::LowerError;

use super::strings::{StringKind, take_subexpression_body};
use super::{PsTokenKind, Scanner, SourceRecord, scan};

#[test]
fn strips_utf8_bom_and_excludes_comments_and_requires_from_code_lines() {
    let src = "\u{feff}#Requires -Version 7.0\n# header comment\n<# block\ncomment #>\n$x = 1\n";
    let lexed = scan(src).unwrap();
    assert_eq!(lexed.code_lines.iter().copied().collect::<Vec<_>>(), [5]);
    assert_eq!(lexed.header_comments.len(), 2);
    assert!(lexed.header_comments[0].contains("header comment"));
    assert!(lexed.header_comments[1].contains("block"));
}

#[test]
fn lexes_strings_here_strings_backticks_and_subexpressions() {
    let src = "\
$s1 = 'it''s literal `n $not_expanded'
$s2 = \"hello `\"world`\" `$escaped $(Get-Item 'a')\"
$h1 = @'
raw $var $(1 + 2)
'@
$h2 = @\"
expand $s1 $(if ($true) { 1 })
\"@
Write-Host `
  $s1 `#not_a_comment
";
    let lexed = scan(src).unwrap();
    let strings: Vec<_> = lexed
        .tokens
        .iter()
        .filter(|t| t.kind == PsTokenKind::String)
        .collect();
    assert_eq!(strings.len(), 4);
    assert!(!strings[0].has_interpolation);
    assert!(strings[1].has_interpolation);
    assert_eq!(strings[1].sub_tokens.len(), 1);
    assert!(!strings[2].has_interpolation);
    assert!(strings[3].has_interpolation);
    assert_eq!(strings[3].sub_tokens.len(), 1);
    assert!(
        lexed
            .tokens
            .iter()
            .any(|t| t.kind == PsTokenKind::Word && t.text == "#not_a_comment" && t.has_escape)
    );
}

fn token_texts_of_kind(tokens: &[super::PsToken], kind: PsTokenKind) -> Vec<&str> {
    tokens
        .iter()
        .filter(|t| t.kind == kind)
        .map(|t| t.text.as_str())
        .collect()
}

#[test]
fn lexes_variables_scopes_braced_vars_splats_and_dash_operators() {
    let src = "$script:count = ${my var} + $global:offset\nInvoke-Tool @params -Force -eq $true\n";
    let lexed = scan(src).unwrap();
    assert_eq!(
        token_texts_of_kind(&lexed.tokens, PsTokenKind::Variable),
        [
            "$script:count",
            "${my var}",
            "$global:offset",
            "@params",
            "$true"
        ]
    );
    assert_eq!(
        token_texts_of_kind(&lexed.tokens, PsTokenKind::DashWord),
        ["-Force", "-eq"]
    );
}

#[test]
fn lexes_smart_quotes_and_unicode_dashes() {
    let src = "if ($a \u{2013}eq \u{201c}hello\u{201d} \u{2014}and $b \u{2013}ne \u{2018}world\u{2019}) { 1 }\n";
    let lexed = scan(src).unwrap();
    assert_eq!(
        token_texts_of_kind(&lexed.tokens, PsTokenKind::DashWord),
        ["-eq", "-and", "-ne"]
    );
    assert_eq!(
        token_texts_of_kind(&lexed.tokens, PsTokenKind::String).len(),
        2
    );
}

#[test]
fn rejects_unterminated_and_deeply_nested_constructs() {
    assert!(matches!(scan("$x = 'abc"), Err(LowerError::Unparsable(_))));
    assert!(matches!(scan("$x = \"abc"), Err(LowerError::Unparsable(_))));
    assert!(matches!(scan("<# oops"), Err(LowerError::Unparsable(_))));
    assert!(matches!(scan("${oops"), Err(LowerError::Unparsable(_))));
    assert!(matches!(
        scan("@\"bad\"\n\"@"),
        Err(LowerError::Unparsable(_))
    ));
    let deep = format!("{}{}", "(".repeat(257), ")".repeat(257));
    assert!(matches!(scan(&deep), Err(LowerError::Unparsable(_))));
}

#[test]
fn handles_stop_parsing_token_and_bare_brackets_in_arguments() {
    let icacls = scan("icacls.exe C:\\x --% /grant \"foo:(F\nWrite-Host ok\n").unwrap();
    assert_eq!(
        icacls.code_lines.iter().copied().collect::<Vec<_>>(),
        [1, 2]
    );

    let cmd_pipe = scan("cmd --% /c echo ) | Select-String ok\n").unwrap();
    assert!(cmd_pipe.tokens.iter().any(|t| t.is_op("|")));
    assert!(
        cmd_pipe
            .tokens
            .iter()
            .any(|t| t.is_word_ci("Select-String"))
    );

    let quoted_pipe = scan(
        "function Get-Foo {\n    cmd.exe --% /c \"type x.txt | findstr y\"\n}\nWrite-Host ok\n",
    )
    .unwrap();
    assert_eq!(
        quoted_pipe.code_lines.iter().copied().collect::<Vec<_>>(),
        [1, 2, 3, 4]
    );
    assert!(!quoted_pipe.tokens.iter().any(|t| t.is_op("|")));

    let cmd_chain = scan("cmd.exe --% /c echo hi && Write-Host ok\n").unwrap();
    assert!(cmd_chain.tokens.iter().any(|t| t.is_op("&&")));
    assert!(cmd_chain.tokens.iter().any(|t| t.is_word_ci("Write-Host")));

    let multiline_member_index = scan("Invoke-Thing -Rows $data.rows[\n  0\n]\n").unwrap();
    assert_eq!(
        multiline_member_index
            .code_lines
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        [1, 2, 3]
    );

    let quoted_member_index = scan("Invoke-Thing -Rows $data.\"rows\"[\n  0\n]\n").unwrap();
    assert_eq!(
        quoted_member_index
            .code_lines
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        [1, 2, 3]
    );

    let bare_open = scan("Write-Host [\n").unwrap();
    assert_eq!(
        bare_open.code_lines.iter().copied().collect::<Vec<_>>(),
        [1]
    );

    let bare_close = scan("Write-Host Done :]\n").unwrap();
    assert_eq!(
        bare_close.code_lines.iter().copied().collect::<Vec<_>>(),
        [1]
    );

    let inside_block =
        scan("function Run {\n    Write-Host [\n    Write-Host Done :]\n}\n").unwrap();
    assert_eq!(
        inside_block.code_lines.iter().copied().collect::<Vec<_>>(),
        [1, 2, 3, 4]
    );

    assert!(matches!(
        scan("$x = [string\n"),
        Err(LowerError::Unparsable(_))
    ));
}

#[test]
fn treats_pipeline_question_and_percent_aliases_as_commands_without_breaking_expressions() {
    for (op, src) in [
        ("?", "Get-Process | ? name -like [a*\n"),
        ("%", "Get-Process | % name -like [a*\n"),
        ("?", "Get-Process |\n  ? name -like [a*\n"),
    ] {
        let lexed = scan(src).unwrap();
        assert!(lexed.tokens.iter().any(|t| t.is_op(op)), "input: {src}");
        assert!(
            lexed
                .tokens
                .iter()
                .any(|t| t.kind == PsTokenKind::Word && t.text == "["),
            "input: {src}"
        );
    }

    for (op, valid, invalid) in [
        ("?", "$r = $a ? [int]$b : [int]$c\n", "$r = $a ? [int\n"),
        ("%", "$r = $a % [int]$b\n", "$r = $a % [int\n"),
    ] {
        let lexed = scan(valid).unwrap();
        assert!(lexed.tokens.iter().any(|t| t.is_op(op)), "input: {valid}");
        assert!(lexed.tokens.iter().any(|t| t.is_op("[")), "input: {valid}");
        assert!(matches!(scan(invalid), Err(LowerError::Unparsable(_))));
    }
}

#[test]
fn handles_backtick_and_unicode_escapes_in_braced_variables() {
    let unicode_var = scan("${foo`u{2195}} = 42\n").unwrap();
    assert_eq!(
        token_texts_of_kind(&unicode_var.tokens, PsTokenKind::Variable),
        ["${foo`u{2195}}"]
    );

    let escaped_brace = scan("${a`}} = 1\n").unwrap();
    assert_eq!(
        token_texts_of_kind(&escaped_brace.tokens, PsTokenKind::Variable),
        ["${a`}}"]
    );

    let in_string = scan("Write-Output \"${foo`u{2195}} ${a`}}\"\n").unwrap();
    assert_eq!(
        token_texts_of_kind(&in_string.tokens, PsTokenKind::String),
        ["\"${foo`u{2195}} ${a`}}\""]
    );
}

#[test]
fn a_subexpression_body_is_copied_only_when_it_holds_an_escaped_quote() {
    for (source, enclosing, expected) in [
        (
            "\"$(a)\")",
            StringKind::DoubleQuoted,
            Cow::Borrowed("\"$(a)\")"),
        ),
        ("`\"a)", StringKind::HereString, Cow::Borrowed("`\"a)")),
        (
            "b `\"a\"\")",
            StringKind::DoubleQuoted,
            Cow::Owned("b \"a\")".to_owned()),
        ),
    ] {
        let mut scanner = Scanner {
            bytes: source.as_bytes(),
            src: source,
            line: 1,
            pos: 0,
            nesting: 0,
            body_copies: 0,
            record: SourceRecord::default(),
        };
        let body = take_subexpression_body(&mut scanner, enclosing).unwrap();
        assert_eq!(body, expected);
        assert_eq!(
            matches!(body, Cow::Borrowed(_)),
            matches!(expected, Cow::Borrowed(_)),
            "{source}"
        );
    }
}
