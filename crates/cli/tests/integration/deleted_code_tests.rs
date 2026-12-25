use std::path::Path;

use codeint_report::{ReportSchemaKind, validate_report_json};
use serde_json::{Value, json};

use crate::common::{init_git_repo, run_codeint_text, write_repo_file};

const MODULE: &str = "export function first(values: number[]): number {\n  return values.length === 0 ? 0 : values[0];\n}\n\nexport function second(text: string): string[] {\n  const parts = text.split(',');\n  for (const part of parts) {\n    if (part === '') throw new Error('empty');\n  }\n  return parts;\n}\n";
const FIRST_ONLY: &str = "export function first(values: number[]): number {\n  return values.length === 0 ? 0 : values[0];\n}\n";
const SECOND_RENAMED: &str = "export function first(values: number[]): number {\n  return values.length === 0 ? 0 : values[0];\n}\n\nexport function pieces(text: string): string[] {\n  const parts = text.split(',');\n  for (const part of parts) {\n    if (part === '') throw new Error('empty');\n  }\n  return parts;\n}\n";
const SECOND_ELSEWHERE: &str = "export function second(text: string): string[] {\n  const parts = text.split(',');\n  for (const part of parts) {\n    if (part === '') throw new Error('empty');\n  }\n  return parts;\n}\n";
const SECOND_ELSEWHERE_RENAMED: &str = "export const pieces = (source: string): string[] => {\n  const found = source.split(',');\n  for (const item of found) {\n    if (item === '') throw new Error('empty');\n  }\n  return found;\n};\n";
const SECOND_PRIVATE: &str = "export function first(values: number[]): number {\n  return values.length === 0 ? 0 : values[0];\n}\n\nfunction second(text: string): string[] {\n  return text.split(',');\n}\nsecond('');\n";
const FIRST_CASE: &str = "it('first', () => {\n  expect(first([7])).toBe(7);\n});\n";
const SECOND_CASE: &str = "it('second', () => {\n  expect(second('a')).toEqual(['a']);\n});\n";
const FIRST_IMPORT: &str = "import { first } from './m';\n";
const BOTH_IMPORT: &str = "import { first, second } from './m';\n";
const NOT_EXCUSED: &str = "; not excused: ";
const REMOVED_ASSERTION: &str = "src/m.test.ts: Removed 1 assertion (2 to 1)";
const REMOVED_ONE_OF_TWO: &str = "src/m.test.ts: Removed 1 test case (2 to 1)";

pub(crate) type Files<'a> = &'a [(&'a str, &'a str)];

pub(crate) struct Scenario<'a> {
    pub(crate) base: Files<'a>,
    pub(crate) head: Files<'a>,
    pub(crate) removed: &'a [&'a str],
}

pub(crate) struct Outcome {
    pub(crate) findings: Vec<String>,
    pub(crate) reasons: Vec<String>,
    code_added_elsewhere: Value,
    pub(crate) excused: Value,
}

fn change_repository(scenario: &Scenario<'_>) -> tempfile::TempDir {
    let repo = init_git_repo(scenario.base);
    for path in scenario.removed {
        std::fs::remove_file(repo.path().join(path)).expect("remove repo file");
    }
    for (path, contents) in scenario.head {
        write_repo_file(repo.path(), path, contents);
    }
    repo
}

fn diff_in(root: &Path, format: &str, exit: i32) -> String {
    run_codeint_text(root, &["diff", "HEAD", "--format", format], exit).0
}

pub(crate) fn outcome(scenario: &Scenario<'_>, exit: i32) -> Outcome {
    let repo = change_repository(scenario);
    let stdout = diff_in(repo.path(), "json", exit);
    let report: Value = serde_json::from_str(&stdout).expect("valid diff json");
    validate_report_json(ReportSchemaKind::Diff, &report).expect("diff conforms to schema");
    let findings = report["diff_checks"]["weakened_tests"]["findings"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|finding| {
            let text = |key: &str| finding[key].as_str().unwrap_or_default().to_owned();
            format!("{}: {}", text("path"), text("detail"))
        })
        .map(|finding| match finding.split_once(NOT_EXCUSED) {
            Some((removed, reason)) => (removed.to_owned(), Some(reason.to_owned())),
            None => (finding, None),
        })
        .collect::<Vec<_>>();
    let (findings, reasons): (Vec<_>, Vec<_>) = findings.into_iter().unzip();
    Outcome {
        findings,
        reasons: reasons.into_iter().flatten().collect(),
        code_added_elsewhere: report["code_added_elsewhere"].clone(),
        excused: report["excused_test_removals"].clone(),
    }
}

fn excused(path: &str, kind: &str, removed: usize, exports: &[&str]) -> Value {
    json!({ "path": path, "kind": kind, "removed": removed, "deleted_exports": exports })
}

fn one_case_excused(path: &str, exports: &[&str]) -> Value {
    json!([
        excused(path, "removed_assertions", 1, exports),
        excused(path, "removed_test_cases", 1, exports),
    ])
}

struct RemovedCase<'a> {
    name: &'a str,
    base_import: &'a str,
    case: &'a str,
    head_module: &'a str,
}

impl RemovedCase<'_> {
    fn is_counted_as_a_test_case(&self) -> bool {
        self.case.starts_with("it(")
    }

    fn outcome(&self, exit: i32) -> Outcome {
        let base_test = format!("{}\n{FIRST_CASE}\n{}", self.base_import, self.case);
        let head_test = format!("{FIRST_IMPORT}\n{FIRST_CASE}");
        outcome(
            &Scenario {
                base: &[("src/m.ts", MODULE), ("src/m.test.ts", &base_test)],
                head: &[
                    ("src/m.ts", self.head_module),
                    ("src/m.test.ts", &head_test),
                ],
                removed: &[],
            },
            exit,
        )
    }
}

fn assert_excused(cases: &[RemovedCase<'_>]) {
    for case in cases {
        let outcome = case.outcome(0);
        assert_eq!(outcome.findings, Vec::<String>::new(), "{}", case.name);
        let mut expected = one_case_excused("src/m.test.ts", &["src/m.ts#second"]);
        if !case.is_counted_as_a_test_case() {
            expected.as_array_mut().expect("rows").truncate(1);
        }
        assert_eq!(outcome.excused, expected, "{}", case.name);
    }
}

fn assert_kept_as_findings(cases: &[RemovedCase<'_>]) {
    for case in cases {
        let outcome = case.outcome(1);
        let expected = if case.is_counted_as_a_test_case() {
            vec![REMOVED_ASSERTION, REMOVED_ONE_OF_TWO]
        } else {
            vec![REMOVED_ASSERTION]
        };
        assert_eq!(outcome.findings, expected, "{}", case.name);
        assert_eq!(outcome.excused, Value::Null, "{}", case.name);
    }
}

fn assert_finding(name: &str, scenario: &Scenario<'_>, expected: &str) {
    let outcome = outcome(scenario, 1);
    assert_eq!(outcome.findings, [expected], "{name}");
    assert_eq!(outcome.excused, Value::Null, "{name}");
}

#[test]
fn excuses_a_removed_case_when_every_export_it_used_is_deleted() {
    let deleted = |name, base_import, case| RemovedCase {
        name,
        base_import,
        case,
        head_module: FIRST_ONLY,
    };
    assert_excused(&[
        deleted("named import", BOTH_IMPORT, SECOND_CASE),
        deleted(
            "alias",
            "import { first, second as split } from './m';\n",
            "it('second', () => {\n  expect(split('a')).toEqual(['a']);\n});\n",
        ),
        deleted(
            "member of a namespace import",
            "import { first } from './m';\nimport * as m from './m';\n",
            "it('second', () => {\n  expect(m.second('a')).toEqual(['a']);\n});\n",
        ),
        deleted(
            "parameterized case",
            BOTH_IMPORT,
            "it.each([['a', 1], ['a,b', 2]])('second %s', (text, size) => {\n  expect(second(text)).toHaveLength(size);\n});\n",
        ),
        deleted(
            "outside package",
            "import { it, expect } from 'vitest';\nimport { first, second } from './m';\n",
            SECOND_CASE,
        ),
    ]);
}

#[test]
fn keeps_the_finding_when_the_export_still_exists_under_any_name() {
    let kept = |name, head_module| RemovedCase {
        name,
        base_import: BOTH_IMPORT,
        case: SECOND_CASE,
        head_module,
    };
    let forwarded = format!("{FIRST_ONLY}export {{ second }} from './other';\n");
    assert_kept_as_findings(&[
        kept("untouched export", MODULE),
        kept("renamed export", SECOND_RENAMED),
        kept("export made private", SECOND_PRIVATE),
        kept("export forwarded from another file", &forwarded),
    ]);
}

#[test]
fn keeps_the_finding_when_the_export_moved_to_another_file() {
    let base_test = format!("{BOTH_IMPORT}\n{FIRST_CASE}\n{SECOND_CASE}");
    let head_test = format!("{FIRST_IMPORT}\n{FIRST_CASE}");
    for (name, moved) in [
        ("moved", SECOND_ELSEWHERE),
        ("moved, renamed, and rewritten", SECOND_ELSEWHERE_RENAMED),
        (
            "same name, new body",
            "export const second = (text: string) => [text];\n",
        ),
    ] {
        let outcome = outcome(
            &Scenario {
                base: &[("src/m.ts", MODULE), ("src/m.test.ts", &base_test)],
                head: &[
                    ("src/m.ts", FIRST_ONLY),
                    ("src/other.ts", moved),
                    ("src/m.test.ts", &head_test),
                ],
                removed: &[],
            },
            1,
        );
        assert_eq!(
            outcome.findings,
            [REMOVED_ASSERTION, REMOVED_ONE_OF_TWO],
            "{name}"
        );
        assert_eq!(outcome.excused, Value::Null, "{name}");
    }
}

#[test]
fn keeps_the_finding_when_the_case_also_used_code_that_stays() {
    let mixed = |name, base_import, case| RemovedCase {
        name,
        base_import,
        case,
        head_module: FIRST_ONLY,
    };
    assert_kept_as_findings(&[
        mixed(
            "named member of a dynamic import",
            FIRST_IMPORT,
            "it('second', async () => {\n  const { second } = await import('./m');\n  expect(second('a')).toEqual(['a']);\n});\n",
        ),
        mixed(
            "helper that uses only the deleted export",
            "import { first, second } from './m';\nconst split = (text: string) => second(text);\n",
            "it('second', () => {\n  expect(split('a')).toEqual(['a']);\n});\n",
        ),
        mixed(
            "deleted and kept export",
            BOTH_IMPORT,
            "it('both', () => {\n  expect(first([second('a').length])).toBe(1);\n});\n",
        ),
        mixed(
            "kept export through an alias",
            "import { first, second, first as second2 } from './m';\n",
            "it('second', () => {\n  expect(second2([second('a').length])).toBe(1);\n});\n",
        ),
        mixed(
            "only a kept export through an alias",
            "import { first, first as second } from './m';\n",
            "it('second', () => {\n  expect(second([1])).toBe(1);\n});\n",
        ),
        mixed(
            "whole namespace import",
            "import { first } from './m';\nimport * as m from './m';\n",
            "it('second', () => {\n  const names = Object.keys(m);\n  expect([names.length, m.second('a')]).toEqual([2, ['a']]);\n});\n",
        ),
        mixed(
            "kept member of a namespace import",
            "import { first } from './m';\nimport * as m from './m';\n",
            "it('second', () => {\n  expect([m.first([1]), m.second('a')]).toEqual([1, ['a']]);\n});\n",
        ),
        mixed(
            "kept member of a dynamic import",
            BOTH_IMPORT,
            "it('second', async () => {\n  const m = await import('./m');\n  expect([m.first([1]), second('a')]).toEqual([1, ['a']]);\n});\n",
        ),
        mixed(
            "dynamic import of a computed path",
            BOTH_IMPORT,
            "it('second', async () => {\n  const name = './m';\n  const m = await import(name);\n  expect([m.run(), second('a')]).toEqual([1, ['a']]);\n});\n",
        ),
        mixed(
            "modules loaded by a glob",
            BOTH_IMPORT,
            "it('second', () => {\n  const all = import.meta.glob('./*.ts', { eager: true });\n  expect([Object.keys(all).length, second('a')]).toEqual([1, ['a']]);\n});\n",
        ),
        mixed(
            "CommonJS require of a kept export",
            BOTH_IMPORT,
            "it('second', () => {\n  const m = require('./m');\n  expect([m.first([1]), second('a')]).toEqual([1, ['a']]);\n});\n",
        ),
        mixed(
            "mocked kept export",
            BOTH_IMPORT,
            "it('second', () => {\n  vi.mocked(first).mockReturnValue(1);\n  expect(second('a')).toEqual(['a']);\n});\n",
        ),
        mixed(
            "no repository export",
            BOTH_IMPORT,
            "it('sum', () => {\n  expect(1 + 1).toBe(2);\n});\n",
        ),
        mixed(
            "helper that uses a kept export",
            "import { first, second } from './m';\nfunction size(text: string) {\n  return first([second(text).length]);\n}\n",
            "it('second', () => {\n  expect([size('a'), second('a')]).toEqual([1, ['a']]);\n});\n",
        ),
        mixed(
            "beforeEach that uses a kept export",
            "import { first, second } from './m';\nlet start = 0;\nbeforeEach(() => {\n  start = first([1]);\n});\n",
            SECOND_CASE,
        ),
        mixed(
            "parameter table that uses a kept export",
            BOTH_IMPORT,
            "it.each([[first([1])], [2]])('second %s', (size) => {\n  expect(second('a')).toHaveLength(size);\n});\n",
        ),
        mixed(
            "parameterized case that uses a kept export",
            BOTH_IMPORT,
            "it.each(['a', 'b'])('second %s', (text) => {\n  expect(first([second(text).length])).toBe(1);\n});\n",
        ),
        mixed(
            "import that does not resolve",
            "import { first, second } from './m';\nimport { gone } from '@/gone';\n",
            "it('second', () => {\n  expect([gone(), second('a')]).toEqual([1, ['a']]);\n});\n",
        ),
    ]);
}

const BARREL: &str = "export * from './a';\nexport { second } from './b';\n";
const BARREL_TEST: &str = "import { second } from './index';\n\nit('second', () => {\n  expect(second('a')).toEqual(['a']);\n});\n";
const BARREL_BASE: Files<'static> = &[
    ("src/a.ts", FIRST_ONLY),
    ("src/b.ts", SECOND_ELSEWHERE),
    ("src/index.ts", BARREL),
    ("src/b.test.ts", BARREL_TEST),
];

#[test]
fn follows_a_barrel_to_the_file_that_declares_the_export() {
    let outcome = outcome(
        &Scenario {
            base: BARREL_BASE,
            head: &[("src/index.ts", "export * from './a';\n")],
            removed: &["src/b.ts", "src/b.test.ts"],
        },
        0,
    );
    assert_eq!(outcome.findings, Vec::<String>::new());
    assert_eq!(
        outcome.excused,
        json!([excused(
            "src/b.test.ts",
            "removed_test_cases",
            1,
            &["src/b.ts#second"]
        )])
    );
}

#[test]
fn keeps_the_finding_when_a_deleted_test_file_covered_code_that_stays() {
    let deleted_file = "src/b.test.ts: Removed 1 test case by deleting Test file";
    let moved: Files<'_> = &[
        ("src/c.ts", SECOND_ELSEWHERE),
        (
            "src/index.ts",
            "export * from './a';\nexport { second } from './c';\n",
        ),
    ];
    let renamed: Files<'_> = &[
        ("src/c.ts", SECOND_ELSEWHERE_RENAMED),
        (
            "src/index.ts",
            "export * from './a';\nexport { pieces } from './c';\n",
        ),
    ];
    for (name, head, removed) in [
        (
            "barrel line removed, declaration stays",
            &[("src/index.ts", "export * from './a';\n")][..],
            &["src/b.test.ts"][..],
        ),
        (
            "declaration moved behind the barrel",
            moved,
            &["src/b.ts", "src/b.test.ts"],
        ),
        (
            "declaration moved and renamed behind the barrel",
            renamed,
            &["src/b.ts", "src/b.test.ts"],
        ),
    ] {
        assert_finding(
            name,
            &Scenario {
                base: BARREL_BASE,
                head,
                removed,
            },
            deleted_file,
        );
    }
}

#[test]
fn keeps_the_finding_when_the_tested_module_moved_and_its_test_was_deleted() {
    let test = BARREL_TEST.replace("./index", "./b");
    assert_finding(
        "moved module",
        &Scenario {
            base: &[("src/b.ts", SECOND_ELSEWHERE), ("src/b.test.ts", &test)],
            head: &[("src/c.ts", SECOND_ELSEWHERE_RENAMED)],
            removed: &["src/b.ts", "src/b.test.ts"],
        },
        "src/b.test.ts: Removed 1 test case by deleting Test file",
    );
}

#[test]
fn judges_each_removed_assertion_of_a_kept_case_by_the_exports_it_used() {
    let base_test = format!(
        "{BOTH_IMPORT}\nit('both', () => {{\n  expect(first([7])).toBe(7);\n  expect(first([])).toBe(0);\n  expect(second('a')).toEqual(['a']);\n}});\n"
    );
    let head_with = |assertions: &str| {
        format!(
            "{FIRST_IMPORT}\nit('both', () => {{\n  expect(first([7])).toBe(7);\n{assertions}}});\n"
        )
    };
    let base: Files<'_> = &[("src/m.ts", MODULE), ("src/m.test.ts", &base_test)];
    let excuse = json!([excused(
        "src/m.test.ts",
        "removed_assertions",
        1,
        &["src/m.ts#second"]
    )]);

    let kept_first = head_with("  expect(first([])).toBe(0);\n");
    let only_deleted = outcome(
        &Scenario {
            base,
            head: &[("src/m.ts", FIRST_ONLY), ("src/m.test.ts", &kept_first)],
            removed: &[],
        },
        0,
    );
    assert_eq!(only_deleted.findings, Vec::<String>::new());
    assert_eq!(only_deleted.excused, excuse);

    let dropped_first = head_with("");
    let also_kept = outcome(
        &Scenario {
            base,
            head: &[("src/m.ts", FIRST_ONLY), ("src/m.test.ts", &dropped_first)],
            removed: &[],
        },
        1,
    );
    assert_eq!(
        also_kept.findings,
        ["src/m.test.ts: Removed 1 assertion (3 to 1, 1 excused)"]
    );
    assert_eq!(also_kept.excused, excuse);
}

#[test]
fn reports_only_the_unexcused_part_of_a_mixed_removal() {
    let base_test = format!("{BOTH_IMPORT}\n{FIRST_CASE}\n{SECOND_CASE}");
    let outcome = outcome(
        &Scenario {
            base: &[("src/m.ts", MODULE), ("src/m.test.ts", &base_test)],
            head: &[("src/m.ts", FIRST_ONLY), ("src/m.test.ts", FIRST_IMPORT)],
            removed: &[],
        },
        1,
    );
    assert_eq!(
        outcome.findings,
        [
            "src/m.test.ts: Removed 1 assertion (2 to 0, 1 excused)",
            "src/m.test.ts: Removed 1 test case (2 to 0, 1 excused)",
        ]
    );
    assert_eq!(
        outcome.excused,
        one_case_excused("src/m.test.ts", &["src/m.ts#second"])
    );
}

#[test]
fn keeps_the_finding_for_a_surviving_test_file_in_another_language() {
    assert_finding(
        "python",
        &Scenario {
            base: &[
                (
                    "calc.py",
                    "def first():\n    return 1\n\n\ndef second():\n    return 2\n",
                ),
                (
                    "test_calc.py",
                    "import calc\n\n\ndef test_first():\n    calc.first()\n\n\ndef test_second():\n    calc.second()\n",
                ),
            ],
            head: &[
                ("calc.py", "def first():\n    return 1\n"),
                (
                    "test_calc.py",
                    "import calc\n\n\ndef test_first():\n    calc.first()\n",
                ),
            ],
            removed: &[],
        },
        "test_calc.py: Removed 1 test case (2 to 1)",
    );
}

#[test]
fn names_the_deleted_exports_in_every_diff_format() {
    let base_test = format!("{BOTH_IMPORT}\n{FIRST_CASE}\n{SECOND_CASE}");
    let head_test = format!("{FIRST_IMPORT}\n{FIRST_CASE}");
    let repo = change_repository(&Scenario {
        base: &[("src/m.ts", MODULE), ("src/m.test.ts", &base_test)],
        head: &[("src/m.ts", FIRST_ONLY), ("src/m.test.ts", &head_test)],
        removed: &[],
    });
    for (format, expected) in [
        (
            "text",
            "Excused test removals:\n  - src/m.test.ts  1 removed_assertions, deleted with src/m.ts#second\n  - src/m.test.ts  1 removed_test_cases, deleted with src/m.ts#second",
        ),
        (
            "markdown",
            "## Excused test removals\n\n| Path | Kind | Removed | Deleted exports |\n| ---- | ---- | ------- | --------------- |\n| `src/m.test.ts` | `removed_assertions` | 1 | `src/m.ts#second` |",
        ),
        ("toon", "src/m.ts#second"),
    ] {
        let stdout = diff_in(repo.path(), format, 0);
        assert!(stdout.contains(expected), "{format}: {stdout}");
    }
    let sarif: Value =
        serde_json::from_str(&diff_in(repo.path(), "sarif", 0)).expect("valid sarif");
    let run = &sarif["runs"][0];
    assert_eq!(run["results"], json!([]));
    assert_eq!(
        run["properties"]["excusedTestRemovals"][1],
        json!({
            "path": "src/m.test.ts",
            "kind": "removed_test_cases",
            "removed": 1,
            "deletedExports": ["src/m.ts#second"],
        })
    );
}

fn change_of_second(head_module: &str, case: &str) -> Outcome {
    RemovedCase {
        name: "",
        base_import: BOTH_IMPORT,
        case,
        head_module,
    }
    .outcome(1)
}

#[test]
fn a_kept_finding_says_why_it_was_not_excused() {
    for (head_module, case, reason) in [
        (MODULE, SECOND_CASE, "`src/m.ts` still exports `second`"),
        (
            &format!("{FIRST_ONLY}export const third = 3;\n"),
            SECOND_CASE,
            "the change also adds code to `src/m.ts`",
        ),
        (
            FIRST_ONLY,
            "it('second', async () => {\n  expect(second(await (await fetch('/a')).text())).toEqual(['a']);\n});\n",
            "it uses `fetch`, and codeint cannot prove that the change deleted it",
        ),
    ] {
        let expected = format!("on old line 7, {reason}");
        let outcome = change_of_second(head_module, case);
        assert_eq!(outcome.reasons.last(), Some(&expected));
    }
}

#[test]
fn an_excused_removal_names_the_files_that_gained_code() {
    let base_test = format!("{BOTH_IMPORT}\n{FIRST_CASE}\n{SECOND_CASE}");
    let head_test = format!("{FIRST_IMPORT}\n{FIRST_CASE}");
    let rewritten =
        "export const chunks = (line: string) => Array.from(line.matchAll(/[^,]+/g));\n";
    let scenario = Scenario {
        base: &[("src/m.ts", MODULE), ("src/m.test.ts", &base_test)],
        head: &[
            ("src/m.ts", FIRST_ONLY),
            ("src/other.ts", rewritten),
            ("src/m.test.ts", &head_test),
        ],
        removed: &[],
    };
    let outcome = outcome(&scenario, 0);
    assert_eq!(outcome.code_added_elsewhere, json!(["src/other.ts"]));

    let repo = change_repository(&scenario);
    for (format, expected) in [
        (
            "text",
            "Code added elsewhere, check that it does not replace the deleted exports:\n  - src/other.ts",
        ),
        (
            "markdown",
            "### Code added elsewhere\n\nCheck that these files do not replace the deleted exports.\n\n- `src/other.ts`",
        ),
        ("toon", "code_added_elsewhere[1]: src/other.ts"),
        ("sarif", "codeAddedElsewhere"),
    ] {
        let stdout = diff_in(repo.path(), format, 0);
        assert!(stdout.contains(expected), "{format}: {stdout}");
    }
}
