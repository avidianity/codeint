use std::collections::BTreeSet;

use crate::imports::parse_dotted_name;
use crate::lexer::{CSharpKind, CSharpToken};
use crate::namespace_facts::TopLevelType;

const TYPE_KEYWORDS: [&str; 4] = ["class", "struct", "interface", "enum"];
const DECLARATION_BOUNDARIES: [&str; 4] = [";", "{", "}", "]"];

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct DeclaredNames {
    pub(crate) namespaces: BTreeSet<String>,
    pub(crate) types: BTreeSet<String>,
    pub(crate) top_level: Vec<TopLevelType>,
}

#[derive(Default)]
struct DeclarationScanner {
    names: DeclaredNames,
    prefix: String,
    outer_scopes: Vec<(usize, u32, bool)>,
    namespace_line: u32,
    in_body: bool,
    namespace_start: Option<usize>,
    pending_type: Option<String>,
    bracket_depth: usize,
}

impl DeclarationScanner {
    fn qualify(&self, name: &str) -> String {
        if self.prefix.is_empty() {
            name.to_owned()
        } else {
            format!("{}.{name}", self.prefix)
        }
    }

    fn take_namespace(&mut self, tokens: &[CSharpToken], end: usize) -> Option<String> {
        let start = self.namespace_start.take()?;
        let name = parse_dotted_name(&tokens[start..end], false)?;
        let qualified = self.qualify(&name);
        self.namespace_line = tokens[start - 1].line;
        self.names.namespaces.insert(qualified.clone());
        Some(qualified)
    }

    fn observe(&mut self, tokens: &[CSharpToken], pos: usize) {
        let token = &tokens[pos];
        if token.is_kw("namespace") {
            self.namespace_start = Some(pos + 1);
            return;
        }
        if let Some(declared) = declared_type(tokens, pos) {
            self.record_top_level(tokens, pos, declared.name);
            let qualified = self.qualify(declared.name);
            self.names.types.insert(qualified.clone());
            if declared.has_body {
                self.pending_type = Some(qualified);
            }
            return;
        }
        match token.text.as_str() {
            "(" | "[" => self.bracket_depth += 1,
            ")" | "]" => self.bracket_depth = self.bracket_depth.saturating_sub(1),
            "{" => self.open_brace(tokens, pos),
            ";" => self.end_statement(tokens, pos),
            "}" => self.close_brace(),
            _ => {}
        }
    }

    fn record_top_level(&mut self, tokens: &[CSharpToken], pos: usize, name: &str) {
        if !self.in_body && self.bracket_depth == 0 {
            self.names.top_level.push(TopLevelType {
                name: name.to_owned(),
                line: tokens[pos].line,
                namespace: self.prefix.clone(),
                namespace_line: self.namespace_line,
                partial: pos > 0 && tokens[pos - 1].is_contextual_kw("partial"),
            });
        }
    }

    fn open_brace(&mut self, tokens: &[CSharpToken], pos: usize) {
        self.outer_scopes
            .push((self.prefix.len(), self.namespace_line, self.in_body));
        if self.bracket_depth > 0 {
            return;
        }
        let namespace = self.take_namespace(tokens, pos);
        self.in_body = namespace.is_none();
        let opened = namespace.or_else(|| self.pending_type.take());
        if let Some(qualified) = opened {
            self.prefix = qualified;
        }
    }

    fn end_statement(&mut self, tokens: &[CSharpToken], pos: usize) {
        self.pending_type = None;
        if let Some(qualified) = self.take_namespace(tokens, pos) {
            self.prefix = qualified;
        }
    }

    fn close_brace(&mut self) {
        let (outer_len, line, in_body) = self.outer_scopes.pop().unwrap_or_default();
        self.namespace_line = line;
        self.in_body = in_body;
        self.prefix.truncate(outer_len);
    }
}

pub(crate) fn declared_names(tokens: &[CSharpToken]) -> DeclaredNames {
    let mut scanner = DeclarationScanner::default();
    for pos in 0..tokens.len() {
        scanner.observe(tokens, pos);
    }
    scanner.names
}

struct DeclaredType<'a> {
    name: &'a str,
    has_body: bool,
}

fn declared_type(tokens: &[CSharpToken], pos: usize) -> Option<DeclaredType<'_>> {
    if pos > 0
        && tokens[pos - 1].is_contextual_kw("record")
        && tokens[pos].is_any_kw(&["class", "struct"])
    {
        return None;
    }
    if !starts_declaration(tokens, pos) {
        return None;
    }
    let token = &tokens[pos];
    if token.is_kw("delegate") {
        return delegate_name(tokens, pos).map(|name| DeclaredType {
            name,
            has_body: false,
        });
    }
    let name_pos = if token.is_any_kw(&TYPE_KEYWORDS) {
        pos + 1
    } else if token.is_contextual_kw("record") {
        let modifier = tokens
            .get(pos + 1)
            .is_some_and(|next| next.is_kw("class") || next.is_kw("struct"));
        pos + 1 + usize::from(modifier)
    } else {
        return None;
    };
    type_name_at(tokens, name_pos).map(|name| DeclaredType {
        name,
        has_body: true,
    })
}

fn starts_declaration(tokens: &[CSharpToken], pos: usize) -> bool {
    let Some(previous) = pos.checked_sub(1).map(|index| &tokens[index]) else {
        return true;
    };
    match previous.kind {
        CSharpKind::Keyword => {
            (previous.is_kw("ref") && tokens[pos].is_kw("struct"))
                || !previous.is_any_kw(&["return", "new", "is", "as", "in", "out", "ref"])
        }
        CSharpKind::Ident => true,
        CSharpKind::Punct => DECLARATION_BOUNDARIES.contains(&previous.text.as_str()),
        _ => false,
    }
}

fn type_name_at(tokens: &[CSharpToken], name_pos: usize) -> Option<&str> {
    let name = tokens
        .get(name_pos)
        .filter(|name| name.kind == CSharpKind::Ident)?;
    let follows_name = tokens
        .get(name_pos + 1)
        .map_or("", |next| next.text.as_str());
    let declares = matches!(follows_name, "{" | "(" | ":" | "<" | ";")
        || tokens
            .get(name_pos + 1)
            .is_some_and(|next| next.is_contextual_kw("where"));
    declares.then(|| name.text.trim_start_matches('@'))
}

fn delegate_name(tokens: &[CSharpToken], pos: usize) -> Option<&str> {
    let start = after_tuple_return(tokens, pos + 1)?;
    delegate_signature_name(&tokens[start..])
}

fn delegate_signature_name(tokens: &[CSharpToken]) -> Option<&str> {
    let mut angle_depth = 0usize;
    let mut name = None;
    for token in tokens {
        match token.text.as_str() {
            "<" => angle_depth += 1,
            ">" => angle_depth = angle_depth.saturating_sub(1),
            "(" if angle_depth == 0 => break,
            "{" | ";" | "=" => return None,
            _ if angle_depth == 0 && token.kind == CSharpKind::Ident => name = Some(token),
            _ => {}
        }
    }
    name.map(|name| name.text.trim_start_matches('@'))
}

fn after_tuple_return(tokens: &[CSharpToken], start: usize) -> Option<usize> {
    if tokens.get(start)?.text == "(" {
        return Some(crate::lexer::find_matching_delim_cs(tokens, start)? + 1);
    }
    Some(start)
}
