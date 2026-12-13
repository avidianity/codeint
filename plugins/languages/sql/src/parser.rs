use codeint_model::RepoPath;
use sqlparser::ast::Statement;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan};

use crate::SqlDialect;
use crate::statements::{find_matching_rparen, is_unquoted_kw};
use crate::tokenize::sqlparser_dialect;

const MAX_PARSED_STATEMENT_TOKENS: usize = 12_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RejectedSqlStatement {
    pub path: RepoPath,
    pub line: u32,
    pub dialect: SqlDialect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SqlStatementOrigin {
    TopLevel,
    RecoveredRoutineBody,
    RecoveredPrincipalGuard {
        password: Option<RecoveredPasswordLiteral>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecoveredPasswordLiteral {
    pub line: u32,
    pub is_empty: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedSqlStatement {
    pub start_line: u32,
    pub end_line: u32,
    pub statement: Statement,
    pub origin: SqlStatementOrigin,
    pub tokens: Vec<TokenWithSpan>,
}

pub(crate) fn parse_single_statement(
    dialect: SqlDialect,
    tokens: &[TokenWithSpan],
) -> Option<(Statement, SqlStatementOrigin)> {
    let code: Vec<_> = tokens
        .iter()
        .filter(|token| !matches!(token.token, Token::Whitespace(_)))
        .collect();
    if code.len() > MAX_PARSED_STATEMENT_TOKENS {
        return None;
    }
    if let Some(statement) = parse(dialect, tokens.to_vec()) {
        return Some((statement, SqlStatementOrigin::TopLevel));
    }
    if dialect != SqlDialect::Mssql {
        return None;
    }
    parse_mssql_fallback(&code)
}

fn parse(dialect: SqlDialect, tokens: Vec<TokenWithSpan>) -> Option<Statement> {
    let mut parser = Parser::new(sqlparser_dialect(dialect)).with_tokens_with_locations(tokens);
    let mut statements = parser.parse_statements().ok()?;
    if statements.len() == 1 {
        statements.pop()
    } else {
        None
    }
}

fn parse_mssql_fallback(code: &[&TokenWithSpan]) -> Option<(Statement, SqlStatementOrigin)> {
    let kw = |i: usize, word| code.get(i).is_some_and(|t| is_unquoted_kw(t, word));
    if let Some(guard) = principal_guard(code) {
        return Some(guard);
    }
    if (kw(0, "IF") || kw(1, "TABLE"))
        && code
            .windows(2)
            .any(|w| is_unquoted_kw(w[0], "CREATE") && is_unquoted_kw(w[1], "TABLE"))
    {
        return parse_storage_ddl(code).map(|ddl| (ddl, SqlStatementOrigin::TopLevel));
    }
    parse_routine_body(code).map(|body| (body, SqlStatementOrigin::RecoveredRoutineBody))
}

fn parse_routine_body(code: &[&TokenWithSpan]) -> Option<Statement> {
    let kw = |i: usize, word| code.get(i).is_some_and(|t| is_unquoted_kw(t, word));
    let (kind, body) = routine_header(code)?;
    let first = code.get(body)?;
    let mut tokens: Vec<_> = code[body..].iter().copied().cloned().collect();
    if !kw(body, "BEGIN") && !kw(kind, "FUNCTION") {
        tokens.insert(
            0,
            TokenWithSpan::new(Token::make_keyword("BEGIN"), first.span),
        );
        tokens.push(TokenWithSpan::new(
            Token::make_keyword("END"),
            code.last()?.span,
        ));
    }
    parse(SqlDialect::Mssql, tokens)
}

fn principal_guard(code: &[&TokenWithSpan]) -> Option<(Statement, SqlStatementOrigin)> {
    let kw = |i: usize, word| code.get(i).is_some_and(|t| is_unquoted_kw(t, word));
    if !(kw(0, "IF")
        && kw(1, "NOT")
        && kw(2, "EXISTS")
        && matches!(code.get(3)?.token, Token::LParen))
    {
        return None;
    }
    let end = find_matching_rparen(code, 3)?;
    let principal = principal_definition(&code[end + 1..])?;
    let guard = parse(
        SqlDialect::Mssql,
        code[4..end].iter().copied().cloned().collect(),
    )?;
    let password = match principal {
        RecognizedPrincipal::WithPassword(value) => Some(RecoveredPasswordLiteral {
            line: value.span.start.line as u32,
            is_empty: is_empty_string_literal(value),
        }),
        RecognizedPrincipal::WithoutPassword => None,
    };
    Some((
        guard,
        SqlStatementOrigin::RecoveredPrincipalGuard { password },
    ))
}

enum RecognizedPrincipal<'a> {
    WithoutPassword,
    WithPassword(&'a TokenWithSpan),
}

fn is_empty_string_literal(token: &TokenWithSpan) -> bool {
    matches!(
        &token.token,
        Token::SingleQuotedString(text) | Token::NationalStringLiteral(text) if text.is_empty()
    )
}

fn routine_header(code: &[&TokenWithSpan]) -> Option<(usize, usize)> {
    let kw = |i: usize, word| code.get(i).is_some_and(|t| is_unquoted_kw(t, word));
    if !(kw(0, "ALTER") || kw(0, "CREATE")) {
        return None;
    }
    let kind = if kw(1, "OR") && kw(2, "ALTER") { 3 } else { 1 };
    if !["PROC", "PROCEDURE", "FUNCTION", "TRIGGER"]
        .iter()
        .any(|word| kw(kind, word))
    {
        return None;
    }
    let body = (kind + 2..code.len())
        .find(|&i| kw(i, "AS") && !kw(i - 1, "EXECUTE") && !kw(i - 1, "EXEC"))?
        + 1;
    Some((kind, body))
}

fn parse_storage_ddl(code: &[&TokenWithSpan]) -> Option<Statement> {
    let mut normalized = Vec::new();
    let mut i = 0;
    while i < code.len() {
        let token = code[i];
        let after_group = i > 0 && matches!(code[i - 1].token, Token::RParen);
        if after_group
            && is_unquoted_kw(token, "WITH")
            && matches!(code.get(i + 1)?.token, Token::LParen)
        {
            i = find_matching_rparen(code, i + 1)? + 1;
        } else if after_group && filegroup_clause(&code[i..]) {
            i += 2;
        } else if clustered_key(code, i) {
            i += 1;
        } else {
            normalized.push(token.clone());
            i += 1;
        }
    }
    parse(SqlDialect::Mssql, normalized)
}

fn filegroup_clause(code: &[&TokenWithSpan]) -> bool {
    matches!(code,[on,group,..] if is_unquoted_kw(on,"ON") && matches!(&group.token,Token::Word(w) if w.quote_style==Some('[')))
}

fn clustered_key(code: &[&TokenWithSpan], i: usize) -> bool {
    i > 0 && is_unquoted_kw(code[i], "CLUSTERED") && is_unquoted_kw(code[i - 1], "KEY")
}

fn principal_definition<'a>(mut code: &[&'a TokenWithSpan]) -> Option<RecognizedPrincipal<'a>> {
    let trim = |t: &&TokenWithSpan| matches!(t.token, Token::SemiColon);
    if code.last().is_some_and(trim) {
        code = &code[..code.len() - 1];
    }
    if let [first, inner @ .., last] = code
        && is_unquoted_kw(first, "BEGIN")
        && is_unquoted_kw(last, "END")
    {
        code = inner;
        if code.last().is_some_and(trim) {
            code = &code[..code.len() - 1];
        }
    }
    let [create, kind, name, rest @ ..] = code else {
        return None;
    };
    if !is_unquoted_kw(create, "CREATE") || !matches!(name.token, Token::Word(_)) {
        return None;
    }
    principal_clause(kind, rest)
}

fn principal_clause<'a>(
    kind: &TokenWithSpan,
    rest: &[&'a TokenWithSpan],
) -> Option<RecognizedPrincipal<'a>> {
    let recognized = match rest {
        [for_kw, login, user] if is_unquoted_kw(kind, "USER") => {
            is_unquoted_kw(for_kw, "FOR")
                && is_unquoted_kw(login, "LOGIN")
                && matches!(user.token, Token::Word(_))
        }
        [from, windows] if is_unquoted_kw(kind, "LOGIN") => {
            is_unquoted_kw(from, "FROM") && is_unquoted_kw(windows, "WINDOWS")
        }
        [with, password, eq, value] if is_unquoted_kw(kind, "LOGIN") => {
            return password_clause(with, password, eq, value)
                .then_some(RecognizedPrincipal::WithPassword(value));
        }
        _ => false,
    };
    recognized.then_some(RecognizedPrincipal::WithoutPassword)
}

fn password_clause(
    with: &TokenWithSpan,
    password: &TokenWithSpan,
    eq: &TokenWithSpan,
    value: &TokenWithSpan,
) -> bool {
    is_unquoted_kw(with, "WITH")
        && is_unquoted_kw(password, "PASSWORD")
        && eq.token == Token::Eq
        && matches!(
            value.token,
            Token::SingleQuotedString(_) | Token::NationalStringLiteral(_)
        )
}
