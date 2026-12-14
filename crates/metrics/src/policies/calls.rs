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
    is_followed_by_call_paren(tokens, after)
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

fn is_followed_by_call_paren(tokens: &[Token], mut cursor: usize) -> bool {
    let open_paren = token_text_hash("(");
    if is_other_hash(tokens.get(cursor), open_paren) {
        return true;
    }
    let double_colon = token_text_hash("::");
    if is_other_hash(tokens.get(cursor), double_colon) {
        cursor += 1;
    }
    let open_angle = token_text_hash("<");
    if !is_other_hash(tokens.get(cursor), open_angle) {
        return false;
    }
    let close_angle = token_text_hash(">");
    let mut depth = 0usize;
    let limit = (cursor + 32).min(tokens.len());
    while cursor < limit {
        let token = &tokens[cursor];
        if token.kind == TokenKind::Other && token.text_hash == open_angle {
            depth += 1;
        } else if token.kind == TokenKind::Other && token.text_hash == close_angle {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return is_other_hash(tokens.get(cursor + 1), open_paren);
            }
        }
        cursor += 1;
    }
    false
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

fn is_declaration_keyword(token: &Token) -> bool {
    token.kind == TokenKind::Other
        && DECLARATION_KEYWORDS
            .iter()
            .any(|keyword| token.text_hash == token_text_hash(keyword))
}
