use crate::lexer::scan;

use super::parse_commands;

#[test]
fn parses_inline_command_after_close_paren_else() {
    let src = "@echo off\nsetlocal\nif exist a.txt (\n  echo yes\n) else del /f /q %DIR%\n";
    let lexed = scan(src).expect("valid batch");
    let parsed = parse_commands(&lexed.tokens);
    let heads: Vec<&str> = parsed
        .commands
        .iter()
        .map(|cmd| lexed.tokens[cmd.cmd_idx].text.as_str())
        .collect();
    assert_eq!(heads, vec!["echo", "setlocal", "echo", "del"]);
    let del_cmd = parsed.commands.last().expect("del command");
    let del_args: Vec<&str> = del_cmd
        .arg_indices
        .iter()
        .map(|&idx| lexed.tokens[idx].text.as_str())
        .collect();
    assert_eq!(del_args, vec!["/f", "/q", "%DIR%"]);
}
