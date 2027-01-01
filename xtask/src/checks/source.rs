use std::fs;
use std::path::Path;

use super::{Violations, glob_set};
use crate::config::Settings;
use crate::git::{self, DiffSource};
use crate::lexer::{self, Language};

const HASH_DIRECTIVES: [&str; 2] = ["# yaml-language-server:", "# shellcheck shell="];

const DIRECTIVE_SUPPRESSIONS: [&str; 11] = [
    "eslint-disable",
    "@ts-ignore",
    "@ts-expect-error",
    "@ts-nocheck",
    "biome-ignore",
    "oxlint-disable",
    "shellcheck disable",
    "yamllint disable",
    "gitleaks:allow",
    "noqa",
    "nosec",
];

const MARKDOWN_SUPPRESSIONS: [&str; 2] = ["markdownlint-disable", "markdownlint-configure-file"];

const CONFIG_READS: [&str; 5] = ["env::var", "env::args", "env::{", "env::*", "env as "];

const SHEBANG_LANGUAGES: [Language; 3] = [Language::Shell, Language::PowerShell, Language::Script];

pub(crate) fn comment_is_allowed(
    language: Language,
    line_number: usize,
    raw_line: &str,
    doc: bool,
) -> bool {
    let trimmed = raw_line.trim_start();
    let shebang =
        line_number == 1 && SHEBANG_LANGUAGES.contains(&language) && raw_line.starts_with("#!/");
    let wit_doc = language == Language::Wit && doc;
    let directive = HASH_DIRECTIVES
        .iter()
        .any(|directive| trimmed.starts_with(directive));
    shebang || wit_doc || directive
}

pub(crate) fn comment_lines_added(language: Language, text: &str, added: &[usize]) -> Vec<usize> {
    let scan = lexer::scan(language, text);
    let raw_lines: Vec<&str> = text.lines().collect();
    added
        .iter()
        .copied()
        .filter(|line| scan.is_comment(*line))
        .filter(|line| {
            let raw = line
                .checked_sub(1)
                .and_then(|index| raw_lines.get(index))
                .copied()
                .unwrap_or("");
            !comment_is_allowed(language, *line, raw, scan.is_doc_comment(*line))
        })
        .collect()
}

pub(crate) fn no_comments(
    root: &Path,
    settings: &Settings,
    source: &DiffSource,
) -> Result<Violations, String> {
    let mut violations = Violations::new();
    let test_input = super::glob_set(&settings.test_input_paths)?;
    for change in git::changed_files(root, source)? {
        if change.is_deleted()
            || settings.is_third_party_skill(&change.path)
            || test_input.is_match(&change.path)
        {
            continue;
        }
        let Some(language) = Language::of_path(&change.path) else {
            continue;
        };
        let diff = git::line_diff(root, source, &change.path)?;
        let added: Vec<usize> = diff.added.iter().map(|(line, _)| *line).collect();
        let text = git::new_content(root, source, &change.path)?;
        for line in comment_lines_added(language, &text, &added) {
            violations.push(format!(
                "{}:{line} adds a comment. Delete it. Put the reason in a name, an ADR, a test name, the commit message, or a tracker issue; see docs/agents/engineering.md.",
                change.path
            ));
        }
    }
    Ok(violations)
}

pub(crate) fn suppressions_in(path: &str, text: &str) -> Vec<(usize, String)> {
    if path.ends_with(".md") || path == ".rules" {
        return markdown_suppressions(text);
    }
    let Some(language) = Language::of_path(path) else {
        return Vec::new();
    };
    match language {
        Language::Rust => rust_suppression_spans(text)
            .into_iter()
            .map(|finding| (finding.line, finding.rule))
            .collect(),
        Language::Dart => dart_suppressions(text),
        _ => directive_suppressions(text),
    }
}

fn markdown_suppressions(text: &str) -> Vec<(usize, String)> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| markdown_suppression(line))
        .map(|(index, _)| (index + 1, "markdownlint".to_string()))
        .collect()
}

fn dart_suppressions(text: &str) -> Vec<(usize, String)> {
    let scan = lexer::scan(Language::Dart, text);
    scan.comment_text
        .iter()
        .filter_map(|(line, comment)| {
            dart_comment_suppression(comment).map(|directive| (*line, directive.to_string()))
        })
        .collect()
}

fn directive_suppressions(text: &str) -> Vec<(usize, String)> {
    text.lines()
        .enumerate()
        .filter_map(|(index, line)| {
            DIRECTIVE_SUPPRESSIONS
                .iter()
                .find(|directive| line.contains(**directive))
                .map(|directive| (index + 1, (*directive).to_string()))
        })
        .collect()
}

fn markdown_suppression(line: &str) -> bool {
    let lowered = line.to_lowercase();
    lowered.match_indices("<!--").any(|(position, _)| {
        let directive = lowered[position + 4..].trim_start();
        MARKDOWN_SUPPRESSIONS
            .iter()
            .any(|suppression| directive.starts_with(suppression))
    })
}

fn dart_comment_suppression(comment: &str) -> Option<&'static str> {
    for (needle, label) in [
        ("ignore_for_file:", "ignore_for_file"),
        ("ignore:", "ignore"),
    ] {
        let matched = comment.match_indices(needle).any(|(position, _)| {
            let before = comment[..position].chars().last();
            !before.is_some_and(|character| character.is_alphanumeric() || character == '_')
        });
        if matched {
            return Some(label);
        }
    }
    DIRECTIVE_SUPPRESSIONS
        .iter()
        .copied()
        .find(|directive| comment.contains(*directive))
}

fn read_text(path: &Path) -> Result<Option<String>, String> {
    let bytes =
        fs::read(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    if bytes.contains(&0) {
        return Ok(None);
    }
    Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
}

pub(crate) struct RustAttributeFinding {
    pub(crate) line: usize,
    pub(crate) start_line: usize,
    pub(crate) end_line: usize,
    pub(crate) rule: String,
}

enum AttrTokenKind {
    Ident(String),
    Punct(char),
}

struct AttrToken {
    line: usize,
    kind: AttrTokenKind,
}

struct RustAttribute {
    start_line: usize,
    end_line: usize,
    tokens: Vec<AttrToken>,
}

pub(crate) fn rust_suppression_spans(text: &str) -> Vec<RustAttributeFinding> {
    let (suppressions, _) = scan_rust_attributes(text);
    suppressions
}

pub(crate) fn rust_skip_spans(text: &str) -> Vec<(usize, usize)> {
    let (_, skips) = scan_rust_attributes(text);
    skips
}

fn scan_rust_attributes(text: &str) -> (Vec<RustAttributeFinding>, Vec<(usize, usize)>) {
    let scan = lexer::scan(Language::Rust, text);
    let attributes = collect_rust_attributes(&scan.code_lines);
    let mut suppressions = Vec::new();
    let mut skips = Vec::new();
    for attribute in attributes {
        inspect_rust_meta_item(
            &attribute.tokens,
            attribute.start_line,
            attribute.end_line,
            &mut suppressions,
            &mut skips,
        );
    }
    (suppressions, skips)
}

fn collect_rust_attributes(code_lines: &[String]) -> Vec<RustAttribute> {
    let mut stream: Vec<(usize, char)> = Vec::new();
    for (index, line) in code_lines.iter().enumerate() {
        let line_number = index + 1;
        for character in line.chars() {
            stream.push((line_number, character));
        }
        stream.push((line_number, '\n'));
    }
    let mut attributes = Vec::new();
    let mut position = 0;
    while position < stream.len() {
        let (start_line, character) = stream[position];
        if character != '#' {
            position += 1;
            continue;
        }
        let Some(open_bracket) = rust_attribute_open(&stream, position) else {
            position += 1;
            continue;
        };
        let (tokens, end_line, next_position) = read_attribute_tokens(&stream, open_bracket + 1);
        attributes.push(RustAttribute {
            start_line,
            end_line,
            tokens,
        });
        position = next_position;
    }
    attributes
}

fn rust_attribute_open(stream: &[(usize, char)], hash_position: usize) -> Option<usize> {
    let mut cursor = skip_stream_whitespace(stream, hash_position + 1);
    if stream.get(cursor).is_some_and(|(_, ch)| *ch == '!') {
        cursor = skip_stream_whitespace(stream, cursor + 1);
    }
    stream
        .get(cursor)
        .filter(|(_, ch)| *ch == '[')
        .map(|_| cursor)
}

fn skip_stream_whitespace(stream: &[(usize, char)], mut cursor: usize) -> usize {
    while stream.get(cursor).is_some_and(|(_, ch)| ch.is_whitespace()) {
        cursor += 1;
    }
    cursor
}

fn read_attr_ident(stream: &[(usize, char)], cursor: &mut usize) -> String {
    let mut word = String::new();
    while let Some(&(_, next)) = stream.get(*cursor) {
        if !(next.is_ascii_alphanumeric() || next == '_') {
            break;
        }
        word.push(next);
        *cursor += 1;
    }
    word
}

fn step_attribute_token(
    stream: &[(usize, char)],
    cursor: &mut usize,
    depth: &mut usize,
    tokens: &mut Vec<AttrToken>,
) -> bool {
    let (line, ch) = stream[*cursor];
    if ch == ']' {
        *depth -= 1;
        *cursor += 1;
        if *depth == 0 {
            return true;
        }
        tokens.push(AttrToken {
            line,
            kind: AttrTokenKind::Punct(ch),
        });
        return false;
    }
    if ch.is_whitespace() {
        *cursor += 1;
        return false;
    }
    if ch.is_ascii_alphabetic() || ch == '_' {
        let word = read_attr_ident(stream, cursor);
        tokens.push(AttrToken {
            line,
            kind: AttrTokenKind::Ident(word),
        });
        return false;
    }
    if ch == '[' {
        *depth += 1;
    }
    tokens.push(AttrToken {
        line,
        kind: AttrTokenKind::Punct(ch),
    });
    *cursor += 1;
    false
}

fn read_attribute_tokens(
    stream: &[(usize, char)],
    mut cursor: usize,
) -> (Vec<AttrToken>, usize, usize) {
    let mut depth = 1usize;
    let mut tokens = Vec::new();
    let mut end_line = stream
        .get(cursor.saturating_sub(1))
        .map_or(1, |(line, _)| *line);
    while cursor < stream.len() {
        end_line = stream[cursor].0;
        if step_attribute_token(stream, &mut cursor, &mut depth, &mut tokens) {
            break;
        }
    }
    (tokens, end_line, cursor)
}

fn inspect_rust_meta_item(
    tokens: &[AttrToken],
    start_line: usize,
    end_line: usize,
    suppressions: &mut Vec<RustAttributeFinding>,
    skips: &mut Vec<(usize, usize)>,
) {
    let Some((name, name_line, next_index)) = leading_attr_path(tokens) else {
        return;
    };
    if matches!(
        tokens.get(next_index).map(|token| &token.kind),
        Some(AttrTokenKind::Punct('('))
    ) {
        let Some(close_index) = matching_paren(tokens, next_index) else {
            return;
        };
        let inner = &tokens[next_index + 1..close_index];
        match name {
            "allow" | "expect" => {
                suppressions.push(RustAttributeFinding {
                    line: name_line,
                    start_line,
                    end_line,
                    rule: format!("{name}({})", format_attr_tokens(inner)),
                });
            }
            "cfg_attr" => {
                for argument in split_top_level_commas(inner).into_iter().skip(1) {
                    inspect_rust_meta_item(argument, start_line, end_line, suppressions, skips);
                }
            }
            _ => {}
        }
    } else if name == "ignore"
        && matches!(
            tokens.get(next_index).map(|token| &token.kind),
            None | Some(AttrTokenKind::Punct('='))
        )
    {
        skips.push((start_line, end_line));
    }
}

fn leading_attr_path(tokens: &[AttrToken]) -> Option<(&str, usize, usize)> {
    let mut index = 0;
    if matches!(
        tokens.first().map(|token| &token.kind),
        Some(AttrTokenKind::Punct(':'))
    ) && matches!(
        tokens.get(1).map(|token| &token.kind),
        Some(AttrTokenKind::Punct(':'))
    ) {
        index = 2;
    }
    let mut last: Option<(&str, usize)> = None;
    while let Some(AttrToken {
        line,
        kind: AttrTokenKind::Ident(word),
    }) = tokens.get(index)
    {
        last = Some((word.as_str(), *line));
        index += 1;
        if matches!(
            tokens.get(index).map(|token| &token.kind),
            Some(AttrTokenKind::Punct(':'))
        ) && matches!(
            tokens.get(index + 1).map(|token| &token.kind),
            Some(AttrTokenKind::Punct(':'))
        ) {
            index += 2;
        } else {
            break;
        }
    }
    last.map(|(name, line)| (name, line, index))
}

fn matching_paren(tokens: &[AttrToken], open_index: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, token) in tokens[open_index..].iter().enumerate() {
        match token.kind {
            AttrTokenKind::Punct('(') => depth += 1,
            AttrTokenKind::Punct(')') => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(open_index + offset);
                }
            }
            _ => {}
        }
    }
    None
}

fn split_top_level_commas(tokens: &[AttrToken]) -> Vec<&[AttrToken]> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (index, token) in tokens.iter().enumerate() {
        match token.kind {
            AttrTokenKind::Punct('(' | '[' | '{') => depth += 1,
            AttrTokenKind::Punct(')' | ']' | '}') => depth = depth.saturating_sub(1),
            AttrTokenKind::Punct(',') if depth == 0 => {
                parts.push(&tokens[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    if start <= tokens.len() {
        parts.push(&tokens[start..]);
    }
    parts
}

fn format_attr_tokens(tokens: &[AttrToken]) -> String {
    let mut out = String::new();
    for token in tokens {
        match &token.kind {
            AttrTokenKind::Ident(word) => out.push_str(word),
            AttrTokenKind::Punct(',') => out.push_str(", "),
            AttrTokenKind::Punct(ch) => out.push(*ch),
        }
    }
    out.trim().to_string()
}

pub(crate) fn no_suppressions(root: &Path, settings: &Settings) -> Result<Violations, String> {
    let approved = glob_set(&settings.approved_suppressions)?;
    let mut violations = Violations::new();
    for path in git::tracked_files(root)? {
        if approved.is_match(&path) || settings.is_third_party_skill(&path) {
            continue;
        }
        let full = root.join(&path);
        if !fs::symlink_metadata(&full).is_ok_and(|metadata| metadata.is_file()) {
            continue;
        }
        let Some(text) = read_text(&full)? else {
            continue;
        };
        for (line, rule) in suppressions_in(&path, &text) {
            violations.push(format!(
                "{path}:{line} suppresses {rule}. Fix the cause, or change the rule for the whole Project through an ADR."
            ));
        }
    }
    Ok(violations)
}

pub(crate) fn config_reads_in(text: &str) -> Vec<usize> {
    let scan = lexer::scan(Language::Rust, text);
    scan.code_lines
        .iter()
        .enumerate()
        .filter(|(_, code)| {
            CONFIG_READS.iter().any(|needle| {
                code.match_indices(needle).any(|(position, _)| {
                    let before = code[..position].chars().last();
                    !before.is_some_and(|character| character.is_alphanumeric() || character == '_')
                })
            })
        })
        .map(|(index, _)| index + 1)
        .collect()
}

pub(crate) fn config_access(root: &Path, settings: &Settings) -> Result<Violations, String> {
    let modules = glob_set(&settings.config_modules)?;
    let mut violations = Violations::new();
    for path in git::tracked_files(root)? {
        if !path.ends_with(".rs") || modules.is_match(&path) {
            continue;
        }
        let full = root.join(&path);
        if !fs::symlink_metadata(&full).is_ok_and(|metadata| metadata.is_file()) {
            continue;
        }
        let Some(text) = read_text(&full)? else {
            continue;
        };
        for line in config_reads_in(&text) {
            violations.push(format!(
                "{path}:{line} reads configuration directly. Read it in a configuration module ({}) and pass the typed value.",
                settings.config_modules.join(", ")
            ));
        }
    }
    Ok(violations)
}

#[cfg(test)]
mod tests;
