use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};
use tempfile::TempDir;

#[test]
fn the_php_oracle_tracks_attribute_brackets_inside_function_bodies() {
    let available = Command::new("php")
        .args([
            "-r",
            "exit(version_compare(PHP_VERSION, '8.1.0', '>=') ? 0 : 1);",
        ])
        .status()
        .is_ok_and(|status| status.success());
    if !available {
        return;
    }
    let dir = TempDir::new().expect("temp dir");
    let source = "<?php\nfunction outer(): callable {\n    return function (\n        #[\\SensitiveParameter]\n        string $secret\n    ): bool {\n        return $secret !== '';\n    };\n}\n";
    std::fs::write(dir.path().join("attr.php"), source).expect("write source");
    std::fs::write(dir.path().join("paths"), b"attr.php\0").expect("write paths");
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("oracles/php/oracle.php");
    let out = Command::new("php")
        .args([script.as_os_str(), "paths".as_ref()])
        .current_dir(dir.path())
        .output()
        .expect("invoke php");
    assert!(out.status.success(), "{out:?}");
    let record: Value = serde_json::from_slice(&out.stdout).expect("json record");
    assert_eq!(
        record,
        json!({"path": "attr.php", "functions": [[2, 9, 0], [3, 8, 0]], "imports": []})
    );
}
