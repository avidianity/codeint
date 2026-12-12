use std::collections::BTreeSet;

use crate::imports::parse_dotted_name;
use crate::lexer::{CSharpKind, CSharpToken};

const TYPE_KEYWORDS: [&str; 4] = ["class", "struct", "interface", "enum"];

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct DeclaredNames {
    pub(crate) namespaces: BTreeSet<String>,
    pub(crate) types: BTreeSet<String>,
}

#[derive(Default)]
struct DeclarationScanner {
    names: DeclaredNames,
    prefix: String,
    outer_prefix_lens: Vec<usize>,
    namespace_start: Option<usize>,
    pending_type: Option<String>,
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
        self.names.namespaces.insert(qualified.clone());
        Some(qualified)
    }

    fn observe(&mut self, tokens: &[CSharpToken], pos: usize) {
        let token = &tokens[pos];
        if token.is_kw("namespace") {
            self.namespace_start = Some(pos + 1);
            return;
        }
        if let Some(name) = declared_type_name(tokens, pos) {
            let qualified = self.qualify(name);
            self.names.types.insert(qualified.clone());
            self.pending_type = Some(qualified);
            return;
        }
        match token.text.as_str() {
            "{" => self.open_brace(tokens, pos),
            ";" => self.end_statement(tokens, pos),
            "}" => self.close_brace(),
            _ => {}
        }
    }

    fn open_brace(&mut self, tokens: &[CSharpToken], pos: usize) {
        self.outer_prefix_lens.push(self.prefix.len());
        let opened = self
            .take_namespace(tokens, pos)
            .or_else(|| self.pending_type.take());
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
        let outer_len = self.outer_prefix_lens.pop().unwrap_or_default();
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

fn declared_type_name(tokens: &[CSharpToken], pos: usize) -> Option<&str> {
    let token = &tokens[pos];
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
    tokens
        .get(name_pos)
        .filter(|name| name.kind == CSharpKind::Ident)
        .map(|name| name.text.trim_start_matches('@'))
}
