use std::collections::BTreeSet;

use codeint_model::{
    RepoPath, ScriptBinaryInvocation, is_checkable_binary_name, normalize_script_command_token,
};

use crate::commands::{SimpleCommand, parse_commands};
use crate::dialect::detect_dialect;
use crate::lexer::{self, ShellToken};

pub(crate) fn extract(path: &RepoPath, text: &str) -> Vec<ScriptBinaryInvocation> {
    if !is_scripts_path(path.as_str()) {
        return Vec::new();
    }
    let dialect = detect_dialect(path.as_str(), text);
    let Ok(lexed) = lexer::scan(text, dialect) else {
        return Vec::new();
    };
    let mut binaries = BTreeSet::new();
    collect_from_tokens(&lexed.tokens, &mut binaries);
    binaries
        .into_iter()
        .map(|binary| ScriptBinaryInvocation {
            package_root: None,
            binary,
            source: path.clone(),
            script_name: None,
        })
        .collect()
}

fn is_scripts_path(path: &str) -> bool {
    path.starts_with("scripts/") || path.contains("/scripts/")
}

fn collect_from_tokens(tokens: &[ShellToken], out: &mut BTreeSet<String>) {
    let parsed = parse_commands(tokens);
    for command in &parsed.commands {
        extract_from_command(command, tokens, out);
    }
    for token in tokens {
        for sub in &token.sub_tokens {
            collect_from_tokens(sub, out);
        }
    }
}

fn extract_from_command(
    command: &SimpleCommand<'_>,
    tokens: &[ShellToken],
    out: &mut BTreeSet<String>,
) {
    let Some(cmd_idx) = command.cmd_idx else {
        return;
    };
    let cmd_tok = &tokens[cmd_idx];
    if cmd_tok.has_var_expansion {
        return;
    }
    let args: Vec<&ShellToken> = command.arg_indices.iter().map(|&i| &tokens[i]).collect();
    let target = match cmd_tok.text.as_str() {
        "npx" | "bunx" => extract_exec_target(&args),
        "pnpm" => extract_pnpm_exec_target(&args),
        _ => None,
    };
    if let Some(binary) = target {
        out.insert(binary);
    }
}

fn extract_pnpm_exec_target(args: &[&ShellToken]) -> Option<String> {
    let mut index = 0;
    while let Some(tok) = args.get(index) {
        let flag = tok.text.as_str();
        if !flag.starts_with('-') {
            break;
        }
        index += if pnpm_flag_takes_value(flag) { 2 } else { 1 };
    }
    let subcommand = args.get(index)?;
    if subcommand.has_var_expansion || subcommand.text != "exec" {
        return None;
    }
    extract_exec_target(&args[index + 1..])
}

fn extract_exec_target(args: &[&ShellToken]) -> Option<String> {
    let mut index = 0;
    while let Some(tok) = args.get(index) {
        let flag = tok.text.as_str();
        if flag == "--" {
            index += 1;
            break;
        }
        if flag.starts_with("--call=") || matches!(flag, "-c" | "--call") {
            return None;
        }
        if !flag.starts_with('-') {
            break;
        }
        index += if exec_flag_takes_value(flag) { 2 } else { 1 };
    }
    let candidate = args.get(index)?;
    if candidate.has_var_expansion {
        return None;
    }
    let normalized = normalize_script_command_token(&candidate.text);
    is_checkable_binary_name(normalized).then(|| normalized.to_owned())
}

fn exec_flag_takes_value(flag: &str) -> bool {
    matches!(
        flag,
        "-p" | "--package" | "--prefix" | "--userconfig" | "--cache" | "--filter" | "-F"
    )
}

fn pnpm_flag_takes_value(flag: &str) -> bool {
    matches!(
        flag,
        "--filter" | "-F" | "--dir" | "-C" | "--prefix" | "--cwd" | "--workspace" | "--config"
    )
}

#[cfg(test)]
mod tests {
    use codeint_model::RepoPath;

    use super::extract;

    #[test]
    fn extracts_npx_bunx_and_pnpm_exec_under_scripts() {
        let path = RepoPath::new("scripts/ci.sh").expect("valid path");
        let text = "#!/usr/bin/env bash\nset -euo pipefail\nnpx --yes eslint .\nbunx vitest@2.0.0 run\npnpm --dir app exec biome check .\n";
        let found: Vec<String> = extract(&path, text)
            .into_iter()
            .map(|item| item.binary)
            .collect();
        assert_eq!(found, vec!["biome", "eslint", "vitest"]);
    }

    #[test]
    fn ignores_scripts_outside_scripts_directory() {
        let path = RepoPath::new("tools/ci.sh").expect("valid path");
        let text = "#!/usr/bin/env bash\nnpx eslint .\n";
        assert!(extract(&path, text).is_empty());
    }
}
