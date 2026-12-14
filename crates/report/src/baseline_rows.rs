use std::collections::{BTreeSet, HashSet};

use codeint_config::FindingAnchor;
use codeint_model::InlineSuppression;

use crate::baseline::{BaselineWeight, Identified};
use crate::dependencies::{
    CatalogOverrideRow, ImportedDependencyRow, UnlistedBinaryRow, UnusedDependencyRow,
    UnusedOptionalDependencyRow,
};
use crate::findings::{
    BoundaryFindingRow, ClientServerBoundaryFindingRow, CloneFamilyFinding, CloneGroupFinding,
    CloneLocation, CognitiveComplexityFinding, CrapFindingRow, ErodedFunctionFinding,
    ExportHygieneRow, ExternalMetricFinding, FlaggedLineRow, HazardLineRow, ImportCycleFinding,
    MutationGapFindingRow, OrphanFileRow, OversizedFileRow, OversizedFunctionRow,
    PackageCycleFinding, PolicyFindingRow, TestGapFindingRow, UnresolvedImportFindingRow,
    UnusedExportRow, UnusedMemberRow,
};
use crate::suppressions::{Suppressible, matches_path_and_line};

fn unique_lines<'a>(lines: impl Iterator<Item = (&'a str, u32)>) -> f64 {
    lines.collect::<BTreeSet<_>>().len() as f64
}

fn location_lines(location: &CloneLocation) -> impl Iterator<Item = (&str, u32)> {
    (location.start_line..=location.end_line).map(move |line| (location.path.as_str(), line))
}

impl BaselineWeight for ErodedFunctionFinding {
    fn weight(rows: &[&Self]) -> f64 {
        rows.iter().map(|row| row.function_mass.0).sum()
    }
}

macro_rules! impl_u32_baseline_weight {
    ($ty:ty, $field:ident) => {
        impl BaselineWeight for $ty {
            fn weight(rows: &[&Self]) -> f64 {
                rows.iter().map(|row| f64::from(row.$field)).sum()
            }
        }
    };
}

impl_u32_baseline_weight!(CognitiveComplexityFinding, cognitive_complexity);

impl BaselineWeight for TestGapFindingRow {
    fn weight(rows: &[&Self]) -> f64 {
        rows.iter()
            .map(|row| row.function_mass.0 * row.untested_share.0)
            .sum()
    }
}

impl BaselineWeight for CrapFindingRow {
    fn weight(rows: &[&Self]) -> f64 {
        rows.iter().map(|row| row.function_mass.0).sum()
    }
}

impl BaselineWeight for CloneGroupFinding {
    fn weight(rows: &[&Self]) -> f64 {
        unique_lines(
            rows.iter()
                .flat_map(|row| row.locations.iter().flat_map(location_lines)),
        )
    }
}

impl BaselineWeight for FlaggedLineRow {
    fn weight(rows: &[&Self]) -> f64 {
        unique_lines(rows.iter().map(|row| (row.path.as_str(), row.line)))
    }
}

impl BaselineWeight for HazardLineRow {
    fn weight(rows: &[&Self]) -> f64 {
        unique_lines(rows.iter().map(|row| (row.path.as_str(), row.line)))
    }
}

fn unique_count<T: Ord>(items: impl Iterator<Item = T>) -> f64 {
    items.collect::<BTreeSet<_>>().len() as f64
}

impl BaselineWeight for ImportCycleFinding {
    fn weight(rows: &[&Self]) -> f64 {
        unique_count(rows.iter().flat_map(|row| row.modules.iter()))
    }
}

impl BaselineWeight for PackageCycleFinding {
    fn weight(rows: &[&Self]) -> f64 {
        unique_count(rows.iter().flat_map(|row| row.packages.iter()))
    }
}

impl BaselineWeight for ClientServerBoundaryFindingRow {
    fn weight(rows: &[&Self]) -> f64 {
        unique_count(rows.iter().map(|row| row.path.as_str()))
    }
}

macro_rules! impl_default_baseline_weight {
    ($($ty:ty),+ $(,)?) => {
        $(impl BaselineWeight for $ty {})+
    };
}

impl_default_baseline_weight!(
    BoundaryFindingRow,
    OrphanFileRow,
    UnresolvedImportFindingRow,
    PolicyFindingRow,
    UnusedExportRow,
    UnusedMemberRow,
    ExportHygieneRow,
    ExternalMetricFinding,
    UnusedDependencyRow,
    UnusedOptionalDependencyRow,
    ImportedDependencyRow,
    CatalogOverrideRow,
    UnlistedBinaryRow,
);

impl_u32_baseline_weight!(OversizedFileRow, excess_lines);
impl_u32_baseline_weight!(OversizedFunctionRow, excess_lines);
impl_u32_baseline_weight!(MutationGapFindingRow, surviving_mutants);

macro_rules! impl_identified {
    ($($ty:ty),+ $(,)?) => {
        $(
            impl Identified for $ty {
                fn id(&self) -> &str {
                    &self.id
                }

                fn anchor(&self) -> FindingAnchor {
                    self.anchor
                        .clone()
                        .unwrap_or_else(|| FindingAnchor::id_only(&self.id))
                }

                fn set_anchor(&mut self, anchor: FindingAnchor) {
                    self.anchor = Some(anchor);
                }
            }
        )+
    };
}

impl_identified!(
    ErodedFunctionFinding,
    CognitiveComplexityFinding,
    CloneGroupFinding,
    CloneFamilyFinding,
    FlaggedLineRow,
    ImportCycleFinding,
    PackageCycleFinding,
    ExternalMetricFinding,
    BoundaryFindingRow,
    UnusedDependencyRow,
    UnusedOptionalDependencyRow,
    ImportedDependencyRow,
    CatalogOverrideRow,
    UnlistedBinaryRow,
    OrphanFileRow,
    UnresolvedImportFindingRow,
    UnusedExportRow,
    UnusedMemberRow,
    ExportHygieneRow,
    OversizedFileRow,
    OversizedFunctionRow,
    ClientServerBoundaryFindingRow,
    HazardLineRow,
    TestGapFindingRow,
    MutationGapFindingRow,
    CrapFindingRow,
    PolicyFindingRow,
);

macro_rules! impl_suppressible {
    ($($ty:ty => ($path_field:ident, $line_expr:expr, $rule_expr:expr)),+ $(,)?) => {
        $(
            impl Suppressible for $ty {
                fn suppression_paths(&self) -> Vec<&str> {
                    vec![self.$path_field.as_str()]
                }

                fn matches_suppression(
                    &self,
                    metric: &str,
                    path: &str,
                    suppression: &InlineSuppression,
                ) -> bool {
                    let line: fn(&Self) -> Option<u32> = $line_expr;
                    let rule: fn(&Self) -> Option<&str> = $rule_expr;
                    matches_path_and_line(
                        &self.$path_field,
                        line(self),
                        metric,
                        rule(self),
                        path,
                        suppression,
                    )
                }
            }
        )+
    };
}

impl_suppressible!(
    ErodedFunctionFinding => (path, |row| Some(row.line), |_| None),
    CognitiveComplexityFinding => (path, |row| Some(row.line), |_| None),
    OversizedFunctionRow => (path, |row| Some(row.line), |_| None),
    TestGapFindingRow => (path, |row| Some(row.line), |_| None),
    MutationGapFindingRow => (path, |row| Some(row.line), |_| None),
    CrapFindingRow => (path, |row| Some(row.line), |_| None),
    ExternalMetricFinding => (path, |row| Some(row.line), |_| None),
    FlaggedLineRow => (path, |row| Some(row.line), |row| Some(row.rule.as_str())),
    HazardLineRow => (path, |row| Some(row.line), |row| Some(row.rule.as_str())),
    OversizedFileRow => (path, |_| None, |_| None),
    OrphanFileRow => (path, |_| None, |_| None),
    PolicyFindingRow => (path, |row| row.line, |_| None),
    UnusedExportRow => (path, |row| Some(row.line), |_| None),
    UnusedMemberRow => (path, |row| Some(row.line), |_| None),
    ExportHygieneRow => (path, |row| Some(row.line), |_| None),
    BoundaryFindingRow => (importer, |_| None, |_| None),
    ClientServerBoundaryFindingRow => (path, |_| None, |row| Some(row.kind.as_str())),
    UnresolvedImportFindingRow => (importer, |_| None, |_| None),
    UnusedDependencyRow => (manifest, |_| None, |_| None),
    UnusedOptionalDependencyRow => (manifest, |_| None, |_| None),
    CatalogOverrideRow => (manifest, |_| None, |_| None),
    UnlistedBinaryRow => (manifest, |_| None, |_| None),
);

impl Suppressible for CloneGroupFinding {
    fn suppression_paths(&self) -> Vec<&str> {
        let mut seen = HashSet::new();
        self.locations
            .iter()
            .filter_map(|loc| seen.insert(loc.path.as_str()).then_some(loc.path.as_str()))
            .collect()
    }

    fn matches_suppression(
        &self,
        metric: &str,
        path: &str,
        suppression: &InlineSuppression,
    ) -> bool {
        self.locations.iter().any(|loc| {
            matches_path_and_line(
                &loc.path,
                Some(loc.start_line),
                metric,
                None,
                path,
                suppression,
            )
        })
    }
}

macro_rules! impl_multi_path_suppressible {
    ($ty:ty, |$self:ident| $paths:expr) => {
        impl Suppressible for $ty {
            fn suppression_paths(&$self) -> Vec<&str> {
                let mut seen = HashSet::new();
                $paths.filter(|path| seen.insert(*path)).collect()
            }

            fn matches_suppression(
                &$self,
                metric: &str,
                path: &str,
                suppression: &InlineSuppression,
            ) -> bool {
                $paths.any(|file| matches_path_and_line(file, None, metric, None, path, suppression))
            }
        }
    };
}

impl_multi_path_suppressible!(ImportCycleFinding, |self| {
    self.modules.iter().map(String::as_str)
});

impl_multi_path_suppressible!(PackageCycleFinding, |self| {
    self.edges
        .iter()
        .flat_map(|edge| [edge.from_file.as_str(), edge.to_file.as_str()])
});

impl_multi_path_suppressible!(ImportedDependencyRow, |self| {
    self.importers.iter().map(String::as_str)
});
