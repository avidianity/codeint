use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};

use super::disabled_test_targets;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn run_on_single_crate(label: &str, manifest: &str, sources: &[(&str, &str)]) -> Vec<String> {
    let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "codeint-disabled-tests-{label}-{}-{id}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("crates/sample/src")).expect("create fixture workspace");
    fs::write(
        root.join("Cargo.toml"),
        "[workspace]\nmembers = [\"crates/sample\"]\n",
    )
    .expect("write root manifest");
    fs::write(root.join("crates/sample/Cargo.toml"), manifest).expect("write member manifest");
    for (relative, body) in sources {
        fs::write(root.join("crates/sample").join(relative), body).expect("write source file");
    }
    let result = disabled_test_targets(&root).expect("run disabled_test_targets");
    let _ = fs::remove_dir_all(&root);
    result
}

#[test]
fn crate_with_doctest_false_fails_when_doc_example_is_added() {
    let violations = run_on_single_crate(
        "doctest-fence",
        "[package]\nname = \"sample\"\nversion = \"0.1.0\"\n\n[lib]\ndoctest = false\n",
        &[(
            "src/lib.rs",
            "/// Example:\n/// ```rust\n/// assert_eq!(1 + 1, 2);\n/// ```\npub fn add() -> u32 { 2 }\n",
        )],
    );
    assert_eq!(
        violations.len(),
        1,
        "expected 1 violation, got {violations:?}"
    );
    assert!(violations[0].contains("crates/sample/src/lib.rs:2"));
    assert!(violations[0].contains("doctest = false"));
}

#[test]
fn crate_with_doctest_false_fails_when_wit_bindgen_generates_doctests() {
    let violations = run_on_single_crate(
        "doctest-wit",
        "[package]\nname = \"sample\"\nversion = \"0.1.0\"\n\n[lib]\ndoctest = false\n",
        &[("src/lib.rs", "wit_bindgen::generate!({ path: \"wit\" });\n")],
    );
    assert_eq!(
        violations.len(),
        1,
        "expected 1 violation, got {violations:?}"
    );
    assert!(violations[0].contains("doctest = false"));
}

#[test]
fn crate_with_lib_or_bin_test_false_fails_when_unit_test_is_added() {
    let violations = run_on_single_crate(
        "unit-test",
        "[package]\nname = \"sample\"\nversion = \"0.1.0\"\n\n[lib]\ntest = false\n\n[[bin]]\nname = \"sample\"\npath = \"src/main.rs\"\ntest = false\n",
        &[
            ("src/lib.rs", "#[test]\nfn hidden_lib_test() {}\n"),
            (
                "src/main.rs",
                "fn main() {}\n#[test]\nfn hidden_bin_test() {}\n",
            ),
        ],
    );
    assert_eq!(
        violations.len(),
        2,
        "expected 2 violations, got {violations:?}"
    );
    assert!(violations.iter().any(|v| v.contains("src/lib.rs:1")));
    assert!(violations.iter().any(|v| v.contains("src/main.rs:2")));
}

#[test]
fn clean_crate_with_disabled_empty_targets_passes() {
    let violations = run_on_single_crate(
        "clean",
        "[package]\nname = \"sample\"\nversion = \"0.1.0\"\n\n[lib]\ntest = false\ndoctest = false\n\n[[bin]]\nname = \"sample\"\npath = \"src/main.rs\"\ntest = false\n",
        &[
            ("src/lib.rs", "pub fn answer() -> u32 { 42 }\n"),
            ("src/main.rs", "fn main() {}\n"),
        ],
    );
    assert!(
        violations.is_empty(),
        "expected no violations, got {violations:?}"
    );
}
