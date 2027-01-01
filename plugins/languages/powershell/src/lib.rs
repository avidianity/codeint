#![forbid(unsafe_code)]

mod entry_points;
mod flagged;
mod functions;
mod hazards;
mod imports;
mod lexer;
mod manifest;
mod resolution;
mod script_binaries;
mod source_set;
mod test_counts;

use std::collections::BTreeSet;

use codeint_model::language::{FileModel, LowerError, Token, TokenKind};
use codeint_model::{
    LoweredFileModel, ProjectPolicy, RepoPath, ScriptBinaryInvocation, TestCounts, TokenRange,
    path_file_name, token_text_hash,
};

use crate::lexer::{PsToken, PsTokenKind};

pub use flagged::{POWERSHELL_FLAGGED_RULE_CATALOG, POWERSHELL_FLAGGED_RULES, flagged_line_rules};
pub use hazards::{POWERSHELL_HAZARD_RULE_CATALOG, POWERSHELL_HAZARD_RULES, hazard_line_rules};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleEntry {
    pub key: &'static str,
    pub description: &'static str,
}

const POWERSHELL_KEYWORDS: &[&str] = &[
    "begin",
    "break",
    "catch",
    "class",
    "clean",
    "configuration",
    "continue",
    "data",
    "do",
    "dynamicparam",
    "else",
    "elseif",
    "end",
    "enum",
    "exit",
    "filter",
    "finally",
    "for",
    "foreach",
    "function",
    "hidden",
    "if",
    "in",
    "inlinescript",
    "parallel",
    "param",
    "process",
    "return",
    "sequence",
    "static",
    "switch",
    "throw",
    "trap",
    "try",
    "until",
    "using",
    "while",
    "workflow",
];

pub struct PowerShell;

impl ProjectPolicy for PowerShell {
    fn file_script_binaries(&self, path: &RepoPath, text: &str) -> Vec<ScriptBinaryInvocation> {
        script_binaries::extract(path, text)
    }

    fn count_tests(&self, path: &RepoPath, text: &str) -> Option<TestCounts> {
        test_counts::count(path.as_str(), text)
    }
}

fn lower_powershell_with_spans(
    _plugin: &PowerShell,
    path: &RepoPath,
    text: &str,
    _dialect: Option<&str>,
) -> Result<LoweredFileModel, codeint_model::LowerError> {
    lower_file_with_spans(path.as_str(), text).map_err(codeint_model::LowerError::from)
}

codeint_model::impl_builtin_language_plugin!(
    PowerShell,
    ["ps1", "psm1"],
    lower_spans(lower_powershell_with_spans),
    Vec::new(),
    flagged_lines(flagged_line_rules()),
    imports(
        manifest::manifest_paths,
        manifest::analyze_manifests,
        resolution::resolve_imports,
        entry_points::discover,
    ),
    frameworks(none),
    hazards(POWERSHELL_HAZARD_RULES),
);

fn lower_file_with_spans(path: &str, text: &str) -> Result<LoweredFileModel, LowerError> {
    if !is_supported_path(path) {
        return Err(LowerError::UnsupportedFile(format!(
            "{path} is not a PowerShell source file"
        )));
    }
    let lexed = lexer::scan(text)?;
    let source_lines = u32::try_from(lexed.code_lines.len()).map_err(|_| LowerError::TooLarge)?;
    let scanned_imports = imports::scan(&lexed.tokens, &lexed.requires_directives);
    let extracted = functions::extract(&lexed.tokens, &lexed.code_lines);
    let program_start = is_ps1_path(path)
        && extracted.has_top_level_executable_code(&lexed.tokens, &scanned_imports.marked_indices);
    let (tokens, function_token_spans) = project_duplication_tokens(
        &lexed.tokens,
        &extracted.raw_token_spans,
        &scanned_imports.marked_indices,
    );
    let source_set = source_set::classify(path, &lexed.header_comments);
    Ok(LoweredFileModel {
        model: FileModel {
            flagged_lines: flagged::evaluate(&lexed.tokens, &lexed.code_lines),
            hazard_lines: hazards::evaluate(&lexed.tokens, &lexed.code_lines),
            tokens,
            functions: extracted.functions,
            source_lines,
            runtime_imports: scanned_imports.runtime,
            program_start,
            is_tooling_file: source_set::is_tooling_file(path),
            ..codeint_model::empty_file_model(source_set)
        },
        function_token_spans,
    })
}

fn project_duplication_tokens(
    raw_tokens: &[PsToken],
    raw_spans: &[Option<(usize, usize)>],
    import_export_indices: &BTreeSet<usize>,
) -> (Vec<Token>, Vec<Option<TokenRange>>) {
    let mut lowered = Vec::new();
    let mut offsets = Vec::with_capacity(raw_tokens.len() + 1);
    for (idx, raw) in raw_tokens.iter().enumerate() {
        offsets.push(lowered.len());
        let is_import_or_export = import_export_indices.contains(&idx);
        append_single_duplication_token(raw, is_import_or_export, &mut lowered);
    }
    offsets.push(lowered.len());
    let spans = raw_spans
        .iter()
        .map(|entry| {
            entry.map(|(from, to)| TokenRange {
                start: offsets[from],
                end: offsets[to],
            })
        })
        .collect();
    (lowered, spans)
}

pub(crate) fn is_supported_path(path: &str) -> bool {
    let file_name = path_file_name(path);
    matches!(
        file_name.rsplit_once('.'),
        Some((stem, ext))
            if !stem.is_empty()
                && (ext.eq_ignore_ascii_case("ps1") || ext.eq_ignore_ascii_case("psm1"))
    )
}

fn is_ps1_path(path: &str) -> bool {
    let file_name = path_file_name(path);
    matches!(
        file_name.rsplit_once('.'),
        Some((stem, ext)) if !stem.is_empty() && ext.eq_ignore_ascii_case("ps1")
    )
}

fn append_single_duplication_token(tok: &PsToken, is_import_or_export: bool, out: &mut Vec<Token>) {
    if tok.is_newline() {
        return;
    }
    let (kind, hash_text) = classify_duplication_token(tok);
    let kind = if is_import_or_export {
        TokenKind::ImportOrExport
    } else {
        kind
    };
    out.push(Token {
        kind,
        text_hash: token_text_hash(&hash_text),
        line: tok.line,
    });
    for sub in &tok.sub_tokens {
        for nested in sub {
            append_single_duplication_token(nested, is_import_or_export, out);
        }
    }
}

fn classify_duplication_token(tok: &PsToken) -> (TokenKind, String) {
    match tok.kind {
        PsTokenKind::Operator | PsTokenKind::DashWord => {
            (TokenKind::Other, tok.text.to_ascii_lowercase())
        }
        PsTokenKind::Number => (TokenKind::Literal, tok.text.to_ascii_lowercase()),
        PsTokenKind::String => {
            if tok.has_interpolation {
                (TokenKind::Identifier, tok.text.clone())
            } else {
                (TokenKind::Literal, tok.text.clone())
            }
        }
        PsTokenKind::Variable => {
            if is_literal_variable(&tok.text) {
                (TokenKind::Literal, tok.text.to_ascii_lowercase())
            } else {
                (TokenKind::Identifier, tok.text.to_ascii_lowercase())
            }
        }
        PsTokenKind::Word => {
            if !tok.has_escape && is_powershell_keyword(&tok.text) {
                (TokenKind::Other, tok.text.to_ascii_lowercase())
            } else {
                (TokenKind::Identifier, tok.text.to_ascii_lowercase())
            }
        }
        PsTokenKind::Newline => (TokenKind::Other, tok.text.clone()),
    }
}

fn is_literal_variable(text: &str) -> bool {
    text.eq_ignore_ascii_case("$true")
        || text.eq_ignore_ascii_case("$false")
        || text.eq_ignore_ascii_case("$null")
}

fn is_powershell_keyword(word: &str) -> bool {
    POWERSHELL_KEYWORDS
        .iter()
        .any(|kw| word.eq_ignore_ascii_case(kw))
}
