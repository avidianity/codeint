use std::collections::{BTreeSet, HashSet};

use codeint_model::path_file_name;

use crate::functions::{expect_delim_block, skip_newlines};
use crate::lexer::{PsToken, PsTokenKind};

use super::{HazardCtx, emit_line, normalize_var_name, token_unquoted_text, unquote_ps_string};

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

struct GuardSet {
    active: HashSet<String>,
    undo: Vec<String>,
}

impl GuardSet {
    fn new() -> Self {
        Self {
            active: HashSet::new(),
            undo: Vec::new(),
        }
    }

    fn contains(&self, name: &str) -> bool {
        self.active.contains(name)
    }

    fn insert(&mut self, name: String) {
        if self.active.insert(name.clone()) {
            self.undo.push(name);
        }
    }

    fn checkpoint(&self) -> usize {
        self.undo.len()
    }

    fn rollback(&mut self, mark: usize) {
        while self.undo.len() > mark {
            if let Some(name) = self.undo.pop() {
                self.active.remove(&name);
            }
        }
    }
}

pub(super) fn check_stream(ctx: &mut HazardCtx<'_>) {
    let mut guarded = GuardSet::new();
    inspect_range(ctx, 0, ctx.tokens.len(), &mut guarded);
}

fn inspect_range(ctx: &mut HazardCtx<'_>, start: usize, end: usize, guarded: &mut GuardSet) {
    collect_param_guards(ctx.tokens, ctx.match_close, start, end, guarded);
    let mut stmt_start = start;
    let mut idx = start;
    while idx < end {
        let tok = &ctx.tokens[idx];
        if tok.is_newline() || tok.is_op(";") || tok.is_op("&&") || tok.is_op("||") {
            if stmt_start < idx {
                inspect_statement(ctx, stmt_start, idx, guarded);
            }
            stmt_start = idx + 1;
            idx += 1;
            continue;
        }
        if let Some(close) = ctx.match_close[idx]
            && close < end
        {
            idx = close + 1;
            continue;
        }
        idx += 1;
    }
    if stmt_start < end {
        inspect_statement(ctx, stmt_start, end, guarded);
    }
}

fn inspect_statement(ctx: &mut HazardCtx<'_>, start: usize, end: usize, guarded: &mut GuardSet) {
    let start = skip_leading_param_block_in_stmt(ctx, start, end, guarded);
    if start >= end {
        return;
    }
    if is_if_or_elseif_branch(ctx.tokens, ctx.match_close, start, end) {
        inspect_if_chain(ctx, start, end, guarded);
        return;
    }

    if is_callable_decl_start(&ctx.tokens[start]) {
        let mut fresh = GuardSet::new();
        inspect_nested_blocks(ctx, start, end, &mut fresh);
        return;
    }

    let stages = split_pipeline_stages(ctx.tokens, ctx.match_close, start, end);
    check_pipeline(ctx, &stages, guarded);
    inspect_nested_blocks(ctx, start, end, guarded);
}

fn is_if_or_elseif_branch(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    end: usize,
) -> bool {
    (tokens[start].is_word_ci("if") || tokens[start].is_word_ci("elseif"))
        && parse_if_header(tokens, match_close, start, end).is_some()
}

fn inspect_if_chain(ctx: &mut HazardCtx<'_>, mut cur: usize, end: usize, guarded: &mut GuardSet) {
    while cur < end {
        cur = skip_newlines(ctx.tokens, cur, end);
        if cur >= end {
            return;
        }
        if (ctx.tokens[cur].is_word_ci("if") || ctx.tokens[cur].is_word_ci("elseif"))
            && let Some((cond_open, cond_close, body_open, body_close)) =
                parse_if_header(ctx.tokens, ctx.match_close, cur, end)
        {
            inspect_range(ctx, cond_open + 1, cond_close, guarded);
            let mark = guarded.checkpoint();
            collect_condition_guards(ctx.tokens, cond_open + 1, cond_close, guarded);
            inspect_range(ctx, body_open + 1, body_close, guarded);
            guarded.rollback(mark);
            if body_exits_early(ctx.tokens, body_open + 1, body_close) {
                collect_early_exit_guards(ctx.tokens, cond_open + 1, cond_close, guarded);
            }
            cur = body_close + 1;
            continue;
        }
        if ctx.tokens[cur].is_word_ci("else")
            && let Some((body_open, body_close)) =
                expect_delim_block(ctx.tokens, ctx.match_close, cur + 1, end, "{")
        {
            let mark = guarded.checkpoint();
            inspect_range(ctx, body_open + 1, body_close, guarded);
            guarded.rollback(mark);
            cur = body_close + 1;
            continue;
        }
        inspect_range(ctx, cur, end, guarded);
        return;
    }
}

fn skip_leading_param_block_in_stmt(
    ctx: &mut HazardCtx<'_>,
    start: usize,
    end: usize,
    guarded: &mut GuardSet,
) -> usize {
    let pos = skip_newlines(ctx.tokens, start, end);
    let mut scan = pos;
    while scan < end && ctx.tokens[scan].is_op("[") {
        let Some(close) = ctx.match_close[scan].filter(|&c| c < end) else {
            break;
        };
        scan = skip_newlines(ctx.tokens, close + 1, end);
    }
    if scan < end && ctx.tokens[scan].is_word_ci("param") {
        let open = skip_newlines(ctx.tokens, scan + 1, end);
        if open < end
            && ctx.tokens[open].is_op("(")
            && let Some(close) = ctx.match_close[open].filter(|&c| c < end)
        {
            inspect_nested_blocks(ctx, pos, close + 1, guarded);
            return skip_newlines(ctx.tokens, close + 1, end);
        }
    }
    pos
}

fn inspect_nested_blocks(
    ctx: &mut HazardCtx<'_>,
    start: usize,
    end: usize,
    guarded: &mut GuardSet,
) {
    let mut idx = start;
    while idx < end {
        if let Some(close) = ctx.match_close[idx]
            && close < end
        {
            let tok = &ctx.tokens[idx];
            if matches!(tok.text.as_str(), "{" | "(" | "$(" | "@(" | "@{") {
                let mark = guarded.checkpoint();
                inspect_range(ctx, idx + 1, close, guarded);
                guarded.rollback(mark);
            }
            idx = close + 1;
            continue;
        }
        idx += 1;
    }
}

fn check_pipeline(ctx: &mut HazardCtx<'_>, stages: &[(usize, usize)], guarded: &GuardSet) {
    let mut download_stage_line: Option<u32> = None;
    let mut handled_iex_stages: HashSet<usize> = HashSet::new();

    if stages.len() >= 2 {
        for (stage_idx, &(s_start, s_end)) in stages.iter().enumerate() {
            if let Some(dl_line) = find_downloader_line(ctx.tokens, s_start, s_end)
                && download_stage_line.is_none()
            {
                download_stage_line = Some(dl_line);
            } else if let Some(dl_line) = download_stage_line
                && stage_command_idx(ctx.tokens, ctx.match_close, s_start, s_end)
                    .is_some_and(|c| is_iex_cmd(&ctx.tokens[c]))
            {
                ctx.emit(dl_line, "download-to-invoke-expression");
                handled_iex_stages.insert(stage_idx);
            }
        }
    }

    for (stage_idx, &(s_start, s_end)) in stages.iter().enumerate() {
        check_stage(
            ctx,
            s_start,
            s_end,
            stage_idx > 0,
            handled_iex_stages.contains(&stage_idx),
            guarded,
        );
    }
}

fn check_stage(
    ctx: &mut HazardCtx<'_>,
    start: usize,
    end: usize,
    preceded_by_pipe: bool,
    handled_as_download: bool,
    guarded: &GuardSet,
) {
    check_error_action_preference(ctx.tokens, start, end, ctx.code_lines, ctx.hits);
    check_tls_property_overrides(
        ctx.tokens,
        ctx.match_close,
        start,
        end,
        ctx.code_lines,
        ctx.hits,
    );
    check_skip_certificate_check(ctx.tokens, start, end, ctx.code_lines, ctx.hits);
    check_suppressed_error_action_param(
        ctx.tokens,
        ctx.match_close,
        start,
        end,
        ctx.code_lines,
        ctx.hits,
    );
    check_credential_ctors(
        ctx.tokens,
        ctx.match_close,
        start,
        end,
        ctx.code_lines,
        ctx.hits,
    );

    let Some(cmd_idx) = stage_command_idx(ctx.tokens, ctx.match_close, start, end) else {
        return;
    };
    let cmd = &ctx.tokens[cmd_idx];
    if is_iex_cmd(cmd) && !handled_as_download {
        check_invoke_expression(
            ctx.tokens,
            cmd_idx,
            end,
            preceded_by_pipe,
            ctx.code_lines,
            ctx.hits,
        );
    }
    check_execution_policy(ctx.tokens, cmd_idx, end, ctx.code_lines, ctx.hits);
    check_convert_to_secure_string(ctx.tokens, cmd_idx, end, ctx.code_lines, ctx.hits);
    check_curl_wget_insecure(ctx.tokens, cmd_idx, end, ctx.code_lines, ctx.hits);
    check_remove_item(
        ctx.tokens,
        ctx.match_close,
        cmd_idx,
        end,
        guarded,
        ctx.code_lines,
        ctx.hits,
    );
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

fn is_assignment_op(tok: &PsToken) -> bool {
    tok.kind == PsTokenKind::Operator
        && matches!(
            tok.text.as_str(),
            "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "??="
        )
}

fn skip_leading_type_casts(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    mut pos: usize,
    end: usize,
) -> Option<usize> {
    while pos < end && tokens[pos].is_op("[") {
        let close = match_close[pos].filter(|&c| c < end)?;
        pos = skip_newlines(tokens, close + 1, end);
    }
    Some(pos)
}

fn advance_member_or_index(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    pos: usize,
    end: usize,
) -> Option<usize> {
    if tokens[pos].is_op(".") && pos + 1 < end && tokens[pos + 1].kind == PsTokenKind::Word {
        return Some(pos + 2);
    }
    if tokens[pos].is_op("[") {
        return match_close[pos].filter(|&c| c < end).map(|c| c + 1);
    }
    None
}

fn skip_assignment_lhs(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    end: usize,
) -> usize {
    let Some(mut scan) = skip_leading_type_casts(tokens, match_close, start, end) else {
        return start;
    };
    if scan >= end || tokens[scan].kind != PsTokenKind::Variable {
        return start;
    }
    scan += 1;
    while scan < end {
        let Some(next) = advance_member_or_index(tokens, match_close, scan, end) else {
            break;
        };
        scan = next;
    }
    if scan < end && is_assignment_op(&tokens[scan]) {
        skip_newlines(tokens, scan + 1, end)
    } else {
        start
    }
}

fn stage_command_idx(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    end: usize,
) -> Option<usize> {
    let mut pos = skip_newlines(tokens, start, end);
    if pos >= end {
        return None;
    }
    if tokens[pos].is_word_ci("return") {
        pos = skip_newlines(tokens, pos + 1, end);
    }
    if pos < end {
        pos = skip_assignment_lhs(tokens, match_close, pos, end);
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

const PS_HOST_BINARIES: &[&str] = &["powershell", "powershell.exe", "pwsh", "pwsh.exe"];

const EXECUTION_POLICY_FLAGS: &[&str] = &["-executionpolicy", "-ep", "-ex", "-exec"];

fn is_bypass_policy_str(val: &str) -> bool {
    let trimmed = val.trim_matches(['\'', '"']);
    trimmed.eq_ignore_ascii_case("bypass") || trimmed.eq_ignore_ascii_case("unrestricted")
}

fn is_execution_policy_flag_str(flag: &str) -> bool {
    EXECUTION_POLICY_FLAGS
        .iter()
        .any(|known| flag.eq_ignore_ascii_case(known))
}

fn is_bypass_policy_value(tok: &PsToken) -> bool {
    is_bypass_policy_str(token_unquoted_text(tok))
}

fn string_has_execution_policy_bypass(text: &str) -> bool {
    let parts: Vec<&str> = text.split_whitespace().collect();
    parts.iter().enumerate().any(|(idx, &part)| {
        if let Some((flag, val)) = part.split_once(':') {
            return is_execution_policy_flag_str(flag) && is_bypass_policy_str(val);
        }
        is_execution_policy_flag_str(part)
            && parts
                .get(idx + 1)
                .copied()
                .is_some_and(is_bypass_policy_str)
    })
}

const START_PROCESS_SWITCH_FLAGS: &[&str] = &[
    "-nonewwindow",
    "-wait",
    "-passthru",
    "-loaduserprofile",
    "-usenewenvironment",
    "-whatif",
    "-confirm",
    "-verbose",
    "-debug",
];

fn is_ps_host_binary(text: &str) -> bool {
    let base = text.rsplit(['/', '\\']).next().unwrap_or(text);
    base.contains('$')
        || PS_HOST_BINARIES
            .iter()
            .any(|name| base.eq_ignore_ascii_case(name))
}

fn target_span_end(tokens: &[PsToken], start: usize, end: usize) -> usize {
    let mut cur = start + 1;
    while cur < end && tokens[cur - 1].is_adjacent(&tokens[cur]) {
        cur += 1;
    }
    cur
}

fn target_matches_ps_host(tokens: &[PsToken], start: usize, end: usize) -> bool {
    let first = &tokens[start];
    if first.is_op("(") || first.is_op("$(") {
        return true;
    }
    let span_end = target_span_end(tokens, start, end);
    if first.kind == PsTokenKind::Variable && span_end == start + 1 {
        return true;
    }
    let mut joined = String::new();
    for tok in &tokens[start..span_end] {
        joined.push_str(token_unquoted_text(tok));
    }
    is_ps_host_binary(&joined)
}

fn next_start_process_flag_idx(tokens: &[PsToken], idx: usize, end: usize) -> usize {
    let is_switch = START_PROCESS_SWITCH_FLAGS
        .iter()
        .any(|flag| tokens[idx].text.eq_ignore_ascii_case(flag));
    if is_switch {
        if tokens.get(idx + 1).is_some_and(|tok| tok.is_op(":")) {
            return (idx + 3).min(end);
        }
        return idx + 1;
    }
    param_value_idx_with_comma(tokens, idx, end, false)
        .map_or(idx + 1, |val| target_span_end(tokens, val, end))
}

fn start_process_targets_ps_host(tokens: &[PsToken], cmd_idx: usize, end: usize) -> bool {
    let mut idx = cmd_idx + 1;
    let mut first_positional: Option<usize> = None;
    while idx < end {
        let tok = &tokens[idx];
        if tok.kind == PsTokenKind::DashWord {
            let is_file_path =
                tok.text.eq_ignore_ascii_case("-filepath") || tok.text.eq_ignore_ascii_case("-fp");
            if is_file_path {
                return param_value_idx_with_comma(tokens, idx, end, false)
                    .is_some_and(|val_idx| target_matches_ps_host(tokens, val_idx, end));
            }
            idx = next_start_process_flag_idx(tokens, idx, end);
            continue;
        }
        let is_target_start = matches!(
            tok.kind,
            PsTokenKind::Word | PsTokenKind::String | PsTokenKind::Variable
        ) || tok.is_op("(")
            || tok.is_op("$(");
        if first_positional.is_none() && is_target_start {
            first_positional = Some(idx);
            idx = target_span_end(tokens, idx, end);
            continue;
        }
        idx += 1;
    }
    first_positional.is_some_and(|pos| target_matches_ps_host(tokens, pos, end))
}

fn is_ps_host_command(tokens: &[PsToken], cmd_idx: usize, end: usize) -> bool {
    let cmd = &tokens[cmd_idx];
    if cmd.is_word_ci("start-process") {
        return start_process_targets_ps_host(tokens, cmd_idx, end);
    }
    is_ps_host_binary(&cmd.text)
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
        if tokens[(cmd_idx + 1)..end]
            .iter()
            .any(is_bypass_policy_value)
        {
            emit_line(cmd.line, "execution-policy-bypass", code_lines, hits);
        }
        return;
    }
    if !is_ps_host_command(tokens, cmd_idx, end) {
        return;
    }
    let allow_quoted_flag = cmd.is_word_ci("start-process");
    for idx in (cmd_idx + 1)..end {
        let tok = &tokens[idx];
        if allow_quoted_flag
            && tok.kind == PsTokenKind::String
            && string_has_execution_policy_bypass(unquote_ps_string(&tok.text))
        {
            emit_line(cmd.line, "execution-policy-bypass", code_lines, hits);
            return;
        }
        let Some(flag_text) = extract_policy_flag_text(tok, allow_quoted_flag) else {
            continue;
        };
        if is_execution_policy_flag_str(flag_text)
            && param_value_idx_with_comma(tokens, idx, end, true)
                .is_some_and(|val_idx| is_bypass_policy_value(&tokens[val_idx]))
        {
            emit_line(cmd.line, "execution-policy-bypass", code_lines, hits);
            return;
        }
    }
}

fn extract_policy_flag_text(tok: &PsToken, allow_quoted_flag: bool) -> Option<&str> {
    if tok.kind == PsTokenKind::DashWord {
        Some(tok.text.as_str())
    } else if allow_quoted_flag && tok.kind == PsTokenKind::String {
        Some(unquote_ps_string(&tok.text))
    } else {
        None
    }
}

fn is_suppressed_error_value(tok: &PsToken) -> bool {
    let val = token_unquoted_text(tok);
    val.eq_ignore_ascii_case("silentlycontinue")
        || val.eq_ignore_ascii_case("ignore")
        || (tok.kind == PsTokenKind::Number && tok.text == "0")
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
    if val_idx < end && tokens[val_idx..end].iter().any(is_suppressed_error_value) {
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
        if let Some(close) = match_close[idx].filter(|&c| c < end) {
            idx = close + 1;
            continue;
        }
        inspect_error_action_token(
            tokens,
            idx,
            end,
            &mut suppressed_line,
            &mut has_error_variable,
        );
        idx += 1;
    }
    if let Some(line) = suppressed_line
        && !has_error_variable
    {
        emit_line(line, "suppressed-error-action", code_lines, hits);
    }
}

fn inspect_error_action_token(
    tokens: &[PsToken],
    idx: usize,
    end: usize,
    suppressed_line: &mut Option<u32>,
    has_error_variable: &mut bool,
) {
    let tok = &tokens[idx];
    if tok.kind != PsTokenKind::DashWord {
        return;
    }
    if tok.is_dash_ci("-errorvariable") || tok.is_dash_ci("-ev") {
        *has_error_variable = true;
    } else if (tok.is_dash_ci("-erroraction") || tok.is_dash_ci("-ea"))
        && param_value_idx_with_comma(tokens, idx, end, false)
            .is_some_and(|val_idx| is_suppressed_error_value(&tokens[val_idx]))
    {
        *suppressed_line = Some(tok.line);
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
    let Some(eq) = find_top_level_assignment(tokens, match_close, start, end) else {
        return;
    };
    if eq == start || tokens[eq - 1].kind != PsTokenKind::Word {
        return;
    }
    let rhs_start = skip_newlines(tokens, eq + 1, end);
    if rhs_start >= end {
        return;
    }
    let prop = &tokens[eq - 1];
    if is_insecure_tls_override(prop, tokens, match_close, rhs_start, end) {
        emit_line(prop.line, "insecure-tls", code_lines, hits);
    }
}

fn find_top_level_assignment(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    end: usize,
) -> Option<usize> {
    let mut idx = start;
    while idx < end {
        if tokens[idx].is_op("=") {
            return Some(idx);
        }
        idx = match_close[idx]
            .filter(|&c| c < end)
            .map_or(idx + 1, |c| c + 1);
    }
    None
}

fn is_insecure_tls_override(
    prop: &PsToken,
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    rhs_start: usize,
    end: usize,
) -> bool {
    if prop.is_word_ci("servercertificatevalidationcallback") {
        let Some(block_start) =
            skip_leading_type_casts(tokens, match_close, rhs_start, end).filter(|&i| i < end)
        else {
            return false;
        };
        return tokens[block_start].is_op("{")
            && match_close[block_start]
                .filter(|&close| close < end)
                .is_some_and(|close| block_returns_true(&tokens[block_start + 1..close]));
    }
    if prop.is_word_ci("checkcertificaterevocationlist") {
        return tokens[rhs_start].kind == PsTokenKind::Variable
            && tokens[rhs_start].text.eq_ignore_ascii_case("$false");
    }
    prop.is_word_ci("securityprotocol") && has_weak_security_protocol(&tokens[rhs_start..end])
}

fn has_weak_security_protocol(rhs: &[PsToken]) -> bool {
    rhs.iter().any(|tok| {
        token_unquoted_text(tok)
            .split([',', ' ', '\t'])
            .any(|part| {
                part.eq_ignore_ascii_case("ssl3")
                    || part.eq_ignore_ascii_case("tls")
                    || part.eq_ignore_ascii_case("tls11")
            })
    })
}

fn block_returns_true(slice: &[PsToken]) -> bool {
    let mut non_trivia = slice
        .iter()
        .filter(|t| !t.is_newline() && !t.is_op(";"))
        .peekable();
    skip_leading_param_block(&mut non_trivia);
    let rest: Vec<&PsToken> = non_trivia.collect();
    match rest.as_slice() {
        [only] => is_true_variable(only),
        [ret, val] => ret.is_word_ci("return") && is_true_variable(val),
        _ => false,
    }
}

fn is_true_variable(tok: &PsToken) -> bool {
    tok.kind == PsTokenKind::Variable && tok.text.eq_ignore_ascii_case("$true")
}

fn skip_leading_param_block<'a>(iter: &mut std::iter::Peekable<impl Iterator<Item = &'a PsToken>>) {
    if !iter.peek().is_some_and(|t| t.is_word_ci("param")) {
        return;
    }
    iter.next();
    if !iter.peek().is_some_and(|t| t.is_op("(")) {
        return;
    }
    let mut depth = 0usize;
    for tok in iter.by_ref() {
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
    let insecure = if is_curl {
        has_insecure_curl_flag(tokens, cmd_idx + 1, end)
    } else if is_wget {
        has_double_dash_word(tokens, cmd_idx + 1, end, "no-check-certificate")
    } else {
        false
    };
    if insecure {
        emit_line(tokens[cmd_idx].line, "insecure-tls", code_lines, hits);
    }
}

fn has_insecure_curl_flag(tokens: &[PsToken], start: usize, end: usize) -> bool {
    let mut skip_next = false;
    for idx in start..end {
        if skip_next {
            skip_next = false;
            continue;
        }
        if is_double_dash_word_at(tokens, idx, "insecure") {
            return true;
        }
        match classify_curl_token(tokens, idx) {
            CurlShortFlag::Insecure => return true,
            CurlShortFlag::TakesValue => skip_next = true,
            CurlShortFlag::Other => {}
        }
    }
    false
}

fn classify_curl_token(tokens: &[PsToken], idx: usize) -> CurlShortFlag {
    let tok = &tokens[idx];
    if tok.kind != PsTokenKind::DashWord || tokens.get(idx + 1).is_some_and(|n| n.is_op(":")) {
        return CurlShortFlag::Other;
    }
    tok.text
        .strip_prefix('-')
        .map_or(CurlShortFlag::Other, classify_curl_short_flag)
}

fn has_double_dash_word(tokens: &[PsToken], start: usize, end: usize, name: &str) -> bool {
    (start..end).any(|idx| is_double_dash_word_at(tokens, idx, name))
}

fn is_double_dash_word_at(tokens: &[PsToken], idx: usize, name: &str) -> bool {
    tokens[idx].is_op("--")
        && tokens
            .get(idx + 1)
            .is_some_and(|next| next.is_word_ci(name))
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
        if is_static_credential_ctor(tokens, match_close, idx, end) {
            emit_line(tokens[idx].line, "plaintext-credential", code_lines, hits);
        } else if tokens[idx].is_word_ci("new-object") {
            check_new_object_credential(tokens, match_close, idx, end, code_lines, hits);
        }
    }
}

fn is_static_credential_ctor(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    idx: usize,
    end: usize,
) -> bool {
    if !tokens[idx].is_op("[") {
        return false;
    }
    let Some(close_bracket) = match_close[idx].filter(|&c| c + 3 < end) else {
        return false;
    };
    if !is_credential_type_slice(&tokens[idx + 1..close_bracket])
        || !tokens[close_bracket + 1].is_op("::")
        || !tokens[close_bracket + 2].is_word_ci("new")
        || !tokens[close_bracket + 3].is_op("(")
    {
        return false;
    }
    match_close[close_bracket + 3]
        .filter(|&c| c < end)
        .is_some_and(|close_paren| {
            second_arg_is_string_literal(tokens, match_close, close_bracket + 4, close_paren)
        })
}

fn check_new_object_credential(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    cmd_idx: usize,
    end: usize,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let Some(after_type) = match_new_object_credential_type(tokens, cmd_idx + 1, end) else {
        return;
    };
    if has_new_object_plaintext_args(tokens, match_close, after_type, end) {
        emit_line(
            tokens[cmd_idx].line,
            "plaintext-credential",
            code_lines,
            hits,
        );
    }
}

fn match_new_object_credential_type(tokens: &[PsToken], start: usize, end: usize) -> Option<usize> {
    let mut pos = start;
    if pos < end && tokens[pos].is_dash_ci("-typename") {
        pos += 1;
    }
    let type_start = pos;
    while pos < end && is_type_name_token(&tokens[pos]) {
        pos += 1;
    }
    is_credential_type_slice(&tokens[type_start..pos]).then_some(pos)
}

fn is_type_name_token(tok: &PsToken) -> bool {
    matches!(tok.kind, PsTokenKind::Word | PsTokenKind::String) || tok.is_op(".")
}

fn is_new_object_cmd_terminator(tok: &PsToken) -> bool {
    tok.is_newline()
        || (tok.kind == PsTokenKind::Operator
            && matches!(tok.text.as_str(), ";" | "|" | "&&" | "||" | ")" | "}"))
        || tok.is_word_ci("new-object")
}

fn find_new_object_cmd_end(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    start: usize,
    end: usize,
) -> usize {
    let mut pos = start;
    while pos < end {
        if is_new_object_cmd_terminator(&tokens[pos]) {
            return pos;
        }
        pos = match_close[pos]
            .filter(|&c| c < end)
            .map_or(pos + 1, |c| c + 1);
    }
    end
}

fn has_new_object_plaintext_args(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    pos: usize,
    end: usize,
) -> bool {
    if pos < end
        && tokens[pos].is_op("(")
        && let Some(close_paren) = match_close[pos].filter(|&c| c < end)
    {
        return second_arg_is_string_literal(tokens, match_close, pos + 1, close_paren);
    }
    let cmd_end = find_new_object_cmd_end(tokens, match_close, pos, end);
    let mut arg_pos = pos;
    while arg_pos < cmd_end {
        if tokens[arg_pos].is_dash_ci("-argumentlist") {
            let value_start = if arg_pos + 1 < cmd_end && tokens[arg_pos + 1].is_op(":") {
                arg_pos + 2
            } else {
                arg_pos + 1
            };
            return second_arg_is_string_literal(tokens, match_close, value_start, cmd_end);
        }
        if let Some(close) = match_close[arg_pos].filter(|&c| c < cmd_end) {
            arg_pos = close + 1;
            continue;
        }
        arg_pos += 1;
    }
    false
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

struct RemoveItemArgs<'a> {
    has_recurse: bool,
    has_force: bool,
    expect_value: bool,
    expect_path: bool,
    path_tokens: Vec<&'a PsToken>,
}

impl<'a> RemoveItemArgs<'a> {
    fn parse(
        tokens: &'a [PsToken],
        match_close: &[Option<usize>],
        start: usize,
        end: usize,
    ) -> Self {
        let mut state = Self {
            has_recurse: false,
            has_force: false,
            expect_value: false,
            expect_path: false,
            path_tokens: Vec::new(),
        };
        let mut idx = start;
        while idx < end {
            if let Some(close) = match_close[idx].filter(|&c| c < end) {
                idx = close + 1;
                continue;
            }
            idx = state.step(tokens, idx, end);
        }
        state
    }

    fn step(&mut self, tokens: &'a [PsToken], idx: usize, end: usize) -> usize {
        let tok = &tokens[idx];
        if tok.is_newline() {
            return idx + 1;
        }
        if tok.kind == PsTokenKind::DashWord {
            return self.consume_dash_word(tokens, idx, end);
        }
        self.consume_positional(tok);
        idx + 1
    }

    fn consume_dash_word(&mut self, tokens: &'a [PsToken], idx: usize, end: usize) -> usize {
        self.apply_dash_flag(tokens, idx, end);
        if idx + 2 < end && tokens[idx + 1].is_op(":") {
            if self.expect_path {
                self.path_tokens.push(&tokens[idx + 2]);
            }
            self.expect_path = false;
            self.expect_value = false;
            return idx + 3;
        }
        idx + 1
    }

    fn apply_dash_flag(&mut self, tokens: &'a [PsToken], idx: usize, end: usize) {
        let tok = &tokens[idx];
        self.expect_value = false;
        self.expect_path = false;
        if tok.is_dash_ci("-recurse") {
            self.has_recurse |= !is_explicit_false_switch(tokens, idx, end);
        } else if tok.is_dash_ci("-force") {
            self.has_force |= !is_explicit_false_switch(tokens, idx, end);
        } else if tok.is_dash_ci("-path") || tok.is_dash_ci("-literalpath") {
            self.expect_path = true;
        } else if !is_switch_without_value(tok) {
            self.expect_value = true;
        }
    }

    fn consume_positional(&mut self, tok: &'a PsToken) {
        if self.expect_path {
            self.path_tokens.push(tok);
            self.expect_path = false;
        } else if self.expect_value {
            self.expect_value = false;
        } else if matches!(
            tok.kind,
            PsTokenKind::Variable | PsTokenKind::String | PsTokenKind::Word
        ) {
            self.path_tokens.push(tok);
        }
    }
}

fn check_remove_item(
    tokens: &[PsToken],
    match_close: &[Option<usize>],
    cmd_idx: usize,
    end: usize,
    guarded: &GuardSet,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let cmd = &tokens[cmd_idx];
    if !REMOVE_ITEM_COMMANDS.iter().any(|name| cmd.is_word_ci(name)) {
        return;
    }
    let parsed = RemoveItemArgs::parse(tokens, match_close, cmd_idx + 1, end);
    if parsed.has_recurse
        && parsed.has_force
        && parsed
            .path_tokens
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

fn is_unguarded_remove_target(tok: &PsToken, guarded: &GuardSet) -> bool {
    match tok.kind {
        PsTokenKind::Variable => {
            let name = normalize_var_name(&tok.text);
            !guarded.contains(&name)
        }
        PsTokenKind::String if tok.has_interpolation => {
            let inner = unquote_ps_string(&tok.text);
            let trimmed = inner.trim_start_matches(['/', '\\']);
            let Some((var_name, rest)) = extract_leading_interpolated_var(trimmed, &tok.sub_tokens)
            else {
                return false;
            };
            if ANCHORED_PATH_VARS.contains(&var_name.as_str()) && has_literal_subpath(rest) {
                return false;
            }
            !guarded.contains(&var_name)
        }
        _ => false,
    }
}

fn extract_leading_interpolated_var<'a>(
    trimmed: &'a str,
    sub_tokens: &[Vec<PsToken>],
) -> Option<(String, &'a str)> {
    let after_dollar = trimmed.strip_prefix('$')?;
    if let Some(after_brace) = after_dollar.strip_prefix('{') {
        return extract_braced_var_prefix(after_brace);
    }
    if let Some(after_paren) = after_dollar.strip_prefix('(') {
        return extract_subexpr_var_prefix(after_paren, sub_tokens);
    }
    let var_len = after_dollar
        .bytes()
        .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b':'))
        .count();
    (var_len > 0).then(|| {
        (
            normalize_var_name(&after_dollar[..var_len]),
            &after_dollar[var_len..],
        )
    })
}

fn extract_braced_var_prefix(after_brace: &str) -> Option<(String, &str)> {
    let close = after_brace.find('}')?;
    let name = normalize_var_name(&after_brace[..close]);
    (!name.is_empty()).then_some((name, &after_brace[close + 1..]))
}

fn extract_subexpr_var_prefix<'a>(
    after_paren: &'a str,
    sub_tokens: &[Vec<PsToken>],
) -> Option<(String, &'a str)> {
    let close = after_paren.find(')')?;
    let inner = after_paren[..close].trim();
    let rest = &after_paren[close + 1..];
    if inner == "..." {
        let var_tok = single_var_in_subexpr(sub_tokens.first()?)?;
        return Some((normalize_var_name(&var_tok.text), rest));
    }
    let name = parse_simple_var_ref(inner)?;
    Some((normalize_var_name(name), rest))
}

fn single_var_in_subexpr(tokens: &[PsToken]) -> Option<&PsToken> {
    let mut non_trivia = tokens
        .iter()
        .filter(|tok| !tok.is_newline() && !tok.is_op(";"));
    let first = non_trivia.next()?;
    if first.kind == PsTokenKind::Variable && non_trivia.next().is_none() {
        Some(first)
    } else {
        None
    }
}

fn parse_simple_var_ref(text: &str) -> Option<&str> {
    let after_dollar = text.strip_prefix('$')?;
    if let Some(braced) = after_dollar
        .strip_prefix('{')
        .and_then(|s| s.strip_suffix('}'))
    {
        return (!braced.is_empty() && !braced.contains('}')).then_some(braced);
    }
    (!after_dollar.is_empty()
        && after_dollar
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b':')))
    .then_some(after_dollar)
}

fn has_literal_subpath(rest: &str) -> bool {
    let Some(after_sep) = rest.strip_prefix('/').or_else(|| rest.strip_prefix('\\')) else {
        return false;
    };
    !after_sep.is_empty() && !after_sep.starts_with('*') && !after_sep.starts_with('$')
}

fn param_value_idx_with_comma(
    tokens: &[PsToken],
    flag_idx: usize,
    end: usize,
    allow_comma: bool,
) -> Option<usize> {
    let next = flag_idx + 1;
    if next >= end {
        return None;
    }
    let is_sep = tokens[next].is_op(":") || (allow_comma && tokens[next].is_op(","));
    if is_sep {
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
    let (cond_open, cond_close) = expect_delim_block(tokens, match_close, if_idx + 1, end, "(")?;
    let (body_open, body_close) =
        expect_delim_block(tokens, match_close, cond_close + 1, end, "{")?;
    Some((cond_open, cond_close, body_open, body_close))
}

fn collect_condition_guards(tokens: &[PsToken], start: usize, end: usize, guarded: &mut GuardSet) {
    let slice = &tokens[start..end];
    if condition_is_falsy_guard(slice) {
        return;
    }
    insert_guardable_vars(slice, guarded);
}

fn condition_is_falsy_guard(slice: &[PsToken]) -> bool {
    let starts_negated = slice
        .first()
        .is_some_and(|tok| tok.is_dash_ci("-not") || tok.is_op("!"));
    if !starts_negated
        && (condition_checks_null_or_empty_eq(slice)
            || condition_checks_zero_length_or_count(slice))
    {
        return true;
    }
    !condition_is_truthy_guard(slice)
}

fn condition_checks_null_or_empty_eq(slice: &[PsToken]) -> bool {
    slice.windows(3).any(|win| {
        (win[1].is_dash_ci("-eq") || win[1].is_dash_ci("-ieq"))
            && (is_null_or_empty_literal(&win[0]) || is_null_or_empty_literal(&win[2]))
    })
}

fn condition_checks_zero_length_or_count(slice: &[PsToken]) -> bool {
    const RHS_EQ_OR_LE: &[&str] = &["-eq", "-ieq", "-ceq", "-le", "-ile", "-cle"];
    const RHS_LT: &[&str] = &["-lt", "-ilt", "-clt"];
    const LHS_EQ_OR_GE: &[&str] = &["-eq", "-ieq", "-ceq", "-ge", "-ige", "-cge"];
    const LHS_GT: &[&str] = &["-gt", "-igt", "-cgt"];

    slice.iter().enumerate().any(|(idx, tok)| {
        (matches_zero_or_sub_one_op(tok, slice.get(idx + 1), RHS_EQ_OR_LE, RHS_LT)
            && left_ends_with_length_or_count(slice, idx))
            || (matches_zero_or_sub_one_op(
                tok,
                idx.checked_sub(1).and_then(|i| slice.get(i)),
                LHS_EQ_OR_GE,
                LHS_GT,
            ) && right_has_length_or_count(slice, idx + 1))
    })
}

fn left_ends_with_length_or_count(slice: &[PsToken], op_idx: usize) -> bool {
    let mut pos = op_idx;
    while pos > 0 && slice[pos - 1].is_op(")") {
        pos -= 1;
    }
    pos > 0 && is_length_or_count_word(&slice[pos - 1])
}

fn right_has_length_or_count(slice: &[PsToken], pos: usize) -> bool {
    for tok in &slice[pos..] {
        if is_length_or_count_word(tok) {
            return true;
        }
        if !is_member_chain_token(tok) {
            return false;
        }
    }
    false
}

fn is_member_chain_token(tok: &PsToken) -> bool {
    matches!(
        tok.kind,
        PsTokenKind::Variable | PsTokenKind::Word | PsTokenKind::String
    ) || matches!(tok.text.as_str(), "(" | ")" | "." | "::" | "?.")
}

fn is_length_or_count_word(tok: &PsToken) -> bool {
    tok.is_word_ci("length") || tok.is_word_ci("count")
}

fn matches_zero_or_sub_one_op(
    op: &PsToken,
    num: Option<&PsToken>,
    eq_or_bound_ops: &[&str],
    strict_ops: &[&str],
) -> bool {
    let Some(num) = num.filter(|tok| tok.kind == PsTokenKind::Number) else {
        return false;
    };
    (num.text == "0" && eq_or_bound_ops.iter().any(|kw| op.is_dash_ci(kw)))
        || (num.text == "1" && strict_ops.iter().any(|kw| op.is_dash_ci(kw)))
}

fn is_null_or_empty_literal(tok: &PsToken) -> bool {
    tok.text.eq_ignore_ascii_case("$null")
        || (tok.kind == PsTokenKind::String && unquote_ps_string(&tok.text).is_empty())
}

fn condition_is_truthy_guard(slice: &[PsToken]) -> bool {
    let has_null_helper = slice
        .iter()
        .any(|tok| tok.is_word_ci("isnullorwhitespace") || tok.is_word_ci("isnullorempty"));
    let starts_negated = slice
        .first()
        .is_some_and(|tok| tok.is_dash_ci("-not") || tok.is_op("!"));
    has_null_helper == starts_negated
}

fn collect_early_exit_guards(tokens: &[PsToken], start: usize, end: usize, guarded: &mut GuardSet) {
    let slice = &tokens[start..end];
    if condition_is_falsy_guard(slice) {
        insert_guardable_vars(slice, guarded);
    }
}

fn insert_guardable_vars(slice: &[PsToken], guarded: &mut GuardSet) {
    for tok in slice {
        if is_guardable_variable(tok) {
            guarded.insert(normalize_var_name(&tok.text));
        }
    }
}

fn is_guardable_variable(tok: &PsToken) -> bool {
    tok.kind == PsTokenKind::Variable
        && !tok.text.eq_ignore_ascii_case("$null")
        && !tok.text.eq_ignore_ascii_case("$true")
        && !tok.text.eq_ignore_ascii_case("$false")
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
    guarded: &mut GuardSet,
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
    guarded: &mut GuardSet,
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
    slice.iter().enumerate().any(|(idx, tok)| {
        tok.is_word_ci("validatenotnullorempty")
            || tok.is_word_ci("validatenotnull")
            || tok.is_word_ci("validatescript")
            || (tok.is_word_ci("mandatory") && !is_mandatory_false(slice, idx))
    })
}

fn is_mandatory_false(slice: &[PsToken], idx: usize) -> bool {
    let mut pos = skip_newlines(slice, idx + 1, slice.len());
    if !slice.get(pos).is_some_and(|tok| tok.is_op("=")) {
        return false;
    }
    pos = skip_newlines(slice, pos + 1, slice.len());
    slice.get(pos).is_some_and(|tok| {
        (tok.kind == PsTokenKind::Variable && tok.text.eq_ignore_ascii_case("$false"))
            || (tok.kind == PsTokenKind::Number && tok.text == "0")
    })
}

fn is_callable_decl_start(tok: &PsToken) -> bool {
    tok.is_word_ci("function")
        || tok.is_word_ci("filter")
        || tok.is_word_ci("workflow")
        || tok.is_word_ci("configuration")
        || tok.is_word_ci("class")
}
