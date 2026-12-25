#![forbid(unsafe_code)]

mod boundaries;
mod client_server_boundaries;
mod cognitive_complexity;
mod coverage;
mod crap;
mod dependencies;
mod duplication;
mod erosion;
mod export_hygiene;
mod file_size;
mod finding_id;
mod function_size;
mod hazards;
mod impact;
mod import_cycles;
mod line_share;
mod mutation;
mod mutation_gap;
mod orphan_files;
mod package_cycles;
mod policies;
mod signature_keepers;
mod test_gap;
mod thresholds;
mod trace;
mod unresolved_imports;
mod unused_exports;
mod unused_members;
mod verbosity;

pub use crate::orphan_files::{OrphanFileFinding, OrphanFileKind, OrphanFiles};
pub use boundaries::{
    Boundaries, BoundaryEdgeCheck, BoundaryFinding, BoundaryFindingKind, BoundaryPolicy,
};
pub use client_server_boundaries::{
    ClientServerBoundaries, ClientServerBoundariesOptions, ClientServerBoundaryDetails,
    ClientServerBoundaryFinding, ClientServerBoundaryFindingKind,
};
pub use cognitive_complexity::{CognitiveComplexity, CognitiveComplexityTotals, ComplexFunction};
pub use coverage::{
    CoverageApplyError, CoverageApplyOutcome, CoverageFileRecord, CoverageFormat, CoverageLimits,
    CoverageParseError, MAX_COVERAGE_REPORT_BYTES, MAX_XML_NESTING_DEPTH, NamedCoverageReport,
    ParsedCoverageReport, PathMatcher, apply_coverage_reports, match_coverage_path,
    parse_cobertura, parse_cobertura_with_limits, parse_coverage_report,
    parse_coverage_report_with_limits, parse_lcov, parse_lcov_with_limits,
};
pub use crap::{CRAP_METRIC_KEY, Crap, CrapFinding, CrapMasses, crap_score};
pub use dependencies::{
    CatalogOverrideFinding, CatalogOverrideIssueKind, DEPENDENCY_CATALOGS_AND_OVERRIDES_METRIC_KEY,
    DEV_IN_PRODUCTION_DEPENDENCIES_METRIC_KEY, DependencyHygiene, DevInProductionDependencyFinding,
    TEST_ONLY_DEPENDENCIES_METRIC_KEY, TYPE_ONLY_DEPENDENCIES_METRIC_KEY,
    TestOnlyDependencyFinding, TypeOnlyDependencyFinding, UNLISTED_BINARIES_METRIC_KEY,
    UNLISTED_DEPENDENCIES_METRIC_KEY, UNUSED_DEPENDENCIES_METRIC_KEY,
    UNUSED_OPTIONAL_DEPENDENCIES_METRIC_KEY, UnlistedBinaryFinding, UnlistedDependencyFinding,
    UnusedDependencyFinding, UnusedDependencyKind, UnusedOptionalDependencyFinding,
};
pub use duplication::{
    CloneFamily, CloneGroup, CloneLines, Duplication, DuplicationOptions, Fragment,
    MinimumCloneTokens, MinimumDistinctTokens, NearCloneConfig, TokenNormalization,
};
pub use erosion::{ErodedFunction, Erosion, FunctionMasses};
pub use export_hygiene::{
    ExportHygiene, ExportHygieneFinding, ExportHygieneKind, ExportHygieneRules,
};
pub use file_size::{FileSize, OversizedFile};
pub use finding_id::{FindingContext, FindingId};
pub use function_size::{FunctionSize, OversizedFunction};
pub use hazards::{HAZARDS_METRIC_KEY, HazardLineFinding, HazardLines, Hazards};
pub use impact::{ImpactAnalysis, ImpactDependent, ImpactError, ImpactSummary, ImpactTarget};
pub use import_cycles::{ImportCycle, ImportCycles, ModuleShare, UnresolvedImport};
pub use line_share::LineShare;
pub use mutation::{
    MAX_MUTATION_REPORT_BYTES, MutantOutcome, MutantRecord, MutationApplyError,
    MutationApplyOutcome, MutationFileRecord, MutationLimits, MutationParseError,
    NamedMutationReport, ParsedMutationReport, apply_mutation_reports, parse_mutation_report,
    parse_mutation_report_with_limits,
};
pub use mutation_gap::{
    MUTATION_GAP_METRIC_KEY, MutationGap, MutationGapFinding, MutationGapTotals,
};
pub use package_cycles::{PackageCycle, PackageCycleEdge, PackageCycles};
pub use policies::{
    BannedCallSpec, Policies, PolicyFinding, PolicyKind, PolicyRuleMatch, PolicyRules,
};
pub use test_gap::{TEST_GAP_METRIC_KEY, TestGap, TestGapFinding, TestGapMasses};
pub use thresholds::{
    DEFAULT_MAX_COGNITIVE_COMPLEXITY, DEFAULT_MAX_CRAP, DEFAULT_MAX_CYCLOMATIC_COMPLEXITY,
    DEFAULT_MAX_FUNCTION_SOURCE_LINES, NoThresholdOverrides, ThresholdPolicy,
};
pub use trace::{DEFAULT_MAX_TRACE_PATHS, MultiFileImport, TraceError, TraceResult, trace_imports};
pub use unresolved_imports::{UnresolvedImportFinding, UnresolvedImports};
pub use unused_exports::{
    DefaultUnusedExportsPolicy, ExportTraceError, ExportTraceResult, ExportTraceStatus,
    UnusedExportFinding, UnusedExports, UnusedExportsPolicy, trace_export,
};
pub use unused_members::{
    DefaultUnusedMembersPolicy, UnusedMemberFinding, UnusedMembers, UnusedMembersPolicy,
};
pub use verbosity::{FlaggedLineFinding, Verbosity};

pub(crate) fn build_resolved_import_adjacency(
    runtime_imports: &[codeint_model::RuntimeImport],
    node_count: usize,
    index_of: impl Fn(&codeint_model::RepoPath) -> Option<usize>,
) -> Vec<Vec<usize>> {
    let mut adjacency = vec![Vec::new(); node_count];
    for runtime_import in runtime_imports {
        if let codeint_model::ImportResolution::Resolved(targets) = &runtime_import.resolution
            && let Some(from) = index_of(&runtime_import.importer)
        {
            for target in targets {
                if let Some(to) = index_of(target) {
                    adjacency[from].push(to);
                }
            }
        }
    }
    for neighbors in &mut adjacency {
        neighbors.sort_unstable();
        neighbors.dedup();
    }
    adjacency
}

#[cfg(test)]
pub(crate) mod test_support {
    use codeint_model::{FileModel, RepoPath, SourceFile, SourceSet};

    pub(crate) fn repo_path(text: &str) -> RepoPath {
        RepoPath::new(text).expect("valid repo path")
    }

    pub(crate) fn named_function(
        name: &str,
        line: u32,
        end_line: u32,
    ) -> codeint_model::language::Function {
        codeint_model::language::Function {
            name: Some(name.to_owned()),
            line,
            end_line,
            source_lines: end_line - line + 1,
            decision_points: 0,
            cognitive_complexity: 0,
            coverage: None,
        }
    }

    pub(crate) fn empty_source_file(
        name: &str,
        source_set: SourceSet,
        source_lines: u32,
    ) -> SourceFile {
        SourceFile {
            path: repo_path(name),
            model: FileModel {
                source_set,
                source_lines,
                functions: Vec::new(),
                tokens: Vec::new(),
                flagged_lines: Vec::new(),
                hazard_lines: Vec::new(),
                runtime_imports: Vec::new(),
                program_start: false,
                is_tooling_file: false,
                diagnostics: Vec::new(),
                scope_artifact: None,
            },
        }
    }
}
