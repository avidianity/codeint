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
            (found.test_cases(None), found.assertions),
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
            "new test('a', () => {});",
            "(it.each([1]))('a', () => {});",
            "it('a', { skip: slow }, () => {});",
            "it('a', { 'returns one': () => {} });",
            "test('a', macro, { fails: true });",
            "test(macro, { todo: 'x' }, helper);",
            "it('a', { skip: true, ...overrides }, () => {});",
            "it('a', { skip: true, [key]: false }, () => {});",
            "test('a').with([1]).run(() => {});",
            "class A { @(test('a')) method() {} }",
            "describe.skipIf(slow)('group', () => { it('a', () => {}); });",
            "context.run({ skip: 10 }, () => { it('a', () => {}); });",
            "suite.addBatch({ todo: 1 }, () => { it('a', () => {}); });",
        ],
        1,
        0,
    );
}

#[test]
fn does_not_count_stopped_cases_or_other_calls() {
    assert_counts(
        &[
            "it.skip('a', () => {});",
            "it.skip.each([1])('a', () => {});",
            "it.todo('a');",
            "it.skipIf(slow)('a', () => {});",
            "it.fails('a', () => {});",
            "xit('a', () => {});",
            "it.each([1, 2]);",
            "it('a');",
            "it('a' + kind);",
            "it('a', { timeout: 1000 });",
            "it('a', { skip: true }, () => {});",
            "it(name, { skip: true }, () => {});",
            "it.each([...[]])('a', () => {});",
            "describe('group', { skip: true }, () => { it('a', () => {}); });",
            "test.describe.skip('group', () => { test('a', () => {}); });",
            "describe.if(slow)('group', { skip: true }, () => { it('a', () => {}); });",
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
        ("it('a', { only: true }, () => {});", vec![1]),
        ("it('a', {\n  only: true,\n}, () => {});", vec![2]),
        ("it.runIf(slow)('a', { only: true }, () => {});", vec![1]),
        (
            "describe.runIf(slow)('g', { only: true }, () => {});",
            vec![1],
        ),
        ("test.describe('g', { only: true }, () => {});", vec![1]),
        ("it('a', { only: slow }, () => {});", vec![]),
        ("test('a', macro, { only: true });", vec![]),
        ("test.only.failing('a', () => {});", vec![1]),
        ("test.only.prop([text])('a', () => {});", vec![1]),
        ("test.extend({}).only.each([1])('a', () => {});", vec![1]),
        ("describe.if(slow)('g', { only: true }, () => {});", vec![1]),
        ("context.test('a', { only: true }, () => {});", vec![1]),
        ("describe.only.shuffle('g', () => {});", vec![1]),
        ("describe.only.parallel('g', () => {});", vec![1]),
        ("test.only.serial('a', () => {});", vec![1]),
        ("test.only.if(slow)('a', () => {});", vec![1]),
        ("test.only.todoIf(slow)('a', () => {});", vec![1]),
        ("test.only.failingIf(slow)('a', () => {});", vec![1]),
        ("test.only.serialIf(slow)('a', () => {});", vec![1]),
        ("test.only.concurrentIf(slow)('a', () => {});", vec![1]),
        ("schema.only<string>('x');", vec![]),
        ("if (test.only && test.only.includes(name)) run();", vec![]),
        ("log(options.context.only.join(', '));", vec![]),
        ("suite.only.map((file) => file.name);", vec![]),
        ("report.context.only.each((key) => read(key));", vec![]),
        ("context.run({ only: true }, () => {});", vec![]),
        ("suite.add('x', { only: true }, () => {});", vec![]),
        ("test.step('x', { only: true }, () => {});", vec![]),
        ("test.extend({ only: true }, () => {});", vec![]),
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

#[test]
fn stops_groups_with_constant_skip_if_or_run_if_conditions() {
    assert_counts(
        &[
            "describe.skipIf(true)('g', () => { it('a', () => {}); });",
            "describe.skipIf(1)('g', () => { it('a', () => {}); });",
            "describe.skipIf('yes')('g', () => { it('a', () => {}); });",
            "describe.runIf(false)('g', () => { it('a', () => {}); });",
            "describe.runIf(0)('g', () => { it('a', () => {}); });",
            "describe.runIf('')('g', () => { it('a', () => {}); });",
            "describe.runIf(null)('g', () => { it('a', () => {}); });",
            "describe.runIf(undefined)('g', () => { it('a', () => {}); });",
            "describe.runIf()('g', () => { it('a', () => {}); });",
            "describe.skipIf(true).each([1])('g', () => { it('a', () => {}); });",
            "test.describe.skipIf(true)('g', () => { test('a', () => {}); });",
        ],
        0,
        0,
    );
    assert_counts(
        &[
            "describe.skipIf(false)('g', () => { it('a', () => {}); });",
            "describe.runIf(true)('g', () => { it('a', () => {}); });",
            "describe.skipIf(slow)('g', () => { it('a', () => {}); });",
            "describe.runIf(slow)('g', () => { it('a', () => {}); });",
        ],
        1,
        0,
    );
}

#[test]
fn ignores_test_cases_after_an_unconditional_top_level_return() {
    for path in ["a.test.js", "a.test.cjs", "a.test.ts"] {
        let stopped = counts(path, "return;\nit('a', () => {});\n").expect("parses");
        assert_eq!(stopped.test_cases(None), 0, "{path}");
        let before = counts(
            path,
            "it('before', () => {});\nreturn;\nit('after', () => {});\n",
        )
        .expect("parses");
        assert_eq!(before.test_cases(None), 1, "{path}");
        let conditional = counts(path, "if (cond) return;\nit('a', () => {});\n").expect("parses");
        assert_eq!(conditional.test_cases(None), 1, "{path}");
    }
    assert_counts(
        &["describe('g', () => {\n  return;\n  it('a', () => {});\n});"],
        0,
        0,
    );
}

#[test]
fn recognizes_short_names_qunit_tables_and_bare_focus_decorators() {
    assert_counts(
        &[
            "xdescribe.each([1])('g', () => { it('a', () => {}); });",
            "xcontext.each([1])('g', () => { it('a', () => {}); });",
            "xit.each([1])('a', () => {});",
            "xtest.each([1])('a', () => {});",
            "test.each('a', [], fn);",
            "test.each('a', {}, fn);",
            "test.skip.each('a', [1, 2], fn);",
        ],
        0,
        0,
    );
    assert_counts(
        &[
            "test.each('a', [1, 2], fn);",
            "test.each('a', rows, fn);",
            "test.each('a', { first: [1] }, fn);",
            "test.each('a', { skip: [1] }, fn);",
            "test.only.each('a', [1, 2], fn);",
            "fdescribe.each([1])('g', () => { it('a', () => {}); });",
            "fit.each([1])('a', () => {});",
            "class A { @test.only method() {} }",
        ],
        1,
        0,
    );
    for source in [
        "fdescribe.each([1])('g', () => {});",
        "fcontext.each([1])('g', () => {});",
        "fit.each([1])('a', fn);",
        "ftest.each([1])('a', fn);",
        "fit.failing('a', fn);",
        "fit<Context>('a', fn);",
        "(fit)('a', fn);",
        "fit?.('a', fn);",
        "fit!('a', fn);",
        "test.only.each('a', [1, 2], fn);",
        "test.only.each('a', rows, fn);",
        "class A { @test.only method() {} }",
        "class A { @fit method() {} }",
        "@describe.only class A {}",
    ] {
        let found = counts("a.test.ts", source).expect("the source parses");
        assert_eq!(found.focus_lines, vec![1], "{source}");
    }
    for source in [
        "xdescribe.each([1])('g', () => {});",
        "xcontext.each([1])('g', () => {});",
        "xit.each([1])('a', fn);",
        "xtest.each([1])('a', fn);",
        "test.skip.each('a', [1, 2], fn);",
        "class A { @test.skip method() {} }",
        "class A { @xit method() {} }",
    ] {
        let found = counts("a.test.ts", source).expect("the source parses");
        assert_eq!(found.skip_lines, vec![1], "{source}");
    }
}

fn assert_marker_lines(cases: &[(&str, &[u32])], select: fn(&TestCounts) -> &[u32]) {
    for &(source, expected) in cases {
        let found = counts("a.test.ts", source).expect("the source parses");
        assert_eq!(select(&found), expected, "{source}");
    }
}

#[test]
fn populates_skip_lines_for_skip_and_fixme_options() {
    assert_marker_lines(
        &[
            ("it('a', { skip: true }, () => {});", &[1]),
            ("describe('g', { skip: true }, () => {});", &[1]),
            ("test('a', { fixme: true }, () => {});", &[1]),
            ("it('a', {\n  skip: true,\n}, () => {});", &[2]),
            ("describe('g', {\n  fixme: true,\n}, () => {});", &[2]),
            ("it('a', { skip: false }, () => {});", &[]),
            ("it('a', { skip: slow }, () => {});", &[]),
            ("test('a', macro, { skip: true });", &[]),
            ("test.each('a', { skip: [1] }, fn);", &[]),
        ],
        |found| &found.skip_lines,
    );
}

#[test]
fn populates_focus_and_skip_lines_for_member_qualified_short_names() {
    assert_marker_lines(
        &[
            ("test.xdescribe('g', () => {});", &[1]),
            ("test.xdescribe.each([1])('g', () => {});", &[1]),
            ("suite.xit('a', () => {});", &[1]),
            ("test\n  .xdescribe('g', () => {});", &[2]),
            ("report.xdescribe.join(',');", &[]),
        ],
        |found| &found.skip_lines,
    );
    assert_marker_lines(
        &[
            ("test.fdescribe('g', () => {});", &[1]),
            ("test.fdescribe.each([1])('g', () => {});", &[1]),
            ("test\n  .fdescribe('g', () => {});", &[2]),
            ("await model.fit(xs, ys, { epochs: 1 });", &[]),
            ("map.fit(bounds);", &[]),
            ("curve.fit(data, fn);", &[]),
            ("a.b.fit(data);", &[]),
        ],
        |found| &found.focus_lines,
    );
    assert_marker_lines(
        &[
            ("foo.xit(arg);", &[]),
            ("client.xtest(arg);", &[]),
            ("obj.xdescribe(arg);", &[]),
        ],
        |found| &found.skip_lines,
    );
}

#[test]
fn evaluates_nan_bigint_void_and_unary_constant_literals() {
    assert_counts(
        &[
            "describe.runIf(NaN)('g', () => { it('a', () => {}); });",
            "describe.skipIf(1n)('g', () => { it('a', () => {}); });",
            "describe.skipIf(!false)('g', () => { it('a', () => {}); });",
            "describe.runIf(!true)('g', () => { it('a', () => {}); });",
            "describe.skipIf(!0)('g', () => { it('a', () => {}); });",
            "describe.runIf(!1)('g', () => { it('a', () => {}); });",
            "describe.runIf(void 0)('g', () => { it('a', () => {}); });",
            "describe.runIf(-0)('g', () => { it('a', () => {}); });",
            "describe.skipIf(-1)('g', () => { it('a', () => {}); });",
            "describe.runIf(+0)('g', () => { it('a', () => {}); });",
            "describe.skipIf(+1)('g', () => { it('a', () => {}); });",
            "describe.runIf(-0n)('g', () => { it('a', () => {}); });",
            "describe.skipIf(-1n)('g', () => { it('a', () => {}); });",
            "if (!false) return;\nit('a', () => {});\n",
            "if (1n) return;\nit('a', () => {});\n",
            "if (NaN) {} else return;\nit('a', () => {});\n",
            "if (void 0) {} else return;\nit('a', () => {});\n",
        ],
        0,
        0,
    );
    assert_counts(
        &[
            "describe.skipIf(NaN)('g', () => { it('a', () => {}); });",
            "describe.runIf(1n)('g', () => { it('a', () => {}); });",
            "describe.runIf(!false)('g', () => { it('a', () => {}); });",
            "describe.skipIf(!true)('g', () => { it('a', () => {}); });",
            "describe.skipIf(void 0)('g', () => { it('a', () => {}); });",
            "describe.skipIf(-0)('g', () => { it('a', () => {}); });",
            "describe.runIf(-1)('g', () => { it('a', () => {}); });",
            "if (NaN) return;\nit('a', () => {});\n",
            "if (!true) return;\nit('a', () => {});\n",
            "if (void 0) return;\nit('a', () => {});\n",
            "if (!cond) return;\nit('a', () => {});\n",
        ],
        1,
        0,
    );
    let deep_not = format!(
        "describe.skipIf({}false)('g', () => {{ it('a', () => {{}}); }});",
        "!".repeat(513)
    );
    let found = counts("a.test.ts", &deep_not).expect("the source parses");
    assert_eq!(found.test_cases(None), 0);
}

#[test]
fn counts_hoisted_function_declarations_after_return_while_stopping_other_statements() {
    assert_counts(
        &[
            "describe('d', () => {\n  reg();\n  return;\n  function reg() { it('a', () => {}); }\n});",
            "reg();\nreturn;\nfunction reg() { it('a', () => {}); }\nit('dead', () => {});\nconst f = () => { it('dead2', () => {}); };\n",
            "reg();\nreturn;\nexport function reg() { it('a', () => {}); }\n",
            "describe('d', () => {\n  reg();\n  return;\n  function reg() {\n    it('live', () => {});\n    return;\n    it('dead-inside', () => {});\n  }\n});",
        ],
        1,
        0,
    );
    assert_counts(
        &[
            "describe.skip('d', () => {\n  reg();\n  return;\n  function reg() { it('a', () => {}); }\n});",
            "return;\nconst reg = () => { it('a', () => {}); };\n",
            "return;\nit('a', () => {});\n",
        ],
        0,
        0,
    );
}

fn assert_counts_fast(source: &str, expected: (usize, usize), label: &str) {
    let started = std::time::Instant::now();
    let found = counts("a.test.ts", source).expect("the source parses");
    let elapsed = started.elapsed();
    assert_eq!(
        (found.test_cases(None), found.assertions),
        expected,
        "{label}"
    );
    assert!(
        elapsed < std::time::Duration::from_secs(2),
        "{label} took {elapsed:?}, expected linear-time traversal"
    );
}

#[test]
fn handles_very_long_fluent_call_chains_in_linear_time_without_missing_nested_tests() {
    let mut fluent = String::from("builder(() => { it('first', () => { expect(1).toBe(1); }); })");
    for idx in 0..2_500 {
        if idx == 1_250 {
            fluent.push_str(".step(() => { it('middle', () => { expect(2).toBe(2); }); })");
        } else {
            fluent.push_str(".step(1)");
        }
    }
    fluent.push_str(".finish(() => { it('last', () => { expect(3).toBe(3); }); });\n");
    assert_counts_fast(&fluent, (3, 3), "long fluent chain");

    let mut test_rooted = String::from("test.extend({})");
    for _ in 0..2_500 {
        test_rooted.push_str(".with(1)");
    }
    test_rooted.push_str(".run(() => { expect(1).toBe(1); });\n");
    assert_counts_fast(&test_rooted, (0, 1), "long test-rooted chain");

    assert_counts(
        &[
            "test.describe.parallel.each([1])('g', () => { test.concurrent('a', () => { expect(1).toBe(1); }); });",
            "test('a').with([1]).run(() => { expect(1).toBe(1); });",
        ],
        1,
        1,
    );
}
