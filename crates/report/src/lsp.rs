use codeint_model::{Metric, SuppressionKind};

use crate::Report;
use crate::sarif::{FindingLocation, ResultCategory, SarifLevel, SarifLog, SarifLspEntry};
use crate::schema::built_in_metric_descriptor;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LspSeverity {
    Error,
    Warning,
    Information,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LspSuppressionTarget {
    pub kind: SuppressionKind,
    pub target: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LspFinding {
    pub path: String,
    pub start_line: u32,
    pub end_line: u32,
    pub severity: LspSeverity,
    pub code: String,
    pub metric_name: String,
    pub metric_description: String,
    pub metric_help: String,
    pub reference_anchor: String,
    pub message: String,
    pub suppression: Option<LspSuppressionTarget>,
}

impl Report {
    pub fn lsp_findings(&self) -> Vec<LspFinding> {
        let sarif = SarifLog::new(self);
        let mut out = Vec::new();
        for entry in sarif.lsp_entries() {
            let metadata = finding_metadata(&entry);
            let severity = map_severity(entry.level);
            let include_related = matches!(
                entry.category,
                ResultCategory::Metric(
                    Metric::Duplication | Metric::ImportCycles | Metric::PackageCycles
                )
            );
            push_finding(&mut out, &entry.primary, severity, &entry, &metadata);
            if include_related {
                for location in &entry.related {
                    push_finding(&mut out, location, severity, &entry, &metadata);
                }
            }
        }
        out
    }
}

struct FindingMetadata {
    metric_name: String,
    metric_description: String,
    metric_help: String,
    reference_anchor: String,
    suppression: Option<LspSuppressionTarget>,
}

fn push_finding(
    out: &mut Vec<LspFinding>,
    location: &FindingLocation,
    severity: LspSeverity,
    entry: &SarifLspEntry<'_>,
    metadata: &FindingMetadata,
) {
    out.push(LspFinding {
        path: location.path.clone(),
        start_line: location.start_line,
        end_line: location.end_line,
        severity,
        code: entry.rule_id.to_owned(),
        metric_name: metadata.metric_name.clone(),
        metric_description: metadata.metric_description.clone(),
        metric_help: metadata.metric_help.clone(),
        reference_anchor: metadata.reference_anchor.clone(),
        message: entry.message.to_owned(),
        suppression: metadata.suppression.clone(),
    });
}

fn map_severity(level: SarifLevel) -> LspSeverity {
    match level {
        SarifLevel::Error => LspSeverity::Error,
        SarifLevel::Warning | SarifLevel::Note => LspSeverity::Warning,
    }
}

fn finding_metadata(entry: &SarifLspEntry<'_>) -> FindingMetadata {
    match entry.category {
        ResultCategory::Metric(metric) => {
            let descriptor = built_in_metric_descriptor(metric);
            FindingMetadata {
                metric_name: descriptor.name.to_owned(),
                metric_description: descriptor.full_description.to_owned(),
                metric_help: descriptor.help.to_owned(),
                reference_anchor: reference_anchor_for_metric(metric).to_owned(),
                suppression: Some(suppression_for_metric(metric, entry.message)),
            }
        }
        ResultCategory::Hazard => {
            let descriptor = built_in_metric_descriptor(Metric::Hazards);
            FindingMetadata {
                metric_name: format!("Hazards ({})", entry.rule_id),
                metric_description: descriptor.full_description.to_owned(),
                metric_help: descriptor.help.to_owned(),
                reference_anchor: "docs/reference.md#hazards".to_owned(),
                suppression: Some(LspSuppressionTarget {
                    kind: SuppressionKind::NextLine,
                    target: entry.rule_id.to_owned(),
                }),
            }
        }
        ResultCategory::External if entry.rule_id == "stale_suppression" => FindingMetadata {
            metric_name: "Inline suppressions".to_owned(),
            metric_description: entry.rule_description.to_owned(),
            metric_help: entry.rule_help.to_owned(),
            reference_anchor: "docs/reference.md#inline-suppressions".to_owned(),
            suppression: None,
        },
        ResultCategory::External => FindingMetadata {
            metric_name: entry.rule_name.to_owned(),
            metric_description: entry.rule_description.to_owned(),
            metric_help: entry.rule_help.to_owned(),
            reference_anchor: "docs/reference.md#plugins".to_owned(),
            suppression: Some(LspSuppressionTarget {
                kind: SuppressionKind::NextLine,
                target: entry.rule_id.to_owned(),
            }),
        },
    }
}

const METRIC_REFERENCE_ANCHORS: [(Metric, &str); Metric::ALL.len()] = [
    (Metric::Erosion, "docs/reference.md#budgets"),
    (Metric::CognitiveComplexity, "docs/reference.md#budgets"),
    (Metric::Duplication, "docs/reference.md#duplication"),
    (Metric::Verbosity, "docs/reference.md#budgets"),
    (Metric::ImportCycles, "docs/reference.md#budgets"),
    (Metric::Boundaries, "docs/reference.md#boundaries"),
    (Metric::OrphanFiles, "docs/reference.md#orphan-files"),
    (Metric::TestGap, "docs/reference.md#test-gap"),
    (Metric::MutationGap, "docs/reference.md#mutation-gap"),
    (Metric::FileSize, "docs/reference.md#file-size"),
    (Metric::FunctionSize, "docs/reference.md#function-size"),
    (Metric::PackageCycles, "docs/reference.md#package-cycles"),
    (Metric::Hazards, "docs/reference.md#hazards"),
    (Metric::UnusedDependencies, "docs/reference.md#dependencies"),
    (
        Metric::UnlistedDependencies,
        "docs/reference.md#dependencies",
    ),
    (
        Metric::DevInProductionDependencies,
        "docs/reference.md#dependencies",
    ),
    (Metric::UnusedExports, "docs/reference.md#unused-exports"),
    (Metric::Policies, "docs/reference.md#policies"),
    (Metric::ExportHygiene, "docs/reference.md#export-hygiene"),
    (
        Metric::TypeOnlyDependencies,
        "docs/reference.md#dependencies",
    ),
    (
        Metric::TestOnlyDependencies,
        "docs/reference.md#dependencies",
    ),
    (
        Metric::UnusedOptionalDependencies,
        "docs/reference.md#dependencies",
    ),
    (Metric::UnusedMembers, "docs/reference.md#unused-members"),
    (
        Metric::DependencyCatalogsAndOverrides,
        "docs/reference.md#dependencies",
    ),
    (Metric::UnlistedBinaries, "docs/reference.md#dependencies"),
    (Metric::Crap, "docs/reference.md#crap"),
    (
        Metric::UnresolvedImports,
        "docs/reference.md#unresolved-imports",
    ),
    (
        Metric::ClientServerBoundaries,
        "docs/reference.md#client-server-boundaries",
    ),
];

fn reference_anchor_for_metric(metric: Metric) -> &'static str {
    let (expected_metric, anchor) = METRIC_REFERENCE_ANCHORS[metric.index()];
    debug_assert_eq!(expected_metric, metric);
    anchor
}

fn suppression_for_metric(metric: Metric, message: &str) -> LspSuppressionTarget {
    match metric {
        Metric::Verbosity => {
            let target = extract_flagged_line_rule(message)
                .unwrap_or_else(|| metric.key())
                .to_owned();
            LspSuppressionTarget {
                kind: SuppressionKind::NextLine,
                target,
            }
        }
        Metric::Erosion
        | Metric::CognitiveComplexity
        | Metric::Duplication
        | Metric::FunctionSize
        | Metric::TestGap
        | Metric::MutationGap
        | Metric::Crap
        | Metric::UnusedExports
        | Metric::UnusedMembers
        | Metric::Hazards
        | Metric::Policies
        | Metric::ExportHygiene => LspSuppressionTarget {
            kind: SuppressionKind::NextLine,
            target: metric.key().to_owned(),
        },
        Metric::FileSize
        | Metric::OrphanFiles
        | Metric::Boundaries
        | Metric::ClientServerBoundaries
        | Metric::ImportCycles
        | Metric::UnresolvedImports
        | Metric::PackageCycles
        | Metric::UnusedDependencies
        | Metric::UnlistedDependencies
        | Metric::DevInProductionDependencies
        | Metric::TypeOnlyDependencies
        | Metric::TestOnlyDependencies
        | Metric::UnusedOptionalDependencies
        | Metric::DependencyCatalogsAndOverrides
        | Metric::UnlistedBinaries => LspSuppressionTarget {
            kind: SuppressionKind::File,
            target: metric.key().to_owned(),
        },
    }
}

fn extract_flagged_line_rule(message: &str) -> Option<&str> {
    let rest = message.strip_prefix("Flagged line: rule ")?;
    let rule = rest.strip_suffix('.').unwrap_or(rest).trim();
    (!rule.is_empty()).then_some(rule)
}
