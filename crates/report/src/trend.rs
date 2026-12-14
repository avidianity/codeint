use std::collections::BTreeMap;

use codeint_config::{CalendarDay, TrendFormat};
use codeint_model::{Metric, SourceSet};
use serde::Serialize;

use crate::measurement::{CommitMeasurement, SourceSetMeasurement};
use crate::{Decimal, ReportError, TEST_GAP_TREND_NOTE};

mod markdown;
mod text;

pub struct TrendPoint {
    pub commit: String,
    pub committed_on: CalendarDay,
    pub measurement: CommitMeasurement,
}

#[derive(Debug, Serialize)]
pub struct TrendReport {
    commits: usize,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    metric_versions: BTreeMap<String, u32>,
    source_sets: SourceSetTrends,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    test_gap_note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mutation_gap_note: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    manifest_warnings: Vec<CommitManifestWarnings>,
}

#[derive(Debug, Serialize)]
struct CommitManifestWarnings {
    commit: String,
    warnings: Vec<String>,
}

#[derive(Debug, Default, Serialize)]
struct SourceSetTrends {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    production: Vec<TrendRow>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    test: Vec<TrendRow>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    generated: Vec<TrendRow>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    vendored: Vec<TrendRow>,
}

#[derive(Debug, Serialize)]
struct TrendRow {
    commit: String,
    committed_on: String,
    files: usize,
    erosion: Decimal,
    cognitive_complexity: Decimal,
    duplication: Decimal,
    verbosity: Decimal,
    #[serde(skip_serializing_if = "Option::is_none")]
    import_cycles: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unresolved_imports: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    file_size: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    function_size: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    package_cycles: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    client_server_boundaries: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hazards: Option<Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    policies: Option<Decimal>,
    #[serde(flatten)]
    external_metrics: BTreeMap<String, Decimal>,
}

pub(crate) struct TrendColumns {
    pub(crate) import_cycles: bool,
    pub(crate) unresolved_imports: bool,
    pub(crate) file_size: bool,
    pub(crate) function_size: bool,
    pub(crate) package_cycles: bool,
    pub(crate) client_server_boundaries: bool,
    pub(crate) hazards: bool,
    pub(crate) policies: bool,
    pub(crate) external_keys: Vec<String>,
}

impl TrendColumns {
    pub(crate) fn optional_headers(&self) -> Vec<(&'static str, &'static str)> {
        [
            (self.import_cycles, ("Cycles", "Import cycles")),
            (
                self.unresolved_imports,
                ("Unresolved", "Unresolved imports"),
            ),
            (self.file_size, ("File size", "File size")),
            (self.function_size, ("Function size", "Function size")),
            (self.package_cycles, ("Package cycles", "Package cycles")),
            (
                self.client_server_boundaries,
                ("Client-server", "Client-server boundaries"),
            ),
            (self.hazards, ("Hazards", "Hazards")),
            (self.policies, ("Policies", "Policies")),
        ]
        .into_iter()
        .filter_map(|(shown, headers)| shown.then_some(headers))
        .collect()
    }
}

impl TrendReport {
    pub fn of(points_oldest_first: Vec<TrendPoint>) -> TrendReport {
        TrendReport::of_with_notes(points_oldest_first, false, false)
    }

    pub fn of_with_test_gap_note(
        points_oldest_first: Vec<TrendPoint>,
        include_test_gap_note: bool,
    ) -> TrendReport {
        TrendReport::of_with_notes(points_oldest_first, include_test_gap_note, false)
    }

    pub fn of_with_notes(
        points_oldest_first: Vec<TrendPoint>,
        include_test_gap_note: bool,
        include_mutation_gap_note: bool,
    ) -> TrendReport {
        let commits = points_oldest_first.len();
        let mut source_sets = SourceSetTrends::default();
        let mut external_versions = BTreeMap::new();
        let mut manifest_warnings = Vec::new();
        for point in points_oldest_first {
            let committed_on = point.committed_on.to_string();
            if !point.measurement.manifest_warnings().is_empty() {
                manifest_warnings.push(CommitManifestWarnings {
                    commit: point.commit.clone(),
                    warnings: point.measurement.manifest_warnings().to_vec(),
                });
            }
            for (source_set, measured) in point.measurement.into_source_sets() {
                for (key, entry) in &measured.external_metrics {
                    external_versions.insert(key.clone(), entry.metric_version);
                }
                source_sets.rows_of(source_set).push(TrendRow::of(
                    &point.commit,
                    &committed_on,
                    &measured,
                ));
            }
        }
        source_sets.leave_out_source_sets_without_files();
        let metric_versions = trend_metric_versions(&source_sets, &external_versions);
        TrendReport {
            commits,
            metric_versions,
            source_sets,
            test_gap_note: include_test_gap_note.then(|| TEST_GAP_TREND_NOTE.to_owned()),
            mutation_gap_note: include_mutation_gap_note
                .then(|| crate::MUTATION_GAP_TREND_NOTE.to_owned()),
            manifest_warnings,
        }
    }

    fn columns(rows: &[TrendRow]) -> TrendColumns {
        let external_keys = rows
            .iter()
            .flat_map(|row| row.external_metrics.keys().cloned())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        TrendColumns {
            import_cycles: rows.iter().any(|row| row.import_cycles.is_some()),
            unresolved_imports: rows.iter().any(|row| row.unresolved_imports.is_some()),
            file_size: rows.iter().any(|row| row.file_size.is_some()),
            function_size: rows.iter().any(|row| row.function_size.is_some()),
            package_cycles: rows.iter().any(|row| row.package_cycles.is_some()),
            client_server_boundaries: rows
                .iter()
                .any(|row| row.client_server_boundaries.is_some()),
            hazards: rows.iter().any(|row| row.hazards.is_some()),
            policies: rows.iter().any(|row| row.policies.is_some()),
            external_keys,
        }
    }

    pub fn render(&self, format: TrendFormat) -> Result<String, ReportError> {
        if format == TrendFormat::Text {
            return Ok(text::render(self));
        }
        if format == TrendFormat::Markdown {
            return Ok(markdown::render(self));
        }
        if format == TrendFormat::Json {
            return crate::render_json(self);
        }
        crate::render_toon(self)
    }
}

impl SourceSetTrends {
    fn rows_of(&mut self, source_set: SourceSet) -> &mut Vec<TrendRow> {
        match source_set {
            SourceSet::Production => &mut self.production,
            SourceSet::Test => &mut self.test,
            SourceSet::Generated => &mut self.generated,
            SourceSet::Vendored => &mut self.vendored,
        }
    }

    fn leave_out_source_sets_without_files(&mut self) {
        for rows in [
            &mut self.production,
            &mut self.test,
            &mut self.generated,
            &mut self.vendored,
        ] {
            if rows.iter().all(|row| row.files == 0) {
                rows.clear();
            }
        }
    }

    fn named(&self) -> Vec<(&'static str, &[TrendRow])> {
        [
            ("Production", self.production.as_slice()),
            ("Test", self.test.as_slice()),
            ("Generated", self.generated.as_slice()),
            ("Vendored", self.vendored.as_slice()),
        ]
        .into_iter()
        .filter(|(_, rows)| !rows.is_empty())
        .collect()
    }
}

fn trend_metric_versions(
    source_sets: &SourceSetTrends,
    external_versions: &BTreeMap<String, u32>,
) -> BTreeMap<String, u32> {
    let mut versions = BTreeMap::new();
    let all_rows = source_sets.named();
    if all_rows.is_empty() {
        return versions;
    }
    for metric in [
        Metric::Erosion,
        Metric::CognitiveComplexity,
        Metric::Duplication,
        Metric::Verbosity,
    ] {
        versions.insert(metric.key().to_owned(), metric.version());
    }
    type TrendRowPredicate = fn(&TrendRow) -> bool;
    const OPTIONAL_TREND_METRICS: [(Metric, TrendRowPredicate); 8] = [
        (Metric::ImportCycles, |row| row.import_cycles.is_some()),
        (Metric::UnresolvedImports, |row| {
            row.unresolved_imports.is_some()
        }),
        (Metric::FileSize, |row| row.file_size.is_some()),
        (Metric::FunctionSize, |row| row.function_size.is_some()),
        (Metric::PackageCycles, |row| row.package_cycles.is_some()),
        (Metric::ClientServerBoundaries, |row| {
            row.client_server_boundaries.is_some()
        }),
        (Metric::Hazards, |row| row.hazards.is_some()),
        (Metric::Policies, |row| row.policies.is_some()),
    ];
    for (metric, is_present) in OPTIONAL_TREND_METRICS {
        if all_rows
            .iter()
            .flat_map(|(_, rows)| rows.iter())
            .any(is_present)
        {
            versions.insert(metric.key().to_owned(), metric.version());
        }
    }
    for (key, version) in external_versions {
        versions.insert(key.clone(), *version);
    }
    versions
}

impl TrendRow {
    fn of(commit: &str, committed_on: &str, measured: &SourceSetMeasurement) -> TrendRow {
        TrendRow {
            commit: commit.to_owned(),
            committed_on: committed_on.to_owned(),
            files: measured.files,
            erosion: Decimal::rounded(measured.erosion.ratio),
            cognitive_complexity: Decimal::rounded(measured.cognitive_complexity.ratio),
            duplication: Decimal::rounded(measured.duplication.ratio),
            verbosity: Decimal::rounded(measured.verbosity.ratio),
            import_cycles: measured
                .import_cycles
                .as_ref()
                .map(|cycles| Decimal::rounded(cycles.ratio)),
            unresolved_imports: measured
                .unresolved_imports
                .as_ref()
                .map(|unresolved| Decimal::rounded(unresolved.ratio)),
            file_size: measured
                .file_size
                .as_ref()
                .map(|file_size| Decimal::rounded(file_size.ratio)),
            function_size: measured
                .function_size
                .as_ref()
                .map(|function_size| Decimal::rounded(function_size.ratio)),
            package_cycles: measured
                .package_cycles
                .package_cycles
                .as_ref()
                .map(|package_cycles| Decimal::rounded(package_cycles.ratio)),
            client_server_boundaries: measured
                .extra_boundaries
                .client_server_boundaries
                .as_ref()
                .map(|boundaries| Decimal::rounded(boundaries.ratio)),
            hazards: measured
                .hazards
                .as_ref()
                .map(|hazards| Decimal::rounded(hazards.ratio)),
            policies: measured
                .policies
                .as_ref()
                .map(|policies| Decimal::rounded(policies.ratio)),
            external_metrics: measured
                .external_metrics
                .iter()
                .map(|(key, entry)| (key.clone(), Decimal::rounded(entry.measurement.ratio)))
                .collect(),
        }
    }

    fn metric_cells(&self, commit_cell: String, columns: &TrendColumns) -> Vec<String> {
        let mut cells = vec![
            commit_cell,
            self.committed_on.clone(),
            self.files.to_string(),
            self.erosion.0.to_string(),
            self.cognitive_complexity.0.to_string(),
            self.duplication.0.to_string(),
            self.verbosity.0.to_string(),
        ];
        for (shown, value) in [
            (columns.import_cycles, self.import_cycles),
            (columns.unresolved_imports, self.unresolved_imports),
            (columns.file_size, self.file_size),
            (columns.function_size, self.function_size),
            (columns.package_cycles, self.package_cycles),
            (
                columns.client_server_boundaries,
                self.client_server_boundaries,
            ),
            (columns.hazards, self.hazards),
            (columns.policies, self.policies),
        ] {
            if shown {
                cells.push(value.map_or_else(|| "-".to_owned(), |decimal| decimal.0.to_string()));
            }
        }
        for key in &columns.external_keys {
            let value = self
                .external_metrics
                .get(key)
                .map_or(0.0, |decimal| decimal.0);
            cells.push(value.to_string());
        }
        cells
    }
}
