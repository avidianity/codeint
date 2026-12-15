use std::collections::{BTreeMap, HashMap};
use std::fmt;

use codeint_model::language::Function;
use codeint_model::{Metric, Package, RepoPath, SourceSetModel, StableHasher, Token, TokenRange};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FindingId(u64);

impl FindingId {
    pub fn parse_hex(hex: &str) -> Option<FindingId> {
        if hex.len() != 16 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        u64::from_str_radix(hex, 16).ok().map(FindingId)
    }
}

impl fmt::Display for FindingId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:016x}", self.0)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FindingContext {
    pub content_hash: u64,
    pub body_hash: u64,
    pub before: Option<u64>,
    pub after: Option<u64>,
    pub line: Option<u32>,
    pub legacy_id: Option<FindingId>,
    pub legacy_content_hash: Option<u64>,
    pub legacy_body_hash: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FindingHashes {
    pub(crate) content_hash: u64,
    pub(crate) body_hash: u64,
}

impl FindingContext {
    pub fn content_only(content_hash: u64) -> FindingContext {
        FindingContext {
            content_hash,
            body_hash: 0,
            before: None,
            after: None,
            line: None,
            legacy_id: None,
            legacy_content_hash: None,
            legacy_body_hash: None,
        }
    }

    pub(crate) fn from_hashes(hashes: FindingHashes) -> FindingContext {
        FindingContext {
            content_hash: hashes.content_hash,
            body_hash: hashes.body_hash,
            before: None,
            after: None,
            line: None,
            legacy_id: None,
            legacy_content_hash: None,
            legacy_body_hash: None,
        }
    }

    pub(crate) fn for_span(
        hashes: FindingHashes,
        tokens: &[Token],
        start_line: u32,
        end_line: u32,
    ) -> FindingContext {
        let (before, after) = surrounding_line_hashes(tokens, start_line, end_line);
        FindingContext {
            content_hash: hashes.content_hash,
            body_hash: hashes.body_hash,
            before,
            after,
            line: (start_line > 0).then_some(start_line),
            legacy_id: None,
            legacy_content_hash: None,
            legacy_body_hash: None,
        }
    }

    pub(crate) fn for_spans<'a>(
        hashes: FindingHashes,
        spans: impl IntoIterator<Item = (&'a [Token], u32, u32)>,
    ) -> FindingContext {
        let mut before_hashes = Vec::new();
        let mut after_hashes = Vec::new();
        let mut first_line = None;
        for (tokens, start_line, end_line) in spans {
            if first_line.is_none() && start_line > 0 {
                first_line = Some(start_line);
            }
            let (before, after) = surrounding_line_hashes(tokens, start_line, end_line);
            before_hashes.push(before);
            after_hashes.push(after);
        }
        FindingContext {
            content_hash: hashes.content_hash,
            body_hash: hashes.body_hash,
            before: combine_optional_hashes(&before_hashes),
            after: combine_optional_hashes(&after_hashes),
            line: first_line,
            legacy_id: None,
            legacy_content_hash: None,
            legacy_body_hash: None,
        }
    }
}

pub(crate) fn surrounding_line_hashes(
    tokens: &[Token],
    start_line: u32,
    end_line: u32,
) -> (Option<u64>, Option<u64>) {
    let start_idx = tokens.partition_point(|token| token.line < start_line);
    let before = if start_idx > 0 {
        let prev_line = tokens[start_idx - 1].line;
        let prev_start = tokens[..start_idx].partition_point(|token| token.line < prev_line);
        Some(hash_line_tokens(&tokens[prev_start..start_idx]))
    } else {
        None
    };
    let end_idx = tokens.partition_point(|token| token.line <= end_line);
    let after = if end_idx < tokens.len() {
        let next_line = tokens[end_idx].line;
        let next_end = end_idx + tokens[end_idx..].partition_point(|token| token.line <= next_line);
        Some(hash_line_tokens(&tokens[end_idx..next_end]))
    } else {
        None
    };
    (before, after)
}

fn hash_line_tokens(tokens: &[Token]) -> u64 {
    tokens
        .iter()
        .fold(
            StableHasher::new().write_u64(tokens.len() as u64),
            |hasher, token| hasher.write_u64(token.text_hash),
        )
        .finish()
}

fn combine_optional_hashes(hashes: &[Option<u64>]) -> Option<u64> {
    match hashes {
        [] => None,
        [single] => *single,
        many => {
            if many.iter().all(Option::is_none) {
                return None;
            }
            let combined = many
                .iter()
                .fold(
                    StableHasher::new().write_u64(many.len() as u64),
                    |hasher, item| match item {
                        Some(value) => hasher.write_u64(1).write_u64(*value),
                        None => hasher.write_u64(0),
                    },
                )
                .finish();
            Some(combined)
        }
    }
}

pub(crate) struct FindingIds {
    metric_key: &'static str,
    occurrences: HashMap<u64, u64>,
    legacy_occurrences: HashMap<u64, u64>,
}

impl FindingIds {
    pub(crate) fn new(metric: Metric) -> FindingIds {
        FindingIds::for_key(metric.key())
    }

    pub(crate) fn for_key(metric_key: &'static str) -> FindingIds {
        FindingIds {
            metric_key,
            occurrences: HashMap::new(),
            legacy_occurrences: HashMap::new(),
        }
    }

    pub(crate) fn next_with_content_hash<'path>(
        &mut self,
        paths: impl IntoIterator<Item = &'path RepoPath>,
        content: impl IntoIterator<Item = u64>,
    ) -> (FindingId, FindingHashes) {
        next_in_occurrences(self.metric_key, &mut self.occurrences, paths, content)
    }

    fn next_legacy_with_content_hash<'path>(
        &mut self,
        paths: impl IntoIterator<Item = &'path RepoPath>,
        content: impl IntoIterator<Item = u64>,
    ) -> (FindingId, FindingHashes) {
        next_in_occurrences(
            self.metric_key,
            &mut self.legacy_occurrences,
            paths,
            content,
        )
    }

    pub(crate) fn next_with_body_hash<'path>(
        &mut self,
        paths: impl IntoIterator<Item = &'path RepoPath>,
        content: impl IntoIterator<Item = u64>,
        body: impl IntoIterator<Item = u64>,
    ) -> (FindingId, FindingHashes) {
        let (id, mut hashes) = self.next_with_content_hash(paths, content);
        let body_values: Vec<u64> = body.into_iter().collect();
        hashes.body_hash = hash_body_values(self.metric_key, &body_values);
        (id, hashes)
    }
}

fn next_in_occurrences<'path>(
    metric_key: &'static str,
    occurrences: &mut HashMap<u64, u64>,
    paths: impl IntoIterator<Item = &'path RepoPath>,
    content: impl IntoIterator<Item = u64>,
) -> (FindingId, FindingHashes) {
    let content_values: Vec<u64> = content.into_iter().collect();
    let with_metric = length_prefixed(StableHasher::new(), metric_key.as_bytes());
    let mut path_count = 0;
    let with_paths = paths.into_iter().fold(with_metric, |hasher, path| {
        path_count += 1;
        length_prefixed(hasher, path.as_str().as_bytes())
    });
    let content_count = content_values.len() as u64;
    let same_content = content_values
        .iter()
        .copied()
        .fold(with_paths.write_u64(path_count), StableHasher::write_u64)
        .write_u64(content_count)
        .finish();
    let body_hash = hash_body_values(metric_key, &content_values);
    let occurrence = occurrences.entry(same_content).or_insert(0);
    let id = StableHasher::new()
        .write_u64(same_content)
        .write_u64(*occurrence)
        .finish();
    *occurrence += 1;
    (
        FindingId(id),
        FindingHashes {
            content_hash: same_content,
            body_hash,
        },
    )
}

fn hash_body_values(metric_key: &str, values: &[u64]) -> u64 {
    values
        .iter()
        .copied()
        .fold(
            length_prefixed(StableHasher::new(), metric_key.as_bytes()),
            StableHasher::write_u64,
        )
        .write_u64(values.len() as u64)
        .finish()
}

fn length_prefixed(hasher: StableHasher, bytes: &[u8]) -> StableHasher {
    hasher.write_u64(bytes.len() as u64).write_bytes(bytes)
}

pub(crate) fn group_by_package<'model, T: Default + Copy>(
    model: &'model SourceSetModel,
    by_file: &BTreeMap<RepoPath, T>,
    merge: fn(&mut T, T),
) -> BTreeMap<Package<'model>, T> {
    let workspace = &model.workspace;
    let mut totals: BTreeMap<Package<'model>, T> = workspace
        .packages()
        .map(|package| (package, T::default()))
        .collect();
    for (path, file_value) in by_file {
        merge(
            totals.entry(model.package_of_file(path)).or_default(),
            *file_value,
        );
    }
    totals
}

pub(crate) fn function_finding_identity(
    ids: &mut FindingIds,
    path: &RepoPath,
    functions: &[Function],
    function_index: usize,
    tokens: &[Token],
    token_range: Option<TokenRange>,
) -> (FindingId, FindingContext) {
    let function = &functions[function_index];
    let effective_range =
        if function.name.is_some() || shares_boundary_line(functions, function_index) {
            token_range
        } else {
            None
        };
    let exact_tokens = tokens_of(function, tokens, effective_range);
    let (id, content_hash) =
        ids.next_with_content_hash([path], exact_tokens.iter().map(|token| token.text_hash));
    let mut context =
        FindingContext::for_span(content_hash, tokens, function.line, function.end_line);
    if effective_range.is_some() {
        let line_tokens = tokens_of(function, tokens, None);
        if line_tokens.len() != exact_tokens.len()
            || line_tokens
                .iter()
                .zip(exact_tokens.iter())
                .any(|(left, right)| left.text_hash != right.text_hash)
        {
            let (legacy_id, legacy_hashes) = ids.next_legacy_with_content_hash(
                [path],
                line_tokens.iter().map(|token| token.text_hash),
            );
            if legacy_id != id || legacy_hashes.content_hash != content_hash.content_hash {
                context.legacy_id = Some(legacy_id);
                context.legacy_content_hash = Some(legacy_hashes.content_hash);
                context.legacy_body_hash = Some(legacy_hashes.body_hash);
            }
        }
    }
    (id, context)
}

fn shares_boundary_line(functions: &[Function], function_index: usize) -> bool {
    let target = &functions[function_index];
    functions.iter().enumerate().any(|(index, other)| {
        index != function_index
            && (other.line == target.line
                || other.end_line == target.line
                || other.line == target.end_line
                || other.end_line == target.end_line)
    })
}

pub(crate) fn tokens_of<'tokens>(
    function: &Function,
    tokens: &'tokens [Token],
    token_range: Option<TokenRange>,
) -> &'tokens [Token] {
    if let Some(range) = token_range
        && range.start <= range.end
        && range.end <= tokens.len()
    {
        return &tokens[range.start..range.end];
    }
    let first = tokens.partition_point(|token| token.line < function.line);
    let after_last = tokens.partition_point(|token| token.line <= function.end_line);
    &tokens[first..after_last.max(first)]
}

#[cfg(test)]
mod tests {
    use codeint_model::language::{Function, Token, TokenKind};
    use codeint_model::{Metric, RepoPath, TokenRange, token_text_hash};

    use super::{FindingIds, function_finding_identity, tokens_of};

    fn make_token(line: u32, text: &str) -> Token {
        Token {
            kind: TokenKind::Other,
            text_hash: token_text_hash(text),
            line,
        }
    }

    fn make_function(line: u32, end_line: u32, name: &str) -> Function {
        Function {
            line,
            end_line,
            decision_points: 12,
            source_lines: end_line - line + 1,
            name: Some(name.to_owned()),
            cognitive_complexity: 12,
            coverage: None,
        }
    }

    fn shared_line_tokens(clean_return: &str) -> Vec<Token> {
        vec![
            make_token(1, "export"),
            make_token(1, "function"),
            make_token(1, "legacy"),
            make_token(1, "{"),
            make_token(2, "}"),
            make_token(2, "export"),
            make_token(2, "function"),
            make_token(2, "clean"),
            make_token(2, "{"),
            make_token(2, "return"),
            make_token(2, clean_return),
            make_token(2, "}"),
        ]
    }

    #[test]
    fn adjacent_functions_on_one_line_hash_only_owning_span() {
        let path = RepoPath::new("src/shared.js").expect("valid path");
        let legacy = make_function(1, 2, "legacy");
        let clean = make_function(2, 2, "clean");
        let initial_tokens = shared_line_tokens("1");
        let edited_tokens = shared_line_tokens("2");
        let functions = vec![legacy, clean];
        let legacy_range = Some(TokenRange { start: 0, end: 5 });
        let clean_range = Some(TokenRange { start: 5, end: 12 });

        let (initial_legacy_id, _) = function_finding_identity(
            &mut FindingIds::new(Metric::Erosion),
            &path,
            &functions,
            0,
            &initial_tokens,
            legacy_range,
        );
        let (edited_legacy_id, _) = function_finding_identity(
            &mut FindingIds::new(Metric::Erosion),
            &path,
            &functions,
            0,
            &edited_tokens,
            legacy_range,
        );
        assert_eq!(initial_legacy_id, edited_legacy_id);

        let (initial_clean_id, _) = function_finding_identity(
            &mut FindingIds::new(Metric::Erosion),
            &path,
            &functions,
            1,
            &initial_tokens,
            clean_range,
        );
        let (edited_clean_id, _) = function_finding_identity(
            &mut FindingIds::new(Metric::Erosion),
            &path,
            &functions,
            1,
            &edited_tokens,
            clean_range,
        );
        assert_ne!(initial_clean_id, edited_clean_id);
    }

    #[test]
    fn separate_line_function_matches_line_range_fallback_and_handles_missing_or_invalid_bounds() {
        let legacy = make_function(1, 2, "legacy");
        let tokens = vec![
            make_token(1, "export"),
            make_token(1, "function"),
            make_token(1, "legacy"),
            make_token(2, "}"),
            make_token(3, "export"),
            make_token(3, "function"),
            make_token(3, "clean"),
        ];

        let exact = tokens_of(&legacy, &tokens, Some(TokenRange { start: 0, end: 4 }));
        let fallback = tokens_of(&legacy, &tokens, None);
        let inverted = tokens_of(&legacy, &tokens, Some(TokenRange { start: 4, end: 2 }));
        let out_of_bounds = tokens_of(&legacy, &tokens, Some(TokenRange { start: 0, end: 99 }));

        assert_eq!(exact, fallback);
        assert_eq!(inverted, fallback);
        assert_eq!(out_of_bounds, fallback);
    }

    #[test]
    fn anonymous_functions_isolate_only_when_sharing_boundary_line() {
        let path = RepoPath::new("src/closures.ts").expect("valid path");
        let anon_a = Function {
            line: 1,
            end_line: 1,
            decision_points: 12,
            source_lines: 1,
            name: None,
            cognitive_complexity: 12,
            coverage: None,
        };
        let anon_b = Function {
            line: 1,
            end_line: 1,
            decision_points: 0,
            source_lines: 1,
            name: None,
            cognitive_complexity: 0,
            coverage: None,
        };
        let initial_tokens = vec![
            make_token(1, "("),
            make_token(1, "x"),
            make_token(1, ")"),
            make_token(1, "=>"),
            make_token(1, "x"),
            make_token(1, ","),
            make_token(1, "("),
            make_token(1, ")"),
            make_token(1, "=>"),
            make_token(1, "1"),
        ];
        let edited_tokens = vec![
            make_token(1, "("),
            make_token(1, "x"),
            make_token(1, ")"),
            make_token(1, "=>"),
            make_token(1, "x"),
            make_token(1, ","),
            make_token(1, "("),
            make_token(1, ")"),
            make_token(1, "=>"),
            make_token(1, "2"),
        ];
        let shared_functions = vec![anon_a.clone(), anon_b];
        let span_a = Some(TokenRange { start: 0, end: 5 });

        let (before_shared, _) = function_finding_identity(
            &mut FindingIds::new(Metric::Erosion),
            &path,
            &shared_functions,
            0,
            &initial_tokens,
            span_a,
        );
        let (after_shared, _) = function_finding_identity(
            &mut FindingIds::new(Metric::Erosion),
            &path,
            &shared_functions,
            0,
            &edited_tokens,
            span_a,
        );
        assert_eq!(before_shared, after_shared);

        let solo_functions = vec![anon_a];
        let (solo_with_span, _) = function_finding_identity(
            &mut FindingIds::new(Metric::Erosion),
            &path,
            &solo_functions,
            0,
            &initial_tokens,
            span_a,
        );
        let (solo_without_span, _) = function_finding_identity(
            &mut FindingIds::new(Metric::Erosion),
            &path,
            &solo_functions,
            0,
            &initial_tokens,
            None,
        );
        assert_eq!(solo_with_span, solo_without_span);
    }

    #[test]
    fn shared_line_function_records_legacy_line_range_identity() {
        let path = RepoPath::new("src/shared.js").expect("valid path");
        let legacy = make_function(1, 2, "legacy");
        let clean = make_function(2, 2, "clean");
        let tokens = shared_line_tokens("1");
        let functions = vec![legacy, clean];
        let legacy_range = Some(TokenRange { start: 0, end: 5 });

        let (current_id, current_context) = function_finding_identity(
            &mut FindingIds::new(Metric::Erosion),
            &path,
            &functions,
            0,
            &tokens,
            legacy_range,
        );
        let (line_range_id, line_range_context) = function_finding_identity(
            &mut FindingIds::new(Metric::Erosion),
            &path,
            &functions,
            0,
            &tokens,
            None,
        );
        assert_ne!(current_id, line_range_id);
        assert_eq!(current_context.legacy_id, Some(line_range_id));
        assert_eq!(
            current_context.legacy_content_hash,
            Some(line_range_context.content_hash)
        );
        assert_eq!(
            current_context.legacy_body_hash,
            Some(line_range_context.body_hash)
        );
    }
}
