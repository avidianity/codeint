use std::collections::{BTreeSet, VecDeque};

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
    Sql,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SingleQuoteMode {
    None,
    Backslash,
    Doubled,
    Sql,
    PlainNoEscape,
    RustCharOrLifetime,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DoubleQuoteMode {
    Backslash,
    Shell,
    Sql,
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
    shell_constructs: bool,
    sql_dollar_strings: bool,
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
    shell_constructs: false,
    sql_dollar_strings: false,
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
    shell_constructs: false,
    sql_dollar_strings: false,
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
    shell_constructs: false,
    sql_dollar_strings: false,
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
    shell_constructs: false,
    sql_dollar_strings: false,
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
    shell_constructs: true,
    sql_dollar_strings: false,
    triple_quotes: false,
    single_quote: SingleQuoteMode::PlainNoEscape,
    double_quote: DoubleQuoteMode::Shell,
    backtick: BacktickMode::BackslashEscape,
};

const SQL_SYNTAX: CommentSyntax = CommentSyntax {
    slash_slash: false,
    dash_dash: true,
    hash: HashCommentMode::Sql,
    block_slash_star: true,
    nested_slash_star: false,
    html_comment: false,
    powershell_block: false,
    powershell_here_string: false,
    batch_comments: false,
    rust_raw_strings: false,
    dart_raw_strings: false,
    shell_backslash_escape: false,
    shell_constructs: false,
    sql_dollar_strings: true,
    triple_quotes: false,
    single_quote: SingleQuoteMode::Sql,
    double_quote: DoubleQuoteMode::Sql,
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
    shell_constructs: false,
    sql_dollar_strings: false,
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
    shell_constructs: false,
    sql_dollar_strings: false,
    triple_quotes: false,
    single_quote: SingleQuoteMode::None,
    double_quote: DoubleQuoteMode::BatchNoEscape,
    backtick: BacktickMode::None,
};

#[derive(Clone, Debug, PartialEq, Eq)]
struct ShellHeredoc {
    delimiter: Vec<u8>,
    strip_tabs: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum ScanState {
    #[default]
    Code,
    BlockComment(usize),
    HtmlComment,
    PowerShellBlockComment,
    PowerShellHereString(u8),
    DoubledQuote {
        quote: u8,
        escape: Option<u8>,
    },
    PowerShellDoubleQuote,
    PowerShellSubexpr(usize),
    ShellDoubleQuote,
    ShellSubshell(usize),
    ShellArith(usize),
    ShellParamExpansion(usize),
    ShellAnsiCQuote,
    ShellHeredoc(ShellHeredoc),
    SqlDollarQuote(Vec<u8>),
    PlainSingleQuote,
    BatchRemContinuation,
    RawString(usize),
    BacktickString,
    TripleQuote {
        quote: u8,
        raw: bool,
    },
}

#[derive(Default)]
struct ScanContext {
    state: ScanState,
    stack: Vec<ScanState>,
    pending_heredocs: VecDeque<ShellHeredoc>,
}

impl ScanContext {
    fn push_state(&mut self, next: ScanState) {
        let prev = std::mem::replace(&mut self.state, next);
        if prev != ScanState::Code {
            self.stack.push(prev);
        }
    }

    fn pop_state(&mut self) {
        self.state = self.stack.pop().unwrap_or(ScanState::Code);
    }

    fn is_code_like(&self) -> bool {
        matches!(
            self.state,
            ScanState::Code
                | ScanState::ShellSubshell(_)
                | ScanState::ShellArith(_)
                | ScanState::ShellParamExpansion(_)
                | ScanState::PowerShellSubexpr(_)
        )
    }

    fn finish_line(&mut self) {
        if self.is_code_like()
            && let Some(heredoc) = self.pending_heredocs.pop_front()
        {
            self.push_state(ScanState::ShellHeredoc(heredoc));
        }
    }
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
    let mut ctx = ScanContext::default();
    let mut found = Vec::new();
    for (index, raw_line) in source.lines().enumerate() {
        let Some(line_number) = u32::try_from(index + 1).ok() else {
            break;
        };
        scan_line(raw_line, line_number, syntax, &mut ctx, &mut found);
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
    ctx: &mut ScanContext,
    found: &mut Vec<InlineSuppression>,
) -> Option<usize> {
    match ctx.state {
        ScanState::BlockComment(depth) => {
            if syntax.nested_slash_star {
                Some(scan_nested_block_comment(
                    line,
                    bytes,
                    pos,
                    depth,
                    line_number,
                    ctx,
                    found,
                ))
            } else {
                Some(scan_delimited_comment_body(
                    line,
                    pos,
                    "*/",
                    None,
                    line_number,
                    ctx,
                    found,
                ))
            }
        }
        ScanState::HtmlComment => Some(scan_delimited_comment_body(
            line,
            pos,
            "-->",
            None,
            line_number,
            ctx,
            found,
        )),
        ScanState::PowerShellBlockComment => Some(scan_delimited_comment_body(
            line,
            pos,
            "#>",
            None,
            line_number,
            ctx,
            found,
        )),
        _ => None,
    }
}

fn scan_string_state(
    bytes: &[u8],
    pos: usize,
    syntax: CommentSyntax,
    ctx: &mut ScanContext,
) -> usize {
    match ctx.state {
        ScanState::PowerShellHereString(quote) => {
            scan_powershell_here_string_end(bytes, pos, quote, ctx)
        }
        ScanState::DoubledQuote { quote, escape } => {
            scan_doubled_multiline_quote_end(bytes, pos, quote, escape, ctx)
        }
        ScanState::PowerShellDoubleQuote => scan_powershell_double_quote_end(bytes, pos, ctx),
        ScanState::ShellDoubleQuote => scan_shell_double_quote_end(bytes, pos, ctx),
        ScanState::SqlDollarQuote(_) => scan_sql_dollar_quote_end(bytes, pos, ctx),
        _ => scan_delimited_string_state(bytes, pos, syntax, ctx),
    }
}

fn scan_delimited_string_state(
    bytes: &[u8],
    pos: usize,
    syntax: CommentSyntax,
    ctx: &mut ScanContext,
) -> usize {
    match ctx.state {
        ScanState::ShellAnsiCQuote => scan_delimited_quote_end(bytes, pos, b'\'', Some(b'\\'), ctx),
        ScanState::PlainSingleQuote => scan_delimited_quote_end(bytes, pos, b'\'', None, ctx),
        ScanState::RawString(hashes) => scan_raw_string_end(bytes, pos, hashes, ctx),
        ScanState::BacktickString => {
            let escape = (syntax.backtick == BacktickMode::BackslashEscape).then_some(b'\\');
            scan_delimited_quote_end(bytes, pos, b'`', escape, ctx)
        }
        ScanState::TripleQuote { quote, raw } => scan_triple_quote_end(bytes, pos, quote, raw, ctx),
        _ => bytes.len(),
    }
}

fn scan_heredoc_line(bytes: &[u8], ctx: &mut ScanContext) {
    let ScanState::ShellHeredoc(heredoc) = &ctx.state else {
        return;
    };
    let candidate = if heredoc.strip_tabs {
        let start = bytes
            .iter()
            .position(|&byte| byte != b'\t')
            .unwrap_or(bytes.len());
        &bytes[start..]
    } else {
        bytes
    };
    if candidate == heredoc.delimiter.as_slice() {
        if let Some(next) = ctx.pending_heredocs.pop_front() {
            ctx.state = ScanState::ShellHeredoc(next);
        } else {
            ctx.pop_state();
        }
    }
}

fn scan_line(
    line: &str,
    line_number: u32,
    syntax: CommentSyntax,
    ctx: &mut ScanContext,
    found: &mut Vec<InlineSuppression>,
) {
    let bytes = line.as_bytes();
    if ctx.state == ScanState::BatchRemContinuation {
        record_directive(line, line_number, found);
        if !ends_with_unescaped_caret(bytes) {
            ctx.pop_state();
        }
        return;
    }
    if matches!(ctx.state, ScanState::ShellHeredoc(_)) {
        scan_heredoc_line(bytes, ctx);
        return;
    }
    if syntax.batch_comments && ctx.state == ScanState::Code {
        scan_batch_line(line, bytes, line_number, ctx, found);
        return;
    }
    let mut pos = 0;
    while pos < bytes.len() {
        pos = if ctx.is_code_like() {
            scan_code_step(line, bytes, pos, line_number, syntax, ctx, found)
        } else if let Some(next) =
            scan_comment_state(line, bytes, pos, line_number, syntax, ctx, found)
        {
            next
        } else {
            scan_string_state(bytes, pos, syntax, ctx)
        };
    }
    ctx.finish_line();
}

fn try_scan_batch_comment(
    line: &str,
    bytes: &[u8],
    pos: usize,
    line_number: u32,
    ctx: &mut ScanContext,
    found: &mut Vec<InlineSuppression>,
) -> bool {
    if bytes.get(pos..pos + 2) == Some(b"::") {
        record_directive(&line[pos + 2..], line_number, found);
        return true;
    }
    if let Some(body_start) = batch_rem_body_start(bytes, pos) {
        record_directive(&line[body_start..], line_number, found);
        if ends_with_unescaped_caret(bytes) {
            ctx.push_state(ScanState::BatchRemContinuation);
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
    ctx: &mut ScanContext,
    found: &mut Vec<InlineSuppression>,
) {
    let mut pos = 0;
    let mut at_command_start = true;
    while pos < bytes.len() {
        if matches!(bytes[pos], b' ' | b'\t') {
            pos += 1;
            continue;
        }
        if at_command_start && try_scan_batch_comment(line, bytes, pos, line_number, ctx, found) {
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
    ctx: &mut ScanContext,
    found: &mut Vec<InlineSuppression>,
) -> Option<usize> {
    if matches!(ctx.state, ScanState::ShellParamExpansion(_)) {
        return None;
    }
    if let Some((body_start, close, next_state)) = delimited_comment_opener(bytes, pos, syntax) {
        if syntax.nested_slash_star && close == "*/" {
            return Some(scan_nested_block_comment(
                line,
                bytes,
                body_start,
                1,
                line_number,
                ctx,
                found,
            ));
        }
        return Some(scan_delimited_comment_body(
            line,
            body_start,
            close,
            Some(next_state),
            line_number,
            ctx,
            found,
        ));
    }
    if let Some(body_start) = line_comment_opener(line, bytes, pos, syntax) {
        record_directive(&line[body_start..], line_number, found);
        return Some(bytes.len());
    }
    None
}

fn try_scan_dart_raw_string(bytes: &[u8], pos: usize, ctx: &mut ScanContext) -> Option<usize> {
    if bytes[pos] != b'r' || (pos > 0 && is_ident_byte(bytes[pos - 1])) {
        return None;
    }
    let &quote = bytes.get(pos + 1)?;
    if quote != b'"' && quote != b'\'' {
        return None;
    }
    if bytes.get(pos + 2) == Some(&quote) && bytes.get(pos + 3) == Some(&quote) {
        ctx.push_state(ScanState::TripleQuote { quote, raw: true });
        return Some(pos + 4);
    }
    Some(skip_plain_quoted(bytes, pos + 1, quote))
}

fn try_scan_raw_string_opener(
    bytes: &[u8],
    pos: usize,
    syntax: CommentSyntax,
    ctx: &mut ScanContext,
) -> Option<usize> {
    if syntax.rust_raw_strings
        && let Some((after_opener, hashes)) = raw_string_opener(bytes, pos)
    {
        ctx.push_state(ScanState::RawString(hashes));
        return Some(after_opener);
    }
    if syntax.dart_raw_strings
        && let Some(next) = try_scan_dart_raw_string(bytes, pos, ctx)
    {
        return Some(next);
    }
    if syntax.double_quote == DoubleQuoteMode::CSharp
        && bytes[pos] == b'@'
        && bytes.get(pos + 1) == Some(&b'"')
    {
        ctx.push_state(ScanState::DoubledQuote {
            quote: b'"',
            escape: None,
        });
        return Some(pos + 2);
    }
    None
}

fn try_scan_multiline_string_opener(
    bytes: &[u8],
    pos: usize,
    syntax: CommentSyntax,
    ctx: &mut ScanContext,
) -> Option<usize> {
    if syntax.powershell_here_string
        && let Some(quote) = powershell_here_string_opener(bytes, pos)
    {
        ctx.push_state(ScanState::PowerShellHereString(quote));
        return Some(bytes.len());
    }
    if syntax.sql_dollar_strings
        && let Some((after, delimiter)) = sql_dollar_quote_opener(bytes, pos)
    {
        ctx.push_state(ScanState::SqlDollarQuote(delimiter));
        return Some(after);
    }
    if syntax.shell_constructs
        && let Some(next) = try_scan_shell_code_construct(bytes, pos, ctx)
    {
        return Some(next);
    }
    if let Some(next) = try_scan_raw_string_opener(bytes, pos, syntax, ctx) {
        return Some(next);
    }
    if syntax.triple_quotes
        && let Some(quote) = triple_quote_opener(bytes, pos)
    {
        ctx.push_state(ScanState::TripleQuote { quote, raw: false });
        return Some(pos + 3);
    }
    None
}

fn try_scan_nested_delim_step(bytes: &[u8], pos: usize, ctx: &mut ScanContext) -> Option<usize> {
    match (&mut ctx.state, bytes[pos]) {
        (
            ScanState::ShellSubshell(depth)
            | ScanState::PowerShellSubexpr(depth)
            | ScanState::ShellArith(depth),
            b'(',
        )
        | (ScanState::ShellParamExpansion(depth), b'{') => {
            *depth += 1;
            Some(pos + 1)
        }
        (ScanState::ShellSubshell(0) | ScanState::PowerShellSubexpr(0), b')')
        | (ScanState::ShellArith(0 | 1), b')')
        | (ScanState::ShellParamExpansion(0), b'}') => {
            ctx.pop_state();
            Some(pos + 1)
        }
        (
            ScanState::ShellSubshell(depth)
            | ScanState::PowerShellSubexpr(depth)
            | ScanState::ShellArith(depth),
            b')',
        )
        | (ScanState::ShellParamExpansion(depth), b'}') => {
            *depth -= 1;
            Some(pos + 1)
        }
        _ => None,
    }
}

fn try_scan_shell_code_construct(bytes: &[u8], pos: usize, ctx: &mut ScanContext) -> Option<usize> {
    if bytes.get(pos..pos + 2) == Some(b"$'") {
        ctx.push_state(ScanState::ShellAnsiCQuote);
        return Some(pos + 2);
    }
    if bytes.get(pos..pos + 3) == Some(b"$((") {
        ctx.push_state(ScanState::ShellArith(2));
        return Some(pos + 3);
    }
    if bytes.get(pos..pos + 2) == Some(b"((")
        && (pos == 0 || matches!(bytes[pos - 1], b' ' | b'\t' | b';' | b'|' | b'&'))
    {
        ctx.push_state(ScanState::ShellArith(2));
        return Some(pos + 2);
    }
    if !matches!(ctx.state, ScanState::ShellArith(_)) && bytes.get(pos..pos + 2) == Some(b"<<") {
        if bytes.get(pos + 2) == Some(&b'<') {
            return Some(pos + 3);
        }
        if let Some((after, heredoc)) = parse_shell_heredoc_opener(bytes, pos) {
            ctx.pending_heredocs.push_back(heredoc);
            return Some(after);
        }
    }
    None
}

fn is_heredoc_stop_byte(byte: u8) -> bool {
    matches!(
        byte,
        b' ' | b'\t' | b'<' | b'>' | b'|' | b'&' | b';' | b'(' | b')' | b'#'
    )
}

fn parse_shell_heredoc_opener(bytes: &[u8], pos: usize) -> Option<(usize, ShellHeredoc)> {
    let mut cursor = pos + 2;
    let strip_tabs = bytes.get(cursor) == Some(&b'-');
    if strip_tabs {
        cursor += 1;
    }
    while matches!(bytes.get(cursor), Some(b' ' | b'\t')) {
        cursor += 1;
    }
    let &first = bytes.get(cursor)?;
    if is_heredoc_stop_byte(first) || first == b'=' {
        return None;
    }
    let (after, delimiter) = read_shell_heredoc_delimiter(bytes, cursor);
    (!delimiter.is_empty()).then_some((
        after,
        ShellHeredoc {
            delimiter,
            strip_tabs,
        },
    ))
}

fn read_shell_heredoc_delimiter(bytes: &[u8], mut cursor: usize) -> (usize, Vec<u8>) {
    let mut delimiter = Vec::new();
    while cursor < bytes.len() && !is_heredoc_stop_byte(bytes[cursor]) {
        match bytes[cursor] {
            b'\'' | b'"' => {
                cursor = read_quoted_heredoc_segment(bytes, cursor, &mut delimiter);
            }
            b'\\' if cursor + 1 < bytes.len() => {
                delimiter.push(bytes[cursor + 1]);
                cursor += 2;
            }
            byte => {
                delimiter.push(byte);
                cursor += 1;
            }
        }
    }
    (cursor, delimiter)
}

fn read_quoted_heredoc_segment(bytes: &[u8], start: usize, out: &mut Vec<u8>) -> usize {
    let quote = bytes[start];
    let mut cursor = start + 1;
    while cursor < bytes.len() && bytes[cursor] != quote {
        if quote == b'"' && bytes[cursor] == b'\\' && cursor + 1 < bytes.len() {
            cursor += 1;
        }
        out.push(bytes[cursor]);
        cursor += 1;
    }
    (cursor + 1).min(bytes.len())
}

fn is_sql_dollar_tag_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_' || !byte.is_ascii()
}

fn is_sql_dollar_tag_byte(byte: u8) -> bool {
    is_sql_dollar_tag_start(byte) || byte.is_ascii_digit()
}

fn sql_dollar_quote_opener(bytes: &[u8], pos: usize) -> Option<(usize, Vec<u8>)> {
    if bytes[pos] != b'$' {
        return None;
    }
    let mut cursor = pos + 1;
    if bytes.get(cursor) == Some(&b'$') {
        return Some((cursor + 1, b"$$".to_vec()));
    }
    if !bytes
        .get(cursor)
        .is_some_and(|&byte| is_sql_dollar_tag_start(byte))
    {
        return None;
    }
    cursor += 1;
    while bytes
        .get(cursor)
        .is_some_and(|&byte| is_sql_dollar_tag_byte(byte))
    {
        cursor += 1;
    }
    (bytes.get(cursor) == Some(&b'$')).then(|| (cursor + 1, bytes[pos..=cursor].to_vec()))
}

fn try_scan_code_escape(bytes: &[u8], pos: usize, syntax: CommentSyntax) -> Option<usize> {
    let is_ps_escape = syntax.backtick == BacktickMode::PowerShellEscape && bytes[pos] == b'`';
    let is_shell_escape = syntax.shell_backslash_escape && bytes[pos] == b'\\';
    (is_ps_escape || is_shell_escape).then(|| (pos + 2).min(bytes.len()))
}

fn scan_backtick_opener(pos: usize, mode: BacktickMode, ctx: &mut ScanContext) -> usize {
    if matches!(
        mode,
        BacktickMode::BackslashEscape | BacktickMode::RawNoEscape
    ) {
        ctx.push_state(ScanState::BacktickString);
    }
    pos + 1
}

fn scan_code_step(
    line: &str,
    bytes: &[u8],
    pos: usize,
    line_number: u32,
    syntax: CommentSyntax,
    ctx: &mut ScanContext,
    found: &mut Vec<InlineSuppression>,
) -> usize {
    if let Some(next) = try_scan_code_escape(bytes, pos, syntax) {
        return next;
    }
    if let Some(next) = try_scan_code_comment(line, bytes, pos, line_number, syntax, ctx, found) {
        return next;
    }
    if let Some(next) = try_scan_multiline_string_opener(bytes, pos, syntax, ctx) {
        return next;
    }
    if let Some(next) = try_scan_nested_delim_step(bytes, pos, ctx) {
        return next;
    }
    match bytes[pos] {
        b'"' => scan_double_quote_opener(bytes, pos, syntax.double_quote, ctx),
        b'\'' => scan_single_quote_opener(line, bytes, pos, syntax.single_quote, ctx),
        b'`' => scan_backtick_opener(pos, syntax.backtick, ctx),
        _ => pos + 1,
    }
}

fn is_sql_hash_operator_neighbor(byte: u8) -> bool {
    matches!(
        byte,
        b'>' | b'-'
            | b'#'
            | b'='
            | b'<'
            | b'+'
            | b'*'
            | b'/'
            | b'!'
            | b'@'
            | b'~'
            | b'&'
            | b'|'
            | b'^'
            | b'?'
    )
}

fn sql_hash_comment_allowed(line: &str, bytes: &[u8], pos: usize) -> bool {
    if bytes
        .get(pos + 1)
        .is_some_and(|&next| is_sql_hash_operator_neighbor(next))
    {
        return false;
    }
    if pos > 0 && (is_sql_hash_operator_neighbor(bytes[pos - 1]) || bytes[pos - 1] == b'.') {
        return false;
    }
    if bytes.get(pos + 1).is_some_and(|&next| is_ident_byte(next)) {
        let only_leading_ws = bytes[..pos].iter().all(|b| matches!(*b, b' ' | b'\t'));
        return only_leading_ws || line[pos + 1..].starts_with("codeint-ignore-");
    }
    true
}

fn hash_comment_allowed(line: &str, bytes: &[u8], pos: usize, mode: HashCommentMode) -> bool {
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
        HashCommentMode::Sql => sql_hash_comment_allowed(line, bytes, pos),
    }
}

fn line_comment_opener(
    line: &str,
    bytes: &[u8],
    pos: usize,
    syntax: CommentSyntax,
) -> Option<usize> {
    if syntax.slash_slash && bytes.get(pos..pos + 2) == Some(b"//") {
        return Some(pos + 2);
    }
    if syntax.dash_dash && bytes.get(pos..pos + 2) == Some(b"--") {
        return Some(pos + 2);
    }
    if bytes[pos] == b'#' && hash_comment_allowed(line, bytes, pos, syntax.hash) {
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

fn scan_delimited_comment_body(
    line: &str,
    start: usize,
    close: &str,
    unclosed_state: Option<ScanState>,
    line_number: u32,
    ctx: &mut ScanContext,
    found: &mut Vec<InlineSuppression>,
) -> usize {
    let rest = &line[start..];
    if let Some(end_offset) = rest.find(close) {
        record_directive(&rest[..end_offset], line_number, found);
        if unclosed_state.is_none() {
            ctx.pop_state();
        }
        return start + end_offset + close.len();
    }
    record_directive(rest, line_number, found);
    if let Some(next_state) = unclosed_state {
        ctx.push_state(next_state);
    }
    line.len()
}

fn scan_nested_block_comment(
    line: &str,
    bytes: &[u8],
    pos: usize,
    mut depth: usize,
    line_number: u32,
    ctx: &mut ScanContext,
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
                if matches!(ctx.state, ScanState::BlockComment(_)) {
                    ctx.pop_state();
                }
                return cursor + 2;
            }
            cursor += 2;
            continue;
        }
        cursor += 1;
    }
    record_directive(&line[pos..], line_number, found);
    if matches!(ctx.state, ScanState::BlockComment(_)) {
        ctx.state = ScanState::BlockComment(depth);
    } else {
        ctx.push_state(ScanState::BlockComment(depth));
    }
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
    ctx: &mut ScanContext,
) -> usize {
    match mode {
        DoubleQuoteMode::Backslash | DoubleQuoteMode::CSharp => {
            skip_quoted_string(bytes, pos, b'"')
        }
        DoubleQuoteMode::Shell => {
            ctx.push_state(ScanState::ShellDoubleQuote);
            pos + 1
        }
        DoubleQuoteMode::Sql => {
            ctx.push_state(ScanState::DoubledQuote {
                quote: b'"',
                escape: Some(b'\\'),
            });
            pos + 1
        }
        DoubleQuoteMode::BatchNoEscape => skip_plain_quoted(bytes, pos, b'"'),
        DoubleQuoteMode::PowerShell => {
            ctx.push_state(ScanState::PowerShellDoubleQuote);
            pos + 1
        }
    }
}

fn scan_single_quote_opener(
    line: &str,
    bytes: &[u8],
    pos: usize,
    mode: SingleQuoteMode,
    ctx: &mut ScanContext,
) -> usize {
    match mode {
        SingleQuoteMode::None => pos + 1,
        SingleQuoteMode::Backslash => skip_single_quoted(bytes, pos),
        SingleQuoteMode::Doubled => {
            ctx.push_state(ScanState::DoubledQuote {
                quote: b'\'',
                escape: None,
            });
            pos + 1
        }
        SingleQuoteMode::Sql => {
            ctx.push_state(ScanState::DoubledQuote {
                quote: b'\'',
                escape: Some(b'\\'),
            });
            pos + 1
        }
        SingleQuoteMode::PlainNoEscape => {
            ctx.push_state(ScanState::PlainSingleQuote);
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
    ctx: &mut ScanContext,
) -> usize {
    if pos == 0 && bytes.starts_with(&[quote, b'@']) {
        ctx.pop_state();
        return 2;
    }
    bytes.len()
}

fn scan_powershell_double_quote_end(bytes: &[u8], pos: usize, ctx: &mut ScanContext) -> usize {
    let mut cursor = pos;
    while cursor < bytes.len() {
        match bytes[cursor] {
            b'`' => cursor = (cursor + 2).min(bytes.len()),
            b'$' if bytes.get(cursor + 1) == Some(&b'(') => {
                ctx.push_state(ScanState::PowerShellSubexpr(0));
                return cursor + 2;
            }
            b'"' if bytes.get(cursor + 1) == Some(&b'"') => cursor += 2,
            b'"' => {
                ctx.pop_state();
                return cursor + 1;
            }
            _ => cursor += 1,
        }
    }
    bytes.len()
}

fn try_scan_shell_dollar_interpolation(
    bytes: &[u8],
    cursor: usize,
    ctx: &mut ScanContext,
) -> Option<usize> {
    if bytes.get(cursor..cursor + 3) == Some(b"$((") {
        ctx.push_state(ScanState::ShellArith(2));
        return Some(cursor + 3);
    }
    match bytes.get(cursor + 1) {
        Some(&b'(') => {
            ctx.push_state(ScanState::ShellSubshell(0));
            Some(cursor + 2)
        }
        Some(&b'{') => {
            ctx.push_state(ScanState::ShellParamExpansion(0));
            Some(cursor + 2)
        }
        _ => None,
    }
}

fn scan_shell_double_quote_end(bytes: &[u8], pos: usize, ctx: &mut ScanContext) -> usize {
    let mut cursor = pos;
    while cursor < bytes.len() {
        match bytes[cursor] {
            b'\\' => cursor = (cursor + 2).min(bytes.len()),
            b'$' => {
                if let Some(next) = try_scan_shell_dollar_interpolation(bytes, cursor, ctx) {
                    return next;
                }
                cursor += 1;
            }
            b'`' => {
                ctx.push_state(ScanState::BacktickString);
                return cursor + 1;
            }
            b'"' => {
                ctx.pop_state();
                return cursor + 1;
            }
            _ => cursor += 1,
        }
    }
    bytes.len()
}

fn scan_sql_dollar_quote_end(bytes: &[u8], pos: usize, ctx: &mut ScanContext) -> usize {
    let ScanState::SqlDollarQuote(delimiter) = &ctx.state else {
        return bytes.len();
    };
    let end_offset = bytes[pos..]
        .windows(delimiter.len())
        .position(|window| window == delimiter.as_slice());
    let Some(offset) = end_offset else {
        return bytes.len();
    };
    let next = pos + offset + delimiter.len();
    ctx.pop_state();
    next
}

fn scan_doubled_multiline_quote_end(
    bytes: &[u8],
    pos: usize,
    quote: u8,
    escape: Option<u8>,
    ctx: &mut ScanContext,
) -> usize {
    let mut cursor = pos;
    while cursor < bytes.len() {
        if escape == Some(bytes[cursor]) {
            cursor = (cursor + 2).min(bytes.len());
            continue;
        }
        if bytes[cursor] == quote {
            if bytes.get(cursor + 1) == Some(&quote) {
                cursor += 2;
                continue;
            }
            ctx.pop_state();
            return cursor + 1;
        }
        cursor += 1;
    }
    bytes.len()
}

fn scan_raw_string_end(bytes: &[u8], pos: usize, hashes: usize, ctx: &mut ScanContext) -> usize {
    let mut cursor = pos;
    while cursor < bytes.len() {
        if bytes[cursor] == b'"' && has_hashes(bytes, cursor + 1, hashes) {
            ctx.pop_state();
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
    ctx: &mut ScanContext,
) -> usize {
    match crate::scan::find_escaped_delimiter(bytes, pos, quote, escape) {
        Some(end) => {
            ctx.pop_state();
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
    ctx: &mut ScanContext,
) -> usize {
    let mut cursor = pos;
    while cursor < bytes.len() {
        if !raw && bytes[cursor] == b'\\' {
            cursor = (cursor + 2).min(bytes.len());
            continue;
        }
        if bytes.get(cursor..cursor + 3) == Some(&[quote, quote, quote]) {
            ctx.pop_state();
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
