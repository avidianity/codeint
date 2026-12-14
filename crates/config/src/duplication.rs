use std::collections::BTreeSet;
use std::fmt;
use std::num::NonZeroU32;

use codeint_model::RepoPath;
use globset::GlobSet;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::config_error::{ConfigFileKind, ConfigurationFileError, KeyPath, KeySegment, glob_set};

pub const DEFAULT_MIN_SIMILARITY: f64 = 0.85;
pub const DEFAULT_MIN_TOKENS: u32 = 75;
pub const DEFAULT_MIN_LINES: u32 = 1;
pub const DEFAULT_MIN_OCCURRENCES: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MinSimilarity(f64);

impl MinSimilarity {
    pub const DEFAULT: MinSimilarity = MinSimilarity(DEFAULT_MIN_SIMILARITY);

    pub fn new(value: f64) -> Option<MinSimilarity> {
        (value.is_finite() && value > 0.0 && value <= 1.0).then_some(MinSimilarity(value))
    }

    pub fn ratio(self) -> f64 {
        self.0
    }
}

impl Default for MinSimilarity {
    fn default() -> MinSimilarity {
        MinSimilarity::DEFAULT
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DuplicationNormalization {
    #[default]
    Structural,
    PreserveLiterals,
    Strict,
}

impl fmt::Display for DuplicationNormalization {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            DuplicationNormalization::Structural => "structural",
            DuplicationNormalization::PreserveLiterals => "preserve_literals",
            DuplicationNormalization::Strict => "strict",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct AcceptedCloneFile {
    #[schemars(
        description = "The 16-character hexadecimal Finding id of the accepted Clone group."
    )]
    pub(crate) id: String,
    #[schemars(
        with = "u32",
        range(min = 2, max = 1000000),
        description = "The reviewed instance count of the Clone group, at least 2. When a new instance appears and the group grows past this count, codeint reports it again."
    )]
    pub(crate) instances: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(description = "Optional explanation for why this Clone group is accepted.")]
    pub(crate) reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AcceptedClone {
    pub id: String,
    pub instances: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct DuplicationConfigFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "bool",
        description = "When true, detect near-duplicate code blocks using shingle similarity in addition to exact Clone groups; false by default."
    )]
    near_clones: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "f64",
        range(max = 1),
        extend("exclusiveMinimum" = 0),
        description = "Minimum Jaccard shingle similarity in (0, 1] required for two blocks to match as a near-clone; 0.85 by default."
    )]
    min_similarity: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "bool",
        description = "When true, codeint diff reports a Finding for each base Clone group where a change edits at least one copy and leaves at least one other copy unchanged; false by default."
    )]
    diverged_clone_siblings: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "u32",
        range(min = 1, max = 1000000),
        description = "Minimum normalized tokens required for a Clone group, from 1 to 1000000; 75 by default."
    )]
    min_tokens: Option<NonZeroU32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "u32",
        range(min = 1, max = 1000000),
        description = "Minimum source lines spanned by each occurrence in a Clone group, from 1 to 1000000; 1 by default."
    )]
    min_lines: Option<NonZeroU32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "u32",
        range(min = 2, max = 1000000),
        description = "Minimum non-overlapping occurrences required for a Clone group, from 2 to 1000000; 2 by default."
    )]
    min_occurrences: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "DuplicationNormalization",
        description = "Token normalization mode for Clone detection: structural (default, normalizes identifiers and literals), preserve_literals (normalizes identifiers only so boilerplate classes differing only in literal values do not match), or strict (compares identifiers and literals verbatim)."
    )]
    normalization: Option<DuplicationNormalization>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(
        description = "Globs of repository-relative file paths excluded from Duplication only while remaining measured by all other Metrics."
    )]
    ignore: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(
        description = "Reviewed Clone groups accepted at a recorded instance count. Each entry pairs a 16-character Clone group id with its reviewed instance count; when a new instance appears, the group reports again."
    )]
    accepted_clones: Vec<AcceptedCloneFile>,
}

impl DuplicationConfigFile {
    pub(crate) fn is_unset(&self) -> bool {
        self.near_clones.is_none()
            && self.min_similarity.is_none()
            && self.diverged_clone_siblings.is_none()
            && self.min_tokens.is_none()
            && self.min_lines.is_none()
            && self.min_occurrences.is_none()
            && self.normalization.is_none()
            && self.ignore.is_empty()
            && self.accepted_clones.is_empty()
    }

    pub(crate) fn normalized(self) -> DuplicationConfigFile {
        DuplicationConfigFile {
            near_clones: self.near_clones.filter(|&enabled| enabled),
            min_similarity: self
                .min_similarity
                .filter(|&ratio| ratio != DEFAULT_MIN_SIMILARITY),
            diverged_clone_siblings: self.diverged_clone_siblings.filter(|&enabled| enabled),
            min_tokens: self
                .min_tokens
                .filter(|tokens| tokens.get() != DEFAULT_MIN_TOKENS),
            min_lines: self
                .min_lines
                .filter(|lines| lines.get() != DEFAULT_MIN_LINES),
            min_occurrences: self
                .min_occurrences
                .filter(|&occurrences| occurrences != DEFAULT_MIN_OCCURRENCES),
            normalization: self
                .normalization
                .filter(|&mode| mode != DuplicationNormalization::Structural),
            ignore: self.ignore,
            accepted_clones: self
                .accepted_clones
                .into_iter()
                .map(|entry| AcceptedCloneFile {
                    id: entry.id.trim().to_ascii_lowercase(),
                    instances: entry.instances,
                    reason: None,
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct DuplicationConfig {
    pub near_clones: bool,
    pub min_similarity: MinSimilarity,
    pub diverged_clone_siblings: bool,
    pub min_tokens: NonZeroU32,
    pub min_lines: NonZeroU32,
    pub min_occurrences: u32,
    pub normalization: DuplicationNormalization,
    ignore_globs: Vec<String>,
    ignore: Option<GlobSet>,
    accepted_clones: Vec<AcceptedClone>,
}

impl PartialEq for DuplicationConfig {
    fn eq(&self, other: &Self) -> bool {
        self.near_clones == other.near_clones
            && self.min_similarity == other.min_similarity
            && self.diverged_clone_siblings == other.diverged_clone_siblings
            && self.min_tokens == other.min_tokens
            && self.min_lines == other.min_lines
            && self.min_occurrences == other.min_occurrences
            && self.normalization == other.normalization
            && self.ignore_globs == other.ignore_globs
            && self.accepted_clones == other.accepted_clones
    }
}

impl Default for DuplicationConfig {
    fn default() -> DuplicationConfig {
        DuplicationConfig {
            near_clones: false,
            min_similarity: MinSimilarity::DEFAULT,
            diverged_clone_siblings: false,
            min_tokens: NonZeroU32::new(DEFAULT_MIN_TOKENS).expect("75 is non-zero"),
            min_lines: NonZeroU32::new(DEFAULT_MIN_LINES).expect("1 is non-zero"),
            min_occurrences: DEFAULT_MIN_OCCURRENCES,
            normalization: DuplicationNormalization::Structural,
            ignore_globs: Vec::new(),
            ignore: None,
            accepted_clones: Vec::new(),
        }
    }
}

impl DuplicationConfig {
    pub(crate) fn from_file(
        file: DuplicationConfigFile,
    ) -> Result<DuplicationConfig, ConfigurationFileError> {
        let min_similarity = parse_min_similarity(file.min_similarity)?;
        let min_tokens = file
            .min_tokens
            .unwrap_or_else(|| NonZeroU32::new(DEFAULT_MIN_TOKENS).expect("75 is non-zero"));
        let min_lines = file
            .min_lines
            .unwrap_or_else(|| NonZeroU32::new(DEFAULT_MIN_LINES).expect("1 is non-zero"));
        let min_occurrences = parse_min_occurrences(file.min_occurrences)?;
        let ignore = parse_ignore_globs(&file.ignore)?;
        let accepted_clones = parse_accepted_clones(file.accepted_clones)?;
        Ok(DuplicationConfig {
            near_clones: file.near_clones.unwrap_or(false),
            min_similarity,
            diverged_clone_siblings: file.diverged_clone_siblings.unwrap_or(false),
            min_tokens,
            min_lines,
            min_occurrences,
            normalization: file.normalization.unwrap_or_default(),
            ignore_globs: file.ignore,
            ignore,
            accepted_clones,
        })
    }

    pub fn is_ignored(&self, path: &RepoPath) -> bool {
        self.ignore
            .as_ref()
            .is_some_and(|globs| globs.is_match(path.as_str()))
    }

    pub fn has_ignores(&self) -> bool {
        self.ignore.is_some()
    }

    pub fn ignore_globs(&self) -> &[String] {
        &self.ignore_globs
    }

    pub fn accepted_clones(&self) -> &[AcceptedClone] {
        &self.accepted_clones
    }
}

fn parse_min_similarity(value: Option<f64>) -> Result<MinSimilarity, ConfigurationFileError> {
    match value {
        Some(ratio) => MinSimilarity::new(ratio).ok_or_else(|| {
            ConfigurationFileError::OutOfExclusiveMinRange {
                file: ConfigFileKind::Json,
                key: KeyPath::nested("duplication", "min_similarity"),
                exclusive_minimum: 0.0,
                maximum: 1.0,
                found: ratio,
            }
        }),
        None => Ok(MinSimilarity::DEFAULT),
    }
}

fn parse_min_occurrences(value: Option<u32>) -> Result<u32, ConfigurationFileError> {
    let min_occurrences = value.unwrap_or(DEFAULT_MIN_OCCURRENCES);
    if min_occurrences < 2 {
        return Err(ConfigurationFileError::OutOfRange {
            file: ConfigFileKind::Json,
            key: KeyPath::nested("duplication", "min_occurrences"),
            minimum: 2.0,
            maximum: 1_000_000.0,
            found: f64::from(min_occurrences),
        });
    }
    Ok(min_occurrences)
}

fn parse_ignore_globs(globs: &[String]) -> Result<Option<GlobSet>, ConfigurationFileError> {
    if globs.is_empty() {
        return Ok(None);
    }
    let ignore_key = KeyPath::nested("duplication", "ignore");
    for (index, glob) in globs.iter().enumerate() {
        if glob.trim().is_empty() {
            return Err(ConfigurationFileError::EmptyDuplicationIgnore {
                file: ConfigFileKind::Json,
                key: ignore_key.child(KeySegment::Index(index)),
            });
        }
    }
    glob_set(&ignore_key, globs).map(Some)
}

fn parse_accepted_clones(
    entries: Vec<AcceptedCloneFile>,
) -> Result<Vec<AcceptedClone>, ConfigurationFileError> {
    let accepted_key = KeyPath::nested("duplication", "accepted_clones");
    let mut seen_ids = BTreeSet::new();
    let mut accepted_clones = Vec::with_capacity(entries.len());
    for (index, entry) in entries.into_iter().enumerate() {
        let entry_key = accepted_key.child(KeySegment::Index(index));
        let trimmed_id = entry.id.trim();
        if !is_valid_finding_id_hex(trimmed_id) {
            return Err(ConfigurationFileError::InvalidAcceptedCloneId {
                file: ConfigFileKind::Json,
                key: entry_key.child(KeySegment::Key("id".to_owned())),
                found: entry.id,
            });
        }
        let normalized_id = trimmed_id.to_ascii_lowercase();
        if !seen_ids.insert(normalized_id.clone()) {
            return Err(ConfigurationFileError::DuplicateAcceptedCloneId {
                file: ConfigFileKind::Json,
                key: entry_key.child(KeySegment::Key("id".to_owned())),
                id: normalized_id,
            });
        }
        if entry.instances < 2 {
            return Err(ConfigurationFileError::OutOfRange {
                file: ConfigFileKind::Json,
                key: entry_key.child(KeySegment::Key("instances".to_owned())),
                minimum: 2.0,
                maximum: 1_000_000.0,
                found: f64::from(entry.instances),
            });
        }
        accepted_clones.push(AcceptedClone {
            id: normalized_id,
            instances: entry.instances,
            reason: entry.reason,
        });
    }
    Ok(accepted_clones)
}

fn is_valid_finding_id_hex(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|byte| byte.is_ascii_hexdigit())
}
