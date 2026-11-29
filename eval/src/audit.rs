use std::collections::{BTreeMap, BTreeSet};

use codeint_model::StableHasher;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::lowering::{LoweredFile, LoweredOutcome};

pub const MAX_ITEMS_PER_REPOSITORY: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditCategory {
    SourceSets,
    FlaggedLines,
    OrphanFiles,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditSample {
    pub category: AuditCategory,
    pub seed: String,
    pub population: u64,
    pub items: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct AuditCandidate {
    pub(crate) item: String,
    pub(crate) language: String,
    pub(crate) repository: String,
}

#[derive(Default)]
pub(crate) struct AuditPopulation {
    source_sets: Vec<AuditCandidate>,
    flagged_lines: Vec<AuditCandidate>,
    orphan_files: Vec<AuditCandidate>,
    commits: Vec<String>,
}

struct RepositoryBucket {
    repository: String,
    items: Vec<String>,
}

struct LanguageStratum {
    repositories: Vec<RepositoryBucket>,
    next_repository: usize,
}

fn findings(section: &Value) -> impl Iterator<Item = &Value> {
    section["findings"].as_array().into_iter().flatten()
}

fn text<'value>(finding: &'value Value, field: &str) -> &'value str {
    finding[field].as_str().unwrap_or_default()
}

fn candidate(language: &str, repository: &str, item: String) -> AuditCandidate {
    AuditCandidate {
        language: language.to_owned(),
        repository: repository.to_owned(),
        item,
    }
}

impl AuditPopulation {
    pub(crate) fn add_repository(
        &mut self,
        language: &str,
        repository: &str,
        commit: &str,
        report: &Value,
        lowered: &[LoweredFile],
    ) {
        self.commits.push(commit.to_owned());
        let source_sets = report["source_sets"]
            .as_object()
            .cloned()
            .unwrap_or_default();
        for section in source_sets.values() {
            self.flagged_lines
                .extend(findings(&section["verbosity"]).map(|finding| {
                    candidate(
                        language,
                        repository,
                        format!(
                            "{repository} {}:{} {}",
                            text(finding, "path"),
                            finding["line"],
                            text(finding, "rule")
                        ),
                    )
                }));
        }
        self.orphan_files.extend(
            findings(&report["source_sets"]["production"]["orphan_files"]).map(|finding| {
                candidate(
                    language,
                    repository,
                    format!(
                        "{repository} {} {}",
                        text(finding, "path"),
                        text(finding, "kind")
                    ),
                )
            }),
        );
        self.source_sets
            .extend(lowered.iter().filter_map(|file| match &file.outcome {
                LoweredOutcome::Measured { source_set, .. } => Some(candidate(
                    language,
                    repository,
                    format!("{repository} {} {}", file.path, source_set.key()),
                )),
                LoweredOutcome::Unparsable | LoweredOutcome::NotMeasured => None,
            }));
    }

    pub(crate) fn absorb(&mut self, mut other: AuditPopulation) {
        self.source_sets.append(&mut other.source_sets);
        self.flagged_lines.append(&mut other.flagged_lines);
        self.orphan_files.append(&mut other.orphan_files);
        self.commits.append(&mut other.commits);
    }

    pub(crate) fn draw(self, size: usize) -> Vec<AuditSample> {
        let seed = seed_for(&self.commits);
        [
            (AuditCategory::SourceSets, self.source_sets),
            (AuditCategory::FlaggedLines, self.flagged_lines),
            (AuditCategory::OrphanFiles, self.orphan_files),
        ]
        .into_iter()
        .map(|(category, candidates)| {
            let unique = deduplicate_candidates(candidates);
            let population = unique.len() as u64;
            AuditSample {
                category,
                seed: format!("{seed:016x}"),
                population,
                items: stratified_sample(unique, category, seed, size),
            }
        })
        .collect()
    }
}

fn deduplicate_candidates(mut candidates: Vec<AuditCandidate>) -> Vec<AuditCandidate> {
    candidates.sort();
    candidates.dedup_by(|left, right| left.item == right.item);
    candidates
}

fn seed_for(commits: &[String]) -> u64 {
    let mut sorted = commits.to_vec();
    sorted.sort();
    sorted.dedup();
    sorted
        .iter()
        .fold(StableHasher::new(), |hasher, commit| {
            hasher.write_bytes(commit.as_bytes())
        })
        .finish()
}

fn derived_seed(seed: u64, category: AuditCategory, parts: &[&str]) -> u64 {
    let mut hasher = StableHasher::new()
        .write_bytes(&seed.to_le_bytes())
        .write_bytes(&[category as u8]);
    for part in parts {
        hasher = hasher.write_bytes(&[0]).write_bytes(part.as_bytes());
    }
    hasher.finish()
}

struct SplitMix64(u64);

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }
}

fn shuffle_with_seed<T>(items: &mut [T], seed: u64) {
    let mut random = SplitMix64(seed);
    for index in 0..items.len() {
        let remaining = (items.len() - index) as u64;
        let chosen = index + (random.next() % remaining) as usize;
        items.swap(index, chosen);
    }
}

pub(crate) fn per_repository_cap(size: usize, unique_repositories: usize) -> usize {
    if size == 0 || unique_repositories == 0 {
        return 0;
    }
    if unique_repositories == 1 {
        return size;
    }
    size.div_ceil(unique_repositories)
        .clamp(1, MAX_ITEMS_PER_REPOSITORY)
}

fn build_strata(
    candidates: Vec<AuditCandidate>,
    category: AuditCategory,
    seed: u64,
) -> (Vec<LanguageStratum>, usize) {
    let mut grouped: BTreeMap<String, BTreeMap<String, Vec<String>>> = BTreeMap::new();
    let mut unique_repos = BTreeSet::new();
    for entry in candidates {
        unique_repos.insert(entry.repository.clone());
        grouped
            .entry(entry.language)
            .or_default()
            .entry(entry.repository)
            .or_default()
            .push(entry.item);
    }
    let mut languages: Vec<(String, BTreeMap<String, Vec<String>>)> = grouped.into_iter().collect();
    shuffle_with_seed(&mut languages, derived_seed(seed, category, &["languages"]));
    let strata = languages
        .into_iter()
        .map(|(language, repos)| {
            let mut buckets: Vec<RepositoryBucket> = repos
                .into_iter()
                .map(|(repository, mut items)| {
                    items.sort();
                    shuffle_with_seed(
                        &mut items,
                        derived_seed(seed, category, &[&language, &repository]),
                    );
                    items.reverse();
                    RepositoryBucket { repository, items }
                })
                .collect();
            shuffle_with_seed(&mut buckets, derived_seed(seed, category, &[&language]));
            LanguageStratum {
                repositories: buckets,
                next_repository: 0,
            }
        })
        .collect();
    (strata, unique_repos.len())
}

fn draw_from_stratum(
    stratum: &mut LanguageStratum,
    taken: &mut BTreeMap<String, usize>,
    cap: usize,
) -> Option<String> {
    let total = stratum.repositories.len();
    for offset in 0..total {
        let index = (stratum.next_repository + offset) % total;
        let bucket = &mut stratum.repositories[index];
        let count = taken.get(&bucket.repository).copied().unwrap_or(0);
        if count >= cap {
            continue;
        }
        if let Some(item) = bucket.items.pop() {
            *taken.entry(bucket.repository.clone()).or_default() += 1;
            stratum.next_repository = (index + 1) % total;
            return Some(item);
        }
    }
    None
}

pub(crate) fn stratified_sample(
    candidates: Vec<AuditCandidate>,
    category: AuditCategory,
    seed: u64,
    size: usize,
) -> Vec<String> {
    let unique = deduplicate_candidates(candidates);
    if size == 0 || unique.is_empty() {
        return Vec::new();
    }
    let (mut strata, unique_repositories) = build_strata(unique, category, seed);
    let cap = per_repository_cap(size, unique_repositories);
    let mut taken: BTreeMap<String, usize> = BTreeMap::new();
    let mut sampled = Vec::with_capacity(size);
    while sampled.len() < size {
        let mut progressed = false;
        for stratum in &mut strata {
            if sampled.len() >= size {
                break;
            }
            if let Some(item) = draw_from_stratum(stratum, &mut taken, cap) {
                sampled.push(item);
                progressed = true;
            }
        }
        if !progressed {
            break;
        }
    }
    sampled
}

#[cfg(test)]
mod tests;
