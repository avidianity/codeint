#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use codeint_model::scan::extract_script_binaries;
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
    extract_script_binaries(
        path,
        text,
        crate::is_supported_path,
        lexer::scan,
        |lexed, out| collect_from_tokens(&lexed.tokens, out),
    )
}

fn collect_from_tokens(tokens: &[PsToken], out: &mut BTreeSet<String>) {
    let match_close = build_matching_delims(tokens);
    let mut stmt_state = StmtState::new();
    for (idx, token) in tokens.iter().enumerate() {
        if stmt_state.at_stmt_start
            && let Some(binary) = extract_command_binary(tokens, &match_close, idx)
        {
            out.insert(binary);
        }
        stmt_state.advance(tokens, idx);
        for sub in &token.sub_tokens {
            collect_from_tokens(sub, out);
        }
    }
}

fn extract_command_binary(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    idx: usize,
) -> Option<String> {
    let cmd_idx = if tokens[idx].is_op("&") { idx + 1 } else { idx };
    let cmd_tok = tokens.get(cmd_idx)?;
    if cmd_tok.kind != PsTokenKind::Word {
        return None;
    }
    let is_exec = cmd_tok.is_word_ci("npx") || cmd_tok.is_word_ci("bunx");
    let is_pnpm = !is_exec && cmd_tok.is_word_ci("pnpm");
    if !is_exec && !is_pnpm {
        return None;
    }
    let cmd_end = find_command_end(tokens, match_close, cmd_idx + 1);
    let args = &tokens[cmd_idx + 1..cmd_end];
    if is_exec {
        extract_exec_target(args)
    } else {
        extract_pnpm_exec_target(args)
    }
}

enum DoubleDashStep {
    Advance(usize),
    Stop,
    Abort,
}

fn classify_double_dash_flag(
    args: &[PsToken],
    index: usize,
    value_flags: &[&str],
    bool_flags: &[&str],
    reject_call: bool,
) -> DoubleDashStep {
    let Some(name_tok) = args.get(index + 1) else {
        return DoubleDashStep::Stop;
    };
    if name_tok.kind != PsTokenKind::Word {
        return DoubleDashStep::Stop;
    }
    let lower = name_tok.text.to_ascii_lowercase();
    if reject_call && lower == "call" {
        return DoubleDashStep::Abort;
    }
    if value_flags.contains(&lower.as_str()) {
        return DoubleDashStep::Advance(skip_long_value_flag(args, index));
    }
    if bool_flags.contains(&lower.as_str()) {
        return DoubleDashStep::Advance(index + 2);
    }
    DoubleDashStep::Stop
}

fn extract_pnpm_exec_target(args: &[PsToken]) -> Option<String> {
    let index = skip_pnpm_flags(args)?;
    let sub_text = static_arg_text(args.get(index)?)?;
    if !sub_text.eq_ignore_ascii_case("exec") {
        return None;
    }
    extract_exec_target(&args[index + 1..])
}

fn skip_pnpm_flags(args: &[PsToken]) -> Option<usize> {
    let mut index = 0usize;
    while let Some(tok) = args.get(index) {
        if tok.is_op("--") {
            match classify_double_dash_flag(
                args,
                index,
                KNOWN_PNPM_VALUE_LONG_FLAGS,
                KNOWN_PNPM_BOOL_LONG_FLAGS,
                false,
            ) {
                DoubleDashStep::Advance(next) => {
                    index = next;
                    continue;
                }
                DoubleDashStep::Stop | DoubleDashStep::Abort => break,
            }
        }
        let flag = static_arg_text(tok)?;
        if !flag.starts_with('-') {
            break;
        }
        index += 1 + usize::from(pnpm_short_flag_takes_value(&flag));
    }
    Some(index)
}

fn extract_exec_target(args: &[PsToken]) -> Option<String> {
    let index = skip_exec_flags(args)?;
    let text = static_arg_text(args.get(index)?)?;
    let normalized = normalize_script_command_token(&text);
    is_checkable_binary_name(normalized).then(|| normalized.to_owned())
}

fn skip_exec_flags(args: &[PsToken]) -> Option<usize> {
    let mut index = 0usize;
    while let Some(tok) = args.get(index) {
        if tok.is_op("--") {
            match classify_double_dash_flag(
                args,
                index,
                KNOWN_EXEC_VALUE_LONG_FLAGS,
                KNOWN_EXEC_BOOL_LONG_FLAGS,
                true,
            ) {
                DoubleDashStep::Advance(next) => {
                    index = next;
                    continue;
                }
                DoubleDashStep::Stop => return Some(index + 1),
                DoubleDashStep::Abort => return None,
            }
        }
        let flag = static_arg_text(tok)?;
        if flag == "--" {
            return Some(index + 1);
        }
        if is_exec_call_flag(&flag) {
            return None;
        }
        if !flag.starts_with('-') {
            break;
        }
        index += 1 + usize::from(exec_short_flag_takes_value(&flag));
    }
    Some(index)
}

fn is_exec_call_flag(flag: &str) -> bool {
    flag.starts_with("--call=") || matches!(flag, "-c" | "--call")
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
