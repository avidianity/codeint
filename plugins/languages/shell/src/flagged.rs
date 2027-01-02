use std::collections::BTreeSet;

use codeint_model::language::FlaggedLine;
use codeint_model::scan::{finalize_flagged, flag_range};

use crate::commands::{ParsedCommands, SimpleCommand, parse_commands};
use crate::lexer::{BlockRole, ShellToken, ShellTokenKind, is_case_terminator_op};

pub const SHELL_FLAGGED_RULES: &[&str] = &[
    "useless-cat",
    "legacy-backticks",
    "redundant-exit-status-check",
    "else-after-return",
];

pub fn flagged_line_rules() -> impl Iterator<Item = &'static str> {
    SHELL_FLAGGED_RULES.iter().copied()
}

pub(crate) fn evaluate(
    tokens: &[ShellToken],
    parsed: &ParsedCommands<'_>,
    code_lines: &BTreeSet<u32>,
) -> Vec<FlaggedLine> {
    let mut out = BTreeSet::new();
    evaluate_stream(tokens, parsed, code_lines, &mut out);
    finalize_flagged(out)
}

fn evaluate_stream(
    tokens: &[ShellToken],
    parsed: &ParsedCommands<'_>,
    code_lines: &BTreeSet<u32>,
    out: &mut BTreeSet<(u32, &'static str)>,
) {
    check_backticks(tokens, code_lines, out);
    check_commands(tokens, parsed, code_lines, out);
    check_else_after_return(tokens, code_lines, out);
    for tok in tokens {
        for sub in &tok.sub_tokens {
            let sub_parsed = parse_commands(sub);
            evaluate_stream(sub, &sub_parsed, code_lines, out);
        }
    }
}

fn check_backticks(
    tokens: &[ShellToken],
    code_lines: &BTreeSet<u32>,
    out: &mut BTreeSet<(u32, &'static str)>,
) {
    for tok in tokens {
        if tok.has_backtick {
            for &line in &tok.backtick_lines {
                if code_lines.contains(&line) {
                    out.insert((line, "legacy-backticks"));
                }
            }
        }
    }
}

fn check_commands(
    tokens: &[ShellToken],
    parsed: &ParsedCommands<'_>,
    code_lines: &BTreeSet<u32>,
    out: &mut BTreeSet<(u32, &'static str)>,
) {
    for cmd in &parsed.commands {
        check_useless_cat(tokens, cmd, code_lines, out);
        check_redundant_exit_status(tokens, cmd, code_lines, out);
    }
    check_double_bracket_exit_status(tokens, &parsed.double_bracket_indices, code_lines, out);
}

fn check_useless_cat(
    tokens: &[ShellToken],
    cmd: &SimpleCommand<'_>,
    code_lines: &BTreeSet<u32>,
    out: &mut BTreeSet<(u32, &'static str)>,
) {
    let Some(cmd_idx) = cmd.cmd_idx else {
        return;
    };
    let cmd_tok = &tokens[cmd_idx];
    if !cmd_tok.is_word("cat")
        || cmd.preceded_by_pipe
        || cmd.has_redirection
        || cmd.arg_indices.len() != 1
        || !matches!(cmd.followed_by_op, Some("|" | "|&"))
    {
        return;
    }
    let arg = &tokens[cmd.arg_indices[0]];
    if is_single_file_cat_arg(arg) {
        flag_range(cmd_tok.line, arg.end_line, "useless-cat", code_lines, out);
    }
}

fn is_single_file_cat_arg(arg: &ShellToken) -> bool {
    if arg.text == "-" || arg.text.starts_with('-') {
        return false;
    }
    if ["$@", "$*", "${@", "${*", "[@]", "[*]"]
        .iter()
        .any(|expansion| arg.text.contains(expansion))
    {
        return false;
    }
    if !arg.has_quotes && arg.text.bytes().any(|b| matches!(b, b'*' | b'?' | b'[')) {
        return false;
    }
    true
}

fn check_redundant_exit_status(
    tokens: &[ShellToken],
    cmd: &SimpleCommand<'_>,
    code_lines: &BTreeSet<u32>,
    out: &mut BTreeSet<(u32, &'static str)>,
) {
    let Some(cmd_idx) = cmd.cmd_idx else {
        return;
    };
    let cmd_tok = &tokens[cmd_idx];
    if !(cmd_tok.is_word("[") || cmd_tok.is_word("test")) {
        return;
    }
    let args: Vec<&ShellToken> = cmd.arg_indices.iter().map(|&i| &tokens[i]).collect();
    if contains_redundant_status_triple(&args) && code_lines.contains(&cmd_tok.line) {
        out.insert((cmd_tok.line, "redundant-exit-status-check"));
    }
}

fn check_double_bracket_exit_status(
    tokens: &[ShellToken],
    indices: &[usize],
    code_lines: &BTreeSet<u32>,
    out: &mut BTreeSet<(u32, &'static str)>,
) {
    let mut start = 0usize;
    while start < indices.len() {
        let open_tok = &tokens[indices[start]];
        if !open_tok.is_word("[[") {
            start += 1;
            continue;
        }
        let mut end = start + 1;
        while end < indices.len() && !tokens[indices[end]].is_word("]]") {
            end += 1;
        }
        let inner: Vec<&ShellToken> = indices[start + 1..end]
            .iter()
            .map(|&i| &tokens[i])
            .collect();
        if contains_redundant_status_triple(&inner) && code_lines.contains(&open_tok.line) {
            out.insert((open_tok.line, "redundant-exit-status-check"));
        }
        start = end + 1;
    }
}

fn contains_redundant_status_triple(args: &[&ShellToken]) -> bool {
    args.windows(3).any(|win| {
        is_exit_status_cmp(&win[1].text)
            && ((is_exit_status_token(&win[0].text) && is_zero_literal(&win[2].text))
                || (is_zero_literal(&win[0].text) && is_exit_status_token(&win[2].text)))
    })
}

fn is_exit_status_token(text: &str) -> bool {
    matches!(text, "$?" | "\"$?\"" | "${?}" | "\"${?}\"")
}

fn is_zero_literal(text: &str) -> bool {
    matches!(text, "0" | "\"0\"" | "'0'")
}

fn is_exit_status_cmp(text: &str) -> bool {
    matches!(text, "-eq" | "-ne" | "=" | "==" | "!=")
}

struct IfFrame {
    last_then_start: Option<usize>,
    else_idx: Option<usize>,
}

fn check_else_after_return(
    tokens: &[ShellToken],
    code_lines: &BTreeSet<u32>,
    out: &mut BTreeSet<(u32, &'static str)>,
) {
    let mut stack: Vec<IfFrame> = Vec::new();
    let mut at_cmd_pos = true;
    for (idx, tok) in tokens.iter().enumerate() {
        if at_cmd_pos && !tok.has_quotes {
            step_if_frame(tokens, idx, &tok.text, &mut stack, code_lines, out);
        }
        at_cmd_pos = tok.next_is_cmd_pos;
    }
}

fn step_if_frame(
    tokens: &[ShellToken],
    idx: usize,
    word: &str,
    stack: &mut Vec<IfFrame>,
    code_lines: &BTreeSet<u32>,
    out: &mut BTreeSet<(u32, &'static str)>,
) {
    match word {
        "if" => stack.push(IfFrame {
            last_then_start: None,
            else_idx: None,
        }),
        "then" => set_last_then(stack, Some(idx + 1)),
        "elif" => set_last_then(stack, None),
        "else" => mark_else_after_return(tokens, idx, stack),
        "fi" => close_if_frame(tokens, idx, stack, code_lines, out),
        _ => {}
    }
}

fn set_last_then(stack: &mut [IfFrame], value: Option<usize>) {
    if let Some(frame) = stack.last_mut() {
        frame.last_then_start = value;
    }
}

fn mark_else_after_return(tokens: &[ShellToken], idx: usize, stack: &mut [IfFrame]) {
    if let Some(frame) = stack.last_mut()
        && let Some(then_start) = frame.last_then_start
        && ends_with_unconditional_exit(&tokens[then_start..idx])
    {
        frame.else_idx = Some(idx);
    }
}

fn close_if_frame(
    tokens: &[ShellToken],
    idx: usize,
    stack: &mut Vec<IfFrame>,
    code_lines: &BTreeSet<u32>,
    out: &mut BTreeSet<(u32, &'static str)>,
) {
    if let Some(frame) = stack.pop()
        && let Some(else_idx) = frame.else_idx
        && !else_depends_on_exit_status(tokens, else_idx, idx)
    {
        flag_range(
            tokens[else_idx].line,
            tokens[idx].line,
            "else-after-return",
            code_lines,
            out,
        );
    }
}

fn else_depends_on_exit_status(tokens: &[ShellToken], else_idx: usize, fi_idx: usize) -> bool {
    let else_body = &tokens[else_idx + 1..fi_idx];
    slice_reads_exit_status(else_body)
        || starts_with_bare_exit_or_return(else_body)
        || after_fi_depends_on_exit_status(&tokens[fi_idx + 1..])
}

fn slice_reads_exit_status(slice: &[ShellToken]) -> bool {
    slice.iter().any(token_reads_exit_status)
}

fn token_reads_exit_status(tok: &ShellToken) -> bool {
    if tok.is_fully_single_quoted {
        return false;
    }
    text_reads_exit_status(&tok.text)
        || tok.sub_tokens.iter().flatten().any(token_reads_exit_status)
}

fn text_reads_exit_status(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut i = 0;
    let mut in_single = false;
    let mut in_double = false;
    while i < bytes.len() {
        let b = bytes[i];
        if !in_single && b == b'\\' {
            i += 2;
            continue;
        }
        if !in_single && b == b'$' && is_exit_status_expansion(&text[i + 1..]) {
            return true;
        }
        update_quote_state(b, &mut in_single, &mut in_double);
        i += 1;
    }
    false
}

fn update_quote_state(b: u8, in_single: &mut bool, in_double: &mut bool) {
    if *in_single {
        *in_single = b != b'\'';
    } else if b == b'\'' && !*in_double {
        *in_single = true;
    } else if b == b'"' {
        *in_double = !*in_double;
    }
}

fn is_exit_status_expansion(rest: &str) -> bool {
    rest.starts_with('?') || rest.starts_with("{?") || rest.starts_with("{#?")
}

fn starts_with_bare_exit_or_return(slice: &[ShellToken]) -> bool {
    let Some(pos) = slice.iter().position(|tok| !tok.is_newline()) else {
        return false;
    };
    let first = &slice[pos];
    if !(first.is_word("return") || first.is_word("exit")) {
        return false;
    }
    match slice.get(pos + 1) {
        None => true,
        Some(next) => {
            next.is_newline()
                || (next.kind == ShellTokenKind::Operator
                    && matches!(next.text.as_str(), ";" | "&" | "&&" | "||" | "|" | "|&"))
        }
    }
}

fn after_fi_depends_on_exit_status(after: &[ShellToken]) -> bool {
    if let Some(first) = after.first()
        && first.kind == ShellTokenKind::Operator
        && matches!(first.text.as_str(), "|" | "|&" | "&&" | "||")
    {
        return true;
    }
    let Some(start) = after.iter().position(|tok| !is_stmt_separator(tok)) else {
        return false;
    };
    for tok in &after[start..] {
        if is_stmt_separator(tok) || is_block_closer(tok) {
            break;
        }
        if token_reads_exit_status(tok) {
            return true;
        }
    }
    false
}

fn is_stmt_separator(tok: &ShellToken) -> bool {
    tok.is_newline()
        || (tok.kind == ShellTokenKind::Operator && matches!(tok.text.as_str(), ";" | "&"))
}

fn is_block_closer(tok: &ShellToken) -> bool {
    matches!(
        tok.block,
        Some(BlockRole::CloseBrace | BlockRole::CloseCase)
    ) || (tok.kind == ShellTokenKind::Word
        && !tok.has_quotes
        && matches!(tok.text.as_str(), "fi" | "done" | "elif" | "else"))
        || (tok.kind == ShellTokenKind::Operator
            && (tok.text == ")" || is_case_terminator_op(&tok.text)))
}

struct ExitScan {
    depth: usize,
    last_stmt_start: Option<usize>,
    last_stmt_conditional: bool,
    after_list_op: bool,
    at_cmd_pos: bool,
}

impl ExitScan {
    fn new() -> Self {
        Self {
            depth: 0,
            last_stmt_start: None,
            last_stmt_conditional: false,
            after_list_op: false,
            at_cmd_pos: true,
        }
    }

    fn step(&mut self, idx: usize, tok: &ShellToken) {
        if self.depth == 0 && tok.is_newline() {
            self.at_cmd_pos = true;
            self.after_list_op = false;
            return;
        }
        if self.depth == 0 && tok.kind == ShellTokenKind::Operator {
            self.step_operator(tok);
            return;
        }
        self.step_word(idx, tok);
    }

    fn step_operator(&mut self, tok: &ShellToken) {
        if matches!(tok.text.as_str(), "&&" | "||" | "|" | "|&") {
            self.last_stmt_conditional = true;
            self.after_list_op = true;
        } else if matches!(tok.text.as_str(), ";" | "&") {
            self.after_list_op = false;
        }
        self.at_cmd_pos = tok.next_is_cmd_pos;
    }

    fn step_word(&mut self, idx: usize, tok: &ShellToken) {
        let prev_depth = self.depth;
        update_block_depth(tok, self.at_cmd_pos, &mut self.depth);
        if self.at_cmd_pos && !tok.has_quotes && prev_depth == 0 {
            self.last_stmt_start = Some(idx);
            self.last_stmt_conditional = self.after_list_op;
        }
        self.at_cmd_pos = tok.next_is_cmd_pos;
    }
}

fn ends_with_unconditional_exit(slice: &[ShellToken]) -> bool {
    let mut scan = ExitScan::new();
    for (idx, tok) in slice.iter().enumerate() {
        scan.step(idx, tok);
    }
    !scan.last_stmt_conditional
        && scan
            .last_stmt_start
            .is_some_and(|i| slice[i].is_word("return") || slice[i].is_word("exit"))
}

fn update_block_depth(tok: &ShellToken, at_cmd_pos: bool, depth: &mut usize) {
    match tok.block {
        Some(BlockRole::OpenBrace | BlockRole::OpenCase) => *depth += 1,
        Some(BlockRole::CloseBrace | BlockRole::CloseCase) => *depth = depth.saturating_sub(1),
        Some(BlockRole::OpenCaseBrace) => {}
        None if at_cmd_pos && !tok.has_quotes => match tok.text.as_str() {
            "if" | "for" | "while" | "until" | "select" => *depth += 1,
            "fi" | "done" => *depth = depth.saturating_sub(1),
            _ => {}
        },
        None => {}
    }
}
