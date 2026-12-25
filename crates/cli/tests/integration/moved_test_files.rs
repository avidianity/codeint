use crate::accepted_test_removals::{
    REASON, assert_reported, diff, diff_with_entry, entry, removal, removals,
};
use crate::common::{init_git_repo, write_repo_file};

const MODULE_TEXT: &str = "export const a = () => 1;\nexport const b = () => 2;\nexport const c = () => 3;\nexport const d = () => 4;\n";
const DELETED: &str = "Removed 13 test cases and 13 assertions by deleting Test file";

fn similar_module_text() -> String {
    MODULE_TEXT.replace("=> 4", "=> 5")
}

fn typescript_cases(imports: &str, count: usize) -> String {
    let cases = (1..=count)
        .map(|n| format!("it('case {n}', () => {{\n  expect({n} + 1).toBe(1 + {n});\n}});\n"));
    format!("{imports}{}", cases.collect::<String>())
}

fn typescript_test(module: &str, count: usize) -> String {
    typescript_cases(&format!("import {{ a }} from '{module}';\n"), count)
}

fn rust_test() -> String {
    let cases =
        (1..=13).map(|n| format!("#[test]\nfn case_{n}() {{\n    assert_eq!(a(), {n});\n}}\n"));
    format!("use sample::a;\n{}", cases.collect::<String>())
}

fn dart_test(import: &str) -> String {
    let cases =
        (1..=13).map(|n| format!("  test('case {n}', () {{\n    expect(a(), {n});\n  }});\n"));
    format!(
        "import '{import}';\n\nvoid main() {{\n{}}}\n",
        cases.collect::<String>()
    )
}

struct Change<'a> {
    kept: &'a [(&'a str, &'a str)],
    moves: &'a [(&'a str, &'a str, &'a str, &'a str)],
}

impl Change<'_> {
    fn apply(&self) -> tempfile::TempDir {
        let old = self.moves.iter().map(|&(path, text, ..)| (path, text));
        let files: Vec<_> = self.kept.iter().copied().chain(old).collect();
        let repo = init_git_repo(&files);
        for (old_path, _, new_path, new_text) in self.moves {
            std::fs::remove_file(repo.path().join(old_path)).expect("remove the old file");
            write_repo_file(repo.path(), new_path, new_text);
        }
        repo
    }
}

const TYPESCRIPT_PACKAGE: &[(&str, &str)] = &[("src/m.ts", MODULE_TEXT)];
const RUST_PACKAGE: &[(&str, &str)] = &[
    (
        "Cargo.toml",
        "[package]\nname = \"sample\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    ),
    ("src/lib.rs", "pub fn a() -> i32 {\n    1\n}\n"),
];
const DART_PACKAGE: &[(&str, &str)] = &[
    ("pubspec.yaml", "name: sample\n"),
    ("lib/m.dart", "int a() => 1;\n"),
];

fn move_test(kept: &[(&str, &str)], old: (&str, &str), new: (&str, &str)) -> tempfile::TempDir {
    let moves = &[(old.0, old.1, new.0, new.1)];
    Change { kept, moves }.apply()
}

#[test]
fn a_test_file_moved_out_of_the_folder_that_makes_it_a_test_is_reported() {
    let in_folder = typescript_test("../m", 13);
    for (new_path, module) in [
        ("tests/m.ts", "../src/m"),
        ("test/helpers/m.ts", "../../src/m"),
        ("src/__tests__/helpers/m.ts", "../../m"),
    ] {
        let moved = typescript_test(module, 13);
        let repo = move_test(
            TYPESCRIPT_PACKAGE,
            ("src/__tests__/m.ts", &in_folder),
            (new_path, &moved),
        );
        assert_reported(repo.path(), "src/__tests__/m.ts", DELETED, new_path);

        let false_entry = entry(new_path, 1, 1, REASON);
        let report = diff_with_entry(repo.path(), &false_entry, 1);
        assert_eq!(
            removals(&report),
            [removal("src/__tests__/m.ts", DELETED)],
            "{new_path}"
        );
    }
}

#[test]
fn a_rust_test_file_that_cargo_no_longer_runs_is_reported() {
    let text = rust_test();
    for (old_path, new_path) in [
        ("tests/x.rs", "tests/sub/x.rs"),
        ("tests/x_test.rs", "tests/sub/x_test.rs"),
        ("tests/x.rs", "src/tests/x.rs"),
        ("tests/x.rs", "other/tests/x.rs"),
    ] {
        let repo = move_test(RUST_PACKAGE, (old_path, &text), (new_path, &text));
        assert_reported(repo.path(), old_path, DELETED, new_path);
    }
}

#[test]
fn a_dart_test_file_moved_out_of_the_test_folder_is_reported() {
    let repo = move_test(
        DART_PACKAGE,
        ("test/m_test.dart", &dart_test("package:sample/m.dart")),
        ("lib/m_test.dart", &dart_test("package:sample/m.dart")),
    );
    assert_reported(repo.path(), "test/m_test.dart", DELETED, "lib");
}

#[test]
fn a_test_file_that_keeps_its_kind_of_folder_only_moved() {
    let typescript = typescript_test("../m", 13);
    let rust = rust_test();
    let dart = dart_test("package:sample/m.dart");
    let from_other_folder = typescript_test("../../src/m", 13);
    for (kept, old, new) in [
        (
            TYPESCRIPT_PACKAGE,
            ("src/__tests__/m.ts", &typescript),
            ("src/__tests__/n.ts", &typescript),
        ),
        (
            TYPESCRIPT_PACKAGE,
            ("src/__tests__/m.ts", &typescript),
            ("lib/__tests__/m.ts", &from_other_folder),
        ),
        (RUST_PACKAGE, ("tests/x.rs", &rust), ("tests/y.rs", &rust)),
        (
            DART_PACKAGE,
            ("test/m_test.dart", &dart),
            ("test/n_test.dart", &dart),
        ),
    ] {
        let repo = move_test(kept, (old.0, old.1), (new.0, new.1));
        assert_eq!(
            removals(&diff(repo.path(), 0)),
            [],
            "{} to {}",
            old.0,
            new.0
        );
    }
}

#[test]
fn a_similar_test_file_of_another_module_does_not_replace_a_deleted_one() {
    let kept = &[("src/y.ts", MODULE_TEXT)];
    let old = typescript_test("../src/y", 13);
    let new = typescript_test("../src/z", 13);
    let repo = move_test(kept, ("tests/y.test.ts", &old), ("tests/z.test.ts", &new));
    write_repo_file(repo.path(), "src/z.ts", &similar_module_text());
    assert_reported(repo.path(), "tests/y.test.ts", DELETED, "src/y.ts stays");
}

#[test]
fn a_moved_test_file_must_keep_every_import_that_still_exists() {
    let kept = &[("src/y.ts", MODULE_TEXT), ("src/k.ts", MODULE_TEXT)];
    let both = "import { a } from '../src/y';\nimport { b } from '../src/k';\n";
    let old = typescript_cases(both, 13);
    let new = typescript_test("../src/y", 13);
    let repo = move_test(kept, ("tests/y.test.ts", &old), ("tests/z.test.ts", &new));
    assert_reported(repo.path(), "tests/y.test.ts", DELETED, "src/k.ts stays");
}

#[test]
fn a_test_file_that_moves_with_its_module_is_compared_with_its_old_version() {
    let repo = Change {
        kept: &[],
        moves: &[
            ("src/y.ts", MODULE_TEXT, "src/z.ts", &similar_module_text()),
            (
                "tests/y.test.ts",
                &typescript_test("../src/y", 13),
                "tests/z.test.ts",
                &typescript_test("../src/z", 12),
            ),
        ],
    }
    .apply();
    assert_eq!(
        removals(&diff(repo.path(), 1)),
        [
            removal("tests/z.test.ts", "Removed 1 assertion (13 to 12)"),
            removal("tests/z.test.ts", "Removed 1 test case (13 to 12)"),
        ]
    );
}

#[test]
fn a_test_file_without_known_modules_only_moved_when_its_text_is_unchanged() {
    let imports = |module: &str| format!("import {{ a }} from '{module}';\n");
    let old = typescript_cases(&imports("unknown-y"), 13);
    let new = typescript_cases(&imports("unknown-z"), 13);
    let from = "tests/y.test.ts";
    let to = "tests/z.test.ts";
    let unchanged = move_test(TYPESCRIPT_PACKAGE, (from, &old), (to, &old));
    assert_eq!(removals(&diff(unchanged.path(), 0)), []);
    let edited = move_test(TYPESCRIPT_PACKAGE, (from, &old), (to, &new));
    assert_reported(edited.path(), from, DELETED, "edited");
}

#[test]
fn a_module_deleted_with_its_test_file_is_excused_beside_a_similar_new_module() {
    let repo = move_test(
        &[("tests/y.test.ts", &typescript_test("../src/y", 13))],
        ("src/y.ts", MODULE_TEXT),
        ("src/z.ts", &similar_module_text()),
    );
    std::fs::remove_file(repo.path().join("tests/y.test.ts")).expect("delete Test file");
    assert_eq!(removals(&diff(repo.path(), 0)), []);
}
