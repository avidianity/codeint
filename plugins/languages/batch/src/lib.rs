#![forbid(unsafe_code)]

mod commands;
mod flagged;
mod functions;
mod hazards;
mod lexer;
mod script_binaries;
mod source_set;

use codeint_model::language::{FileModel, LowerError, Token, TokenKind};
use codeint_model::scan::{count_source_lines, project_tokens_with_spans};
use codeint_model::{
    LoweredFileModel, ProjectPolicy, RepoPath, ScriptBinaryInvocation, has_extension_ci,
    token_text_hash,
};

use crate::lexer::{BatchToken, BatchTokenKind};

pub use flagged::{BATCH_FLAGGED_RULES, flagged_line_rules};
pub use hazards::{BATCH_HAZARD_RULES, hazard_line_rules};

pub struct Batch;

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

impl ProjectPolicy for Batch {
    fn file_script_binaries(&self, path: &RepoPath, text: &str) -> Vec<ScriptBinaryInvocation> {
        script_binaries::extract(path, text)
    }
}

fn lower_batch_with_spans(
    _plugin: &Batch,
    path: &RepoPath,
    text: &str,
    _dialect: Option<&str>,
) -> Result<LoweredFileModel, codeint_model::LowerError> {
    let path_str = path.as_str();
    if !is_supported_path(path_str) {
        return Err(codeint_model::LowerError::UnsupportedFile {
            message: format!("{path_str} is not a Windows Batch source file"),
        });
    }
    lower_file_with_spans(path_str, text).map_err(codeint_model::LowerError::from)
}

fn lower_file_with_spans(path: &str, text: &str) -> Result<LoweredFileModel, LowerError> {
    let lexed = lexer::scan(text)?;
    let parsed = commands::parse_commands(&lexed.tokens);
    let extracted = functions::extract(&lexed.tokens, &lexed.code_lines);
    let (tokens, function_token_spans) =
        project_tokens_with_spans(&lexed.tokens, &extracted.raw_token_spans, |_, raw, out| {
            if let Some(tok) = to_duplication_token(raw) {
                out.push(tok);
            }
        });
    let source_set = source_set::classify(path, &lexed.header_comments);
    let model = FileModel {
        source_lines: count_source_lines(lexed.code_lines.len())?,
        functions: extracted.functions,
        tokens,
        flagged_lines: flagged::evaluate(&lexed.tokens, &parsed, &lexed.code_lines),
        hazard_lines: hazards::evaluate(
            &lexed.tokens,
            &parsed,
            &lexed.code_lines,
            &lexed.double_colon_in_block_lines,
        ),
        ..codeint_model::empty_file_model(source_set)
    };
    Ok(LoweredFileModel {
        model,
        function_token_spans,
    })
}

pub(crate) fn is_supported_path(path: &str) -> bool {
    has_extension_ci(path, &["bat", "cmd"])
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

fn classify_word_token(tok: &BatchToken) -> TokenKind {
    if (tok.is_fully_quoted && !tok.has_var_expansion())
        || (!tok.has_quotes && is_integer_literal(&tok.text))
    {
        return TokenKind::Literal;
    }
    if !tok.has_quotes && (is_batch_switch(&tok.text) || is_batch_keyword(&tok.text)) {
        return TokenKind::Other;
    }
    TokenKind::Identifier
}

fn classify_token_kind(tok: &BatchToken) -> TokenKind {
    match tok.kind {
        BatchTokenKind::Operator | BatchTokenKind::Redirect | BatchTokenKind::Newline => {
            TokenKind::Other
        }
        BatchTokenKind::Label => TokenKind::Identifier,
        BatchTokenKind::Word => classify_word_token(tok),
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
    let lower = text.to_ascii_lowercase();
    BATCH_KEYWORDS.binary_search(&lower.as_str()).is_ok()
}
