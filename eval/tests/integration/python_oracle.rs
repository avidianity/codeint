use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};
use tempfile::TempDir;

const CALC: &str = "import os\nfrom a import b\n\n\ndef classify(v):\n    if v > 0 and v < 10:\n        return 1\n    return os.sep\n";

fn python_is_new_enough() -> bool {
    Command::new("python3")
        .args([
            "-c",
            "import sys; sys.exit(0 if sys.version_info >= (3, 12) else 1)",
        ])
        .status()
        .is_ok_and(|status| status.success())
}

fn require_python() -> bool {
    if python_is_new_enough() {
        return true;
    }
    eprintln!("SKIPPED: python3 3.12 or newer is not available, so the Python oracle is untested");
    false
}

#[test]
fn the_python_oracle_reports_functions_decision_points_imports_and_syntax_errors() {
    if !require_python() {
        return;
    }
    let checkout = TempDir::new().expect("checkout folder");
    std::fs::write(checkout.path().join("calc.py"), CALC).expect("write calc.py");
    std::fs::write(checkout.path().join("broken.py"), "def broken(:\n").expect("write broken.py");
    std::fs::write(checkout.path().join("list.txt"), "calc.py\0broken.py\0").expect("write list");

    let output = Command::new("python3")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("oracles/python/oracle.py"))
        .arg("list.txt")
        .current_dir(checkout.path())
        .output()
        .expect("run the oracle");

    assert!(output.status.success(), "{output:?}");
    let records: Vec<Value> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| serde_json::from_str(line).expect("one JSON record per line"))
        .collect();
    assert_eq!(records.len(), 2, "{records:?}");
    assert_eq!(
        records[0],
        json!({"path": "calc.py", "functions": [[5, 8, 2]], "imports": ["from a import b", "os"]})
    );
    assert_eq!(records[1]["path"], "broken.py");
    assert!(
        records[1]["error"]
            .as_str()
            .is_some_and(|error| error.contains("invalid syntax")),
        "{records:?}"
    );
}

fn run_oracle_on(checkout: &Path, paths: &[&str]) -> Vec<Value> {
    let mut listing = String::new();
    for path in paths {
        listing.push_str(path);
        listing.push('\0');
    }
    std::fs::write(checkout.join("list.bin"), listing).expect("write list");
    let output = Command::new("python3")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("oracles/python/oracle.py"))
        .arg("list.bin")
        .current_dir(checkout)
        .output()
        .expect("run the oracle");
    assert!(output.status.success(), "{output:?}");
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| serde_json::from_str(line).expect("one JSON record per line"))
        .collect()
}

fn assert_oracle_record(file_name: &str, bytes: &[u8], expected: Value) {
    if !require_python() {
        return;
    }
    let checkout = TempDir::new().expect("checkout folder");
    std::fs::write(checkout.path().join(file_name), bytes).expect("write source file");

    let records = run_oracle_on(checkout.path(), &[file_name]);

    assert_eq!(records, vec![expected]);
}

#[test]
fn the_python_oracle_preserves_names_in_a_from_import() {
    assert_oracle_record(
        "counts.py",
        include_bytes!("../fixtures/python/grouped_from_imports.py"),
        json!({"path": "counts.py", "functions": [[3, 6, 1]], "imports": [
            ".sibling", "another", "from .pkg import Alpha,Zeta", "from K import B",
            "from collections import Counter,defaultdict", "from names import K", "from K import A", "K.sub"
        ]}),
    );
}

#[test]
fn the_python_oracle_only_reads_encoding_declarations_on_the_first_two_physical_lines() {
    let source = include_str!("../fixtures/python/late_coding_cookie.py").replace('\n', "\r");
    assert_oracle_record(
        "cr.py",
        source.as_bytes(),
        json!({"path": "cr.py", "functions": [], "imports": ["from names import K"]}),
    );
}

#[test]
fn the_python_oracle_reads_a_non_utf8_comment_on_the_encoding_declaration() {
    let source: Vec<u8> = include_str!("../fixtures/python/latin1_import.py")
        .chars()
        .map(|character| u8::try_from(character).expect("Latin-1 character"))
        .collect();
    assert_oracle_record(
        "latin_import.py",
        &source,
        json!({"path": "latin_import.py", "functions": [], "imports": ["from names import café"]}),
    );
}

#[test]
fn the_python_oracle_honors_a_coding_declaration_on_a_non_utf8_file() {
    assert_oracle_record(
        "latin.py",
        b"# -*- coding: latin-1 -*-\nimport os\n\n\ndef f():\n    return \"caf\xe9\"\n",
        json!({"path": "latin.py", "functions": [[5, 6, 0]], "imports": ["os"]}),
    );
}

#[test]
fn the_python_oracle_reads_paths_that_contain_a_newline() {
    assert_oracle_record(
        "odd\nname.py",
        b"def f():\n    return 1\n",
        json!({"path": "odd\nname.py", "functions": [[1, 2, 0]], "imports": []}),
    );
}
