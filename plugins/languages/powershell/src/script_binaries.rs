#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use codeint_model::{
    RepoPath, ScriptBinaryInvocation, is_checkable_binary_name, normalize_script_command_token,
};

use crate::functions::{StmtState, build_matching_delims};
use crate::imports::find_command_end;
use crate::lexer::{self, PsToken, PsTokenKind};
use crate::manifest::unquote_ps_string;

const KNOWN_EXEC_BOOL_LONG_FLAGS: &[&str] = &[
    "yes",
    "no",
    "quiet",
    "silent",
    "no-install",
    "prefer-offline",
    "prefer-online",
    "offline",
    "ignore-existing",
    "bun",
];

const KNOWN_EXEC_VALUE_LONG_FLAGS: &[&str] = &[
    "package",
    "prefix",
    "userconfig",
    "cache",
    "filter",
    "shell",
];

const KNOWN_PNPM_VALUE_LONG_FLAGS: &[&str] =
    &["filter", "dir", "prefix", "cwd", "workspace", "config"];

const KNOWN_PNPM_BOOL_LONG_FLAGS: &[&str] = &[
    "silent",
    "recursive",
    "stream",
    "parallel",
    "workspace-root",
    "offline",
    "prefer-offline",
];

pub(crate) fn extract(path: &RepoPath, text: &str) -> Vec<ScriptBinaryInvocation> {
    if !crate::is_supported_path(path.as_str()) || !is_scripts_path(path.as_str()) {
        return Vec::new();
    }
    let Ok(lexed) = lexer::scan(text) else {
        return Vec::new();
    };
    let mut found = BTreeSet::new();
    collect_from_tokens(&lexed.tokens, &mut found);
    let mut invocations = Vec::with_capacity(found.len());
    for binary in found {
        invocations.push(ScriptBinaryInvocation {
            package_root: None,
            binary,
            source: path.clone(),
            script_name: None,
        });
    }
    invocations
}

fn is_scripts_path(path: &str) -> bool {
    let Some((folders, _)) = path.rsplit_once('/') else {
        return false;
    };
    folders
        .split('/')
        .any(|folder| folder.eq_ignore_ascii_case("scripts"))
}

fn collect_from_tokens(tokens: &[PsToken], out: &mut BTreeSet<String>) {
    let match_close = build_matching_delims(tokens);
    let mut stmt_state = StmtState::new();
    let mut idx = 0usize;
    while idx < tokens.len() {
        if stmt_state.at_stmt_start {
            let cmd_idx = if tokens[idx].is_op("&") { idx + 1 } else { idx };
            if let Some(cmd_tok) = tokens.get(cmd_idx)
                && cmd_tok.kind == PsTokenKind::Word
            {
                let cmd_end = find_command_end(tokens, &match_close, cmd_idx + 1);
                let args = &tokens[cmd_idx + 1..cmd_end];
                let target = if cmd_tok.is_word_ci("npx") || cmd_tok.is_word_ci("bunx") {
                    extract_exec_target(args)
                } else if cmd_tok.is_word_ci("pnpm") {
                    extract_pnpm_exec_target(args)
                } else {
                    None
                };
                if let Some(binary) = target {
                    out.insert(binary);
                }
            }
        }
        stmt_state.advance(tokens, idx);
        idx += 1;
    }
    for token in tokens {
        for sub in &token.sub_tokens {
            collect_from_tokens(sub, out);
        }
    }
}

fn extract_pnpm_exec_target(args: &[PsToken]) -> Option<String> {
    let mut index = 0usize;
    while let Some(tok) = args.get(index) {
        if tok.is_op("--") {
            let name_tok = args.get(index + 1)?;
            if name_tok.kind == PsTokenKind::Word {
                let lower = name_tok.text.to_ascii_lowercase();
                if KNOWN_PNPM_VALUE_LONG_FLAGS.contains(&lower.as_str()) {
                    index = skip_long_value_flag(args, index);
                    continue;
                }
                if KNOWN_PNPM_BOOL_LONG_FLAGS.contains(&lower.as_str()) {
                    index += 2;
                    continue;
                }
            }
            break;
        }
        let flag = static_arg_text(tok)?;
        if !flag.starts_with('-') {
            break;
        }
        index += if pnpm_short_flag_takes_value(&flag) {
            2
        } else {
            1
        };
    }
    let subcommand = args.get(index)?;
    let sub_text = static_arg_text(subcommand)?;
    if !sub_text.eq_ignore_ascii_case("exec") {
        return None;
    }
    extract_exec_target(&args[index + 1..])
}

fn extract_exec_target(args: &[PsToken]) -> Option<String> {
    let mut index = 0usize;
    while let Some(tok) = args.get(index) {
        if tok.is_op("--") {
            if let Some(name_tok) = args.get(index + 1)
                && name_tok.kind == PsTokenKind::Word
            {
                let lower = name_tok.text.to_ascii_lowercase();
                if lower == "call" {
                    return None;
                }
                if KNOWN_EXEC_VALUE_LONG_FLAGS.contains(&lower.as_str()) {
                    index = skip_long_value_flag(args, index);
                    continue;
                }
                if KNOWN_EXEC_BOOL_LONG_FLAGS.contains(&lower.as_str()) {
                    index += 2;
                    continue;
                }
            }
            index += 1;
            break;
        }
        let flag = static_arg_text(tok)?;
        if flag == "--" {
            index += 1;
            break;
        }
        if flag.starts_with("--call=") || matches!(flag.as_str(), "-c" | "--call") {
            return None;
        }
        if !flag.starts_with('-') {
            break;
        }
        index += if exec_short_flag_takes_value(&flag) {
            2
        } else {
            1
        };
    }
    let candidate = args.get(index)?;
    let text = static_arg_text(candidate)?;
    let normalized = normalize_script_command_token(&text);
    is_checkable_binary_name(normalized).then(|| normalized.to_owned())
}

fn skip_long_value_flag(args: &[PsToken], double_dash_idx: usize) -> usize {
    if args.get(double_dash_idx + 2).is_some_and(|t| t.is_op("=")) {
        double_dash_idx + 4
    } else {
        double_dash_idx + 3
    }
}

fn static_arg_text(tok: &PsToken) -> Option<String> {
    match tok.kind {
        PsTokenKind::Word | PsTokenKind::DashWord => Some(tok.text.clone()),
        PsTokenKind::String if !tok.has_interpolation => Some(unquote_ps_string(&tok.text)),
        _ => None,
    }
}

fn exec_short_flag_takes_value(flag: &str) -> bool {
    matches!(
        flag,
        "-p" | "--package" | "--prefix" | "--userconfig" | "--cache" | "--filter" | "-F"
    )
}

fn pnpm_short_flag_takes_value(flag: &str) -> bool {
    matches!(
        flag,
        "--filter" | "-F" | "--dir" | "-C" | "--prefix" | "--cwd" | "--workspace" | "--config"
    )
}
