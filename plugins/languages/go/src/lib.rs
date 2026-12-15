#![forbid(unsafe_code)]

mod dependencies;
mod entry_points;
mod functions;
mod go_mod;
mod imports;
mod lexer;
mod resolution;
mod rules;
mod source_set;
mod workspaces;

use std::collections::BTreeSet;

use codeint_model::language::{FileModel, LowerError, Token, TokenKind};
use codeint_model::scan::CoreReferenceRanges;
use codeint_model::{LoweredFileModel, TokenRange, token_text_hash};

use crate::lexer::{GoKind, GoToken};

pub use rules::flagged_line_rules;

pub struct Go;

fn lower_file_with_spans(path: &str, text: &str) -> Result<LoweredFileModel, LowerError> {
    if !path.ends_with(".go") {
        return Err(LowerError::UnsupportedFile(format!(
            "{path} is not a Go source file"
        )));
    }
    let scanned = lexer::scan(text)?;
    let source_lines = u32::try_from(scanned.code_lines.len()).map_err(|_| LowerError::TooLarge)?;
    let scanned_imports = imports::scan(&scanned.tokens);
    let extracted = functions::extract(&scanned.tokens, &scanned.code_lines);
    let flagged_lines = rules::evaluate(&scanned.tokens, &extracted.spans, &scanned.code_lines);
    let (tokens, raw_to_model) =
        build_duplication_tokens(&scanned.tokens, &scanned_imports.marked_indices);
    let function_token_spans = extracted
        .spans
        .iter()
        .map(|span| {
            Some(TokenRange {
                start: raw_to_model[span.func_idx],
                end: raw_to_model[span.body_close + 1],
            })
        })
        .collect();
    let source_set = source_set::classify(path, &scanned.header_line_comments);
    Ok(LoweredFileModel {
        model: FileModel {
            runtime_imports: scanned_imports
                .specifiers
                .into_iter()
                .map(Into::into)
                .collect(),
            flagged_lines,
            tokens,
            functions: extracted.functions,
            source_lines,
            program_start: scanned_imports.is_package_main,
            ..codeint_model::empty_file_model(source_set)
        },
        function_token_spans,
    })
}

fn build_duplication_tokens(
    raw: &[GoToken],
    import_indices: &BTreeSet<usize>,
) -> (Vec<Token>, Vec<usize>) {
    let mut tokens = Vec::with_capacity(raw.len());
    let mut raw_to_model = Vec::with_capacity(raw.len() + 1);
    for (idx, tok) in raw.iter().enumerate() {
        raw_to_model.push(tokens.len());
        if tok.kind == GoKind::AutoSemi {
            continue;
        }
        let kind = if import_indices.contains(&idx) {
            TokenKind::ImportOrExport
        } else if tok.kind == GoKind::Ident {
            TokenKind::Identifier
        } else if matches!(
            tok.kind,
            GoKind::StringLit | GoKind::RuneLit | GoKind::NumberLit
        ) {
            TokenKind::Literal
        } else {
            TokenKind::Other
        };
        tokens.push(Token {
            kind,
            text_hash: token_text_hash(&tok.text),
            line: tok.line,
        });
    }
    raw_to_model.push(tokens.len());
    (tokens, raw_to_model)
}

fn lower_go_with_spans(
    _plugin: &Go,
    path: &codeint_model::RepoPath,
    text: &str,
    _dialect: Option<&str>,
) -> Result<LoweredFileModel, codeint_model::LowerError> {
    lower_file_with_spans(path.as_str(), text).map_err(codeint_model::LowerError::from)
}

const GO_RANGES: CoreReferenceRanges = CoreReferenceRanges::new(
    (0.304, 0.746),
    (0.306, 0.671),
    (0.000, 0.004),
    (0.034, 0.286),
    Some((0.000, 0.000)),
);

codeint_model::impl_builtin_language_plugin!(
    Go,
    ["go"],
    lower_spans(lower_go_with_spans),
    GO_RANGES.build_calibrated("100 Go repositories"),
    flagged_lines(flagged_line_rules()),
    imports(
        resolution::find_go_mods,
        workspaces::analyze_manifests,
        |paths, manifests, requests, _| resolution::resolve_all(paths, manifests, requests, &[]),
        entry_points::discover,
    ),
    frameworks(none),
    hazards(none),
);

impl codeint_model::ProjectPolicy for Go {
    fn catalog_override_facts(
        &self,
        manifests: &[codeint_model::Manifest],
    ) -> codeint_model::CatalogOverrideFacts {
        dependencies::extract_catalog_override_facts(manifests)
    }
}
