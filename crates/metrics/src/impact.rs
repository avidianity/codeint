use std::collections::{BTreeSet, HashMap, VecDeque};

use codeint_model::{CodeModel, ImportResolution, RepoPath, SourceSet};

#[derive(Debug, thiserror::Error)]
pub enum ImpactError {
    #[error("{path} is not in the measured Code model")]
    TargetNotInCodeModel { path: RepoPath },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImpactTarget {
    pub path: RepoPath,
    pub source_set: SourceSet,
    pub package: Option<String>,
    pub fan_in: usize,
    pub fan_out: usize,
    pub transitive_import_weight: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImpactDependent {
    pub path: RepoPath,
    pub distance: usize,
    pub source_set: SourceSet,
    pub package: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImpactSummary {
    pub direct_dependents: usize,
    pub transitive_dependents: usize,
    pub total_dependents: usize,
    pub fan_in: usize,
    pub fan_out: usize,
    pub transitive_import_weight: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImpactAnalysis {
    pub targets: Vec<ImpactTarget>,
    pub depth_limit: Option<usize>,
    pub summary: ImpactSummary,
    pub dependents: Vec<ImpactDependent>,
    pub affected_packages: Vec<String>,
}

struct GraphNode<'a> {
    path: &'a RepoPath,
    source_set: SourceSet,
    package: Option<String>,
}

impl ImpactAnalysis {
    pub fn compute(
        model: &CodeModel,
        targets: &[RepoPath],
        max_depth: Option<usize>,
    ) -> Result<ImpactAnalysis, ImpactError> {
        compute_impact(model, None, targets, &[], max_depth)
    }

    pub fn compute_with_base(
        model: &CodeModel,
        base_model: &CodeModel,
        targets: &[RepoPath],
        deleted_targets: &[RepoPath],
        max_depth: Option<usize>,
    ) -> Result<ImpactAnalysis, ImpactError> {
        let base = (!deleted_targets.is_empty()).then_some(base_model);
        compute_impact(model, base, targets, deleted_targets, max_depth)
    }

    pub fn scoped_to_package(mut self, package: &str) -> ImpactAnalysis {
        self.dependents
            .retain(|dep| dep.package.as_deref() == Some(package));
        let direct_dependents = self
            .dependents
            .iter()
            .filter(|dep| dep.distance == 1)
            .count();
        let total_dependents = self.dependents.len();
        let transitive_dependents = total_dependents - direct_dependents;
        self.summary.direct_dependents = direct_dependents;
        self.summary.transitive_dependents = transitive_dependents;
        self.summary.total_dependents = total_dependents;
        self.summary.fan_in = direct_dependents;
        self.summary.transitive_import_weight = total_dependents;
        self.affected_packages = collect_affected_packages(&self.dependents);
        self
    }
}

fn compute_impact(
    model: &CodeModel,
    base_model: Option<&CodeModel>,
    targets: &[RepoPath],
    deleted_targets: &[RepoPath],
    max_depth: Option<usize>,
) -> Result<ImpactAnalysis, ImpactError> {
    let has_workspace_members = model.workspace.has_members()
        || base_model.is_some_and(|base| base.workspace.has_members());
    let mut nodes = collect_model_nodes(model, has_workspace_members);
    let mut index_of = index_nodes(&nodes);
    let deleted_indices = match base_model {
        Some(base) => append_deleted_nodes(
            base,
            deleted_targets,
            has_workspace_members,
            &mut nodes,
            &mut index_of,
        )?,
        None => BTreeSet::new(),
    };
    let mut unique_target_indices = resolve_target_indices(targets, &index_of)?;
    unique_target_indices.extend(deleted_indices.iter().copied());
    let mut forward = vec![BTreeSet::new(); nodes.len()];
    let mut reverse = vec![BTreeSet::new(); nodes.len()];
    insert_resolved_edges(model, &index_of, &mut forward, &mut reverse, |_, _| true);
    if let Some(base) = base_model {
        insert_resolved_edges(base, &index_of, &mut forward, &mut reverse, |from, to| {
            deleted_indices.contains(&from) || deleted_indices.contains(&to)
        });
    }
    Ok(finalize_analysis(
        &nodes,
        &unique_target_indices,
        &forward,
        &reverse,
        max_depth,
        has_workspace_members,
    ))
}

fn append_deleted_nodes<'a>(
    base_model: &'a CodeModel,
    deleted_targets: &[RepoPath],
    has_workspace_members: bool,
    nodes: &mut Vec<GraphNode<'a>>,
    index_of: &mut HashMap<&'a RepoPath, usize>,
) -> Result<BTreeSet<usize>, ImpactError> {
    let base_files: HashMap<&RepoPath, usize> = base_model
        .files
        .iter()
        .enumerate()
        .map(|(index, file)| (&file.path, index))
        .collect();
    let mut deleted_indices = BTreeSet::new();
    for deleted in deleted_targets {
        let Some(&base_index) = base_files.get(deleted) else {
            return Err(ImpactError::TargetNotInCodeModel {
                path: deleted.clone(),
            });
        };
        let base_file = &base_model.files[base_index];
        let node_index = if let Some(&existing) = index_of.get(&base_file.path) {
            existing
        } else {
            let next_index = nodes.len();
            nodes.push(GraphNode {
                path: &base_file.path,
                source_set: base_file.model.source_set,
                package: package_name_for(base_model, &base_file.path, has_workspace_members),
            });
            index_of.insert(&base_file.path, next_index);
            next_index
        };
        deleted_indices.insert(node_index);
    }
    Ok(deleted_indices)
}

fn collect_model_nodes(model: &CodeModel, has_workspace_members: bool) -> Vec<GraphNode<'_>> {
    model
        .files
        .iter()
        .map(|file| GraphNode {
            path: &file.path,
            source_set: file.model.source_set,
            package: package_name_for(model, &file.path, has_workspace_members),
        })
        .collect()
}

fn index_nodes<'a>(nodes: &[GraphNode<'a>]) -> HashMap<&'a RepoPath, usize> {
    nodes
        .iter()
        .enumerate()
        .map(|(index, node)| (node.path, index))
        .collect()
}

fn finalize_analysis(
    nodes: &[GraphNode<'_>],
    unique_target_indices: &BTreeSet<usize>,
    forward: &[BTreeSet<usize>],
    reverse: &[BTreeSet<usize>],
    max_depth: Option<usize>,
    has_workspace_members: bool,
) -> ImpactAnalysis {
    let target_rows = build_target_rows(nodes, unique_target_indices, forward, reverse, max_depth);
    let distances = multi_source_reverse_bfs(reverse, unique_target_indices, max_depth);
    let dependents = collect_dependents(nodes, distances);
    let direct_dependents = dependents.iter().filter(|dep| dep.distance == 1).count();
    let total_dependents = dependents.len();
    let transitive_dependents = total_dependents - direct_dependents;
    let fan_out = unique_target_indices
        .iter()
        .flat_map(|&index| forward[index].iter().copied())
        .filter(|target_import| !unique_target_indices.contains(target_import))
        .collect::<BTreeSet<usize>>()
        .len();
    let affected_packages = if has_workspace_members {
        collect_affected_packages(&dependents)
    } else {
        Vec::new()
    };

    ImpactAnalysis {
        targets: target_rows,
        depth_limit: max_depth,
        summary: ImpactSummary {
            direct_dependents,
            transitive_dependents,
            total_dependents,
            fan_in: direct_dependents,
            fan_out,
            transitive_import_weight: total_dependents,
        },
        dependents,
        affected_packages,
    }
}

fn resolve_target_indices(
    targets: &[RepoPath],
    index_of: &HashMap<&RepoPath, usize>,
) -> Result<BTreeSet<usize>, ImpactError> {
    let mut unique_target_indices = BTreeSet::new();
    for target in targets {
        let Some(&index) = index_of.get(target) else {
            return Err(ImpactError::TargetNotInCodeModel {
                path: target.clone(),
            });
        };
        unique_target_indices.insert(index);
    }
    Ok(unique_target_indices)
}

fn insert_resolved_edges(
    model: &CodeModel,
    index_of: &HashMap<&RepoPath, usize>,
    forward: &mut [BTreeSet<usize>],
    reverse: &mut [BTreeSet<usize>],
    mut include_edge: impl FnMut(usize, usize) -> bool,
) {
    for runtime_import in &model.runtime_imports {
        let ImportResolution::Resolved(targets) = &runtime_import.resolution else {
            continue;
        };
        let Some(&from) = index_of.get(&runtime_import.importer) else {
            continue;
        };
        for target in targets {
            if let Some(&to) = index_of.get(target)
                && from != to
                && include_edge(from, to)
            {
                forward[from].insert(to);
                reverse[to].insert(from);
            }
        }
    }
}

fn package_name_for(
    model: &CodeModel,
    path: &RepoPath,
    has_workspace_members: bool,
) -> Option<String> {
    has_workspace_members.then(|| model.package_of_file(path).to_string())
}

fn build_target_rows(
    nodes: &[GraphNode<'_>],
    unique_target_indices: &BTreeSet<usize>,
    forward: &[BTreeSet<usize>],
    reverse: &[BTreeSet<usize>],
    max_depth: Option<usize>,
) -> Vec<ImpactTarget> {
    let mut target_rows: Vec<ImpactTarget> = unique_target_indices
        .iter()
        .map(|&index| {
            let node = &nodes[index];
            ImpactTarget {
                path: node.path.clone(),
                source_set: node.source_set,
                package: node.package.clone(),
                fan_in: reverse[index].len(),
                fan_out: forward[index].len(),
                transitive_import_weight: reverse_reachable_count(reverse, index, max_depth),
            }
        })
        .collect();
    target_rows.sort_by(|left, right| left.path.cmp(&right.path));
    target_rows
}

fn collect_dependents(
    nodes: &[GraphNode<'_>],
    distances: Vec<Option<usize>>,
) -> Vec<ImpactDependent> {
    let mut dependents: Vec<ImpactDependent> = distances
        .into_iter()
        .enumerate()
        .filter_map(|(index, distance)| {
            let distance = distance?;
            if distance == 0 {
                return None;
            }
            let node = &nodes[index];
            Some(ImpactDependent {
                path: node.path.clone(),
                distance,
                source_set: node.source_set,
                package: node.package.clone(),
            })
        })
        .collect();
    dependents.sort_by(|left, right| {
        left.distance
            .cmp(&right.distance)
            .then_with(|| left.path.cmp(&right.path))
    });
    dependents
}

fn collect_affected_packages(dependents: &[ImpactDependent]) -> Vec<String> {
    dependents
        .iter()
        .filter_map(|dep| dep.package.clone())
        .collect::<BTreeSet<String>>()
        .into_iter()
        .collect()
}

fn reverse_reachable_count(
    reverse: &[BTreeSet<usize>],
    start: usize,
    max_depth: Option<usize>,
) -> usize {
    let mut visited = vec![false; reverse.len()];
    visited[start] = true;
    let mut queue = VecDeque::new();
    queue.push_back((start, 0_usize));
    let mut count = 0;
    while let Some((node, depth)) = queue.pop_front() {
        if max_depth.is_some_and(|limit| depth >= limit) {
            continue;
        }
        for &neighbor in &reverse[node] {
            if !visited[neighbor] {
                visited[neighbor] = true;
                count += 1;
                queue.push_back((neighbor, depth + 1));
            }
        }
    }
    count
}

fn multi_source_reverse_bfs(
    reverse: &[BTreeSet<usize>],
    starts: &BTreeSet<usize>,
    max_depth: Option<usize>,
) -> Vec<Option<usize>> {
    let mut distances = vec![None; reverse.len()];
    let mut queue = VecDeque::new();
    for &start in starts {
        distances[start] = Some(0);
        queue.push_back(start);
    }
    while let Some(node) = queue.pop_front() {
        let depth = distances[node].unwrap_or(0);
        if max_depth.is_some_and(|limit| depth >= limit) {
            continue;
        }
        for &neighbor in &reverse[node] {
            if distances[neighbor].is_none() {
                distances[neighbor] = Some(depth + 1);
                queue.push_back(neighbor);
            }
        }
    }
    distances
}
