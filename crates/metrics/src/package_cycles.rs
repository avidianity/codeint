use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use codeint_model::{ImportResolution, Metric, Package, RepoPath, SourceSetModel, StableHasher};

use crate::FindingId;
use crate::finding_id::{FindingContext, FindingIds};
use crate::import_cycles::strongly_connected_components;

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PackageCycleEdge {
    pub from_package: String,
    pub to_package: String,
    pub from_file: RepoPath,
    pub to_file: RepoPath,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageCycle {
    id: FindingId,
    context: FindingContext,
    packages: Vec<String>,
    edges: Vec<PackageCycleEdge>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageCycles {
    packages: usize,
    cycles: Vec<PackageCycle>,
}

impl PackageCycle {
    pub fn id(&self) -> FindingId {
        self.id
    }

    pub fn context(&self) -> FindingContext {
        self.context
    }

    pub fn packages(&self) -> &[String] {
        &self.packages
    }

    pub fn edges(&self) -> &[PackageCycleEdge] {
        &self.edges
    }
}

impl PackageCycles {
    pub fn measure(model: &SourceSetModel) -> Option<PackageCycles> {
        if !model.workspace.has_members() {
            return None;
        }
        let active_packages = collect_active_packages(model);
        if active_packages.len() < 2 {
            return None;
        }
        let package_names: Vec<String> = active_packages.iter().map(ToString::to_string).collect();
        let package_index: HashMap<Package<'_>, usize> = active_packages
            .iter()
            .copied()
            .enumerate()
            .map(|(index, package)| (package, index))
            .collect();
        let (adjacency, edge_samples) =
            build_package_graph(model, package_index, active_packages.len());
        let mut raw_cycles: Vec<(Vec<String>, Vec<PackageCycleEdge>)> =
            strongly_connected_components(&adjacency)
                .into_iter()
                .filter(|component| component.len() >= 2)
                .map(|component| build_cycle_entry(component, &package_names, &edge_samples))
                .collect();
        raw_cycles.sort_by(|left, right| {
            right
                .0
                .len()
                .cmp(&left.0.len())
                .then_with(|| left.0.cmp(&right.0))
        });
        let mut ids = FindingIds::new(Metric::PackageCycles);
        let cycles = raw_cycles
            .into_iter()
            .map(|(packages, edges)| {
                let hashes_input = packages.iter().map(String::as_str).map(hash_package_name);
                let (id, hashes) = ids.next_with_content_hash([], hashes_input);
                PackageCycle {
                    id,
                    context: FindingContext::from_hashes(hashes),
                    packages,
                    edges,
                }
            })
            .collect();
        Some(PackageCycles {
            packages: active_packages.len(),
            cycles,
        })
    }

    pub fn cycles(&self) -> &[PackageCycle] {
        &self.cycles
    }

    pub fn packages(&self) -> usize {
        self.packages
    }

    pub fn packages_in_package_cycles(&self) -> usize {
        self.cycles.iter().map(|cycle| cycle.packages.len()).sum()
    }

    pub fn ratio(&self) -> f64 {
        match self.packages {
            0 => 0.0,
            total => self.packages_in_package_cycles() as f64 / total as f64,
        }
    }
}

fn collect_active_packages(model: &SourceSetModel) -> Vec<Package<'_>> {
    let unique: BTreeSet<Package<'_>> = model
        .files
        .iter()
        .map(|file| model.package_of_file(&file.path))
        .collect();
    unique.into_iter().collect()
}

type EdgeSamples = BTreeMap<(usize, usize), (RepoPath, RepoPath)>;

struct PackageGraphBuilder<'model> {
    model: &'model SourceSetModel,
    file_set: HashSet<&'model RepoPath>,
    package_index: HashMap<Package<'model>, usize>,
    adjacency: Vec<Vec<usize>>,
    edge_samples: EdgeSamples,
}

impl<'model> PackageGraphBuilder<'model> {
    fn new(
        model: &'model SourceSetModel,
        package_index: HashMap<Package<'model>, usize>,
        package_count: usize,
    ) -> PackageGraphBuilder<'model> {
        let file_set = model.files.iter().map(|file| &file.path).collect();
        PackageGraphBuilder {
            model,
            file_set,
            package_index,
            adjacency: vec![Vec::new(); package_count],
            edge_samples: BTreeMap::new(),
        }
    }

    fn build(mut self) -> (Vec<Vec<usize>>, EdgeSamples) {
        for runtime_import in &self.model.runtime_imports {
            let ImportResolution::Resolved(targets) = &runtime_import.resolution else {
                continue;
            };
            if !self.file_set.contains(&runtime_import.importer) {
                continue;
            }
            let Some(&from_idx) = self
                .package_index
                .get(&self.model.package_of_file(&runtime_import.importer))
            else {
                continue;
            };
            self.record_targets(&runtime_import.importer, from_idx, targets);
        }
        for neighbors in &mut self.adjacency {
            neighbors.sort_unstable();
            neighbors.dedup();
        }
        (self.adjacency, self.edge_samples)
    }

    fn record_targets(&mut self, importer: &RepoPath, from_idx: usize, targets: &[RepoPath]) {
        for target in targets {
            if !self.file_set.contains(target) {
                continue;
            }
            let Some(&to_idx) = self.package_index.get(&self.model.package_of_file(target)) else {
                continue;
            };
            if from_idx == to_idx {
                continue;
            }
            self.adjacency[from_idx].push(to_idx);
            self.edge_samples
                .entry((from_idx, to_idx))
                .and_modify(|current| {
                    if (importer, target) < (&current.0, &current.1) {
                        *current = (importer.clone(), target.clone());
                    }
                })
                .or_insert_with(|| (importer.clone(), target.clone()));
        }
    }
}

fn build_package_graph(
    model: &SourceSetModel,
    package_index: HashMap<Package<'_>, usize>,
    package_count: usize,
) -> (Vec<Vec<usize>>, EdgeSamples) {
    PackageGraphBuilder::new(model, package_index, package_count).build()
}

fn build_cycle_entry(
    component: Vec<usize>,
    package_names: &[String],
    edge_samples: &EdgeSamples,
) -> (Vec<String>, Vec<PackageCycleEdge>) {
    let members: HashSet<usize> = component.iter().copied().collect();
    let mut packages: Vec<String> = component
        .into_iter()
        .map(|index| package_names[index].clone())
        .collect();
    packages.sort();
    let mut edges: Vec<PackageCycleEdge> = edge_samples
        .iter()
        .filter(|&(&(from_idx, to_idx), _)| {
            members.contains(&from_idx) && members.contains(&to_idx)
        })
        .map(
            |(&(from_idx, to_idx), (from_file, to_file))| PackageCycleEdge {
                from_package: package_names[from_idx].clone(),
                to_package: package_names[to_idx].clone(),
                from_file: from_file.clone(),
                to_file: to_file.clone(),
            },
        )
        .collect();
    edges.sort();
    (packages, edges)
}

fn hash_package_name(name: &str) -> u64 {
    StableHasher::new()
        .write_u64(name.len() as u64)
        .write_bytes(name.as_bytes())
        .finish()
}
