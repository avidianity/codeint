use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::{
    affected_packages, affected_test_commands, declares_library, feedback_loop_seconds,
    repeated_flag,
};

fn packages(root: &Path) -> Vec<(String, PathBuf, BTreeSet<String>)> {
    [
        ("model", "crates/model", vec![]),
        ("metrics", "crates/metrics", vec!["model"]),
        ("cli", "crates/cli", vec!["metrics"]),
        ("xtask", "xtask", vec![]),
    ]
    .into_iter()
    .map(|(name, directory, dependencies)| {
        (
            name.to_string(),
            root.join(directory),
            dependencies.into_iter().map(str::to_string).collect(),
        )
    })
    .collect()
}

fn names(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|item| (*item).to_string()).collect()
}

#[test]
fn a_change_reaches_its_crate_and_every_dependent() {
    let root = Path::new("/repo");
    let changed = vec!["crates/model/src/lib.rs".to_string()];
    assert_eq!(
        affected_packages(&changed, root, &packages(root)),
        names(&["cli", "metrics", "model"])
    );
}

#[test]
fn a_leaf_change_stays_local() {
    let root = Path::new("/repo");
    let changed = vec!["xtask/src/main.rs".to_string()];
    assert_eq!(
        affected_packages(&changed, root, &packages(root)),
        names(&["xtask"])
    );
}

#[test]
fn documents_affect_nothing_and_the_lockfile_affects_everything() {
    let root = Path::new("/repo");
    assert!(affected_packages(&["README.md".to_string()], root, &packages(root)).is_empty());
    assert_eq!(
        affected_packages(&["Cargo.lock".to_string()], root, &packages(root)),
        names(&["cli", "metrics", "model", "xtask"])
    );
}

#[test]
fn repeated_flag_collects_zero_or_more_values_and_rejects_dangling_flag() {
    let to_args =
        |items: &[&str]| -> Vec<String> { items.iter().map(|s| (*s).to_string()).collect() };
    assert_eq!(
        repeated_flag(&to_args(&["--loop", "ci-gate"]), "--exclude-workflow"),
        Ok(Vec::new())
    );
    assert_eq!(
        repeated_flag(
            &to_args(&[
                "--exclude-workflow",
                "CodeQL",
                "--report",
                "--exclude-workflow",
                "codeint"
            ]),
            "--exclude-workflow"
        ),
        Ok(vec!["CodeQL".to_string(), "codeint".to_string()])
    );
    assert!(repeated_flag(&to_args(&["--exclude-workflow"]), "--exclude-workflow").is_err());
}

fn command(args: &[&str]) -> Vec<String> {
    args.iter().map(|arg| (*arg).to_string()).collect()
}

#[test]
fn affected_tests_run_nextest_then_doctests_for_affected_library_packages() {
    assert_eq!(
        affected_test_commands(
            &names(&["metrics", "model", "xtask"]),
            &names(&["cli", "metrics", "model"])
        ),
        vec![
            command(&[
                "nextest",
                "run",
                "--locked",
                "--no-tests",
                "warn",
                "--package",
                "metrics",
                "--package",
                "model",
                "--package",
                "xtask",
            ]),
            command(&[
                "test",
                "--doc",
                "--locked",
                "--package",
                "metrics",
                "--package",
                "model",
            ]),
        ]
    );
}

#[test]
fn affected_tests_skip_doctests_when_no_affected_package_has_a_library() {
    assert_eq!(
        affected_test_commands(&names(&["xtask"]), &names(&["model"])),
        vec![command(&[
            "nextest",
            "run",
            "--locked",
            "--no-tests",
            "warn",
            "--package",
            "xtask",
        ])]
    );
}

fn arguments(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_string()).collect()
}

#[test]
fn the_budget_judges_the_median_of_three_timed_runs() {
    let runs = arguments(&["--seconds", "109", "--seconds", "75", "--seconds", "79"]);
    assert_eq!(feedback_loop_seconds(Path::new("/repo"), &runs), Ok(79.0));
}

#[test]
fn the_budget_judges_one_timed_run_as_it_is() {
    let run = arguments(&["--seconds", "12.5"]);
    assert_eq!(feedback_loop_seconds(Path::new("/repo"), &run), Ok(12.5));
}

#[test]
fn the_budget_rejects_an_even_number_of_timed_runs() {
    let runs = arguments(&["--seconds", "75", "--seconds", "79"]);
    assert!(feedback_loop_seconds(Path::new("/repo"), &runs).is_err());
}

#[test]
fn the_budget_rejects_a_timed_run_that_is_not_a_number() {
    let runs = arguments(&["--seconds", "75", "--seconds", "slow"]);
    assert!(feedback_loop_seconds(Path::new("/repo"), &runs).is_err());
}

#[test]
fn declares_library_skips_libraries_with_doctest_disabled() {
    let enabled = serde_json::json!({
        "targets": [{"kind": ["lib"], "doctest": true}]
    });
    let disabled = serde_json::json!({
        "targets": [{"kind": ["lib"], "doctest": false}]
    });
    assert!(declares_library(&enabled));
    assert!(!declares_library(&disabled));
}
