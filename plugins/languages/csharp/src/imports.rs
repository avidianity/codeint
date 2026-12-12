use std::collections::{BTreeMap, BTreeSet};

use codeint_model::language::{ImportEdge, ImportKind, ImportScope};

use crate::lexer::{CSharpKind, CSharpToken};
use crate::namespace_facts::RelativeUsings;

const PRIMITIVE_TYPE_KEYWORDS: [&str; 16] = [
    "bool", "byte", "sbyte", "char", "decimal", "double", "float", "int", "uint", "long", "ulong",
    "short", "ushort", "object", "string", "void",
];

const CONTEXTUAL_PRIMITIVE_TYPES: [&str; 3] = ["dynamic", "nint", "nuint"];

pub(crate) struct UsingScan {
    pub(crate) import_token_indices: BTreeSet<usize>,
    pub(crate) imports: Vec<ImportEdge>,
    pub(crate) relative_usings: RelativeUsings,
}

struct BraceScope {
    is_namespace: bool,
    outer_enclosing_len: usize,
}

struct ScopeTracker<'a> {
    namespace_braces: Vec<BraceScope>,
    extern_aliases: Vec<Vec<&'a str>>,
    pending_namespace: Option<usize>,
    enclosing: String,
}

impl<'a> ScopeTracker<'a> {
    fn new() -> Self {
        Self {
            namespace_braces: Vec::new(),
            extern_aliases: vec![Vec::new()],
            pending_namespace: None,
            enclosing: String::new(),
        }
    }

    fn enter_pending_namespace(&mut self, tokens: &[CSharpToken], end: usize) -> bool {
        let Some(name) = self
            .pending_namespace
            .take()
            .and_then(|start| parse_dotted_name(&tokens[start..end], false))
        else {
            return false;
        };
        if !self.enclosing.is_empty() {
            self.enclosing.push('.');
        }
        self.enclosing.push_str(&name);
        true
    }

    fn in_namespace(&self) -> bool {
        self.namespace_braces.iter().all(|scope| scope.is_namespace)
    }

    fn record_extern_alias(&mut self, alias: &'a str) {
        if let Some(scope) = self.extern_aliases.last_mut() {
            scope.push(alias);
        }
    }

    fn has_extern_alias(&self, alias: &str) -> bool {
        self.extern_aliases
            .iter()
            .any(|scope| scope.contains(&alias))
    }

    fn observe(&mut self, tokens: &[CSharpToken], pos: usize) -> bool {
        let tok = &tokens[pos];
        if tok.is_kw("namespace") && self.in_namespace() {
            self.pending_namespace = Some(pos + 1);
            return true;
        }
        match tok.text.as_str() {
            ";" => {
                self.enter_pending_namespace(tokens, pos);
                true
            }
            "{" => {
                let outer_enclosing_len = self.enclosing.len();
                let is_ns = self.enter_pending_namespace(tokens, pos);
                self.namespace_braces.push(BraceScope {
                    is_namespace: is_ns,
                    outer_enclosing_len,
                });
                if is_ns {
                    self.extern_aliases.push(Vec::new());
                }
                true
            }
            "}" => {
                if let Some(scope) = self.namespace_braces.pop() {
                    self.enclosing.truncate(scope.outer_enclosing_len);
                    if scope.is_namespace && self.extern_aliases.len() > 1 {
                        self.extern_aliases.pop();
                    }
                }
                true
            }
            _ => false,
        }
    }
}

#[derive(Default)]
struct UsingRecorder {
    found: BTreeMap<String, ImportScope>,
    marked: BTreeSet<usize>,
    relative_usings: RelativeUsings,
}

impl UsingRecorder {
    fn record(
        &mut self,
        directive: &[CSharpToken],
        start: usize,
        target: Option<String>,
        enclosing: &str,
    ) {
        self.marked.extend(start..start + directive.len());
        let Some(specifier) = target else {
            return;
        };
        if is_relative_directive(directive, enclosing) {
            self.relative_usings.insert(&specifier, enclosing);
        }
        record_import(&mut self.found, specifier, directive_scope(&directive[0]));
    }

    fn finish(self) -> UsingScan {
        UsingScan {
            import_token_indices: self.marked,
            imports: self
                .found
                .into_iter()
                .map(|(specifier, scope)| ImportEdge {
                    specifier,
                    kind: ImportKind::Unknown,
                    scope,
                })
                .collect(),
            relative_usings: self.relative_usings,
        }
    }
}

pub(crate) fn scan(tokens: &[CSharpToken]) -> UsingScan {
    let mut tracker = ScopeTracker::new();
    let mut recorder = UsingRecorder::default();
    let mut pos = 0usize;

    while pos < tokens.len() {
        if tracker.observe(tokens, pos) {
            pos += 1;
            continue;
        }
        if tracker.in_namespace()
            && let Some((end_idx, alias)) = parse_extern_alias_directive(tokens, pos)
        {
            tracker.record_extern_alias(alias);
            pos = end_idx + 1;
            continue;
        }
        if tracker.in_namespace()
            && let Some((end_idx, target)) = parse_using_directive(tokens, pos, &tracker)
        {
            recorder.record(&tokens[pos..=end_idx], pos, target, &tracker.enclosing);
            pos = end_idx + 1;
            continue;
        }
        pos += 1;
    }
    recorder.finish()
}

fn is_relative_directive(directive: &[CSharpToken], enclosing: &str) -> bool {
    !enclosing.is_empty() && !directive.iter().any(|tok| tok.text == "::")
}

fn directive_scope(first: &CSharpToken) -> ImportScope {
    if first.is_contextual_kw("global") {
        ImportScope::Package
    } else {
        ImportScope::File
    }
}

fn record_import(found: &mut BTreeMap<String, ImportScope>, specifier: String, scope: ImportScope) {
    if specifier.is_empty() {
        return;
    }
    let recorded = found.entry(specifier).or_insert(scope);
    if scope == ImportScope::Package {
        *recorded = ImportScope::Package;
    }
}

fn parse_extern_alias_directive(tokens: &[CSharpToken], start: usize) -> Option<(usize, &str)> {
    if start + 3 < tokens.len()
        && tokens[start].is_kw("extern")
        && tokens[start + 1].is_contextual_kw("alias")
        && is_name_token(&tokens[start + 2])
        && tokens[start + 3].text == ";"
    {
        Some((start + 3, tokens[start + 2].text.trim_start_matches('@')))
    } else {
        None
    }
}

fn parse_using_directive(
    tokens: &[CSharpToken],
    start: usize,
    tracker: &ScopeTracker<'_>,
) -> Option<(usize, Option<String>)> {
    let after_using = skip_using_intro(tokens, start)?;
    let next = tokens.get(after_using)?;
    if next.text == "(" || next.is_contextual_kw("var") {
        return None;
    }
    if next.is_kw("unsafe") {
        return parse_unsafe_alias_directive(tokens, after_using + 1);
    }
    if next.is_kw("static") {
        return parse_qualified_directive(tokens, after_using + 1, true, tracker);
    }
    if is_name_token(next)
        && tokens
            .get(after_using + 1)
            .is_some_and(|tok| tok.text == "=")
    {
        return parse_alias_directive(tokens, after_using + 2, tracker);
    }
    parse_qualified_directive(tokens, after_using, false, tracker)
}

fn skip_using_intro(tokens: &[CSharpToken], start: usize) -> Option<usize> {
    if start > 0
        && (tokens[start - 1].is_contextual_kw("await")
            || matches!(tokens[start - 1].text.as_str(), "." | "::"))
    {
        return None;
    }
    let mut cursor = start;
    if tokens[cursor].is_contextual_kw("global") {
        cursor += 1;
    }
    tokens
        .get(cursor)
        .filter(|tok| tok.is_kw("using"))
        .map(|_| cursor + 1)
}

fn parse_unsafe_alias_directive(
    tokens: &[CSharpToken],
    start: usize,
) -> Option<(usize, Option<String>)> {
    let alias = tokens.get(start)?;
    if !is_name_token(alias) || !tokens.get(start + 1).is_some_and(|tok| tok.text == "=") {
        return None;
    }
    let semi = find_directive_semi(tokens, start + 2)?;
    Some((semi, None))
}

fn parse_alias_directive(
    tokens: &[CSharpToken],
    start: usize,
    tracker: &ScopeTracker<'_>,
) -> Option<(usize, Option<String>)> {
    let semi = find_directive_semi(tokens, start)?;
    let slice = &tokens[start..semi];
    let first = slice.first()?;
    if first.text == "(" || first.is_kw("unsafe") {
        return Some((semi, None));
    }
    let body = strip_namespace_alias_qualifier(slice, tracker);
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
    tracker: &ScopeTracker<'_>,
) -> Option<(usize, Option<String>)> {
    let semi = find_directive_semi(tokens, start)?;
    let body = strip_namespace_alias_qualifier(&tokens[start..semi], tracker);
    let dotted = parse_dotted_name(body, allow_generics)?;
    Some((semi, Some(dotted)))
}

fn strip_namespace_alias_qualifier<'a>(
    slice: &'a [CSharpToken],
    tracker: &ScopeTracker<'_>,
) -> &'a [CSharpToken] {
    if slice.len() >= 2
        && slice[1].text == "::"
        && (slice[0].is_contextual_kw("global")
            || (is_name_token(&slice[0])
                && tracker.has_extern_alias(slice[0].text.trim_start_matches('@'))))
    {
        &slice[2..]
    } else {
        slice
    }
}

enum DottedStep {
    Done,
    Continue(usize),
    Invalid,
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
        idx = advance_after_name_segment(slice, idx + 1, allow_type_modifiers)?;
        match next_dotted_step(slice, idx, allow_type_modifiers) {
            DottedStep::Done => return Some(parts.join(".")),
            DottedStep::Continue(next) => idx = next,
            DottedStep::Invalid => return None,
        }
    }
}

fn next_dotted_step(slice: &[CSharpToken], idx: usize, allow_type_modifiers: bool) -> DottedStep {
    match slice.get(idx) {
        None => DottedStep::Done,
        Some(next) if next.text == "." || next.text == "::" => DottedStep::Continue(idx + 1),
        Some(_) if allow_type_modifiers && is_type_suffix_only(&slice[idx..]) => DottedStep::Done,
        Some(_) => DottedStep::Invalid,
    }
}

fn advance_after_name_segment(
    slice: &[CSharpToken],
    idx: usize,
    allow_type_modifiers: bool,
) -> Option<usize> {
    if allow_type_modifiers && slice.get(idx).is_some_and(|next| next.text == "<") {
        skip_generic_args(slice, idx)
    } else {
        Some(idx)
    }
}

fn skip_generic_args(slice: &[CSharpToken], start: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (idx, tok) in slice.iter().enumerate().skip(start) {
        let text = tok.text.as_str();
        if text == "<" {
            depth += 1;
        } else if let Some(close_count) = closing_angle_count(text) {
            depth = depth.checked_sub(close_count)?;
            if depth == 0 {
                return Some(idx + 1);
            }
        } else if matches!(text, ";" | "{" | "}" | "=") {
            return None;
        }
    }
    None
}

fn closing_angle_count(text: &str) -> Option<usize> {
    match text {
        ">" => Some(1),
        ">>" => Some(2),
        ">>>" => Some(3),
        _ => None,
    }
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
    tok.is_any_kw(&PRIMITIVE_TYPE_KEYWORDS) || tok.is_any_contextual_kw(&CONTEXTUAL_PRIMITIVE_TYPES)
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

pub(crate) fn namespace_names(tokens: &[CSharpToken]) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut prefix = String::new();
    let mut scopes = Vec::new();
    let mut start = None;
    for (i, token) in tokens.iter().enumerate() {
        if token.is_kw("namespace") {
            start = Some(i + 1);
        } else if matches!(token.text.as_str(), "{" | ";") {
            if token.text == "{" {
                scopes.push(prefix.len());
            }
            if let Some(name) = start
                .take()
                .and_then(|first| parse_dotted_name(&tokens[first..i], false))
            {
                if !prefix.is_empty() {
                    prefix.push('.');
                }
                prefix.push_str(&name);
                names.insert(prefix.clone());
            }
        } else if token.text == "}" {
            prefix.truncate(scopes.pop().unwrap_or_default());
        }
    }
    names
}
