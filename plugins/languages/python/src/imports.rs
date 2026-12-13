use std::collections::{BTreeMap, BTreeSet};

use crate::functions::find_top_level_colon;
use crate::lexer::{LogicalLine, PyToken};

#[derive(Default)]
struct RuntimeImports {
    modules: BTreeSet<String>,
    from_modules: BTreeMap<String, BTreeSet<String>>,
}

impl RuntimeImports {
    fn into_specifiers(mut self) -> Vec<String> {
        for (module, names) in self.from_modules {
            self.modules.remove(&module);
            let names = names.into_iter().collect::<Vec<_>>().join(",");
            self.modules.insert(format!("from {module} import {names}"));
        }
        self.modules.into_iter().collect()
    }
}

pub(crate) fn split_from_specifier(specifier: &str) -> Option<(&str, &str)> {
    specifier.strip_prefix("from ")?.split_once(" import ")
}

pub(crate) struct ScannedImports {
    pub(crate) runtime: Vec<String>,
    pub(crate) type_only: Vec<String>,
    pub(crate) marked_indices: BTreeSet<usize>,
}

struct ImportScanState {
    runtime: RuntimeImports,
    type_only: RuntimeImports,
    marked_indices: BTreeSet<usize>,
    type_checking_indent: Option<usize>,
    inline_type_checking_line: Option<u32>,
}

impl ImportScanState {
    fn visit_line(&mut self, tokens: &[PyToken], line: &LogicalLine) {
        if self
            .type_checking_indent
            .is_some_and(|tc| line.indent <= tc)
        {
            self.type_checking_indent = None;
        }
        if self
            .inline_type_checking_line
            .is_some_and(|tc_line| line.start_line != tc_line)
        {
            self.inline_type_checking_line = None;
        }
        let slice = &tokens[line.tokens.clone()];
        if is_type_checking_guard(slice) {
            self.type_checking_indent = Some(line.indent);
            return;
        }
        let in_runtime =
            self.type_checking_indent.is_none() && self.inline_type_checking_line.is_none();
        let (stmt_slice, offset, is_runtime) = self.split_inline_suite(slice, line, in_runtime);
        let target = if is_runtime {
            &mut self.runtime
        } else {
            &mut self.type_only
        };
        process_import_stmt(stmt_slice, offset, &mut self.marked_indices, target);
    }

    fn split_inline_suite<'a>(
        &mut self,
        slice: &'a [PyToken],
        line: &LogicalLine,
        in_runtime: bool,
    ) -> (&'a [PyToken], usize, bool) {
        if let Some(colon_pos) = find_top_level_colon(slice)
            && colon_pos + 1 < slice.len()
        {
            let guard = is_type_checking_guard(&slice[..=colon_pos]);
            if guard {
                self.inline_type_checking_line = Some(line.end_line);
            }
            return (
                &slice[colon_pos + 1..],
                line.tokens.start + colon_pos + 1,
                in_runtime && !guard,
            );
        }
        (slice, line.tokens.start, in_runtime)
    }
}

pub(crate) fn scan_imports(tokens: &[PyToken], logical_lines: &[LogicalLine]) -> ScannedImports {
    let mut state = ImportScanState {
        runtime: RuntimeImports::default(),
        type_only: RuntimeImports::default(),
        marked_indices: BTreeSet::new(),
        type_checking_indent: None,
        inline_type_checking_line: None,
    };
    for line in logical_lines {
        state.visit_line(tokens, line);
    }
    ScannedImports {
        runtime: state.runtime.into_specifiers(),
        type_only: state.type_only.into_specifiers(),
        marked_indices: state.marked_indices,
    }
}

fn process_import_stmt(
    slice: &[PyToken],
    token_offset: usize,
    marked_indices: &mut BTreeSet<usize>,
    imports: &mut RuntimeImports,
) {
    let Some((kw_pos, is_from)) = import_stmt_head(slice) else {
        return;
    };
    marked_indices.extend(token_offset..token_offset + slice.len());
    if is_from {
        parse_from_import_stmt(&slice[kw_pos + 1..], imports);
    } else {
        parse_import_stmt(&slice[kw_pos + 1..], &mut imports.modules);
    }
}

fn import_stmt_head(slice: &[PyToken]) -> Option<(usize, bool)> {
    let first = slice.first()?;
    if first.is_kw("import") {
        return Some((0, false));
    }
    if first.is_kw("from") {
        return Some((0, true));
    }
    if first.is_ident() && first.text == "lazy" {
        let second = slice.get(1)?;
        if second.is_kw("import") {
            return Some((1, false));
        }
        if second.is_kw("from") {
            return Some((1, true));
        }
    }
    None
}

fn is_type_checking_guard(slice: &[PyToken]) -> bool {
    let Some(first) = slice.first() else {
        return false;
    };
    if !(first.is_kw("if") || first.is_kw("elif")) || slice.last().is_none_or(|t| t.text != ":") {
        return false;
    }
    match &slice[1..slice.len() - 1] {
        [t] => t.is_ident() && t.text == "TYPE_CHECKING",
        [a, dot, b] => a.is_ident() && dot.text == "." && b.is_ident() && b.text == "TYPE_CHECKING",
        _ => false,
    }
}

fn parse_import_stmt(slice: &[PyToken], out: &mut BTreeSet<String>) {
    let mut idx = 0usize;
    while idx < slice.len() {
        let mut module = String::new();
        while let Some(tok) = slice.get(idx) {
            if tok.is_ident() || tok.text == "." {
                module.push_str(&tok.text);
                idx += 1;
            } else {
                break;
            }
        }
        if !module.is_empty() {
            out.insert(module);
        }
        while let Some(tok) = slice.get(idx) {
            idx += 1;
            if tok.text == "," {
                break;
            }
        }
    }
}

fn parse_from_import_stmt(slice: &[PyToken], out: &mut RuntimeImports) {
    let Some(import_pos) = slice.iter().position(|t| t.is_kw("import")) else {
        return;
    };
    let (dots, after_dots) = consume_leading_dots(&slice[..import_pos]);
    let module = collect_dotted_module(&slice[after_dots..import_pos]);
    if dots.is_empty() && module == "__future__" {
        return;
    }
    let names = &slice[import_pos + 1..];
    if module.is_empty() {
        if !dots.is_empty() {
            out.modules.extend(imported_names(names).map(|name| {
                if name == "*" {
                    dots.clone()
                } else {
                    format!("{dots}{name}")
                }
            }));
        }
    } else {
        let module = format!("{dots}{module}");
        let names = imported_names(names).filter(|name| *name != "*");
        let mut names = names.peekable();
        if names.peek().is_some() {
            out.from_modules
                .entry(module)
                .or_default()
                .extend(names.map(str::to_owned));
        } else {
            out.modules.insert(module);
        }
    }
}

fn consume_leading_dots(prefix: &[PyToken]) -> (String, usize) {
    let mut dots = String::new();
    let mut idx = 0usize;
    while let Some(tok) = prefix.get(idx) {
        match tok.text.as_str() {
            "." | "..." => {
                dots.push_str(&tok.text);
                idx += 1;
            }
            _ => break,
        }
    }
    (dots, idx)
}

fn collect_dotted_module(tokens: &[PyToken]) -> String {
    let mut module = String::new();
    for tok in tokens {
        if tok.is_ident() || tok.text == "." {
            module.push_str(&tok.text);
        }
    }
    module
}

fn imported_names(slice: &[PyToken]) -> impl Iterator<Item = &str> {
    let mut tokens = slice.iter();
    std::iter::from_fn(move || {
        while let Some(token) = tokens.next() {
            if token.is_kw("as") {
                let _ = tokens.next();
            } else if token.is_ident() || token.text == "*" {
                return Some(token.text.as_str());
            }
        }
        None
    })
}
