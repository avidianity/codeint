use serde::Serialize;

use codeint_config::AcceptedTestRemoval;
use codeint_model::Metric;

use crate::sarif::{ResultCategory, SarifLog, SarifResultEntry};
use crate::{DiffReport, Report, ReportError};

#[cfg(test)]
mod tests;

#[derive(Debug, Serialize)]
pub(crate) struct CodeClimateIssue {
    description: String,
    check_name: String,
    fingerprint: String,
    severity: &'static str,
    location: CodeClimateLocation,
}

#[derive(Debug, Serialize)]
struct CodeClimateLocation {
    path: String,
    lines: CodeClimateLines,
}

#[derive(Debug, Serialize)]
struct CodeClimateLines {
    begin: u32,
}

pub(crate) fn render_check(report: &Report) -> Result<String, ReportError> {
    render_sarif(&SarifLog::new(report))
}

pub(crate) fn render_diff(diff: &DiffReport) -> Result<String, ReportError> {
    let mut issues = issues_from_sarif(&diff.new_findings_as_sarif());
    for (heading, key, removals) in diff.test_removals().sections() {
        issues.extend(removals.iter().enumerate().map(|(index, removal)| {
            let earlier = &removals[..index];
            let repeats = earlier.iter().filter(|other| *other == removal).count();
            issue_from_test_removal(heading, key, removal, repeats)
        }));
    }
    render_issues(&issues)
}

fn render_sarif(log: &SarifLog) -> Result<String, ReportError> {
    render_issues(&issues_from_sarif(log))
}

fn render_issues(issues: &[CodeClimateIssue]) -> Result<String, ReportError> {
    serde_json::to_string_pretty(issues).map_err(ReportError::Codeclimate)
}

fn issue_from_test_removal(
    heading: &str,
    key: &str,
    removal: &AcceptedTestRemoval,
    repeats: usize,
) -> CodeClimateIssue {
    let description = format!("{heading}: {removal}");
    let check_name = format!("codeint/{key}");
    let identity = match repeats {
        0 => description.clone(),
        repeats => format!("{description} (repeat {repeats})"),
    };
    CodeClimateIssue {
        fingerprint: fingerprint_for("", &check_name, &removal.path, 1, &identity),
        description,
        check_name,
        severity: "info",
        location: CodeClimateLocation {
            path: removal.path.clone(),
            lines: CodeClimateLines { begin: 1 },
        },
    }
}

pub(crate) fn issues_from_sarif(log: &SarifLog) -> Vec<CodeClimateIssue> {
    log.result_entries().map(issue_from_entry).collect()
}

fn issue_from_entry(entry: SarifResultEntry<'_>) -> CodeClimateIssue {
    let check_name = check_name_for(entry.category, entry.rule_id);
    let fingerprint = fingerprint_for(
        entry.finding_id,
        &check_name,
        entry.path,
        entry.start_line,
        entry.message,
    );
    CodeClimateIssue {
        description: entry.message.to_owned(),
        check_name,
        fingerprint,
        severity: severity_for(entry.category),
        location: CodeClimateLocation {
            path: entry.path.to_owned(),
            lines: CodeClimateLines {
                begin: entry.start_line.max(1),
            },
        },
    }
}

fn check_name_for(category: ResultCategory, rule_id: &str) -> String {
    match category {
        ResultCategory::Hazard => format!("codeint/hazards/{rule_id}"),
        ResultCategory::Metric(_) | ResultCategory::External => format!("codeint/{rule_id}"),
    }
}

fn severity_for(category: ResultCategory) -> &'static str {
    match category {
        ResultCategory::Hazard => "critical",
        ResultCategory::Metric(
            Metric::Boundaries
            | Metric::ClientServerBoundaries
            | Metric::ImportCycles
            | Metric::UnresolvedImports
            | Metric::PackageCycles
            | Metric::UnlistedDependencies
            | Metric::DevInProductionDependencies
            | Metric::Policies
            | Metric::UnlistedBinaries,
        ) => "major",
        ResultCategory::Metric(
            Metric::Verbosity
            | Metric::OrphanFiles
            | Metric::UnusedDependencies
            | Metric::UnusedOptionalDependencies
            | Metric::DependencyCatalogsAndOverrides,
        ) => "info",
        ResultCategory::Metric(_) | ResultCategory::External => "minor",
    }
}

fn fingerprint_for(
    finding_id: &str,
    check_name: &str,
    path: &str,
    line: u32,
    description: &str,
) -> String {
    if !finding_id.is_empty() {
        return finding_id.to_owned();
    }
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for part in [check_name, path, &line.to_string(), description] {
        for byte in part.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash ^= 0xff;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}
