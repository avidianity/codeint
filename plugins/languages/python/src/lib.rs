#![forbid(unsafe_code)]

mod dependencies;
mod entry_points;
mod frameworks;
mod functions;
mod imports;
mod lexer;
mod resolution;
mod rules;
mod source_set;
mod stdlib;
mod workspaces;

use codeint_model::language::{FileModel, ImportEdge, Token, TokenKind};
use codeint_model::scan::CoreReferenceRanges;
use codeint_model::token_text_hash;

use crate::entry_points::discover as discover_entry_points;
use crate::resolution::{find_python_manifests, resolve_with_profiles};

pub use rules::flagged_line_rules;

pub struct Python;

pub fn lower_with_spans_and_type_only_imports(
    path: &codeint_model::RepoPath,
    text: &str,
) -> Result<(codeint_model::LoweredFileModel, Vec<ImportEdge>), codeint_model::LowerError> {
    if !path.as_str().ends_with(".py") {
        return Err(codeint_model::LowerError::UnsupportedFile {
            message: format!("{} is not a Python file", path.as_str()),
        });
    }
    lower_python_with_spans_and_type_only_imports(path.as_str(), text)
}

pub fn lower_with_type_only_imports(
    path: &codeint_model::RepoPath,
    text: &str,
) -> Result<(FileModel, Vec<ImportEdge>), codeint_model::LowerError> {
    lower_with_spans_and_type_only_imports(path, text)
        .map(|(lowered, type_only)| (lowered.model, type_only))
}

fn lower_python_with_spans(
    path: &str,
    text: &str,
) -> Result<codeint_model::LoweredFileModel, codeint_model::LowerError> {
    lower_python_with_spans_and_type_only_imports(path, text).map(|(lowered, _)| lowered)
}

fn lower_python_with_spans_and_type_only_imports(
    path: &str,
    text: &str,
) -> Result<(codeint_model::LoweredFileModel, Vec<ImportEdge>), codeint_model::LowerError> {
    let lexed = lexer::scan(text).map_err(codeint_model::LowerError::from)?;
    let scanned = imports::scan_imports(&lexed.tokens, &lexed.logical_lines);
    let tokens = lexed
        .tokens
        .iter()
        .enumerate()
        .map(|(idx, tok)| Token {
            kind: if scanned.marked_indices.contains(&idx) {
                TokenKind::ImportOrExport
            } else {
                tok.token_kind
            },
            text_hash: token_text_hash(&tok.text),
            line: tok.line,
        })
        .collect();
    let source_lines =
        u32::try_from(lexed.code_lines.len()).map_err(|_| codeint_model::LowerError::TooLarge)?;
    let is_tooling_file = source_set::is_tooling_file(path, &scanned.runtime);
    let (functions, function_token_spans) =
        functions::extract_with_spans(&lexed.tokens, &lexed.logical_lines, &lexed.code_lines);
    Ok((
        codeint_model::LoweredFileModel {
            model: FileModel {
                functions,
                flagged_lines: rules::evaluate(
                    &lexed.tokens,
                    &lexed.logical_lines,
                    &lexed.code_lines,
                ),
                runtime_imports: scanned.runtime.into_iter().map(Into::into).collect(),
                tokens,
                source_lines,
                is_tooling_file,
                ..codeint_model::empty_file_model(source_set::classify(
                    path,
                    &lexed.header_comments,
                ))
            },
            function_token_spans,
        },
        scanned.type_only.into_iter().map(Into::into).collect(),
    ))
}

const PYTHON_RANGES: CoreReferenceRanges = CoreReferenceRanges::new(
    (0.239, 0.717),
    (0.249, 0.637),
    (0.000, 0.011),
    (0.011, 0.220),
    Some((0.000, 0.492)),
);

codeint_model::impl_builtin_language_plugin!(
    Python,
    ["py"],
    lower_ext_spans(lower_python_with_spans, ".py", "Python"),
    PYTHON_RANGES.build_calibrated("100 Python repositories"),
    flagged_lines(flagged_line_rules()),
    imports(
        find_python_manifests,
        workspaces::analyze_manifests,
        resolve_with_profiles,
        discover_entry_points,
    ),
    frameworks(frameworks),
    hazards(none),
);
