use crate::lexer::scan;

use super::extract;

#[test]
fn logical_chain_runs_score_cognitive_transitions_and_all_cyclomatic_decisions() {
    let src = "@echo off\nsetlocal\ncmd1 && cmd2 && cmd3 || cmd4\n";
    let lexed = scan(src).expect("valid batch");
    let extracted = extract(&lexed.tokens, &lexed.code_lines);
    assert_eq!(extracted.functions.len(), 1);
    let script = &extracted.functions[0];
    assert_eq!(script.name.as_deref(), Some("<script>"));
    assert_eq!(script.decision_points, 3);
    assert_eq!(script.cognitive_complexity, 2);
}

#[test]
fn duplicate_subroutine_label_uses_first_declaration_only() {
    let src = "@echo off\nsetlocal\ncall :Work\ngoto :eof\n:Work\necho first\ngoto :eof\n:Work\necho unreachable\ngoto :eof\n";
    let lexed = scan(src).expect("valid batch");
    let extracted = extract(&lexed.tokens, &lexed.code_lines);
    let work_fns: Vec<_> = extracted
        .functions
        .iter()
        .filter(|f| f.name.as_deref() == Some(":Work"))
        .collect();
    assert_eq!(work_fns.len(), 1);
    assert_eq!((work_fns[0].line, work_fns[0].end_line), (5, 7));
}

#[test]
fn echo_else_does_not_add_cognitive_complexity() {
    let src = "@echo off\nsetlocal\necho else\n";
    let lexed = scan(src).expect("valid batch");
    let extracted = extract(&lexed.tokens, &lexed.code_lines);
    assert_eq!(extracted.functions.len(), 1);
    assert_eq!(extracted.functions[0].cognitive_complexity, 0);
}

fn extract_subroutine(src: &str, name: &str) -> codeint_model::language::Function {
    let lexed = scan(src).expect("valid batch");
    let extracted = extract(&lexed.tokens, &lexed.code_lines);
    extracted
        .functions
        .into_iter()
        .find(|f| f.name.as_deref() == Some(name))
        .unwrap_or_else(|| panic!("missing subroutine {name}"))
}

#[test]
fn depth_zero_else_exit_does_not_end_subroutine_early() {
    let src = "\
@echo off
setlocal
call :Work
goto :eof
:Work
if exist ok.txt (
  echo ok
) else exit /b 1
echo still inside
goto :eof
";
    let work = extract_subroutine(src, ":Work");
    assert_eq!((work.line, work.end_line), (5, 10));
}

#[test]
fn glued_call_and_goto_eof_extract_subroutine_and_if_i_counts_decision() {
    let src = "\
@echo off
setlocal
call:Work
goto:eof
:Work
if/i \"%A%\"==\"yes\" echo yes
goto:eof
";
    let work = extract_subroutine(src, ":Work");
    assert_eq!((work.line, work.end_line), (5, 7));
    assert_eq!(work.decision_points, 1);
}
