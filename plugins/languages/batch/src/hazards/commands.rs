use std::collections::{BTreeSet, HashSet};

use crate::commands::{
    BatchCommand, ParsedCommands, advance_if_prefix, extract_delayed_var_names,
    extract_percent_var_names, parse_set_assignment,
};
use crate::lexer::{BatchToken, BatchTokenKind};

use super::emit_code_line;

const CURL_VALUE_SHORT_OPTIONS: &[u8] = b"ACDEFHKPQTUXYbcdehmortuwxyz";

pub(super) fn check(
    tokens: &[BatchToken],
    parsed: &ParsedCommands<'_>,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let guarded_vars = collect_guarded_variables(tokens);
    check_missing_setlocal(tokens, &parsed.commands, code_lines, hits);

    for (cmd_pos, cmd) in parsed.commands.iter().enumerate() {
        check_bare_exit(tokens, cmd, code_lines, hits);
        check_destructive_delete(tokens, cmd, &guarded_vars, code_lines, hits);
        check_unchecked_cd(tokens, cmd, code_lines, hits);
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

fn insert_all_var_names(text: &str, guarded: &mut HashSet<String>) {
    guarded.extend(extract_percent_var_names(text));
    guarded.extend(extract_delayed_var_names(text));
}

fn is_empty_batch_literal(tok: &BatchToken) -> bool {
    tok.text == "\"\"" || tok.text.is_empty()
}

fn collect_if_guarded_vars(tokens: &[BatchToken], cursor: usize, guarded: &mut HashSet<String>) {
    if tokens.get(cursor).is_some_and(|t| t.is_keyword("defined"))
        && let Some(var_tok) = tokens.get(cursor + 1)
        && var_tok.kind == BatchTokenKind::Word
    {
        guarded.insert(var_tok.text.trim_matches('"').to_ascii_lowercase());
        return;
    }
    if let (Some(lhs), Some(op), Some(rhs)) = (
        tokens.get(cursor),
        tokens.get(cursor + 1),
        tokens.get(cursor + 2),
    ) && op.is_op("==")
    {
        if is_empty_batch_literal(rhs) {
            insert_all_var_names(&lhs.text, guarded);
        } else if is_empty_batch_literal(lhs) {
            insert_all_var_names(&rhs.text, guarded);
        }
    }
}

fn collect_guarded_variables(tokens: &[BatchToken]) -> HashSet<String> {
    let mut guarded = HashSet::new();
    for (idx, tok) in tokens.iter().enumerate() {
        if tok.cmd_start && tok.is_keyword("if") {
            let cursor = advance_if_prefix(tokens, idx);
            collect_if_guarded_vars(tokens, cursor, &mut guarded);
        }
    }
    guarded
}

fn is_switch_flag_segment(seg: &str) -> bool {
    if seg.is_empty() {
        return false;
    }
    let bytes = seg.as_bytes();
    if bytes.len() <= 2 {
        bytes.iter().all(u8::is_ascii_alphanumeric)
    } else {
        bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
    }
}

fn apply_delete_switches(
    tok: &BatchToken,
    is_del: bool,
    has_s: &mut bool,
    has_q_or_f: &mut bool,
) -> bool {
    if tok.has_quotes || tok.has_var_expansion() {
        return false;
    }
    let Some(rest) = tok.text.strip_prefix('/') else {
        return false;
    };
    if rest.is_empty() || !rest.split('/').all(is_switch_flag_segment) {
        return false;
    }
    for seg in rest.split('/') {
        *has_s |= seg.eq_ignore_ascii_case("s");
        *has_q_or_f |= seg.eq_ignore_ascii_case("q") || (is_del && seg.eq_ignore_ascii_case("f"));
    }
    true
}

fn classify_delete_args<'a>(
    tokens: &'a [BatchToken],
    arg_indices: &[usize],
    is_del: bool,
) -> (bool, Vec<&'a BatchToken>) {
    let mut has_s = false;
    let mut has_q_or_f = false;
    let mut targets = Vec::new();
    for &arg_idx in arg_indices {
        let tok = &tokens[arg_idx];
        if !apply_delete_switches(tok, is_del, &mut has_s, &mut has_q_or_f) {
            targets.push(tok);
        }
    }
    (has_s && has_q_or_f, targets)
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

    let (is_recursive_forced, targets) = classify_delete_args(tokens, &cmd.arg_indices, is_del);
    if !is_recursive_forced {
        return;
    }

    if targets
        .into_iter()
        .any(|target| is_unguarded_delete_target(target, guarded_vars))
    {
        emit_code_line(head.line, "unguarded-destructive-delete", code_lines, hits);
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
    cmd: &BatchCommand<'_>,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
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
    emit_code_line(head.line, "unchecked-cd", code_lines, hits);
}

fn token_checks_errorlevel(tok: &BatchToken) -> bool {
    if tok.is_keyword("errorlevel") {
        return true;
    }
    let lower = tok.text.to_ascii_lowercase();
    lower.contains("%errorlevel%") || lower.contains("!errorlevel!")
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
    tokens
        .iter()
        .skip(idx + 1)
        .take(5)
        .take_while(|tok| !tok.is_newline())
        .any(token_checks_errorlevel)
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

enum CurlOptionAction {
    Insecure,
    SkipNext,
    StopOptions,
    Continue,
}

fn classify_curl_short_option(short: &str) -> CurlOptionAction {
    let bytes = short.as_bytes();
    for (idx, &byte) in bytes.iter().enumerate() {
        if byte == b'k' {
            return CurlOptionAction::Insecure;
        }
        if CURL_VALUE_SHORT_OPTIONS.contains(&byte) {
            return if idx + 1 == bytes.len() {
                CurlOptionAction::SkipNext
            } else {
                CurlOptionAction::Continue
            };
        }
    }
    CurlOptionAction::Continue
}

fn classify_curl_option(text: &str) -> CurlOptionAction {
    if text == "--" {
        return CurlOptionAction::StopOptions;
    }
    if text == "--insecure" {
        return CurlOptionAction::Insecure;
    }
    if text.starts_with("--") {
        let needs_val = !text.contains('=') && is_curl_long_arg_with_value(text);
        return if needs_val {
            CurlOptionAction::SkipNext
        } else {
            CurlOptionAction::Continue
        };
    }
    text.strip_prefix('-')
        .map_or(CurlOptionAction::Continue, classify_curl_short_option)
}

fn has_insecure_curl_option(tokens: &[BatchToken], arg_indices: &[usize]) -> bool {
    let mut pos = 0usize;
    while let Some(&tok_idx) = arg_indices.get(pos) {
        match classify_curl_option(tokens[tok_idx].text.as_str()) {
            CurlOptionAction::Insecure => return true,
            CurlOptionAction::StopOptions => break,
            CurlOptionAction::SkipNext => pos += 2,
            CurlOptionAction::Continue => pos += 1,
        }
    }
    false
}

const CURL_LONG_VALUE_OPTIONS: &[&str] = &[
    "--header",
    "--data",
    "--data-raw",
    "--data-binary",
    "--output",
    "--request",
    "--user",
    "--user-agent",
    "--cookie",
    "--form",
    "--proxy",
    "--config",
];

fn is_curl_long_arg_with_value(flag: &str) -> bool {
    CURL_LONG_VALUE_OPTIONS.contains(&flag)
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
        ) || matches_certutil_downloaded_target(tokens, cmd, &next_base)
        {
            emit_code_line(head.line, "pipe-download-to-shell", code_lines, hits);
        }
    }
}

fn matches_certutil_downloaded_target(
    tokens: &[BatchToken],
    cmd: &BatchCommand<'_>,
    next_base: &str,
) -> bool {
    if next_base.is_empty() {
        return false;
    }
    for &idx in cmd.arg_indices.iter().rev() {
        if is_certutil_local_path_arg(&tokens[idx]) {
            return command_base_lower(&tokens[idx]) == next_base;
        }
    }
    false
}

fn is_certutil_local_path_arg(tok: &BatchToken) -> bool {
    let trimmed = tok.text.trim_matches('"');
    !trimmed.is_empty()
        && !trimmed.starts_with('-')
        && !trimmed.starts_with('/')
        && !trimmed.contains("://")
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
