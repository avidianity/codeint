use std::collections::{BTreeMap, BTreeSet};
use std::num::{NonZeroU32, NonZeroUsize};

use codeint_config::{
    Baseline, Boundaries as BoundariesConfig, BoundaryDirective, BoundaryRuleDecision,
    ClientServerBoundariesConfig, CrapConfig, DuplicationConfig, DuplicationNormalization,
    FileSizeConfig, FindingsShown, FunctionSizeConfig, SuppressionsConfig, ThresholdOverrides,
    UnresolvedImportsConfig,
};
use codeint_metrics::{
    Boundaries, BoundaryEdgeCheck, BoundaryPolicy, ClientServerBoundaries,
    ClientServerBoundariesOptions, CognitiveComplexity, Crap, DependencyHygiene, Duplication,
    DuplicationOptions, Erosion, ExportHygiene, ExportHygieneKind, FileSize, FindingId,
    FunctionSize, Hazards, ImportCycles, MinimumCloneTokens, MinimumDistinctTokens, MutationGap,
    NearCloneConfig, NoThresholdOverrides, OrphanFiles, PackageCycles, Policies, TestGap,
    ThresholdPolicy, TokenNormalization, UnresolvedImports, UnusedExports, UnusedMembers,
    Verbosity,
};
use codeint_model::{
    CodeModel, Metric, MetricPlugin, MetricPluginError, Package, RepoPath, SourceFile, SourceSet,
    SourceSetModel, SourceSets,
};

use crate::baseline::{BaselineScope, Identified};
use crate::clone_line_anchors::CloneLineAnchors;
use crate::findings::{
    CloneFamilyFinding, CloneGroupFinding, ThresholdOverrideRow, clustered_clone_group_ids,
    unlisted_clone_family_group_ids,
};
use crate::ownership::OwnershipOptions;
use crate::render::{
    CRAP_NO_LANGUAGE_COVERAGE_NOTE, CRAP_NO_REPO_COVERAGE_NOTE, CRAP_NO_REPORT_NOTE, Decimal,
    Findings, FindingsView, MUTATION_GAP_NO_LANGUAGE_REPORT_NOTE, MUTATION_GAP_NO_REPO_REPORT_NOTE,
    MUTATION_GAP_NO_REPORT_NOTE, NO_IMPORTS_METRIC_NOTE, NOT_SHOWN_FOR_NEAR_CLONES,
    ReferenceRangeEntry, ReferenceRangeScope, TEST_GAP_NO_LANGUAGE_COVERAGE_NOTE,
    TEST_GAP_NO_REPO_COVERAGE_NOTE, TEST_GAP_NO_REPORT_NOTE,
};
use crate::sections::{
    BoundariesSection, ClientServerBoundariesSection, CognitiveComplexityTotals, CrapSection,
    DependenciesSection, DependencyCatalogsAndOverridesSection, DevInProductionDependenciesSection,
    DuplicationSection, ErosionTotals, ExportHygieneSection, ExternalMetricSection,
    FileSizeSection, FunctionSizeSection, HazardsSection, ImportCyclesSection, MeasuredSection,
    MetricHeader, MetricRatioHeader, MetricSection, MutationGapSection, NearClonesSummary,
    OrphanFilesSection, PackageClientServerBoundaries, PackageCognitiveComplexity, PackageCrap,
    PackageCrapMetric, PackageCyclesSection, PackageDuplication, PackageErosion, PackageFileSize,
    PackageFunctionSize, PackageFunctionSizeMetric, PackageHazards, PackageImportCycles,
    PackageMutationGap, PackageSection, PackageTestGap, PackageVerbosity, PoliciesSection,
    SourceSetSection, SourceSetSections, TestGapSection, TestOnlyDependenciesSection,
    TypeOnlyDependenciesSection, UnlistedBinariesSection, UnlistedDependenciesSection,
    UnresolvedImportsMetricSection, UnresolvedImportsSection, UnusedDependenciesSection,
    UnusedExportsSection, UnusedMembersSection, UnusedOptionalDependenciesSection, VerbosityTotals,
};
use crate::suppressions::{ReportSuppressions, SuppressionTracker, apply_retained_share};

struct ConfigThresholdPolicy<'config>(&'config ThresholdOverrides);

impl ThresholdPolicy for ConfigThresholdPolicy<'_> {
    fn max_source_lines(&self, path: &RepoPath, function_name: Option<&str>) -> Option<NonZeroU32> {
        self.0.max_source_lines(path, function_name)
    }

    fn max_cyclomatic_complexity(
        &self,
        path: &RepoPath,
        function_name: Option<&str>,
    ) -> Option<NonZeroU32> {
        self.0.max_cyclomatic_complexity(path, function_name)
    }

    fn max_cognitive_complexity(
        &self,
        path: &RepoPath,
        function_name: Option<&str>,
    ) -> Option<NonZeroU32> {
        self.0.max_cognitive_complexity(path, function_name)
    }

    fn max_crap(&self, path: &RepoPath, function_name: Option<&str>) -> Option<f64> {
        self.0.max_crap(path, function_name)
    }
}

struct ConfigBoundaryPolicy<'config>(&'config BoundariesConfig);

impl BoundaryPolicy for ConfigBoundaryPolicy<'_> {
    fn zone_of(&self, path: &RepoPath) -> Option<&str> {
        self.0.zone_of(path)
    }

    fn has_public_files(&self, zone: &str) -> bool {
        self.0.has_public_files(zone)
    }

    fn is_public_file(&self, zone: &str, path: &RepoPath) -> bool {
        self.0.is_public_file(zone, path)
    }

    fn check_import(&self, source_zone: &str, target_zone: &str) -> BoundaryEdgeCheck {
        map_boundary_decision(self.0.check_import(source_zone, target_zone))
    }

    fn check_type_only_import(&self, source_zone: &str, target_zone: &str) -> BoundaryEdgeCheck {
        map_boundary_decision(self.0.check_type_only_import(source_zone, target_zone))
    }

    fn has_external_rules(&self) -> bool {
        self.0.has_external_rules()
    }

    fn check_external_import(&self, source_zone: &str, package: &str) -> BoundaryEdgeCheck {
        map_boundary_decision(self.0.check_external_import(source_zone, package))
    }

    fn strict_zones(&self) -> bool {
        self.0.strict_zones()
    }
}

fn map_boundary_decision(decision: BoundaryRuleDecision) -> BoundaryEdgeCheck {
    match decision {
        BoundaryRuleDecision::Allowed => BoundaryEdgeCheck::Allowed,
        BoundaryRuleDecision::Denied {
            directive: BoundaryDirective::Allow,
            reason,
        } => BoundaryEdgeCheck::DeniedByAllowRule { reason },
        BoundaryRuleDecision::Denied {
            directive: BoundaryDirective::Deny,
            reason,
        } => BoundaryEdgeCheck::DeniedByDenyRule { reason },
    }
}

#[derive(Clone, Copy)]
pub(crate) struct SectionOptions<'a> {
    pub(crate) findings: FindingsShown,
    pub(crate) metric_plugins: &'a [&'a dyn MetricPlugin],
    pub(crate) boundaries: Option<&'a BoundariesConfig>,
    pub(crate) unresolved_imports: Option<&'a UnresolvedImportsConfig>,
    pub(crate) duplication: &'a DuplicationConfig,
    pub(crate) file_size: FileSizeConfig,
    pub(crate) function_size: FunctionSizeConfig,
    pub(crate) client_server_boundaries: Option<&'a ClientServerBoundariesConfig>,
    pub(crate) crap: CrapConfig,
    pub(crate) threshold_overrides: Option<&'a ThresholdOverrides>,
    pub(crate) orphan_files: Option<&'a OrphanFiles>,
    pub(crate) policies: Option<&'a BTreeMap<SourceSet, Policies>>,
    pub(crate) unused_exports: Option<&'a UnusedExports>,
    pub(crate) unused_members: Option<&'a UnusedMembers>,
    pub(crate) export_hygiene: Option<&'a ExportHygiene>,
    pub(crate) ownership: OwnershipOptions<'a>,
    pub(crate) has_imports: bool,
    pub(crate) has_hazard_rules: bool,
    pub(crate) disabled_hazard_rules: &'a BTreeSet<String>,
    pub(crate) coverage_reports_named: bool,
    pub(crate) mutation_reports_named: bool,
    pub(crate) per_language_section: bool,
    pub(crate) framework_profiles: &'a [String],
    pub(crate) framework_profiles_by_package: &'a BTreeMap<String, Vec<String>>,
    pub(crate) reference_range_note: Option<&'a str>,
    pub(crate) baseline: Option<&'a Baseline>,
    pub(crate) retain_clone_line_anchors: bool,
    pub(crate) suppressions: SuppressionsConfig,
}

impl<'a> SectionOptions<'a> {
    fn findings_view(
        &self,
        source_set: Option<SourceSet>,
        suppressions: Option<&'a SuppressionTracker>,
    ) -> FindingsView<'a> {
        FindingsView {
            shown: self.findings,
            ownership: self.ownership,
            baseline: self.baseline.map(|baseline| BaselineScope {
                baseline,
                source_set,
            }),
            suppressions,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct SectionModels<'a> {
    pub(crate) model: &'a SourceSetModel,
    pub(crate) import_model: Option<&'a SourceSetModel>,
    pub(crate) coverage_model: Option<&'a SourceSetModel>,
    pub(crate) mutation_model: Option<&'a SourceSetModel>,
    pub(crate) hazards_model: Option<&'a SourceSetModel>,
}

pub(crate) struct MeasuredSectionModels {
    pub(crate) model: CodeModel,
    pub(crate) import_model: Option<CodeModel>,
    pub(crate) coverage_model: Option<CodeModel>,
    pub(crate) mutation_model: Option<CodeModel>,
    pub(crate) hazards_model: Option<CodeModel>,
}

pub(crate) struct Measured {
    pub(crate) erosion: Erosion,
    pub(crate) cognitive_complexity: CognitiveComplexity,
    pub(crate) duplication: Duplication,
    pub(crate) verbosity: Verbosity,
    pub(crate) import_cycles: Option<ImportCycles>,
    pub(crate) boundaries: Option<Boundaries>,
    pub(crate) unresolved_imports: Option<UnresolvedImports>,
    pub(crate) test_gap: Option<TestGap>,
    pub(crate) mutation_gap: Option<MutationGap>,
    pub(crate) crap: Option<Crap>,
    pub(crate) file_size: Option<FileSize>,
    pub(crate) function_size: Option<FunctionSize>,
    pub(crate) package_cycles: Option<PackageCycles>,
    pub(crate) client_server_boundaries: Option<ClientServerBoundaries>,
    pub(crate) hazards: Option<Hazards>,
}

pub(crate) struct MeasureSettings<'a> {
    pub(crate) boundaries: Option<&'a BoundariesConfig>,
    pub(crate) unresolved_imports: Option<&'a UnresolvedImportsConfig>,
    pub(crate) duplication: &'a DuplicationConfig,
    pub(crate) file_size: FileSizeConfig,
    pub(crate) function_size: FunctionSizeConfig,
    pub(crate) client_server_boundaries: Option<&'a ClientServerBoundariesConfig>,
    pub(crate) framework_profiles_by_package: &'a BTreeMap<String, Vec<String>>,
    pub(crate) crap: CrapConfig,
    pub(crate) threshold_overrides: Option<&'a ThresholdOverrides>,
    pub(crate) disabled_hazard_rules: &'a BTreeSet<String>,
}

pub(crate) fn near_clone_config(duplication_config: &DuplicationConfig) -> Option<NearCloneConfig> {
    duplication_config.near_clones.then(|| {
        NearCloneConfig::new(duplication_config.min_similarity.ratio())
            .expect("validated min_similarity is in (0, 1]")
    })
}

pub(crate) fn measure_duplication(
    model: &SourceSetModel,
    config: &DuplicationConfig,
) -> Duplication {
    let minimum_tokens = MinimumCloneTokens::new(
        NonZeroUsize::new(config.min_tokens.get() as usize).expect("validated non-zero min_tokens"),
    );
    let normalization = match config.normalization {
        DuplicationNormalization::Structural => TokenNormalization::Structural,
        DuplicationNormalization::PreserveLiterals => TokenNormalization::PreserveLiterals,
        DuplicationNormalization::Strict => TokenNormalization::Strict,
    };
    let accepted_clones: BTreeMap<FindingId, usize> = config
        .accepted_clones()
        .iter()
        .filter_map(|entry| Some((FindingId::parse_hex(&entry.id)?, entry.instances as usize)))
        .collect();
    let ignore_predicate = |path: &RepoPath| config.is_ignored(path);
    let options = DuplicationOptions {
        minimum_tokens,
        minimum_distinct: MinimumDistinctTokens::DEFAULT,
        minimum_lines: config.min_lines,
        minimum_occurrences: config.min_occurrences as usize,
        normalization,
        near_clones: near_clone_config(config),
        is_ignored: config
            .has_ignores()
            .then_some(&ignore_predicate as &(dyn Fn(&RepoPath) -> bool + Sync)),
        accepted_clones: (!accepted_clones.is_empty()).then_some(&accepted_clones),
    };
    Duplication::measure_with_options(model, &options)
}

impl Measured {
    pub(crate) fn new(
        models: SectionModels<'_>,
        settings: MeasureSettings<'_>,
        precomputed_duplication: Option<Duplication>,
        precomputed_import_cycles: Option<ImportCycles>,
    ) -> Measured {
        let model = models.model;
        let policy_adapter = settings.threshold_overrides.map(ConfigThresholdPolicy);
        let thresholds: &dyn ThresholdPolicy = match policy_adapter.as_ref() {
            Some(adapter) => adapter,
            None => &NoThresholdOverrides,
        };
        let file_size = settings
            .file_size
            .max_source_lines
            .filter(|_| {
                Metric::FileSize
                    .scope()
                    .applies_to_source_set(model.source_set)
            })
            .map(|limit| FileSize::measure(model, limit));
        let function_size = settings
            .function_size
            .max_source_lines
            .filter(|_| {
                Metric::FunctionSize
                    .scope()
                    .applies_to_source_set(model.source_set)
            })
            .map(|limit| FunctionSize::measure_with_thresholds(model, limit, thresholds));
        let mutation_gap = models.mutation_model.and_then(MutationGap::measure);
        let package_cycles = Metric::PackageCycles
            .scope()
            .applies_to_source_set(model.source_set)
            .then(|| models.import_model.and_then(PackageCycles::measure))
            .flatten();
        let client_server_boundaries = models
            .import_model
            .filter(|_| {
                Metric::ClientServerBoundaries
                    .scope()
                    .applies_to_source_set(model.source_set)
            })
            .and_then(|imports| {
                let explicitly_enabled = settings
                    .client_server_boundaries
                    .is_some_and(|config| config.enabled);
                let public_env_prefixes = settings
                    .client_server_boundaries
                    .and_then(|config| config.public_env_prefixes.as_deref());
                ClientServerBoundaries::measure(
                    imports,
                    ClientServerBoundariesOptions {
                        explicitly_enabled,
                        public_env_prefixes,
                        framework_profiles_by_package: settings.framework_profiles_by_package,
                    },
                )
            });
        let duplication_config = settings.duplication;
        let (
            duplication,
            (
                (erosion, cognitive_complexity),
                ((verbosity, import_cycles), (boundaries, ((test_gap, crap), hazards))),
            ),
        ) = rayon::join(
            || match precomputed_duplication {
                Some(duplication) => duplication,
                None => measure_duplication(model, duplication_config),
            },
            || {
                rayon::join(
                    || {
                        rayon::join(
                            || Erosion::measure_with_thresholds(model, thresholds),
                            || CognitiveComplexity::measure_with_thresholds(model, thresholds),
                        )
                    },
                    || {
                        rayon::join(
                            || {
                                rayon::join(
                                    || Verbosity::measure(model),
                                    || {
                                        models.import_model.map(|imports| {
                                            precomputed_import_cycles
                                                .unwrap_or_else(|| ImportCycles::measure(imports))
                                        })
                                    },
                                )
                            },
                            || {
                                rayon::join(
                                    || {
                                        models.import_model.and_then(|imports| {
                                            settings.boundaries.map(|config| {
                                                Boundaries::measure(
                                                    imports,
                                                    &ConfigBoundaryPolicy(config),
                                                )
                                            })
                                        })
                                    },
                                    || {
                                        rayon::join(
                                            || {
                                                rayon::join(
                                                    || {
                                                        models
                                                            .coverage_model
                                                            .and_then(TestGap::measure)
                                                    },
                                                    || {
                                                        models.coverage_model.and_then(|cov| {
                                                            Crap::measure_with_thresholds(
                                                                cov,
                                                                settings.crap.max_crap,
                                                                thresholds,
                                                            )
                                                        })
                                                    },
                                                )
                                            },
                                            || {
                                                models.hazards_model.and_then(|hazards_model| {
                                                    Hazards::measure(
                                                        hazards_model,
                                                        settings.disabled_hazard_rules,
                                                    )
                                                })
                                            },
                                        )
                                    },
                                )
                            },
                        )
                    },
                )
            },
        );
        let unresolved_imports =
            models
                .import_model
                .map(|imports| match settings.unresolved_imports {
                    Some(config) => UnresolvedImports::measure_with_ignore(imports, |specifier| {
                        config.is_ignored(specifier)
                    }),
                    None => UnresolvedImports::measure(imports),
                });
        Measured {
            erosion,
            cognitive_complexity,
            verbosity,
            duplication,
            import_cycles,
            boundaries,
            unresolved_imports,
            test_gap,
            mutation_gap,
            crap,
            file_size,
            function_size,
            package_cycles,
            client_server_boundaries,
            hazards,
        }
    }
}

impl DependenciesSection {
    pub(crate) fn from_hygiene(
        hygiene: &DependencyHygiene,
        view: FindingsView<'_>,
    ) -> Option<DependenciesSection> {
        if !hygiene.has_activity() {
            return None;
        }
        let (unused_findings, unused_share) =
            view.map_findings(Metric::UnusedDependencies.key(), hygiene.unused());
        let (unlisted_findings, unlisted_share) =
            view.map_findings(Metric::UnlistedDependencies.key(), hygiene.unlisted());
        let (dev_findings, dev_share) = view.map_findings(
            Metric::DevInProductionDependencies.key(),
            hygiene.dev_in_production(),
        );
        let (type_only_findings, type_only_share) =
            view.map_findings(Metric::TypeOnlyDependencies.key(), hygiene.type_only());
        let (test_only_findings, test_only_share) =
            view.map_findings(Metric::TestOnlyDependencies.key(), hygiene.test_only());
        let (unused_optional_findings, unused_optional_share) = view.map_findings(
            Metric::UnusedOptionalDependencies.key(),
            hygiene.unused_optional(),
        );
        let (catalog_override_findings, catalog_override_share) = view.map_findings(
            Metric::DependencyCatalogsAndOverrides.key(),
            hygiene.catalog_overrides(),
        );
        let (unlisted_binaries_findings, unlisted_binaries_share) =
            view.map_findings(Metric::UnlistedBinaries.key(), hygiene.unlisted_binaries());
        Some(DependenciesSection {
            unused_dependencies: UnusedDependenciesSection {
                header: MetricRatioHeader::new(
                    apply_retained_share(hygiene.unused_ratio(), unused_share),
                    Metric::UnusedDependencies,
                ),
                unused: hygiene.unused().len(),
                declared: hygiene.declared_count(),
                findings: unused_findings,
            },
            unlisted_dependencies: UnlistedDependenciesSection {
                header: MetricRatioHeader::new(
                    apply_retained_share(hygiene.unlisted_ratio(), unlisted_share),
                    Metric::UnlistedDependencies,
                ),
                unlisted: hygiene.unlisted().len(),
                imported: hygiene.imported_count(),
                findings: unlisted_findings,
            },
            dev_in_production_dependencies: DevInProductionDependenciesSection {
                header: MetricRatioHeader::new(
                    apply_retained_share(hygiene.dev_in_production_ratio(), dev_share),
                    Metric::DevInProductionDependencies,
                ),
                dev_in_production: hygiene.dev_in_production().len(),
                production_imported: hygiene.production_imported_count(),
                findings: dev_findings,
            },
            type_only_dependencies: TypeOnlyDependenciesSection {
                header: MetricRatioHeader::new(
                    apply_retained_share(hygiene.type_only_ratio(), type_only_share),
                    Metric::TypeOnlyDependencies,
                ),
                type_only: hygiene.type_only().len(),
                runtime_declared: hygiene.runtime_declared_count(),
                findings: type_only_findings,
            },
            test_only_dependencies: TestOnlyDependenciesSection {
                header: MetricRatioHeader::new(
                    apply_retained_share(hygiene.test_only_ratio(), test_only_share),
                    Metric::TestOnlyDependencies,
                ),
                test_only: hygiene.test_only().len(),
                runtime_declared: hygiene.runtime_declared_count(),
                findings: test_only_findings,
            },
            unused_optional_dependencies: UnusedOptionalDependenciesSection {
                header: MetricRatioHeader::new(
                    apply_retained_share(hygiene.unused_optional_ratio(), unused_optional_share),
                    Metric::UnusedOptionalDependencies,
                ),
                unused_optional: hygiene.unused_optional().len(),
                optional_declared: hygiene.optional_declared_count(),
                findings: unused_optional_findings,
            },
            dependency_catalogs_and_overrides: DependencyCatalogsAndOverridesSection {
                header: MetricRatioHeader::new(
                    apply_retained_share(hygiene.catalog_overrides_ratio(), catalog_override_share),
                    Metric::DependencyCatalogsAndOverrides,
                ),
                issues: hygiene.catalog_overrides().len(),
                entries: hygiene.catalog_override_entries(),
                findings: catalog_override_findings,
            },
            unlisted_binaries: UnlistedBinariesSection {
                header: MetricRatioHeader::new(
                    apply_retained_share(
                        hygiene.unlisted_binaries_ratio(),
                        unlisted_binaries_share,
                    ),
                    Metric::UnlistedBinaries,
                ),
                unlisted: hygiene.unlisted_binaries().len(),
                checked: hygiene.checked_binary_count(),
                findings: unlisted_binaries_findings,
            },
        })
    }
}

fn map_ratio_section<'a, T: 'a, R>(
    view: FindingsView<'_>,
    metric: Metric,
    raw_ratio: f64,
    items: &'a [T],
) -> (MetricRatioHeader, Findings<R>)
where
    R: From<&'a T>
        + crate::ownership::OwnedFinding
        + Identified
        + crate::baseline::BaselineWeight
        + crate::suppressions::Suppressible,
{
    let (findings, share) = view.map_findings(metric.key(), items);
    let header = MetricRatioHeader::new(apply_retained_share(raw_ratio, share), metric);
    (header, findings)
}

impl BoundariesSection {
    fn new(boundaries: &Boundaries, view: FindingsView<'_>) -> BoundariesSection {
        let (header, findings) = map_ratio_section(
            view,
            Metric::Boundaries,
            boundaries.ratio(),
            boundaries.findings(),
        );
        BoundariesSection {
            header,
            resolved_imports: boundaries.resolved_imports(),
            findings,
        }
    }
}

impl OrphanFilesSection {
    fn new(orphan_files: &OrphanFiles, view: FindingsView<'_>) -> OrphanFilesSection {
        let all_findings = orphan_files.findings();
        let (header, findings) = map_ratio_section(
            view,
            Metric::OrphanFiles,
            orphan_files.ratio(),
            all_findings,
        );
        OrphanFilesSection {
            header,
            orphan_files: all_findings.len(),
            evaluated_files: orphan_files.evaluated_files(),
            entry_points: orphan_files.entry_points().len(),
            unreferenced: orphan_files.unreferenced_count(),
            test_only: orphan_files.test_only_count(),
            findings,
        }
    }
}

impl TestGapSection {
    fn new(test_gap: &TestGap, view: FindingsView<'_>) -> TestGapSection {
        let totals = test_gap.totals();
        let (header, findings) =
            map_ratio_section(view, Metric::TestGap, totals.ratio(), test_gap.findings());
        TestGapSection {
            header,
            untested_function_mass: Decimal::rounded(totals.untested),
            total_function_mass: Decimal::rounded(totals.total),
            measured_functions: totals.measured_functions,
            findings,
        }
    }
}

impl FileSizeSection {
    fn new(file_size: &FileSize, view: FindingsView<'_>) -> FileSizeSection {
        let (header, findings) = map_ratio_section(
            view,
            Metric::FileSize,
            file_size.ratio(),
            file_size.oversized_files(),
        );
        FileSizeSection {
            max_source_lines: file_size.max_source_lines().get(),
            excess_lines: file_size.excess_lines(),
            source_lines: file_size.source_lines(),
            header,
            findings,
        }
    }
}

impl HazardsSection {
    fn new(hazards: &Hazards, view: FindingsView<'_>) -> HazardsSection {
        let (header, findings) =
            map_ratio_section(view, Metric::Hazards, hazards.ratio(), hazards.findings());
        HazardsSection {
            header,
            hazard_lines: hazards.hazard_lines(),
            source_lines: hazards.source_lines(),
            findings,
        }
    }
}

impl DuplicationSection {
    fn new(
        model: &SourceSetModel,
        duplication: &Duplication,
        ranges: &ReferenceRangeScope,
        view: FindingsView<'_>,
        config: &DuplicationConfig,
        retain_clone_line_anchors: bool,
    ) -> DuplicationSection {
        let (reference_range, near_clones) = if config.near_clones {
            (
                ReferenceRangeEntry::NotShown(NOT_SHOWN_FOR_NEAR_CLONES.to_owned()),
                Some(NearClonesSummary {
                    min_similarity: config.min_similarity.ratio(),
                }),
            )
        } else {
            (
                ranges.entry(Metric::Duplication.key(), Metric::Duplication.version()),
                None,
            )
        };
        let rows = if view.baseline.is_some() || retain_clone_line_anchors {
            let anchors = CloneLineAnchors::new(model, duplication);
            duplication
                .clone_groups
                .iter()
                .map(|group| anchors.finding(group))
                .collect()
        } else {
            duplication
                .clone_groups
                .iter()
                .map(CloneGroupFinding::from)
                .collect()
        };
        let (unsuppressed, suppressed, suppressed_share, suppressed_group_ids) =
            view.split_suppressed(Metric::Duplication.key(), rows);
        let (mut visible, baselined, mut hidden_group_ids) =
            view.split_baselined(Metric::Duplication.key(), unsuppressed);
        if !retain_clone_line_anchors {
            for finding in &mut visible {
                if let Some(anchor) = &mut finding.anchor {
                    anchor.clone_lines = Vec::new();
                }
            }
        }
        hidden_group_ids.extend(suppressed_group_ids);
        let non_baselined_finding_ids = if view.baseline.is_some() {
            visible
                .iter()
                .map(|finding| finding.id().to_owned())
                .collect()
        } else {
            Vec::new()
        };
        let clone_groups = Findings {
            baselined,
            suppressed,
            ..view.select(visible.into_iter())
        };
        let all_clone_families = view.ownership.apply(
            duplication
                .clone_families
                .iter()
                .map(CloneFamilyFinding::from)
                .filter(|family| {
                    family.clone_group_ids.is_empty()
                        || !family
                            .clone_group_ids
                            .iter()
                            .all(|id| hidden_group_ids.contains(id))
                })
                .collect(),
        );
        let all_clustered = clustered_clone_group_ids(&all_clone_families);
        let clone_families = Findings::worst_first(all_clone_families.into_iter(), view.shown);
        let unlisted_clone_family_group_ids = unlisted_clone_family_group_ids(
            &clone_groups.listed,
            &clone_families.listed,
            &all_clustered,
        );
        DuplicationSection {
            header: MetricHeader {
                ratio: Decimal::rounded(apply_retained_share(
                    duplication.ratio(),
                    suppressed_share,
                )),
                metric_version: Metric::Duplication.version(),
                reference_range,
            },
            near_clones,
            clone_lines: duplication.clone_lines.count(),
            clone_groups,
            clone_families,
            unlisted_clone_family_group_ids,
            non_baselined_finding_ids,
        }
    }
}

impl UnresolvedImportsSection {
    fn new(import_cycles: &ImportCycles, view: FindingsView<'_>) -> UnresolvedImportsSection {
        let imports = view.map(import_cycles.unresolved_imports());
        UnresolvedImportsSection {
            count: imports.listed.len() + imports.left_out,
            imports,
        }
    }
}

pub(crate) type MeasuredSectionBuild = (
    MeasuredSection,
    BTreeMap<SourceSet, Duplication>,
    Option<ReportSuppressions>,
);

struct SourceSetInputs<'a> {
    source_sets: &'a SourceSets,
    import_source_sets: Option<&'a SourceSets>,
    coverage_source_sets: Option<&'a SourceSets>,
    mutation_source_sets: Option<&'a SourceSets>,
    hazards_source_sets: Option<&'a SourceSets>,
}

impl SourceSetSections {
    fn new(
        inputs: SourceSetInputs<'_>,
        ranges: &ReferenceRangeScope,
        options: SectionOptions<'_>,
        suppressions: &SuppressionTracker,
        mut precomputed_duplication: Option<BTreeMap<SourceSet, Duplication>>,
    ) -> Result<(SourceSetSections, BTreeMap<SourceSet, Duplication>), MetricPluginError> {
        let mut sections = SourceSetSections::default();
        let mut measured_duplication = BTreeMap::new();
        for (source_set, model) in inputs.source_sets.iter() {
            if !model.files.is_empty() {
                let import_model = select_non_empty(inputs.import_source_sets, source_set);
                let coverage_model =
                    select_coverage_model(source_set, model, inputs.coverage_source_sets);
                let mutation_model =
                    select_coverage_model(source_set, model, inputs.mutation_source_sets);
                let hazards_model = select_non_empty(inputs.hazards_source_sets, source_set);
                let source_set_options = SectionOptions {
                    boundaries: options.boundaries.filter(|config| {
                        import_model.is_some() && config.applies_to_source_set(source_set)
                    }),
                    orphan_files: options
                        .orphan_files
                        .filter(|_| import_model.is_some() && source_set == SourceSet::Production),
                    unused_exports: options
                        .unused_exports
                        .filter(|_| import_model.is_some() && source_set == SourceSet::Production),
                    unused_members: options
                        .unused_members
                        .filter(|_| import_model.is_some() && source_set == SourceSet::Production),
                    export_hygiene: options
                        .export_hygiene
                        .filter(|_| import_model.is_some() && source_set == SourceSet::Production),
                    ..options
                };
                let precomputed = precomputed_duplication
                    .as_mut()
                    .and_then(|map| map.remove(&source_set));
                let (section, duplication) = SourceSetSection::new(
                    source_set,
                    SectionModels {
                        model,
                        import_model,
                        coverage_model,
                        mutation_model,
                        hazards_model,
                    },
                    ranges,
                    source_set_options,
                    suppressions,
                    precomputed,
                )?;
                *sections.slot(source_set) = Some(section);
                measured_duplication.insert(source_set, duplication);
            }
        }
        Ok((sections, measured_duplication))
    }
}

fn select_non_empty(
    source_sets: Option<&SourceSets>,
    source_set: SourceSet,
) -> Option<&SourceSetModel> {
    source_sets
        .map(|sets| sets.get(source_set))
        .filter(|model| !model.files.is_empty())
}

fn select_coverage_model<'a>(
    source_set: SourceSet,
    model: &'a SourceSetModel,
    coverage_source_sets: Option<&'a SourceSets>,
) -> Option<&'a SourceSetModel> {
    if source_set != SourceSet::Production {
        return None;
    }
    match coverage_source_sets {
        Some(sets) => select_non_empty(Some(sets), SourceSet::Production),
        None => Some(model),
    }
}

impl SourceSetSection {
    fn new(
        source_set: SourceSet,
        models: SectionModels<'_>,
        ranges: &ReferenceRangeScope,
        options: SectionOptions<'_>,
        suppressions: &SuppressionTracker,
        precomputed_duplication: Option<Duplication>,
    ) -> Result<(SourceSetSection, Duplication), MetricPluginError> {
        let model = models.model;
        let view = options.findings_view(Some(source_set), Some(suppressions));
        let effective_import_model = models.import_model.filter(|_| options.has_imports);
        let effective_hazards_model = models.hazards_model.filter(|_| options.has_hazard_rules);
        let boundaries_config = effective_import_model
            .is_some()
            .then_some(options.boundaries)
            .flatten();
        let measured = Measured::new(
            SectionModels {
                model,
                import_model: effective_import_model,
                coverage_model: models.coverage_model,
                mutation_model: models.mutation_model,
                hazards_model: effective_hazards_model,
            },
            MeasureSettings {
                boundaries: boundaries_config,
                unresolved_imports: options.unresolved_imports,
                duplication: options.duplication,
                file_size: options.file_size,
                function_size: options.function_size,
                client_server_boundaries: options.client_server_boundaries,
                framework_profiles_by_package: options.framework_profiles_by_package,
                crap: options.crap,
                threshold_overrides: options.threshold_overrides,
                disabled_hazard_rules: options.disabled_hazard_rules,
            },
            precomputed_duplication,
            None,
        );
        let boundaries = measured
            .boundaries
            .as_ref()
            .map(|evaluated| BoundariesSection::new(evaluated, view));
        let orphan_files = effective_import_model
            .is_some()
            .then_some(options.orphan_files)
            .flatten()
            .map(|measured| OrphanFilesSection::new(measured, view));
        let unresolved_imports = measured.unresolved_imports.as_ref().map(|evaluated| {
            let (listed, share) =
                view.map_findings(Metric::UnresolvedImports.key(), evaluated.findings());
            UnresolvedImportsMetricSection {
                header: MetricRatioHeader::new(
                    apply_retained_share(evaluated.ratio(), share),
                    Metric::UnresolvedImports,
                ),
                unresolved_imports: evaluated.unresolved_count(),
                runtime_imports: evaluated.runtime_imports(),
                findings: listed,
            }
        });
        let unused_exports = effective_import_model
            .is_some()
            .then_some(options.unused_exports)
            .flatten()
            .map(|measured| {
                let (findings, share) =
                    view.map_findings(Metric::UnusedExports.key(), measured.findings());
                UnusedExportsSection {
                    header: MetricRatioHeader::new(
                        apply_retained_share(measured.ratio(), share),
                        Metric::UnusedExports,
                    ),
                    unused_exports: measured.findings().len(),
                    evaluated_exports: measured.evaluated_exports(),
                    values: measured.value_count(),
                    types: measured.type_count(),
                    findings,
                }
            });
        let unused_members = effective_import_model
            .is_some()
            .then_some(options.unused_members)
            .flatten()
            .map(|measured| {
                let (findings, share) =
                    view.map_findings(Metric::UnusedMembers.key(), measured.findings());
                UnusedMembersSection {
                    header: MetricRatioHeader::new(
                        apply_retained_share(measured.ratio(), share),
                        Metric::UnusedMembers,
                    ),
                    unused_members: measured.findings().len(),
                    evaluated_members: measured.evaluated_members(),
                    enum_members: measured.enum_member_count(),
                    class_members: measured.class_member_count(),
                    findings,
                }
            });
        let export_hygiene = effective_import_model
            .is_some()
            .then_some(options.export_hygiene)
            .flatten()
            .map(|measured| {
                let (findings, share) =
                    view.map_findings(Metric::ExportHygiene.key(), measured.findings());
                ExportHygieneSection {
                    header: MetricRatioHeader::new(
                        apply_retained_share(measured.ratio(), share),
                        Metric::ExportHygiene,
                    ),
                    export_hygiene_findings: measured.findings().len(),
                    evaluated_exports: measured.evaluated_exports(),
                    duplicate_exports: measured.count_kind(ExportHygieneKind::DuplicateExports),
                    duplicate_export_aliases: measured
                        .count_kind(ExportHygieneKind::DuplicateExportAliases),
                    private_type_leaks: measured.count_kind(ExportHygieneKind::PrivateTypeLeaks),
                    test_only_exports: measured.count_kind(ExportHygieneKind::TestOnlyExports),
                    findings,
                }
            });
        let test_gap = measured
            .test_gap
            .as_ref()
            .map(|evaluated| TestGapSection::new(evaluated, view));
        let mutation_gap = measured.mutation_gap.as_ref().map(|evaluated| {
            let totals = evaluated.totals();
            let (header, findings) = map_ratio_section(
                view,
                Metric::MutationGap,
                totals.ratio(),
                evaluated.findings(),
            );
            MutationGapSection {
                surviving_mutants: totals.surviving_mutants,
                killed_mutants: totals.killed_mutants,
                total_mutants: totals.total_mutants,
                measured_functions: totals.measured_functions,
                header,
                findings,
            }
        });
        let crap = measured.crap.as_ref().map(|evaluated| {
            let totals = evaluated.totals();
            let (header, findings) =
                map_ratio_section(view, Metric::Crap, totals.ratio(), evaluated.findings());
            CrapSection {
                max_crap: Decimal::rounded(evaluated.max_crap()),
                crap_function_mass: Decimal::rounded(totals.over_limit),
                total_function_mass: Decimal::rounded(totals.total),
                measured_functions: totals.measured_functions,
                header,
                findings,
            }
        });
        let hazards = measured
            .hazards
            .as_ref()
            .map(|evaluated| HazardsSection::new(evaluated, view));
        let policies = options
            .policies
            .and_then(|map| map.get(&source_set))
            .map(|evaluated| {
                let (header, findings) = map_ratio_section(
                    view,
                    Metric::Policies,
                    evaluated.ratio(),
                    evaluated.findings(),
                );
                PoliciesSection {
                    header,
                    policy_violations: evaluated.policy_violations(),
                    evaluated_files: evaluated.evaluated_files(),
                    findings,
                }
            });
        let file_size = measured
            .file_size
            .as_ref()
            .map(|evaluated| FileSizeSection::new(evaluated, view));
        let function_size = measured.function_size.as_ref().map(|evaluated| {
            let (rows, share) =
                view.map_findings(Metric::FunctionSize.key(), evaluated.oversized_functions());
            let ratio_header = MetricRatioHeader::new(
                apply_retained_share(evaluated.ratio(), share),
                Metric::FunctionSize,
            );
            FunctionSizeSection {
                header: ratio_header,
                source_lines: evaluated.source_lines(),
                excess_lines: evaluated.excess_lines(),
                max_source_lines: evaluated.max_source_lines().get(),
                findings: rows,
            }
        });
        let client_server_boundaries =
            measured.client_server_boundaries.as_ref().map(|evaluated| {
                let (rows, share) =
                    view.map_findings(Metric::ClientServerBoundaries.key(), evaluated.findings());
                let ratio_header = MetricRatioHeader::new(
                    apply_retained_share(evaluated.ratio(), share),
                    Metric::ClientServerBoundaries,
                );
                ClientServerBoundariesSection {
                    header: ratio_header,
                    violating_files: evaluated.violating_files(),
                    files: evaluated.evaluated_files(),
                    findings: rows,
                }
            });
        let mut external_metrics = BTreeMap::new();
        let external_model = (!options.metric_plugins.is_empty()).then(|| model.to_code_model());
        for plugin in options.metric_plugins {
            if let Some(plugin_model) = external_model.as_ref() {
                let result = plugin.measure(plugin_model)?;
                let (findings, share) = view.map_findings(plugin.key(), &result.findings);
                external_metrics.insert(
                    plugin.key().to_owned(),
                    ExternalMetricSection {
                        name: plugin.name().to_owned(),
                        description: plugin.description().to_owned(),
                        header: MetricHeader::new(
                            apply_retained_share(result.ratio, share),
                            ranges,
                            plugin.key(),
                            plugin.version(),
                        ),
                        numerator: Decimal::rounded(result.numerator),
                        denominator: Decimal::rounded(result.denominator),
                        findings,
                    },
                );
            }
        }
        let (erosion_findings, erosion_share) =
            view.map_findings(Metric::Erosion.key(), measured.erosion.eroded_functions());
        let (cognitive_findings, cognitive_share) = view.map_findings(
            Metric::CognitiveComplexity.key(),
            measured.cognitive_complexity.complex_functions(),
        );
        let (verbosity_findings, verbosity_share) =
            view.map_findings(Metric::Verbosity.key(), measured.verbosity.flagged_lines());
        let section = SourceSetSection {
            files: model.files.len(),
            source_lines: source_lines(&model.files),
            erosion: MetricSection {
                header: MetricHeader::new(
                    apply_retained_share(measured.erosion.ratio(), erosion_share),
                    ranges,
                    Metric::Erosion.key(),
                    Metric::Erosion.version(),
                ),
                totals: ErosionTotals {
                    eroded_function_mass: Decimal::rounded(measured.erosion.eroded_function_mass()),
                    total_function_mass: Decimal::rounded(measured.erosion.total_function_mass()),
                },
                findings: erosion_findings,
            },
            cognitive_complexity: MetricSection {
                header: MetricHeader::new(
                    apply_retained_share(measured.cognitive_complexity.ratio(), cognitive_share),
                    ranges,
                    Metric::CognitiveComplexity.key(),
                    Metric::CognitiveComplexity.version(),
                ),
                totals: CognitiveComplexityTotals {
                    complex_cognitive_complexity: measured
                        .cognitive_complexity
                        .complex_cognitive_complexity(),
                    total_cognitive_complexity: measured
                        .cognitive_complexity
                        .total_cognitive_complexity(),
                },
                findings: cognitive_findings,
            },
            duplication: DuplicationSection::new(
                model,
                &measured.duplication,
                ranges,
                view,
                options.duplication,
                options.retain_clone_line_anchors,
            ),
            verbosity: MetricSection {
                header: MetricHeader::new(
                    apply_retained_share(measured.verbosity.ratio(), verbosity_share),
                    ranges,
                    Metric::Verbosity.key(),
                    Metric::Verbosity.version(),
                ),
                totals: VerbosityTotals {
                    verbose_lines: measured.verbosity.verbose_lines(),
                    flagged_lines: measured.verbosity.flagged_line_count(),
                },
                findings: verbosity_findings,
            },
            import_cycles: measured.import_cycles.as_ref().map(|cycles| {
                let (findings, share) =
                    view.map_findings(Metric::ImportCycles.key(), cycles.cycles());
                ImportCyclesSection {
                    header: MetricHeader::new(
                        apply_retained_share(cycles.ratio(), share),
                        ranges,
                        Metric::ImportCycles.key(),
                        Metric::ImportCycles.version(),
                    ),
                    modules_in_import_cycles: cycles.modules_in_import_cycles(),
                    modules: cycles.modules(),
                    findings,
                    unresolved_imports: UnresolvedImportsSection::new(cycles, view),
                }
            }),
            boundaries,
            orphan_files,
            unresolved_imports,
            unused_exports,
            unused_members,
            export_hygiene,
            test_gap,
            mutation_gap,
            crap,
            file_size,
            function_size,
            package_cycles: measured.package_cycles.as_ref().map(|cycles| {
                let (header, findings) =
                    map_ratio_section(view, Metric::PackageCycles, cycles.ratio(), cycles.cycles());
                PackageCyclesSection {
                    header,
                    packages_in_package_cycles: cycles.packages_in_package_cycles(),
                    packages: cycles.packages(),
                    findings,
                }
            }),
            client_server_boundaries,
            hazards,
            policies,
            external_metrics,
            packages: package_sections(
                SectionModels {
                    model,
                    import_model: effective_import_model,
                    coverage_model: models.coverage_model,
                    mutation_model: models.mutation_model,
                    hazards_model: effective_hazards_model,
                },
                &measured,
                options.framework_profiles_by_package,
            ),
        };
        Ok((section, measured.duplication))
    }
}

fn source_lines(files: &[codeint_model::SourceFile]) -> u64 {
    files
        .iter()
        .map(|file| u64::from(file.model.source_lines))
        .sum()
}

fn sorted_unique_profiles(profiles: &[String]) -> Vec<String> {
    let unique: BTreeSet<String> = profiles.iter().cloned().collect();
    unique.into_iter().collect()
}

fn package_sections<'a>(
    models: SectionModels<'a>,
    measured: &Measured,
    framework_profiles_by_package: &BTreeMap<String, Vec<String>>,
) -> Vec<PackageSection> {
    let model = models.model;
    if !model.workspace.has_members() {
        return Vec::new();
    }
    let mut files: BTreeMap<Package<'a>, usize> = BTreeMap::new();
    for file in &model.files {
        *files.entry(model.package_of_file(&file.path)).or_default() += 1;
    }
    let mut cognitive = measured.cognitive_complexity.by_package(model);
    let mut duplication = measured.duplication.by_package(model);
    let mut verbosity = measured.verbosity.by_package(model);
    let mut import_cycles = models
        .import_model
        .zip(measured.import_cycles.as_ref())
        .map(|(imports, cycles)| cycles.by_package(imports));
    let mut test_gap = models
        .coverage_model
        .zip(measured.test_gap.as_ref())
        .map(|(coverage, gap)| gap.by_package(coverage));
    let mut mutation_gap = models
        .mutation_model
        .zip(measured.mutation_gap.as_ref())
        .map(|(mutation, gap)| gap.by_package(mutation));
    let mut crap = models
        .coverage_model
        .zip(measured.crap.as_ref())
        .map(|(coverage, crap)| crap.by_package(coverage));
    let mut hazards = models
        .hazards_model
        .zip(measured.hazards.as_ref())
        .map(|(hazards_model, hazards)| hazards.by_package(hazards_model));
    let mut file_size = measured
        .file_size
        .as_ref()
        .map(|file_size| file_size.by_package(model));
    let mut function_size = measured
        .function_size
        .as_ref()
        .map(|function_size| function_size.by_package(model));
    let mut client_server_boundaries = models
        .import_model
        .zip(measured.client_server_boundaries.as_ref())
        .map(|(imports, measured)| measured.by_package(imports));
    measured
        .erosion
        .by_package(model)
        .into_iter()
        .map(|(package, masses)| {
            let package_files = files.get(&package).copied().unwrap_or_default();
            let cognitive_totals = cognitive.remove(&package).unwrap_or_default();
            let clone_lines = duplication.remove(&package).unwrap_or_default();
            let verbose_lines = verbosity.remove(&package).unwrap_or_default();
            let package_import_cycles = import_cycles.as_mut().and_then(|by_package| {
                let modules = by_package.remove(&package).unwrap_or_default();
                (modules.modules > 0 || package_files == 0).then(|| PackageImportCycles {
                    ratio: Decimal::rounded(modules.ratio()),
                    modules_in_import_cycles: modules.modules_in_import_cycles,
                })
            });
            let package_test_gap =
                package_metric_if_present(&mut test_gap, &package, build_package_test_gap);
            let package_mutation_gap =
                package_metric_if_present(&mut mutation_gap, &package, build_package_mutation_gap);
            let package_crap = package_metric_if_present(&mut crap, &package, build_package_crap);
            let package_hazards = hazards.as_mut().and_then(|by_package| {
                by_package.remove(&package).map(|lines| PackageHazards {
                    ratio: Decimal::rounded(lines.ratio()),
                    hazard_lines: lines.hazard_lines,
                    source_lines: lines.source_lines,
                })
            });
            let package_file_size = file_size.as_mut().map(|by_package| {
                let lines = by_package.remove(&package).unwrap_or_default();
                PackageFileSize {
                    ratio: Decimal::rounded(lines.ratio()),
                    excess_lines: lines.lines,
                    source_lines: lines.source_lines,
                }
            });
            let package_function_size = function_size.as_mut().map(|by_package| {
                let share = by_package.remove(&package).unwrap_or_default();
                PackageFunctionSize {
                    source_lines: share.source_lines,
                    excess_lines: share.lines,
                    ratio: Decimal::rounded(share.ratio()),
                }
            });
            let package_client_server_boundaries =
                client_server_boundaries.as_mut().and_then(|by_package| {
                    let (violating_files, files) = by_package.remove(&package).unwrap_or_default();
                    (files > 0).then(|| PackageClientServerBoundaries {
                        ratio: Decimal::rounded(violating_files as f64 / files as f64),
                        violating_files,
                        files,
                    })
                });
            let package_path = package.to_string();
            let package_framework_profiles = framework_profiles_by_package
                .get(&package_path)
                .map(Vec::as_slice)
                .map(sorted_unique_profiles)
                .unwrap_or_default();
            PackageSection {
                path: package_path,
                files: package_files,
                source_lines: clone_lines.source_lines,
                framework_profiles: package_framework_profiles,
                erosion: PackageErosion {
                    ratio: Decimal::rounded(masses.ratio()),
                    eroded_function_mass: Decimal::rounded(masses.eroded),
                    total_function_mass: Decimal::rounded(masses.total),
                },
                cognitive_complexity: PackageCognitiveComplexity {
                    ratio: Decimal::rounded(cognitive_totals.ratio()),
                    complex_cognitive_complexity: cognitive_totals.complex,
                    total_cognitive_complexity: cognitive_totals.total,
                },
                duplication: PackageDuplication {
                    ratio: Decimal::rounded(clone_lines.ratio()),
                    clone_lines: clone_lines.lines,
                },
                verbosity: PackageVerbosity {
                    ratio: Decimal::rounded(verbose_lines.ratio()),
                    verbose_lines: verbose_lines.lines,
                },
                import_cycles: package_import_cycles,
                test_gap: package_test_gap,
                mutation_gap: package_mutation_gap,
                crap_metric: PackageCrapMetric { crap: package_crap },
                file_size: package_file_size,
                function_size_metric: PackageFunctionSizeMetric {
                    function_size: package_function_size,
                    client_server_boundaries: package_client_server_boundaries,
                },
                hazards: package_hazards,
            }
        })
        .collect()
}

impl MeasuredSection {
    pub(crate) fn new(
        models: MeasuredSectionModels,
        hygiene: &DependencyHygiene,
        ranges: &ReferenceRangeScope,
        options: SectionOptions<'_>,
        precomputed_duplication: Option<BTreeMap<SourceSet, Duplication>>,
    ) -> Result<MeasuredSectionBuild, MetricPluginError> {
        let files = models.model.files.len();
        let lines = source_lines(&models.model.files);
        let threshold_overrides =
            threshold_override_rows(options.threshold_overrides, &models.model.files);
        let tracker = SuppressionTracker::new(
            &models.model.suppressions,
            options.suppressions.require_reason,
        );
        let view = options.findings_view(None, Some(&tracker));
        let dependencies = options
            .has_imports
            .then(|| DependenciesSection::from_hygiene(hygiene, view))
            .flatten();
        let import_metrics_note = (!options.has_imports).then(|| NO_IMPORTS_METRIC_NOTE.to_owned());
        let section_options = if options.has_imports {
            options
        } else {
            SectionOptions {
                boundaries: None,
                orphan_files: None,
                ..options
            }
        };
        let source_sets = models.model.into_source_sets();
        let separate_import_source_sets = models.import_model.map(CodeModel::into_source_sets);
        let import_source_sets = if options.has_imports {
            Some(separate_import_source_sets.as_ref().unwrap_or(&source_sets))
        } else {
            None
        };
        let separate_coverage_source_sets = models.coverage_model.map(CodeModel::into_source_sets);
        let separate_mutation_source_sets = models.mutation_model.map(CodeModel::into_source_sets);
        let separate_hazards_source_sets = models.hazards_model.map(CodeModel::into_source_sets);
        let hazards_source_sets = if options.has_hazard_rules {
            Some(
                separate_hazards_source_sets
                    .as_ref()
                    .unwrap_or(&source_sets),
            )
        } else {
            None
        };
        let (source_sets, measured_duplication) = SourceSetSections::new(
            SourceSetInputs {
                source_sets: &source_sets,
                import_source_sets,
                coverage_source_sets: separate_coverage_source_sets.as_ref(),
                mutation_source_sets: separate_mutation_source_sets.as_ref(),
                hazards_source_sets,
            },
            ranges,
            section_options,
            &tracker,
            precomputed_duplication,
        )?;
        let suppressions = tracker.into_report(options.ownership);
        let test_gap_note = absent_report_note(
            source_sets
                .production()
                .is_some_and(|prod| prod.test_gap.is_none()),
            options.coverage_reports_named,
            options.per_language_section,
            TEST_GAP_NO_REPORT_NOTE,
            TEST_GAP_NO_LANGUAGE_COVERAGE_NOTE,
            TEST_GAP_NO_REPO_COVERAGE_NOTE,
        );
        let mutation_gap_note = absent_report_note(
            source_sets
                .production()
                .is_some_and(|prod| prod.mutation_gap.is_none()),
            options.mutation_reports_named,
            options.per_language_section,
            MUTATION_GAP_NO_REPORT_NOTE,
            MUTATION_GAP_NO_LANGUAGE_REPORT_NOTE,
            MUTATION_GAP_NO_REPO_REPORT_NOTE,
        );
        let crap_note = absent_report_note(
            source_sets
                .production()
                .is_some_and(|prod| prod.crap.is_none()),
            options.coverage_reports_named,
            options.per_language_section,
            CRAP_NO_REPORT_NOTE,
            CRAP_NO_LANGUAGE_COVERAGE_NOTE,
            CRAP_NO_REPO_COVERAGE_NOTE,
        );
        Ok((
            MeasuredSection {
                files,
                source_lines: lines,
                framework_profiles: sorted_unique_profiles(options.framework_profiles),
                reference_range_note: options.reference_range_note.map(str::to_owned),
                import_metrics_note,
                source_sets,
                test_gap_note,
                mutation_gap_note,
                crap_note,
                dependencies,
                threshold_overrides,
            },
            measured_duplication,
            suppressions,
        ))
    }
}

fn package_metric_if_present<'a, T: Default, R>(
    by_package: &mut Option<BTreeMap<Package<'a>, T>>,
    package: &Package<'a>,
    build: impl FnOnce(T) -> Option<R>,
) -> Option<R> {
    by_package
        .as_mut()
        .and_then(|map| build(map.remove(package).unwrap_or_default()))
}

fn rounded_package_mass_ratio(
    files: usize,
    ratio: f64,
    numerator: f64,
    total: f64,
) -> Option<(Decimal, Decimal, Decimal)> {
    (files > 0).then(|| {
        (
            Decimal::rounded(ratio),
            Decimal::rounded(numerator),
            Decimal::rounded(total),
        )
    })
}

fn build_package_test_gap(gap: codeint_metrics::TestGapMasses) -> Option<PackageTestGap> {
    let (ratio, untested_function_mass, total_function_mass) =
        rounded_package_mass_ratio(gap.files, gap.ratio(), gap.untested, gap.total)?;
    Some(PackageTestGap {
        ratio,
        untested_function_mass,
        total_function_mass,
    })
}

fn build_package_mutation_gap(
    gap: codeint_metrics::MutationGapTotals,
) -> Option<PackageMutationGap> {
    (gap.files > 0).then(|| PackageMutationGap {
        ratio: Decimal::rounded(gap.ratio()),
        surviving_mutants: gap.surviving_mutants,
        killed_mutants: gap.killed_mutants,
        total_mutants: gap.total_mutants,
    })
}

fn build_package_crap(masses: codeint_metrics::CrapMasses) -> Option<PackageCrap> {
    let (ratio, crap_function_mass, total_function_mass) = rounded_package_mass_ratio(
        masses.files,
        masses.ratio(),
        masses.over_limit,
        masses.total,
    )?;
    Some(PackageCrap {
        ratio,
        crap_function_mass,
        total_function_mass,
    })
}

fn absent_report_note(
    is_absent: bool,
    reports_named: bool,
    per_language_section: bool,
    no_report: &str,
    no_language: &str,
    no_repo: &str,
) -> Option<String> {
    if !is_absent {
        return None;
    }
    let note = if !reports_named {
        no_report
    } else if per_language_section {
        no_language
    } else {
        no_repo
    };
    Some(note.to_owned())
}

fn threshold_override_rows(
    overrides: Option<&ThresholdOverrides>,
    files: &[SourceFile],
) -> Vec<ThresholdOverrideRow> {
    let Some(overrides) = overrides else {
        return Vec::new();
    };
    overrides
        .entries()
        .iter()
        .map(|entry| {
            let matched_functions = files
                .iter()
                .flat_map(|file| {
                    file.model
                        .functions
                        .iter()
                        .filter(|function| entry.matches(&file.path, function.name.as_deref()))
                })
                .count();
            ThresholdOverrideRow {
                path: entry.path().to_owned(),
                function: entry.function().map(str::to_owned),
                max_source_lines: entry.max_source_lines().map(NonZeroU32::get),
                max_cyclomatic_complexity: entry.max_cyclomatic_complexity().map(NonZeroU32::get),
                max_cognitive_complexity: entry.max_cognitive_complexity().map(NonZeroU32::get),
                max_crap: entry.max_crap(),
                reason: entry.reason().map(str::to_owned),
                matched_functions,
            }
        })
        .collect()
}
