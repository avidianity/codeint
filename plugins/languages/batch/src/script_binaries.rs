use std::collections::BTreeSet;

use codeint_model::{
    RepoPath, ScriptBinaryInvocation, is_checkable_binary_name, normalize_script_command_token,
};

use crate::commands::parse_commands;
use crate::lexer::{self, BatchToken};

#[cfg(test)]
mod tests;

pub(crate) fn extract(path: &RepoPath, text: &str) -> Vec<ScriptBinaryInvocation> {
    if !crate::is_supported_path(path.as_str()) || !is_scripts_path(path.as_str()) {
        return Vec::new();
    }
    let Ok(lexed) = lexer::scan(text) else {
        return Vec::new();
    };
    let parsed = parse_commands(&lexed.tokens);
    let mut found = BTreeSet::new();

    for cmd in &parsed.commands {
        let mut head = &lexed.tokens[cmd.cmd_idx];
        let mut arg_slice = cmd.arg_indices.as_slice();
        if head.is_keyword("call") {
            let Some((&first_arg, rest)) = arg_slice.split_first() else {
                continue;
            };
            head = &lexed.tokens[first_arg];
            arg_slice = rest;
        }
        if head.has_var_expansion() {
            continue;
        }
        let args: Vec<&BatchToken> = arg_slice.iter().map(|&i| &lexed.tokens[i]).collect();
        let runner = head.text.trim_matches('"').to_ascii_lowercase();
        let runner_base = runner
            .strip_suffix(".cmd")
            .or_else(|| runner.strip_suffix(".bat"))
            .or_else(|| runner.strip_suffix(".exe"))
            .unwrap_or(&runner);
        let binary = match runner_base {
            "npx" | "bunx" => find_runner_binary(&args),
            "pnpm" => find_pnpm_exec_binary(&args),
            _ => None,
        };
        if let Some(name) = binary {
            found.insert(name);
        }
    }

    found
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
    let Some((folders, _)) = path.rsplit_once('/') else {
        return false;
    };
    folders
        .split('/')
        .any(|folder| folder.eq_ignore_ascii_case("scripts"))
}

fn find_pnpm_exec_binary(args: &[&BatchToken]) -> Option<String> {
    let mut pos = 0usize;
    while let Some(tok) = args.get(pos) {
        if !tok.text.starts_with('-') {
            break;
        }
        let takes_val = matches!(
            tok.text.as_str(),
            "--filter" | "-F" | "--dir" | "-C" | "--prefix" | "--cwd" | "--workspace" | "--config"
        );
        pos += if takes_val { 2 } else { 1 };
    }
    let sub = args.get(pos)?;
    if sub.has_var_expansion() || !sub.text.eq_ignore_ascii_case("exec") {
        return None;
    }
    find_runner_binary(&args[pos + 1..])
}

fn find_runner_binary(args: &[&BatchToken]) -> Option<String> {
    let mut pos = 0usize;
    while let Some(tok) = args.get(pos) {
        let raw = tok.text.as_str();
        if raw == "--" {
            pos += 1;
            break;
        }
        if raw.starts_with("--call=") || matches!(raw, "-c" | "--call") {
            return None;
        }
        if !raw.starts_with('-') {
            break;
        }
        let takes_val = matches!(
            raw,
            "-p" | "--package" | "--prefix" | "--userconfig" | "--cache" | "--filter" | "-F"
        );
        pos += if takes_val { 2 } else { 1 };
    }
    let target = args.get(pos)?;
    if target.has_var_expansion() {
        return None;
    }
    let normalized = normalize_script_command_token(target.text.trim_matches('"'));
    is_checkable_binary_name(normalized).then(|| normalized.to_owned())
}
