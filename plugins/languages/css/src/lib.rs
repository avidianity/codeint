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

fn lower_css_with_spans(
    _plugin: &Css,
    path: &RepoPath,
    text: &str,
    _dialect: Option<&str>,
) -> Result<codeint_model::LoweredFileModel, codeint_model::LowerError> {
    let model = lower_file(path.as_str(), text).map_err(codeint_model::LowerError::from)?;
    Ok(codeint_model::LoweredFileModel {
        model,
        function_token_spans: Vec::new(),
    })
}

codeint_model::impl_builtin_language_plugin!(
    Css,
    ["css", "scss", "less"],
    lower_spans(lower_css_with_spans),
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

#[derive(Default)]
struct SfcStyleAccumulator {
    header_comments: Vec<String>,
    functions: Vec<codeint_model::language::Function>,
    tokens: Vec<codeint_model::Token>,
    flagged_lines: Vec<codeint_model::language::FlaggedLine>,
    runtime_imports: Vec<ImportEdge>,
    total_source_lines: u32,
}

impl SfcStyleAccumulator {
    fn absorb_block(&mut self, block: sfc::StyleBlock<'_>) -> Result<(), LowerError> {
        if let Some(src) = block
            .src
            .as_deref()
            .map(str::trim)
            .filter(|src| !src.is_empty())
        {
            self.runtime_imports.push(ImportEdge {
                specifier: src.to_owned(),
                kind: ImportKind::Unknown,
                scope: ImportScope::File,
            });
        }
        let Some(allow_line_comments) = style_lang_line_comments(block.lang) else {
            return Ok(());
        };
        if block.body.trim().is_empty() {
            return Ok(());
        }
        let line_offset = block.start_line.saturating_sub(1);
        let lexed = lexer::scan(block.body, line_offset, allow_line_comments)?;
        self.header_comments.extend(lexed.header_comments);
        let block_lines =
            u32::try_from(lexed.code_lines.len()).map_err(|_| LowerError::TooLarge)?;
        self.total_source_lines = self
            .total_source_lines
            .checked_add(block_lines)
            .ok_or(LowerError::TooLarge)?;
        let parsed = parser::parse(&lexed.tokens, &lexed.code_lines);
        self.functions.extend(parsed.functions);
        self.tokens.extend(parsed.tokens);
        self.flagged_lines.extend(parsed.flagged_lines);
        self.runtime_imports.extend(parsed.runtime_imports);
        Ok(())
    }
}

fn style_lang_line_comments(lang: sfc::StyleLang) -> Option<bool> {
    match lang {
        sfc::StyleLang::Css => Some(false),
        sfc::StyleLang::Scss | sfc::StyleLang::Less => Some(true),
        sfc::StyleLang::Unsupported => None,
    }
}

fn lower_sfc_styles(path: &str, text: &str) -> Result<FileModel, LowerError> {
    let extracted = sfc::extract_styles(path, text)?;
    let mut acc = SfcStyleAccumulator {
        header_comments: extracted.header_comments,
        ..SfcStyleAccumulator::default()
    };
    for block in extracted.blocks {
        acc.absorb_block(block)?;
    }
    acc.functions.sort_by_key(|f| (f.line, f.end_line));
    acc.tokens.sort_by_key(|t| t.line);
    acc.flagged_lines
        .sort_by(|left, right| left.line.cmp(&right.line).then(left.rule.cmp(&right.rule)));
    acc.flagged_lines.dedup();
    let source_set = source_set::classify(path, &acc.header_comments);
    let has_content = acc.total_source_lines > 0 || !acc.runtime_imports.is_empty();
    Ok(FileModel {
        flagged_lines: acc.flagged_lines,
        tokens: acc.tokens,
        functions: acc.functions,
        runtime_imports: acc.runtime_imports,
        source_lines: acc.total_source_lines,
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
