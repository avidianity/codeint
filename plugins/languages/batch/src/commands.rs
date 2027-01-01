#[cfg(test)]
mod tests;

use crate::lexer::{BatchToken, BatchTokenKind};

pub(crate) struct BatchCommand<'a> {
    pub(crate) cmd_idx: usize,
    pub(crate) arg_indices: Vec<usize>,
    pub(crate) preceded_by_op: Option<&'a str>,
    pub(crate) followed_by_op: Option<&'a str>,
    pub(crate) inline_conditional: bool,
    pub(crate) paren_depth: usize,
    pub(crate) start_token_idx: usize,
    pub(crate) end_token_idx: usize,
}

pub(crate) struct ParsedCommands<'a> {
    pub(crate) commands: Vec<BatchCommand<'a>>,
    pub(crate) pipelines: Vec<Vec<usize>>,
}

pub(crate) fn parse_commands(tokens: &[BatchToken]) -> ParsedCommands<'_> {
    let mut commands: Vec<BatchCommand<'_>> = Vec::new();
    let mut pipelines: Vec<Vec<usize>> = Vec::new();
    let mut active_pipe: Vec<usize> = Vec::new();
    let mut prev_op: Option<&str> = None;
    let mut idx = 0usize;

    while idx < tokens.len() {
        let tok = &tokens[idx];
        if tok.is_newline() {
            flush_pipeline(&mut active_pipe, &mut pipelines);
            prev_op = None;
            idx += 1;
            continue;
        }
        if tok.kind == BatchTokenKind::Label {
            flush_pipeline(&mut active_pipe, &mut pipelines);
            prev_op = None;
            idx += 1;
            continue;
        }
        if tok.kind == BatchTokenKind::Operator {
            if tok.text != "|" {
                flush_pipeline(&mut active_pipe, &mut pipelines);
            }
            prev_op = Some(tok.text.as_str());
            idx += 1;
            continue;
        }
        if tok.kind == BatchTokenKind::Redirect {
            idx += redirect_consume_count(tokens, idx);
            continue;
        }

        if tok.cmd_start && tok.is_keyword("else") {
            flush_pipeline(&mut active_pipe, &mut pipelines);
            prev_op = None;
            idx += 1;
            continue;
        }

        if tok.cmd_start && (tok.is_keyword("if") || tok.is_keyword("for")) {
            flush_pipeline(&mut active_pipe, &mut pipelines);
            prev_op = None;
            let body_start = if tok.is_keyword("if") {
                skip_if_header(tokens, idx)
            } else {
                skip_for_header(tokens, idx)
            };
            if body_start < tokens.len()
                && !tokens[body_start].is_op("(")
                && let Some((cmd, next_idx)) =
                    collect_simple_command(tokens, body_start, None, true)
            {
                let cmd_id = commands.len();
                let next_op = cmd.followed_by_op;
                commands.push(cmd);
                if next_op == Some("|") {
                    active_pipe.push(cmd_id);
                }
                prev_op = next_op;
                idx = next_idx;
                continue;
            }
            idx = body_start;
            continue;
        }

        if let Some((cmd, next_idx)) = collect_simple_command(tokens, idx, prev_op, false) {
            let cmd_id = commands.len();
            let preceded_pipe = cmd.preceded_by_op == Some("|");
            let followed_pipe = cmd.followed_by_op == Some("|");
            prev_op = cmd.followed_by_op;
            commands.push(cmd);
            if preceded_pipe || followed_pipe {
                active_pipe.push(cmd_id);
            }
            if !followed_pipe {
                flush_pipeline(&mut active_pipe, &mut pipelines);
            }
            idx = next_idx;
        } else {
            idx += 1;
        }
    }
    flush_pipeline(&mut active_pipe, &mut pipelines);
    ParsedCommands {
        commands,
        pipelines,
    }
}

fn flush_pipeline(active: &mut Vec<usize>, pipelines: &mut Vec<Vec<usize>>) {
    if active.len() >= 2 {
        pipelines.push(std::mem::take(active));
    } else {
        active.clear();
    }
}

fn collect_simple_command<'a>(
    tokens: &'a [BatchToken],
    start: usize,
    preceded_by_op: Option<&'a str>,
    inline_conditional: bool,
) -> Option<(BatchCommand<'a>, usize)> {
    let first = tokens.get(start)?;
    if first.kind != BatchTokenKind::Word {
        return None;
    }
    let paren_depth = first.paren_depth;
    let mut arg_indices = Vec::new();
    let mut idx = start + 1;
    let mut end_idx = start;
    let mut followed_by_op = None;

    while idx < tokens.len() {
        let tok = &tokens[idx];
        if tok.is_newline() || tok.kind == BatchTokenKind::Label {
            break;
        }
        if tok.kind == BatchTokenKind::Operator {
            followed_by_op = Some(tok.text.as_str());
            if matches!(tok.text.as_str(), "&" | "&&" | "||" | "|") {
                idx += 1;
            }
            break;
        }
        if tok.kind == BatchTokenKind::Redirect {
            let step = redirect_consume_count(tokens, idx);
            end_idx = idx + step - 1;
            idx += step;
            continue;
        }
        arg_indices.push(idx);
        end_idx = idx;
        idx += 1;
    }

    Some((
        BatchCommand {
            cmd_idx: start,
            arg_indices,
            preceded_by_op,
            followed_by_op,
            inline_conditional,
            paren_depth,
            start_token_idx: start,
            end_token_idx: end_idx,
        },
        idx,
    ))
}

fn redirect_consume_count(tokens: &[BatchToken], idx: usize) -> usize {
    let text = tokens[idx].text.as_str();
    if text.contains('&') {
        return 1;
    }
    if tokens
        .get(idx + 1)
        .is_some_and(|next| next.kind == BatchTokenKind::Word)
    {
        2
    } else {
        1
    }
}

pub(crate) fn advance_if_prefix(tokens: &[BatchToken], if_idx: usize) -> usize {
    let mut cursor = if_idx + 1;
    while tokens.get(cursor).is_some_and(|t| t.is_keyword("/i")) {
        cursor += 1;
    }
    if tokens.get(cursor).is_some_and(|t| t.is_keyword("not")) {
        cursor += 1;
    }
    cursor
}

pub(crate) fn skip_if_header(tokens: &[BatchToken], if_idx: usize) -> usize {
    let mut idx = advance_if_prefix(tokens, if_idx);
    if idx >= tokens.len() || tokens[idx].is_newline() {
        return idx;
    }
    let pred = &tokens[idx];
    if pred.is_keyword("exist")
        || pred.is_keyword("defined")
        || pred.is_keyword("errorlevel")
        || pred.is_keyword("cmdextversion")
    {
        return (idx + 2).min(tokens.len());
    }
    idx += 1;
    if idx < tokens.len()
        && (tokens[idx].is_op("==")
            || tokens[idx].is_keyword("equ")
            || tokens[idx].is_keyword("neq")
            || tokens[idx].is_keyword("lss")
            || tokens[idx].is_keyword("leq")
            || tokens[idx].is_keyword("gtr")
            || tokens[idx].is_keyword("geq"))
    {
        idx += 1;
        if idx < tokens.len() && !tokens[idx].is_newline() {
            idx += 1;
        }
    }
    idx
}

pub(crate) fn skip_for_header(tokens: &[BatchToken], for_idx: usize) -> usize {
    let mut idx = for_idx + 1;
    let mut list_depth = 0usize;
    while idx < tokens.len() {
        let tok = &tokens[idx];
        if tok.is_newline() && list_depth == 0 {
            return idx;
        }
        if tok.is_op("(") {
            list_depth += 1;
        } else if tok.is_op(")") {
            list_depth = list_depth.saturating_sub(1);
        } else if list_depth == 0 && tok.is_keyword("do") {
            return idx + 1;
        }
        idx += 1;
    }
    idx
}

pub(crate) struct SetAssignment {
    pub(crate) var_name_lower: String,
    pub(crate) raw_value: String,
    pub(crate) value_has_var: bool,
    pub(crate) is_prompt: bool,
}

pub(crate) fn parse_set_assignment(
    tokens: &[BatchToken],
    cmd: &BatchCommand<'_>,
) -> Option<SetAssignment> {
    if !tokens[cmd.cmd_idx].is_keyword("set") {
        return None;
    }
    let mut arg_pos = 0usize;
    let mut is_arith = false;
    let mut is_prompt = false;
    while let Some(&tok_idx) = cmd.arg_indices.get(arg_pos) {
        let tok = &tokens[tok_idx];
        if tok.is_keyword("/a") {
            is_arith = true;
            arg_pos += 1;
        } else if tok.is_keyword("/p") {
            is_prompt = true;
            arg_pos += 1;
        } else {
            break;
        }
    }
    let &first_idx = cmd.arg_indices.get(arg_pos)?;
    let first = &tokens[first_idx];
    let rest_indices = &cmd.arg_indices[arg_pos + 1..];

    let stripped = if first.is_fully_quoted {
        first
            .text
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .unwrap_or(&first.text)
    } else {
        first.text.as_str()
    };

    if let Some((lhs, rhs)) = split_assignment_pair(stripped, is_arith) {
        let var_name = lhs.trim();
        if !is_valid_var_name(var_name) {
            return None;
        }
        let mut raw_value = rhs.to_owned();
        let mut value_has_var = value_contains_var(rhs);
        for &extra_idx in rest_indices {
            raw_value.push(' ');
            raw_value.push_str(&tokens[extra_idx].text);
            value_has_var |= tokens[extra_idx].has_var_expansion();
        }
        return Some(SetAssignment {
            var_name_lower: var_name.to_ascii_lowercase(),
            raw_value,
            value_has_var,
            is_prompt,
        });
    }

    if is_arith
        && is_valid_var_name(stripped.trim())
        && let Some(&next_idx) = rest_indices.first()
        && tokens[next_idx].text.starts_with('=')
    {
        let mut raw_value = tokens[next_idx].text.trim_start_matches('=').to_owned();
        let mut value_has_var = tokens[next_idx].has_var_expansion();
        for &extra_idx in &rest_indices[1..] {
            raw_value.push(' ');
            raw_value.push_str(&tokens[extra_idx].text);
            value_has_var |= tokens[extra_idx].has_var_expansion();
        }
        return Some(SetAssignment {
            var_name_lower: stripped.trim().to_ascii_lowercase(),
            raw_value,
            value_has_var,
            is_prompt,
        });
    }

    None
}

fn split_assignment_pair(text: &str, is_arith: bool) -> Option<(&str, &str)> {
    let eq_pos = text.find('=')?;
    let mut lhs = &text[..eq_pos];
    if is_arith {
        lhs = lhs.trim_end_matches(['+', '-', '*', '/', '%', '&', '^', '|']);
    }
    Some((lhs, &text[eq_pos + 1..]))
}

fn is_valid_var_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
}

fn value_contains_var(value: &str) -> bool {
    let (has_percent, has_delayed) = crate::lexer::detect_var_expansions(value);
    has_percent || has_delayed
}

pub(crate) fn extract_percent_var_names(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut names = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] != b'%' {
            i += 1;
            continue;
        }
        let Some(&next) = bytes.get(i + 1) else {
            break;
        };
        if next == b'%' {
            i += 2;
            continue;
        }
        if next.is_ascii_digit() || next == b'*' || next == b'~' {
            i += 2;
            continue;
        }
        if let Some(rel_close) = bytes[i + 1..].iter().position(|&b| b == b'%')
            && rel_close > 0
        {
            let inner = &text[i + 1..i + 1 + rel_close];
            let base = inner.split(':').next().unwrap_or(inner);
            if is_valid_var_name(base) {
                names.push(base.to_ascii_lowercase());
            }
            i += 1 + rel_close + 1;
            continue;
        }
        i += 1;
    }
    names
}

pub(crate) fn extract_delayed_var_names(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut names = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] != b'!' {
            i += 1;
            continue;
        }
        if let Some(rel_close) = bytes[i + 1..].iter().position(|&b| b == b'!')
            && rel_close > 0
        {
            let inner = &text[i + 1..i + 1 + rel_close];
            let base = inner.split(':').next().unwrap_or(inner);
            if is_valid_var_name(base) {
                names.push(base.to_ascii_lowercase());
            }
            i += 1 + rel_close + 1;
            continue;
        }
        i += 1;
    }
    names
}

pub(crate) fn find_matching_paren(tokens: &[BatchToken], open_idx: usize) -> Option<usize> {
    if !tokens.get(open_idx)?.is_op("(") {
        return None;
    }
    let mut depth = 0usize;
    for (idx, tok) in tokens.iter().enumerate().skip(open_idx) {
        if tok.is_op("(") {
            depth += 1;
        } else if tok.is_op(")") {
            depth -= 1;
            if depth == 0 {
                return Some(idx);
            }
        }
    }
    None
}
