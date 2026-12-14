use std::collections::BTreeMap;

use codeint_model::language::Function;
use codeint_model::{Metric, Package, RepoPath, SourceFile, SourceSet, SourceSetModel};

use crate::FindingId;
use crate::erosion::function_mass;
use crate::finding_id::{FindingContext, FindingIds, function_finding_identity, group_by_package};
use crate::test_gap::has_covered_production_files;
use crate::thresholds::{DEFAULT_MAX_CRAP, NoThresholdOverrides, ThresholdPolicy};

#[cfg(test)]
mod tests;

pub const CRAP_METRIC_KEY: &str = Metric::Crap.key();

#[derive(Clone, Debug, PartialEq)]
pub struct CrapFinding {
    pub crap: f64,
    pub max_crap: f64,
    pub cyclomatic_complexity: u32,
    pub coverage: f64,
    pub function_mass: f64,
    pub line: u32,
    pub end_line: u32,
    pub name: Option<String>,
    pub path: RepoPath,
    pub id: FindingId,
    pub context: FindingContext,
}

pub fn crap_score(cyclomatic_complexity: u32, coverage: f64) -> f64 {
    let cc = f64::from(cyclomatic_complexity);
    let untested = (1.0 - coverage.clamp(0.0, 1.0)).powi(3);
    cc * cc * untested + cc
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CrapMasses {
    pub files: usize,
    pub measured_functions: usize,
    pub total: f64,
    pub over_limit: f64,
}

impl CrapMasses {
    pub fn ratio(&self) -> f64 {
        if self.total > 0.0 {
            self.over_limit / self.total
        } else {
            0.0
        }
    }

    fn merge(&mut self, delta: CrapMasses) {
        self.files += delta.files;
        self.measured_functions += delta.measured_functions;
        self.total += delta.total;
        self.over_limit += delta.over_limit;
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Crap {
    max_crap: f64,
    findings: Vec<CrapFinding>,
    masses_by_file: BTreeMap<RepoPath, CrapMasses>,
    masses: CrapMasses,
}

impl Crap {
    pub fn measure(model: &SourceSetModel) -> Option<Crap> {
        Crap::measure_with_thresholds(model, DEFAULT_MAX_CRAP, &NoThresholdOverrides)
    }

    pub fn measure_with_thresholds(
        model: &SourceSetModel,
        default_max_crap: f64,
        thresholds: &dyn ThresholdPolicy,
    ) -> Option<Crap> {
        if !has_covered_production_files(model) {
            return None;
        }
        let mut ids = FindingIds::new(Metric::Crap);
        let mut findings = Vec::new();
        let mut masses = CrapMasses::default();
        let mut masses_by_file = BTreeMap::new();
        for file in model
            .files
            .iter()
            .filter(|file| file.model.source_set == SourceSet::Production)
        {
            let per_file = measure_file(
                model,
                file,
                default_max_crap,
                thresholds,
                &mut ids,
                &mut findings,
            );
            masses.merge(per_file);
            masses_by_file.insert(file.path.clone(), per_file);
        }
        findings.sort_by(|a, b| {
            b.crap
                .total_cmp(&a.crap)
                .then_with(|| b.function_mass.total_cmp(&a.function_mass))
                .then_with(|| a.path.cmp(&b.path))
                .then_with(|| a.line.cmp(&b.line))
                .then_with(|| a.name.cmp(&b.name))
        });
        Some(Crap {
            max_crap: default_max_crap,
            findings,
            masses_by_file,
            masses,
        })
    }

    pub fn by_package<'model>(
        &self,
        model: &'model SourceSetModel,
    ) -> BTreeMap<Package<'model>, CrapMasses> {
        group_by_package(model, &self.masses_by_file, CrapMasses::merge)
    }

    pub fn max_crap(&self) -> f64 {
        self.max_crap
    }

    pub fn totals(&self) -> CrapMasses {
        self.masses
    }

    pub fn findings(&self) -> &[CrapFinding] {
        &self.findings
    }
}

impl Crap {
    pub fn ratio(&self) -> f64 {
        self.totals().ratio()
    }

    pub fn measured_functions(&self) -> usize {
        self.totals().measured_functions
    }

    pub fn crap_function_mass(&self) -> f64 {
        self.totals().over_limit
    }

    pub fn total_mass(&self) -> f64 {
        self.totals().total
    }
}

fn measure_file(
    model: &SourceSetModel,
    file: &SourceFile,
    default_max_crap: f64,
    thresholds: &dyn ThresholdPolicy,
    ids: &mut FindingIds,
    findings: &mut Vec<CrapFinding>,
) -> CrapMasses {
    let mut totals = CrapMasses {
        files: 1,
        ..CrapMasses::default()
    };
    for (function_index, function) in file.model.functions.iter().enumerate() {
        let Some(coverage) = function_coverage_ratio(function) else {
            continue;
        };
        let cyclomatic_complexity = function.decision_points.saturating_add(1);
        let mass = function_mass(function);
        let crap = crap_score(cyclomatic_complexity, coverage);
        totals.total += mass;
        totals.measured_functions += 1;
        let limit = thresholds
            .max_crap(&file.path, function.name.as_deref())
            .unwrap_or(default_max_crap);
        if crap > limit {
            totals.over_limit += mass;
            let (id, context) = function_finding_identity(
                ids,
                &file.path,
                &file.model.functions,
                function_index,
                &file.model.tokens,
                model.function_token_span(&file.path, function_index),
            );
            findings.push(CrapFinding {
                crap,
                max_crap: limit,
                cyclomatic_complexity,
                coverage,
                function_mass: mass,
                line: function.line,
                end_line: function.end_line,
                name: function.name.clone(),
                path: file.path.clone(),
                id,
                context,
            });
        }
    }
    totals
}

fn function_coverage_ratio(function: &Function) -> Option<f64> {
    match function.coverage {
        Some(coverage) if coverage.listed_lines == 0 => None,
        Some(coverage) => {
            let executed = coverage.executed_lines.min(coverage.listed_lines);
            Some(f64::from(executed) / f64::from(coverage.listed_lines))
        }
        None => Some(0.0),
    }
}
