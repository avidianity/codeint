use codeint_lang_powershell::PowerShell;
use codeint_model::{LanguagePlugin, LowerError, RepoPath};

fn decision_points(source: &str) -> Result<u32, LowerError> {
    let path = RepoPath::new("quotes.ps1").expect("valid fixture path");
    let model = PowerShell.lower(&path, &format!("{source}\n"), None)?;
    Ok(model.functions.iter().map(|f| f.decision_points).sum())
}

const READABLE_WITHOUT_DECISIONS: &[&str] = &[
    r#""v: $(Write-Output "x `"y`" z") end""#,
    r#""$("a`"""b")""#,
    r#""$("a""`"b")""#,
    r#""$("a""`" ; if ($true) { 1 } ; `"""b")""#,
    r#""$("a`"`"b")""#,
    r#""$(`"a`"`"b`")""#,
    r#""$("a``"b")""#,
    "\"$(@`\"\nbody\n`\"@)\"",
    "\"$(@\"\nbody\n\"@)\"",
    "\"$(@`\"\nbody\n\"@)\"",
    "\"$(@\"\"\nbody\n\"\"@)\"",
    "\"$(@\u{201c}\nbody\n\u{201d}@)\"",
    "\"$(@`\u{201c}\nbody\n`\u{201d}@)\"",
    "\"$(@'\nbody `\" x\n'@)\"",
    "\"$(@'\nbody \"\" x\n'@)\"",
    r#""$(Get-B "a -and b")""#,
    r#""$(Get-B "a -and b`")""#,
    r#""$(Get-B ""a -and b")""#,
    "\"$(Get-B \"\"a -and b\u{201c})\"",
    r#""$(Get-B `"a -and b")""#,
    r#""$(Get-B `"a -and b"")""#,
    r#""$(Get-B `"a -and b`")""#,
    "\"$(Get-B `\"a -and b\u{201c})\"",
    "\"$(Get-B `\"a -and b`\u{201c})\"",
    "\"$(Get-B \u{201c}a -and b\")\"",
    "\"$(Get-B \u{201c}a -and b`\")\"",
    "\"$(Get-B \u{201c}a -and b`\u{201c})\"",
    "\"$(Get-B `\u{201c}a -and b\")\"",
    "\"$(Get-B `\u{201c}a -and b`\u{201c})\"",
    r#""$('a"b')""#,
    r#""$("${a"}")""#,
    r#""$('a""b')""#,
    r#""$("${a""}")""#,
    r#""$('a`"b')""#,
    r#""$("${a`"}")""#,
    r#""$(`"a``"b`")""#,
    r#""$(x``"y z)""#,
    r#""$("a`""b")""#,
    r#""$(x`""y z)""#,
    r#""$(`"a""`"b`")""#,
    r#""$(x""`"y z)""#,
    r#""$(x`"`"y z)""#,
    r#""$("a"""b")""#,
    r#""$(x"""y z)""#,
    r#""$("a""""b")""#,
    r#""$(x""""y z)""#,
    r#""$($x -join """")""#,
    r#""$($x -join `"`")""#,
    r#""$("" + "")""#,
    r#""$("p $("a -or b") q")""#,
    r#""$("p $(`"a -or b`") q")""#,
    r#""$("p $(""a -or b"") q")""#,
    r#""$("p $(``"a -or b``") q")""#,
    r#""$("p $(""""a -or b"""") q")""#,
    r#""$("$("$(1)")")""#,
    r#""$("$("$("a")")")""#,
    r#""$(`"$(`"$(`"a`")`")`")""#,
    r#""$(""$(""""$(""""""""a"""""""")"""")"")""#,
    r#""$("$("$(`"a -and b`")")")""#,
    "@\"\n$(\"a`\"b\")\n\"@",
    "@\"\n$(\"a\"\"b\")\n\"@",
    "@\"\n$(Write-Output `\"literal)\n\"@",
    "@\"\n$(\"$(`\"a`\")\")\n\"@",
    "@\"\n$(\"$(\"a\")\")\n\"@",
    "@\"\n$(\"$(\"\"a -and b\"\")\")\n\"@",
    "@\"\n$('\"')\n\"@",
    "@\"\n$(@'\nx\n'@)\n\"@",
    "@\"\n$(\"$(`\u{201c}a`\u{201d})\")\n\"@",
    "\"$(@`\"\n$(\"a`\"\"b\")\n`\"@)\"",
    r#""$("(a)")""#,
    r#""$('(a)')""#,
    "\"$(1 # ()\n)\"",
    "\"$(a`\nb)\"",
    r#""$(Write-Output a`"b`"c)""#,
    r#""$(Write-Output a``"b``"c)""#,
    r#""$(Write-Output `$x `"y`")""#,
    r#""$('(' ) ')' )""#,
    r#""$('(' + ')')""#,
    r#""$(Get-B ``"a b``")""#,
    r#""$(Get-B `""a b``")""#,
    r#""$(Get-B ""`"a b``")""#,
    r#""$(Get-B """a b``")""#,
    r#""$("p $(```"a b```") q")""#,
];

const READABLE_WITH_ONE_DECISION: &[&str] = &[
    "\"$(@`\"\nit`\"s $(if ($a) { 1 })\n`\"@)\"",
    "\"$(if ($a) { 1 } # \"\n)\"",
    "\"$(if ($a) { 1 } # \"\"\n)\"",
    "\"$(if ($a) { 1 } # `\"\n)\"",
    "\"$(if ($a) { 1 } # `\u{201c}\n)\"",
    "\"$(if ($a) { 1 } # ``\"\n)\"",
    r#""$("$("$(if ($a) { 'b' })")")""#,
    r#""a $("b $("c $(if ($x) { 1 })") d") e""#,
    "\"$(1\n;if ($a) {`\"x`\"}\n)\"",
];

const READABLE_WITH_TWO_DECISIONS: &[&str] = &[
    r#""$("p $(if ($a -and $b) { "x" })")""#,
    r#""$("p $(if ($a -and $b) { `"x`" })")""#,
    r#""$("p $(if ($a -and $b) { ""x"" })")""#,
    r#""$("p $(if ($a -and $b) { ``"x``" })")""#,
    r#""$("p $(if ($a -and $b) { ```"x```" })")""#,
    r#""$("p $(if ($a -and $b) { """"x"""" })")""#,
    r#""$(`"p $(if ($a -and $b) { "x" })`")""#,
    r#""$(`"p $(if ($a -and $b) { `"x`" })`")""#,
    r#""$(`"p $(if ($a -and $b) { ""x"" })`")""#,
    r#""$(`"p $(if ($a -and $b) { ``"x``" })`")""#,
    r#""$(`"p $(if ($a -and $b) { ```"x```" })`")""#,
    r#""$(`"p $(if ($a -and $b) { """"x"""" })`")""#,
    r#""$(""p $(if ($a -and $b) { `"x`" })"")""#,
    r#""$(""p $(if ($a -and $b) { ""x"" })"")""#,
    r#""$(""p $(if ($a -and $b) { ```"x```" })"")""#,
    "\"$(\u{201c}p $(if ($a -and $b) { \"x\" })\u{201c})\"",
    "\"$(\u{201c}p $(if ($a -and $b) { `\"x`\" })\u{201c})\"",
    "\"$(\u{201c}p $(if ($a -and $b) { ```\"x```\" })\u{201c})\"",
    r#""$("$("$(if ($a -or $b) { `"`"c`"`" })")")""#,
    r#""$(if ($a) { `"x`" } elseif ($b) { ""y"" } else { "z" })""#,
];

const UNREADABLE: &[&str] = &[
    r#""$(Get-B "a -and b``")""#,
    "\"$(Get-B \u{201c}a -and b``\")\"",
    r#""$(Get-B ``"a -and b")""#,
    r#""$(Get-B `""a -and b")""#,
    r#""$(Get-B """a -and b")""#,
    r#""$("a"b")""#,
    r#""$(x"y z)""#,
    r#""$("a""b")""#,
    r#""$(x""y z)""#,
    r#""$("a`"b")""#,
    r#""$(x`"y z)""#,
    "\"$(\"a\u{201c}b\")\"",
    "\"$(\"a`\u{201c}b\")\"",
    "\"$(x`\u{201c}y z)\"",
    "\"$(\"a\u{201d}\u{201d}b\")\"",
    "\"$(\"a\"\u{201d}b\")\"",
    r#""$($x -join "")""#,
    r#""$($x -replace "a","")""#,
    r#""$($x -replace 'a',"")""#,
    r#""$("")""#,
    r#""$(')')""#,
    r#""$('(')""#,
    r#""$(")")""#,
    r#""$(a `) b)""#,
    r#""$(a `( b)""#,
    r#""$(1 <# ) #>)""#,
    "\"$(1 # c )\n)\"",
    r#""$(cmd --% /c x)""#,
    r#""$(cmd --% /c `"x y`")""#,
    r#""$(1"#,
    r#""$("a)""#,
    r#""$(1 # c)""#,
    "\"$(1\n  # c (\n)\"",
];

#[test]
fn quotes_in_subexpressions_read_as_the_powershell_parser_reads_them() {
    let mut mismatches = Vec::new();
    for (sources, expected) in [
        (READABLE_WITHOUT_DECISIONS, 0),
        (READABLE_WITH_ONE_DECISION, 1),
        (READABLE_WITH_TWO_DECISIONS, 2),
    ] {
        for source in sources {
            let actual = decision_points(source);
            if !matches!(actual, Ok(points) if points == expected) {
                mismatches.push(format!("{source:?}: expected {expected}, got {actual:?}"));
            }
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

#[test]
fn subexpressions_that_the_powershell_parser_rejects_are_unparsable() {
    let readable: Vec<_> = UNREADABLE
        .iter()
        .filter(|source| !matches!(decision_points(source), Err(LowerError::Unparsable { .. })))
        .collect();
    assert!(readable.is_empty(), "{readable:#?}");
}

#[test]
fn code_in_a_nested_subexpression_keeps_its_line() {
    let source =
        "$text = \"a\n$(\n  # note `\"\n  Write-Output `\"$(\n    iex $x)`\"\n)\"\niex $y\n";
    let path = RepoPath::new("lines.ps1").expect("valid fixture path");
    let model = PowerShell.lower(&path, source, None).expect("readable");
    let lines: Vec<_> = model.hazard_lines.iter().map(|hit| hit.line).collect();
    assert_eq!(lines, [5, 7]);
}
