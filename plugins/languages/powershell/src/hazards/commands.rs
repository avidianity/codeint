use std::collections::{BTreeSet, HashSet};

use codeint_model::path_file_name;

use crate::functions::skip_newlines;
use crate::lexer::{PsToken, PsTokenKind};

use super::{emit_line, normalize_var_name, token_unquoted_text, unquote_ps_string};

const DOWNLOADER_COMMANDS: &[&str] = &[
    "invoke-webrequest",
    "iwr",
    "invoke-restmethod",
    "irm",
    "curl",
    "wget",
];

const DOWNLOADER_MEMBERS: &[&str] = &[
    "downloadstring",
    "downloadstringtaskasync",
    "downloaddata",
    "getstringasync",
    "getbytearrayasync",
];

const REMOVE_ITEM_COMMANDS: &[&str] = &["remove-item", "ri", "rm", "del", "rd", "erase", "rmdir"];

const CREDENTIAL_TYPES: &[&str] = &[
    "networkcredential",
    "system.net.networkcredential",
    "net.networkcredential",
    "pscredential",
    "system.management.automation.pscredential",
];

const ANCHORED_PATH_VARS: &[&str] = &["psscriptroot", "pscommandpath", "pwd", "home"];

const CURL_BOOLEAN_SHORT_OPTIONS: &[u8] = b"012346BGILMNOQRSVZafgijklnpqsv";

const CURL_VALUE_SHORT_OPTIONS: &[u8] = b"ACDEFHKPQTUXYbcdehmortuwxyz";

struct CommandScan<'a> {
    tokens: &'a [PsToken],
    match_close: &'a [Option<usize>],
    code_lines: &'a BTreeSet<u32>,
    hits: &'a mut BTreeSet<(u32, &'static str)>,
}

pub(super) fn check_stream(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let mut scan = CommandScan {
        tokens,
        match_close,
        code_lines,
        hits,
    };
    let mut guarded = HashSet::new();
    scan.inspect_range(0, tokens.len(), &mut guarded);
}

impl CommandScan<'_> {
    fn inspect_range(&mut self, start: usize, end: usize, guarded: &mut HashSet<String>) {
        collect_param_guards(self.tokens, self.match_close, start, end, guarded);
        let mut stmt_start = start;
        let mut idx = start;
        while idx < end {
            let tok = &self.tokens[idx];
            if tok.is_newline() || tok.is_op(";") || tok.is_op("&&") || tok.is_op("||") {
                if stmt_start < idx {
                    self.inspect_statement(stmt_start, idx, guarded);
                }
                stmt_start = idx + 1;
                idx += 1;
                continue;
            }
            if let Some(close) = self.match_close[idx]
                && close < end
            {
                idx = close + 1;
                continue;
            }
            idx += 1;
        }
        if stmt_start < end {
            self.inspect_statement(stmt_start, end, guarded);
        }
    }

    fn inspect_statement(&mut self, start: usize, end: usize, guarded: &mut HashSet<String>) {
        let start = skip_newlines(self.tokens, start, end);
        if start >= end {
            return;
        }
        if (self.tokens[start].is_word_ci("if") || self.tokens[start].is_word_ci("elseif"))
            && let Some((cond_open, cond_close, body_open, body_close)) =
                parse_if_header(self.tokens, self.match_close, start, end)
        {
            self.inspect_range(cond_open + 1, cond_close, guarded);
            let mut inner_guarded = guarded.clone();
            collect_condition_guards(self.tokens, cond_open + 1, cond_close, &mut inner_guarded);
            self.inspect_range(body_open + 1, body_close, &mut inner_guarded);
            if body_exits_early(self.tokens, body_open + 1, body_close) {
                collect_early_exit_guards(self.tokens, cond_open + 1, cond_close, guarded);
            }
            self.inspect_range(body_close + 1, end, guarded);
            return;
        }

        if is_callable_decl_start(&self.tokens[start]) {
            self.inspect_nested_blocks(start, end, &HashSet::new());
            return;
        }

        let stages = split_pipeline_stages(self.tokens, self.match_close, start, end);
        self.check_pipeline(&stages, guarded);
        self.inspect_nested_blocks(start, end, guarded);
    }

    fn inspect_nested_blocks(&mut self, start: usize, end: usize, guarded: &HashSet<String>) {
        let mut idx = start;
        while idx < end {
            if let Some(close) = self.match_close[idx]
                && close < end
            {
                let tok = &self.tokens[idx];
                if matches!(tok.text.as_str(), "{" | "(" | "$(" | "@(" | "@{") {
                    let mut child_guarded = guarded.clone();
                    self.inspect_range(idx + 1, close, &mut child_guarded);
                }
                idx = close + 1;
                continue;
            }
            idx += 1;
        }
    }

    fn check_pipeline(&mut self, stages: &[(usize, usize)], guarded: &HashSet<String>) {
        let mut download_stage_line: Option<u32> = None;
        let mut handled_iex_stages: HashSet<usize> = HashSet::new();

        if stages.len() >= 2 {
            for (stage_idx, &(s_start, s_end)) in stages.iter().enumerate() {
                if let Some(dl_line) = find_downloader_line(self.tokens, s_start, s_end)
                    && download_stage_line.is_none()
                {
                    download_stage_line = Some(dl_line);
                } else if let Some(dl_line) = download_stage_line
                    && stage_command_idx(self.tokens, s_start, s_end)
                        .is_some_and(|c| is_iex_cmd(&self.tokens[c]))
                {
                    emit_line(
                        dl_line,
                        "download-to-invoke-expression",
                        self.code_lines,
                        self.hits,
                    );
                    handled_iex_stages.insert(stage_idx);
                }
            }
        }

        for (stage_idx, &(s_start, s_end)) in stages.iter().enumerate() {
            self.check_stage(
                s_start,
                s_end,
                stage_idx > 0,
                handled_iex_stages.contains(&stage_idx),
                guarded,
            );
        }
    }

    fn check_stage(
        &mut self,
        start: usize,
        end: usize,
        preceded_by_pipe: bool,
        handled_as_download: bool,
        guarded: &HashSet<String>,
    ) {
        check_error_action_preference(self.tokens, start, end, self.code_lines, self.hits);
        check_tls_property_overrides(
            self.tokens,
            self.match_close,
            start,
            end,
            self.code_lines,
            self.hits,
        );
        check_skip_certificate_check(self.tokens, start, end, self.code_lines, self.hits);
        check_suppressed_error_action_param(
            self.tokens,
            self.match_close,
            start,
            end,
            self.code_lines,
            self.hits,
        );
        check_credential_ctors(
            self.tokens,
            self.match_close,
            start,
            end,
            self.code_lines,
            self.hits,
        );

        let Some(cmd_idx) = stage_command_idx(self.tokens, start, end) else {
            return;
        };
        let cmd = &self.tokens[cmd_idx];
        if is_iex_cmd(cmd) && !handled_as_download {
            check_invoke_expression(
                self.tokens,
                cmd_idx,
                end,
                preceded_by_pipe,
                self.code_lines,
                self.hits,
            );
        }
        check_execution_policy(self.tokens, cmd_idx, end, self.code_lines, self.hits);
        check_convert_to_secure_string(self.tokens, cmd_idx, end, self.code_lines, self.hits);
        check_curl_wget_insecure(self.tokens, cmd_idx, end, self.code_lines, self.hits);
        check_remove_item(
            self.tokens,
            self.match_close,
            cmd_idx,
            end,
            guarded,
            self.code_lines,
            self.hits,
        );
    }
}

fn split_pipeline_stages(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    end: usize,
) -> Vec<(usize, usize)> {
    let mut stages = Vec::new();
    let mut stage_start = start;
    let mut idx = start;
    while idx < end {
        if tokens[idx].is_op("|") {
            if stage_start < idx {
                stages.push((stage_start, idx));
            }
            stage_start = idx + 1;
            idx += 1;
            continue;
        }
        if let Some(close) = match_close[idx]
            && close < end
        {
            idx = close + 1;
            continue;
        }
        idx += 1;
    }
    if stage_start < end {
        stages.push((stage_start, end));
    }
    stages
}

fn stage_command_idx(tokens: &[PsToken], start: usize, end: usize) -> Option<usize> {
    let mut pos = skip_newlines(tokens, start, end);
    if pos >= end {
        return None;
    }
    if tokens[pos].kind == PsTokenKind::Variable && pos + 1 < end && tokens[pos + 1].is_op("=") {
        pos = skip_newlines(tokens, pos + 2, end);
    }
    if pos < end && (tokens[pos].is_op("&") || tokens[pos].is_op(".")) {
        pos = skip_newlines(tokens, pos + 1, end);
    }
    (pos < end && tokens[pos].kind == PsTokenKind::Word && !tokens[pos].has_escape).then_some(pos)
}

fn is_iex_cmd(tok: &PsToken) -> bool {
    tok.is_word_ci("invoke-expression") || tok.is_word_ci("iex")
}

fn check_invoke_expression(
    tokens: &[PsToken],
    cmd_idx: usize,
    end: usize,
    preceded_by_pipe: bool,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let args = &tokens[cmd_idx + 1..end];
    if slice_contains_downloader(args) {
        emit_line(
            tokens[cmd_idx].line,
            "download-to-invoke-expression",
            code_lines,
            hits,
        );
        return;
    }
    let has_dynamic_arg = args.iter().any(|tok| {
        tok.kind == PsTokenKind::Variable
            || tok.has_interpolation
            || tok.is_op("(")
            || tok.is_op("$(")
    });
    if preceded_by_pipe || has_dynamic_arg {
        emit_line(tokens[cmd_idx].line, "invoke-expression", code_lines, hits);
    }
}

fn find_downloader_line(tokens: &[PsToken], start: usize, end: usize) -> Option<u32> {
    for idx in start..end {
        if is_downloader_token(tokens, idx) {
            return Some(tokens[idx].line);
        }
    }
    None
}

fn slice_contains_downloader(slice: &[PsToken]) -> bool {
    (0..slice.len()).any(|idx| is_downloader_token(slice, idx))
}

fn is_downloader_token(tokens: &[PsToken], idx: usize) -> bool {
    let tok = &tokens[idx];
    if tok.kind != PsTokenKind::Word || tok.has_escape {
        return false;
    }
    let base = path_file_name(&tok.text);
    let base = base
        .strip_suffix(".exe")
        .or_else(|| base.strip_suffix(".EXE"))
        .unwrap_or(base);
    if DOWNLOADER_COMMANDS
        .iter()
        .any(|cmd| base.eq_ignore_ascii_case(cmd))
    {
        return idx == 0 || !tokens[idx - 1].is_op(".");
    }
    idx > 0
        && tokens[idx - 1].is_op(".")
        && DOWNLOADER_MEMBERS
            .iter()
            .any(|member| tok.text.eq_ignore_ascii_case(member))
}

fn check_execution_policy(
    tokens: &[PsToken],
    cmd_idx: usize,
    end: usize,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let cmd = &tokens[cmd_idx];
    if cmd.is_word_ci("set-executionpolicy") {
        for tok in &tokens[(cmd_idx + 1)..end] {
            let val = token_unquoted_text(tok);
            if val.eq_ignore_ascii_case("bypass") || val.eq_ignore_ascii_case("unrestricted") {
                emit_line(cmd.line, "execution-policy-bypass", code_lines, hits);
                return;
            }
        }
        return;
    }
    let base = path_file_name(&cmd.text);
    let is_ps_host = base.eq_ignore_ascii_case("powershell")
        || base.eq_ignore_ascii_case("powershell.exe")
        || base.eq_ignore_ascii_case("pwsh")
        || base.eq_ignore_ascii_case("pwsh.exe")
        || cmd.is_word_ci("start-process");
    if !is_ps_host {
        return;
    }
    for idx in (cmd_idx + 1)..end {
        let tok = &tokens[idx];
        let flag_text = if tok.kind == PsTokenKind::DashWord {
            tok.text.as_str()
        } else if cmd.is_word_ci("start-process") && tok.kind == PsTokenKind::String {
            unquote_ps_string(&tok.text)
        } else {
            continue;
        };
        if (flag_text.eq_ignore_ascii_case("-executionpolicy")
            || flag_text.eq_ignore_ascii_case("-ep")
            || flag_text.eq_ignore_ascii_case("-ex")
            || flag_text.eq_ignore_ascii_case("-exec"))
            && let Some(val_idx) = policy_value_idx(tokens, idx, end)
        {
            let val = token_unquoted_text(&tokens[val_idx]);
            if val.eq_ignore_ascii_case("bypass") || val.eq_ignore_ascii_case("unrestricted") {
                emit_line(cmd.line, "execution-policy-bypass", code_lines, hits);
                return;
            }
        }
    }
}

fn check_error_action_preference(
    tokens: &[PsToken],
    start: usize,
    end: usize,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let pos = skip_newlines(tokens, start, end);
    if pos + 2 >= end || tokens[pos].kind != PsTokenKind::Variable || !tokens[pos + 1].is_op("=") {
        return;
    }
    if normalize_var_name(&tokens[pos].text) != "erroractionpreference" {
        return;
    }
    let val_idx = skip_newlines(tokens, pos + 2, end);
    if val_idx >= end {
        return;
    }
    let rhs = &tokens[val_idx..end];
    let suppressed = rhs.iter().any(|tok| {
        let val = token_unquoted_text(tok);
        val.eq_ignore_ascii_case("silentlycontinue")
            || val.eq_ignore_ascii_case("ignore")
            || (tok.kind == PsTokenKind::Number && tok.text == "0")
    });
    if suppressed {
        emit_line(
            tokens[pos].line,
            "suppressed-error-action",
            code_lines,
            hits,
        );
    }
}

fn check_suppressed_error_action_param(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    end: usize,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let mut suppressed_line: Option<u32> = None;
    let mut has_error_variable = false;
    let mut idx = start;
    while idx < end {
        if let Some(close) = match_close[idx]
            && close < end
        {
            idx = close + 1;
            continue;
        }
        let tok = &tokens[idx];
        if tok.kind == PsTokenKind::DashWord {
            if tok.is_dash_ci("-errorvariable") || tok.is_dash_ci("-ev") {
                has_error_variable = true;
            } else if (tok.is_dash_ci("-erroraction") || tok.is_dash_ci("-ea"))
                && let Some(val_idx) = param_value_idx(tokens, idx, end)
            {
                let val = token_unquoted_text(&tokens[val_idx]);
                if val.eq_ignore_ascii_case("silentlycontinue")
                    || val.eq_ignore_ascii_case("ignore")
                    || (tokens[val_idx].kind == PsTokenKind::Number && tokens[val_idx].text == "0")
                {
                    suppressed_line = Some(tok.line);
                }
            }
        }
        idx += 1;
    }
    if let Some(line) = suppressed_line
        && !has_error_variable
    {
        emit_line(line, "suppressed-error-action", code_lines, hits);
    }
}

fn check_skip_certificate_check(
    tokens: &[PsToken],
    start: usize,
    end: usize,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    for idx in start..end {
        if tokens[idx].is_dash_ci("-skipcertificatecheck")
            && !is_explicit_false_switch(tokens, idx, end)
        {
            emit_line(tokens[idx].line, "insecure-tls", code_lines, hits);
        }
    }
}

fn check_tls_property_overrides(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    end: usize,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let mut eq_idx = None;
    let mut idx = start;
    while idx < end {
        if tokens[idx].is_op("=") {
            eq_idx = Some(idx);
            break;
        }
        if let Some(close) = match_close[idx]
            && close < end
        {
            idx = close + 1;
            continue;
        }
        idx += 1;
    }
    let Some(eq) = eq_idx else {
        return;
    };
    if eq == start {
        return;
    }
    let prop = &tokens[eq - 1];
    if prop.kind != PsTokenKind::Word {
        return;
    }
    let rhs_start = skip_newlines(tokens, eq + 1, end);
    if rhs_start >= end {
        return;
    }
    if prop.is_word_ci("servercertificatevalidationcallback") {
        if tokens[rhs_start].is_op("{")
            && let Some(close) = match_close[rhs_start]
            && close < end
            && block_returns_true(&tokens[rhs_start + 1..close])
        {
            emit_line(prop.line, "insecure-tls", code_lines, hits);
        }
        return;
    }
    if prop.is_word_ci("checkcertificaterevocationlist") {
        if tokens[rhs_start].kind == PsTokenKind::Variable
            && tokens[rhs_start].text.eq_ignore_ascii_case("$false")
        {
            emit_line(prop.line, "insecure-tls", code_lines, hits);
        }
        return;
    }
    if prop.is_word_ci("securityprotocol") {
        let uses_weak_protocol = tokens[rhs_start..end].iter().any(|tok| {
            token_unquoted_text(tok)
                .split([',', ' ', '\t'])
                .any(|part| {
                    part.eq_ignore_ascii_case("ssl3")
                        || part.eq_ignore_ascii_case("tls")
                        || part.eq_ignore_ascii_case("tls11")
                })
        });
        if uses_weak_protocol {
            emit_line(prop.line, "insecure-tls", code_lines, hits);
        }
    }
}

fn block_returns_true(slice: &[PsToken]) -> bool {
    let mut non_trivia = slice
        .iter()
        .filter(|t| !t.is_newline() && !t.is_op(";"))
        .peekable();
    if non_trivia.peek().is_some_and(|t| t.is_word_ci("param")) {
        non_trivia.next();
        if non_trivia.peek().is_some_and(|t| t.is_op("(")) {
            let mut depth = 0usize;
            for tok in non_trivia.by_ref() {
                if tok.is_op("(") {
                    depth += 1;
                } else if tok.is_op(")") {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        break;
                    }
                }
            }
        }
    }
    let rest: Vec<&PsToken> = non_trivia.collect();
    match rest.as_slice() {
        [only] => only.kind == PsTokenKind::Variable && only.text.eq_ignore_ascii_case("$true"),
        [ret, val] => {
            ret.is_word_ci("return")
                && val.kind == PsTokenKind::Variable
                && val.text.eq_ignore_ascii_case("$true")
        }
        _ => false,
    }
}

enum CurlShortFlag {
    Insecure,
    TakesValue,
    Other,
}

fn classify_curl_short_flag(short: &str) -> CurlShortFlag {
    let bytes = short.as_bytes();
    let Some((&last, prefix)) = bytes.split_last() else {
        return CurlShortFlag::Other;
    };
    if !prefix
        .iter()
        .all(|b| CURL_BOOLEAN_SHORT_OPTIONS.contains(b))
    {
        return CurlShortFlag::Other;
    }
    let last_is_bool = CURL_BOOLEAN_SHORT_OPTIONS.contains(&last);
    let last_is_val = CURL_VALUE_SHORT_OPTIONS.contains(&last);
    if !last_is_bool && !last_is_val {
        return CurlShortFlag::Other;
    }
    if bytes.contains(&b'k') {
        CurlShortFlag::Insecure
    } else if last_is_val {
        CurlShortFlag::TakesValue
    } else {
        CurlShortFlag::Other
    }
}

fn check_curl_wget_insecure(
    tokens: &[PsToken],
    cmd_idx: usize,
    end: usize,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let base = path_file_name(&tokens[cmd_idx].text);
    let is_curl = base.eq_ignore_ascii_case("curl") || base.eq_ignore_ascii_case("curl.exe");
    let is_wget = base.eq_ignore_ascii_case("wget") || base.eq_ignore_ascii_case("wget.exe");
    if !is_curl && !is_wget {
        return;
    }
    let mut skip_next = false;
    for idx in (cmd_idx + 1)..end {
        if skip_next {
            skip_next = false;
            continue;
        }
        let tok = &tokens[idx];
        if is_curl {
            if tok.kind == PsTokenKind::DashWord
                && !tokens.get(idx + 1).is_some_and(|next| next.is_op(":"))
                && let Some(short) = tok.text.strip_prefix('-')
            {
                match classify_curl_short_flag(short) {
                    CurlShortFlag::Insecure => {
                        emit_line(tokens[cmd_idx].line, "insecure-tls", code_lines, hits);
                        return;
                    }
                    CurlShortFlag::TakesValue => {
                        skip_next = true;
                    }
                    CurlShortFlag::Other => {}
                }
            }
            if tok.is_op("--")
                && tokens
                    .get(idx + 1)
                    .is_some_and(|next| next.is_word_ci("insecure"))
            {
                emit_line(tokens[cmd_idx].line, "insecure-tls", code_lines, hits);
                return;
            }
        } else if tok.is_op("--")
            && tokens
                .get(idx + 1)
                .is_some_and(|next| next.is_word_ci("no-check-certificate"))
        {
            emit_line(tokens[cmd_idx].line, "insecure-tls", code_lines, hits);
            return;
        }
    }
}

fn check_convert_to_secure_string(
    tokens: &[PsToken],
    cmd_idx: usize,
    end: usize,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    if !tokens[cmd_idx].is_word_ci("convertto-securestring") {
        return;
    }
    for idx in (cmd_idx + 1)..end {
        if tokens[idx].is_dash_ci("-asplaintext") && !is_explicit_false_switch(tokens, idx, end) {
            emit_line(
                tokens[cmd_idx].line,
                "plaintext-credential",
                code_lines,
                hits,
            );
            return;
        }
    }
}

fn check_credential_ctors(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    end: usize,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    for idx in start..end {
        if tokens[idx].is_op("[")
            && let Some(close_bracket) = match_close[idx]
            && close_bracket + 3 < end
            && is_credential_type_slice(&tokens[idx + 1..close_bracket])
            && tokens[close_bracket + 1].is_op("::")
            && tokens[close_bracket + 2].is_word_ci("new")
            && tokens[close_bracket + 3].is_op("(")
            && let Some(close_paren) = match_close[close_bracket + 3]
            && close_paren < end
            && second_arg_is_string_literal(tokens, match_close, close_bracket + 4, close_paren)
        {
            emit_line(tokens[idx].line, "plaintext-credential", code_lines, hits);
        }
        if tokens[idx].is_word_ci("new-object") {
            check_new_object_credential(tokens, match_close, idx, end, code_lines, hits);
        }
    }
}

fn check_new_object_credential(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    cmd_idx: usize,
    end: usize,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let mut pos = cmd_idx + 1;
    if pos < end && tokens[pos].is_dash_ci("-typename") {
        pos += 1;
    }
    let type_start = pos;
    while pos < end
        && (tokens[pos].kind == PsTokenKind::Word
            || tokens[pos].kind == PsTokenKind::String
            || tokens[pos].is_op("."))
    {
        pos += 1;
    }
    if !is_credential_type_slice(&tokens[type_start..pos]) {
        return;
    }
    if pos < end
        && tokens[pos].is_op("(")
        && let Some(close_paren) = match_close[pos]
        && close_paren < end
        && second_arg_is_string_literal(tokens, match_close, pos + 1, close_paren)
    {
        emit_line(
            tokens[cmd_idx].line,
            "plaintext-credential",
            code_lines,
            hits,
        );
        return;
    }
    for arg_pos in pos..end {
        if tokens[arg_pos].is_dash_ci("-argumentlist")
            && second_arg_is_string_literal(tokens, match_close, arg_pos + 1, end)
        {
            emit_line(
                tokens[cmd_idx].line,
                "plaintext-credential",
                code_lines,
                hits,
            );
            return;
        }
    }
}

fn is_credential_type_slice(slice: &[PsToken]) -> bool {
    let joined: String = slice.iter().map(token_unquoted_text).collect();
    CREDENTIAL_TYPES
        .iter()
        .any(|ty| joined.eq_ignore_ascii_case(ty))
}

fn second_arg_is_string_literal(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    end: usize,
) -> bool {
    let mut comma_count = 0usize;
    let mut second_start = None;
    let mut second_end = end;
    let mut idx = start;
    while idx < end {
        if tokens[idx].is_op(",") {
            comma_count += 1;
            if comma_count == 1 {
                second_start = Some(idx + 1);
            } else if comma_count == 2 {
                second_end = idx;
                break;
            }
            idx += 1;
            continue;
        }
        if let Some(close) = match_close[idx]
            && close < end
        {
            idx = close + 1;
            continue;
        }
        idx += 1;
    }
    let Some(s_start) = second_start else {
        return false;
    };
    let arg_tokens: Vec<&PsToken> = tokens[s_start..second_end]
        .iter()
        .filter(|t| !t.is_newline())
        .collect();
    arg_tokens.len() == 1
        && arg_tokens[0].kind == PsTokenKind::String
        && !arg_tokens[0].has_interpolation
        && !unquote_ps_string(&arg_tokens[0].text).is_empty()
}

fn check_remove_item(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    cmd_idx: usize,
    end: usize,
    guarded: &HashSet<String>,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let cmd = &tokens[cmd_idx];
    if !REMOVE_ITEM_COMMANDS.iter().any(|name| cmd.is_word_ci(name)) {
        return;
    }
    let mut has_recurse = false;
    let mut has_force = false;
    let mut path_tokens: Vec<&PsToken> = Vec::new();
    let mut expect_value = false;
    let mut expect_path = false;
    let mut idx = cmd_idx + 1;
    while idx < end {
        if let Some(close) = match_close[idx]
            && close < end
        {
            idx = close + 1;
            continue;
        }
        let tok = &tokens[idx];
        if tok.is_newline() {
            idx += 1;
            continue;
        }
        if tok.kind == PsTokenKind::DashWord {
            expect_value = false;
            expect_path = false;
            if tok.is_dash_ci("-recurse") && !is_explicit_false_switch(tokens, idx, end) {
                has_recurse = true;
            } else if tok.is_dash_ci("-force") && !is_explicit_false_switch(tokens, idx, end) {
                has_force = true;
            } else if tok.is_dash_ci("-path") || tok.is_dash_ci("-literalpath") {
                expect_path = true;
            } else if !is_switch_without_value(tok) {
                expect_value = true;
            }
            if idx + 2 < end && tokens[idx + 1].is_op(":") {
                if expect_path {
                    path_tokens.push(&tokens[idx + 2]);
                }
                expect_path = false;
                expect_value = false;
                idx += 3;
                continue;
            }
            idx += 1;
            continue;
        }
        if expect_path {
            path_tokens.push(tok);
            expect_path = false;
        } else if expect_value {
            expect_value = false;
        } else if matches!(
            tok.kind,
            PsTokenKind::Variable | PsTokenKind::String | PsTokenKind::Word
        ) {
            path_tokens.push(tok);
        }
        idx += 1;
    }

    if has_recurse
        && has_force
        && path_tokens
            .iter()
            .copied()
            .any(|tok| is_unguarded_remove_target(tok, guarded))
    {
        emit_line(cmd.line, "unguarded-remove-item", code_lines, hits);
    }
}

fn is_switch_without_value(tok: &PsToken) -> bool {
    tok.is_dash_ci("-whatif")
        || tok.is_dash_ci("-confirm")
        || tok.is_dash_ci("-verbose")
        || tok.is_dash_ci("-debug")
}

fn is_unguarded_remove_target(tok: &PsToken, guarded: &HashSet<String>) -> bool {
    match tok.kind {
        PsTokenKind::Variable => {
            let name = normalize_var_name(&tok.text);
            !guarded.contains(&name)
        }
        PsTokenKind::String if tok.has_interpolation => {
            let inner = unquote_ps_string(&tok.text);
            let trimmed = inner.trim_start_matches(['/', '\\']);
            let Some(after_dollar) = trimmed.strip_prefix('$') else {
                return false;
            };
            let var_len = after_dollar
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b':'))
                .count();
            if var_len == 0 {
                return false;
            }
            let var_name = normalize_var_name(&after_dollar[..var_len]);
            let rest = &after_dollar[var_len..];
            if ANCHORED_PATH_VARS.contains(&var_name.as_str()) && has_literal_subpath(rest) {
                return false;
            }
            !guarded.contains(&var_name)
        }
        _ => false,
    }
}

fn has_literal_subpath(rest: &str) -> bool {
    let Some(after_sep) = rest.strip_prefix('/').or_else(|| rest.strip_prefix('\\')) else {
        return false;
    };
    !after_sep.is_empty() && !after_sep.starts_with('*') && !after_sep.starts_with('$')
}

fn param_value_idx(tokens: &[PsToken], flag_idx: usize, end: usize) -> Option<usize> {
    let next = flag_idx + 1;
    if next >= end {
        return None;
    }
    if tokens[next].is_op(":") {
        (next + 1 < end).then_some(next + 1)
    } else {
        Some(next)
    }
}

fn policy_value_idx(tokens: &[PsToken], flag_idx: usize, end: usize) -> Option<usize> {
    let next = flag_idx + 1;
    if next >= end {
        return None;
    }
    if tokens[next].is_op(":") || tokens[next].is_op(",") {
        (next + 1 < end).then_some(next + 1)
    } else {
        Some(next)
    }
}

fn is_explicit_false_switch(tokens: &[PsToken], flag_idx: usize, end: usize) -> bool {
    flag_idx + 2 < end
        && tokens[flag_idx + 1].is_op(":")
        && tokens[flag_idx + 2].kind == PsTokenKind::Variable
        && tokens[flag_idx + 2].text.eq_ignore_ascii_case("$false")
}

fn parse_if_header(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    if_idx: usize,
    end: usize,
) -> Option<(usize, usize, usize, usize)> {
    let cond_open = skip_newlines(tokens, if_idx + 1, end);
    if cond_open >= end || !tokens[cond_open].is_op("(") {
        return None;
    }
    let cond_close = match_close[cond_open]?;
    if cond_close >= end {
        return None;
    }
    let body_open = skip_newlines(tokens, cond_close + 1, end);
    if body_open >= end || !tokens[body_open].is_op("{") {
        return None;
    }
    let body_close = match_close[body_open]?;
    if body_close >= end {
        return None;
    }
    Some((cond_open, cond_close, body_open, body_close))
}

fn collect_condition_guards(
    tokens: &[PsToken],
    start: usize,
    end: usize,
    guarded: &mut HashSet<String>,
) {
    let slice = &tokens[start..end];
    let has_null_eq = slice.windows(3).any(|win| {
        (win[1].is_dash_ci("-eq") || win[1].is_dash_ci("-ieq"))
            && (win[0].text.eq_ignore_ascii_case("$null")
                || win[2].text.eq_ignore_ascii_case("$null"))
    });
    if has_null_eq {
        return;
    }
    let has_null_helper = slice
        .iter()
        .any(|tok| tok.is_word_ci("isnullorwhitespace") || tok.is_word_ci("isnullorempty"));
    let starts_negated = slice
        .first()
        .is_some_and(|tok| tok.is_dash_ci("-not") || tok.is_op("!"));
    if (has_null_helper && !starts_negated) || (!has_null_helper && starts_negated) {
        return;
    }
    for tok in slice {
        if tok.kind == PsTokenKind::Variable
            && !tok.text.eq_ignore_ascii_case("$null")
            && !tok.text.eq_ignore_ascii_case("$true")
            && !tok.text.eq_ignore_ascii_case("$false")
        {
            guarded.insert(normalize_var_name(&tok.text));
        }
    }
}

fn collect_early_exit_guards(
    tokens: &[PsToken],
    start: usize,
    end: usize,
    guarded: &mut HashSet<String>,
) {
    for tok in &tokens[start..end] {
        if tok.kind == PsTokenKind::Variable
            && !tok.text.eq_ignore_ascii_case("$null")
            && !tok.text.eq_ignore_ascii_case("$true")
            && !tok.text.eq_ignore_ascii_case("$false")
        {
            guarded.insert(normalize_var_name(&tok.text));
        }
    }
}

fn body_exits_early(tokens: &[PsToken], start: usize, end: usize) -> bool {
    tokens[start..end]
        .iter()
        .any(|tok| tok.is_word_ci("return") || tok.is_word_ci("throw") || tok.is_word_ci("exit"))
}

fn collect_param_guards(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    end: usize,
    guarded: &mut HashSet<String>,
) {
    let mut idx = start;
    while idx < end {
        if tokens[idx].is_word_ci("param") {
            let open = skip_newlines(tokens, idx + 1, end);
            if open < end
                && tokens[open].is_op("(")
                && let Some(close) = match_close[open]
                && close < end
            {
                scan_param_list(tokens, match_close, open + 1, close, guarded);
                idx = close + 1;
                continue;
            }
        }
        if let Some(close) = match_close[idx]
            && close < end
        {
            idx = close + 1;
            continue;
        }
        idx += 1;
    }
}

fn scan_param_list(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    end: usize,
    guarded: &mut HashSet<String>,
) {
    let mut has_guard_attr = false;
    let mut idx = start;
    while idx < end {
        let tok = &tokens[idx];
        if tok.is_op(",") {
            has_guard_attr = false;
            idx += 1;
            continue;
        }
        if tok.is_op("[")
            && let Some(close) = match_close[idx]
            && close < end
        {
            if attr_guards_non_empty(&tokens[idx + 1..close]) {
                has_guard_attr = true;
            }
            idx = close + 1;
            continue;
        }
        if tok.kind == PsTokenKind::Variable && has_guard_attr {
            guarded.insert(normalize_var_name(&tok.text));
            has_guard_attr = false;
        }
        idx += 1;
    }
}

fn attr_guards_non_empty(slice: &[PsToken]) -> bool {
    slice.iter().any(|tok| {
        tok.is_word_ci("validatenotnullorempty")
            || tok.is_word_ci("validatenotnull")
            || tok.is_word_ci("validatescript")
            || tok.is_word_ci("mandatory")
    })
}

fn is_callable_decl_start(tok: &PsToken) -> bool {
    tok.is_word_ci("function")
        || tok.is_word_ci("filter")
        || tok.is_word_ci("workflow")
        || tok.is_word_ci("configuration")
        || tok.is_word_ci("class")
}
