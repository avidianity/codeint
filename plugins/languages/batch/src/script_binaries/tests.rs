use codeint_model::RepoPath;

use super::extract;

#[test]
fn extracts_call_wrapped_npx_bunx_and_pnpm_exec_under_scripts() {
    let path = RepoPath::new("scripts/check.cmd").expect("valid path");
    let text = "@echo off\nsetlocal\ncall npx.cmd --yes eslint .\nbunx vitest@2.0.0 run\npnpm --dir web exec biome check .\n";
    let bins: Vec<String> = extract(&path, text)
        .into_iter()
        .map(|entry| entry.binary)
        .collect();
    assert_eq!(bins, vec!["biome", "eslint", "vitest"]);
}

#[test]
fn skips_scripts_outside_scripts_folder_and_dynamic_targets() {
    let outside = RepoPath::new("bin/check.bat").expect("valid path");
    assert!(extract(&outside, "npx eslint .\n").is_empty());

    let dynamic = RepoPath::new("scripts/run.bat").expect("valid path");
    assert!(extract(&dynamic, "npx %TOOL% .\n").is_empty());
}

#[test]
fn matches_scripts_folder_case_insensitively_and_ignores_non_batch_files() {
    let upper = RepoPath::new("Scripts/Check.CMD").expect("valid path");
    let bins: Vec<String> = extract(&upper, "@echo off\nnpx eslint .\n")
        .into_iter()
        .map(|entry| entry.binary)
        .collect();
    assert_eq!(bins, vec!["eslint"]);

    let non_batch = RepoPath::new("scripts/check.sh").expect("valid path");
    assert!(extract(&non_batch, "npx eslint .\n").is_empty());
}
