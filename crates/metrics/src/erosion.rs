use std::collections::BTreeMap;
use std::num::NonZeroU32;

use codeint_model::{Metric, Package, RepoPath, SourceSetModel};

use crate::FindingId;
use crate::finding_id::{FindingContext, FindingIds, function_finding_identity, group_by_package};
use crate::thresholds::{DEFAULT_MAX_CYCLOMATIC_COMPLEXITY, NoThresholdOverrides, ThresholdPolicy};

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq)]
pub struct ErodedFunction {
    pub id: FindingId,
    pub context: FindingContext,
    pub path: RepoPath,
    pub line: u32,
    pub end_line: u32,
    pub name: Option<String>,
    pub cyclomatic_complexity: u32,
    pub cognitive_complexity: u32,
    pub source_lines: u32,
    pub function_mass: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FunctionMasses {
    pub eroded: f64,
    pub total: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Erosion {
    masses: FunctionMasses,
    masses_by_file: BTreeMap<RepoPath, FunctionMasses>,
    eroded_functions: Vec<ErodedFunction>,
}

impl FunctionMasses {
    fn add(&mut self, other: FunctionMasses) {
        self.eroded += other.eroded;
        self.total += other.total;
    }

    pub fn ratio(&self) -> f64 {
        if self.total > 0.0 {
            self.eroded / self.total
        } else {
            0.0
        }
    }
}

pub(crate) fn function_mass(function: &codeint_model::language::Function) -> f64 {
    let cyclomatic_complexity = function.decision_points.saturating_add(1);
    f64::from(cyclomatic_complexity) * f64::from(function.source_lines).sqrt()
}

impl Erosion {
    pub fn measure(model: &SourceSetModel) -> Erosion {
        Erosion::measure_with_thresholds(model, &NoThresholdOverrides)
    }

    pub fn measure_with_thresholds(
        model: &SourceSetModel,
        thresholds: &dyn ThresholdPolicy,
    ) -> Erosion {
        let mut masses = FunctionMasses::default();
        let mut masses_by_file: BTreeMap<RepoPath, FunctionMasses> = BTreeMap::new();
        let mut eroded_functions = Vec::new();
        let mut ids = FindingIds::new(Metric::Erosion);
        for file in &model.files {
            let mut file_masses = FunctionMasses::default();
            for (function_index, function) in file.model.functions.iter().enumerate() {
                let cyclomatic_complexity = function.decision_points.saturating_add(1);
                let function_mass = function_mass(function);
                file_masses.total += function_mass;
                let limit = thresholds
                    .max_cyclomatic_complexity(&file.path, function.name.as_deref())
                    .map_or(DEFAULT_MAX_CYCLOMATIC_COMPLEXITY, NonZeroU32::get);
                if cyclomatic_complexity > limit {
                    file_masses.eroded += function_mass;
                    let (id, context) = function_finding_identity(
                        &mut ids,
                        &file.path,
                        &file.model.functions,
                        function_index,
                        &file.model.tokens,
                        model.function_token_span(&file.path, function_index),
                    );
                    eroded_functions.push(ErodedFunction {
                        id,
                        context,
                        path: file.path.clone(),
                        line: function.line,
                        end_line: function.end_line,
                        name: function.name.clone(),
                        cyclomatic_complexity,
                        cognitive_complexity: function.cognitive_complexity,
                        source_lines: function.source_lines,
                        function_mass,
                    });
                }
            }
            masses.add(file_masses);
            masses_by_file
                .entry(file.path.clone())
                .or_default()
                .add(file_masses);
        }
        eroded_functions.sort_by(|left, right| {
            right
                .function_mass
                .total_cmp(&left.function_mass)
                .then_with(|| left.path.cmp(&right.path))
                .then_with(|| left.line.cmp(&right.line))
        });
        Erosion {
            masses,
            masses_by_file,
            eroded_functions,
        }
    }

    pub fn ratio(&self) -> f64 {
        self.masses.ratio()
    }

    pub fn eroded_function_mass(&self) -> f64 {
        self.masses.eroded
    }

    pub fn total_function_mass(&self) -> f64 {
        self.masses.total
    }

    pub fn eroded_functions(&self) -> &[ErodedFunction] {
        &self.eroded_functions
    }

    pub fn by_package<'model>(
        &self,
        model: &'model SourceSetModel,
    ) -> BTreeMap<Package<'model>, FunctionMasses> {
        group_by_package(model, &self.masses_by_file, FunctionMasses::add)
    }

    pub fn masses_by_file(&self) -> &BTreeMap<RepoPath, FunctionMasses> {
        &self.masses_by_file
    }
}
