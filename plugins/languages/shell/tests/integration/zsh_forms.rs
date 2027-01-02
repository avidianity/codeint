use codeint_lang_shell::Shell;
use codeint_model::{LanguagePlugin, RepoPath};

type Shape = (Option<String>, u32, u32, u32);

fn shapes(path: &str, src: &str) -> Vec<Shape> {
    Shell
        .lower(&RepoPath::new(path).unwrap(), src, None)
        .unwrap_or_else(|err| panic!("expected {src} to lower cleanly: {err}"))
        .functions
        .into_iter()
        .map(|f| (f.name, f.line, f.end_line, f.decision_points))
        .collect()
}

fn named(name: &str, first: u32, last: u32, decisions: u32) -> Shape {
    (Some(name.to_owned()), first, last, decisions)
}

fn assert_outer_keeps_its_end(path: &str, form: &str, form_decisions: u32) {
    let src =
        format!("outer() {{\n{form}\necho z\n[[ -n $1 ]] && echo q\n}}\nafter() {{ echo; }}\n");
    let last = form.matches('\n').count() as u32 + 5;
    let found: Vec<Shape> = shapes(path, &src)
        .into_iter()
        .filter(|(name, ..)| !matches!(name.as_deref(), None | Some("inner")))
        .collect();
    assert_eq!(
        found,
        [
            named("outer", 1, last, form_decisions + 1),
            named("after", last + 1, last + 1, 0),
        ],
        "{form}"
    );
}

fn assert_owns_whole_text(path: &str, name: Option<&str>, definition: &str, decisions: u32) {
    let last = definition.matches('\n').count() as u32 + 1;
    assert_eq!(
        shapes(path, &format!("{definition}\nafter() {{ echo; }}\n")),
        [
            (name.map(str::to_owned), 1, last, decisions),
            named("after", last + 1, last + 1, 0),
        ],
        "{definition}"
    );
}

fn counted_forms(table: &str) -> impl Iterator<Item = (&str, u32)> {
    table.trim().split("\n\n").map(|entry| {
        let (decisions, form) = entry.split_once(": ").unwrap();
        (form, decisions.parse().unwrap())
    })
}

fn assert_outer_keeps_its_end_around(path: &str, table: &str) {
    for (form, decisions) in counted_forms(table) {
        assert_outer_keeps_its_end(path, form, decisions);
    }
}

#[test]
fn an_alternate_loop_body_does_not_end_the_function_around_it() {
    assert_outer_keeps_its_end_around(
        "loop.zsh",
        r##"
2: for x (a b) {
[[ -n $x ]] && echo hi
}

1: for x y (a b) { echo }

1: for x (
case {
) { echo }

1: for x (
if {
) { echo }

1: for x { echo }

1: for x in a b; { echo }

1: for x in a b
{ echo }

1: for ((i = 0; i < 2; i++)) { echo }

1: for x (a b) for y (c d) { echo }

1: for x (a b) echo {

0: foreach x (a b)
echo {
end

1: select x (a b) { echo }

1: select x in a b; { echo }

1: while [[ -n $x ]] { echo }

1: while (true) { echo }

1: until (( x )) { echo }

0: repeat 3 { echo }

0: repeat $x { echo }

0: repeat 3 echo {
"##,
    );
}

#[test]
fn an_alternate_condition_or_group_does_not_end_the_function_around_it() {
    assert_outer_keeps_its_end_around(
        "condition.zsh",
        r##"
1: if (true) {
echo hi
}

1: if { true } { echo }

1: if ! { true } { echo }

1: if [[ -n $x ]] { echo } else { echo }

1: if [[ -n $x ]] { echo } else
{ echo }

2: if [[ -n $x ]] && (true) { echo }

2: if [[ $x = (#i)a* ]] && (( x )) { echo }

1: if [[ -n $x ]] echo {

1: if (true) then echo; fi

0: { echo } always { echo }

0: { echo } always
{ echo }

0: > /dev/null { echo }

0: () { echo } {

0: diff =( { echo } ) {

0: echo *(N) {
"##,
    );
}

#[test]
fn an_alternate_case_does_not_end_the_function_around_it() {
    assert_outer_keeps_its_end_around(
        "case.zsh",
        r##"
2: case $x {
a) echo ;;
(b) { echo } ;;
*) echo
}

3: case $x
{ a) echo ;& b) echo ;| c) echo }

1: case $x { a) echo ;; }

1: case $x in {) echo ;; esac
"##,
    );
}

#[test]
fn a_function_header_that_has_no_plain_name_still_opens_a_body() {
    assert_outer_keeps_its_end_around(
        "header.zsh",
        r##"
0: w_${1}() { :; echo hi }

0: "w $1"() { echo }

0: a b () { echo }

0: a-$1()
{ echo }

0: function a b { echo }

0: function w_$1 { echo }

0: function w_$1 () { echo }

0: inner() > /dev/null { echo }

0: function inner; { echo }
"##,
    );
}

#[test]
fn a_brace_that_touches_a_word_is_still_a_brace_in_zsh() {
    assert_outer_keeps_its_end_around(
        "touch.zsh",
        r##"
1: if [[ -n $x ]] {echo hi }

1: if [[ -n $x ]] { echo hi}

1: if [[ -n $x ]] {echo ${x}}

1: if [[ -n $x ]] { echo {a,b}}

1: if [[ -n $x ]] { echo a}b }

1: if [[ -n $x ]] {}
"##,
    );
}

#[test]
fn braces_and_groups_inside_a_word_do_not_end_the_function_around_them() {
    assert_outer_keeps_its_end_around(
        "words.zsh",
        r##"
0: local reset=${RESET:-%{%f%k%b%}}

0: files=(
{/opt,/usr}/lib/*(#q-.N)
{/opt,/usr}/share/*(N)
)

0: files=( $1(#qmw+1N) )
local -a more=( {,/opt}/etc/*(.N) )
"##,
    );
}

#[test]
fn pattern_group_after_a_comparison_is_one_word() {
    assert_outer_keeps_its_end_around(
        "groups.zsh",
        r##"
1: [[ $1 == (a|b)# ]] && {
echo yes
}

1: [[ $1 == ((a|b)#) ]] && {
echo yes
}

1: [[ $1 == x(a|b)# ]] && {
echo yes
}

1: echo x(a|b)#y && {
echo yes
}

1: [[ $1 = (if|for|while) ]] && echo yes

1: [[ ($1 == a)# note
]] && echo yes
"##,
    );
}

#[test]
fn bash_block_forms_do_not_end_the_function_around_them() {
    assert_outer_keeps_its_end_around(
        "forms.bash",
        r##"
1: for ((i = 0; i < 2; i++)) { echo; }

1: for x in a b; { echo; }

1: select x in a b; { echo; }

0: coproc worker { echo; }

0: time -p { echo; }

2: case $x in }) echo ;; {) echo ;; esac

0: { (echo) }

0: w_$1 () { echo; }

0: echo }

1: [[ $x =~ ^(#|a)$ ]] && { echo; }
"##,
    );
}

#[test]
fn a_nameless_function_owns_its_whole_short_form_body() {
    for (body, decisions) in counted_forms(
        r##"
1: repeat 3 {
[[ -n x ]] && echo hi
}

0: repeat 2 echo a

0: repeat 2 do
echo
done

1: for x (a b) echo $x

2: for x (a b) [[ -n $x ]] && echo $x

1: for x (a b) {
echo $x
}

1: for x {
echo $x
}

1: for x in a b; echo $x

1: for x
in a b
do
echo
done

1: for ((i = 0; i < 2; i++)) echo $i

0: foreach x (a b)
echo $x
end

1: select x (a b) echo $x

1: while (( x )) echo $x

1: until [[ -n $x ]] {
echo
}

2: while [[ -n $x ]]; do
if (true) echo
done

1: if [[ -n $x ]] echo $x

1: if [[ -n $x ]] {
echo
} else {
echo
}

1: if [[ -n $x ]] {
echo
} else echo; fi

2: if (true); then
if (true) { echo }
fi

2: case $x {
a) echo ;;
b) echo
}

1: case $x in
a) echo ;;
esac

0: time echo | cat

0: > /dev/null { echo }

0: echo *(N) a

0: {}
"##,
    ) {
        assert_owns_whole_text("nameless.zsh", None, &format!("() {body}"), decisions);
    }
}

#[test]
fn a_named_function_owns_its_whole_short_form_body() {
    for (definition, decisions) in counted_forms(
        r##"
1: short() for x (a b) echo $x

1: short() repeat 3 {
[[ -n x ]] && echo hi
}

1: function short () [[ -n $1 ]] && echo hi

0: function short
echo hi | cat

0: short() {echo hi}

0: short() {}
"##,
    ) {
        assert_owns_whole_text("named.zsh", Some("short"), definition, decisions);
    }
}

#[test]
fn a_simple_command_is_not_a_function_body_outside_zsh() {
    assert_eq!(
        shapes("simple.bash", "short() echo hi\n"),
        [named("<script>", 1, 1, 0)]
    );
}

#[test]
fn wildcard_after_a_blank_in_a_case_pattern_is_not_the_default_branch() {
    assert_outer_keeps_its_end_around(
        "wildcards.zsh",
        r##"
1: case $1 in
(x *) echo ;;
esac

1: case $1 in
(''(x|y) *) echo ;;
esac

0: case $1 in
(x|*) echo ;;
esac

0: case $1 in
(*) echo ;;
esac
"##,
    );
}
