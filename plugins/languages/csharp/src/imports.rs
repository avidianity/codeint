use std::collections::BTreeSet;

use crate::lexer::{CSharpKind, CSharpToken};

const PRIMITIVE_TYPE_KEYWORDS: [&str; 18] = [
    "bool", "byte", "sbyte", "char", "decimal", "double", "float", "int", "uint", "long", "ulong",
    "short", "ushort", "object", "string", "void", "dynamic", "nint",
];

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
            if let Some(specifier) = target
                && !specifier.is_empty()
            {
                found.insert(specifier);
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

fn parse_using_directive(tokens: &[CSharpToken], start: usize) -> Option<(usize, Option<String>)> {
    let after_using = skip_using_intro(tokens, start)?;
    let next = tokens.get(after_using)?;
    if matches!(next.text.as_str(), "(" | "var") {
        return None;
    }
    if next.is_kw("static") {
        return parse_qualified_directive(tokens, after_using + 1, true);
    }
    if is_name_token(next)
        && tokens
            .get(after_using + 1)
            .is_some_and(|tok| tok.text == "=")
    {
        return parse_alias_directive(tokens, after_using + 2);
    }
    parse_qualified_directive(tokens, after_using, false)
}

fn skip_using_intro(tokens: &[CSharpToken], start: usize) -> Option<usize> {
    if start > 0 && matches!(tokens[start - 1].text.as_str(), "await" | "." | "::") {
        return None;
    }
    let mut cursor = start;
    if tokens[cursor].text == "global" {
        cursor += 1;
    }
    tokens
        .get(cursor)
        .filter(|tok| tok.is_kw("using"))
        .map(|_| cursor + 1)
}

fn parse_alias_directive(tokens: &[CSharpToken], start: usize) -> Option<(usize, Option<String>)> {
    let semi = find_directive_semi(tokens, start)?;
    let slice = &tokens[start..semi];
    let first = slice.first()?;
    if first.text == "(" || first.is_kw("unsafe") {
        return Some((semi, None));
    }
    let body = strip_global_qualifier(slice);
    let body_first = body.first()?;
    if is_primitive_type_token(body_first) && is_type_suffix_only(&body[1..]) {
        return Some((semi, None));
    }
    let dotted = parse_dotted_name(body, true)?;
    Some((semi, Some(dotted)))
}

fn parse_qualified_directive(
    tokens: &[CSharpToken],
    start: usize,
    allow_generics: bool,
) -> Option<(usize, Option<String>)> {
    let semi = find_directive_semi(tokens, start)?;
    let body = strip_global_qualifier(&tokens[start..semi]);
    let dotted = parse_dotted_name(body, allow_generics)?;
    Some((semi, Some(dotted)))
}

fn strip_global_qualifier(slice: &[CSharpToken]) -> &[CSharpToken] {
    if slice.len() >= 2 && slice[0].text == "global" && slice[1].text == "::" {
        &slice[2..]
    } else {
        slice
    }
}

fn parse_dotted_name(slice: &[CSharpToken], allow_type_modifiers: bool) -> Option<String> {
    if slice.is_empty() {
        return None;
    }
    let mut parts = Vec::new();
    let mut idx = 0usize;
    loop {
        let tok = slice.get(idx)?;
        if !is_name_token(tok) {
            return None;
        }
        parts.push(tok.text.trim_start_matches('@'));
        idx += 1;
        if allow_type_modifiers && slice.get(idx).is_some_and(|next| next.text == "<") {
            idx = skip_generic_args(slice, idx)?;
        }
        let Some(next) = slice.get(idx) else {
            return Some(parts.join("."));
        };
        if next.text == "." {
            idx += 1;
            continue;
        }
        if allow_type_modifiers && is_type_suffix_only(&slice[idx..]) {
            return Some(parts.join("."));
        }
        return None;
    }
}

fn skip_generic_args(slice: &[CSharpToken], start: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (idx, tok) in slice.iter().enumerate().skip(start) {
        match tok.text.as_str() {
            "<" => depth += 1,
            ">" => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(idx + 1);
                }
            }
            ">>" => {
                depth = depth.checked_sub(2)?;
                if depth == 0 {
                    return Some(idx + 1);
                }
            }
            ">>>" => {
                depth = depth.checked_sub(3)?;
                if depth == 0 {
                    return Some(idx + 1);
                }
            }
            ";" | "{" | "}" | "=" => return None,
            _ => {}
        }
    }
    None
}

fn is_type_suffix_only(slice: &[CSharpToken]) -> bool {
    let mut idx = 0usize;
    while idx < slice.len() {
        match slice[idx].text.as_str() {
            "?" | "*" => idx += 1,
            "[" | "?[" => {
                idx += 1;
                while idx < slice.len() && slice[idx].text == "," {
                    idx += 1;
                }
                if slice.get(idx).is_some_and(|tok| tok.text == "]") {
                    idx += 1;
                } else {
                    return false;
                }
            }
            _ => return false,
        }
    }
    true
}

fn is_name_token(tok: &CSharpToken) -> bool {
    tok.kind == CSharpKind::Ident
}

fn is_primitive_type_token(tok: &CSharpToken) -> bool {
    tok.text == "nuint" || PRIMITIVE_TYPE_KEYWORDS.iter().any(|kw| tok.text == *kw)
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
