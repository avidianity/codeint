use super::{FunctionHeader, FunctionSpan, is_reserved_word, parse_function_header, skip_newlines};
use crate::dialect::ShellDialect;
use crate::lexer::{BlockRole, MAX_NESTING_DEPTH, ShellToken, ShellTokenKind, is_redirection_op};

pub(super) struct Extents<'a> {
    tokens: &'a [ShellToken],
    dialect: ShellDialect,
    closers: Vec<Option<usize>>,
}

impl<'a> Extents<'a> {
    pub(super) fn new(tokens: &'a [ShellToken], dialect: ShellDialect) -> Self {
        Self {
            tokens,
            dialect,
            closers: pair_closers(tokens),
        }
    }

    pub(super) fn function_at(&self, idx: usize) -> Option<FunctionSpan> {
        let header = parse_function_header(self.tokens, idx, self.dialect)?;
        let (body_start, body_end) = self.function_body(&header, 0)?;
        Some(FunctionSpan {
            decl_start: idx,
            body_start,
            body_end,
            start_line: self.tokens[idx].line,
            end_line: self.tokens[body_end].end_line,
            name: header.name,
        })
    }

    fn is_zsh(&self) -> bool {
        self.dialect == ShellDialect::Zsh
    }

    fn block(&self, idx: usize) -> Option<BlockRole> {
        self.tokens.get(idx)?.block
    }

    fn is_word(&self, idx: usize, word: &str) -> bool {
        self.tokens.get(idx).is_some_and(|tok| tok.is_word(word))
    }

    fn is_any_op(&self, idx: usize, ops: &[&str]) -> bool {
        self.tokens
            .get(idx)
            .is_some_and(|tok| ops.iter().any(|op| tok.is_op(op)))
    }

    fn is_redirection(&self, idx: usize) -> bool {
        self.tokens
            .get(idx)
            .is_some_and(|tok| tok.kind == ShellTokenKind::Operator && is_redirection_op(&tok.text))
    }

    fn is_separator(&self, idx: usize) -> bool {
        self.tokens.get(idx).is_some_and(ShellToken::is_newline) || self.is_any_op(idx, &[";", "&"])
    }

    fn skip_separators(&self, mut idx: usize) -> usize {
        while self.is_separator(idx) {
            idx += 1;
        }
        idx
    }

    fn function_body(&self, header: &FunctionHeader, depth: usize) -> Option<(usize, usize)> {
        let start = if self.is_zsh() {
            self.skip_separators(header.end)
        } else {
            skip_newlines(self.tokens, header.end)
        };
        let names_end_before_body = header.has_parens || start > header.end;
        if !self.starts_compound_command(start) && !(self.is_zsh() && names_end_before_body) {
            return None;
        }
        let end = if self.block(start) == Some(BlockRole::OpenBrace) {
            self.closers[start]
        } else if self.is_zsh() && header.has_keyword {
            self.sublist_end(start, depth)
        } else {
            self.command_end(start, depth)
        };
        Some((start, end?))
    }

    fn starts_compound_command(&self, idx: usize) -> bool {
        let Some(tok) = self.tokens.get(idx) else {
            return false;
        };
        match tok.kind {
            ShellTokenKind::ArithCmd => true,
            ShellTokenKind::Operator => tok.text == "(",
            ShellTokenKind::Newline => false,
            ShellTokenKind::Word => {
                matches!(tok.block, Some(BlockRole::OpenBrace | BlockRole::OpenCase))
                    || ["if", "for", "while", "until", "select", "[["]
                        .iter()
                        .any(|keyword| tok.is_word(keyword))
            }
        }
    }

    fn command_end(&self, idx: usize, depth: usize) -> Option<usize> {
        if depth > MAX_NESTING_DEPTH {
            return None;
        }
        let depth = depth + 1;
        if let Some(header) = parse_function_header(self.tokens, idx, self.dialect) {
            return self.function_command_end(&header, depth);
        }
        let tok = self.tokens.get(idx)?;
        match tok.kind {
            ShellTokenKind::Newline => None,
            ShellTokenKind::ArithCmd => Some(idx),
            ShellTokenKind::Operator => self.operator_command_end(idx, depth),
            ShellTokenKind::Word if tok.has_quotes => self.simple_command_end(idx, depth),
            ShellTokenKind::Word => self.word_command_end(idx, depth),
        }
    }

    fn operator_command_end(&self, idx: usize, depth: usize) -> Option<usize> {
        if self.is_any_op(idx, &["("]) {
            return self.closers[idx];
        }
        if !self.is_redirection(idx) {
            return None;
        }
        let target = self.redirections_end(idx)?;
        self.command_end(target + 1, depth).or(Some(target))
    }

    fn word_command_end(&self, idx: usize, depth: usize) -> Option<usize> {
        match self.block(idx) {
            Some(BlockRole::OpenBrace) => self.brace_group_end(idx),
            Some(BlockRole::OpenCase) => self.closers[idx],
            Some(_) => None,
            None if self.is_zsh() => self.zsh_word_command_end(idx, depth),
            None => self.shared_word_command_end(idx, depth),
        }
    }

    fn zsh_word_command_end(&self, idx: usize, depth: usize) -> Option<usize> {
        match self.tokens[idx].text.as_str() {
            "foreach" => {
                let end = self.list_end(self.loop_header_end(idx + 1), depth);
                self.is_word(end, "end").then_some(end)
            }
            "repeat" => self.loop_body_end(idx + 2, depth),
            "end" => None,
            _ => self.shared_word_command_end(idx, depth),
        }
    }

    fn shared_word_command_end(&self, idx: usize, depth: usize) -> Option<usize> {
        match self.tokens[idx].text.as_str() {
            "[[" => (idx + 1..self.tokens.len()).find(|&end| self.is_word(end, "]]")),
            "if" => self.if_end(idx, depth),
            "while" | "until" => self.loop_body_end(self.list_end(idx + 1, depth), depth),
            "for" | "select" => self.loop_body_end(self.loop_header_end(idx + 1), depth),
            "time" | "coproc" => self.pipeline_end(idx + 1, depth).or(Some(idx)),
            "function" => self.many_named_function_end(idx, depth),
            word if is_reserved_word(word) => None,
            _ => self.simple_command_end(idx, depth),
        }
    }

    fn function_command_end(&self, header: &FunctionHeader, depth: usize) -> Option<usize> {
        let (_, end) = self.function_body(header, depth)?;
        if header.name.is_some() {
            return Some(end);
        }
        self.simple_command_end(end + 1, depth).or(Some(end))
    }

    fn many_named_function_end(&self, idx: usize, depth: usize) -> Option<usize> {
        let mut end = idx + 1;
        while self.tokens.get(end)?.kind == ShellTokenKind::Word && self.block(end).is_none() {
            end += 1;
        }
        let has_parens = self.has_empty_parens(end);
        let header = FunctionHeader {
            name: None,
            end: if has_parens { end + 2 } else { end },
            has_keyword: true,
            has_parens,
        };
        self.function_body(&header, depth).map(|(_, end)| end)
    }

    fn has_empty_parens(&self, idx: usize) -> bool {
        self.is_any_op(idx, &["("]) && self.closers[idx] == Some(idx + 1)
    }

    fn brace_group_end(&self, idx: usize) -> Option<usize> {
        let end = self.closers[idx]?;
        if !(self.is_zsh() && self.is_word(end + 1, "always")) {
            return Some(end);
        }
        let always_body = self.skip_separators(end + 2);
        if self.block(always_body) == Some(BlockRole::OpenBrace) {
            self.closers[always_body]
        } else {
            Some(end)
        }
    }

    fn simple_command_end(&self, idx: usize, depth: usize) -> Option<usize> {
        let mut pos = idx;
        while let Some(tok) = self.tokens.get(pos) {
            if tok.is_newline()
                || matches!(
                    tok.block,
                    Some(BlockRole::CloseBrace | BlockRole::CloseCase)
                )
            {
                break;
            }
            if tok.is_op("(") {
                if self.has_empty_parens(pos) {
                    let header = FunctionHeader {
                        name: None,
                        end: pos + 2,
                        has_keyword: false,
                        has_parens: true,
                    };
                    return self.function_body(&header, depth).map(|(_, end)| end);
                }
                let Some(close) = self.closers[pos] else {
                    break;
                };
                pos = close;
            } else if tok.kind == ShellTokenKind::Operator && !is_redirection_op(&tok.text) {
                break;
            }
            pos += 1;
        }
        (pos > idx).then(|| pos - 1)
    }

    fn redirections_end(&self, idx: usize) -> Option<usize> {
        let mut end = None;
        let mut pos = idx;
        loop {
            let has_descriptor = self
                .tokens
                .get(pos)
                .is_some_and(|tok| tok.text.bytes().all(|byte| byte.is_ascii_digit()));
            let operator = pos + usize::from(has_descriptor);
            if !self.is_redirection(operator)
                || self.tokens.get(operator + 1)?.kind != ShellTokenKind::Word
            {
                return end;
            }
            end = Some(operator + 1);
            pos = operator + 2;
        }
    }

    fn pipeline_end(&self, idx: usize, depth: usize) -> Option<usize> {
        self.joined_commands_end(idx, &["|", "|&"], depth)
    }

    fn sublist_end(&self, idx: usize, depth: usize) -> Option<usize> {
        self.joined_commands_end(idx, &["|", "|&", "&&", "||"], depth)
    }

    fn joined_commands_end(&self, mut idx: usize, joins: &[&str], depth: usize) -> Option<usize> {
        loop {
            while self.is_word(idx, "!") {
                idx += 1;
            }
            let command_end = self.command_end(idx, depth)?;
            let end = self
                .redirections_end(command_end + 1)
                .unwrap_or(command_end);
            if !self.is_any_op(end + 1, joins) {
                return Some(end);
            }
            idx = skip_newlines(self.tokens, end + 2);
        }
    }

    fn list_end(&self, idx: usize, depth: usize) -> usize {
        let mut pos = self.skip_separators(idx);
        while let Some(end) = self.sublist_end(pos, depth) {
            pos = self.skip_separators(end + 1);
            if pos == end + 1 {
                break;
            }
        }
        pos
    }

    fn if_end(&self, idx: usize, depth: usize) -> Option<usize> {
        let mut condition = idx + 1;
        loop {
            let body = self.list_end(condition, depth);
            let needs_fi = self.is_word(body, "then");
            let has_braces = self.block(body) == Some(BlockRole::OpenBrace);
            if !needs_fi && !has_braces {
                return self.zsh_sublist_end(body, depth);
            }
            let branch_end = if needs_fi {
                self.list_end(body + 1, depth)
            } else {
                self.closers[body]? + 1
            };
            if self.is_word(branch_end, "elif") {
                condition = branch_end + 1;
                continue;
            }
            if self.is_word(branch_end, "else") {
                return self.else_end(branch_end + 1, needs_fi, depth);
            }
            if !needs_fi {
                return Some(branch_end - 1);
            }
            return self.is_word(branch_end, "fi").then_some(branch_end);
        }
    }

    fn else_end(&self, idx: usize, needs_fi: bool, depth: usize) -> Option<usize> {
        let body = self.skip_separators(idx);
        if !needs_fi && self.block(body) == Some(BlockRole::OpenBrace) {
            return self.closers[body];
        }
        let end = self.list_end(body, depth);
        self.is_word(end, "fi").then_some(end)
    }

    fn loop_header_end(&self, idx: usize) -> usize {
        let mut pos = idx;
        while let Some(tok) = self.tokens.get(pos) {
            if tok.kind == ShellTokenKind::ArithCmd {
                return pos + 1;
            }
            if tok.is_op("(") {
                return self.closers[pos].map_or(pos, |close| close + 1);
            }
            if self.is_separator(pos) {
                let next = self.skip_separators(pos);
                if !self.is_word(next, "in") {
                    return next;
                }
                pos = next;
            }
            if self.is_word(pos, "in") {
                return self.word_list_end(pos + 1);
            }
            if self.is_word(pos, "do") || self.block(pos).is_some() {
                return pos;
            }
            pos += 1;
        }
        pos
    }

    fn word_list_end(&self, mut idx: usize) -> usize {
        while idx < self.tokens.len() && !self.is_separator(idx) {
            idx += 1;
        }
        idx
    }

    fn loop_body_end(&self, idx: usize, depth: usize) -> Option<usize> {
        let body = self.skip_separators(idx);
        if self.is_word(body, "do") {
            let end = self.list_end(body + 1, depth);
            return self.is_word(end, "done").then_some(end);
        }
        if self.block(body) == Some(BlockRole::OpenBrace) {
            return self.closers[body];
        }
        self.zsh_sublist_end(body, depth)
    }

    fn zsh_sublist_end(&self, idx: usize, depth: usize) -> Option<usize> {
        if !self.is_zsh() {
            return None;
        }
        self.sublist_end(idx, depth)
    }
}

fn pair_closers(tokens: &[ShellToken]) -> Vec<Option<usize>> {
    let mut closers = vec![None; tokens.len()];
    let mut parens = Vec::new();
    let mut blocks: Vec<(usize, BlockRole)> = Vec::new();
    for (idx, tok) in tokens.iter().enumerate() {
        if tok.is_op("(") && !tok.is_case_pattern_paren {
            parens.push(idx);
        } else if tok.is_op(")")
            && !tok.is_case_pattern_paren
            && let Some(open) = parens.pop()
        {
            closers[open] = Some(idx);
        }
        match tok.block {
            Some(role @ (BlockRole::OpenBrace | BlockRole::OpenCase)) => blocks.push((idx, role)),
            Some(BlockRole::CloseBrace) => {
                close_block(&mut blocks, &mut closers, BlockRole::OpenBrace, idx);
            }
            Some(BlockRole::CloseCase) => {
                close_block(&mut blocks, &mut closers, BlockRole::OpenCase, idx);
            }
            Some(BlockRole::OpenCaseBrace) | None => {}
        }
    }
    closers
}

fn close_block(
    blocks: &mut Vec<(usize, BlockRole)>,
    closers: &mut [Option<usize>],
    opener: BlockRole,
    close: usize,
) {
    while let Some((open, role)) = blocks.pop() {
        if role == opener {
            closers[open] = Some(close);
            return;
        }
    }
}
