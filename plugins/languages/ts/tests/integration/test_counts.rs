use codeint_lang_ts::TypeScriptAndJavaScript;
use codeint_model::{ProjectPolicy, RepoPath, TestCounts};

fn counts(path: &str, text: &str) -> Option<TestCounts> {
    let path = RepoPath::new(path).expect("valid path");
    TypeScriptAndJavaScript.count_tests(&path, text)
}

fn assert_counts(sources: &[&str], test_cases: usize, assertions: usize) {
    for source in sources {
        let found = counts("a.test.ts", source).expect("the source parses");
        assert_eq!(
            (found.test_cases, found.assertions),
            (test_cases, assertions),
            "{source}"
        );
    }
}

#[test]
fn counts_each_running_case_once() {
    assert_counts(
        &[
            "it('a', () => {});",
            "test<Context>('a', () => {});",
            "specify('a', () => {});",
            "it.each([1, 2])('a', () => {});",
            "it.each`n\n${1}`('a', () => {});",
            "it.for([1, 2])('a', () => {});",
            "test.concurrent('a', () => {});",
            "test.sequential('a', () => {});",
            "test.only('a', () => {});",
            "test\n  .concurrent\n  .each([1])('a', () => {});",
            "describe.each([1])('group', () => { it('a', () => {}); });",
        ],
        1,
        0,
    );
}

#[test]
fn does_not_count_cases_that_may_not_run_or_other_calls() {
    assert_counts(
        &[
            "it.skip('a', () => {});",
            "it.skip.each([1])('a', () => {});",
            "it.todo('a');",
            "it.skipIf(slow)('a', () => {});",
            "it.fails('a', () => {});",
            "xit('a', () => {});",
            "it.each([1, 2]);",
            "const run = test.extend({});",
            "/a/.test('a');",
            "// it('a', () => {});",
            "const text = \"it('a')\";",
            "expect.assertions(1);",
            "const shape = expect.objectContaining({});",
        ],
        0,
        0,
    );
}

#[test]
fn counts_each_assertion_once() {
    assert_counts(
        &[
            "expect(a).toBe(1);",
            "await expect(a).resolves.not.toBe(1);",
            "expect.soft(a).toBe(1);",
            "expect<number>(a).toBe(1);",
            "assert(a);",
            "assert.equal(a, 1);",
            "assert.strict.equal(a, 1);",
            "[a].forEach(assert.ok);",
            "const check = assert.strict.ok;",
        ],
        0,
        1,
    );
}

#[test]
fn finds_the_line_of_each_focus_modifier() {
    for (source, focus_lines) in [
        ("it.only('a', () => {});", vec![1]),
        ("it.only<object>('a', () => {});", vec![1]),
        ("it.only.each([1])('a', () => {});", vec![1]),
        ("it.only.each`n\n${1}`('a', () => {});", vec![1]),
        ("it.concurrent.only.for([1])('a', () => {});", vec![1]),
        ("it\n  .only\n  ('a', () => {});", vec![2]),
        ("describe.only.each([1])('g', () => {});", vec![1]),
        (
            "describe.only('g', () => {\n  it.only('a', () => {});\n});",
            vec![1, 2],
        ),
        ("describe['only']('g', () => {});", vec![1]),
        ("(describe.only)('g', () => {});", vec![1]),
        ("describe.only!('g', () => {});", vec![1]),
        ("schema.only<string>('x');", vec![]),
        ("it('only', () => { read(options.only); });", vec![]),
        ("// it.only('a')\nconst text = \"it.only('a')\";", vec![]),
    ] {
        let found = counts("a.test.ts", source).expect("the source parses");
        assert_eq!(found.focus_lines, focus_lines, "{source}");
    }
}

#[test]
fn leaves_files_it_cannot_parse_to_the_caller() {
    assert_eq!(counts("a.test.ts", "const = ;"), None);
    assert_eq!(counts("a.vue", "<script>it('a')</script>"), None);
    assert_eq!(counts("a.rs", "it('a')"), None);
}
