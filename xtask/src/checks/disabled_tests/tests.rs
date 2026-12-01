use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use super::disabled_test_targets;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempWorkspace {
    root: PathBuf,
}

impl TempWorkspace {
    fn new(name: &str) -> Self {
        let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "codeint-disabled-tests-{name}-{}-{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create temp workspace");
        Self { root }
    }

    fn write(&self, relative: &str, content: &str) {
        let path = self.root.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create parent dirs");
        }
        fs::write(path, content).expect("write fixture file");
    }
}

impl Drop for TempWorkspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn crate_with_doctest_false_fails_when_doc_example_is_added() {
    let workspace = TempWorkspace::new("doctest-fence");
    workspace.write("Cargo.toml", "[workspace]\nmembers = [\"crates/sample\"]\n");
    workspace.write(
        "crates/sample/Cargo.toml",
        "[package]\nname = \"sample\"\nversion = \"0.1.0\"\n\n[lib]\ndoctest = false\n",
    );
    workspace.write(
        "crates/sample/src/lib.rs",
        "/// Example:\n/// ```rust\n/// assert_eq!(1 + 1, 2);\n/// ```\npub fn add() -> u32 { 2 }\n",
    );

    let violations = disabled_test_targets(&workspace.root).expect("run check");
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
    let workspace = TempWorkspace::new("doctest-wit");
    workspace.write("Cargo.toml", "[workspace]\nmembers = [\"crates/sample\"]\n");
    workspace.write(
        "crates/sample/Cargo.toml",
        "[package]\nname = \"sample\"\nversion = \"0.1.0\"\n\n[lib]\ndoctest = false\n",
    );
    workspace.write(
        "crates/sample/src/lib.rs",
        "wit_bindgen::generate!({ path: \"wit\" });\n",
    );

    let violations = disabled_test_targets(&workspace.root).expect("run check");
    assert_eq!(
        violations.len(),
        1,
        "expected 1 violation, got {violations:?}"
    );
    assert!(violations[0].contains("doctest = false"));
}

#[test]
fn crate_with_lib_or_bin_test_false_fails_when_unit_test_is_added() {
    let workspace = TempWorkspace::new("unit-test");
    workspace.write("Cargo.toml", "[workspace]\nmembers = [\"crates/sample\"]\n");
    workspace.write(
        "crates/sample/Cargo.toml",
        "[package]\nname = \"sample\"\nversion = \"0.1.0\"\n\n[lib]\ntest = false\n\n[[bin]]\nname = \"sample\"\npath = \"src/main.rs\"\ntest = false\n",
    );
    workspace.write(
        "crates/sample/src/lib.rs",
        "#[test]\nfn hidden_lib_test() {}\n",
    );
    workspace.write(
        "crates/sample/src/main.rs",
        "fn main() {}\n#[test]\nfn hidden_bin_test() {}\n",
    );

    let violations = disabled_test_targets(&workspace.root).expect("run check");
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
    let workspace = TempWorkspace::new("clean");
    workspace.write("Cargo.toml", "[workspace]\nmembers = [\"crates/sample\"]\n");
    workspace.write(
        "crates/sample/Cargo.toml",
        "[package]\nname = \"sample\"\nversion = \"0.1.0\"\n\n[lib]\ntest = false\ndoctest = false\n\n[[bin]]\nname = \"sample\"\npath = \"src/main.rs\"\ntest = false\n",
    );
    workspace.write(
        "crates/sample/src/lib.rs",
        "pub fn answer() -> u32 { 42 }\n",
    );
    workspace.write("crates/sample/src/main.rs", "fn main() {}\n");

    let violations = disabled_test_targets(&workspace.root).expect("run check");
    assert!(
        violations.is_empty(),
        "expected no violations, got {violations:?}"
    );
}
