use rayon::prelude::*;
use serde_json::{Value, json};

use crate::accepted_test_removals::{REASON, diff_with_entry, entry, removal, removals};
use crate::common::{init_git_repo, run_codeint_output, write_repo_file};

const MODULE: &str = "export const a = () => 1;\nexport const b = () => 2;\nexport const c = () => 3;\nexport const d = () => 4;\n";
const CARGO: &str = "[package]\nname = \"sample\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
const RUST_LIB: &str = "pub fn a() -> i32 {\n    1\n}\n";

type Files = Vec<(&'static str, String)>;

struct Move {
    name: &'static str,
    kept: Files,
    old: Files,
    new: Files,
}

fn cases(count: usize, case: impl Fn(usize) -> String) -> String {
    (1..=count).map(case).collect()
}

fn ts_test(function: &str, module: &str, count: usize) -> String {
    let body = cases(count, |n| {
        format!("it('case {n}', () => {{\n  expect({n} + 1).toBe(1 + {n});\n}});\n")
    });
    format!("import {{ {function} }} from '{module}';\n{body}")
}

fn rust_test(import: &str) -> String {
    let body = cases(13, |n| {
        format!("#[test]\nfn case_{n}() {{\n    assert_eq!({n} + 1, 1 + {n});\n}}\n")
    });
    format!("use {import};\n{body}")
}

fn python_test(function: &str) -> String {
    let body = cases(13, |n| {
        format!("def test_case_{n}():\n    assert {n} + 1 == 1 + {n}\n\n")
    });
    format!("from pkg import {function}\n\n{body}")
}

fn dart_test(function: &str) -> String {
    let body = cases(13, |n| {
        format!("  test('case {n}', () {{\n    expect({n} + 1, 1 + {n});\n  }});\n")
    });
    format!("import 'package:s/s.dart' show {function};\n\nvoid main() {{\n{body}}}\n")
}

fn move_of_ts_test(name: &'static str, old: &'static str, new: &'static str) -> Move {
    let import = |path: &str| match path {
        "src/__tests__/m.ts" => "../m",
        "test/helpers/m.ts" => "../../src/m",
        "src/tests/m.ts" => "../m",
        "src/keep.ts" => "./m",
        _ => "../src/m",
    };
    Move {
        name,
        kept: vec![("src/m.ts", MODULE.to_owned())],
        old: vec![(old, ts_test("a", import(old), 13))],
        new: vec![(new, ts_test("a", import(new), 13))],
    }
}

fn similar_ts_test_of_other_code(name: &'static str, module: &str, other: &str) -> Move {
    Move {
        name,
        kept: vec![
            ("src/m.ts", MODULE.to_owned()),
            (
                "src/index.ts",
                "export * from './m';\nexport * from './z';\n".to_owned(),
            ),
            ("src/z.ts", "export const z = () => 9;\n".to_owned()),
        ],
        old: vec![("tests/m.test.ts", ts_test("a", module, 13))],
        new: vec![("tests/z.test.ts", ts_test("z", other, 13))],
    }
}

fn moves_reported_as_deletions() -> Vec<Move> {
    let mut one_case_removed = move_of_ts_test(
        "rename and remove one case",
        "tests/m.test.ts",
        "tests/n.test.ts",
    );
    one_case_removed.new = vec![("tests/n.test.ts", ts_test("a", "../src/m", 12))];
    let mut gutted = move_of_ts_test(
        "rename and remove every assertion",
        "tests/m.test.ts",
        "tests/n.test.ts",
    );
    gutted.new = vec![(
        "tests/n.test.ts",
        cases(13, |n| format!("it('case {n}', () => {{}});\n")),
    )];
    let rust = |name, lib: &str, old, old_import, new, new_import| Move {
        name,
        kept: vec![
            ("Cargo.toml", CARGO.to_owned()),
            ("src/lib.rs", lib.to_owned()),
            ("src/users.rs", RUST_LIB.to_owned()),
            ("src/orders.rs", RUST_LIB.replace(" a(", " z(")),
        ],
        old: vec![(old, rust_test(old_import))],
        new: vec![(new, rust_test(new_import))],
    };
    let rust_barrel = "mod orders;\nmod users;\npub use orders::z;\npub use users::a;\n";
    vec![
        move_of_ts_test("rename only", "tests/m.test.ts", "tests/n.test.ts"),
        one_case_removed,
        gutted,
        move_of_ts_test("to a source name", "tests/m.test.ts", "src/keep.ts"),
        move_of_ts_test("to a plain name", "tests/m.test.ts", "tests/keep.ts"),
        move_of_ts_test("to another suffix", "tests/m.test.ts", "tests/m_test.ts"),
        move_of_ts_test("to _spec", "tests/m.test.ts", "tests/m_spec.ts"),
        move_of_ts_test("to Vue", "tests/m.test.ts", "tests/m.test.vue"),
        move_of_ts_test("out of __tests__", "src/__tests__/m.ts", "tests/m.ts"),
        move_of_ts_test("to helpers", "src/__tests__/m.ts", "test/helpers/m.ts"),
        move_of_ts_test("to another root", "tests/m.ts", "src/tests/m.ts"),
        rust(
            "Rust subfolder",
            rust_barrel,
            "tests/x.rs",
            "sample::a",
            "tests/sub/x.rs",
            "sample::a",
        ),
        rust(
            "Rust barrel",
            rust_barrel,
            "tests/users.rs",
            "sample::a",
            "tests/orders.rs",
            "sample::z",
        ),
        similar_ts_test_of_other_code("test of another module", "../src/m", "../src/z"),
        similar_ts_test_of_other_code("barrel folder", "../src", "../src"),
        similar_ts_test_of_other_code("barrel file", "../src/index", "../src/index"),
        Move {
            name: "two functions of one module",
            kept: vec![("src/m.ts", MODULE.to_owned())],
            old: vec![("tests/a.test.ts", ts_test("a", "../src/m", 13))],
            new: vec![("tests/b.test.ts", ts_test("b", "../src/m", 13))],
        },
        Move {
            name: "Python barrel",
            kept: vec![
                (
                    "pkg/__init__.py",
                    "from .users import a\nfrom .orders import z\n".to_owned(),
                ),
                ("pkg/users.py", "def a():\n    return 1\n".to_owned()),
                ("pkg/orders.py", "def z():\n    return 9\n".to_owned()),
            ],
            old: vec![("tests/test_users.py", python_test("a"))],
            new: vec![("tests/test_orders.py", python_test("z"))],
        },
        Move {
            name: "Dart barrel",
            kept: vec![
                ("pubspec.yaml", "name: s\n".to_owned()),
                (
                    "lib/s.dart",
                    "export 'users.dart';\nexport 'orders.dart';\n".to_owned(),
                ),
                ("lib/users.dart", "int a() => 1;\n".to_owned()),
                ("lib/orders.dart", "int z() => 9;\n".to_owned()),
            ],
            old: vec![("test/users_test.dart", dart_test("a"))],
            new: vec![("test/orders_test.dart", dart_test("z"))],
        },
    ]
}

fn moves_that_pass() -> Vec<Move> {
    let rust_module = |tests: &str| format!("{RUST_LIB}\n#[cfg(test)]\nmod {tests};\n");
    let old_module_and_test = || {
        vec![
            ("src/m.ts", MODULE.to_owned()),
            ("tests/m.test.ts", ts_test("a", "../src/m", 13)),
        ]
    };
    vec![
        Move {
            name: "module and test renamed",
            kept: vec![],
            old: old_module_and_test(),
            new: vec![
                ("src/n.ts", MODULE.to_owned()),
                ("tests/n.test.ts", ts_test("a", "../src/n", 13)),
            ],
        },
        Move {
            name: "Rust folder with mod.rs and tests.rs",
            kept: vec![("Cargo.toml", CARGO.to_owned())],
            old: vec![
                ("src/lib.rs", "pub mod p;\n".to_owned()),
                ("src/p/mod.rs", rust_module("tests")),
                ("src/p/tests.rs", rust_test("super::*")),
            ],
            new: vec![
                ("src/lib.rs", "pub mod q;\n".to_owned()),
                ("src/q/mod.rs", rust_module("tests")),
                ("src/q/tests.rs", rust_test("super::*")),
            ],
        },
        Move {
            name: "Rust file with a tests.rs beside it",
            kept: vec![("Cargo.toml", CARGO.to_owned())],
            old: vec![
                ("src/lib.rs", "pub mod p;\n".to_owned()),
                ("src/p.rs", rust_module("tests")),
                ("src/p/tests.rs", rust_test("super::*")),
            ],
            new: vec![
                ("src/lib.rs", "pub mod q;\n".to_owned()),
                ("src/q.rs", rust_module("tests")),
                ("src/q/tests.rs", rust_test("super::*")),
            ],
        },
        Move {
            name: "Rust crate folder",
            kept: vec![(
                "Cargo.toml",
                "[workspace]\nmembers = [\"crates/*\"]\n".to_owned(),
            )],
            old: vec![
                ("crates/one/Cargo.toml", CARGO.to_owned()),
                ("crates/one/src/lib.rs", "pub mod p;\n".to_owned()),
                ("crates/one/src/p.rs", rust_module("tests")),
                ("crates/one/src/p/tests.rs", rust_test("super::*")),
            ],
            new: vec![
                ("crates/two/Cargo.toml", CARGO.to_owned()),
                ("crates/two/src/lib.rs", "pub mod p;\n".to_owned()),
                ("crates/two/src/p.rs", rust_module("tests")),
                ("crates/two/src/p/tests.rs", rust_test("super::*")),
            ],
        },
    ]
}

impl Move {
    fn apply(&self) -> tempfile::TempDir {
        let before: Vec<_> = [&self.kept, &self.old]
            .into_iter()
            .flatten()
            .map(|(path, text)| (*path, text.as_str()))
            .collect();
        let repo = init_git_repo(&before);
        for (path, _) in &self.old {
            std::fs::remove_file(repo.path().join(path)).expect("remove the old file");
        }
        for (path, text) in &self.new {
            write_repo_file(repo.path(), path, text);
        }
        repo
    }
}

fn verdict(case: &Move) -> String {
    let repo = case.apply();
    let output = run_codeint_output(repo.path(), &["diff", "HEAD", "--format", "json", "--all"]);
    let report: Value = serde_json::from_slice(&output.stdout).expect("valid diff json");
    let deletions: Vec<String> = removals(&report)
        .into_iter()
        .map(|(path, detail)| format!("{path}: {}", detail.replace(" and 13 assertions", "")))
        .collect();
    format!("{} {:?} {deletions:?}", case.name, output.status.code())
}

#[test]
fn every_reviewed_move_gets_the_verdict_of_0_14_0() {
    let (reported, passing) = (moves_reported_as_deletions(), moves_that_pass());
    let expected_deletions = reported.iter().map(|case| {
        let deletion = format!(
            "{}: Removed 13 test cases by deleting Test file",
            case.old[0].0
        );
        format!("{} Some(1) {:?}", case.name, [deletion])
    });
    let expected_passes = passing
        .iter()
        .map(|case| format!("{} Some(0) []", case.name));
    let expected: Vec<String> = expected_deletions.chain(expected_passes).collect();
    let all_cases: Vec<&Move> = reported.iter().chain(&passing).collect();
    let verdicts: Vec<String> = all_cases.into_par_iter().map(verdict).collect();
    assert_eq!(verdicts, expected);
}

#[test]
fn an_entry_accepts_a_reported_move_only_with_the_counts_of_the_finding() {
    let old = "src/__tests__/m.ts";
    let repo = move_of_ts_test("out of __tests__", old, "tests/m.ts").apply();
    let finding = removal(
        old,
        "Removed 13 test cases and 13 assertions by deleting Test file",
    );
    for false_entry in [
        entry(old, 13, 0, REASON),
        entry(old, 1, 1, REASON),
        entry("tests/m.ts", 1, 1, REASON),
        entry("tests/m.ts", 13, 13, REASON),
    ] {
        let report = diff_with_entry(repo.path(), &false_entry, 1);
        assert_eq!(removals(&report), std::slice::from_ref(&finding));
        assert_eq!(report["unmatched_test_removals"], json!([false_entry]));
    }
    let exact = entry(old, 13, 13, REASON);
    let report = diff_with_entry(repo.path(), &exact, 0);
    assert_eq!(removals(&report), []);
    assert_eq!(report["accepted_test_removals"], json!([exact]));
}

#[test]
fn an_entry_for_a_move_without_a_finding_is_unmatched() {
    moves_that_pass().into_par_iter().for_each(|case| {
        let repo = case.apply();
        for assertions in [0, 13] {
            let (old_test, _) = case.old.last().expect("an old Test file");
            let false_entry = entry(old_test, 13, assertions, REASON);
            let report = diff_with_entry(repo.path(), &false_entry, 0);
            assert_eq!(
                report["unmatched_test_removals"],
                json!([false_entry]),
                "{}",
                case.name
            );
            assert!(report.get("accepted_test_removals").is_none());
        }
    });
}

fn failing_moved_module_removals(
    name: &'static str,
    new: Vec<(&'static str, String)>,
) -> Vec<(String, String)> {
    let case = Move {
        name,
        kept: vec![],
        old: vec![
            ("src/m.ts", MODULE.to_owned()),
            ("tests/m.test.ts", ts_test("a", "../src/m", 13)),
        ],
        new,
    };
    let repo = case.apply();
    let output = run_codeint_output(repo.path(), &["diff", "HEAD", "--format", "json", "--all"]);
    assert_eq!(output.status.code(), Some(1), "{name}");
    let report: Value = serde_json::from_slice(&output.stdout).expect("valid diff json");
    removals(&report)
}

#[test]
fn reports_removals_when_a_test_file_moves_with_its_renamed_module() {
    let one_removed = failing_moved_module_removals(
        "module and test renamed, one case removed",
        vec![
            ("src/n.ts", MODULE.to_owned()),
            ("tests/n.test.ts", ts_test("a", "../src/n", 12)),
        ],
    );
    assert_eq!(
        one_removed,
        vec![
            removal("tests/n.test.ts", "Removed 1 assertion (13 to 12)"),
            removal("tests/n.test.ts", "Removed 1 test case (13 to 12)"),
        ]
    );

    let assertions_removed = failing_moved_module_removals(
        "module and test renamed, every assertion removed",
        vec![
            ("src/n.ts", MODULE.to_owned()),
            (
                "tests/n.test.ts",
                format!(
                    "import {{ a }} from '../src/n';\n{}",
                    cases(13, |n| format!("it('case {n}', () => {{}});\n"))
                ),
            ),
        ],
    );
    assert!(!assertions_removed.is_empty());

    let test_deleted = failing_moved_module_removals(
        "module renamed without change, test deleted",
        vec![("src/n.ts", MODULE.to_owned())],
    );
    assert_eq!(
        test_deleted,
        vec![removal(
            "tests/m.test.ts",
            "Removed 13 test cases and 13 assertions by deleting Test file",
        )]
    );
}

#[test]
fn reports_removals_when_module_is_renamed_with_an_edit() {
    let edited_module = MODULE.replace("=> 4", "=> 5");

    let all_kept = Move {
        name: "module renamed with edit, all 13 cases kept",
        kept: vec![],
        old: vec![
            ("src/m.ts", MODULE.to_owned()),
            ("tests/m.test.ts", ts_test("a", "../src/m", 13)),
        ],
        new: vec![
            ("src/n.ts", edited_module.clone()),
            ("tests/n.test.ts", ts_test("a", "../src/n", 13)),
        ],
    };
    assert_eq!(
        verdict(&all_kept),
        "module renamed with edit, all 13 cases kept Some(0) []"
    );

    let twelve_kept = failing_moved_module_removals(
        "module renamed with edit, 12 of 13 cases kept",
        vec![
            ("src/n.ts", edited_module.clone()),
            ("tests/n.test.ts", ts_test("a", "../src/n", 12)),
        ],
    );
    assert_eq!(
        twelve_kept,
        vec![
            removal("tests/n.test.ts", "Removed 1 assertion (13 to 12)"),
            removal("tests/n.test.ts", "Removed 1 test case (13 to 12)"),
        ]
    );

    let expected_deleted = vec![removal(
        "tests/m.test.ts",
        "Removed 13 test cases and 13 assertions by deleting Test file",
    )];
    for (name, kept_cases) in [
        ("module renamed with edit, 6 of 13 cases kept", Some(6)),
        ("module renamed with edit, 2 of 13 cases kept", Some(2)),
        ("module renamed with edit, test deleted", None),
    ] {
        let mut new_files = vec![("src/n.ts", edited_module.clone())];
        if let Some(count) = kept_cases {
            new_files.push(("tests/n.test.ts", ts_test("a", "../src/n", count)));
        }
        assert_eq!(
            failing_moved_module_removals(name, new_files),
            expected_deleted
        );
    }

    let similar_new_module = MODULE.replace("=> 4", "=> 9");
    assert_eq!(
        failing_moved_module_removals(
            "module and test deleted beside a similar module",
            vec![("src/z.ts", similar_new_module)],
        ),
        expected_deleted
    );

    let unrelated_new_module = Move {
        name: "module and test deleted beside an unrelated module",
        kept: vec![],
        old: vec![
            ("src/m.ts", MODULE.to_owned()),
            ("tests/m.test.ts", ts_test("a", "../src/m", 13)),
        ],
        new: vec![(
            "src/z.ts",
            "export function unrelated(value: number): number {\n  return value * 10;\n}\n"
                .to_owned(),
        )],
    };
    assert_eq!(
        verdict(&unrelated_new_module),
        "module and test deleted beside an unrelated module Some(0) []"
    );
}
