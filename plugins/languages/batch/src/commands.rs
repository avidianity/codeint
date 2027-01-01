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

struct CommandParser<'a> {
    tokens: &'a [BatchToken],
    commands: Vec<BatchCommand<'a>>,
    pipelines: Vec<Vec<usize>>,
    active_pipe: Vec<usize>,
    prev_op: Option<&'a str>,
}

impl<'a> CommandParser<'a> {
    fn new(tokens: &'a [BatchToken]) -> Self {
        Self {
            tokens,
            commands: Vec::new(),
            pipelines: Vec::new(),
            active_pipe: Vec::new(),
            prev_op: None,
        }
    }

    fn reset_chain(&mut self) {
        flush_pipeline(&mut self.active_pipe, &mut self.pipelines);
        self.prev_op = None;
    }

    fn record_simple_command(&mut self, cmd: BatchCommand<'a>) {
        let cmd_id = self.commands.len();
        let preceded_pipe = cmd.preceded_by_op == Some("|");
        let followed_pipe = cmd.followed_by_op == Some("|");
        self.prev_op = cmd.followed_by_op;
        self.commands.push(cmd);
        if preceded_pipe || followed_pipe {
            self.active_pipe.push(cmd_id);
        }
        if !followed_pipe {
            flush_pipeline(&mut self.active_pipe, &mut self.pipelines);
        }
    }

    fn handle_conditional_header(&mut self, idx: usize) -> usize {
        self.reset_chain();
        let body_start = if self.tokens[idx].is_keyword("if") {
            skip_if_header(self.tokens, idx)
        } else {
            skip_for_header(self.tokens, idx)
        };
        let is_inline = body_start < self.tokens.len() && !self.tokens[body_start].is_op("(");
        if is_inline
            && let Some((cmd, next_idx)) =
                collect_simple_command(self.tokens, body_start, None, true)
        {
            let cmd_id = self.commands.len();
            let next_op = cmd.followed_by_op;
            self.commands.push(cmd);
            if next_op == Some("|") {
                self.active_pipe.push(cmd_id);
            }
            self.prev_op = next_op;
            return next_idx;
        }
        body_start
    }

    fn step(&mut self, idx: usize) -> usize {
        if let Some(next_idx) = self.step_delimiter_token(idx) {
            return next_idx;
        }
        self.step_command_token(idx)
    }

    fn step_delimiter_token(&mut self, idx: usize) -> Option<usize> {
        let tok = &self.tokens[idx];
        if tok.is_newline() || tok.kind == BatchTokenKind::Label {
            self.reset_chain();
            return Some(idx + 1);
        }
        if tok.kind == BatchTokenKind::Operator {
            if tok.text != "|" {
                flush_pipeline(&mut self.active_pipe, &mut self.pipelines);
            }
            self.prev_op = Some(tok.text.as_str());
            return Some(idx + 1);
        }
        if tok.kind == BatchTokenKind::Redirect {
            return Some(idx + redirect_consume_count(self.tokens, idx));
        }
        None
    }

    fn step_command_token(&mut self, idx: usize) -> usize {
        let tok = &self.tokens[idx];
        if tok.cmd_start && tok.is_keyword("else") {
            self.reset_chain();
            return idx + 1;
        }
        if tok.cmd_start && (tok.is_keyword("if") || tok.is_keyword("for")) {
            return self.handle_conditional_header(idx);
        }
        if let Some((cmd, next_idx)) = collect_simple_command(self.tokens, idx, self.prev_op, false)
        {
            self.record_simple_command(cmd);
            return next_idx;
        }
        idx + 1
    }
}

pub(crate) fn parse_commands(tokens: &[BatchToken]) -> ParsedCommands<'_> {
    let mut parser = CommandParser::new(tokens);
    let mut idx = 0usize;
    while idx < tokens.len() {
        idx = parser.step(idx);
    }
    flush_pipeline(&mut parser.active_pipe, &mut parser.pipelines);
    ParsedCommands {
        commands: parser.commands,
        pipelines: parser.pipelines,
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

const IF_UNARY_PREDICATES: &[&str] = &["exist", "defined", "errorlevel", "cmdextversion"];
const IF_CMP_KEYWORDS: &[&str] = &["equ", "neq", "lss", "leq", "gtr", "geq"];

fn is_if_comparison_token(tok: &BatchToken) -> bool {
    tok.is_op("==") || IF_CMP_KEYWORDS.iter().any(|kw| tok.is_keyword(kw))
}

pub(crate) fn skip_if_header(tokens: &[BatchToken], if_idx: usize) -> usize {
    let mut idx = advance_if_prefix(tokens, if_idx);
    if idx >= tokens.len() || tokens[idx].is_newline() {
        return idx;
    }
    if IF_UNARY_PREDICATES
        .iter()
        .any(|kw| tokens[idx].is_keyword(kw))
    {
        return (idx + 2).min(tokens.len());
    }
    idx += 1;
    if tokens.get(idx).is_some_and(is_if_comparison_token) {
        idx += 1;
        if tokens.get(idx).is_some_and(|tok| !tok.is_newline()) {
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

fn parse_set_switches(tokens: &[BatchToken], arg_indices: &[usize]) -> (usize, bool, bool) {
    let mut arg_pos = 0usize;
    let mut is_arith = false;
    let mut is_prompt = false;
    while let Some(&tok_idx) = arg_indices.get(arg_pos) {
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
    (arg_pos, is_arith, is_prompt)
}

fn append_extra_assignment_tokens(
    tokens: &[BatchToken],
    extra_indices: &[usize],
    raw_value: &mut String,
    value_has_var: &mut bool,
) {
    for &extra_idx in extra_indices {
        raw_value.push(' ');
        raw_value.push_str(&tokens[extra_idx].text);
        *value_has_var |= tokens[extra_idx].has_var_expansion();
    }
}

fn unquote_if_full(tok: &BatchToken) -> &str {
    if tok.is_fully_quoted {
        tok.text
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .unwrap_or(&tok.text)
    } else {
        tok.text.as_str()
    }
}

pub(crate) fn parse_set_assignment(
    tokens: &[BatchToken],
    cmd: &BatchCommand<'_>,
) -> Option<SetAssignment> {
    if !tokens[cmd.cmd_idx].is_keyword("set") {
        return None;
    }
    let (arg_pos, is_arith, is_prompt) = parse_set_switches(tokens, &cmd.arg_indices);
    let &first_idx = cmd.arg_indices.get(arg_pos)?;
    let stripped = unquote_if_full(&tokens[first_idx]);
    let rest_indices = &cmd.arg_indices[arg_pos + 1..];

    if let Some((lhs, rhs)) = split_assignment_pair(stripped, is_arith) {
        let var_name = lhs.trim();
        if !is_valid_var_name(var_name) {
            return None;
        }
        let mut raw_value = rhs.to_owned();
        let mut value_has_var = value_contains_var(rhs);
        append_extra_assignment_tokens(tokens, rest_indices, &mut raw_value, &mut value_has_var);
        return Some(SetAssignment {
            var_name_lower: var_name.to_ascii_lowercase(),
            raw_value,
            value_has_var,
            is_prompt,
        });
    }

    parse_split_arith_assignment(tokens, stripped.trim(), rest_indices, is_arith, is_prompt)
}

fn parse_split_arith_assignment(
    tokens: &[BatchToken],
    var_name: &str,
    rest_indices: &[usize],
    is_arith: bool,
    is_prompt: bool,
) -> Option<SetAssignment> {
    if !is_arith || !is_valid_var_name(var_name) {
        return None;
    }
    let &next_idx = rest_indices.first()?;
    if !tokens[next_idx].text.starts_with('=') {
        return None;
    }
    let mut raw_value = tokens[next_idx].text.trim_start_matches('=').to_owned();
    let mut value_has_var = tokens[next_idx].has_var_expansion();
    append_extra_assignment_tokens(
        tokens,
        &rest_indices[1..],
        &mut raw_value,
        &mut value_has_var,
    );
    Some(SetAssignment {
        var_name_lower: var_name.to_ascii_lowercase(),
        raw_value,
        value_has_var,
        is_prompt,
    })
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

fn extract_delimited_var_names(text: &str, delim: u8, skip_percent_specials: bool) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut names = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] != delim {
            i += 1;
            continue;
        }
        if skip_percent_specials && is_percent_special_next(bytes.get(i + 1).copied()) {
            i += 2;
            continue;
        }
        i = consume_delimited_var_at(text, bytes, i, delim, &mut names);
    }
    names
}

fn is_percent_special_next(next: Option<u8>) -> bool {
    next.is_some_and(|b| b == b'%' || b.is_ascii_digit() || matches!(b, b'*' | b'~'))
}

fn consume_delimited_var_at(
    text: &str,
    bytes: &[u8],
    start: usize,
    delim: u8,
    names: &mut Vec<String>,
) -> usize {
    let Some(rel_close) = bytes[start + 1..].iter().position(|&b| b == delim) else {
        return start + 1;
    };
    if rel_close == 0 {
        return start + 1;
    }
    let inner = &text[start + 1..start + 1 + rel_close];
    let base = inner.split(':').next().unwrap_or(inner);
    if is_valid_var_name(base) {
        names.push(base.to_ascii_lowercase());
    }
    start + 1 + rel_close + 1
}

pub(crate) fn extract_percent_var_names(text: &str) -> Vec<String> {
    extract_delimited_var_names(text, b'%', true)
}

pub(crate) fn extract_delayed_var_names(text: &str) -> Vec<String> {
    extract_delimited_var_names(text, b'!', false)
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
