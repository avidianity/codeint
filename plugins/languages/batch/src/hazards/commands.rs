use std::collections::{BTreeSet, HashSet};

use crate::commands::{
    BatchCommand, advance_if_prefix, extract_delayed_var_names, extract_percent_var_names,
    parse_commands, parse_set_assignment,
};
use crate::lexer::{BatchToken, BatchTokenKind};

use super::emit_code_line;

const CURL_VALUE_SHORT_OPTIONS: &[u8] = b"AbcCdDeEFHKmoTuUwxXyYz";

pub(super) fn check(
    tokens: &[BatchToken],
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let parsed = parse_commands(tokens);
    let guarded_vars = collect_guarded_variables(tokens);
    check_missing_setlocal(tokens, &parsed.commands, code_lines, hits);

    for (cmd_pos, cmd) in parsed.commands.iter().enumerate() {
        check_bare_exit(tokens, cmd, code_lines, hits);
        check_destructive_delete(tokens, cmd, &guarded_vars, code_lines, hits);
        check_unchecked_cd(tokens, &parsed.commands, cmd_pos, code_lines, hits);
        check_insecure_tls(tokens, cmd, code_lines, hits);
        check_powershell_download_exec(tokens, cmd, code_lines, hits);
        check_certutil_download_exec(tokens, &parsed.commands, cmd_pos, code_lines, hits);
    }
    check_download_pipelines(
        tokens,
        &parsed.commands,
        &parsed.pipelines,
        code_lines,
        hits,
    );
}

fn check_missing_setlocal(
    tokens: &[BatchToken],
    commands: &[BatchCommand<'_>],
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let mut setlocal_depth = 0usize;
    for cmd in commands {
        let head = &tokens[cmd.cmd_idx];
        if head.is_keyword("setlocal") {
            setlocal_depth += 1;
            continue;
        }
        if head.is_keyword("endlocal") {
            setlocal_depth = setlocal_depth.saturating_sub(1);
            continue;
        }
        if setlocal_depth == 0 && parse_set_assignment(tokens, cmd).is_some() {
            emit_code_line(head.line, "missing-setlocal", code_lines, hits);
            return;
        }
    }
}

fn check_bare_exit(
    tokens: &[BatchToken],
    cmd: &BatchCommand<'_>,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let head = &tokens[cmd.cmd_idx];
    if !head.is_keyword("exit") {
        return;
    }
    let has_b_switch = cmd
        .arg_indices
        .iter()
        .any(|&idx| tokens[idx].is_keyword("/b"));
    if !has_b_switch {
        emit_code_line(head.line, "bare-exit-without-b", code_lines, hits);
    }
}

fn collect_guarded_variables(tokens: &[BatchToken]) -> HashSet<String> {
    let mut guarded = HashSet::new();
    for (idx, tok) in tokens.iter().enumerate() {
        if !(tok.cmd_start && tok.is_keyword("if")) {
            continue;
        }
        let cursor = advance_if_prefix(tokens, idx);
        if tokens.get(cursor).is_some_and(|t| t.is_keyword("defined"))
            && let Some(var_tok) = tokens.get(cursor + 1)
            && var_tok.kind == BatchTokenKind::Word
        {
            guarded.insert(var_tok.text.trim_matches('"').to_ascii_lowercase());
            continue;
        }
        if let Some(lhs) = tokens.get(cursor)
            && tokens.get(cursor + 1).is_some_and(|t| t.is_op("=="))
            && let Some(rhs) = tokens.get(cursor + 2)
        {
            let empty_rhs = rhs.text == "\"\"" || rhs.text.is_empty();
            let empty_lhs = lhs.text == "\"\"" || lhs.text.is_empty();
            if empty_rhs {
                for name in extract_percent_var_names(&lhs.text)
                    .into_iter()
                    .chain(extract_delayed_var_names(&lhs.text))
                {
                    guarded.insert(name);
                }
            } else if empty_lhs {
                for name in extract_percent_var_names(&rhs.text)
                    .into_iter()
                    .chain(extract_delayed_var_names(&rhs.text))
                {
                    guarded.insert(name);
                }
            }
        }
    }
    guarded
}

fn check_destructive_delete(
    tokens: &[BatchToken],
    cmd: &BatchCommand<'_>,
    guarded_vars: &HashSet<String>,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let head = &tokens[cmd.cmd_idx];
    let is_rmdir = head.is_keyword("rmdir") || head.is_keyword("rd");
    let is_del = head.is_keyword("del") || head.is_keyword("erase");
    if !is_rmdir && !is_del {
        return;
    }

    let mut has_s = false;
    let mut has_q_or_f = false;
    let mut targets: Vec<&BatchToken> = Vec::new();
    for &arg_idx in &cmd.arg_indices {
        let tok = &tokens[arg_idx];
        if !tok.has_quotes && tok.text.starts_with('/') && tok.text.len() <= 3 {
            if tok.text.eq_ignore_ascii_case("/s") {
                has_s = true;
            } else if tok.text.eq_ignore_ascii_case("/q")
                || (is_del && tok.text.eq_ignore_ascii_case("/f"))
            {
                has_q_or_f = true;
            }
            continue;
        }
        targets.push(tok);
    }

    if !(has_s && has_q_or_f) {
        return;
    }

    for target in targets {
        if is_unguarded_delete_target(target, guarded_vars) {
            emit_code_line(head.line, "unguarded-destructive-delete", code_lines, hits);
            break;
        }
    }
}

fn is_unguarded_delete_target(target: &BatchToken, guarded_vars: &HashSet<String>) -> bool {
    if !target.has_var_expansion() {
        return false;
    }
    let inner = target.text.trim_matches('"');
    if inner.to_ascii_lowercase().starts_with("%~dp0") {
        return false;
    }
    if !target.has_quotes {
        return true;
    }
    let mut var_names = extract_percent_var_names(inner);
    var_names.extend(extract_delayed_var_names(inner));
    if var_names.is_empty() {
        return inner.starts_with('%');
    }
    var_names.iter().any(|name| !guarded_vars.contains(name))
}

fn check_unchecked_cd(
    tokens: &[BatchToken],
    commands: &[BatchCommand<'_>],
    cmd_pos: usize,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let cmd = &commands[cmd_pos];
    let head = &tokens[cmd.cmd_idx];
    if !(head.is_keyword("cd") || head.is_keyword("chdir")) {
        return;
    }
    let has_target = cmd
        .arg_indices
        .iter()
        .any(|&idx| !tokens[idx].is_keyword("/d"));
    if !has_target {
        return;
    }
    if matches!(cmd.followed_by_op, Some("&&" | "||")) {
        return;
    }
    if next_statement_checks_errorlevel(tokens, cmd.end_token_idx + 1) {
        return;
    }
    let _ = commands;
    emit_code_line(head.line, "unchecked-cd", code_lines, hits);
}

fn next_statement_checks_errorlevel(tokens: &[BatchToken], mut idx: usize) -> bool {
    while idx < tokens.len() && (tokens[idx].is_newline() || tokens[idx].is_op("&")) {
        idx += 1;
    }
    let Some(first) = tokens.get(idx) else {
        return false;
    };
    if !(first.cmd_start && first.is_keyword("if")) {
        return false;
    }
    for tok in tokens.iter().skip(idx + 1).take(5) {
        if tok.is_newline() {
            break;
        }
        if tok.is_keyword("errorlevel") {
            return true;
        }
        let lower = tok.text.to_ascii_lowercase();
        if lower.contains("%errorlevel%") || lower.contains("!errorlevel!") {
            return true;
        }
    }
    false
}

fn command_base_lower(tok: &BatchToken) -> String {
    let trimmed = tok.text.trim_matches('"');
    let file_part = trimmed.rsplit(['\\', '/']).next().unwrap_or(trimmed);
    let lower = file_part.to_ascii_lowercase();
    lower.strip_suffix(".exe").unwrap_or(&lower).to_owned()
}

fn check_insecure_tls(
    tokens: &[BatchToken],
    cmd: &BatchCommand<'_>,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let head = &tokens[cmd.cmd_idx];
    let base = command_base_lower(head);
    let insecure = match base.as_str() {
        "curl" => has_insecure_curl_option(tokens, &cmd.arg_indices),
        "wget" => cmd
            .arg_indices
            .iter()
            .any(|&i| tokens[i].text == "--no-check-certificate"),
        "powershell" | "pwsh" => cmd.arg_indices.iter().any(|&i| {
            let lower = tokens[i].text.to_ascii_lowercase();
            lower.contains("skipcertificatecheck")
                || lower.contains("servercertificatevalidationcallback")
        }),
        _ => false,
    };
    if insecure {
        emit_code_line(head.line, "insecure-tls-download", code_lines, hits);
    }
}

fn has_insecure_curl_option(tokens: &[BatchToken], arg_indices: &[usize]) -> bool {
    let mut skip_next = false;
    for &idx in arg_indices {
        if skip_next {
            skip_next = false;
            continue;
        }
        let text = tokens[idx].text.as_str();
        if text == "--" {
            break;
        }
        if text == "--insecure" {
            return true;
        }
        if text.starts_with("--") {
            if !text.contains('=') && is_curl_long_arg_with_value(text) {
                skip_next = true;
            }
            continue;
        }
        if let Some(short) = text.strip_prefix('-') {
            if short.contains('k') {
                return true;
            }
            if short
                .as_bytes()
                .last()
                .is_some_and(|b| CURL_VALUE_SHORT_OPTIONS.contains(b))
            {
                skip_next = true;
            }
        }
    }
    false
}

fn is_curl_long_arg_with_value(flag: &str) -> bool {
    matches!(
        flag,
        "--header"
            | "--data"
            | "--data-raw"
            | "--data-binary"
            | "--output"
            | "--request"
            | "--user"
            | "--user-agent"
            | "--cookie"
            | "--form"
            | "--proxy"
            | "--config"
    )
}

fn check_download_pipelines(
    tokens: &[BatchToken],
    commands: &[BatchCommand<'_>],
    pipelines: &[Vec<usize>],
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    for pipe in pipelines {
        let mut download_line: Option<u32> = None;
        for &cmd_id in pipe {
            let head = &tokens[commands[cmd_id].cmd_idx];
            let base = command_base_lower(head);
            if matches!(base.as_str(), "curl" | "wget") && download_line.is_none() {
                download_line = Some(head.line);
            } else if let Some(line) = download_line
                && matches!(base.as_str(), "cmd" | "powershell" | "pwsh")
            {
                emit_code_line(line, "pipe-download-to-shell", code_lines, hits);
                break;
            }
        }
    }
}

fn check_powershell_download_exec(
    tokens: &[BatchToken],
    cmd: &BatchCommand<'_>,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let head = &tokens[cmd.cmd_idx];
    let base = command_base_lower(head);
    if !matches!(base.as_str(), "powershell" | "pwsh") {
        return;
    }
    let joined: String = cmd
        .arg_indices
        .iter()
        .map(|&i| tokens[i].text.to_ascii_lowercase())
        .collect::<Vec<_>>()
        .join(" ");
    let has_download = [
        "irm",
        "iwr",
        "invoke-restmethod",
        "invoke-webrequest",
        "downloadstring",
    ]
    .iter()
    .any(|needle| contains_word(&joined, needle));
    let has_exec = ["iex", "invoke-expression"]
        .iter()
        .any(|needle| contains_word(&joined, needle));
    if has_download && has_exec {
        emit_code_line(head.line, "pipe-download-to-shell", code_lines, hits);
    }
}

fn check_certutil_download_exec(
    tokens: &[BatchToken],
    commands: &[BatchCommand<'_>],
    cmd_pos: usize,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let cmd = &commands[cmd_pos];
    let head = &tokens[cmd.cmd_idx];
    if command_base_lower(head) != "certutil" {
        return;
    }
    let has_urlcache = cmd
        .arg_indices
        .iter()
        .any(|&i| tokens[i].text.eq_ignore_ascii_case("-urlcache"));
    if !has_urlcache || !matches!(cmd.followed_by_op, Some("&" | "&&")) {
        return;
    }
    if let Some(next_cmd) = commands.get(cmd_pos + 1) {
        let next_base = command_base_lower(&tokens[next_cmd.cmd_idx]);
        if matches!(
            next_base.as_str(),
            "cmd" | "call" | "start" | "powershell" | "pwsh"
        ) {
            emit_code_line(head.line, "pipe-download-to-shell", code_lines, hits);
        }
    }
}

fn contains_word(haystack: &str, needle: &str) -> bool {
    let bytes = haystack.as_bytes();
    haystack.match_indices(needle).any(|(pos, _)| {
        let left_ok = pos == 0
            || !(bytes[pos - 1].is_ascii_alphanumeric() || matches!(bytes[pos - 1], b'_' | b'-'));
        let end = pos + needle.len();
        let right_ok = end == bytes.len()
            || !(bytes[end].is_ascii_alphanumeric() || matches!(bytes[end], b'_' | b'-'));
        left_ok && right_ok
    })
}
