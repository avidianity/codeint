use std::collections::BTreeSet;

use crate::lexer::{CSharpKind, CSharpToken};

pub(crate) struct UsingScan {
    pub(crate) import_token_indices: BTreeSet<usize>,
    pub(crate) specifiers: Vec<String>,
}

struct ScopeTracker {
    namespace_braces: Vec<bool>,
    pending_namespace: bool,
}

impl ScopeTracker {
    fn new() -> Self {
        Self {
            namespace_braces: Vec::new(),
            pending_namespace: false,
        }
    }

    fn in_namespace(&self) -> bool {
        self.namespace_braces.iter().all(|&flag| flag)
    }

    fn observe(&mut self, tok: &CSharpToken) -> bool {
        if tok.is_kw("namespace") && self.in_namespace() {
            self.pending_namespace = true;
            return true;
        }
        match tok.text.as_str() {
            ";" => {
                self.pending_namespace = false;
                true
            }
            "{" => {
                self.namespace_braces.push(self.pending_namespace);
                self.pending_namespace = false;
                true
            }
            "}" => {
                self.namespace_braces.pop();
                true
            }
            _ => false,
        }
    }
}

pub(crate) fn scan(tokens: &[CSharpToken]) -> UsingScan {
    let mut tracker = ScopeTracker::new();
    let mut found = BTreeSet::new();
    let mut marked = BTreeSet::new();
    let mut pos = 0usize;

    while pos < tokens.len() {
        if tracker.observe(&tokens[pos]) {
            pos += 1;
            continue;
        }
        if tracker.in_namespace()
            && let Some((end_idx, target)) = parse_using_directive(tokens, pos)
        {
            marked.extend(pos..=end_idx);
            if !target.is_empty() {
                found.insert(target);
            }
            pos = end_idx + 1;
            continue;
        }
        pos += 1;
    }

    UsingScan {
        import_token_indices: marked,
        specifiers: found.into_iter().collect(),
    }
}

fn parse_using_directive(tokens: &[CSharpToken], start: usize) -> Option<(usize, String)> {
    let after_using = skip_using_intro(tokens, start)?;
    let target_start = skip_using_modifiers(tokens, after_using)?;
    let semi = find_directive_semi(tokens, target_start)?;
    Some((semi, collect_dotted_name(&tokens[target_start..semi])))
}

fn skip_using_intro(tokens: &[CSharpToken], start: usize) -> Option<usize> {
    if start > 0 && tokens[start - 1].text == "await" {
        return None;
    }
    let mut cursor = start;
    if tokens[cursor].kind == CSharpKind::Ident && tokens[cursor].text == "global" {
        cursor += 1;
    }
    tokens
        .get(cursor)
        .filter(|tok| tok.is_kw("using"))
        .map(|_| cursor + 1)
}

fn skip_using_modifiers(tokens: &[CSharpToken], mut cursor: usize) -> Option<usize> {
    let next = tokens.get(cursor)?;
    if matches!(next.text.as_str(), "(" | "var") {
        return None;
    }
    if next.is_kw("static") {
        cursor += 1;
    }
    if tokens.get(cursor + 1).is_some_and(|tok| tok.text == "=") {
        cursor += 2;
    }
    if tokens.get(cursor).is_some_and(|tok| tok.text == "global")
        && tokens.get(cursor + 1).is_some_and(|tok| tok.text == "::")
    {
        cursor += 2;
    }
    Some(cursor)
}

fn find_directive_semi(tokens: &[CSharpToken], start: usize) -> Option<usize> {
    for (idx, tok) in tokens.iter().enumerate().skip(start) {
        if tok.text == ";" {
            return Some(idx);
        }
        if matches!(tok.text.as_str(), "{" | "}") {
            return None;
        }
    }
    None
}

fn collect_dotted_name(slice: &[CSharpToken]) -> String {
    let mut parts = Vec::new();
    let mut angle_depth = 0usize;
    for tok in slice {
        match tok.text.as_str() {
            "<" => angle_depth += 1,
            ">" => angle_depth = angle_depth.saturating_sub(1),
            _ if angle_depth == 0
                && matches!(tok.kind, CSharpKind::Ident | CSharpKind::Keyword) =>
            {
                parts.push(tok.text.trim_start_matches('@'));
            }
            _ => {}
        }
    }
    parts.join(".")
}
