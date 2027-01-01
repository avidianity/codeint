use codeint_model::RepoPath;

use super::extract;

#[test]
fn handles_uppercase_scripts_folder_and_double_dash_flags() {
    let path = RepoPath::new("Scripts/Check.PS1").unwrap();
    let src = "npx -p typescript tsc --noEmit\npnpm --filter web exec prettier --check .\n";
    let found: Vec<String> = extract(&path, src).into_iter().map(|b| b.binary).collect();
    assert_eq!(found, vec!["prettier", "tsc"]);
}
