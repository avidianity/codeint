use codeint_model::language::LowerError;

use super::{PsTokenKind, scan};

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

#[test]
fn lexes_variables_scopes_braced_vars_splats_and_dash_operators() {
    let src = "$script:count = ${my var} + $global:offset\nInvoke-Tool @params -Force -eq $true\n";
    let lexed = scan(src).unwrap();
    let vars: Vec<&str> = lexed
        .tokens
        .iter()
        .filter(|t| t.kind == PsTokenKind::Variable)
        .map(|t| t.text.as_str())
        .collect();
    assert_eq!(
        vars,
        [
            "$script:count",
            "${my var}",
            "$global:offset",
            "@params",
            "$true"
        ]
    );
    let dashes: Vec<&str> = lexed
        .tokens
        .iter()
        .filter(|t| t.kind == PsTokenKind::DashWord)
        .map(|t| t.text.as_str())
        .collect();
    assert_eq!(dashes, ["-Force", "-eq"]);
}

#[test]
fn lexes_smart_quotes_and_unicode_dashes() {
    let src = "if ($a \u{2013}eq \u{201c}hello\u{201d} \u{2014}and $b \u{2013}ne \u{2018}world\u{2019}) { 1 }\n";
    let lexed = scan(src).unwrap();
    let dashes: Vec<&str> = lexed
        .tokens
        .iter()
        .filter(|t| t.kind == PsTokenKind::DashWord)
        .map(|t| t.text.as_str())
        .collect();
    assert_eq!(dashes, ["-eq", "-and", "-ne"]);
    let string_count = lexed
        .tokens
        .iter()
        .filter(|t| t.kind == PsTokenKind::String)
        .count();
    assert_eq!(string_count, 2);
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
