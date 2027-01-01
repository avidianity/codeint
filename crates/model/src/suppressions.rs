use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

const NEXT_LINE_PREFIX: &str = "codeint-ignore-next-line";
const FILE_PREFIX: &str = "codeint-ignore-file";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SuppressionKind {
    NextLine,
    File,
}

impl SuppressionKind {
    pub const fn key(self) -> &'static str {
        match self {
            SuppressionKind::NextLine => "next_line",
            SuppressionKind::File => "file",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InlineSuppression {
    pub line: u32,
    pub target_line: Option<u32>,
    pub kind: SuppressionKind,
    pub target: String,
    pub reason: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HashCommentMode {
    None,
    Always,
    Php,
    Shell,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SingleQuoteMode {
    None,
    Backslash,
    Doubled,
    PlainNoEscape,
    RustCharOrLifetime,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DoubleQuoteMode {
    Backslash,
    Doubled,
    BatchNoEscape,
    PowerShell,
    CSharp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BacktickMode {
    None,
    BackslashEscape,
    RawNoEscape,
    PowerShellEscape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CommentSyntax {
    slash_slash: bool,
    dash_dash: bool,
    hash: HashCommentMode,
    block_slash_star: bool,
    nested_slash_star: bool,
    html_comment: bool,
    powershell_block: bool,
    powershell_here_string: bool,
    batch_comments: bool,
    rust_raw_strings: bool,
    dart_raw_strings: bool,
    shell_backslash_escape: bool,
    triple_quotes: bool,
    single_quote: SingleQuoteMode,
    double_quote: DoubleQuoteMode,
    backtick: BacktickMode,
}

const GENERIC_SYNTAX: CommentSyntax = CommentSyntax {
    slash_slash: true,
    dash_dash: true,
    hash: HashCommentMode::Always,
    block_slash_star: true,
    nested_slash_star: false,
    html_comment: true,
    powershell_block: false,
    powershell_here_string: false,
    batch_comments: false,
    rust_raw_strings: true,
    dart_raw_strings: false,
    shell_backslash_escape: false,
    triple_quotes: true,
    single_quote: SingleQuoteMode::Backslash,
    double_quote: DoubleQuoteMode::Backslash,
    backtick: BacktickMode::BackslashEscape,
};

const RUST_SYNTAX: CommentSyntax = CommentSyntax {
    slash_slash: true,
    dash_dash: false,
    hash: HashCommentMode::None,
    block_slash_star: true,
    nested_slash_star: true,
    html_comment: false,
    powershell_block: false,
    powershell_here_string: false,
    batch_comments: false,
    rust_raw_strings: true,
    dart_raw_strings: false,
    shell_backslash_escape: false,
    triple_quotes: false,
    single_quote: SingleQuoteMode::RustCharOrLifetime,
    double_quote: DoubleQuoteMode::Backslash,
    backtick: BacktickMode::None,
};

const JS_TS_SYNTAX: CommentSyntax = CommentSyntax {
    slash_slash: true,
    dash_dash: false,
    hash: HashCommentMode::None,
    block_slash_star: true,
    nested_slash_star: false,
    html_comment: false,
    powershell_block: false,
    powershell_here_string: false,
    batch_comments: false,
    rust_raw_strings: false,
    dart_raw_strings: false,
    shell_backslash_escape: false,
    triple_quotes: false,
    single_quote: SingleQuoteMode::Backslash,
    double_quote: DoubleQuoteMode::Backslash,
    backtick: BacktickMode::BackslashEscape,
};

const SFC_HTML_SYNTAX: CommentSyntax = CommentSyntax {
    html_comment: true,
    ..JS_TS_SYNTAX
};

const GO_SYNTAX: CommentSyntax = CommentSyntax {
    backtick: BacktickMode::RawNoEscape,
    ..JS_TS_SYNTAX
};

const CSS_SYNTAX: CommentSyntax = CommentSyntax {
    slash_slash: false,
    backtick: BacktickMode::None,
    ..JS_TS_SYNTAX
};

const SCSS_LESS_SYNTAX: CommentSyntax = CommentSyntax {
    slash_slash: true,
    ..CSS_SYNTAX
};

const CSHARP_SYNTAX: CommentSyntax = CommentSyntax {
    triple_quotes: true,
    double_quote: DoubleQuoteMode::CSharp,
    backtick: BacktickMode::None,
    ..JS_TS_SYNTAX
};

const DART_SYNTAX: CommentSyntax = CommentSyntax {
    dart_raw_strings: true,
    triple_quotes: true,
    backtick: BacktickMode::None,
    ..JS_TS_SYNTAX
};

const PHP_SYNTAX: CommentSyntax = CommentSyntax {
    hash: HashCommentMode::Php,
    html_comment: true,
    ..JS_TS_SYNTAX
};

const PYTHON_SYNTAX: CommentSyntax = CommentSyntax {
    slash_slash: false,
    dash_dash: false,
    hash: HashCommentMode::Always,
    block_slash_star: false,
    nested_slash_star: false,
    html_comment: false,
    powershell_block: false,
    powershell_here_string: false,
    batch_comments: false,
    rust_raw_strings: false,
    dart_raw_strings: false,
    shell_backslash_escape: false,
    triple_quotes: true,
    single_quote: SingleQuoteMode::Backslash,
    double_quote: DoubleQuoteMode::Backslash,
    backtick: BacktickMode::None,
};

const SHELL_SYNTAX: CommentSyntax = CommentSyntax {
    slash_slash: false,
    dash_dash: false,
    hash: HashCommentMode::Shell,
    block_slash_star: false,
    nested_slash_star: false,
    html_comment: false,
    powershell_block: false,
    powershell_here_string: false,
    batch_comments: false,
    rust_raw_strings: false,
    dart_raw_strings: false,
    shell_backslash_escape: true,
    triple_quotes: false,
    single_quote: SingleQuoteMode::PlainNoEscape,
    double_quote: DoubleQuoteMode::Backslash,
    backtick: BacktickMode::BackslashEscape,
};

const SQL_SYNTAX: CommentSyntax = CommentSyntax {
    slash_slash: false,
    dash_dash: true,
    hash: HashCommentMode::Always,
    block_slash_star: true,
    nested_slash_star: false,
    html_comment: false,
    powershell_block: false,
    powershell_here_string: false,
    batch_comments: false,
    rust_raw_strings: false,
    dart_raw_strings: false,
    shell_backslash_escape: false,
    triple_quotes: false,
    single_quote: SingleQuoteMode::Doubled,
    double_quote: DoubleQuoteMode::Doubled,
    backtick: BacktickMode::RawNoEscape,
};

const POWERSHELL_SYNTAX: CommentSyntax = CommentSyntax {
    slash_slash: false,
    dash_dash: false,
    hash: HashCommentMode::Always,
    block_slash_star: false,
    nested_slash_star: false,
    html_comment: false,
    powershell_block: true,
    powershell_here_string: true,
    batch_comments: false,
    rust_raw_strings: false,
    dart_raw_strings: false,
    shell_backslash_escape: false,
    triple_quotes: false,
    single_quote: SingleQuoteMode::Doubled,
    double_quote: DoubleQuoteMode::PowerShell,
    backtick: BacktickMode::PowerShellEscape,
};

const BATCH_SYNTAX: CommentSyntax = CommentSyntax {
    slash_slash: false,
    dash_dash: false,
    hash: HashCommentMode::None,
    block_slash_star: false,
    nested_slash_star: false,
    html_comment: false,
    powershell_block: false,
    powershell_here_string: false,
    batch_comments: true,
    rust_raw_strings: false,
    dart_raw_strings: false,
    shell_backslash_escape: false,
    triple_quotes: false,
    single_quote: SingleQuoteMode::None,
    double_quote: DoubleQuoteMode::BatchNoEscape,
    backtick: BacktickMode::None,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScanState {
    Code,
    BlockComment(usize),
    HtmlComment,
    PowerShellBlockComment,
    PowerShellHereString(u8),
    DoubledQuote(u8),
    PowerShellDoubleQuote,
    PlainSingleQuote,
    BatchRemContinuation,
    RawString(usize),
    BacktickString,
    TripleQuote { quote: u8, raw: bool },
}

pub fn scan_suppressions(source: &str) -> Vec<InlineSuppression> {
    scan_with_syntax(source, GENERIC_SYNTAX)
}

pub fn scan_suppressions_for_path(path: impl AsRef<str>, source: &str) -> Vec<InlineSuppression> {
    scan_with_syntax(source, syntax_for_path(path.as_ref()))
}

const EXTENSION_SYNTAX_TABLE: &[(&[&str], CommentSyntax)] = &[
    (&["rs"], RUST_SYNTAX),
    (
        &["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"],
        JS_TS_SYNTAX,
    ),
    (
        &["vue", "svelte", "astro", "html", "htm", "xml"],
        SFC_HTML_SYNTAX,
    ),
    (&["go"], GO_SYNTAX),
    (&["css"], CSS_SYNTAX),
    (&["scss", "less"], SCSS_LESS_SYNTAX),
    (&["cs"], CSHARP_SYNTAX),
    (&["dart"], DART_SYNTAX),
    (&["php"], PHP_SYNTAX),
    (&["py", "pyi", "pyw"], PYTHON_SYNTAX),
    (&["sh", "bash", "zsh", "bats"], SHELL_SYNTAX),
    (&["sql"], SQL_SYNTAX),
    (&["ps1", "psm1", "psd1"], POWERSHELL_SYNTAX),
    (&["bat", "cmd"], BATCH_SYNTAX),
];

fn syntax_for_path(path: &str) -> CommentSyntax {
    let file_name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let Some((stem, extension)) = file_name.rsplit_once('.') else {
        return GENERIC_SYNTAX;
    };
    if stem.is_empty() {
        return GENERIC_SYNTAX;
    }
    let lower = extension.to_ascii_lowercase();
    EXTENSION_SYNTAX_TABLE
        .iter()
        .find_map(|(exts, syntax)| exts.contains(&lower.as_str()).then_some(*syntax))
        .unwrap_or(GENERIC_SYNTAX)
}

fn scan_with_syntax(source: &str, syntax: CommentSyntax) -> Vec<InlineSuppression> {
    let mut state = ScanState::Code;
    let mut found = Vec::new();
    for (index, raw_line) in source.lines().enumerate() {
        let Some(line_number) = u32::try_from(index + 1).ok() else {
            break;
        };
        scan_line(raw_line, line_number, syntax, &mut state, &mut found);
    }
    resolve_next_line_targets(&mut found);
    found
}

fn resolve_next_line_targets(suppressions: &mut [InlineSuppression]) {
    let next_line_lines: BTreeSet<u32> = suppressions
        .iter()
        .filter(|entry| entry.kind == SuppressionKind::NextLine)
        .map(|entry| entry.line)
        .collect();
    for entry in suppressions {
        if entry.kind == SuppressionKind::NextLine {
            let mut target = entry.line.saturating_add(1);
            while next_line_lines.contains(&target) {
                target = target.saturating_add(1);
            }
            entry.target_line = Some(target);
        }
    }
}

fn scan_comment_state(
    line: &str,
    bytes: &[u8],
    pos: usize,
    line_number: u32,
    syntax: CommentSyntax,
    state: &mut ScanState,
    found: &mut Vec<InlineSuppression>,
) -> Option<usize> {
    match *state {
        ScanState::BlockComment(depth) => {
            if syntax.nested_slash_star {
                Some(scan_nested_block_comment(
                    line,
                    bytes,
                    pos,
                    depth,
                    line_number,
                    state,
                    found,
                ))
            } else {
                Some(scan_delimited_comment(
                    line,
                    pos,
                    "*/",
                    line_number,
                    state,
                    found,
                ))
            }
        }
        ScanState::HtmlComment => Some(scan_delimited_comment(
            line,
            pos,
            "-->",
            line_number,
            state,
            found,
        )),
        ScanState::PowerShellBlockComment => Some(scan_delimited_comment(
            line,
            pos,
            "#>",
            line_number,
            state,
            found,
        )),
        _ => None,
    }
}

fn scan_string_state(
    bytes: &[u8],
    pos: usize,
    syntax: CommentSyntax,
    state: &mut ScanState,
) -> usize {
    match *state {
        ScanState::PowerShellHereString(quote) => {
            scan_powershell_here_string_end(bytes, pos, quote, state)
        }
        ScanState::DoubledQuote(quote) => {
            scan_doubled_multiline_quote_end(bytes, pos, quote, false, state)
        }
        ScanState::PowerShellDoubleQuote => {
            scan_doubled_multiline_quote_end(bytes, pos, b'"', true, state)
        }
        ScanState::PlainSingleQuote => scan_delimited_quote_end(bytes, pos, b'\'', None, state),
        ScanState::RawString(hashes) => scan_raw_string_end(bytes, pos, hashes, state),
        ScanState::BacktickString => {
            let escape = (syntax.backtick == BacktickMode::BackslashEscape).then_some(b'\\');
            scan_delimited_quote_end(bytes, pos, b'`', escape, state)
        }
        ScanState::TripleQuote { quote, raw } => {
            scan_triple_quote_end(bytes, pos, quote, raw, state)
        }
        _ => bytes.len(),
    }
}

fn scan_line(
    line: &str,
    line_number: u32,
    syntax: CommentSyntax,
    state: &mut ScanState,
    found: &mut Vec<InlineSuppression>,
) {
    let bytes = line.as_bytes();
    if *state == ScanState::BatchRemContinuation {
        record_directive(line, line_number, found);
        if !ends_with_unescaped_caret(bytes) {
            *state = ScanState::Code;
        }
        return;
    }
    if syntax.batch_comments && *state == ScanState::Code {
        scan_batch_line(line, bytes, line_number, state, found);
        return;
    }
    let mut pos = 0;
    while pos < bytes.len() {
        pos = if *state == ScanState::Code {
            scan_code_step(line, bytes, pos, line_number, syntax, state, found)
        } else if let Some(next) =
            scan_comment_state(line, bytes, pos, line_number, syntax, state, found)
        {
            next
        } else {
            scan_string_state(bytes, pos, syntax, state)
        };
    }
}

fn try_scan_batch_comment(
    line: &str,
    bytes: &[u8],
    pos: usize,
    line_number: u32,
    state: &mut ScanState,
    found: &mut Vec<InlineSuppression>,
) -> bool {
    if bytes.get(pos..pos + 2) == Some(b"::") {
        record_directive(&line[pos + 2..], line_number, found);
        return true;
    }
    if let Some(body_start) = batch_rem_body_start(bytes, pos) {
        record_directive(&line[body_start..], line_number, found);
        if ends_with_unescaped_caret(bytes) {
            *state = ScanState::BatchRemContinuation;
        }
        return true;
    }
    false
}

fn step_batch_byte(bytes: &[u8], pos: usize) -> (usize, bool) {
    match bytes[pos] {
        b'"' => (skip_plain_quoted(bytes, pos, b'"'), false),
        b'^' => ((pos + 2).min(bytes.len()), false),
        b'&' | b'|' | b'(' => (pos + 1, true),
        _ => (pos + 1, false),
    }
}

fn scan_batch_line(
    line: &str,
    bytes: &[u8],
    line_number: u32,
    state: &mut ScanState,
    found: &mut Vec<InlineSuppression>,
) {
    let mut pos = 0;
    let mut at_command_start = true;
    while pos < bytes.len() {
        if matches!(bytes[pos], b' ' | b'\t') {
            pos += 1;
            continue;
        }
        if at_command_start && try_scan_batch_comment(line, bytes, pos, line_number, state, found) {
            return;
        }
        let (next_pos, next_cmd_start) = step_batch_byte(bytes, pos);
        pos = next_pos;
        at_command_start = next_cmd_start;
    }
}

fn batch_rem_body_start(bytes: &[u8], pos: usize) -> Option<usize> {
    let mut cursor = pos;
    if bytes.get(cursor) == Some(&b'@') {
        cursor += 1;
        while matches!(bytes.get(cursor), Some(b' ' | b'\t')) {
            cursor += 1;
        }
    }
    let word = bytes.get(cursor..cursor + 3)?;
    if !word.eq_ignore_ascii_case(b"rem") {
        return None;
    }
    let after = cursor + 3;
    if bytes
        .get(after)
        .is_none_or(|byte| matches!(*byte, b' ' | b'\t'))
    {
        Some(after)
    } else {
        None
    }
}

fn ends_with_unescaped_caret(bytes: &[u8]) -> bool {
    let trailing_carets = bytes.iter().rev().take_while(|byte| **byte == b'^').count();
    trailing_carets % 2 == 1
}

fn try_scan_code_comment(
    line: &str,
    bytes: &[u8],
    pos: usize,
    line_number: u32,
    syntax: CommentSyntax,
    state: &mut ScanState,
    found: &mut Vec<InlineSuppression>,
) -> Option<usize> {
    if let Some((body_start, close, next_state)) = delimited_comment_opener(bytes, pos, syntax) {
        if syntax.nested_slash_star && close == "*/" {
            return Some(scan_nested_block_comment(
                line,
                bytes,
                body_start,
                1,
                line_number,
                state,
                found,
            ));
        }
        return Some(consume_delimited_comment(
            line,
            body_start,
            close,
            next_state,
            line_number,
            state,
            found,
        ));
    }
    if let Some(body_start) = line_comment_opener(bytes, pos, syntax) {
        record_directive(&line[body_start..], line_number, found);
        return Some(bytes.len());
    }
    None
}

fn try_scan_dart_raw_string(bytes: &[u8], pos: usize, state: &mut ScanState) -> Option<usize> {
    if bytes[pos] != b'r' || (pos > 0 && is_ident_byte(bytes[pos - 1])) {
        return None;
    }
    let &quote = bytes.get(pos + 1)?;
    if quote != b'"' && quote != b'\'' {
        return None;
    }
    if bytes.get(pos + 2) == Some(&quote) && bytes.get(pos + 3) == Some(&quote) {
        *state = ScanState::TripleQuote { quote, raw: true };
        return Some(pos + 4);
    }
    Some(skip_plain_quoted(bytes, pos + 1, quote))
}

fn try_scan_raw_string_opener(
    bytes: &[u8],
    pos: usize,
    syntax: CommentSyntax,
    state: &mut ScanState,
) -> Option<usize> {
    if syntax.rust_raw_strings
        && let Some((after_opener, hashes)) = raw_string_opener(bytes, pos)
    {
        *state = ScanState::RawString(hashes);
        return Some(after_opener);
    }
    if syntax.dart_raw_strings
        && let Some(next) = try_scan_dart_raw_string(bytes, pos, state)
    {
        return Some(next);
    }
    if syntax.double_quote == DoubleQuoteMode::CSharp
        && bytes[pos] == b'@'
        && bytes.get(pos + 1) == Some(&b'"')
    {
        *state = ScanState::DoubledQuote(b'"');
        return Some(pos + 2);
    }
    None
}

fn try_scan_multiline_string_opener(
    bytes: &[u8],
    pos: usize,
    syntax: CommentSyntax,
    state: &mut ScanState,
) -> Option<usize> {
    if syntax.powershell_here_string
        && let Some(quote) = powershell_here_string_opener(bytes, pos)
    {
        *state = ScanState::PowerShellHereString(quote);
        return Some(bytes.len());
    }
    if let Some(next) = try_scan_raw_string_opener(bytes, pos, syntax, state) {
        return Some(next);
    }
    if syntax.triple_quotes
        && let Some(quote) = triple_quote_opener(bytes, pos)
    {
        *state = ScanState::TripleQuote { quote, raw: false };
        return Some(pos + 3);
    }
    None
}

fn try_scan_code_escape(bytes: &[u8], pos: usize, syntax: CommentSyntax) -> Option<usize> {
    let is_ps_escape = syntax.backtick == BacktickMode::PowerShellEscape && bytes[pos] == b'`';
    let is_shell_escape = syntax.shell_backslash_escape && bytes[pos] == b'\\';
    (is_ps_escape || is_shell_escape).then(|| (pos + 2).min(bytes.len()))
}

fn scan_backtick_opener(pos: usize, mode: BacktickMode, state: &mut ScanState) -> usize {
    if matches!(
        mode,
        BacktickMode::BackslashEscape | BacktickMode::RawNoEscape
    ) {
        *state = ScanState::BacktickString;
    }
    pos + 1
}

fn scan_code_step(
    line: &str,
    bytes: &[u8],
    pos: usize,
    line_number: u32,
    syntax: CommentSyntax,
    state: &mut ScanState,
    found: &mut Vec<InlineSuppression>,
) -> usize {
    if let Some(next) = try_scan_code_escape(bytes, pos, syntax) {
        return next;
    }
    if let Some(next) = try_scan_code_comment(line, bytes, pos, line_number, syntax, state, found) {
        return next;
    }
    if let Some(next) = try_scan_multiline_string_opener(bytes, pos, syntax, state) {
        return next;
    }
    match bytes[pos] {
        b'"' => scan_double_quote_opener(bytes, pos, syntax.double_quote, state),
        b'\'' => scan_single_quote_opener(line, bytes, pos, syntax.single_quote, state),
        b'`' => scan_backtick_opener(pos, syntax.backtick, state),
        _ => pos + 1,
    }
}

fn hash_comment_allowed(bytes: &[u8], pos: usize, mode: HashCommentMode) -> bool {
    match mode {
        HashCommentMode::None => false,
        HashCommentMode::Always => true,
        HashCommentMode::Php => bytes.get(pos + 1) != Some(&b'['),
        HashCommentMode::Shell => {
            pos == 0
                || matches!(
                    bytes[pos - 1],
                    b' ' | b'\t' | b';' | b'|' | b'&' | b'(' | b')'
                )
        }
    }
}

fn line_comment_opener(bytes: &[u8], pos: usize, syntax: CommentSyntax) -> Option<usize> {
    if syntax.slash_slash && bytes.get(pos..pos + 2) == Some(b"//") {
        return Some(pos + 2);
    }
    if syntax.dash_dash && bytes.get(pos..pos + 2) == Some(b"--") {
        return Some(pos + 2);
    }
    if bytes[pos] == b'#' && hash_comment_allowed(bytes, pos, syntax.hash) {
        return Some(pos + 1);
    }
    None
}

fn delimited_comment_opener(
    bytes: &[u8],
    pos: usize,
    syntax: CommentSyntax,
) -> Option<(usize, &'static str, ScanState)> {
    if syntax.block_slash_star && bytes.get(pos..pos + 2) == Some(b"/*") {
        return Some((pos + 2, "*/", ScanState::BlockComment(1)));
    }
    if syntax.html_comment && bytes.get(pos..pos + 4) == Some(b"<!--") {
        return Some((pos + 4, "-->", ScanState::HtmlComment));
    }
    if syntax.powershell_block && bytes.get(pos..pos + 2) == Some(b"<#") {
        return Some((pos + 2, "#>", ScanState::PowerShellBlockComment));
    }
    None
}

fn powershell_here_string_opener(bytes: &[u8], pos: usize) -> Option<u8> {
    if bytes[pos] != b'@' {
        return None;
    }
    let &quote = bytes.get(pos + 1)?;
    if quote != b'"' && quote != b'\'' {
        return None;
    }
    if bytes[pos + 2..]
        .iter()
        .all(|byte| matches!(*byte, b' ' | b'\t'))
    {
        Some(quote)
    } else {
        None
    }
}

fn consume_delimited_comment(
    line: &str,
    body_start: usize,
    close: &'static str,
    next_state: ScanState,
    line_number: u32,
    state: &mut ScanState,
    found: &mut Vec<InlineSuppression>,
) -> usize {
    let rest = &line[body_start..];
    if let Some(end_offset) = rest.find(close) {
        record_directive(&rest[..end_offset], line_number, found);
        return body_start + end_offset + close.len();
    }
    record_directive(rest, line_number, found);
    *state = next_state;
    line.len()
}

fn scan_delimited_comment(
    line: &str,
    pos: usize,
    close: &str,
    line_number: u32,
    state: &mut ScanState,
    found: &mut Vec<InlineSuppression>,
) -> usize {
    let rest = &line[pos..];
    if let Some(end_offset) = rest.find(close) {
        record_directive(&rest[..end_offset], line_number, found);
        *state = ScanState::Code;
        return pos + end_offset + close.len();
    }
    record_directive(rest, line_number, found);
    line.len()
}

fn scan_nested_block_comment(
    line: &str,
    bytes: &[u8],
    pos: usize,
    mut depth: usize,
    line_number: u32,
    state: &mut ScanState,
    found: &mut Vec<InlineSuppression>,
) -> usize {
    let mut cursor = pos;
    while cursor < bytes.len() {
        if bytes.get(cursor..cursor + 2) == Some(b"/*") {
            depth += 1;
            cursor += 2;
            continue;
        }
        if bytes.get(cursor..cursor + 2) == Some(b"*/") {
            depth -= 1;
            if depth == 0 {
                record_directive(&line[pos..cursor], line_number, found);
                *state = ScanState::Code;
                return cursor + 2;
            }
            cursor += 2;
            continue;
        }
        cursor += 1;
    }
    record_directive(&line[pos..], line_number, found);
    *state = ScanState::BlockComment(depth);
    bytes.len()
}

fn raw_string_opener(bytes: &[u8], pos: usize) -> Option<(usize, usize)> {
    if bytes[pos] != b'r' {
        return None;
    }
    let valid_prefix = if pos == 0 {
        true
    } else if matches!(bytes[pos - 1], b'b' | b'c') {
        pos < 2 || !is_ident_byte(bytes[pos - 2])
    } else {
        !is_ident_byte(bytes[pos - 1])
    };
    if !valid_prefix {
        return None;
    }
    let mut cursor = pos + 1;
    while bytes.get(cursor) == Some(&b'#') {
        cursor += 1;
    }
    if bytes.get(cursor) == Some(&b'"') {
        return Some((cursor + 1, cursor - pos - 1));
    }
    None
}

fn is_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn triple_quote_opener(bytes: &[u8], pos: usize) -> Option<u8> {
    let quote = bytes[pos];
    if (quote == b'"' || quote == b'\'')
        && bytes.get(pos + 1) == Some(&quote)
        && bytes.get(pos + 2) == Some(&quote)
    {
        return Some(quote);
    }
    None
}

fn scan_double_quote_opener(
    bytes: &[u8],
    pos: usize,
    mode: DoubleQuoteMode,
    state: &mut ScanState,
) -> usize {
    match mode {
        DoubleQuoteMode::Backslash | DoubleQuoteMode::CSharp => {
            skip_quoted_string(bytes, pos, b'"')
        }
        DoubleQuoteMode::Doubled => {
            *state = ScanState::DoubledQuote(b'"');
            pos + 1
        }
        DoubleQuoteMode::BatchNoEscape => skip_plain_quoted(bytes, pos, b'"'),
        DoubleQuoteMode::PowerShell => {
            *state = ScanState::PowerShellDoubleQuote;
            pos + 1
        }
    }
}

fn scan_single_quote_opener(
    line: &str,
    bytes: &[u8],
    pos: usize,
    mode: SingleQuoteMode,
    state: &mut ScanState,
) -> usize {
    match mode {
        SingleQuoteMode::None => pos + 1,
        SingleQuoteMode::Backslash => skip_single_quoted(bytes, pos),
        SingleQuoteMode::Doubled => {
            *state = ScanState::DoubledQuote(b'\'');
            pos + 1
        }
        SingleQuoteMode::PlainNoEscape => {
            *state = ScanState::PlainSingleQuote;
            pos + 1
        }
        SingleQuoteMode::RustCharOrLifetime => skip_rust_char_literal(line, bytes, pos),
    }
}

fn skip_quoted_string(bytes: &[u8], pos: usize, quote: u8) -> usize {
    crate::scan::find_escaped_delimiter(bytes, pos + 1, quote, Some(b'\\'))
        .map_or(bytes.len(), |end| end + 1)
}

fn skip_plain_quoted(bytes: &[u8], pos: usize, quote: u8) -> usize {
    crate::scan::find_escaped_delimiter(bytes, pos + 1, quote, None)
        .map_or(bytes.len(), |end| end + 1)
}

fn skip_single_quoted(bytes: &[u8], pos: usize) -> usize {
    let mut cursor = pos + 1;
    while cursor < bytes.len() {
        if bytes[cursor] == b'\\' {
            cursor = (cursor + 2).min(bytes.len());
            continue;
        }
        if bytes[cursor] == b'\'' {
            return cursor + 1;
        }
        cursor += 1;
    }
    pos + 1
}

fn skip_rust_char_literal(line: &str, bytes: &[u8], pos: usize) -> usize {
    if bytes.get(pos + 1) == Some(&b'\\') {
        return skip_rust_escaped_char_literal(bytes, pos);
    }
    let Some(ch) = line[pos + 1..].chars().next() else {
        return pos + 1;
    };
    if ch == '\'' || ch == '\\' {
        return pos + 1;
    }
    let after_char = pos + 1 + ch.len_utf8();
    if bytes.get(after_char) == Some(&b'\'') {
        after_char + 1
    } else {
        pos + 1
    }
}

fn skip_rust_hex_escape(bytes: &[u8], pos: usize) -> usize {
    let valid_hex = bytes
        .get(pos + 3..pos + 5)
        .is_some_and(|hex| hex.iter().all(u8::is_ascii_hexdigit));
    if valid_hex && bytes.get(pos + 5) == Some(&b'\'') {
        pos + 6
    } else {
        pos + 1
    }
}

fn skip_rust_unicode_escape(bytes: &[u8], pos: usize) -> usize {
    let mut cursor = pos + 4;
    let mut digits = 0usize;
    while let Some(&byte) = bytes.get(cursor) {
        if byte.is_ascii_hexdigit() {
            digits += 1;
        } else if byte != b'_' {
            break;
        }
        cursor += 1;
    }
    let valid_count = (1..=6).contains(&digits);
    if valid_count && bytes.get(cursor) == Some(&b'}') && bytes.get(cursor + 1) == Some(&b'\'') {
        cursor + 2
    } else {
        pos + 1
    }
}

fn skip_rust_escaped_char_literal(bytes: &[u8], pos: usize) -> usize {
    match bytes.get(pos + 2) {
        Some(b'x') => skip_rust_hex_escape(bytes, pos),
        Some(b'u') if bytes.get(pos + 3) == Some(&b'{') => skip_rust_unicode_escape(bytes, pos),
        Some(b'\'' | b'\\' | b'n' | b'r' | b't' | b'0' | b'"')
            if bytes.get(pos + 3) == Some(&b'\'') =>
        {
            pos + 4
        }
        _ => pos + 1,
    }
}

fn scan_powershell_here_string_end(
    bytes: &[u8],
    pos: usize,
    quote: u8,
    state: &mut ScanState,
) -> usize {
    if pos == 0 && bytes.starts_with(&[quote, b'@']) {
        *state = ScanState::Code;
        return 2;
    }
    bytes.len()
}

fn scan_doubled_multiline_quote_end(
    bytes: &[u8],
    pos: usize,
    quote: u8,
    allow_backtick_escape: bool,
    state: &mut ScanState,
) -> usize {
    let mut cursor = pos;
    while cursor < bytes.len() {
        if allow_backtick_escape && bytes[cursor] == b'`' {
            cursor = (cursor + 2).min(bytes.len());
            continue;
        }
        if bytes[cursor] == quote {
            if bytes.get(cursor + 1) == Some(&quote) {
                cursor += 2;
                continue;
            }
            *state = ScanState::Code;
            return cursor + 1;
        }
        cursor += 1;
    }
    bytes.len()
}

fn scan_raw_string_end(bytes: &[u8], pos: usize, hashes: usize, state: &mut ScanState) -> usize {
    let mut cursor = pos;
    while cursor < bytes.len() {
        if bytes[cursor] == b'"' && has_hashes(bytes, cursor + 1, hashes) {
            *state = ScanState::Code;
            return cursor + 1 + hashes;
        }
        cursor += 1;
    }
    bytes.len()
}

fn has_hashes(bytes: &[u8], start: usize, count: usize) -> bool {
    bytes
        .get(start..start + count)
        .is_some_and(|slice| slice.iter().all(|&byte| byte == b'#'))
}

fn scan_delimited_quote_end(
    bytes: &[u8],
    pos: usize,
    quote: u8,
    escape: Option<u8>,
    state: &mut ScanState,
) -> usize {
    match crate::scan::find_escaped_delimiter(bytes, pos, quote, escape) {
        Some(end) => {
            *state = ScanState::Code;
            end + 1
        }
        None => bytes.len(),
    }
}

fn scan_triple_quote_end(
    bytes: &[u8],
    pos: usize,
    quote: u8,
    raw: bool,
    state: &mut ScanState,
) -> usize {
    let mut cursor = pos;
    while cursor < bytes.len() {
        if !raw && bytes[cursor] == b'\\' {
            cursor = (cursor + 2).min(bytes.len());
            continue;
        }
        if bytes.get(cursor..cursor + 3) == Some(&[quote, quote, quote]) {
            *state = ScanState::Code;
            return cursor + 3;
        }
        cursor += 1;
    }
    bytes.len()
}

fn record_directive(comment_body: &str, line: u32, found: &mut Vec<InlineSuppression>) {
    if let Some(parsed) = parse_directive(comment_body, line) {
        found.push(parsed);
    }
}

fn parse_directive(comment_body: &str, line: u32) -> Option<InlineSuppression> {
    let trimmed = comment_body.trim().trim_start_matches('*').trim();
    let (kind, remainder) = if let Some(rest) = strip_keyword(trimmed, NEXT_LINE_PREFIX) {
        (SuppressionKind::NextLine, rest)
    } else {
        let rest = strip_keyword(trimmed, FILE_PREFIX)?;
        (SuppressionKind::File, rest)
    };
    let remainder = remainder.trim();
    let target_end = remainder
        .find(char::is_whitespace)
        .unwrap_or(remainder.len());
    let target = &remainder[..target_end];
    if target.is_empty() || target == "--" {
        return None;
    }
    let after_target = remainder[target_end..].trim();
    let reason = parse_reason(after_target);
    Some(InlineSuppression {
        line,
        target_line: None,
        kind,
        target: target.to_owned(),
        reason,
    })
}

fn strip_keyword<'a>(text: &'a str, keyword: &str) -> Option<&'a str> {
    let rest = text.strip_prefix(keyword)?;
    if rest.is_empty() || rest.starts_with(char::is_whitespace) {
        Some(rest)
    } else {
        None
    }
}

fn parse_reason(after_target: &str) -> Option<String> {
    let rest = after_target.strip_prefix("--")?;
    if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let reason = rest.trim();
    (!reason.is_empty()).then(|| reason.to_owned())
}

#[cfg(test)]
mod tests;
