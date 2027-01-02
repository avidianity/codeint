use codeint_lang_shell::Shell;
use codeint_model::{LanguagePlugin, RepoPath};

fn assert_decisions(path: &str, src: &str, expected: &[(&str, u32)]) {
    let model = Shell
        .lower(&RepoPath::new(path).unwrap(), src, None)
        .unwrap_or_else(|err| panic!("expected {path} to lower cleanly: {err}"));
    let actual: Vec<(&str, u32)> = model
        .functions
        .iter()
        .map(|f| (f.name.as_deref().unwrap_or_default(), f.decision_points))
        .collect();
    assert_eq!(actual, expected);
}

macro_rules! decision_cases {
    ($($name:ident: $path:literal, $src:literal => $expected:expr;)+) => {
        $(
            #[test]
            fn $name() {
                assert_decisions($path, $src, $expected);
            }
        )+
    };
}

decision_cases! {
    case_branch_body_starts_a_command_so_its_keywords_count: "route.bash", "\
#!/usr/bin/env bash
route() {
    case \"$1\" in
        start) if [ -n \"$2\" ]; then echo go; fi ;;
        *) while read -r line; do echo \"$line\"; done ;;
    esac
}
"
        => &[("route", 3)];

    case_branch_body_can_define_a_function: "install.bash", "\
#!/usr/bin/env bash
case \"$1\" in
    install) function do_install() {
        if [ -d /opt/demo ]; then echo present; fi
    } ;;
esac
"
        => &[("<script>", 1), ("do_install", 1)];

    array_literal_words_are_not_reserved_words: "words.bash", "\
#!/usr/bin/env bash
words=( if then for while until select do done )
count() {
    local list=(case esac
        for while)
    echo \"${#list[@]}\"
}
"
        => &[("<script>", 0), ("count", 0)];

    arithmetic_for_header_is_arithmetic_not_a_heredoc: "shift.bash", "\
#!/usr/bin/env bash
shift_loop() {
    for (( i = 1; i < 64 && i > 0; i = i << 1 )); do
        echo \"$i\"
    done
}
"
        => &[("shift_loop", 2)];

    bare_brace_inside_parameter_expansion_does_not_nest: "strip.sh", "\
#!/bin/sh
strip() {
    tail=${1#*{}
    if [ -n \"$tail\" ]; then echo \"$tail\"; fi
}
"
        => &[("strip", 1)];

    zsh_closing_brace_ends_a_function_without_a_separator: "greet.zsh", "\
#!/usr/bin/env zsh
greet() { print -r -- \"hi $1\" }
check() { [[ -n $1 ]] && print ok }
"
        => &[("greet", 0), ("check", 1)];

    single_quote_inside_double_quoted_parameter_expansion_is_literal: "quotes.zsh", "\
#!/usr/bin/env zsh
count_quotes() {
    local singles=\"${1//[^']}\"
    if [[ -n $singles ]]; then print -r -- \"${#singles}\"; fi
}
"
        => &[("count_quotes", 1)];

    single_quotes_inside_double_quoted_bash_pattern_removal_still_quote: "rest.bash", "\
#!/usr/bin/env bash
rest=\"${payload%%'\"name\"'*}${payload#*'\"'}\"
if [ -n \"$rest\" ]; then echo \"$rest\"; fi
"
        => &[("<script>", 1)];

    case_pattern_parens_do_not_close_a_subshell_function_body: "probe.bash", "\
#!/usr/bin/env bash
probe() (
    case \"$1\" in
        6 | 7) echo low ;;
        (8) echo high ;;
        *) echo other ;;
    esac
    if [ -n \"$2\" ]; then echo \"$2\"; fi
)
"
        => &[("probe", 3)];

    closing_brace_right_after_a_compound_command_ends_the_function: "digits.sh", "\
#!/bin/sh
is_digit() { case \"$1\" in [0-9]) return 0 ;; *) return 1 ;; esac }
is_dir() { if [ -d \"$1\" ]; then return 0; fi }
after() { echo done; }
"
        => &[("is_digit", 1), ("is_dir", 1), ("after", 0)];

    dollar_double_paren_that_is_not_arithmetic_is_a_command_substitution: "summary.bash", "\
#!/usr/bin/env bash
summary() {
    local lines=$((git status --porcelain 2> /dev/null ||
        git status) | sort)
    if [ -n \"$lines\" ]; then echo \"$lines\"; fi
}
"
        => &[("summary", 2)];

    zsh_nameless_function_counts_as_a_function: "greet.zsh", "\
#!/usr/bin/env zsh
() { if [[ -n $1 ]]; then echo \"$1\"; fi } hello
"
        => &[("", 1), ("<script>", 0)];

    zsh_nameless_functions_take_every_header_and_body_form: "forms.zsh", "\
#!/usr/bin/env zsh
function { [[ -n $1 ]] && echo \"$1\" } one
function () { [[ -n $1 ]] && echo \"$1\" } two
()
{
    [[ -n $1 ]] && echo \"$1\"
} three
() ( [[ -n $1 ]] && echo \"$1\" ) four
() if [[ -n x ]]; then echo five; fi
"
        => &[("", 1), ("<script>", 0), ("", 1), ("", 1), ("", 1), ("", 1)];

    zsh_nameless_functions_nest_in_functions: "nest.zsh", "\
#!/usr/bin/env zsh
outer() {
    function {
        if [[ -n $1 ]]; then echo \"$1\"; fi
    } \"$1\"
    [[ -n $2 ]] && () { [[ -n $1 ]] || echo none; } \"$2\"
}
after() { echo done }
"
        => &[("outer", 1), ("", 1), ("", 1), ("after", 0)];

    zsh_subshells_and_arrays_are_not_nameless_functions: "plain.zsh", "\
#!/usr/bin/env zsh
( echo sub )
( )
{ echo group; }
typeset -a empty words
empty=()
{ echo \"$empty\"; }
words=( *(N) *(.N) )
named() { echo named }
"
        => &[("<script>", 0), ("named", 0)];

    empty_parens_outside_zsh_are_not_a_nameless_function: "plain.bash", "\
#!/usr/bin/env bash
() { echo \"$1\"; }
"
        => &[("<script>", 0)];

    zsh_case_pattern_group_with_escaped_parens_is_one_pattern: "prompt.zsh", "\
#!/usr/bin/env zsh
render() {
    case \"$1\" in
        *(\\$\\(info\\)|\\`info\\`)*) echo old ;;
        \\(*\\)) echo wrapped ;;
        *) echo new ;;
    esac
}
after() { [[ -n $1 ]] && echo \"$1\" }
"
        => &[("render", 2), ("after", 1)];

    zsh_case_pattern_can_start_with_a_group: "leading.zsh", "\
#!/usr/bin/env zsh
lead() {
    case \"$1\" in
        (\\(|\\))*) echo paren ;;
        ((a|b)) echo nested ;;
        (c|d) | e) echo listed ;;
        (f|g)|(h|i)) echo groups ;;
        (j | k) (echo opener) ;;
        (*) echo other ;;
    esac
}
after() { [[ -n $1 ]] && echo \"$1\" }
"
        => &[("lead", 5), ("after", 1)];

    bash_extended_glob_group_does_not_close_a_case_pattern: "extglob.bash", "\
#!/usr/bin/env bash
shopt -s extglob
pick() {
    case \"$1\" in
        @(\\(|\\))) echo paren ;;
        (@(a|b)*) (echo listed) ;;
        (c)echo opener ;;
        *) echo other ;;
    esac
}
after() { [ -n \"$1\" ] && echo \"$1\"; }
"
        => &[("<script>", 0), ("pick", 3), ("after", 1)];

    function_defined_after_a_grouped_case_pattern_is_found: "define.zsh", "\
#!/usr/bin/env zsh
case \"$1\" in
    *(\\(|\\))*) helper() { [[ -n $1 ]] && echo \"$1\" } ;;
esac
"
        => &[("<script>", 1), ("helper", 1)];

    zsh_nameless_function_with_simple_command_body_counts_as_a_function: "simple_anon.zsh", "\
#!/usr/bin/env zsh
outer() { () echo hello; }
outer_cond() { () [[ -n $1 ]]; }
outer_and() { () [[ -n $1 && -n $2 ]] && echo ok; }
outer_pipe() { () echo a | cat; }
outer_nospace_brace() { () echo a }
outer_arith() { () (( x > 0 && y > 0 )); }
outer_kw() { function () echo hello; }
outer_not_anon() { function echo hello; }
"
        => &[
            ("outer", 0),
            ("", 0),
            ("outer_cond", 0),
            ("", 0),
            ("outer_and", 1),
            ("", 1),
            ("outer_pipe", 0),
            ("", 0),
            ("outer_nospace_brace", 0),
            ("", 0),
            ("outer_arith", 0),
            ("", 1),
            ("outer_kw", 0),
            ("", 0),
            ("outer_not_anon", 0),
        ];

    zsh_top_level_nameless_function_with_simple_command_body: "top_simple.zsh", "\
#!/usr/bin/env zsh
() echo hello
"
        => &[("", 0)];

    bash_empty_parens_before_simple_command_is_not_a_nameless_function: "simple_anon.bash", "\
#!/usr/bin/env bash
() echo hello
"
        => &[("<script>", 0)];

    zsh_nameless_function_in_command_substitution: "sub_anon.zsh", "\
#!/usr/bin/env zsh
outer() { echo \"$( () { echo hello; } )\"; }
"
        => &[("outer", 0), ("", 0)];

    top_level_command_substitution_function_keeps_script_and_decisions_separate: "top_sub.bash", "\
#!/usr/bin/env bash
echo \"$( inner() { if [ -n \"$1\" ]; then echo hi; fi; }; inner )\"
"
        => &[("inner", 1), ("<script>", 0)];

    function_word_as_argument_before_brace_does_not_open_a_block: "fn_arg.zsh", "\
#!/usr/bin/env zsh
outer() { echo function {; }
with_name() { echo function inner {; }
after() { echo ok; }
"
        => &[("outer", 0), ("with_name", 0), ("after", 0)];

    function_word_as_argument_before_brace_in_bash: "fn_arg.bash", "\
#!/usr/bin/env bash
outer() { echo function {; }
with_name() { echo function inner {; }
real_nested() { function inner { echo hi; }; }
"
        => &[("outer", 0), ("with_name", 0), ("real_nested", 0), ("inner", 0)];

    zsh_case_terminators_semicolon_pipe_and_fallthrough: "case_terms.zsh", "\
#!/usr/bin/env zsh
case \"$1\" in
    x) echo x ;|
    *(\\(|\\))*) helper_pipe() { echo yes; } ;&
    y) helper_fall() { echo y; } ;;
esac
"
        => &[("<script>", 3), ("helper_pipe", 0), ("helper_fall", 0)];

    bash_case_terminators_double_semi_amp_and_fallthrough: "case_terms.bash", "\
#!/usr/bin/env bash
case \"$1\" in
    x) echo x ;;&
    @(\\(|\\))) helper_test() { echo yes; } ;&
    y) helper_fall() { echo y; } ;;
esac
"
        => &[("<script>", 3), ("helper_test", 0), ("helper_fall", 0)];

    bash_does_not_treat_zsh_semicolon_pipe_as_case_terminator: "not_zsh_term.bash", "\
#!/usr/bin/env bash
case \"$1\" in
    x) echo x ;|
    y) echo y ;;
esac
"
        => &[("<script>", 1)];

    zsh_does_not_treat_bash_double_semi_amp_as_case_terminator: "not_bash_term.zsh", "\
#!/usr/bin/env zsh
case \"$1\" in
    x) echo x ;;&
    y) echo y ;;
esac
"
        => &[("<script>", 1)];

    posix_sh_reads_only_the_fallthrough_terminator_beside_the_branch_end: "not_posix_terms.sh", "\
#!/bin/sh
case \"$1\" in
    a) echo a ;&
    b) echo b ;;
esac
case \"$1\" in
    c) echo c ;;&
    d) echo d ;;
esac
case \"$1\" in
    e) echo e ;|
    f) echo f ;;
esac
"
        => &[("<script>", 4)];
}

#[test]
fn posix_sh_fallthrough_branch_keeps_the_next_pattern_and_its_body() {
    let src = "\
#!/bin/sh
f() {
case $1 in
 a) echo a ;&
 *) if true; then echo; fi ;;
esac
}
";
    let model = Shell
        .lower(&RepoPath::new("fallthrough.sh").unwrap(), src, None)
        .expect("a fallthrough branch lowers cleanly");
    let summary: Vec<(Option<&str>, u32, u32)> = model
        .functions
        .iter()
        .map(|f| (f.name.as_deref(), f.decision_points, f.cognitive_complexity))
        .collect();
    assert_eq!(summary, [(Some("f"), 2, 3)]);
}

#[test]
fn named_and_nested_functions_in_command_substitutions_keep_line_numbers_and_spans() {
    let src = "\
#!/usr/bin/env zsh
outer() {
    echo \"$(
        inner() {
            echo \"$(
                deep() {
                    if [[ -n $1 ]]; then echo hi; fi
                }
                deep x
            )\"
        }
        if [[ -n $1 ]]; then inner; fi
    )\"
}
";
    let lowered = codeint_model::lower_with_spans(
        &Shell,
        &RepoPath::new("nested_sub.zsh").unwrap(),
        src,
        None,
    )
    .expect("nested command substitution lowers cleanly");
    let summary: Vec<(&str, u32, u32, u32, u32)> = lowered
        .model
        .functions
        .iter()
        .map(|f| {
            (
                f.name.as_deref().unwrap_or_default(),
                f.line,
                f.end_line,
                f.source_lines,
                f.decision_points,
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            ("outer", 2, 14, 5, 1),
            ("inner", 4, 11, 5, 0),
            ("deep", 6, 8, 3, 1),
        ]
    );
    let token_lines: Vec<(u32, u32)> = lowered
        .function_token_spans
        .iter()
        .map(|span| {
            let range = span.expect("every function has a token span");
            (
                lowered.model.tokens[range.start].line,
                lowered.model.tokens[range.end - 1].line,
            )
        })
        .collect();
    assert_eq!(token_lines, [(2, 14), (4, 11), (6, 8)]);
}
