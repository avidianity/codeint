use codeint_metrics::{BoundaryFindingKind, OrphanFileKind, PolicyKind};
use codeint_model::Metric;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FindingRemediation {
    pub(crate) actions: &'static [&'static str],
    pub(crate) auto_fixable: bool,
}

impl FindingRemediation {
    const fn manual(actions: &'static [&'static str]) -> Self {
        Self {
            actions,
            auto_fixable: false,
        }
    }

    pub(crate) fn to_fields(self) -> (Vec<String>, bool) {
        (
            self.actions
                .iter()
                .map(|action| (*action).to_owned())
                .collect(),
            self.auto_fixable,
        )
    }
}

const METRIC_REMEDIATIONS: [(Metric, FindingRemediation); 28] = [
    (
        Metric::Erosion,
        FindingRemediation {
            actions: &["extract-function", "simplify-branching"],
            auto_fixable: false,
        },
    ),
    (
        Metric::CognitiveComplexity,
        FindingRemediation {
            actions: &["flatten-control-flow", "extract-function"],
            auto_fixable: false,
        },
    ),
    (
        Metric::Duplication,
        FindingRemediation {
            actions: &["extract-shared-function", "deduplicate-code"],
            auto_fixable: false,
        },
    ),
    (
        Metric::Verbosity,
        FindingRemediation {
            actions: &[
                "collapse-verbose-line",
                "delete-redundant-code",
                "suppress-line",
            ],
            auto_fixable: false,
        },
    ),
    (
        Metric::ImportCycles,
        FindingRemediation {
            actions: &["break-import-cycle", "extract-shared-module"],
            auto_fixable: false,
        },
    ),
    (
        Metric::PackageCycles,
        FindingRemediation {
            actions: &["break-package-cycle", "extract-shared-package"],
            auto_fixable: false,
        },
    ),
    (
        Metric::Boundaries,
        FindingRemediation {
            actions: &[
                "remove-disallowed-import",
                "import-via-public-file",
                "assign-file-to-zone",
            ],
            auto_fixable: false,
        },
    ),
    (
        Metric::OrphanFiles,
        FindingRemediation {
            actions: &[
                "delete-orphan-file",
                "wire-into-entry-point",
                "add-entry-point",
            ],
            auto_fixable: false,
        },
    ),
    (
        Metric::UnresolvedImports,
        FindingRemediation {
            actions: &[
                "fix-import-path",
                "remove-broken-import",
                "ignore-unresolved-import",
            ],
            auto_fixable: false,
        },
    ),
    (
        Metric::UnusedExports,
        FindingRemediation {
            actions: &[
                "remove-export",
                "delete-unused-symbol",
                "ignore-unused-export",
            ],
            auto_fixable: false,
        },
    ),
    (
        Metric::UnusedMembers,
        FindingRemediation {
            actions: &[
                "delete-unused-member",
                "ignore-unused-member",
                "mark-member-used",
            ],
            auto_fixable: false,
        },
    ),
    (
        Metric::ExportHygiene,
        FindingRemediation {
            actions: &[
                "consolidate-duplicate-export",
                "remove-duplicate-alias",
                "export-referenced-type",
                "move-test-only-export",
            ],
            auto_fixable: false,
        },
    ),
    (
        Metric::TestGap,
        FindingRemediation {
            actions: &["add-unit-tests", "cover-untested-branches"],
            auto_fixable: false,
        },
    ),
    (
        Metric::MutationGap,
        FindingRemediation {
            actions: &["strengthen-test-assertions", "kill-surviving-mutants"],
            auto_fixable: false,
        },
    ),
    (
        Metric::Crap,
        FindingRemediation {
            actions: &["add-unit-tests", "extract-function", "simplify-branching"],
            auto_fixable: false,
        },
    ),
    (
        Metric::FileSize,
        FindingRemediation {
            actions: &["split-file", "extract-module"],
            auto_fixable: false,
        },
    ),
    (
        Metric::FunctionSize,
        FindingRemediation {
            actions: &["extract-function", "split-function"],
            auto_fixable: false,
        },
    ),
    (
        Metric::Hazards,
        FindingRemediation {
            actions: &[
                "rewrite-hazardous-statement",
                "disable-hazard-rule",
                "suppress-line",
            ],
            auto_fixable: false,
        },
    ),
    (
        Metric::UnusedDependencies,
        FindingRemediation {
            actions: &["remove-dependency", "ignore-dependency"],
            auto_fixable: true,
        },
    ),
    (
        Metric::UnlistedDependencies,
        FindingRemediation {
            actions: &["add-dependency", "remove-import"],
            auto_fixable: true,
        },
    ),
    (
        Metric::DevInProductionDependencies,
        FindingRemediation {
            actions: &["move-to-dependencies", "remove-import"],
            auto_fixable: true,
        },
    ),
    (
        Metric::TypeOnlyDependencies,
        FindingRemediation {
            actions: &["move-to-dev-dependencies", "ignore-dependency"],
            auto_fixable: true,
        },
    ),
    (
        Metric::TestOnlyDependencies,
        FindingRemediation {
            actions: &["move-to-dev-dependencies", "ignore-dependency"],
            auto_fixable: true,
        },
    ),
    (
        Metric::UnusedOptionalDependencies,
        FindingRemediation {
            actions: &["remove-dependency", "ignore-dependency"],
            auto_fixable: true,
        },
    ),
    (
        Metric::DependencyCatalogsAndOverrides,
        FindingRemediation {
            actions: &[
                "remove-unused-catalog-or-override",
                "declare-missing-catalog-entry",
                "fix-override-key",
            ],
            auto_fixable: false,
        },
    ),
    (
        Metric::UnlistedBinaries,
        FindingRemediation {
            actions: &["add-dependency", "ignore-binary"],
            auto_fixable: false,
        },
    ),
    (
        Metric::Policies,
        FindingRemediation {
            actions: &[
                "replace-banned-call",
                "remove-banned-dependency",
                "remove-banned-export",
            ],
            auto_fixable: false,
        },
    ),
    (
        Metric::ClientServerBoundaries,
        FindingRemediation {
            actions: &[
                "remove-server-env-from-client",
                "split-mixed-barrel",
                "move-code-to-server",
            ],
            auto_fixable: false,
        },
    ),
];

pub(crate) fn metric_remediation(metric: Metric) -> FindingRemediation {
    METRIC_REMEDIATIONS
        .iter()
        .find_map(|(candidate, remediation)| (*candidate == metric).then_some(*remediation))
        .expect("every Metric variant has a remediation entry")
}

pub(crate) const fn clone_family_remediation() -> FindingRemediation {
    FindingRemediation {
        actions: &["extract-shared-module", "deduplicate-code"],
        auto_fixable: false,
    }
}

pub(crate) const fn boundary_remediation(kind: BoundaryFindingKind) -> FindingRemediation {
    match kind {
        BoundaryFindingKind::ZoneRule => FindingRemediation {
            actions: &[
                "remove-disallowed-import",
                "move-file-to-allowed-zone",
                "update-boundary-rules",
            ],
            auto_fixable: false,
        },
        BoundaryFindingKind::ExternalPackage => FindingRemediation {
            actions: &["remove-disallowed-import", "update-boundary-rules"],
            auto_fixable: false,
        },
        BoundaryFindingKind::PublicFiles => FindingRemediation {
            actions: &["import-via-public-file", "remove-disallowed-import"],
            auto_fixable: false,
        },
        BoundaryFindingKind::UnzonedFile => FindingRemediation {
            actions: &["assign-file-to-zone", "update-boundary-zones"],
            auto_fixable: false,
        },
    }
}

pub(crate) const fn orphan_file_remediation(kind: OrphanFileKind) -> FindingRemediation {
    match kind {
        OrphanFileKind::Unreferenced => FindingRemediation {
            actions: &[
                "delete-orphan-file",
                "wire-into-entry-point",
                "add-entry-point",
            ],
            auto_fixable: false,
        },
        OrphanFileKind::TestOnly => FindingRemediation {
            actions: &[
                "delete-orphan-file",
                "move-to-test-source-set",
                "add-entry-point",
            ],
            auto_fixable: false,
        },
    }
}

pub(crate) const fn policy_remediation(kind: PolicyKind) -> FindingRemediation {
    let actions: &[&str] = match kind {
        PolicyKind::Structural(rule) => match rule {
            codeint_model::StructuralRule::MultipleTopLevelTypes => &["split-top-level-types"],
            codeint_model::StructuralRule::TypeFilenameMismatch => &["rename-file"],
            codeint_model::StructuralRule::NamespaceFolderMismatch => &["align-namespace"],
        },
        PolicyKind::BannedCall => &["replace-banned-call", "remove-banned-call"],
        PolicyKind::BannedDependency => &["remove-banned-dependency", "replace-banned-dependency"],
        PolicyKind::BannedExport => &["remove-banned-export", "rename-banned-export"],
    };
    FindingRemediation::manual(actions)
}

pub(crate) const fn external_metric_remediation() -> FindingRemediation {
    FindingRemediation {
        actions: &["review-plugin-finding"],
        auto_fixable: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_metric_has_remediation_actions() {
        for metric in Metric::ALL {
            assert!(!metric_remediation(metric).actions.is_empty());
        }
    }
}
