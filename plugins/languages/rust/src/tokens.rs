use std::collections::BTreeSet;
use std::str::FromStr;

use codeint_model::language::{LowerError, Token, TokenKind};
use codeint_model::token_text_hash;
use proc_macro2::{Delimiter, TokenStream, TokenTree};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{File, Item};

use crate::cfg_test::{has_cfg_test, item_attrs};

const RUST_KEYWORDS: [&str; 39] = [
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type",
    "unsafe", "use", "where", "while", "yield",
];

pub(crate) fn tokens_with_positions(
    text: &str,
    file: &File,
    excluded_lines: &BTreeSet<u32>,
    exclude_cfg_test: bool,
) -> Result<(Vec<Token>, Vec<(usize, usize)>), LowerError> {
    let import_lines = import_declaration_lines(file, exclude_cfg_test);
    let stream =
        TokenStream::from_str(text).map_err(|error| LowerError::Unparsable(error.to_string()))?;
    let mut collector = TokenCollector {
        excluded_lines,
        import_lines: &import_lines,
        output: Vec::new(),
        positions: Vec::new(),
    };
    collector.collect_stream(stream);
    Ok((collector.output, collector.positions))
}

struct TokenCollector<'a> {
    excluded_lines: &'a BTreeSet<u32>,
    import_lines: &'a BTreeSet<u32>,
    output: Vec<Token>,
    positions: Vec<(usize, usize)>,
}

impl TokenCollector<'_> {
    fn collect_stream(&mut self, stream: TokenStream) {
        for tree in stream {
            match tree {
                TokenTree::Group(group) => {
                    let (open, close) = match group.delimiter() {
                        Delimiter::Parenthesis => ("(", ")"),
                        Delimiter::Brace => ("{", "}"),
                        Delimiter::Bracket => ("[", "]"),
                        Delimiter::None => ("", ""),
                    };
                    if !open.is_empty() {
                        let open_start = group.span_open().start();
                        self.push_token(
                            open_start.line as u32,
                            (open_start.line, open_start.column),
                            open,
                            TokenKind::Other,
                        );
                    }
                    self.collect_stream(group.stream());
                    if !close.is_empty() {
                        let close_start = group.span_close().start();
                        let close_line = group.span_close().end().line as u32;
                        self.push_token(
                            close_line,
                            (close_start.line, close_start.column),
                            close,
                            TokenKind::Other,
                        );
                    }
                }
                TokenTree::Ident(ident) => {
                    let start = ident.span().start();
                    let text = ident.to_string();
                    let kind = if RUST_KEYWORDS.contains(&text.as_str()) {
                        TokenKind::Other
                    } else {
                        TokenKind::Identifier
                    };
                    self.push_token(start.line as u32, (start.line, start.column), &text, kind);
                }
                TokenTree::Literal(literal) => {
                    let start = literal.span().start();
                    let text = literal.to_string();
                    self.push_token(
                        start.line as u32,
                        (start.line, start.column),
                        &text,
                        TokenKind::Literal,
                    );
                }
                TokenTree::Punct(punct) => {
                    let start = punct.span().start();
                    let mut buffer = [0u8; 4];
                    let text = punct.as_char().encode_utf8(&mut buffer);
                    self.push_token(
                        start.line as u32,
                        (start.line, start.column),
                        text,
                        TokenKind::Other,
                    );
                }
            }
        }
    }

    fn push_token(
        &mut self,
        line: u32,
        position: (usize, usize),
        text: &str,
        default_kind: TokenKind,
    ) {
        if self.excluded_lines.contains(&line) {
            return;
        }
        let kind = if self.import_lines.contains(&line) {
            TokenKind::ImportOrExport
        } else {
            default_kind
        };
        self.output.push(Token {
            kind,
            text_hash: token_text_hash(text),
            line,
        });
        self.positions.push(position);
    }
}

fn import_declaration_lines(file: &File, exclude_cfg_test: bool) -> BTreeSet<u32> {
    let mut collector = ImportLineCollector {
        exclude_cfg_test,
        lines: BTreeSet::new(),
    };
    collector.visit_file(file);
    collector.lines
}

struct ImportLineCollector {
    exclude_cfg_test: bool,
    lines: BTreeSet<u32>,
}

impl<'ast> Visit<'ast> for ImportLineCollector {
    fn visit_item(&mut self, item: &'ast Item) {
        if self.exclude_cfg_test && has_cfg_test(item_attrs(item)) {
            return;
        }
        if matches!(item, Item::Use(_) | Item::ExternCrate(_)) {
            let start = item.span().start().line as u32;
            let end = item.span().end().line as u32;
            for line in start..=end {
                self.lines.insert(line);
            }
            return;
        }
        visit::visit_item(self, item);
    }
}
