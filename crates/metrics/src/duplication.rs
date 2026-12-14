use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::num::{NonZeroU32, NonZeroUsize};

use codeint_model::{Metric, Package, RepoPath, SourceSetModel, StableHasher, Token, TokenKind};
use rayon::prelude::*;

use crate::line_share::{LineShare, line_shares_by_package};

use crate::FindingId;
use crate::finding_id::{FindingContext, FindingIds};

mod near_clones;
#[cfg(test)]
mod tests;

pub use near_clones::NearCloneConfig;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MinimumCloneTokens(NonZeroUsize);

impl MinimumCloneTokens {
    pub const DEFAULT: MinimumCloneTokens =
        MinimumCloneTokens(NonZeroUsize::new(75).expect("75 is not zero"));

    pub fn new(tokens: NonZeroUsize) -> MinimumCloneTokens {
        MinimumCloneTokens(tokens)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MinimumDistinctTokens(usize);

impl MinimumDistinctTokens {
    pub const DEFAULT: MinimumDistinctTokens = MinimumDistinctTokens(14);

    pub fn new(tokens: usize) -> MinimumDistinctTokens {
        MinimumDistinctTokens(tokens)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TokenNormalization {
    #[default]
    Structural,
    PreserveLiterals,
    Strict,
}

pub struct DuplicationOptions<'a> {
    pub minimum_tokens: MinimumCloneTokens,
    pub minimum_distinct: MinimumDistinctTokens,
    pub minimum_lines: NonZeroU32,
    pub minimum_occurrences: usize,
    pub normalization: TokenNormalization,
    pub near_clones: Option<NearCloneConfig>,
    pub is_ignored: Option<&'a (dyn Fn(&RepoPath) -> bool + Sync)>,
    pub accepted_clones: Option<&'a BTreeMap<FindingId, usize>>,
}

impl Default for DuplicationOptions<'_> {
    fn default() -> DuplicationOptions<'static> {
        DuplicationOptions {
            minimum_tokens: MinimumCloneTokens::DEFAULT,
            minimum_distinct: MinimumDistinctTokens::DEFAULT,
            minimum_lines: NonZeroU32::new(1).expect("1 is non-zero"),
            minimum_occurrences: 2,
            normalization: TokenNormalization::Structural,
            near_clones: None,
            is_ignored: None,
            accepted_clones: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Duplication {
    pub clone_lines: CloneLines,
    pub exact_clone_lines: CloneLines,
    pub source_lines: u64,
    pub clone_groups: Vec<CloneGroup>,
    pub clone_families: Vec<CloneFamily>,
    excluded_files: BTreeSet<RepoPath>,
}

impl Duplication {
    pub fn measure(
        model: &SourceSetModel,
        minimum: MinimumCloneTokens,
        minimum_distinct: MinimumDistinctTokens,
    ) -> Duplication {
        Duplication::measure_with_near_clones(model, minimum, minimum_distinct, None)
    }

    pub fn measure_with_near_clones(
        model: &SourceSetModel,
        minimum: MinimumCloneTokens,
        minimum_distinct: MinimumDistinctTokens,
        near_clones: Option<NearCloneConfig>,
    ) -> Duplication {
        Duplication::measure_with_options(
            model,
            &DuplicationOptions {
                minimum_tokens: minimum,
                minimum_distinct,
                near_clones,
                ..DuplicationOptions::default()
            },
        )
    }

    pub fn measure_with_options(
        model: &SourceSetModel,
        options: &DuplicationOptions<'_>,
    ) -> Duplication {
        let ignored_files: Vec<bool> = model
            .files
            .iter()
            .map(|file| options.is_ignored.is_some_and(|pred| pred(&file.path)))
            .collect();
        let excluded_files: BTreeSet<RepoPath> = model
            .files
            .iter()
            .enumerate()
            .filter(|&(index, _)| ignored_files[index])
            .map(|(_, file)| file.path.clone())
            .collect();
        let runs = searched_runs(model, &ignored_files);
        let unidentified_groups = collect_unidentified_exact_groups(model, &runs, options);
        let mut exact = collect_exact_groups(model, unidentified_groups, options);
        let mut total_lines_by_file = exact.lines_by_file.clone();
        append_near_clones(
            model,
            &runs,
            options,
            &exact.all_exact_for_near,
            &mut total_lines_by_file,
            &mut exact.clone_groups,
            &mut exact.cluster_inputs,
        );
        let clone_families = build_clone_families(model, &exact.cluster_inputs);
        Duplication {
            clone_lines: CloneLines::of_files(model, total_lines_by_file),
            exact_clone_lines: CloneLines::of_files(model, exact.lines_by_file),
            source_lines: model
                .files
                .iter()
                .enumerate()
                .filter(|&(index, _)| !ignored_files[index])
                .map(|(_, file)| u64::from(file.model.source_lines))
                .sum(),
            clone_groups: exact.clone_groups,
            clone_families,
            excluded_files,
        }
    }

    pub fn merge(parts: impl IntoIterator<Item = Duplication>) -> Duplication {
        let mut clone_lines = CloneLines::default();
        let mut exact_clone_lines = CloneLines::default();
        let mut source_lines = 0u64;
        let mut clone_groups = Vec::new();
        let mut clone_families = Vec::new();
        let mut excluded_files = BTreeSet::new();
        for part in parts {
            clone_lines.extend_from(part.clone_lines);
            exact_clone_lines.extend_from(part.exact_clone_lines);
            source_lines += part.source_lines;
            clone_groups.extend(part.clone_groups);
            clone_families.extend(part.clone_families);
            excluded_files.extend(part.excluded_files);
        }
        sort_clone_groups(&mut clone_groups);
        sort_clone_families(&mut clone_families);
        Duplication {
            clone_lines,
            exact_clone_lines,
            source_lines,
            clone_groups,
            clone_families,
            excluded_files,
        }
    }

    pub fn ratio(&self) -> f64 {
        if self.source_lines == 0 {
            0.0
        } else {
            self.clone_lines.count() as f64 / self.source_lines as f64
        }
    }

    pub fn by_package<'model>(
        &self,
        model: &'model SourceSetModel,
    ) -> BTreeMap<Package<'model>, LineShare> {
        if self.excluded_files.is_empty() {
            return line_shares_by_package(model, self.clone_lines.count_by_file());
        }
        let mut shares: BTreeMap<Package<'model>, LineShare> = model
            .workspace
            .packages()
            .map(|package| (package, LineShare::default()))
            .collect();
        for file in &model.files {
            if self.excluded_files.contains(&file.path) {
                continue;
            }
            shares
                .entry(model.package_of_file(&file.path))
                .or_default()
                .source_lines += u64::from(file.model.source_lines);
        }
        for (path, lines) in self.clone_lines.count_by_file() {
            shares.entry(model.package_of_file(path)).or_default().lines += lines;
        }
        shares
    }

    pub fn for_subset(
        &self,
        source_lines: u64,
        include: impl Fn(&RepoPath) -> bool,
    ) -> Duplication {
        let clone_lines = self.clone_lines.filter(&include);
        let exact_clone_lines = self.exact_clone_lines.filter(&include);
        let clone_groups = self
            .clone_groups
            .iter()
            .filter(|group| {
                group
                    .fragments
                    .iter()
                    .any(|fragment| include(&fragment.path))
            })
            .cloned()
            .collect();
        let clone_families = self
            .clone_families
            .iter()
            .filter(|family| {
                family
                    .fragments
                    .iter()
                    .any(|fragment| include(&fragment.path))
            })
            .cloned()
            .collect();
        let excluded_files = self
            .excluded_files
            .iter()
            .filter(|&path| include(path))
            .cloned()
            .collect();
        Duplication {
            clone_lines,
            exact_clone_lines,
            source_lines,
            clone_groups,
            clone_families,
            excluded_files,
        }
    }
}

struct ExactGroupsResult {
    lines_by_file: Vec<Vec<u32>>,
    clone_groups: Vec<CloneGroup>,
    cluster_inputs: Vec<GroupClusterInput>,
    all_exact_for_near: Vec<GroupClusterInput>,
}

fn collect_unidentified_exact_groups(
    model: &SourceSetModel,
    runs: &[SearchedRun<'_>],
    options: &DuplicationOptions<'_>,
) -> Vec<UnidentifiedGroup> {
    let window = options.minimum_tokens.0.get();
    let normalization = options.normalization;
    let classes = equal_window_classes(model, runs, window, normalization);
    let max_runs = maximal_runs(model, &classes, window, normalization);
    drop(classes);
    let mut unidentified_groups: Vec<UnidentifiedGroup> = max_runs
        .into_par_iter()
        .filter_map(|(tokens, starts)| build_unidentified_group(model, tokens, starts, options))
        .collect();
    unidentified_groups.sort_by(|left, right| {
        right
            .tokens
            .cmp(&left.tokens)
            .then_with(|| left.fragments.cmp(&right.fragments))
    });
    unidentified_groups
}

fn build_unidentified_group(
    model: &SourceSetModel,
    tokens: usize,
    starts: Vec<Position>,
    options: &DuplicationOptions<'_>,
) -> Option<UnidentifiedGroup> {
    let first = starts[0];
    let first_fragment = &model.files[first.file].model.tokens[first.token..first.token + tokens];
    if distinct_normalized_tokens(first_fragment) < options.minimum_distinct.0 {
        return None;
    }
    let min_lines = options.minimum_lines.get();
    let min_occurrences = options.minimum_occurrences.max(2);
    let mut fragments = Vec::with_capacity(starts.len());
    let mut spans = Vec::with_capacity(starts.len());
    for Position { file, token } in starts {
        let covered = &model.files[file].model.tokens[token..token + tokens];
        let frag = fragment(&model.files[file].path, covered);
        if fragment_line_span(&frag) < min_lines {
            continue;
        }
        fragments.push(frag);
        spans.push(TokenSpan {
            file,
            start_token: token,
            end_token: token + tokens,
        });
    }
    if fragments.len() < min_occurrences {
        return None;
    }
    fragments.sort();
    Some(UnidentifiedGroup {
        tokens,
        first,
        fragments,
        spans,
    })
}

fn collect_exact_groups(
    model: &SourceSetModel,
    unidentified_groups: Vec<UnidentifiedGroup>,
    options: &DuplicationOptions<'_>,
) -> ExactGroupsResult {
    let mut lines_by_file: Vec<Vec<u32>> = vec![Vec::new(); model.files.len()];
    let mut identifier = FragmentIdentifier::new(Metric::Duplication.key(), model);
    let mut clone_groups = Vec::with_capacity(unidentified_groups.len());
    let mut cluster_inputs = Vec::with_capacity(unidentified_groups.len());
    let mut all_exact_for_near = if options.near_clones.is_some() {
        Vec::with_capacity(unidentified_groups.len())
    } else {
        Vec::new()
    };
    for group in unidentified_groups {
        let first_fragment = &model.files[group.first.file].model.tokens
            [group.first.token..group.first.token + group.tokens];
        let digest = normalized_content_digest(first_fragment, options.normalization);
        let (id, context) = identifier.identify(
            &group.fragments,
            first_fragment
                .iter()
                .map(|token| normalized_for(token, options.normalization).hash_input()),
        );
        let accepted = is_accepted_clone(options.accepted_clones, id, group.fragments.len());
        if options.near_clones.is_some() {
            all_exact_for_near.push(GroupClusterInput {
                id,
                spans: group.spans.clone(),
                content_digest: digest,
            });
        }
        if accepted {
            continue;
        }
        extend_lines_for_spans(model, &group.spans, &mut lines_by_file);
        clone_groups.push(CloneGroup {
            id,
            context,
            tokens: group.tokens,
            similarity: None,
            fragments: group.fragments,
        });
        cluster_inputs.push(GroupClusterInput {
            id,
            spans: group.spans,
            content_digest: digest,
        });
    }
    compact_line_sets(&mut lines_by_file);
    ExactGroupsResult {
        lines_by_file,
        clone_groups,
        cluster_inputs,
        all_exact_for_near,
    }
}

fn append_near_clones(
    model: &SourceSetModel,
    runs: &[SearchedRun<'_>],
    options: &DuplicationOptions<'_>,
    all_exact_for_near: &[GroupClusterInput],
    total_lines_by_file: &mut [Vec<u32>],
    clone_groups: &mut Vec<CloneGroup>,
    cluster_inputs: &mut Vec<GroupClusterInput>,
) {
    let Some(config) = options.near_clones else {
        return;
    };
    let near = near_clones::detect_near_clones(
        model,
        runs,
        near_clones::NearCloneSearchParams {
            window: options.minimum_tokens.0.get(),
            minimum_distinct: options.minimum_distinct.0,
            min_lines: options.minimum_lines.get(),
            min_occurrences: options.minimum_occurrences.max(2),
            normalization: options.normalization,
            min_similarity: config.min_similarity(),
        },
        all_exact_for_near,
    );
    for (group, cluster) in near.groups.into_iter().zip(near.cluster_inputs) {
        if is_accepted_clone(options.accepted_clones, group.id, group.fragments.len()) {
            continue;
        }
        extend_lines_for_spans(model, &cluster.spans, total_lines_by_file);
        clone_groups.push(group);
        cluster_inputs.push(cluster);
    }
    compact_line_sets(total_lines_by_file);
    sort_clone_groups(clone_groups);
}

fn extend_lines_for_spans(
    model: &SourceSetModel,
    spans: &[TokenSpan],
    lines_by_file: &mut [Vec<u32>],
) {
    for span in spans {
        let covered = &model.files[span.file].model.tokens[span.start_token..span.end_token];
        extend_lines_from_tokens(&mut lines_by_file[span.file], covered);
    }
}

fn is_accepted_clone(
    accepted_clones: Option<&BTreeMap<FindingId, usize>>,
    id: FindingId,
    instances: usize,
) -> bool {
    accepted_clones
        .and_then(|map| map.get(&id))
        .is_some_and(|&max_instances| instances <= max_instances)
}

pub(super) fn fragment_line_span(fragment: &Fragment) -> u32 {
    fragment.end_line.saturating_sub(fragment.start_line) + 1
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CloneLines(BTreeMap<RepoPath, Vec<u32>>);

impl CloneLines {
    fn of_files(model: &SourceSetModel, lines_by_file: Vec<Vec<u32>>) -> CloneLines {
        CloneLines(
            lines_by_file
                .into_iter()
                .enumerate()
                .filter(|(_, lines)| !lines.is_empty())
                .map(|(file, lines)| (model.files[file].path.clone(), lines))
                .collect(),
        )
    }

    fn filter(&self, include: impl Fn(&RepoPath) -> bool) -> CloneLines {
        CloneLines(
            self.0
                .iter()
                .filter(|(path, _)| include(path))
                .map(|(path, lines)| (path.clone(), lines.clone()))
                .collect(),
        )
    }

    pub fn count(&self) -> u64 {
        self.0.values().map(|lines| lines.len() as u64).sum()
    }

    pub fn count_by_file(&self) -> impl Iterator<Item = (&RepoPath, u64)> {
        self.0
            .iter()
            .map(|(path, lines)| (path, lines.len() as u64))
    }

    pub fn contains(&self, path: &RepoPath, line: u32) -> bool {
        self.0
            .get(path)
            .is_some_and(|lines| lines.binary_search(&line).is_ok())
    }

    fn extend_from(&mut self, other: CloneLines) {
        for (path, lines) in other.0 {
            match self.0.entry(path) {
                std::collections::btree_map::Entry::Vacant(entry) => {
                    entry.insert(lines);
                }
                std::collections::btree_map::Entry::Occupied(mut entry) => {
                    let existing = entry.get_mut();
                    existing.extend(lines);
                    existing.sort_unstable();
                    existing.dedup();
                }
            }
        }
    }
}

fn sort_clone_groups(groups: &mut [CloneGroup]) {
    groups.sort_by(|left, right| {
        right
            .tokens
            .cmp(&left.tokens)
            .then_with(|| left.fragments.cmp(&right.fragments))
    });
}

fn sort_clone_families(families: &mut [CloneFamily]) {
    families.sort_by(|left, right| {
        right
            .duplicated_lines
            .cmp(&left.duplicated_lines)
            .then_with(|| right.fragments.len().cmp(&left.fragments.len()))
            .then_with(|| left.fragments.cmp(&right.fragments))
    });
}

fn extend_lines_from_tokens(target: &mut Vec<u32>, covered: &[Token]) {
    let mut previous = target.last().copied();
    for token in covered {
        if previous != Some(token.line) {
            target.push(token.line);
            previous = Some(token.line);
        }
    }
}

fn compact_line_sets(lines_by_file: &mut [Vec<u32>]) {
    for lines in lines_by_file {
        if lines.len() > 1 {
            lines.sort_unstable();
            lines.dedup();
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CloneGroup {
    pub id: FindingId,
    pub context: FindingContext,
    pub tokens: usize,
    pub similarity: Option<f64>,
    pub fragments: Vec<Fragment>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CloneFamily {
    pub id: FindingId,
    pub context: FindingContext,
    pub duplicated_lines: u64,
    pub clone_group_ids: Vec<FindingId>,
    pub fragments: Vec<Fragment>,
}

pub(super) struct FragmentIdentifier<'model> {
    ids: FindingIds,
    tokens_by_path: HashMap<&'model RepoPath, &'model [Token]>,
}

impl<'model> FragmentIdentifier<'model> {
    pub(super) fn new(metric_key: &'static str, model: &'model SourceSetModel) -> Self {
        let tokens_by_path = model
            .files
            .iter()
            .map(|file| (&file.path, file.model.tokens.as_slice()))
            .collect();
        FragmentIdentifier {
            ids: FindingIds::for_key(metric_key),
            tokens_by_path,
        }
    }

    pub(super) fn identify(
        &mut self,
        fragments: &[Fragment],
        content: impl IntoIterator<Item = u64>,
    ) -> (FindingId, FindingContext) {
        let (id, content_hash) = self
            .ids
            .next_with_content_hash(fragments.iter().map(|fragment| &fragment.path), content);
        let context = FindingContext::for_spans(
            content_hash,
            fragments.iter().map(|fragment| {
                let tokens = self
                    .tokens_by_path
                    .get(&fragment.path)
                    .copied()
                    .unwrap_or_default();
                (tokens, fragment.start_line, fragment.end_line)
            }),
        );
        (id, context)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Fragment {
    pub path: RepoPath,
    pub start_line: u32,
    pub end_line: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct TokenSpan {
    file: usize,
    start_token: usize,
    end_token: usize,
}

struct UnidentifiedGroup {
    tokens: usize,
    first: Position,
    fragments: Vec<Fragment>,
    spans: Vec<TokenSpan>,
}

struct GroupClusterInput {
    id: FindingId,
    spans: Vec<TokenSpan>,
    content_digest: u64,
}

struct UnidentifiedFamily {
    duplicated_lines: u64,
    clone_group_ids: Vec<FindingId>,
    fragments: Vec<Fragment>,
    content_digests: Vec<u64>,
}

struct DisjointSet {
    parent: Vec<usize>,
    rank: Vec<u8>,
}

impl DisjointSet {
    fn new(len: usize) -> DisjointSet {
        DisjointSet {
            parent: (0..len).collect(),
            rank: vec![0; len],
        }
    }

    fn find(&mut self, mut node: usize) -> usize {
        while self.parent[node] != node {
            let grandparent = self.parent[self.parent[node]];
            self.parent[node] = grandparent;
            node = grandparent;
        }
        node
    }

    fn union(&mut self, left: usize, right: usize) {
        let left_root = self.find(left);
        let right_root = self.find(right);
        if left_root == right_root {
            return;
        }
        match self.rank[left_root].cmp(&self.rank[right_root]) {
            std::cmp::Ordering::Less => self.parent[left_root] = right_root,
            std::cmp::Ordering::Greater => self.parent[right_root] = left_root,
            std::cmp::Ordering::Equal => {
                self.parent[right_root] = left_root;
                self.rank[left_root] += 1;
            }
        }
    }
}

const MINIMUM_CLONE_FAMILY_LOCATIONS: usize = 3;

fn content_digest(normalized_content: &[u64]) -> u64 {
    normalized_content
        .iter()
        .fold(
            StableHasher::new().write_u64(normalized_content.len() as u64),
            |hasher, &token| hasher.write_u64(token),
        )
        .finish()
}

fn normalized_content_digest(tokens: &[Token], normalization: TokenNormalization) -> u64 {
    tokens
        .iter()
        .fold(
            StableHasher::new().write_u64(tokens.len() as u64),
            |hasher, token| hasher.write_u64(normalized_for(token, normalization).hash_input()),
        )
        .finish()
}

fn build_clone_families(model: &SourceSetModel, groups: &[GroupClusterInput]) -> Vec<CloneFamily> {
    if groups.is_empty() {
        return Vec::new();
    }
    let components = overlapping_group_components(groups);
    let mut unidentified: Vec<UnidentifiedFamily> = components
        .into_values()
        .filter_map(|group_indices| family_from_component(model, groups, &group_indices))
        .collect();
    unidentified.sort_by(|left, right| left.fragments.cmp(&right.fragments));
    let mut identifier = FragmentIdentifier::new("clone_family", model);
    let mut families: Vec<CloneFamily> = unidentified
        .into_iter()
        .map(|family| {
            let (id, context) = identifier.identify(&family.fragments, family.content_digests);
            CloneFamily {
                id,
                context,
                duplicated_lines: family.duplicated_lines,
                clone_group_ids: family.clone_group_ids,
                fragments: family.fragments,
            }
        })
        .collect();
    sort_clone_families(&mut families);
    families
}

fn overlapping_group_components(groups: &[GroupClusterInput]) -> BTreeMap<usize, Vec<usize>> {
    let mut occurrences: Vec<(usize, usize, usize, usize)> = groups
        .iter()
        .enumerate()
        .flat_map(|(group_index, group)| {
            group
                .spans
                .iter()
                .map(move |span| (span.file, span.start_token, span.end_token, group_index))
        })
        .collect();
    occurrences
        .sort_unstable_by_key(|&(file, start, end, group)| (file, start, Reverse(end), group));
    let mut dsu = DisjointSet::new(groups.len());
    let mut active: Option<(usize, usize, usize)> = None;
    for (file, start, end, group) in occurrences {
        match active {
            Some((active_file, active_end, active_group))
                if active_file == file && start < active_end =>
            {
                dsu.union(active_group, group);
                if end > active_end {
                    active = Some((file, end, group));
                }
            }
            _ => active = Some((file, end, group)),
        }
    }
    let mut components: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for group_index in 0..groups.len() {
        components
            .entry(dsu.find(group_index))
            .or_default()
            .push(group_index);
    }
    components
}

fn family_from_component(
    model: &SourceSetModel,
    groups: &[GroupClusterInput],
    group_indices: &[usize],
) -> Option<UnidentifiedFamily> {
    let raw_spans: Vec<TokenSpan> = group_indices
        .iter()
        .flat_map(|&index| groups[index].spans.iter().copied())
        .collect();
    let merged_spans = merge_non_bridging_spans(&raw_spans);
    let mut fragments: Vec<Fragment> = merged_spans
        .iter()
        .map(|span| {
            let file = &model.files[span.file];
            fragment(
                &file.path,
                &file.model.tokens[span.start_token..span.end_token],
            )
        })
        .collect();
    fragments.sort();
    if fragments.len() < MINIMUM_CLONE_FAMILY_LOCATIONS {
        return None;
    }
    let duplicated_lines = unique_line_count(model, &raw_spans);
    let clone_group_ids: Vec<FindingId> = group_indices
        .iter()
        .map(|&index| groups[index].id)
        .collect();
    let mut content_digests: Vec<u64> = group_indices
        .iter()
        .map(|&index| groups[index].content_digest)
        .collect();
    content_digests.sort_unstable();
    Some(UnidentifiedFamily {
        duplicated_lines,
        clone_group_ids,
        fragments,
        content_digests,
    })
}

fn merge_non_bridging_spans(raw_spans: &[TokenSpan]) -> Vec<TokenSpan> {
    let mut spans = raw_spans.to_vec();
    spans.sort_unstable();
    spans.dedup();
    let mut by_file: BTreeMap<usize, Vec<TokenSpan>> = BTreeMap::new();
    for span in spans {
        by_file.entry(span.file).or_default().push(span);
    }
    let mut result = Vec::new();
    for file_spans in by_file.into_values() {
        result.extend(merge_non_bridging_file_spans(file_spans));
    }
    result
}

fn merge_non_bridging_file_spans(mut spans: Vec<TokenSpan>) -> Vec<TokenSpan> {
    let mut by_end = spans.clone();
    by_end.sort_unstable_by_key(|span| (span.end_token, span.start_token));
    let mut kept: Vec<TokenSpan> = Vec::new();
    for span in by_end {
        if kept
            .last()
            .is_none_or(|last| span.start_token >= last.end_token)
        {
            kept.push(span);
        }
    }
    spans.sort_unstable_by_key(|span| (span.start_token, span.end_token));
    for span in spans {
        let first = kept.partition_point(|existing| existing.end_token <= span.start_token);
        let after = kept.partition_point(|existing| existing.start_token < span.end_token);
        if after == first + 1 {
            let target = &mut kept[first];
            target.start_token = target.start_token.min(span.start_token);
            target.end_token = target.end_token.max(span.end_token);
        }
    }
    kept
}

fn merge_overlapping_spans(mut spans: Vec<TokenSpan>) -> Vec<TokenSpan> {
    spans.sort_unstable();
    let mut merged: Vec<TokenSpan> = Vec::with_capacity(spans.len());
    for span in spans {
        match merged.last_mut() {
            Some(last) if last.file == span.file && span.start_token < last.end_token => {
                last.end_token = last.end_token.max(span.end_token);
            }
            _ => merged.push(span),
        }
    }
    merged
}

fn unique_line_count(model: &SourceSetModel, spans: &[TokenSpan]) -> u64 {
    let mut lines_by_file: HashMap<usize, Vec<u32>> = HashMap::new();
    for span in spans {
        let covered = &model.files[span.file].model.tokens[span.start_token..span.end_token];
        extend_lines_from_tokens(lines_by_file.entry(span.file).or_default(), covered);
    }
    lines_by_file
        .values_mut()
        .map(|lines| {
            lines.sort_unstable();
            lines.dedup();
            lines.len() as u64
        })
        .sum()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Position {
    file: usize,
    token: usize,
}

struct WindowClasses {
    starts: Vec<Vec<Position>>,
    class_at: HashMap<Position, usize>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum NormalizedToken {
    Identifier,
    Literal,
    IdentifierValue { text_hash: u64 },
    LiteralValue { text_hash: u64 },
    Other { text_hash: u64 },
}

fn normalized(token: &Token) -> NormalizedToken {
    normalized_for(token, TokenNormalization::Structural)
}

pub(super) fn normalized_for(token: &Token, mode: TokenNormalization) -> NormalizedToken {
    match (mode, token.kind) {
        (TokenNormalization::Structural, TokenKind::Identifier)
        | (TokenNormalization::PreserveLiterals, TokenKind::Identifier) => {
            NormalizedToken::Identifier
        }
        (TokenNormalization::Strict, TokenKind::Identifier) => NormalizedToken::IdentifierValue {
            text_hash: token.text_hash,
        },
        (TokenNormalization::Structural, TokenKind::Literal) => NormalizedToken::Literal,
        (TokenNormalization::PreserveLiterals | TokenNormalization::Strict, TokenKind::Literal) => {
            NormalizedToken::LiteralValue {
                text_hash: token.text_hash,
            }
        }
        (_, TokenKind::Other | TokenKind::ImportOrExport) => NormalizedToken::Other {
            text_hash: token.text_hash,
        },
    }
}

impl NormalizedToken {
    pub(super) fn hash_input(self) -> u64 {
        match self {
            NormalizedToken::Identifier => 0,
            NormalizedToken::Literal => 1,
            NormalizedToken::IdentifierValue { text_hash } => text_hash,
            NormalizedToken::LiteralValue { text_hash } => text_hash,
            NormalizedToken::Other { text_hash } => text_hash,
        }
    }
}

struct SearchedRun<'model> {
    file: usize,
    first_token: usize,
    tokens: &'model [Token],
}

fn searched_runs<'model>(
    model: &'model SourceSetModel,
    ignored_files: &[bool],
) -> Vec<SearchedRun<'model>> {
    let mut runs = Vec::new();
    for (file, source_file) in model.files.iter().enumerate() {
        if ignored_files[file] {
            continue;
        }
        let mut first_token = 0;
        for searched in source_file
            .model
            .tokens
            .split(|token| token.kind == TokenKind::ImportOrExport)
        {
            if !searched.is_empty() {
                runs.push(SearchedRun {
                    file,
                    first_token,
                    tokens: searched,
                });
            }
            first_token += searched.len() + 1;
        }
    }
    runs
}

fn distinct_normalized_tokens(tokens: &[Token]) -> usize {
    tokens.iter().map(normalized).collect::<HashSet<_>>().len()
}

struct FirstTokenIndexes(Vec<usize>);

impl FirstTokenIndexes {
    fn new(runs: &[SearchedRun<'_>]) -> FirstTokenIndexes {
        FirstTokenIndexes(
            runs.iter()
                .scan(0, |next, run| {
                    let first = *next;
                    *next += run.tokens.len();
                    Some(first)
                })
                .collect(),
        )
    }

    fn position(&self, runs: &[SearchedRun<'_>], index: usize) -> Position {
        let run = self.0.partition_point(|first| *first <= index) - 1;
        Position {
            file: runs[run].file,
            token: runs[run].first_token + index - self.0[run],
        }
    }
}

fn equal_window_classes(
    model: &SourceSetModel,
    runs: &[SearchedRun<'_>],
    window: usize,
    normalization: TokenNormalization,
) -> WindowClasses {
    let first_token_indexes = FirstTokenIndexes::new(runs);
    let mut windows: Vec<(u64, usize)> = runs
        .par_iter()
        .zip(first_token_indexes.0.par_iter())
        .flat_map_iter(|(run, &first_token_index)| {
            rolling_window_hashes(run.tokens, window, normalization)
                .enumerate()
                .map(move |(token, hash)| (hash, first_token_index + token))
        })
        .collect();
    windows.par_sort_unstable();
    let candidate_chunks: Vec<&[(u64, usize)]> = windows
        .chunk_by(|left, right| left.0 == right.0)
        .filter(|same_hash| same_hash.len() >= 2)
        .collect();
    let grouped: Vec<Vec<Vec<Position>>> = candidate_chunks
        .into_par_iter()
        .map(|same_hash| {
            let normalized_window = |position: Position| {
                model.files[position.file].model.tokens[position.token..position.token + window]
                    .iter()
                    .map(|token| normalized_for(token, normalization))
            };
            let mut equal_text: Vec<Vec<Position>> = Vec::new();
            for position in same_hash
                .iter()
                .map(|&(_, index)| first_token_indexes.position(runs, index))
            {
                match equal_text
                    .iter_mut()
                    .find(|starts| normalized_window(starts[0]).eq(normalized_window(position)))
                {
                    Some(starts) => starts.push(position),
                    None => equal_text.push(vec![position]),
                }
            }
            equal_text.retain(|starts| starts.len() >= 2);
            equal_text
        })
        .collect();
    drop(windows);
    let total_classes: usize = grouped.iter().map(Vec::len).sum();
    let total_positions: usize = grouped
        .iter()
        .flat_map(|equal_text| equal_text.iter())
        .map(Vec::len)
        .sum();
    let mut classes = WindowClasses {
        starts: Vec::with_capacity(total_classes),
        class_at: HashMap::with_capacity(total_positions),
    };
    for equal_text in grouped {
        for starts in equal_text {
            let class = classes.starts.len();
            classes
                .class_at
                .extend(starts.iter().map(|&position| (position, class)));
            classes.starts.push(starts);
        }
    }
    classes
}

fn rolling_window_hashes(
    stream: &[Token],
    window: usize,
    normalization: TokenNormalization,
) -> impl Iterator<Item = u64> + '_ {
    const BASE: u64 = 0x100_0000_01b3;
    let leading_weight = (1..window).fold(1u64, |weight, _| weight.wrapping_mul(BASE));
    let mixed_at =
        move |index: usize| mixed(normalized_for(&stream[index], normalization).hash_input());
    let first = (0..window.min(stream.len())).fold(0u64, |hash, index| {
        hash.wrapping_mul(BASE).wrapping_add(mixed_at(index))
    });
    let count = (stream.len() + 1).saturating_sub(window);
    (0..count).scan(first, move |hash, start| {
        let current = *hash;
        if start + window < stream.len() {
            *hash = hash
                .wrapping_sub(mixed_at(start).wrapping_mul(leading_weight))
                .wrapping_mul(BASE)
                .wrapping_add(mixed_at(start + window));
        }
        Some(current)
    })
}

fn mixed(id: u64) -> u64 {
    let mut value = id.wrapping_add(0x9e37_79b9_7f4a_7c15);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

fn previous_normalized_token(
    model: &SourceSetModel,
    position: Position,
    normalization: TokenNormalization,
) -> Option<NormalizedToken> {
    let previous_index = position.token.checked_sub(1)?;
    let token = &model.files[position.file].model.tokens[previous_index];
    (token.kind != TokenKind::ImportOrExport).then(|| normalized_for(token, normalization))
}

fn next_normalized_token(
    model: &SourceSetModel,
    position: Position,
    offset: usize,
    normalization: TokenNormalization,
) -> Option<NormalizedToken> {
    let token = model.files[position.file]
        .model
        .tokens
        .get(position.token + offset)?;
    (token.kind != TokenKind::ImportOrExport).then(|| normalized_for(token, normalization))
}

fn is_left_maximal(
    model: &SourceSetModel,
    starts: &[Position],
    normalization: TokenNormalization,
) -> bool {
    let Some(first_previous) = previous_normalized_token(model, starts[0], normalization) else {
        return true;
    };
    starts[1..].iter().any(|&position| {
        previous_normalized_token(model, position, normalization) != Some(first_previous)
    })
}

fn has_two_non_overlapping(starts: &[Position], tokens: usize) -> bool {
    let (Some(first), Some(last)) = (starts.first(), starts.last()) else {
        return false;
    };
    first.file != last.file || last.token >= first.token + tokens
}

fn has_self_overlap(starts: &[Position], tokens: usize) -> bool {
    starts
        .windows(2)
        .any(|pair| pair[0].file == pair[1].file && pair[1].token < pair[0].token + tokens)
}

fn previous_class_is_larger(classes: &WindowClasses, starts: &[Position]) -> bool {
    let Some(previous_token) = starts[0].token.checked_sub(1) else {
        return false;
    };
    let previous = Position {
        file: starts[0].file,
        token: previous_token,
    };
    classes
        .class_at
        .get(&previous)
        .is_some_and(|&previous_class| classes.starts[previous_class].len() > starts.len())
}

fn advance_common_next_token(
    model: &SourceSetModel,
    starts: &[Position],
    mut tokens: usize,
    normalization: TokenNormalization,
) -> usize {
    loop {
        let Some(expected) = next_normalized_token(model, starts[0], tokens, normalization) else {
            return tokens;
        };
        let all_match = starts[1..].iter().all(|&position| {
            next_normalized_token(model, position, tokens, normalization) == Some(expected)
        });
        if !all_match {
            return tokens;
        }
        tokens += 1;
    }
}

fn group_by_next_token(
    model: &SourceSetModel,
    starts: &[Position],
    tokens: usize,
    normalization: TokenNormalization,
) -> HashMap<NormalizedToken, Vec<Position>> {
    let mut groups: HashMap<NormalizedToken, Vec<Position>> = HashMap::new();
    for &position in starts {
        if let Some(next_token) = next_normalized_token(model, position, tokens, normalization) {
            groups.entry(next_token).or_default().push(position);
        }
    }
    groups
}

fn normalize_extended_subset(
    model: &SourceSetModel,
    mut subset: Vec<Position>,
    next_tokens: usize,
    normalization: TokenNormalization,
) -> Option<Vec<Position>> {
    if subset.len() < 2 {
        return None;
    }
    if has_self_overlap(&subset, next_tokens) {
        subset = without_overlaps(subset, next_tokens);
    }
    if subset.len() < 2
        || !has_two_non_overlapping(&subset, next_tokens)
        || !is_left_maximal(model, &subset, normalization)
    {
        return None;
    }
    Some(subset)
}

fn extend_right_subsets(
    model: &SourceSetModel,
    initial_tokens: usize,
    initial_starts: Vec<Position>,
    normalization: TokenNormalization,
    output: &mut Vec<(usize, Vec<Position>)>,
) {
    let mut stack = vec![(initial_tokens, initial_starts)];
    while let Some((tokens, starts)) = stack.pop() {
        let extended_tokens = advance_common_next_token(model, &starts, tokens, normalization);
        let next_tokens = extended_tokens + 1;
        for subset in
            group_by_next_token(model, &starts, extended_tokens, normalization).into_values()
        {
            if let Some(valid) =
                normalize_extended_subset(model, subset, next_tokens, normalization)
            {
                stack.push((next_tokens, valid));
            }
        }
        if has_two_non_overlapping(&starts, extended_tokens) {
            let emitted = if has_self_overlap(&starts, extended_tokens) {
                without_overlaps(starts, extended_tokens)
            } else {
                starts
            };
            if emitted.len() >= 2 {
                output.push((extended_tokens, emitted));
            }
        }
    }
}

fn expand_left_to_maximal(
    model: &SourceSetModel,
    mut shifted: Vec<Position>,
    mut tokens: usize,
    normalization: TokenNormalization,
) -> (usize, Vec<Position>) {
    while !is_left_maximal(model, &shifted, normalization) {
        for position in &mut shifted {
            position.token -= 1;
        }
        tokens += 1;
    }
    (tokens, shifted)
}

fn maximal_runs_for_class(
    model: &SourceSetModel,
    classes: &WindowClasses,
    starts: &[Position],
    window: usize,
    normalization: TokenNormalization,
) -> Vec<(usize, Vec<Position>)> {
    let (tokens, candidate) = if is_left_maximal(model, starts, normalization) {
        (window, starts.to_vec())
    } else if previous_class_is_larger(classes, starts) {
        expand_left_to_maximal(model, starts.to_vec(), window, normalization)
    } else {
        return Vec::new();
    };
    let mut local = Vec::new();
    if has_two_non_overlapping(&candidate, tokens) {
        extend_right_subsets(model, tokens, candidate, normalization, &mut local);
    }
    local
}

fn maximal_runs(
    model: &SourceSetModel,
    classes: &WindowClasses,
    window: usize,
    normalization: TokenNormalization,
) -> Vec<(usize, Vec<Position>)> {
    let mut runs: Vec<(usize, Vec<Position>)> = classes
        .starts
        .par_iter()
        .flat_map_iter(|starts| {
            maximal_runs_for_class(model, classes, starts, window, normalization)
        })
        .collect();
    runs.sort_unstable();
    runs.dedup();
    runs
}

fn without_overlaps(starts: Vec<Position>, tokens: usize) -> Vec<Position> {
    let mut kept: Vec<Position> = Vec::with_capacity(starts.len());
    for start in starts {
        let overlaps_previous = kept
            .last()
            .is_some_and(|last| last.file == start.file && start.token < last.token + tokens);
        if !overlaps_previous {
            kept.push(start);
        }
    }
    kept
}

fn fragment(path: &RepoPath, covered: &[Token]) -> Fragment {
    Fragment {
        path: path.clone(),
        start_line: covered.first().map_or(0, |token| token.line),
        end_line: covered.last().map_or(0, |token| token.line),
    }
}
