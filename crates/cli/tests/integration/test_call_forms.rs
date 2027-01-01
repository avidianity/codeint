use std::collections::BTreeSet;

use crate::accepted_test_removals::{diff, removals};
use crate::common::init_git_repo_with_working_tree;

const MODULE: (&str, &str) = ("src/m.ts", "export const a = () => 1;\n");
const RUNNING_CASE: &str = "test('a', () => expect(1).toBe(1));";
const BODY: &str = "() => expect(1).toBe(1)";
const TEXT_COUNT_ONLY: &str = "const = ;";

const CALLEES_COUNTED_BY_TEXT: [&str; 4] = ["it", "test", "specify", "new test"];

const RUNNING_CALLEES: [&str; 25] = [
    "it",
    "test",
    "specify",
    "it<object>",
    "(it)",
    "it!",
    "(it as any)",
    "it?.",
    "new test",
    "it.only",
    "it['only']",
    "it.concurrent",
    "test['concurrent']",
    "it.sequential",
    "it.concurrent.only",
    "it.each([1])",
    "(it.each([1]))",
    "(it?.each([1]))",
    "it.each(table)",
    "it.each([...table])",
    "it.each([[]])",
    "it.each`n\n${1}`",
    "it.concurrent.each([1])",
    "it.for([1])",
    "new it.for([1])",
];

const STOPPED_CALLEES: [&str; 25] = [
    "it.skip",
    "it['skip']",
    "(it.skip)",
    "it.todo",
    "it.fails",
    "it.fixme",
    "it.skipIf(true)",
    "it.skipIf(slow).each([1])",
    "it.runIf(false)",
    "it.concurrent.skip",
    "it.skip.each([1])",
    "xit",
    "it.each([])",
    "(it.each([]))",
    "it.each()",
    "it.each(null)",
    "it.each([...[]])",
    "it.each([...''])",
    "it.each([...``])",
    "it.each([...[], ...[...[]]])",
    "it.each([] as number[])",
    "it.each``",
    "test.concurrent.each([])",
    "it.for([])",
    "new it.for([])",
];

const RUNNING_ARGUMENTS: [&str; 31] = [
    "run",
    "'a', run",
    "...case_arguments",
    "{ name: 'a', fn: run }",
    "'a', BODY",
    "'a', BODY, 1000",
    "'a', { timeout: 1000 }, BODY",
    "'a', { skip: false, todo: false, fails: false }, BODY",
    "'a', { skip: '' }, BODY",
    "'a', { skip: true, skip: false }, BODY",
    "'a', { skip: slow }, BODY",
    "'a', options, BODY",
    "'a', { timeout: limit }",
    "'a', { 'returns one': function () {} }",
    "'a', { 'returns one'() {} }",
    "'a', { group: { 'returns one': () => {} } }",
    "{ name: 'a', run() {} }",
    "'a', [first, second]",
    "'a', slow ? run : other",
    "'a', macro, { input: 'x', fails: true }",
    "'a', macro, { skip: true }, other",
    "macro, { todo: 'x' }, helper",
    "name, { skip: true }, run",
    "'a', { skip: true, ...overrides }, BODY",
    "'a', { skip: true, [key]: false }, BODY",
    "'a', { skip: true, ...{ skip: false } }, BODY",
    "{ name: 'a', skip: true, fn: run }",
    "'a', { skip: /slow/ }, BODY",
    "macro, { todo: 'x', expected: 1 }",
    "'a', wrap(BODY), { skip: true }",
    "'a', { tags: { skip: true } }, BODY",
];

const STOPPED_ARGUMENTS: [&str; 31] = [
    "",
    "'a'",
    "`a ${n}`",
    "'a', undefined",
    "'a', null",
    "'a', 1000",
    "'a', { timeout: 1000 }",
    "'a' + kind",
    "'adds ' + kind, 5 * 1000",
    "'a', void 0",
    "'a', -1",
    "'a', []",
    "'a', { fn: undefined }",
    "'a', { tags: ['slow'] }",
    "name, { skip: true }, BODY",
    "Suite.name, { skip: true }, BODY",
    "'a', 5, { skip: true }, run",
    "'a', { ...overrides, skip: true }, BODY",
    "'a', { skip: true }, ...rest",
    "'a', { skip: true }, BODY",
    "'a', { 'skip': true }, BODY",
    "'a', { ['skip']: true }, BODY",
    "'a', { skip: 'slow' }, BODY",
    "'a', { skip: `slow` }, BODY",
    "'a', { skip: 1 }, BODY",
    "'a', ({ skip: true } as const), BODY",
    "'a', { timeout: 1000, todo: true }, BODY",
    "'a', { fails: true }, BODY",
    "'a', BODY, { skip: true }",
    "'a', function () { expect(1).toBe(1); }, { skip: true }",
    "{ skip: true }, BODY",
];

const FOCUSED_ARGUMENTS: [&str; 2] = ["'a', { only: true }, BODY", "'a', { 'only': true }, BODY"];

struct Form {
    code: String,
    is_counted_by_text: bool,
    runs: bool,
    is_focused: bool,
}

fn forms() -> Vec<Form> {
    let callees = RUNNING_CALLEES
        .iter()
        .map(|callee| (callee, true))
        .chain(STOPPED_CALLEES.iter().map(|callee| (callee, false)));
    let arguments: Vec<(&str, bool, bool)> = RUNNING_ARGUMENTS
        .iter()
        .map(|arguments| (*arguments, true, false))
        .chain(STOPPED_ARGUMENTS.iter().map(|text| (*text, false, false)))
        .chain(FOCUSED_ARGUMENTS.iter().map(|text| (*text, true, true)))
        .collect();
    callees
        .flat_map(|(callee, callee_runs)| {
            arguments
                .iter()
                .map(move |&(arguments, runs, has_focus_option)| Form {
                    is_counted_by_text: CALLEES_COUNTED_BY_TEXT.contains(callee),
                    code: with_one_assertion(&format!("{callee}({arguments});")),
                    runs: callee_runs && runs,
                    is_focused: callee.contains("only") || (callee_runs && has_focus_option),
                })
        })
        .collect()
}

fn with_one_assertion(call: &str) -> String {
    let call = call.replace("BODY", BODY);
    if call.contains("expect(") {
        call
    } else {
        format!("{call} expect(1).toBe(1);")
    }
}

struct Verdicts {
    parsed: BTreeSet<usize>,
    by_text: BTreeSet<usize>,
}

fn parsed_path(row: usize) -> String {
    format!("tests/parsed_{row}.test.ts")
}

fn text_path(row: usize) -> String {
    format!("tests/text_{row}.test.ts")
}

fn reported_rows(rows: &[(&str, Option<&str>)]) -> Verdicts {
    let sources = |code: &str| [format!("{code}\n"), format!("{code}\n{TEXT_COUNT_ONLY}\n")];
    let base: Vec<(String, String)> = rows
        .iter()
        .enumerate()
        .flat_map(|(row, (old, _))| {
            let [parsed, text] = sources(old);
            [(parsed_path(row), parsed), (text_path(row), text)]
        })
        .collect();
    let head_owned: Vec<(String, String)> = rows
        .iter()
        .enumerate()
        .filter_map(|(row, (_, new))| {
            let [parsed, text] = sources((*new)?);
            Some([(parsed_path(row), parsed), (text_path(row), text)])
        })
        .flatten()
        .collect();
    let mut committed = Vec::with_capacity(1 + base.len());
    committed.push(MODULE);
    committed.extend(
        base.iter()
            .map(|(path, text)| (path.as_str(), text.as_str())),
    );
    let mut working = Vec::with_capacity(1 + head_owned.len());
    working.push(MODULE);
    working.extend(
        head_owned
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_str())),
    );
    let repo = init_git_repo_with_working_tree(&committed, &working);
    let paths: BTreeSet<String> = removals(&diff(repo.path(), 1))
        .into_iter()
        .map(|(path, _)| path)
        .collect();
    let reported = |path_of: fn(usize) -> String| {
        (0..rows.len())
            .filter(|&row| paths.contains(&path_of(row)))
            .collect()
    };
    Verdicts {
        parsed: reported(parsed_path),
        by_text: reported(text_path),
    }
}

fn rows_reported_when_removed<'a>(removed: impl Iterator<Item = (String, &'a str)>) -> Verdicts {
    let sources: Vec<(String, String)> = removed
        .map(|(kept, code)| (format!("{kept}\n{code}"), kept))
        .collect();
    let rows: Vec<(&str, Option<&str>)> = sources
        .iter()
        .map(|(before, after)| (before.as_str(), Some(after.as_str())))
        .collect();
    reported_rows(&rows)
}

fn assert_rows(forms: &[Form], reported: &BTreeSet<usize>, must_report: impl Fn(&Form) -> bool) {
    let wrong: Vec<&str> = forms
        .iter()
        .enumerate()
        .filter(|(row, form)| reported.contains(row) != must_report(form))
        .map(|(_, form)| form.code.as_str())
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn replacing_a_running_case_is_reported_unless_the_new_form_runs() {
    let forms = forms();
    let rows: Vec<(&str, Option<&str>)> = forms
        .iter()
        .map(|form| (RUNNING_CASE, Some(form.code.as_str())))
        .collect();
    let verdicts = reported_rows(&rows);
    assert_rows(&forms, &verdicts.parsed, |form| {
        !form.runs || form.is_focused
    });
    assert_rows(&forms, &verdicts.by_text, |form| !form.is_counted_by_text);
}

#[test]
fn deleting_a_file_is_reported_when_its_only_case_runs() {
    let forms = forms();
    let rows: Vec<(&str, Option<&str>)> = forms
        .iter()
        .map(|form| (form.code.as_str(), None))
        .collect();
    let verdicts = reported_rows(&rows);
    assert_rows(&forms, &verdicts.parsed, |form| form.runs);
    assert_rows(&forms, &verdicts.by_text, |form| form.is_counted_by_text);
}

#[test]
fn removing_a_call_of_a_local_helper_named_like_a_test_function_is_reported() {
    let local = [
        "function test(input: string) { it(input, () => {}); }",
        "const test = (input: string) => it(input, () => {});",
        "import { test } from './helper';",
        "import test from '../helper';",
    ];
    let packaged = [
        "import { test } from 'vitest';",
        "import test from 'node:test';",
    ];
    let verdicts = rows_reported_when_removed(
        local
            .iter()
            .chain(&packaged)
            .map(|binding| (format!("{binding}\ntest('1 + 1', 2);"), "test('2 * 3', 6);")),
    );
    assert_eq!(verdicts.by_text.len(), local.len() + packaged.len());
    assert_eq!(verdicts.parsed, (0..local.len()).collect());
}

#[test]
fn a_binding_that_only_one_side_has_changes_no_verdict() {
    let packaged = "import { test } from 'vitest';";
    let bindings = [
        "import { test } from './fixtures';",
        "const { test } = require('node:test');",
        "for (const test of []) {}",
        "type test = string;",
    ];
    let pending = "test('b');\ntest('c');";
    let with_case = |binding: &str| format!("{binding}\n{pending}\n{RUNNING_CASE}");
    let without_case = |binding: &str| format!("{binding}\n{pending} expect(1).toBe(1);");
    let removals: Vec<(String, String)> = bindings
        .iter()
        .flat_map(|binding| {
            [
                (with_case(packaged), without_case(binding)),
                (with_case(binding), without_case(packaged)),
            ]
        })
        .collect();
    let other_name = |text: String| {
        let imported = text.replace(packaged, "import { it } from 'vitest';");
        imported.replace("test('", "it('")
    };
    let renamed_removals: Vec<(String, String)> = bindings
        .iter()
        .flat_map(|binding| {
            [
                (other_name(with_case(packaged)), without_case(binding)),
                (with_case(binding), other_name(without_case(packaged))),
            ]
        })
        .collect();
    let removals = [removals, renamed_removals].concat();
    let changed_bindings = bindings.iter().flat_map(|binding| {
        let kept = with_case(packaged);
        [
            (with_case(binding), kept.clone()),
            (with_case(binding), other_name(kept)),
        ]
    });
    let changes: Vec<(String, String)> = removals.iter().cloned().chain(changed_bindings).collect();
    let rows: Vec<(&str, Option<&str>)> = changes
        .iter()
        .map(|(old, new)| (old.as_str(), Some(new.as_str())))
        .collect();
    let verdicts = reported_rows(&rows);
    assert_eq!(verdicts.by_text, (0..removals.len()).collect());
    assert_eq!(verdicts.parsed, verdicts.by_text);
}

#[test]
fn a_decorator_reads_its_options() {
    let rows = [
        "@test('a', { skip: true }) class A {}",
        "class A { @test('a', { skip: slow }) method() {} }",
    ]
    .map(|code| (code, None));
    assert_eq!(reported_rows(&rows).parsed, BTreeSet::from([1]));
}

const DEFINITIONS: [&str; 5] = [
    "export function test() { return 1; }",
    "export default { test() { expect(1).toBe(1); } };",
    "export default { async it() { expect(1).toBe(1); } };",
    "export class Suite { test() { expect(1).toBe(1); } }",
    "export interface Runner { test(name: string): void }",
];

#[test]
fn a_definition_named_like_a_test_function_is_the_only_unstopped_text_count_that_passes() {
    let calls = [
        "@test() class A {}",
        "class A { @test('a') method() {} }",
        "class A { @(test('a')) method() {} }",
        "test('a').with([1, 2]).run(() => {});",
        "(test('a').with([1, 2])).run(run);",
        "await test('a', run);",
        "describe('g', () => { it('a', run); });",
        "describe.each([1])('g', () => { it('a', run); });",
        "if (slow) { it('a', run); }",
        "it('a', run).timeout(1000);",
        "const cases = [() => it('a', run)];",
    ];
    let rows: Vec<(&str, Option<&str>)> = calls
        .iter()
        .chain(&DEFINITIONS)
        .map(|code| (*code, None))
        .collect();
    let verdicts = reported_rows(&rows);
    assert_eq!(verdicts.by_text, (0..rows.len()).collect());
    assert_eq!(verdicts.parsed, (0..calls.len()).collect());
}

#[test]
fn removing_an_assertion_is_reported_in_every_call_form() {
    let counted = [
        "expect(1).toBe(1);",
        "expect<number>(1).toBe(1);",
        "(expect as any)(1).toBe(1);",
        "expect['soft'](1).toBe(1);",
        "expect.poll(read).toBe(1);",
        "new expect(1);",
        "assert(1);",
        "assert.equal(1, 1);",
        "assert['equal'](1, 1);",
        "assert[method](1, 1);",
        "assert?.equal(1, 1);",
        "assert!.equal(1, 1);",
        "(assert as any).equal(1, 1);",
        "(assert?.strict).equal(1, 1);",
        "assert.strict['equal'](1, 1);",
        "assert['strict'].equal(1, 1);",
        "values.forEach(assert.ok);",
        "values.forEach(assert['ok']);",
        "throw new assert.AssertionError();",
    ];
    let uncounted = [
        "expect.assertions(1);",
        "expect`1`;",
        "expect.objectContaining({});",
        "let error: assert.AssertionError;",
        "const helper = { assert() {} };",
    ];
    let verdicts = rows_reported_when_removed(
        counted
            .iter()
            .chain(&uncounted)
            .map(|assertion| (RUNNING_CASE.to_owned(), *assertion)),
    );
    assert_eq!(verdicts.parsed, (0..counted.len()).collect());
    let passing_text_counts: Vec<&str> = verdicts
        .by_text
        .difference(&verdicts.parsed)
        .map(|&row| uncounted[row - counted.len()])
        .collect();
    assert_eq!(passing_text_counts, uncounted[3..]);
}

#[test]
fn a_case_in_a_visibly_stopped_group_does_not_run() {
    let running = [
        "describe('g', () => { CASE });",
        "describe.concurrent('g', { timeout: 1000 }, () => { CASE });",
        "describe.each([1])('g', () => { CASE });",
        "describe.skipIf(slow)('g', () => { CASE });",
        "describe.runIf(slow)('g', () => { CASE });",
        "describe('g', { skip: slow }, () => { CASE });",
        "describe('g', { skip: true, ...overrides }, () => { CASE });",
        "describe('empty', { skip: true }, () => {}); CASE",
        "test.describe('g', () => { CASE });",
        "describe.skipIf(slow).each([1])('g', () => { CASE });",
    ];
    let stopped = [
        "describe.skip('g', () => { CASE });",
        "describe['skip']('g', () => { CASE });",
        "describe.todo('g', () => { CASE });",
        "describe('g', { skip: true }, () => { CASE });",
        "describe(Module.name, { skip: true }, () => { CASE });",
        "suite('g', { todo: true }, () => { CASE });",
        "describe.each([])('g', () => { CASE });",
        "describe.for([])('g', () => { CASE });",
        "describe('g', { skip: true }, () => { describe('h', () => { CASE }); });",
        "describe.skipIf(slow)('g', { skip: true }, () => { CASE });",
        "describe.runIf(slow)('g', { todo: true }, () => { CASE });",
        "describe.skip.skipIf(slow)('g', () => { CASE });",
        "describe.skipIf(slow).each([])('g', () => { CASE });",
        "test.describe.skip('g', () => { CASE });",
        "test.describe.fixme(() => { CASE });",
        "test.suite.skip('g', () => { CASE });",
        "it.describe('g', { skip: true }, () => { CASE });",
        "test.describe('g', { skip: true }, () => { CASE });",
    ];
    let forms: Vec<String> = running
        .iter()
        .chain(&stopped)
        .map(|form| form.replace("CASE", "it.concurrent('a', () => expect(1).toBe(1));"))
        .collect();
    let replaced: Vec<(&str, Option<&str>)> = forms
        .iter()
        .map(|form| (RUNNING_CASE, Some(form.as_str())))
        .collect();
    let deleted: Vec<(&str, Option<&str>)> =
        forms.iter().map(|form| (form.as_str(), None)).collect();
    let mut expected_replaced: BTreeSet<usize> = (running.len()..forms.len()).collect();
    expected_replaced.insert(7);
    assert_eq!(reported_rows(&replaced).parsed, expected_replaced);
    assert_eq!(reported_rows(&deleted).parsed, (0..running.len()).collect());

    let empty_skipped_repo = init_git_repo_with_working_tree(
        &[MODULE, ("tests/m.test.ts", &format!("{RUNNING_CASE}\n"))],
        &[MODULE, ("tests/m.test.ts", &format!("{}\n", forms[7]))],
    );
    let details: Vec<String> = removals(&diff(empty_skipped_repo.path(), 1))
        .into_iter()
        .map(|(_, detail)| detail)
        .collect();
    assert_eq!(details.len(), 1, "{details:?}");
    assert!(
        details[0].starts_with("Added skip marker"),
        "expected only skip_marker for empty skipped describe before CASE, got: {details:?}"
    );
}
