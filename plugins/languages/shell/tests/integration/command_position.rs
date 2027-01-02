use codeint_lang_shell::Shell;
use codeint_model::{FileModel, LanguagePlugin, RepoPath};

fn lower(path: &str, src: &str) -> FileModel {
    Shell
        .lower(&RepoPath::new(path).unwrap(), src, None)
        .unwrap_or_else(|err| panic!("expected {src} to lower cleanly: {err}"))
}

fn scores(path: &str, src: &str) -> Vec<(Option<String>, u32, u32)> {
    lower(path, src)
        .functions
        .into_iter()
        .map(|f| (f.name, f.decision_points, f.cognitive_complexity))
        .collect()
}

fn named(name: &str, decisions: u32, cognitive: u32) -> (Option<String>, u32, u32) {
    (Some(name.to_owned()), decisions, cognitive)
}

fn hazard_rules(path: &str, src: &str) -> Vec<String> {
    lower(path, src)
        .hazard_lines
        .iter()
        .map(|hazard| hazard.rule.to_string())
        .collect()
}

#[test]
fn a_keyword_after_a_brace_argument_is_an_argument() {
    assert_eq!(
        scores("brace.sh", "f() { echo { if; }\n"),
        [named("f", 0, 0)]
    );
    let src = "#!/bin/sh\nset -eu\nf() { echo { [[; }\n";
    assert_eq!(hazard_rules("brace.sh", src), Vec::<String>::new());
}

#[test]
fn a_case_pattern_that_looks_like_a_keyword_adds_no_complexity() {
    for path in ["pattern.sh", "pattern.bash", "pattern.zsh"] {
        let src = "f() {\n  case $1 in\n    case)\n      if true; then echo hi; fi ;;\n  esac\n}\n";
        assert_eq!(scores(path, src), [named("f", 2, 3)], "{path}");
        let src = "f() {\n  case $1 in\n    a|if) echo ok ;;\n  esac\n}\n";
        assert_eq!(scores(path, src), [named("f", 1, 1)], "{path}");
    }
    for path in ["pattern.bash", "pattern.zsh"] {
        let src = "f() {\n  case $1 in \\(|if) echo ok ;; esac\n}\n";
        assert_eq!(scores(path, src), [named("f", 1, 1)], "{path}");
    }
}

#[test]
fn the_arguments_of_a_nameless_function_are_not_arguments_of_its_last_command() {
    let header = "#!/usr/bin/env zsh\nset -euo pipefail\n";
    let src = format!("{header}() {{ eval echo ok }} \"$user_input\"\n");
    assert_eq!(hazard_rules("args.zsh", &src), Vec::<String>::new());
    let src = format!("{header}() {{ eval \"$user_input\" }} ok\n");
    assert_eq!(hazard_rules("args.zsh", &src), ["eval-with-variable"]);
}

#[test]
fn a_command_after_a_zsh_short_form_header_is_in_command_position() {
    assert_eq!(
        scores(
            "short.zsh",
            "outer() { repeat 2 () { [[ -n $1 ]] && print hi; } }\n"
        ),
        [named("outer", 0, 0), (None, 1, 1)]
    );
    for header in ["for i (1 2)", "if (true)", "while (false)"] {
        let found = scores("short.zsh", &format!("{header} () {{ echo ok; }}\n"));
        assert!(
            found.iter().any(|(name, ..)| name.is_none()),
            "{header}: {found:?}"
        );
    }
    assert_eq!(
        scores("short.zsh", "() repeat 2 if true; then echo ok; fi\n"),
        [(None, 1, 1)]
    );
}

#[test]
fn the_command_of_a_coprocess_keeps_its_arguments() {
    assert_eq!(
        scores("coproc.bash", "foo() { coproc echo foo; }\n"),
        [named("foo", 0, 0)]
    );
    assert_eq!(
        scores(
            "coproc.bash",
            "f() {\n  coproc NAME { if true; then echo; fi; }\n}\n"
        ),
        [named("f", 1, 1)]
    );
    assert_eq!(
        scores("coproc.sh", "coproc echo select\n"),
        [named("<script>", 0, 0)]
    );
    assert!(scores("coproc.sh", "coproc echo case\nf() (echo ok)\n").contains(&named("f", 0, 0)));
}

#[test]
fn the_last_command_of_a_group_keeps_the_operator_after_the_group() {
    let header = "#!/usr/bin/env zsh\nset -uo pipefail\n";
    for group in ["{ cd x }", "() { cd x }"] {
        let src = format!("{header}{group} || exit\n");
        assert!(
            !hazard_rules("group.zsh", &src).contains(&"unchecked-cd".to_owned()),
            "{group}"
        );
        let src = format!("{header}{group}\necho done\n");
        assert!(
            hazard_rules("group.zsh", &src).contains(&"unchecked-cd".to_owned()),
            "{group}"
        );
    }
}

#[test]
fn a_pipeline_does_not_reach_into_another_block_body() {
    let pipes_download = |path: &str, line: &str| {
        hazard_rules(path, &format!("set -euo pipefail\n{line}\n"))
            .contains(&"pipe-download-to-shell".to_owned())
    };
    assert!(!pipes_download("pipe.zsh", "{ curl url } always { sh }"));
    assert!(!pipes_download(
        "pipe.bash",
        "curl url | function f { sh; }"
    ));
    assert!(pipes_download("pipe.zsh", "{ curl url } | sh"));
    assert!(pipes_download("pipe.bash", "curl url | { sh; }"));
}
