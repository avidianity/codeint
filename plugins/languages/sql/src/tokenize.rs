use std::collections::BTreeSet;

use codeint_model::{LowerError, Token as ModelToken, TokenKind, token_text_hash};
use sqlparser::dialect::{
    Dialect, DuckDbDialect, GenericDialect, MsSqlDialect, MySqlDialect, PostgreSqlDialect,
    SQLiteDialect,
};
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Location, Token, TokenWithSpan, Tokenizer};

use crate::SqlDialect;
use crate::source_set::{is_pg_escaped_prefix, parse_dollar_tag};

pub(crate) struct ExpandedRoutineBody {
    pub(crate) outer_start: Location,
    pub(crate) tokens: Vec<TokenWithSpan>,
}

static GENERIC: GenericDialect = GenericDialect;
static POSTGRESQL: PostgreSqlDialect = PostgreSqlDialect {};
static MYSQL: MySqlDialect = MySqlDialect {};
static SQLITE: SQLiteDialect = SQLiteDialect {};
static DUCKDB: DuckDbDialect = DuckDbDialect;
static MSSQL: MsSqlDialect = MsSqlDialect {};

pub(crate) fn sqlparser_dialect(dialect: SqlDialect) -> &'static dyn Dialect {
    match dialect {
        SqlDialect::Generic => &GENERIC,
        SqlDialect::Postgresql => &POSTGRESQL,
        SqlDialect::Mysql => &MYSQL,
        SqlDialect::Sqlite => &SQLITE,
        SqlDialect::Duckdb => &DUCKDB,
        SqlDialect::Mssql => &MSSQL,
    }
}

pub(crate) struct TokenChunk {
    pub(crate) tokens: Vec<TokenWithSpan>,
    pub(crate) is_custom_delimited: bool,
}

pub(crate) struct TokenizedFile {
    pub(crate) chunks: Vec<TokenChunk>,
    pub(crate) command_lines: BTreeSet<u32>,
}

pub(crate) fn tokenize_source(
    source: &str,
    dialect: SqlDialect,
) -> Result<TokenizedFile, LowerError> {
    let normalized = normalize_source(source);
    match dialect {
        SqlDialect::Mysql => tokenize_mysql(&normalized),
        SqlDialect::Mssql => tokenize_mssql(&normalized),
        SqlDialect::Duckdb | SqlDialect::Postgresql => {
            tokenize_with_cli_commands(&normalized, dialect)
        }
        SqlDialect::Generic | SqlDialect::Sqlite => tokenize_plain(&normalized, dialect),
    }
}

fn normalize_source(source: &str) -> String {
    let stripped = source.strip_prefix('\u{feff}').unwrap_or(source);
    if stripped.contains('\r') {
        stripped.replace("\r\n", "\n").replace('\r', " ")
    } else {
        stripped.to_owned()
    }
}

fn tokenize_plain(source: &str, dialect: SqlDialect) -> Result<TokenizedFile, LowerError> {
    let tokens = run_tokenizer(source, dialect, 1)?;
    Ok(TokenizedFile {
        chunks: vec![TokenChunk {
            tokens,
            is_custom_delimited: false,
        }],
        command_lines: BTreeSet::new(),
    })
}

fn run_tokenizer(
    source: &str,
    dialect: SqlDialect,
    base_line: u32,
) -> Result<Vec<TokenWithSpan>, LowerError> {
    let mut tokens = Tokenizer::new(sqlparser_dialect(dialect), source)
        .tokenize_with_location()
        .map_err(|err| LowerError::Unparsable {
            message: err.to_string(),
        })?;
    let line_offset = u64::from(base_line.saturating_sub(1));
    if line_offset > 0 {
        shift_token_lines(&mut tokens, line_offset);
    }
    Ok(tokens)
}

pub(crate) fn tokenize_pg_routine_body(body: &str, base_line: u32) -> Option<Vec<TokenWithSpan>> {
    let mut tokens = Tokenizer::new(&POSTGRESQL, body)
        .tokenize_with_location()
        .ok()?;
    let line_offset = u64::from(base_line.saturating_sub(1));
    if line_offset > 0 {
        shift_token_lines(&mut tokens, line_offset);
    }
    Some(tokens)
}

fn shift_token_lines(tokens: &mut [TokenWithSpan], offset: u64) {
    for tok in tokens {
        if tok.span.start.line > 0 {
            tok.span.start.line = tok.span.start.line.saturating_add(offset);
        }
        if tok.span.end.line > 0 {
            tok.span.end.line = tok.span.end.line.saturating_add(offset);
        }
    }
}

#[derive(Clone, Copy)]
struct ScanMode {
    nested_comments: bool,
    mysql: bool,
    mssql: bool,
}

impl ScanMode {
    const PG_OR_DUCKDB: Self = Self {
        nested_comments: true,
        mysql: false,
        mssql: false,
    };
    const MYSQL: Self = Self {
        nested_comments: false,
        mysql: true,
        mssql: false,
    };
    const MSSQL: Self = Self {
        nested_comments: true,
        mysql: false,
        mssql: true,
    };
}

#[derive(Clone, PartialEq, Eq)]
enum ScanState {
    Normal,
    SingleQuote { backslash_escape: bool },
    DoubleQuote,
    Backtick,
    Bracket,
    BlockComment(usize),
    DollarQuote(Vec<u8>),
    CopyPayload,
}

struct PgCopyTracker {
    at_statement_start: bool,
    in_copy_statement: bool,
    paren_depth: usize,
    saw_from_keyword: bool,
    saw_from_stdin: bool,
    pending_payload: bool,
}

impl PgCopyTracker {
    fn new() -> Self {
        Self {
            at_statement_start: true,
            in_copy_statement: false,
            paren_depth: 0,
            saw_from_keyword: false,
            saw_from_stdin: false,
            pending_payload: false,
        }
    }

    fn observe_line(&mut self, line: &str, state: &mut ScanState) {
        let bytes = line.strip_suffix('\r').unwrap_or(line).as_bytes();
        let mut pos = 0usize;
        while pos < bytes.len() {
            if *state != ScanState::Normal {
                pos = step_scan_state(bytes, pos, state, ScanMode::PG_OR_DUCKDB);
                continue;
            }
            pos = self.step_normal_byte(bytes, pos, state);
        }
        if self.pending_payload && *state == ScanState::Normal {
            self.pending_payload = false;
            *state = ScanState::CopyPayload;
        }
    }

    fn step_normal_byte(&mut self, bytes: &[u8], pos: usize, state: &mut ScanState) -> usize {
        let ch = bytes[pos];
        if ch.is_ascii_whitespace() {
            return pos + 1;
        }
        if let Some(next) = try_enter_comment(bytes, pos, state, false) {
            return next;
        }
        if let Some(next) = try_enter_quote(bytes, pos, state, ScanMode::PG_OR_DUCKDB) {
            self.observe_non_keyword_token();
            return next;
        }
        if ch == b';' {
            self.observe_semicolon();
            return pos + 1;
        }
        if is_sql_word_start(ch) {
            let mut end = pos + 1;
            while end < bytes.len() && is_sql_word_continue(bytes[end]) {
                end += 1;
            }
            self.observe_word(&bytes[pos..end]);
            return end;
        }
        if ch == b'(' {
            self.paren_depth = self.paren_depth.saturating_add(1);
        } else if ch == b')' {
            self.paren_depth = self.paren_depth.saturating_sub(1);
        }
        self.observe_non_keyword_token();
        pos + 1
    }

    fn observe_word(&mut self, word: &[u8]) {
        self.pending_payload = false;
        if self.at_statement_start {
            self.at_statement_start = false;
            self.in_copy_statement = word.eq_ignore_ascii_case(b"COPY");
            self.paren_depth = 0;
            self.saw_from_keyword = false;
            self.saw_from_stdin = false;
            return;
        }
        if !self.in_copy_statement || self.paren_depth > 0 {
            return;
        }
        if self.saw_from_keyword && word.eq_ignore_ascii_case(b"STDIN") {
            self.saw_from_stdin = true;
            self.saw_from_keyword = false;
        } else {
            self.saw_from_keyword = word.eq_ignore_ascii_case(b"FROM");
        }
    }

    fn observe_non_keyword_token(&mut self) {
        self.pending_payload = false;
        self.at_statement_start = false;
        self.saw_from_keyword = false;
    }

    fn observe_semicolon(&mut self) {
        self.pending_payload = self.saw_from_stdin;
        self.at_statement_start = true;
        self.in_copy_statement = false;
        self.paren_depth = 0;
        self.saw_from_keyword = false;
        self.saw_from_stdin = false;
    }
}

fn is_sql_word_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_'
}

fn is_sql_word_continue(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$'
}

fn tokenize_with_cli_commands(
    source: &str,
    dialect: SqlDialect,
) -> Result<TokenizedFile, LowerError> {
    let mut state = ScanState::Normal;
    let mut copy_tracker = PgCopyTracker::new();
    let mut cleaned = String::with_capacity(source.len());
    let mut command_lines = BTreeSet::new();

    for (idx, line) in source.split('\n').enumerate() {
        let line_no = u32::try_from(idx + 1).map_err(|_| LowerError::TooLarge)?;
        if idx > 0 {
            cleaned.push('\n');
        }
        process_cli_line(
            line,
            line_no,
            dialect,
            &mut state,
            &mut copy_tracker,
            &mut cleaned,
            &mut command_lines,
        );
    }

    let tokens = run_tokenizer(&cleaned, dialect, 1)?;
    Ok(TokenizedFile {
        chunks: vec![TokenChunk {
            tokens,
            is_custom_delimited: false,
        }],
        command_lines,
    })
}

fn process_cli_line(
    line: &str,
    line_no: u32,
    dialect: SqlDialect,
    state: &mut ScanState,
    copy_tracker: &mut PgCopyTracker,
    cleaned: &mut String,
    command_lines: &mut BTreeSet<u32>,
) {
    if *state == ScanState::CopyPayload {
        cleaned.push_str(line);
        if line.strip_suffix('\r').unwrap_or(line) == "\\." {
            *state = ScanState::Normal;
        }
        return;
    }
    if *state == ScanState::Normal && is_cli_command_line(line, dialect) {
        command_lines.insert(line_no);
        return;
    }
    cleaned.push_str(line);
    if dialect == SqlDialect::Postgresql {
        copy_tracker.observe_line(line, state);
    } else {
        advance_scan_state(line, state, ScanMode::PG_OR_DUCKDB);
    }
}

fn is_cli_command_line(line: &str, dialect: SqlDialect) -> bool {
    let trimmed = line.trim_start();
    match dialect {
        SqlDialect::Duckdb => trimmed
            .strip_prefix('.')
            .and_then(|rest| rest.chars().next())
            .is_some_and(|ch| ch.is_ascii_alphabetic()),
        SqlDialect::Postgresql => trimmed.starts_with('\\'),
        _ => false,
    }
}

struct RawChunk {
    text: String,
    base_line: u32,
    is_custom_delimited: bool,
}

fn tokenize_mysql(source: &str) -> Result<TokenizedFile, LowerError> {
    let raw_chunks = split_mysql_by_delimiters(source)?;
    tokenize_raw_chunks(raw_chunks, SqlDialect::Mysql, BTreeSet::new())
}

fn tokenize_raw_chunks(
    raw_chunks: Vec<RawChunk>,
    dialect: SqlDialect,
    command_lines: BTreeSet<u32>,
) -> Result<TokenizedFile, LowerError> {
    let mut chunks = Vec::with_capacity(raw_chunks.len());
    for raw in raw_chunks {
        if raw.text.trim().is_empty() {
            continue;
        }
        let tokens = run_tokenizer(&raw.text, dialect, raw.base_line)?;
        chunks.push(TokenChunk {
            tokens,
            is_custom_delimited: raw.is_custom_delimited,
        });
    }
    Ok(TokenizedFile {
        chunks,
        command_lines,
    })
}

struct ChunkBuilder {
    state: ScanState,
    out: Vec<RawChunk>,
    buf: String,
    base_line: u32,
}

impl ChunkBuilder {
    fn new() -> Self {
        Self {
            state: ScanState::Normal,
            out: Vec::new(),
            buf: String::new(),
            base_line: 1,
        }
    }

    fn flush(&mut self, is_custom_delimited: bool, next_base_line: u32) {
        flush_raw_chunk(
            &mut self.buf,
            self.base_line,
            is_custom_delimited,
            &mut self.out,
        );
        self.base_line = next_base_line;
    }

    fn push_line(&mut self, line: &str, line_no: u32, mode: ScanMode) {
        append_line_to_buf(&mut self.buf, &mut self.base_line, line, line_no);
        advance_scan_state(line, &mut self.state, mode);
    }

    fn push_blank_placeholder(&mut self) {
        if !self.buf.is_empty() {
            self.buf.push('\n');
        }
    }
}

fn split_mysql_by_delimiters(source: &str) -> Result<Vec<RawChunk>, LowerError> {
    let mut active_delim = ";".to_owned();
    let mut builder = ChunkBuilder::new();

    for (idx, line) in source.split('\n').enumerate() {
        let line_no = u32::try_from(idx + 1).map_err(|_| LowerError::TooLarge)?;
        if builder.state == ScanState::Normal
            && let Some(new_delim) = parse_mysql_delimiter_directive(line)
        {
            builder.flush(active_delim != ";", line_no + 1);
            active_delim = new_delim;
            continue;
        }
        if active_delim == ";" {
            builder.push_line(line, line_no, ScanMode::MYSQL);
        } else {
            process_custom_delim_line(
                line,
                line_no,
                &active_delim,
                &mut builder.state,
                &mut builder.buf,
                &mut builder.base_line,
                &mut builder.out,
            );
        }
    }

    builder.flush(active_delim != ";", 1);
    Ok(builder.out)
}

fn parse_mysql_delimiter_directive(line: &str) -> Option<String> {
    let trimmed = line.trim();
    let rest = trimmed
        .get(..9)
        .filter(|prefix| prefix.eq_ignore_ascii_case("DELIMITER"))
        .and_then(|_| trimmed.get(9..))?;
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let delim = rest.split_whitespace().next()?;
    (!delim.is_empty()).then(|| delim.to_owned())
}

fn append_line_to_buf(buf: &mut String, base_line: &mut u32, line: &str, line_no: u32) {
    if buf.is_empty() {
        *base_line = line_no;
    } else {
        buf.push('\n');
    }
    buf.push_str(line);
}

fn flush_raw_chunk(
    buf: &mut String,
    base_line: u32,
    is_custom_delimited: bool,
    out: &mut Vec<RawChunk>,
) {
    if !buf.trim().is_empty() {
        out.push(RawChunk {
            text: std::mem::take(buf),
            base_line,
            is_custom_delimited,
        });
    } else {
        buf.clear();
    }
}

fn process_custom_delim_line(
    line: &str,
    line_no: u32,
    delim: &str,
    state: &mut ScanState,
    buf: &mut String,
    base_line: &mut u32,
    out: &mut Vec<RawChunk>,
) {
    let bytes = line.as_bytes();
    let delim_bytes = delim.as_bytes();
    let mut pos = 0usize;
    let mut seg_start = 0usize;

    while pos < bytes.len() {
        if *state == ScanState::Normal && bytes[pos..].starts_with(delim_bytes) {
            append_segment(
                buf,
                base_line,
                &line[seg_start..pos],
                line_no,
                seg_start == 0,
            );
            flush_raw_chunk(buf, *base_line, true, out);
            pos += delim_bytes.len();
            seg_start = pos;
            *base_line = line_no;
            continue;
        }
        pos = step_scan_state(bytes, pos, state, ScanMode::MYSQL);
    }

    if seg_start < line.len() {
        append_segment(buf, base_line, &line[seg_start..], line_no, seg_start == 0);
    } else if !buf.is_empty() && seg_start == 0 {
        buf.push('\n');
    }
}

fn tokenize_mssql(source: &str) -> Result<TokenizedFile, LowerError> {
    let (raw_batches, command_lines) = split_mssql_batches(source)?;
    tokenize_raw_chunks(raw_batches, SqlDialect::Mssql, command_lines)
}

fn split_mssql_batches(source: &str) -> Result<(Vec<RawChunk>, BTreeSet<u32>), LowerError> {
    let mut builder = ChunkBuilder::new();
    let mut command_lines = BTreeSet::new();

    for (idx, line) in source.split('\n').enumerate() {
        let line_no = u32::try_from(idx + 1).map_err(|_| LowerError::TooLarge)?;
        if let Some(go_line) = MssqlGoLine::parse(line, &builder.state) {
            builder.end_batch_at_go_line(go_line, line_no);
            continue;
        }
        if builder.state == ScanState::Normal && is_sqlcmd_directive_line(line) {
            command_lines.insert(line_no);
            builder.push_blank_placeholder();
            continue;
        }
        builder.push_line(line, line_no, ScanMode::MSSQL);
    }

    builder.flush(false, 1);
    Ok((builder.out, command_lines))
}

struct MssqlGoLine<'line> {
    comment_closed_before_go: Option<&'line str>,
    comment_opened_after_go: Option<String>,
}

impl<'line> MssqlGoLine<'line> {
    fn parse(line: &'line str, state: &ScanState) -> Option<Self> {
        let starts_in_comment = match state {
            ScanState::Normal => false,
            ScanState::BlockComment(_) => true,
            _ => return None,
        };
        let mut scan_state = state.clone();
        let code = code_outside_comments(line, &mut scan_state)?;
        let go_start = code.iter().position(|byte| !byte.is_ascii_whitespace())?;
        let go_end = code.iter().rposition(|byte| !byte.is_ascii_whitespace())? + 1;
        if !is_go_command(&code[go_start..go_end]) {
            return None;
        }
        Some(Self {
            comment_closed_before_go: starts_in_comment.then(|| &line[..go_start]),
            comment_opened_after_go: (scan_state != ScanState::Normal)
                .then(|| format!("{}{}", " ".repeat(go_end), &line[go_end..])),
        })
    }
}

impl ChunkBuilder {
    fn end_batch_at_go_line(&mut self, go_line: MssqlGoLine<'_>, line_no: u32) {
        if let Some(comment_tail) = go_line.comment_closed_before_go {
            self.push_line(comment_tail, line_no, ScanMode::MSSQL);
        }
        self.flush(false, line_no + 1);
        if let Some(comment_head) = go_line.comment_opened_after_go {
            self.push_line(&comment_head, line_no, ScanMode::MSSQL);
        }
    }
}

fn code_outside_comments(line: &str, state: &mut ScanState) -> Option<Vec<u8>> {
    let bytes = line.as_bytes();
    let mut code = vec![b' '; bytes.len()];
    let mut pos = 0usize;
    while pos < bytes.len() {
        let was_normal = *state == ScanState::Normal;
        let next = step_scan_state(bytes, pos, state, ScanMode::MSSQL);
        match state {
            ScanState::Normal if was_normal && next == pos + 1 => code[pos] = bytes[pos],
            ScanState::Normal | ScanState::BlockComment(_) => {}
            _ => return None,
        }
        pos = next;
    }
    Some(code)
}

fn is_go_command(code: &[u8]) -> bool {
    let mut parts = code
        .split(u8::is_ascii_whitespace)
        .filter(|part| !part.is_empty());
    let Some(keyword) = parts.next() else {
        return false;
    };
    if !keyword.eq_ignore_ascii_case(b"GO") {
        return false;
    }
    match parts.next() {
        None => true,
        Some(count) => {
            parts.next().is_none()
                && count.iter().all(u8::is_ascii_digit)
                && count.iter().any(|&b| b != b'0')
        }
    }
}

fn is_sqlcmd_directive_line(line: &str) -> bool {
    line.trim_start().strip_prefix(':').is_some_and(|rest| {
        rest.starts_with("!!")
            || rest
                .chars()
                .next()
                .is_some_and(|ch| ch.is_ascii_alphabetic())
    })
}

fn append_segment(
    buf: &mut String,
    base_line: &mut u32,
    segment: &str,
    line_no: u32,
    at_line_start: bool,
) {
    if buf.is_empty() {
        *base_line = line_no;
    } else if at_line_start {
        buf.push('\n');
    }
    buf.push_str(segment);
}

fn advance_scan_state(line: &str, state: &mut ScanState, mode: ScanMode) {
    let bytes = line.as_bytes();
    let mut pos = 0usize;
    while pos < bytes.len() {
        pos = step_scan_state(bytes, pos, state, mode);
    }
}

fn step_scan_state(bytes: &[u8], pos: usize, state: &mut ScanState, mode: ScanMode) -> usize {
    match state {
        ScanState::Normal => step_normal_state(bytes, pos, state, mode),
        ScanState::SingleQuote { backslash_escape } => {
            let escape = *backslash_escape;
            step_quote_state(bytes, pos, b'\'', escape, state)
        }
        ScanState::DoubleQuote => step_quote_state(bytes, pos, b'"', mode.mysql, state),
        ScanState::Backtick => step_quote_state(bytes, pos, b'`', false, state),
        ScanState::Bracket => step_quote_state(bytes, pos, b']', false, state),
        ScanState::BlockComment(depth) => {
            step_block_comment_state(bytes, pos, *depth, mode.nested_comments, state)
        }
        ScanState::DollarQuote(tag) => step_dollar_quote_state(bytes, pos, tag.clone(), state),
        ScanState::CopyPayload => bytes.len(),
    }
}

fn step_normal_state(bytes: &[u8], pos: usize, state: &mut ScanState, mode: ScanMode) -> usize {
    if let Some(next) = try_enter_comment(bytes, pos, state, mode.mysql) {
        return next;
    }
    try_enter_quote(bytes, pos, state, mode).unwrap_or(pos + 1)
}

fn try_enter_comment(
    bytes: &[u8],
    pos: usize,
    state: &mut ScanState,
    mysql_mode: bool,
) -> Option<usize> {
    let ch = bytes[pos];
    if ch == b'-' && bytes.get(pos + 1) == Some(&b'-') {
        return Some(bytes.len());
    }
    if mysql_mode && ch == b'#' {
        return Some(bytes.len());
    }
    if ch == b'/' && bytes.get(pos + 1) == Some(&b'*') {
        *state = ScanState::BlockComment(1);
        return Some(pos + 2);
    }
    None
}

fn try_enter_quote(
    bytes: &[u8],
    pos: usize,
    state: &mut ScanState,
    mode: ScanMode,
) -> Option<usize> {
    match bytes[pos] {
        b'\'' => Some(enter_single_quote(bytes, pos, state, mode)),
        b'"' => enter_simple_quote(pos, ScanState::DoubleQuote, state),
        b'[' if mode.mssql => enter_simple_quote(pos, ScanState::Bracket, state),
        b'`' if !mode.mssql => enter_simple_quote(pos, ScanState::Backtick, state),
        b'$' if !mode.mysql && !mode.mssql => enter_dollar_quote(bytes, pos, state),
        _ => None,
    }
}

fn enter_single_quote(bytes: &[u8], pos: usize, state: &mut ScanState, mode: ScanMode) -> usize {
    let backslash_escape = mode.mysql || (!mode.mssql && is_pg_escaped_prefix(bytes, pos));
    *state = ScanState::SingleQuote { backslash_escape };
    pos + 1
}

fn enter_simple_quote(pos: usize, next_state: ScanState, state: &mut ScanState) -> Option<usize> {
    *state = next_state;
    Some(pos + 1)
}

fn enter_dollar_quote(bytes: &[u8], pos: usize, state: &mut ScanState) -> Option<usize> {
    let tag = parse_dollar_tag(bytes, pos)?;
    let len = tag.len();
    *state = ScanState::DollarQuote(tag.to_vec());
    Some(pos + len)
}

fn step_quote_state(
    bytes: &[u8],
    pos: usize,
    quote: u8,
    backslash_escape: bool,
    state: &mut ScanState,
) -> usize {
    if backslash_escape && bytes[pos] == b'\\' && pos + 1 < bytes.len() {
        return pos + 2;
    }
    if bytes[pos] == quote {
        if bytes.get(pos + 1) == Some(&quote) {
            return pos + 2;
        }
        *state = ScanState::Normal;
    }
    pos + 1
}

fn step_block_comment_state(
    bytes: &[u8],
    pos: usize,
    depth: usize,
    nested: bool,
    state: &mut ScanState,
) -> usize {
    if nested && bytes[pos] == b'/' && bytes.get(pos + 1) == Some(&b'*') {
        *state = ScanState::BlockComment(depth + 1);
        return pos + 2;
    }
    if bytes[pos] == b'*' && bytes.get(pos + 1) == Some(&b'/') {
        *state = if depth <= 1 {
            ScanState::Normal
        } else {
            ScanState::BlockComment(depth - 1)
        };
        return pos + 2;
    }
    pos + 1
}

fn step_dollar_quote_state(bytes: &[u8], pos: usize, tag: Vec<u8>, state: &mut ScanState) -> usize {
    if bytes[pos..].starts_with(&tag) {
        *state = ScanState::Normal;
        return pos + tag.len();
    }
    pos + 1
}

pub(crate) fn collect_statement_lines_and_tokens(
    tokens: &[TokenWithSpan],
    routine_bodies: &[ExpandedRoutineBody],
    code_lines: &mut BTreeSet<u32>,
    out: &mut Vec<ModelToken>,
) {
    let mut body_idx = 0usize;
    for tok in tokens {
        if matches!(tok.token, Token::Whitespace(_) | Token::EOF) {
            continue;
        }
        if matches!(tok.token, Token::DollarQuotedString(_))
            && let Some(body) = routine_bodies.get(body_idx)
            && body.outer_start == tok.span.start
        {
            body_idx += 1;
            collect_dollar_body(tok, &body.tokens, code_lines, out);
            continue;
        }
        insert_span_lines(tok, code_lines);
        if let Some(model_tok) = to_model_token(tok) {
            out.push(model_tok);
        }
    }
}

fn collect_dollar_body(
    outer: &TokenWithSpan,
    body_tokens: &[TokenWithSpan],
    code_lines: &mut BTreeSet<u32>,
    out: &mut Vec<ModelToken>,
) {
    if outer.span.start.line > 0 {
        code_lines.insert(outer.span.start.line as u32);
    }
    if outer.span.end.line > 0 {
        code_lines.insert(outer.span.end.line as u32);
    }
    for tok in body_tokens {
        if matches!(tok.token, Token::Whitespace(_) | Token::EOF) {
            continue;
        }
        insert_span_lines(tok, code_lines);
        if let Some(model_tok) = to_model_token(tok) {
            out.push(model_tok);
        }
    }
}

fn insert_span_lines(tok: &TokenWithSpan, code_lines: &mut BTreeSet<u32>) {
    let start = tok.span.start.line as u32;
    let end = tok.span.end.line as u32;
    if start == 0 {
        return;
    }
    let last = end.max(start);
    for line in start..=last {
        code_lines.insert(line);
    }
}

fn to_model_token(tok: &TokenWithSpan) -> Option<ModelToken> {
    if matches!(tok.token, Token::Whitespace(_) | Token::EOF) {
        return None;
    }
    let line = tok.span.start.line as u32;
    let (kind, normalized_text) = classify_token(&tok.token);
    Some(ModelToken {
        kind,
        text_hash: token_text_hash(&normalized_text),
        line,
    })
}

fn classify_token(token: &Token) -> (TokenKind, String) {
    match token {
        Token::Word(word) => {
            if word.quote_style.is_none() && word.keyword != Keyword::NoKeyword {
                (TokenKind::Other, word.value.to_ascii_uppercase())
            } else {
                (TokenKind::Identifier, word.value.clone())
            }
        }
        Token::Number(_, _)
        | Token::SingleQuotedString(_)
        | Token::DoubleQuotedString(_)
        | Token::TripleSingleQuotedString(_)
        | Token::TripleDoubleQuotedString(_)
        | Token::DollarQuotedString(_)
        | Token::SingleQuotedByteStringLiteral(_)
        | Token::DoubleQuotedByteStringLiteral(_)
        | Token::TripleSingleQuotedByteStringLiteral(_)
        | Token::TripleDoubleQuotedByteStringLiteral(_)
        | Token::SingleQuotedRawStringLiteral(_)
        | Token::DoubleQuotedRawStringLiteral(_)
        | Token::TripleSingleQuotedRawStringLiteral(_)
        | Token::TripleDoubleQuotedRawStringLiteral(_)
        | Token::NationalStringLiteral(_)
        | Token::QuoteDelimitedStringLiteral(_)
        | Token::NationalQuoteDelimitedStringLiteral(_)
        | Token::EscapedStringLiteral(_)
        | Token::UnicodeStringLiteral(_)
        | Token::HexStringLiteral(_) => (TokenKind::Literal, token.to_string()),
        _ => (TokenKind::Other, token.to_string()),
    }
}
