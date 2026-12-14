#![forbid(unsafe_code)]

mod imports;
mod lexer;
mod parser;
mod sfc;
mod source_set;

use codeint_model::language::{FileModel, ImportEdge, ImportKind, ImportScope, LowerError};
use codeint_model::{RepoPath, path_file_name};

pub use parser::{CSS_FLAGGED_RULES, flagged_line_rules};

pub struct Css;

fn lower_css(
    _plugin: &Css,
    path: &RepoPath,
    text: &str,
    _dialect: Option<&str>,
) -> Result<FileModel, codeint_model::LowerError> {
    lower_file(path.as_str(), text).map_err(codeint_model::LowerError::from)
}

codeint_model::impl_builtin_language_plugin!(
    Css,
    ["css", "scss", "less"],
    lower_css,
    Vec::new(),
    flagged_lines(CSS_FLAGGED_RULES.iter()),
    imports(
        imports::manifest_paths,
        imports::analyze_manifests,
        imports::resolve_imports,
        imports::entry_points,
    ),
    frameworks(none),
    hazards(none),
);

pub fn is_embedded_style_host(path: &RepoPath) -> bool {
    sfc::is_sfc(path.as_str())
}

pub fn lower_embedded_styles(
    path: &RepoPath,
    text: &str,
) -> Result<Option<FileModel>, codeint_model::LowerError> {
    if !sfc::is_sfc(path.as_str()) {
        return Ok(None);
    }
    let model = lower_sfc_styles(path.as_str(), text).map_err(codeint_model::LowerError::from)?;
    if model.source_lines == 0 && model.runtime_imports.is_empty() {
        return Ok(None);
    }
    Ok(Some(model))
}

fn lower_file(path: &str, text: &str) -> Result<FileModel, LowerError> {
    if sfc::is_sfc(path) {
        return lower_sfc_styles(path, text);
    }
    let Some(allow_line_comments) = stylesheet_line_comment_mode(path) else {
        return Err(LowerError::UnsupportedFile(format!(
            "{path} is not a CSS, SCSS, or Less source file"
        )));
    };
    let lexed = lexer::scan(text, 0, allow_line_comments)?;
    let source_lines = u32::try_from(lexed.code_lines.len()).map_err(|_| LowerError::TooLarge)?;
    let parsed = parser::parse(&lexed.tokens, &lexed.code_lines);
    let source_set = source_set::classify(path, &lexed.header_comments);
    Ok(FileModel {
        flagged_lines: parsed.flagged_lines,
        tokens: parsed.tokens,
        functions: parsed.functions,
        runtime_imports: parsed.runtime_imports,
        source_lines,
        ..codeint_model::empty_file_model(source_set)
    })
}

fn lower_sfc_styles(path: &str, text: &str) -> Result<FileModel, LowerError> {
    let extracted = sfc::extract_styles(path, text)?;
    let mut header_comments = extracted.header_comments;
    let mut functions = Vec::new();
    let mut tokens = Vec::new();
    let mut flagged_lines = Vec::new();
    let mut runtime_imports = Vec::new();
    let mut total_source_lines = 0u32;

    for block in extracted.blocks {
        if let Some(src) = block.src
            && !src.trim().is_empty()
        {
            runtime_imports.push(ImportEdge {
                specifier: src.trim().to_owned(),
                kind: ImportKind::Unknown,
                scope: ImportScope::File,
            });
        }
        let allow_line_comments = match block.lang {
            sfc::StyleLang::Css => false,
            sfc::StyleLang::Scss | sfc::StyleLang::Less => true,
            sfc::StyleLang::Unsupported => continue,
        };
        if block.body.trim().is_empty() {
            continue;
        }
        let line_offset = block.start_line.saturating_sub(1);
        let lexed = lexer::scan(block.body, line_offset, allow_line_comments)?;
        header_comments.extend(lexed.header_comments);
        let block_lines =
            u32::try_from(lexed.code_lines.len()).map_err(|_| LowerError::TooLarge)?;
        total_source_lines = total_source_lines
            .checked_add(block_lines)
            .ok_or(LowerError::TooLarge)?;
        let parsed = parser::parse(&lexed.tokens, &lexed.code_lines);
        functions.extend(parsed.functions);
        tokens.extend(parsed.tokens);
        flagged_lines.extend(parsed.flagged_lines);
        runtime_imports.extend(parsed.runtime_imports);
    }

    functions.sort_by_key(|f| (f.line, f.end_line));
    tokens.sort_by_key(|t| t.line);
    flagged_lines
        .sort_by(|left, right| left.line.cmp(&right.line).then(left.rule.cmp(&right.rule)));
    flagged_lines.dedup();
    let source_set = source_set::classify(path, &header_comments);
    let has_content = total_source_lines > 0 || !runtime_imports.is_empty();
    Ok(FileModel {
        flagged_lines,
        tokens,
        functions,
        runtime_imports,
        source_lines: total_source_lines,
        program_start: has_content,
        ..codeint_model::empty_file_model(source_set)
    })
}

fn stylesheet_line_comment_mode(path: &str) -> Option<bool> {
    let file_name = path_file_name(path);
    match file_name.rsplit_once('.') {
        Some((stem, "css")) if !stem.is_empty() => Some(false),
        Some((stem, "scss" | "less")) if !stem.is_empty() => Some(true),
        _ => None,
    }
}
