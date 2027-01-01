mod blocks;
mod commands;
mod secrets;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use codeint_model::HazardLine;
use codeint_model::scan::{emit_hazard_line, finalize_hazards};

use crate::RuleEntry;
use crate::functions::build_matching_delims;
use crate::lexer::{PsToken, PsTokenKind};

pub(super) struct HazardCtx<'a> {
    pub(super) tokens: &'a [PsToken],
    pub(super) match_close: &'a [Option<usize>],
    pub(super) code_lines: &'a BTreeSet<u32>,
    pub(super) hits: &'a mut BTreeSet<(u32, &'static str)>,
}

impl HazardCtx<'_> {
    pub(super) fn emit(&mut self, line: u32, rule: &'static str) {
        emit_hazard_line(line, rule, self.code_lines, self.hits);
    }
}

pub const POWERSHELL_HAZARD_RULE_CATALOG: &[RuleEntry] = &[
    RuleEntry {
        key: "invoke-expression",
        description: "dynamic code execution via Invoke-Expression or iex with a variable, subexpression, or pipeline input",
    },
    RuleEntry {
        key: "download-to-invoke-expression",
        description: "remote content downloaded and passed directly to Invoke-Expression or iex",
    },
    RuleEntry {
        key: "execution-policy-bypass",
        description: "disabling script execution policy via Bypass or Unrestricted",
    },
    RuleEntry {
        key: "null-comparison-on-right",
        description: "comparison with $null on the right-hand side instead of the left-hand side",
    },
    RuleEntry {
        key: "suppressed-error-action",
        description: "error suppression via -ErrorAction SilentlyContinue/Ignore or $ErrorActionPreference",
    },
    RuleEntry {
        key: "empty-catch-block",
        description: "catch block with no statements that silently swallows exceptions",
    },
    RuleEntry {
        key: "insecure-tls",
        description: "disabled TLS certificate validation or obsolete SSL3/TLS 1.0/1.1 protocol override",
    },
    RuleEntry {
        key: "plaintext-credential",
        description: "creating a SecureString or credential directly from unencrypted plaintext",
    },
    RuleEntry {
        key: "hardcoded-secret",
        description: "non-placeholder secret literal assigned to a sensitive variable or matching a known token prefix",
    },
    RuleEntry {
        key: "array-addition-in-loop",
        description: "repeated += array reallocation inside a loop causing quadratic copying",
    },
    RuleEntry {
        key: "unguarded-remove-item",
        description: "recursive forced Remove-Item on a variable path without a prior null or empty guard",
    },
];

pub const POWERSHELL_HAZARD_RULES: &[&str] = &[
    "invoke-expression",
    "download-to-invoke-expression",
    "execution-policy-bypass",
    "null-comparison-on-right",
    "suppressed-error-action",
    "empty-catch-block",
    "insecure-tls",
    "plaintext-credential",
    "hardcoded-secret",
    "array-addition-in-loop",
    "unguarded-remove-item",
];

pub(crate) fn evaluate(tokens: &[PsToken], code_lines: &BTreeSet<u32>) -> Vec<HazardLine> {
    let mut hits: BTreeSet<(u32, &'static str)> = BTreeSet::new();
    evaluate_stream(tokens, code_lines, &mut hits);
    finalize_hazards(hits)
}

pub fn hazard_line_rules() -> impl Iterator<Item = &'static str> {
    POWERSHELL_HAZARD_RULES.iter().copied()
}

fn evaluate_stream(
    tokens: &[PsToken],
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    let match_close = build_matching_delims(tokens);
    let mut ctx = HazardCtx {
        tokens,
        match_close: &match_close,
        code_lines,
        hits,
    };
    commands::check_stream(&mut ctx);
    blocks::check_stream(&mut ctx);
    secrets::check_stream(tokens, code_lines, hits);
    for tok in tokens {
        for sub in &tok.sub_tokens {
            evaluate_stream(sub, code_lines, hits);
        }
    }
}

pub(super) fn emit_line(
    line: u32,
    rule: &'static str,
    code_lines: &BTreeSet<u32>,
    hits: &mut BTreeSet<(u32, &'static str)>,
) {
    emit_hazard_line(line, rule, code_lines, hits);
}

pub(super) fn strip_var_prefix(raw: &str) -> &str {
    let stripped = raw
        .strip_prefix('$')
        .or_else(|| raw.strip_prefix('@'))
        .unwrap_or(raw);
    let unbraced = stripped
        .strip_prefix('{')
        .and_then(|s| s.strip_suffix('}'))
        .unwrap_or(stripped);
    match unbraced.split_once(':') {
        Some((scope, name))
            if scope.eq_ignore_ascii_case("script")
                || scope.eq_ignore_ascii_case("global")
                || scope.eq_ignore_ascii_case("local")
                || scope.eq_ignore_ascii_case("private")
                || scope.eq_ignore_ascii_case("env") =>
        {
            name
        }
        _ => unbraced,
    }
}

pub(super) fn normalize_var_name(raw: &str) -> String {
    strip_var_prefix(raw).to_ascii_lowercase()
}

pub(super) fn unquote_ps_string(raw: &str) -> &str {
    if let Some(after_at) = raw.strip_prefix('@')
        && let Some(first) = after_at.chars().next()
        && is_quote(first)
    {
        let body = &after_at[first.len_utf8()..];
        let body = body
            .strip_prefix("\r\n")
            .or_else(|| body.strip_prefix('\n'))
            .unwrap_or(body);
        if let Some(before_at) = body.strip_suffix('@')
            && let Some(last) = before_at.chars().next_back()
            && is_quote(last)
        {
            let trimmed = &before_at[..before_at.len() - last.len_utf8()];
            return trimmed
                .strip_suffix("\r\n")
                .or_else(|| trimmed.strip_suffix('\n'))
                .unwrap_or(trimmed);
        }
    }
    let mut chars = raw.chars();
    let Some(first) = chars.next() else {
        return raw;
    };
    let Some(last) = chars.next_back() else {
        return raw;
    };
    if is_quote(first) && is_quote(last) {
        &raw[first.len_utf8()..raw.len() - last.len_utf8()]
    } else {
        raw
    }
}

pub(super) fn token_unquoted_text(tok: &PsToken) -> &str {
    if tok.kind == PsTokenKind::String {
        unquote_ps_string(&tok.text)
    } else {
        tok.text.as_str()
    }
}

fn is_quote(ch: char) -> bool {
    matches!(
        ch,
        '\'' | '"'
            | '\u{2018}'
            | '\u{2019}'
            | '\u{201a}'
            | '\u{201b}'
            | '\u{201c}'
            | '\u{201d}'
            | '\u{201e}'
    )
}
