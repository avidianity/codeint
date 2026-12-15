use codeint_model::{Token, TokenKind, token_text_hash};

#[derive(Clone, Debug)]
struct CompiledCallee {
    segments: Vec<CalleeSegment>,
}

#[derive(Clone, Copy, Debug)]
enum CalleeSegment {
    Exact(u64),
    Any,
}

impl CompiledCallee {
    fn parse(callee: &str) -> Option<CompiledCallee> {
        let mut segments = Vec::new();
        let mut current = String::new();
        let bytes = callee.as_bytes();
        let mut index = 0;
        while index < bytes.len() {
            if bytes[index] == b'.' {
                push_segment(&mut segments, &mut current);
                index += 1;
            } else if index + 1 < bytes.len()
                && ((bytes[index] == b':' && bytes[index + 1] == b':')
                    || (bytes[index] == b'-' && bytes[index + 1] == b'>'))
            {
                push_segment(&mut segments, &mut current);
                index += 2;
            } else {
                current.push(bytes[index] as char);
                index += 1;
            }
        }
        push_segment(&mut segments, &mut current);
        (!segments.is_empty()).then_some(CompiledCallee { segments })
    }

    fn is_single(&self) -> bool {
        self.segments.len() == 1
    }
}

fn push_segment(segments: &mut Vec<CalleeSegment>, current: &mut String) {
    let trimmed = current.trim();
    if !trimmed.is_empty() {
        let segment = if trimmed == "*" {
            CalleeSegment::Any
        } else {
            CalleeSegment::Exact(token_text_hash(trimmed))
        };
        segments.push(segment);
    }
    current.clear();
}

pub(super) fn find_banned_call_lines(tokens: &[Token], callee: &str) -> Vec<u32> {
    let Some(compiled) = CompiledCallee::parse(callee) else {
        return Vec::new();
    };
    let mut lines = Vec::new();
    for index in 0..tokens.len() {
        if matches_call_at(tokens, index, &compiled) {
            lines.push(tokens[index].line);
        }
    }
    lines
}

fn matches_call_at(tokens: &[Token], start: usize, callee: &CompiledCallee) -> bool {
    if is_blocked_by_previous(tokens, start, callee.is_single()) {
        return false;
    }
    let Some(after) = match_segments(tokens, start, &callee.segments) else {
        return false;
    };
    let Some(open_paren) = find_call_open_paren(tokens, after) else {
        return false;
    };
    !(callee.is_single() && is_method_declaration(tokens, start, open_paren))
}

fn is_blocked_by_previous(tokens: &[Token], start: usize, is_single: bool) -> bool {
    let Some(prev) = start.checked_sub(1).and_then(|idx| tokens.get(idx)) else {
        return false;
    };
    if is_declaration_keyword(prev) {
        return true;
    }
    is_single && is_member_separator(prev)
}

fn match_segments(tokens: &[Token], start: usize, segments: &[CalleeSegment]) -> Option<usize> {
    let mut cursor = start;
    for (pos, segment) in segments.iter().enumerate() {
        if pos > 0 {
            let sep = tokens.get(cursor)?;
            if !is_member_separator(sep) {
                return None;
            }
            cursor += 1;
        }
        let token = tokens.get(cursor)?;
        if !segment_matches_token(*segment, token) {
            return None;
        }
        cursor += 1;
    }
    Some(cursor)
}

fn segment_matches_token(segment: CalleeSegment, token: &Token) -> bool {
    match segment {
        CalleeSegment::Any => token.kind == TokenKind::Identifier,
        CalleeSegment::Exact(hash) => {
            matches!(token.kind, TokenKind::Identifier | TokenKind::Other)
                && token.text_hash == hash
        }
    }
}

fn find_call_open_paren(tokens: &[Token], cursor: usize) -> Option<usize> {
    let mut cursor = skip_optional_chain(tokens, cursor);
    let open_paren = token_text_hash("(");
    if is_other_hash(tokens.get(cursor), open_paren) {
        return Some(cursor);
    }
    if is_other_hash(tokens.get(cursor), token_text_hash("::")) {
        cursor += 1;
    }
    let after_generics = skip_generic_args(tokens, cursor)?;
    is_other_hash(tokens.get(after_generics), open_paren).then_some(after_generics)
}

fn skip_optional_chain(tokens: &[Token], cursor: usize) -> usize {
    if is_other_hash(tokens.get(cursor), token_text_hash("?.")) {
        return cursor + 1;
    }
    if is_other_hash(tokens.get(cursor), token_text_hash("?"))
        && is_other_hash(tokens.get(cursor + 1), token_text_hash("."))
    {
        return cursor + 2;
    }
    cursor
}

fn skip_generic_args(tokens: &[Token], mut cursor: usize) -> Option<usize> {
    let open_angle = token_text_hash("<");
    if !is_other_hash(tokens.get(cursor), open_angle) {
        return None;
    }
    let close_angle = token_text_hash(">");
    let mut depth = 0usize;
    let limit = (cursor + 32).min(tokens.len());
    while cursor < limit {
        let token = tokens.get(cursor);
        if is_other_hash(token, open_angle) {
            depth += 1;
        } else if is_other_hash(token, close_angle) {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(cursor + 1);
            }
        }
        cursor += 1;
    }
    None
}

fn is_method_declaration(tokens: &[Token], start: usize, open_paren: usize) -> bool {
    let prev = start.checked_sub(1).and_then(|idx| tokens.get(idx));
    if prev.is_some_and(is_declaration_modifier) {
        return true;
    }
    if !is_method_boundary(prev) {
        return false;
    }
    let Some(close_paren) = find_matching_close_paren(tokens, open_paren) else {
        return false;
    };
    let after_paren = close_paren + 1;
    if is_other_hash(tokens.get(after_paren), token_text_hash("{")) {
        return true;
    }
    if is_other_hash(tokens.get(after_paren), token_text_hash(":"))
        || is_other_hash(tokens.get(after_paren), token_text_hash("->"))
    {
        let allow_semi = !prev.is_some_and(|tok| is_other_hash(Some(tok), token_text_hash(",")));
        return follows_return_type_then_body_or_semi(tokens, after_paren + 1, allow_semi);
    }
    false
}

fn is_method_boundary(prev: Option<&Token>) -> bool {
    let Some(token) = prev else {
        return true;
    };
    if token.kind != TokenKind::Other {
        return false;
    }
    let hash = token.text_hash;
    hash == token_text_hash("{")
        || hash == token_text_hash("}")
        || hash == token_text_hash(";")
        || hash == token_text_hash(",")
}

fn find_matching_close_paren(tokens: &[Token], open_paren: usize) -> Option<usize> {
    let open = token_text_hash("(");
    let close = token_text_hash(")");
    let mut depth = 0usize;
    let limit = (open_paren + 256).min(tokens.len());
    for (idx, token) in tokens.iter().enumerate().take(limit).skip(open_paren) {
        if token.kind == TokenKind::Other && token.text_hash == open {
            depth += 1;
        } else if token.kind == TokenKind::Other && token.text_hash == close {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(idx);
            }
        }
    }
    None
}

fn follows_return_type_then_body_or_semi(tokens: &[Token], start: usize, allow_semi: bool) -> bool {
    let mut depth = 0usize;
    let limit = (start + 64).min(tokens.len());
    for token in tokens.iter().take(limit).skip(start) {
        if token.kind != TokenKind::Other {
            continue;
        }
        let hash = token.text_hash;
        if is_type_open_bracket(hash) {
            depth += 1;
        } else if is_type_close_bracket(hash) {
            if depth == 0 {
                return false;
            }
            depth -= 1;
        } else if depth == 0
            && let Some(outcome) = classify_return_type_terminator(hash, allow_semi)
        {
            return outcome;
        }
    }
    false
}

fn is_type_open_bracket(hash: u64) -> bool {
    hash == token_text_hash("<") || hash == token_text_hash("(") || hash == token_text_hash("[")
}

fn is_type_close_bracket(hash: u64) -> bool {
    hash == token_text_hash(">") || hash == token_text_hash(")") || hash == token_text_hash("]")
}

fn classify_return_type_terminator(hash: u64, allow_semi: bool) -> Option<bool> {
    if hash == token_text_hash("{") {
        return Some(true);
    }
    if hash == token_text_hash(";") {
        return Some(allow_semi);
    }
    if hash == token_text_hash("=") || hash == token_text_hash(",") || hash == token_text_hash("}")
    {
        return Some(false);
    }
    None
}

fn is_other_hash(token: Option<&Token>, expected_hash: u64) -> bool {
    token.is_some_and(|tok| tok.kind == TokenKind::Other && tok.text_hash == expected_hash)
}

fn is_member_separator(token: &Token) -> bool {
    if token.kind != TokenKind::Other {
        return false;
    }
    let hash = token.text_hash;
    hash == token_text_hash(".")
        || hash == token_text_hash("?.")
        || hash == token_text_hash("::")
        || hash == token_text_hash("->")
}

const DECLARATION_KEYWORDS: [&str; 10] = [
    "function",
    "fn",
    "def",
    "func",
    "class",
    "struct",
    "enum",
    "trait",
    "interface",
    "type",
];

const DECLARATION_MODIFIERS: [&str; 13] = [
    "public",
    "private",
    "protected",
    "static",
    "async",
    "readonly",
    "override",
    "abstract",
    "virtual",
    "sealed",
    "final",
    "get",
    "set",
];

fn is_declaration_modifier(token: &Token) -> bool {
    matches!(token.kind, TokenKind::Other | TokenKind::Identifier)
        && DECLARATION_MODIFIERS
            .iter()
            .any(|modifier| token.text_hash == token_text_hash(modifier))
}

fn is_declaration_keyword(token: &Token) -> bool {
    token.kind == TokenKind::Other
        && DECLARATION_KEYWORDS
            .iter()
            .any(|keyword| token.text_hash == token_text_hash(keyword))
}
