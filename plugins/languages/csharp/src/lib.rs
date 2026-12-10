#![forbid(unsafe_code)]

mod entry_points;
mod frameworks;
mod functions;
mod imports;
mod lexer;
mod manifests;
mod resolution;
mod rules;
mod source_set;

use codeint_model::scan::CoreReferenceRanges;
use codeint_model::{FileModel, Token, TokenKind, token_text_hash};

use crate::lexer::CSharpKind;

pub use rules::flagged_line_rules;

pub fn project_ownership_roots(manifests: &[codeint_model::Manifest]) -> Vec<(String, bool)> {
    manifests::project_ownership_roots(manifests)
}

pub fn is_file_in_test_project(path: &str, project_roots: &[(String, bool)]) -> bool {
    manifests::is_file_in_test_project(path, project_roots)
}

pub struct CSharp;

fn lower_csharp(path: &str, text: &str) -> Result<FileModel, codeint_model::LowerError> {
    let lexed = lexer::scan(text).map_err(codeint_model::LowerError::from)?;
    let source_lines =
        u32::try_from(lexed.code_lines.len()).map_err(|_| codeint_model::LowerError::TooLarge)?;
    let using_scan = imports::scan(&lexed.tokens);
    let source_set = source_set::classify(path, &lexed.header_comments, &lexed.tokens);
    let extracted = functions::extract(&lexed.tokens, &lexed.code_lines)?;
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

const CSHARP_CALIBRATION_SOURCE: &str = "codeint stratified panel of 100 C# repositories, ADR 0048, eval/panels.json, 2026-12-10, commit 667a53b6b3d9";

const CSHARP_RANGES: CoreReferenceRanges = CoreReferenceRanges::new(
    (0.118, 0.704),
    (0.116, 0.578),
    (0.001, 0.010),
    (0.033, 0.276),
    Some((0.000, 0.302)),
);

codeint_model::impl_builtin_language_plugin!(
    CSharp,
    ["cs"],
    lower_ext(lower_csharp, ".cs", "C#"),
    CSHARP_RANGES.build(CSHARP_CALIBRATION_SOURCE),
    flagged_lines(flagged_line_rules()),
    imports(
        manifests::manifest_paths,
        manifests::analyze_manifests,
        resolution::resolve_imports,
        entry_points::discover,
    ),
    frameworks(frameworks),
    hazards(none),
);
