use std::collections::BTreeSet;

use codeint_model::scan::extract_script_binaries;
use codeint_model::{
    RepoPath, ScriptBinaryInvocation, is_checkable_binary_name, normalize_script_command_token,
};

use crate::commands::parse_commands;
use crate::lexer::{self, BatchToken};

#[cfg(test)]
mod tests;

pub(crate) fn extract(path: &RepoPath, text: &str) -> Vec<ScriptBinaryInvocation> {
    extract_script_binaries(
        path,
        text,
        crate::is_supported_path,
        lexer::scan,
        collect_batch_binaries,
    )
}

fn collect_batch_binaries(lexed: &lexer::LexedBatch, found: &mut BTreeSet<String>) {
    let parsed = parse_commands(&lexed.tokens);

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
}

fn find_pnpm_exec_binary(args: &[&BatchToken]) -> Option<String> {
    const PNPM_VALUE_FLAGS: &[&str] = &[
        "--filter",
        "-F",
        "--dir",
        "-C",
        "--prefix",
        "--cwd",
        "--workspace",
        "--config",
    ];
    let mut pos = 0usize;
    while let Some(tok) = args.get(pos) {
        if !tok.text.starts_with('-') {
            break;
        }
        pos += 1 + usize::from(PNPM_VALUE_FLAGS.contains(&tok.text.as_str()));
    }
    let sub = args.get(pos)?;
    if sub.has_var_expansion() || !sub.text.eq_ignore_ascii_case("exec") {
        return None;
    }
    find_runner_binary(&args[pos + 1..])
}

fn find_runner_binary(args: &[&BatchToken]) -> Option<String> {
    let target_idx = skip_runner_flags(args)?;
    let target = args.get(target_idx)?;
    if target.has_var_expansion() {
        return None;
    }
    let normalized = normalize_script_command_token(target.text.trim_matches('"'));
    is_checkable_binary_name(normalized).then(|| normalized.to_owned())
}

fn skip_runner_flags(args: &[&BatchToken]) -> Option<usize> {
    const RUNNER_VALUE_FLAGS: &[&str] = &[
        "-p",
        "--package",
        "--prefix",
        "--userconfig",
        "--cache",
        "--filter",
        "-F",
    ];
    let mut pos = 0usize;
    while let Some(tok) = args.get(pos) {
        let raw = tok.text.as_str();
        if raw == "--" {
            return Some(pos + 1);
        }
        if raw.starts_with("--call=") || raw == "-c" || raw == "--call" {
            return None;
        }
        if !raw.starts_with('-') {
            break;
        }
        pos += 1 + usize::from(RUNNER_VALUE_FLAGS.contains(&raw));
    }
    Some(pos)
}
