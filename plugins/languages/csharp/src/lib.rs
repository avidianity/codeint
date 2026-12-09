#![forbid(unsafe_code)]

mod entry_points;
mod functions;
mod imports;
mod lexer;
mod manifests;
mod resolution;
mod rules;
mod source_set;

use codeint_model::{FileModel, Token, TokenKind, token_text_hash};

use crate::lexer::CSharpKind;

pub use rules::flagged_line_rules;

pub struct CSharp;

fn lower_csharp(path: &str, text: &str) -> Result<FileModel, codeint_model::LowerError> {
    let lexed = lexer::scan(text).map_err(codeint_model::LowerError::from)?;
    let source_lines =
        u32::try_from(lexed.code_lines.len()).map_err(|_| codeint_model::LowerError::TooLarge)?;
    let using_scan = imports::scan(&lexed.tokens);
    let source_set = source_set::classify(
        path,
        &lexed.header_comments,
        &lexed.tokens,
        &using_scan.specifiers,
    );
    let extracted = functions::extract(&lexed.tokens, &lexed.code_lines);
    let mut model = codeint_model::empty_file_model(source_set);
    model.source_lines = source_lines;
    model.program_start = extracted.program_start;
    model.flagged_lines =
        rules::evaluate(&lexed.tokens, &lexed.code_lines, &extracted.block_bodies);
    model.functions = extracted.functions;
    model.is_tooling_file = source_set::is_tooling_file(path);
    model.runtime_imports = using_scan.specifiers.into_iter().map(Into::into).collect();
    model.tokens = lexed
        .tokens
        .iter()
        .enumerate()
        .map(|(idx, tok)| {
            let kind = match tok.kind {
                _ if using_scan.import_token_indices.contains(&idx) => TokenKind::ImportOrExport,
                CSharpKind::Ident => TokenKind::Identifier,
                CSharpKind::StringLit | CSharpKind::CharLit | CSharpKind::NumberLit => {
                    TokenKind::Literal
                }
                CSharpKind::Keyword | CSharpKind::Punct => TokenKind::Other,
            };
            Token {
                kind,
                text_hash: token_text_hash(&tok.text),
                line: tok.line,
            }
        })
        .collect();
    Ok(model)
}

codeint_model::impl_builtin_language_plugin!(
    CSharp,
    ["cs"],
    lower_ext(lower_csharp, ".cs", "C#"),
    Vec::new(),
    flagged_lines(flagged_line_rules()),
    imports(
        manifests::manifest_paths,
        manifests::analyze_manifests,
        resolution::resolve_imports,
        entry_points::discover,
    ),
    frameworks(none),
    hazards(none),
);
