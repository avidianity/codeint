use tempfile::TempDir;

use super::*;

#[test]
fn versions_parse_from_each_runtime_banner() {
    assert_eq!(parse_version("Python 3.15.2"), Some((3, 15)));
    assert_eq!(
        parse_version("go version go1.27.2 darwin/arm64"),
        Some((1, 27))
    );
    assert_eq!(parse_version("8.5.11"), Some((8, 5)));
    assert_eq!(
        parse_version("Dart SDK version: 3.11.0 (stable) on \"macos_arm64\""),
        Some((3, 11))
    );
    assert_eq!(parse_version("10.0.400"), Some((10, 0)));
    assert_eq!(parse_version("8.0.100"), Some((8, 0)));
    assert_eq!(parse_version("no digits"), None);
}

fn prepare_php_oracle(workspace: &Path) -> Option<OracleCommand> {
    let mut oracles = prepare_oracles(["php"], workspace, &BTreeMap::new());
    match oracles.remove("php")? {
        PreparedOracle::Ready(command) => Some(command),
        PreparedOracle::Unavailable(reason) => {
            eprintln!("SKIPPED: {reason}");
            None
        }
    }
}

fn run_php_oracle_on(files: &[(&str, &str)]) -> Option<Vec<OracleFile>> {
    let workspace = TempDir::new().expect("oracle workspace");
    let oracle = prepare_php_oracle(workspace.path())?;
    let checkout = TempDir::new().expect("checkout folder");
    let scratch = TempDir::new().expect("scratch folder");
    let mut paths = Vec::with_capacity(files.len());
    for (name, source) in files {
        std::fs::write(checkout.path().join(name), source).expect("write php fixture");
        paths.push(*name);
    }
    Some(run_oracle(&oracle, checkout.path(), scratch.path(), &paths).expect("run php oracle"))
}

#[test]
fn php_oracle_parses_short_open_tags_regardless_of_host_php_ini() {
    let Some(records) = run_php_oracle_on(&[("short.php", "<?\nrequire_once('a.inc');\n")]) else {
        return;
    };
    assert_eq!(records.len(), 1);
    assert!(!records[0].is_unparsable(), "{records:?}");
    assert_eq!(records[0].imports(), &["req:a.inc".to_owned()]);
}

#[test]
fn php_oracle_parses_xml_prolog_files_via_short_open_tag_fallback() {
    let Some(records) = run_php_oracle_on(&[(
        "template.php",
        "<?xml version=\"1.0\"?>\n<?php function f() { return 1; }\n",
    )]) else {
        return;
    };
    assert_eq!(records.len(), 1);
    assert!(!records[0].is_unparsable(), "{records:?}");
    assert_eq!(records[0].functions(), &[[2, 2, 0]]);
}

#[test]
fn php_oracle_still_marks_genuinely_broken_php_files_unparsable() {
    let Some(records) = run_php_oracle_on(&[("broken.php", "<?php function broken( {\n")]) else {
        return;
    };
    assert_eq!(records.len(), 1);
    assert!(records[0].is_unparsable(), "{records:?}");
}

#[test]
fn php_oracle_fallback_replaces_only_recovered_files_in_a_mixed_batch() {
    let Some(records) = run_php_oracle_on(&[
        ("short.php", "<?\nrequire_once('a.inc');\n"),
        (
            "template.php",
            "<?xml version=\"1.0\"?>\n<?php function f() { return 1; }\n",
        ),
        ("broken.php", "<?php function broken( {\n"),
    ]) else {
        return;
    };
    assert_eq!(records.len(), 3);
    assert_eq!(records[0].path, "short.php");
    assert!(!records[0].is_unparsable(), "{records:?}");
    assert_eq!(records[0].imports(), &["req:a.inc".to_owned()]);
    assert_eq!(records[1].path, "template.php");
    assert!(!records[1].is_unparsable(), "{records:?}");
    assert_eq!(records[1].functions(), &[[2, 2, 0]]);
    assert_eq!(records[2].path, "broken.php");
    assert!(records[2].is_unparsable(), "{records:?}");
}

#[test]
fn php_oracle_does_not_mask_broken_short_open_tag_files() {
    let Some(records) = run_php_oracle_on(&[("broken_short.php", "<? function broken( {\n")])
    else {
        return;
    };
    assert_eq!(records.len(), 1);
    assert!(records[0].is_unparsable(), "{records:?}");
}

#[test]
fn csharp_runtime_is_registered_with_dotnet_eight_minimum() {
    let runtime = RUNTIMES
        .iter()
        .find(|entry| entry.language == "csharp")
        .expect("csharp runtime entry");
    assert_eq!(runtime.program, "dotnet");
    assert_eq!(runtime.version_args, &["--version"]);
    assert_eq!(runtime.minimum, (8, 0));
}

#[cfg(unix)]
#[test]
fn csharp_oracle_override_invokes_stub_and_parses_functions_imports_and_errors_offline() {
    use std::os::unix::fs::PermissionsExt;

    let workspace = TempDir::new().expect("oracle workspace");
    let checkout = TempDir::new().expect("checkout folder");
    let scratch = TempDir::new().expect("scratch folder");
    let stub = workspace.path().join("stub-roslyn.sh");
    std::fs::write(
        &stub,
        concat!(
            "#!/bin/sh\n",
            "printf '{\"path\":\"src/Calc.cs\",\"functions\":[[3,7,2]],\"imports\":[\"System\",\"System.Linq\"]}\\n'\n",
            "printf '{\"path\":\"src/Broken.cs\",\"error\":\"invalid syntax\"}\\n'\n",
        ),
    )
    .expect("write stub");
    std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).expect("chmod stub");

    let mut overrides = BTreeMap::new();
    overrides.insert("csharp".to_owned(), stub);
    let mut prepared = prepare_oracles(["csharp"], workspace.path(), &overrides);
    let PreparedOracle::Ready(command) = prepared.remove("csharp").expect("csharp oracle") else {
        panic!("expected Ready oracle for override");
    };

    let records = run_oracle(
        &command,
        checkout.path(),
        scratch.path(),
        &["src/Calc.cs", "src/Broken.cs"],
    )
    .expect("run stub csharp oracle");

    let listing = std::fs::read(scratch.path().join("oracle-files.txt")).expect("listing");
    assert_eq!(listing, b"src/Calc.cs\0src/Broken.cs\0");
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].path, "src/Calc.cs");
    assert!(!records[0].is_unparsable());
    assert_eq!(records[0].functions(), &[[3, 7, 2]]);
    assert_eq!(
        records[0].imports(),
        &["System".to_owned(), "System.Linq".to_owned()]
    );
    assert_eq!(records[1].path, "src/Broken.cs");
    assert!(records[1].is_unparsable());
}

#[test]
fn php_oracle_fallback_recovers_duplicate_xml_prolog_paths() {
    let source = "<?xml version=\"1.0\"?>\n<?php function f() { return 1; }\n";
    let Some(records) = run_php_oracle_on(&[("template.php", source), ("template.php", source)])
    else {
        return;
    };
    assert_eq!(records.len(), 2);
    for record in &records {
        assert_eq!(record.path, "template.php");
        assert!(!record.is_unparsable(), "{records:?}");
        assert_eq!(record.functions(), &[[2, 2, 0]]);
    }
}

#[cfg(unix)]
#[test]
fn run_oracle_rejects_empty_truncated_and_duplicate_output() {
    use std::os::unix::fs::PermissionsExt;

    let cases = [
        ("empty", "#!/bin/sh\nexit 0\n"),
        (
            "truncated",
            "#!/bin/sh\nprintf '{\"path\":\"a.py\",\"functions\":[],\"imports\":[]}\\n'\n",
        ),
        (
            "duplicate",
            concat!(
                "#!/bin/sh\n",
                "printf '{\"path\":\"a.py\",\"functions\":[],\"imports\":[]}\\n'\n",
                "printf '{\"path\":\"a.py\",\"functions\":[],\"imports\":[]}\\n'\n",
            ),
        ),
    ];

    for (name, script) in cases {
        let workspace = TempDir::new().expect("oracle workspace");
        let checkout = TempDir::new().expect("checkout folder");
        let scratch = TempDir::new().expect("scratch folder");
        let stub = workspace.path().join(format!("stub-{name}.sh"));
        std::fs::write(&stub, script).expect("write stub");
        std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755))
            .expect("chmod stub");

        let mut overrides = BTreeMap::new();
        overrides.insert("python".to_owned(), stub);
        let mut prepared = prepare_oracles(["python"], workspace.path(), &overrides);
        let PreparedOracle::Ready(command) = prepared.remove("python").expect("python oracle")
        else {
            panic!("expected Ready oracle for override");
        };

        let result = run_oracle(&command, checkout.path(), scratch.path(), &["a.py", "b.py"]);
        assert!(
            matches!(result, Err(EvaluationError::Command { .. })),
            "case {name} must fail with EvaluationError::Command, got {result:?}"
        );
    }
}
