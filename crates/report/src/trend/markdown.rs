use super::TrendReport;
use crate::markdown::{code, manifest_warning, prose, table};

const TITLE: &str = "# codeint trend";
const BASE_COLUMNS: [&str; 7] = [
    "Commit",
    "Committed on",
    "Files",
    "Erosion",
    "Cognitive complexity",
    "Duplication",
    "Verbosity",
];

pub(super) fn render(report: &TrendReport) -> String {
    let mut blocks = vec![TITLE.to_owned(), measured_sentence(report.commits)];
    if let Some(note) = &report.test_gap_note {
        blocks.push(prose(note));
    }
    if let Some(note) = &report.mutation_gap_note {
        blocks.push(prose(note));
    }
    for entry in &report.manifest_warnings {
        for warning in &entry.warnings {
            blocks.push(format!(
                "Commit {}: {}",
                entry.commit,
                manifest_warning(warning)
            ));
        }
    }
    for (name, rows) in report.source_sets.named() {
        let trend_columns = TrendReport::columns(rows);
        let mut columns: Vec<&str> = BASE_COLUMNS.to_vec();
        columns.extend(
            trend_columns
                .optional_headers()
                .into_iter()
                .map(|(_, header)| header),
        );
        columns.extend(trend_columns.external_keys.iter().map(String::as_str));
        blocks.push(format!("## {name}"));
        blocks.push(table(
            &columns,
            rows.iter()
                .map(|row| row.metric_cells(code(&row.commit), &trend_columns))
                .collect(),
        ));
    }
    blocks.join("\n\n")
}

fn measured_sentence(commits: usize) -> String {
    let noun = if commits == 1 { "commit" } else { "commits" };
    format!("codeint measured {commits} {noun} of the main line of HEAD, oldest first.")
}
