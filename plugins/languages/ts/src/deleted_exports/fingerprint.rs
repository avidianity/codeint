use std::collections::{HashMap, HashSet};

use codeint_model::{StableHasher, token_text_hash};
use oxc_span::Span;

use crate::tokens::is_code_token;

const DROPPED: [&str; 17] = [
    "(",
    ")",
    "{",
    "}",
    ";",
    ",",
    "=>",
    "function",
    "return",
    "const",
    "let",
    "var",
    "export",
    "default",
    "async",
    "type",
    "interface",
];
const KEYWORDS: [&str; 32] = [
    "if",
    "else",
    "for",
    "while",
    "do",
    "new",
    "typeof",
    "instanceof",
    "in",
    "of",
    "throw",
    "try",
    "catch",
    "finally",
    "null",
    "true",
    "false",
    "this",
    "await",
    "class",
    "extends",
    "super",
    "switch",
    "case",
    "break",
    "continue",
    "delete",
    "void",
    "yield",
    "enum",
    "undefined",
    "keyof",
];
const IDENTIFIER: u64 = 1;
const EDGE: u64 = 0;

pub(super) struct TokenTable {
    starts: Vec<u32>,
    exact: Vec<u64>,
    shape: Vec<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Fingerprint {
    exact: Vec<u64>,
    pairs: Vec<u64>,
}

impl TokenTable {
    pub(super) fn new(text: &str, lexed: &[oxc_parser::Token]) -> TokenTable {
        let mut table = TokenTable {
            starts: Vec::new(),
            exact: Vec::new(),
            shape: Vec::new(),
        };
        let mut after_dot = false;
        for token in lexed.iter().filter(|token| is_code_token(token.kind())) {
            let word = &text[token.start() as usize..token.end() as usize];
            if !DROPPED.contains(&word) {
                let hash = token_text_hash(word);
                table.starts.push(token.start());
                table.exact.push(hash);
                table.shape.push(if !after_dot && names_a_binding(word) {
                    IDENTIFIER
                } else {
                    hash
                });
            }
            after_dot = matches!(word, "." | "?.");
        }
        table
    }

    fn range(&self, span: Span) -> std::ops::Range<usize> {
        let start = self.starts.partition_point(|&at| at < span.start);
        let end = self.starts.partition_point(|&at| at < span.end);
        start..end.max(start)
    }

    pub(super) fn shape_of(&self, span: Span) -> Fingerprint {
        let range = self.range(span);
        Fingerprint::new(self.exact[range.clone()].to_vec(), &self.shape[range])
    }

    pub(super) fn wording_of(&self, span: Span) -> Fingerprint {
        let exact = self.exact[self.range(span)].to_vec();
        let words = exact.clone();
        Fingerprint::new(exact, &words)
    }
}

fn names_a_binding(word: &str) -> bool {
    word.starts_with(|first: char| first.is_alphabetic() || matches!(first, '_' | '$' | '#'))
        && !KEYWORDS.contains(&word)
}

impl Fingerprint {
    fn new(exact: Vec<u64>, sequence: &[u64]) -> Fingerprint {
        let mut pairs = Vec::with_capacity(sequence.len() + 1);
        let mut previous = EDGE;
        for &current in sequence.iter().chain(std::iter::once(&EDGE)) {
            if previous > IDENTIFIER || current > IDENTIFIER {
                pairs.push(
                    StableHasher::new()
                        .write_u64(previous)
                        .write_u64(current)
                        .finish(),
                );
            }
            previous = current;
        }
        pairs.sort_unstable();
        Fingerprint { exact, pairs }
    }

    pub(super) fn of_words(text: &str) -> Fingerprint {
        let words: Vec<u64> = text
            .split(|character: char| !character.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(token_text_hash)
            .collect();
        Fingerprint::new(words.clone(), &words)
    }

    pub(super) fn is_empty(&self) -> bool {
        self.exact.is_empty()
    }

    pub(super) fn same_wording(&self, other: &Fingerprint) -> bool {
        self.exact == other.exact
    }

    pub(super) fn shared_pairs(&self, other: &Fingerprint) -> usize {
        let (mut left, mut right, mut shared) = (0, 0, 0);
        while let (Some(a), Some(b)) = (self.pairs.get(left), other.pairs.get(right)) {
            left += usize::from(a <= b);
            right += usize::from(b <= a);
            shared += usize::from(a == b);
        }
        shared
    }

    pub(super) fn resembles(&self, other: &Fingerprint) -> bool {
        is_half_shared(
            self.shared_pairs(other),
            self.pairs.len(),
            other.pairs.len(),
        )
    }
}

fn is_half_shared(shared: usize, left: usize, right: usize) -> bool {
    shared > 0 && shared * 4 >= left + right
}

#[derive(Default)]
pub(super) struct FingerprintIndex {
    sizes: Vec<usize>,
    postings: HashMap<u64, Vec<usize>>,
    exact: HashSet<Vec<u64>>,
}

impl FingerprintIndex {
    pub(super) fn insert(&mut self, fingerprint: &Fingerprint) {
        let unit = self.sizes.len();
        self.sizes.push(fingerprint.pairs.len());
        for &pair in &fingerprint.pairs {
            self.postings.entry(pair).or_default().push(unit);
        }
        self.exact.insert(fingerprint.exact.clone());
    }

    pub(super) fn has_match(&self, fingerprint: &Fingerprint) -> bool {
        if fingerprint.is_empty() || self.exact.contains(&fingerprint.exact) {
            return true;
        }
        let mut shared: HashMap<usize, usize> = HashMap::new();
        for group in fingerprint.pairs.chunk_by(|a, b| a == b) {
            let Some(units) = self.postings.get(&group[0]) else {
                continue;
            };
            for same_unit in units.chunk_by(|a, b| a == b) {
                *shared.entry(same_unit[0]).or_default() += same_unit.len().min(group.len());
            }
        }
        shared
            .iter()
            .any(|(&unit, &count)| is_half_shared(count, fingerprint.pairs.len(), self.sizes[unit]))
    }
}
