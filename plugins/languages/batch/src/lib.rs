#![forbid(unsafe_code)]

mod commands;
mod flagged;
mod functions;
mod hazards;
mod lexer;
mod script_binaries;
mod source_set;

use codeint_model::language::{LowerError, Token, TokenKind};
use codeint_model::{TokenRange, path_file_name, token_text_hash};

use crate::lexer::{BatchToken, BatchTokenKind};

pub use flagged::{BATCH_FLAGGED_RULES, flagged_line_rules};
pub use hazards::{BATCH_HAZARD_RULES, hazard_line_rules};

const BATCH_KEYWORDS: &[&str] = &[
    "assoc",
    "break",
    "call",
    "cd",
    "chdir",
    "cls",
    "cmdextversion",
    "color",
    "copy",
    "date",
    "defined",
    "del",
    "dir",
    "do",
    "echo",
    "else",
    "endlocal",
    "equ",
    "erase",
    "errorlevel",
    "exist",
    "exit",
    "for",
    "ftype",
    "geq",
    "goto",
    "gtr",
    "if",
    "in",
    "leq",
    "lss",
    "md",
    "mkdir",
    "mklink",
    "move",
    "neq",
    "not",
    "path",
    "pause",
    "popd",
    "prompt",
    "pushd",
    "rd",
    "ren",
    "rename",
    "rmdir",
    "set",
    "setlocal",
    "shift",
    "start",
    "time",
    "title",
    "type",
    "ver",
    "verify",
    "vol",
];

pub struct Batch;

impl codeint_model::ProjectPolicy for Batch {
    fn file_script_binaries(
        &self,
        path: &codeint_model::RepoPath,
        text: &str,
    ) -> Vec<codeint_model::ScriptBinaryInvocation> {
        script_binaries::extract(path, text)
    }
}

fn lower_batch_with_spans(
    _plugin: &Batch,
    path: &codeint_model::RepoPath,
    text: &str,
    _dialect: Option<&str>,
) -> Result<codeint_model::LoweredFileModel, codeint_model::LowerError> {
    lower_file_with_spans(path.as_str(), text).map_err(codeint_model::LowerError::from)
}

codeint_model::impl_builtin_language_plugin!(
    Batch,
    ["bat", "cmd"],
    lower_spans(lower_batch_with_spans),
    Vec::new(),
    flagged_lines(flagged_line_rules()),
    imports(none),
    frameworks(none),
    hazards(BATCH_HAZARD_RULES),
);

fn lower_file_with_spans(
    path: &str,
    text: &str,
) -> Result<codeint_model::LoweredFileModel, LowerError> {
    if !is_supported_path(path) {
        return Err(LowerError::UnsupportedFile(format!(
            "{path} is not a Windows Batch source file"
        )));
    }
    let lexed = lexer::scan(text)?;
    let source_lines = u32::try_from(lexed.code_lines.len()).map_err(|_| LowerError::TooLarge)?;
    let extracted = functions::extract(&lexed.tokens, &lexed.code_lines);
    let flagged_lines = flagged::evaluate(&lexed.tokens, &lexed.code_lines);
    let hazard_lines = hazards::evaluate(
        &lexed.tokens,
        &lexed.code_lines,
        &lexed.double_colon_in_block_lines,
    );

    let (tokens, function_token_spans) =
        build_tokens_and_spans(&lexed.tokens, extracted.raw_token_spans);
    let source_set = source_set::classify(path, &lexed.header_comments);
    let mut model = codeint_model::empty_file_model(source_set);
    model.source_lines = source_lines;
    model.functions = extracted.functions;
    model.tokens = tokens;
    model.flagged_lines = flagged_lines;
    model.hazard_lines = hazard_lines;
    Ok(codeint_model::LoweredFileModel {
        model,
        function_token_spans,
    })
}

fn build_tokens_and_spans(
    raw_tokens: &[BatchToken],
    raw_spans: Vec<Option<(usize, usize)>>,
) -> (Vec<Token>, Vec<Option<TokenRange>>) {
    let mut emitted = Vec::with_capacity(raw_tokens.len());
    let mut offset_map = Vec::with_capacity(raw_tokens.len() + 1);
    for raw in raw_tokens {
        offset_map.push(emitted.len());
        if let Some(tok) = to_duplication_token(raw) {
            emitted.push(tok);
        }
    }
    offset_map.push(emitted.len());
    let spans = raw_spans
        .into_iter()
        .map(|entry| {
            entry.map(|(lo, hi)| TokenRange {
                start: offset_map[lo],
                end: offset_map[hi],
            })
        })
        .collect();
    (emitted, spans)
}

pub(crate) fn is_supported_path(path: &str) -> bool {
    let file_name = path_file_name(path);
    matches!(
        file_name.rsplit_once('.'),
        Some((stem, ext))
            if !stem.is_empty()
                && (ext.eq_ignore_ascii_case("bat") || ext.eq_ignore_ascii_case("cmd"))
    )
}

fn to_duplication_token(tok: &BatchToken) -> Option<Token> {
    if tok.is_newline() {
        return None;
    }
    let kind = classify_token_kind(tok);
    let hash = if kind == TokenKind::Other {
        let lower = tok.text.to_ascii_lowercase();
        token_text_hash(&lower)
    } else {
        token_text_hash(&tok.text)
    };
    Some(Token {
        kind,
        text_hash: hash,
        line: tok.line,
    })
}

fn classify_token_kind(tok: &BatchToken) -> TokenKind {
    match tok.kind {
        BatchTokenKind::Operator | BatchTokenKind::Redirect => TokenKind::Other,
        BatchTokenKind::Label => TokenKind::Identifier,
        BatchTokenKind::Newline => TokenKind::Other,
        BatchTokenKind::Word => {
            if tok.is_fully_quoted && !tok.has_var_expansion() {
                return TokenKind::Literal;
            }
            if !tok.has_quotes && is_integer_literal(&tok.text) {
                return TokenKind::Literal;
            }
            if !tok.has_quotes && (is_batch_switch(&tok.text) || is_batch_keyword(&tok.text)) {
                return TokenKind::Other;
            }
            TokenKind::Identifier
        }
    }
}

fn is_integer_literal(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

fn is_batch_switch(text: &str) -> bool {
    let Some(rest) = text.strip_prefix('/') else {
        return false;
    };
    !rest.is_empty() && rest.len() <= 3 && rest.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn is_batch_keyword(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    BATCH_KEYWORDS.binary_search(&lower.as_str()).is_ok()
}
