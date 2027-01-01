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
    Sql,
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
    MultilineBackslash,
    Doubled,
    PlainNoEscape,
    PowerShell,
    CSharp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BacktickMode {
    None,
    MultilineBackslash,
    MultilineRaw,
    LineLocalBackslash,
    LineLocalDoubled,
    PowerShellEscape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TripleQuoteMode {
    None,
    Escaped,
    RawDouble,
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
    js_regex_literals: bool,
    shell_escapes: bool,
    triple_quotes: TripleQuoteMode,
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
    js_regex_literals: false,
    shell_escapes: false,
    triple_quotes: TripleQuoteMode::Escaped,
    single_quote: SingleQuoteMode::Backslash,
    double_quote: DoubleQuoteMode::Backslash,
    backtick: BacktickMode::MultilineBackslash,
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
    js_regex_literals: false,
    shell_escapes: false,
    triple_quotes: TripleQuoteMode::None,
    single_quote: SingleQuoteMode::RustCharOrLifetime,
    double_quote: DoubleQuoteMode::MultilineBackslash,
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
    js_regex_literals: true,
    shell_escapes: false,
    triple_quotes: TripleQuoteMode::None,
    single_quote: SingleQuoteMode::Backslash,
    double_quote: DoubleQuoteMode::Backslash,
    backtick: BacktickMode::MultilineBackslash,
};

const SFC_HTML_SYNTAX: CommentSyntax = CommentSyntax {
    html_comment: true,
    ..JS_TS_SYNTAX
};

const GO_SYNTAX: CommentSyntax = CommentSyntax {
    js_regex_literals: false,
    backtick: BacktickMode::MultilineRaw,
    ..JS_TS_SYNTAX
};

const CSS_SYNTAX: CommentSyntax = CommentSyntax {
    slash_slash: false,
    js_regex_literals: false,
    backtick: BacktickMode::None,
    ..JS_TS_SYNTAX
};

const SCSS_LESS_SYNTAX: CommentSyntax = CommentSyntax {
    slash_slash: true,
    ..CSS_SYNTAX
};

const CSHARP_SYNTAX: CommentSyntax = CommentSyntax {
    js_regex_literals: false,
    triple_quotes: TripleQuoteMode::RawDouble,
    double_quote: DoubleQuoteMode::CSharp,
    backtick: BacktickMode::None,
    ..JS_TS_SYNTAX
};

const DART_SYNTAX: CommentSyntax = CommentSyntax {
    dart_raw_strings: true,
    js_regex_literals: false,
    triple_quotes: TripleQuoteMode::Escaped,
    backtick: BacktickMode::None,
    ..JS_TS_SYNTAX
};

const PHP_SYNTAX: CommentSyntax = CommentSyntax {
    hash: HashCommentMode::Php,
    html_comment: true,
    js_regex_literals: false,
    backtick: BacktickMode::LineLocalBackslash,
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
    js_regex_literals: false,
    shell_escapes: false,
    triple_quotes: TripleQuoteMode::Escaped,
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
    js_regex_literals: false,
    shell_escapes: true,
    triple_quotes: TripleQuoteMode::None,
    single_quote: SingleQuoteMode::PlainNoEscape,
    double_quote: DoubleQuoteMode::Backslash,
    backtick: BacktickMode::LineLocalBackslash,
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
    js_regex_literals: false,
    shell_escapes: false,
    triple_quotes: TripleQuoteMode::None,
    single_quote: SingleQuoteMode::Doubled,
    double_quote: DoubleQuoteMode::Doubled,
    backtick: BacktickMode::LineLocalDoubled,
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
    js_regex_literals: false,
    shell_escapes: false,
    triple_quotes: TripleQuoteMode::None,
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
    js_regex_literals: false,
    shell_escapes: false,
    triple_quotes: TripleQuoteMode::None,
    single_quote: SingleQuoteMode::None,
    double_quote: DoubleQuoteMode::PlainNoEscape,
    backtick: BacktickMode::None,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ScanState {
    #[default]
    Code,
    BlockComment(usize),
    HtmlComment,
    PowerShellBlockComment,
    PowerShellHereString(u8),
    BatchRemContinuation,
    RawString(usize),
    RustDoubleQuote,
    BacktickString,
    TripleQuote {
        quote: u8,
        raw: bool,
        count: usize,
    },
}

const FAILED_REGEX_OUTSIDE_CLASS: u8 = 1;
const FAILED_REGEX_IN_CLASS: u8 = 2;

#[derive(Default)]
struct JsRegexState {
    paren_stack: Vec<bool>,
    last_closed_control_paren: Option<usize>,
    failed_states: Vec<u8>,
}

impl JsRegexState {
    fn begin_line(&mut self) {
        self.last_closed_control_paren = None;
        self.failed_states.clear();
    }

    fn record_open_paren(&mut self, bytes: &[u8], pos: usize) {
        self.paren_stack.push(is_js_control_flow_paren(bytes, pos));
    }

    fn record_close_paren(&mut self, pos: usize) {
        self.last_closed_control_paren = self
            .paren_stack
            .pop()
            .filter(|&is_control| is_control)
            .map(|_| pos);
    }

    fn closed_control_paren_at(&self, pos: usize) -> bool {
        self.last_closed_control_paren == Some(pos)
    }
}

#[derive(Default)]
struct ScanCursor {
    state: ScanState,
    js: JsRegexState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PowerShellQuoteFrame {
    DoubleQuote,
    Subexpr(usize),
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
    let mut cursor = ScanCursor::default();
    let mut found = Vec::new();
    for (index, raw_line) in source.lines().enumerate() {
        let Some(line_number) = u32::try_from(index + 1).ok() else {
            break;
        };
        scan_line(raw_line, line_number, syntax, &mut cursor, &mut found);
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

fn scan_line(
    line: &str,
    line_number: u32,
    syntax: CommentSyntax,
    cursor: &mut ScanCursor,
    found: &mut Vec<InlineSuppression>,
) {
    let bytes = line.as_bytes();
    cursor.js.begin_line();
    if cursor.state == ScanState::BatchRemContinuation {
        record_directive(line, line_number, found);
        if !ends_with_unescaped_caret(bytes) {
            cursor.state = ScanState::Code;
        }
        return;
    }
    if syntax.batch_comments && cursor.state == ScanState::Code {
        scan_batch_line(line, bytes, line_number, &mut cursor.state, found);
        return;
    }
    let mut pos = 0;
    while pos < bytes.len() {
        pos = scan_line_step(line, bytes, pos, line_number, syntax, cursor, found);
    }
}

fn scan_line_step(
    line: &str,
    bytes: &[u8],
    pos: usize,
    line_number: u32,
    syntax: CommentSyntax,
    cursor: &mut ScanCursor,
    found: &mut Vec<InlineSuppression>,
) -> usize {
    match cursor.state {
        ScanState::Code => scan_code_step(line, bytes, pos, line_number, syntax, cursor, found),
        ScanState::BlockComment(depth) => scan_block_comment_step(
            line,
            pos,
            depth,
            line_number,
            syntax,
            &mut cursor.state,
            found,
        ),
        ScanState::HtmlComment => scan_delimited_comment_body(
            line,
            pos,
            "-->",
            ScanState::HtmlComment,
            line_number,
            &mut cursor.state,
            found,
        ),
        ScanState::PowerShellBlockComment => scan_delimited_comment_body(
            line,
            pos,
            "#>",
            ScanState::PowerShellBlockComment,
            line_number,
            &mut cursor.state,
            found,
        ),
        ScanState::PowerShellHereString(quote) => {
            scan_powershell_here_string_end(bytes, pos, quote, &mut cursor.state)
        }
        ScanState::RawString(hashes) => scan_raw_string_end(bytes, pos, hashes, &mut cursor.state),
        ScanState::RustDoubleQuote => {
            scan_multiline_delim_end(bytes, pos, b'"', Some(b'\\'), &mut cursor.state)
        }
        ScanState::BacktickString => {
            scan_backtick_end(bytes, pos, syntax.backtick, &mut cursor.state)
        }
        ScanState::TripleQuote { quote, raw, count } => {
            scan_triple_quote_end(bytes, pos, quote, raw, count, &mut cursor.state)
        }
        ScanState::BatchRemContinuation => bytes.len(),
    }
}

fn scan_block_comment_step(
    line: &str,
    pos: usize,
    depth: usize,
    line_number: u32,
    syntax: CommentSyntax,
    state: &mut ScanState,
    found: &mut Vec<InlineSuppression>,
) -> usize {
    if syntax.nested_slash_star {
        scan_nested_block_comment(line, line.as_bytes(), pos, depth, line_number, state, found)
    } else {
        scan_delimited_comment_body(
            line,
            pos,
            "*/",
            ScanState::BlockComment(1),
            line_number,
            state,
            found,
        )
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
    if let Some((body_start, close, unclosed_state)) = delimited_comment_opener(bytes, pos, syntax)
    {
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
        return Some(scan_delimited_comment_body(
            line,
            body_start,
            close,
            unclosed_state,
            line_number,
            state,
            found,
        ));
    }
    if let Some(body_start) = line_comment_opener(line, bytes, pos, syntax) {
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
        *state = ScanState::TripleQuote {
            quote,
            raw: true,
            count: 3,
        };
        return Some(pos + 4);
    }
    if quote == b'\'' {
        Some(skip_line_local_delim(bytes, pos + 1, b'\'', None))
    } else {
        Some(skip_plain_quoted(bytes, pos + 1, b'"'))
    }
}

fn try_scan_csharp_verbatim_string(bytes: &[u8], pos: usize) -> Option<usize> {
    if bytes.get(pos..pos + 2) == Some(b"@\"") {
        return Some(skip_doubled_double_quoted(bytes, pos + 1));
    }
    if bytes.get(pos..pos + 3) == Some(b"@$\"") {
        return Some(skip_doubled_double_quoted(bytes, pos + 2));
    }
    None
}

fn try_scan_raw_or_verbatim_opener(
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
    if syntax.double_quote == DoubleQuoteMode::CSharp {
        return try_scan_csharp_verbatim_string(bytes, pos);
    }
    None
}

fn try_scan_special_string_opener(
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
    if syntax.shell_escapes && bytes.get(pos..pos + 2) == Some(b"$'") {
        return Some(skip_line_local_delim(bytes, pos + 1, b'\'', Some(b'\\')));
    }
    if let Some(next) = try_scan_raw_or_verbatim_opener(bytes, pos, syntax, state) {
        return Some(next);
    }
    if let Some((quote, raw, count)) = triple_quote_opener(bytes, pos, syntax.triple_quotes) {
        *state = ScanState::TripleQuote { quote, raw, count };
        return Some(pos + count);
    }
    None
}

fn try_scan_code_escape(bytes: &[u8], pos: usize, syntax: CommentSyntax) -> Option<usize> {
    let is_ps_escape = syntax.backtick == BacktickMode::PowerShellEscape && bytes[pos] == b'`';
    let is_shell_escape = syntax.shell_escapes && bytes[pos] == b'\\';
    (is_ps_escape || is_shell_escape).then(|| (pos + 2).min(bytes.len()))
}

fn scan_backtick_opener(
    bytes: &[u8],
    pos: usize,
    mode: BacktickMode,
    state: &mut ScanState,
) -> usize {
    match mode {
        BacktickMode::MultilineBackslash | BacktickMode::MultilineRaw => {
            *state = ScanState::BacktickString;
            pos + 1
        }
        BacktickMode::LineLocalBackslash => skip_line_local_delim(bytes, pos, b'`', Some(b'\\')),
        BacktickMode::LineLocalDoubled => skip_doubled_line_local(bytes, pos, b'`'),
        BacktickMode::None | BacktickMode::PowerShellEscape => pos + 1,
    }
}

fn try_scan_js_regex_byte(bytes: &[u8], pos: usize, js: &mut JsRegexState) -> Option<usize> {
    match bytes[pos] {
        b'(' => {
            js.record_open_paren(bytes, pos);
            Some(pos + 1)
        }
        b')' => {
            js.record_close_paren(pos);
            Some(pos + 1)
        }
        b'/' => Some(scan_js_regex_literal(bytes, pos, js)),
        _ => None,
    }
}

fn scan_code_step(
    line: &str,
    bytes: &[u8],
    pos: usize,
    line_number: u32,
    syntax: CommentSyntax,
    cursor: &mut ScanCursor,
    found: &mut Vec<InlineSuppression>,
) -> usize {
    if let Some(next) = try_scan_code_escape(bytes, pos, syntax) {
        return next;
    }
    if let Some(next) = try_scan_code_comment(
        line,
        bytes,
        pos,
        line_number,
        syntax,
        &mut cursor.state,
        found,
    ) {
        return next;
    }
    if let Some(next) = try_scan_special_string_opener(bytes, pos, syntax, &mut cursor.state) {
        return next;
    }
    if syntax.js_regex_literals
        && let Some(next) = try_scan_js_regex_byte(bytes, pos, &mut cursor.js)
    {
        return next;
    }
    match bytes[pos] {
        b'"' => scan_double_quote_opener(bytes, pos, syntax.double_quote, &mut cursor.state),
        b'\'' => scan_single_quote_opener(line, bytes, pos, syntax.single_quote),
        b'`' => scan_backtick_opener(bytes, pos, syntax.backtick, &mut cursor.state),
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
    unclosed_state: ScanState,
    line_number: u32,
    state: &mut ScanState,
    found: &mut Vec<InlineSuppression>,
) -> usize {
    let rest = &line[start..];
    if let Some(end_offset) = rest.find(close) {
        record_directive(&rest[..end_offset], line_number, found);
        *state = ScanState::Code;
        return start + end_offset + close.len();
    }
    record_directive(rest, line_number, found);
    *state = unclosed_state;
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

fn triple_quote_opener(
    bytes: &[u8],
    pos: usize,
    mode: TripleQuoteMode,
) -> Option<(u8, bool, usize)> {
    let quote = bytes[pos];
    match mode {
        TripleQuoteMode::None => None,
        TripleQuoteMode::Escaped => {
            let allowed = quote == b'"' || quote == b'\'';
            (allowed && bytes.get(pos + 1) == Some(&quote) && bytes.get(pos + 2) == Some(&quote))
                .then_some((quote, false, 3))
        }
        TripleQuoteMode::RawDouble => {
            if quote != b'"' {
                return None;
            }
            let run = bytes[pos..]
                .iter()
                .take_while(|&&byte| byte == b'"')
                .count();
            (run >= 3).then_some((b'"', true, run))
        }
    }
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
        DoubleQuoteMode::MultilineBackslash => {
            *state = ScanState::RustDoubleQuote;
            pos + 1
        }
        DoubleQuoteMode::Doubled => skip_doubled_double_quoted(bytes, pos),
        DoubleQuoteMode::PlainNoEscape => skip_plain_quoted(bytes, pos, b'"'),
        DoubleQuoteMode::PowerShell => skip_powershell_double_quoted(bytes, pos),
    }
}

fn is_js_ident_byte(byte: u8) -> bool {
    is_ident_byte(byte) || byte == b'$'
}

fn is_js_regex_prefix_keyword(bytes: &[u8], end_idx: usize) -> bool {
    if !is_js_ident_byte(bytes[end_idx]) {
        return false;
    }
    let start = bytes[..=end_idx]
        .iter()
        .rposition(|&byte| !is_js_ident_byte(byte))
        .map_or(0, |idx| idx + 1);
    if start > 0 && bytes[start - 1] == b'.' {
        return false;
    }
    matches!(
        &bytes[start..=end_idx],
        b"return"
            | b"case"
            | b"throw"
            | b"in"
            | b"of"
            | b"typeof"
            | b"void"
            | b"delete"
            | b"yield"
            | b"await"
            | b"new"
            | b"else"
            | b"do"
            | b"export"
            | b"default"
    )
}

fn js_word_before(bytes: &[u8], pos: usize) -> Option<(usize, &[u8])> {
    let end = bytes[..pos]
        .iter()
        .rposition(|byte| !matches!(*byte, b' ' | b'\t'))?;
    if !is_js_ident_byte(bytes[end]) {
        return None;
    }
    let start = bytes[..=end]
        .iter()
        .rposition(|&byte| !is_js_ident_byte(byte))
        .map_or(0, |idx| idx + 1);
    let preceded_by_dot = bytes[..start]
        .iter()
        .rposition(|byte| !matches!(*byte, b' ' | b'\t'))
        .is_some_and(|idx| bytes[idx] == b'.');
    (!preceded_by_dot).then_some((start, &bytes[start..=end]))
}

fn is_js_control_flow_paren(bytes: &[u8], open_paren_pos: usize) -> bool {
    let Some((start, word)) = js_word_before(bytes, open_paren_pos) else {
        return false;
    };
    if matches!(word, b"if" | b"while" | b"for" | b"with") {
        return true;
    }
    word == b"await" && js_word_before(bytes, start).is_some_and(|(_, prev)| prev == b"for")
}

fn js_regex_can_start(bytes: &[u8], pos: usize, js: &JsRegexState) -> bool {
    let Some(prev_idx) = bytes[..pos]
        .iter()
        .rposition(|byte| !matches!(*byte, b' ' | b'\t'))
    else {
        return true;
    };
    let prev = bytes[prev_idx];
    if prev == b')' {
        return js.closed_control_paren_at(prev_idx);
    }
    if matches!(
        prev,
        b'=' | b'('
            | b'['
            | b'{'
            | b','
            | b':'
            | b';'
            | b'!'
            | b'&'
            | b'|'
            | b'?'
            | b'*'
            | b'%'
            | b'^'
            | b'~'
            | b'>'
    ) {
        return true;
    }
    if prev == b'<' {
        return prev_idx + 1 < pos;
    }
    if prev == b'+' || prev == b'-' {
        return prev_idx == 0 || bytes[prev_idx - 1] != prev;
    }
    is_js_regex_prefix_keyword(bytes, prev_idx)
}

fn is_comment_after_slash(bytes: &[u8], slash_pos: usize) -> bool {
    match bytes.get(slash_pos + 1) {
        Some(b'*') => true,
        Some(b'/') => bytes.get(slash_pos + 2) != Some(&b'/'),
        _ => false,
    }
}

fn scan_js_regex_literal(bytes: &[u8], pos: usize, js: &mut JsRegexState) -> usize {
    if !js_regex_can_start(bytes, pos, js) {
        return pos + 1;
    }
    find_js_regex_end(bytes, pos + 1, &mut js.failed_states).map_or(pos + 1, |end| end + 1)
}

fn regex_state_bit(in_class: bool) -> u8 {
    if in_class {
        FAILED_REGEX_IN_CLASS
    } else {
        FAILED_REGEX_OUTSIDE_CLASS
    }
}

fn advance_js_regex_byte(byte: u8, cursor: usize, in_class: &mut bool) -> usize {
    if byte == b'\\' {
        return cursor + 2;
    }
    if *in_class {
        *in_class = byte != b']';
    } else if byte == b'[' {
        *in_class = true;
    }
    cursor + 1
}

fn find_js_regex_end(bytes: &[u8], start: usize, failed_states: &mut Vec<u8>) -> Option<usize> {
    let mut cursor = start;
    let mut in_class = false;
    while cursor < bytes.len() {
        let bit = regex_state_bit(in_class);
        if failed_states
            .get(cursor)
            .is_some_and(|flags| flags & bit != 0)
        {
            mark_failed_regex_path(bytes, start, cursor, failed_states);
            return None;
        }
        let byte = bytes[cursor];
        if !in_class && byte == b'/' {
            if !is_comment_after_slash(bytes, cursor) {
                return Some(cursor);
            }
            mark_failed_regex_path(bytes, start, cursor + 1, failed_states);
            return None;
        }
        cursor = advance_js_regex_byte(byte, cursor, &mut in_class);
    }
    mark_failed_regex_path(bytes, start, bytes.len(), failed_states);
    None
}

fn mark_failed_regex_path(bytes: &[u8], start: usize, stop: usize, failed_states: &mut Vec<u8>) {
    if start >= stop {
        return;
    }
    if failed_states.len() < bytes.len() {
        failed_states.resize(bytes.len(), 0);
    }
    let mut cursor = start;
    let mut in_class = false;
    while cursor < stop {
        let bit = regex_state_bit(in_class);
        if failed_states[cursor] & bit != 0 {
            break;
        }
        failed_states[cursor] |= bit;
        cursor = advance_js_regex_byte(bytes[cursor], cursor, &mut in_class);
    }
}

fn scan_single_quote_opener(line: &str, bytes: &[u8], pos: usize, mode: SingleQuoteMode) -> usize {
    match mode {
        SingleQuoteMode::None => pos + 1,
        SingleQuoteMode::Backslash => skip_line_local_delim(bytes, pos, b'\'', Some(b'\\')),
        SingleQuoteMode::Doubled => skip_doubled_line_local(bytes, pos, b'\''),
        SingleQuoteMode::PlainNoEscape => skip_line_local_delim(bytes, pos, b'\'', None),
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

fn skip_line_local_delim(bytes: &[u8], pos: usize, delim: u8, escape: Option<u8>) -> usize {
    crate::scan::find_escaped_delimiter(bytes, pos + 1, delim, escape)
        .map_or(pos + 1, |end| end + 1)
}

fn find_doubled_delimiter(bytes: &[u8], start: usize, delim: u8) -> Option<usize> {
    let mut cursor = start;
    while cursor < bytes.len() {
        if bytes[cursor] == delim {
            if bytes.get(cursor + 1) == Some(&delim) {
                cursor += 2;
                continue;
            }
            return Some(cursor);
        }
        cursor += 1;
    }
    None
}

fn skip_doubled_line_local(bytes: &[u8], pos: usize, delim: u8) -> usize {
    find_doubled_delimiter(bytes, pos + 1, delim).map_or(pos + 1, |end| end + 1)
}

fn skip_doubled_double_quoted(bytes: &[u8], pos: usize) -> usize {
    find_doubled_delimiter(bytes, pos + 1, b'"').map_or(bytes.len(), |end| end + 1)
}

fn step_powershell_double_quote(
    bytes: &[u8],
    cursor: usize,
    frames: &mut Vec<PowerShellQuoteFrame>,
) -> usize {
    match bytes[cursor] {
        b'`' => (cursor + 2).min(bytes.len()),
        b'$' if bytes.get(cursor + 1) == Some(&b'(') => {
            frames.push(PowerShellQuoteFrame::Subexpr(1));
            cursor + 2
        }
        b'"' if bytes.get(cursor + 1) == Some(&b'"') => cursor + 2,
        b'"' => {
            frames.pop();
            cursor + 1
        }
        _ => cursor + 1,
    }
}

fn step_powershell_subexpr(
    bytes: &[u8],
    cursor: usize,
    frames: &mut Vec<PowerShellQuoteFrame>,
) -> usize {
    match bytes[cursor] {
        b'`' => (cursor + 2).min(bytes.len()),
        b'"' => {
            frames.push(PowerShellQuoteFrame::DoubleQuote);
            cursor + 1
        }
        b'\'' => skip_doubled_line_local(bytes, cursor, b'\''),
        b'(' => {
            if let Some(PowerShellQuoteFrame::Subexpr(depth)) = frames.last_mut() {
                *depth += 1;
            }
            cursor + 1
        }
        b')' => {
            if let Some(PowerShellQuoteFrame::Subexpr(depth)) = frames.last_mut() {
                *depth -= 1;
                if *depth == 0 {
                    frames.pop();
                }
            }
            cursor + 1
        }
        _ => cursor + 1,
    }
}

fn skip_powershell_double_quoted(bytes: &[u8], pos: usize) -> usize {
    let mut cursor = pos + 1;
    let mut frames = vec![PowerShellQuoteFrame::DoubleQuote];
    while cursor < bytes.len() {
        let Some(frame) = frames.last() else {
            return cursor;
        };
        cursor = match frame {
            PowerShellQuoteFrame::DoubleQuote => {
                step_powershell_double_quote(bytes, cursor, &mut frames)
            }
            PowerShellQuoteFrame::Subexpr(_) => step_powershell_subexpr(bytes, cursor, &mut frames),
        };
    }
    bytes.len()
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

fn scan_multiline_delim_end(
    bytes: &[u8],
    pos: usize,
    delim: u8,
    escape: Option<u8>,
    state: &mut ScanState,
) -> usize {
    match crate::scan::find_escaped_delimiter(bytes, pos, delim, escape) {
        Some(end) => {
            *state = ScanState::Code;
            end + 1
        }
        None => bytes.len(),
    }
}

fn scan_backtick_end(bytes: &[u8], pos: usize, mode: BacktickMode, state: &mut ScanState) -> usize {
    let escape = (mode == BacktickMode::MultilineBackslash).then_some(b'\\');
    scan_multiline_delim_end(bytes, pos, b'`', escape, state)
}

fn scan_triple_quote_end(
    bytes: &[u8],
    pos: usize,
    quote: u8,
    raw: bool,
    count: usize,
    state: &mut ScanState,
) -> usize {
    let mut cursor = pos;
    while cursor < bytes.len() {
        if !raw && bytes[cursor] == b'\\' {
            cursor = (cursor + 2).min(bytes.len());
            continue;
        }
        if bytes[cursor] == quote {
            let run = bytes[cursor..]
                .iter()
                .take_while(|&&byte| byte == quote)
                .count();
            if run >= count {
                *state = ScanState::Code;
                return cursor + if raw { run } else { count };
            }
            cursor += run;
            continue;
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
