use std::collections::BTreeSet;

use crate::functions::skip_newlines;
use crate::lexer::{PsToken, PsTokenKind};

use super::{emit_line, normalize_var_name, unquote_ps_string};

const SECRET_NAME_STEMS: &[&str] = &[
    "password",
    "passwd",
    "secret",
    "token",
    "apikey",
    "api_key",
    "privatekey",
    "private_key",
    "accesskey",
    "access_key",
    "authkey",
    "auth_key",
    "clientsecret",
    "client_secret",
    "signingkey",
    "signing_key",
    "encryptionkey",
    "encryption_key",
];

const METADATA_SUFFIXES: &[&str] = &[
    "cmd",
    "command",
    "count",
    "dir",
    "directory",
    "enabled",
    "endpoint",
    "env",
    "file",
    "header",
    "hint",
    "host",
    "label",
    "len",
    "length",
    "message",
    "msg",
    "name",
    "path",
    "pattern",
    "policy",
    "port",
    "prefix",
    "prompt",
    "regex",
    "required",
    "scope",
    "suffix",
    "timeout",
    "ttl",
    "type",
    "uri",
    "url",
    "var",
];

const TOKEN_PREFIX_RULES: &[(&str, usize)] = &[
    ("github_pat_", 16),
    ("ghp_", 16),
    ("gho_", 16),
    ("ghu_", 16),
    ("ghs_", 16),
    ("ghr_", 16),
    ("glpat-", 16),
    ("sk_live_", 16),
    ("sk_test_", 16),
    ("rk_live_", 16),
    ("sk-", 20),
    ("xoxb-", 10),
    ("xoxp-", 10),
    ("xoxa-", 10),
    ("xoxr-", 10),
];

pub(super) fn check_stream(
    tokens: &[PsToken],
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    for (idx, tok) in tokens.iter().enumerate() {
        if tok.kind == PsTokenKind::String && !tok.has_interpolation {
            let content = unquote_ps_string(&tok.text);
            if matches_known_secret_format(content) {
                emit_line(tok.line, "hardcoded-secret", code_lines, hits);
            }
        }
        if tok.is_op("=") && idx > 0 {
            check_assignment_secret(tokens, idx, code_lines, hits);
        }
    }
}

fn check_assignment_secret(
    tokens: &[PsToken],
    eq_idx: usize,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let lhs = &tokens[eq_idx - 1];
    let key_name = match lhs.kind {
        PsTokenKind::Variable => normalize_var_name(&lhs.text),
        PsTokenKind::Word if is_hashtable_key_start(tokens, eq_idx - 1) => {
            lhs.text.to_ascii_lowercase()
        }
        _ => return,
    };
    if !is_secret_identifier(&key_name) {
        return;
    }
    let rhs_idx = skip_newlines(tokens, eq_idx + 1, tokens.len());
    let Some(rhs) = tokens.get(rhs_idx) else {
        return;
    };
    if rhs.kind != PsTokenKind::String || rhs.has_interpolation {
        return;
    }
    let value = unquote_ps_string(&rhs.text);
    if looks_like_hardcoded_secret(value) {
        emit_line(lhs.line, "hardcoded-secret", code_lines, hits);
    }
}

fn is_hashtable_key_start(tokens: &[PsToken], idx: usize) -> bool {
    if idx == 0 {
        return false;
    }
    let prev = &tokens[idx - 1];
    prev.is_newline() || prev.is_op("@{") || prev.is_op(";")
}

fn is_secret_identifier(lower: &str) -> bool {
    let compact: String = lower.chars().filter(|&c| c != '_').collect();
    if METADATA_SUFFIXES.iter().any(|suffix| {
        lower.ends_with(&format!("_{suffix}"))
            || compact.ends_with(suffix) && compact.len() > suffix.len()
    }) {
        return false;
    }
    SECRET_NAME_STEMS.iter().any(|stem| lower.contains(stem))
}

fn looks_like_hardcoded_secret(value: &str) -> bool {
    let trimmed = value.trim();
    if trimmed.len() < 6 {
        return false;
    }
    if (trimmed.starts_with('<') && trimmed.ends_with('>'))
        || trimmed.starts_with('/')
        || trimmed.starts_with('\\')
        || trimmed.contains("://")
        || trimmed.bytes().all(|b| b.is_ascii_digit())
        || trimmed.contains(char::is_whitespace)
    {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("your_") || lower.starts_with("your-") || lower.contains("xxx") {
        return false;
    }
    !is_placeholder_value(&lower)
}

fn is_placeholder_value(lower: &str) -> bool {
    matches!(
        lower,
        "changeme"
            | "dummy"
            | "example"
            | "fake"
            | "false"
            | "fixme"
            | "none"
            | "null"
            | "placeholder"
            | "replace_me"
            | "test"
            | "todo"
            | "true"
    )
}

fn matches_known_secret_format(text: &str) -> bool {
    if text.contains("-----BEGIN ") && text.contains("PRIVATE KEY-----") {
        return true;
    }
    if contains_aws_key_id(text) {
        return true;
    }
    TOKEN_PREFIX_RULES
        .iter()
        .any(|&(prefix, min_len)| matches_prefixed_key(text, prefix, min_len))
}

fn contains_aws_key_id(text: &str) -> bool {
    text.as_bytes().windows(20).any(|chunk| {
        &chunk[..4] == b"AKIA"
            && chunk[4..]
                .iter()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
    })
}

fn matches_prefixed_key(text: &str, prefix: &str, min_tail: usize) -> bool {
    text.match_indices(prefix).any(|(offset, _)| {
        let boundary_ok = offset == 0 || {
            let prev = text.as_bytes()[offset - 1];
            !prev.is_ascii_alphanumeric() && !matches!(prev, b'_' | b'-')
        };
        if !boundary_ok {
            return false;
        }
        let tail = &text[offset + prefix.len()..];
        let run = tail
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
            .count();
        if run < min_tail {
            return false;
        }
        if prefix != "sk-" {
            return true;
        }
        let alnum = tail.bytes().take_while(u8::is_ascii_alphanumeric).count();
        alnum >= min_tail
            || ["proj-", "svcacct-", "admin-", "ant-"]
                .iter()
                .any(|sub| tail.starts_with(sub))
    })
}
