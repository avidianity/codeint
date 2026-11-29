use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};
use tempfile::TempDir;

fn run_php_oracle(filename: &str, source: &str) -> Option<Value> {
    let available = Command::new("php")
        .args([
            "-r",
            "exit(version_compare(PHP_VERSION, '8.1.0', '>=') ? 0 : 1);",
        ])
        .status()
        .is_ok_and(|status| status.success());
    if !available {
        return None;
    }
    let dir = TempDir::new().expect("temp dir");
    std::fs::write(dir.path().join(filename), source).expect("write source");
    std::fs::write(dir.path().join("paths"), format!("{filename}\0")).expect("write paths");
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("oracles/php/oracle.php");
    let out = Command::new("php")
        .args([script.as_os_str(), "paths".as_ref()])
        .current_dir(dir.path())
        .output()
        .expect("invoke php");
    assert!(out.status.success(), "{out:?}");
    Some(serde_json::from_slice(&out.stdout).expect("json record"))
}

#[test]
fn the_php_oracle_tracks_attribute_brackets_inside_function_bodies() {
    let source = "<?php\nfunction outer(): callable {\n    return function (\n        #[\\SensitiveParameter]\n        string $secret\n    ): bool {\n        return $secret !== '';\n    };\n}\n";
    let Some(record) = run_php_oracle("attr.php", source) else {
        return;
    };
    assert_eq!(
        record,
        json!({"path": "attr.php", "functions": [[2, 9, 0], [3, 8, 0]], "imports": []})
    );
}

#[test]
fn the_php_oracle_ignores_attribute_like_text_inside_interpolated_strings() {
    let source = "<?php\nfunction formatTag(string $name): string {\n    return \"#[$name\";\n}\nfunction nextFn(int $x): int {\n    return $x > 0 ? $x : 0;\n}\n";
    let Some(record) = run_php_oracle("interp.php", source) else {
        return;
    };
    assert_eq!(
        record,
        json!({"path": "interp.php", "functions": [[2, 4, 0], [5, 7, 1]], "imports": []})
    );
}
