# How to build and render reports

## Summarize one snapshot with `Report`

```rust
use codeint_config::{Budgets, FindingsShown, ReportFormat};
use codeint_report::{MeasuredLanguage, Report};

let report = Report::summarize(
    vec![MeasuredLanguage {
        plugin: "typescript-javascript".to_owned(),
        model,
        reference_ranges,
        reference_range_note: None,
        has_imports: true,
        framework_profiles: Vec::new(),
        framework_profiles_by_package: std::collections::BTreeMap::new(),
    }],
    submodules,
    FindingsShown::default(),
    &Budgets::default(),
);
let text = report.render(ReportFormat::Toon)?;
if !report.over_budget().is_empty() {
    for failure in report.over_budget() {
        eprintln!("{failure}");
    }
}
```

- Pass one `MeasuredLanguage` per Language plugin that ran on the snapshot.
- `Report::summarize` splits the merged `CodeModel` by Source set, computes all Metrics per Source set, evaluates Dependency hygiene per Language plugin when manifests are present, and checks every `Budget`.
- Use `Report::summarize_with_options` with `ReportOptions::new(findings, budgets)` and `CommitMeasurement::of_languages` with `CommitMeasurementOptions::default()` (using struct-update syntax to set optional fields) to pass `DependenciesConfig` (including `dependencies.ignore`), `Boundaries`, external Metric plugins, `OwnershipOptions`, `ReportExtras` (`disabled_hazard_rules`, `file_diagnostics`, `scope_summaries`, `manifest_warnings`), and optional precomputed `orphan_files`, `dependency_hygiene`, `dependency_hygiene_by_language`, `precomputed_duplication`, and `precomputed_import_cycles` (used when `--package` or `new_file_budgets` evaluates full-repository relational context before attribution).
- When two or more Language plugins measure files, the report adds a `languages` section per plugin and omits Reference ranges on the combined totals.
  Duplication runs strictly within each Language plugin and aggregates per-language measurements into the repository total via `Duplication::merge`, avoiding cross-language token matches and duplicate computation ([ADR 0037](../../docs/adr/0037-metric-v2-duplication-and-boundaries.md)).
- Hazards is measured only over languages whose `LanguageFacts::has_hazard_rules` is `true` (on both numerator and denominator) and is omitted when no measured language has Hazard line rules; a Hazards Budget passes when Hazards is absent.
- When `MeasuredLanguage::has_imports` is `false`, TOON, JSON, and Markdown reports omit `import_cycles`, `orphan_files`, `boundaries`, and `dependencies` for that language and emit a one-line `import_metrics_note`, and SARIF emits no import Findings for files of that language.
- Repository totals and Budgets for `import_cycles`, `orphan_files`, `boundaries`, and `dependencies` (including Workspace package `import_cycles`) count only languages with `has_imports: true` on both sides of each ratio, and stay absent when no measured language has imports.
- `render` formats the report as `Toon`, `Text`, `Json`, `Sarif`, or `Markdown`.
- Every Metric section in `Report` and `DiffReport` (built-in Metrics, Dependency hygiene, and external Metric plugins) records its positive integer `metric_version`, and `TrendReport` records `metric_versions` for the Metrics in the trend.
- SARIF output emits one result per listed Finding and stores each Finding id in `partialFingerprints.codeintFindingId`.
  When overlapping or transitively related Clone groups form a Clone family across three or more locations, `duplication.clone_families` lists the Clone families worst-first by `duplicated_lines` in JSON, TOON, Markdown, and MCP, and SARIF emits one consolidated result per Clone family instead of duplicate results for its member Clone groups.
- When `DuplicationConfig::near_clones` is enabled via `ReportOptions::duplication` or `CommitMeasurementOptions::duplication`, near-clone `CloneGroupFinding` entries carry their `similarity` ratio (rendered as a percentage in Markdown and SARIF), `duplication.near_clones` records the active `min_similarity`, Duplication omits exact-clone Reference ranges, and Verbosity remains unaffected because it counts Flagged lines only.
- `over_budget` returns every `BudgetFailure` whose displayed ratio exceeds its configured `Budget`.
- `over_ratchet` returns every `RatchetFailure` recorded by `apply_ratchet`, `set_ratchet_note` sets the optional `ratchet_note` emitted on `--package` runs, and `failure_messages` combines `over_budget` and `over_ratchet`.
- `ratchet_metrics` returns every measured Metric's rounded ratio and `metric_version` for Ratchet checking or updating.
- Set `ReportOptions::baseline` to a loaded `codeint_config::Baseline` to leave out baselined Findings before ownership filtering and truncation; each Metric then records `baselined_findings`, the report records `baseline` (`path`, `hidden_findings`), and each Budget compares with the non-baselined ratio (measured ratio times the unhidden share of Finding weight), marking such failures `non_baselined`.
- `baseline_metrics` returns each measured Metric's `metric_version` and `FindingAnchor` entries of its listed Findings; build the report with `FindingsShown::All`, no ownership filter, and no Baseline before passing them to `Baseline::update`.
- Duplication Findings carry anchors for hashed clone line occurrences.
  The report hides a Clone group when all its lines are covered, and scales its Budget by the share of unique clone lines still uncovered.
- `render_baseline_update(&summary, format)` prints the `codeint baseline update` summary as `text`, `toon`, or `json`.
- `StateCheckReport::from_comparison(base, head, ratchet_path, baseline_path, comparison)` builds the `codeint state check` report (`STATE_CHECK_SCHEMA_VERSION == 1`), renders `toon`, `text`, or `json` via `render(StateCheckFormat)`, exposes `failure_messages()`, and validates against `ReportSchemaKind::StateCheck` (`schema/reports/state-check.schema.json`).

## Measure one commit with `CommitMeasurement`

```rust
use codeint_report::CommitMeasurement;

let measurement = CommitMeasurement::of(model);
```

- `CommitMeasurement::of` splits the `CodeModel` by Source set and records the ratios, numerators, and worst-first Findings for all four Metrics.
- `CommitMeasurement` derives `Serialize` and `Deserialize`, so callers can cache it per commit in `codeint_git::ResultCache`.
- Apply `with_new_file_test_gap` only to the uncached subset measurement passed as `DiffReportOptions::new_files`.
- Pass `CommitMeasurement` values into `DiffReport::compare` or `TrendReport::of`.

## Compare two snapshots with `DiffReport`

```rust
use codeint_config::{Budgets, FindingsShown, RegressionLimits, ReportFormat};
use codeint_report::{BaseCommit, CommitMeasurement, DiffReport, Head};

let diff = DiffReport::compare(
    BaseCommit {
        git_ref: "main".to_owned(),
        merge_base: merge_base_id.to_string(),
    },
    Head::WorkingTree,
    CommitMeasurement::of(base_model),
    CommitMeasurement::of(head_model),
    FindingsShown::default(),
    &Budgets::default(),
    &RegressionLimits::default(),
);
let text = diff.render(ReportFormat::Markdown)?;
for message in diff.failure_messages() {
    eprintln!("{message}");
}
```

- Use `Head::WorkingTree` when comparing against the working tree, or `Head::Commit(HeadCommit { git_ref, commit })` when comparing two commits.
- `DiffReport::compare` matches Findings by occurrence-free content hash and surrounding-line context anchors (falling back to exact id for id-only entries) to classify each one as `new`, `resolved`, or `unchanged`, and keeps re-keyed Duplication Clone groups unchanged when all their clone lines were already covered on base.
- Set `DiffReportOptions::renames` (`old_path -> new_path`) to match pre-existing Findings across renamed files, remap `base_file_numerators` for `per_file` Regression checks, and keep v1 and v2 Baseline entries hidden on renamed files.
- Set `DiffReportOptions::test_removals` to the `ReviewedTestRemovals` of the run; every format lists the accepted and the unmatched entries, Markdown output lists them first, and neither list fails the diff.
- `failure_messages` returns every `BudgetFailure` on the head side (comparing against the non-baselined head ratio when `DiffReportOptions::baseline` is set, with `DiffReport::head_baseline_metrics` supplying head Metric versions for mismatch checks), followed by every `NewFileBudgetFailure` evaluated from `DiffReportOptions::new_files` against `DiffReportOptions::new_file_budgets`, followed by every `RatchetFailure` recorded by `apply_ratchet`, followed by every `Regression` that exceeds `RegressionLimits` (`ratio_rise`, direct `numerator_rise` rounded to four decimal places, `new_findings` on Metrics configured with `any_new_finding`, which is the default for Import cycles, Boundaries, Orphan files, Hazards, and Dependency hygiene, and per-file `per_file_numerator_rise` / `per_file_new_findings` for each path in `DiffReportOptions::changed_files` when `RegressionLimits::per_file` is `true`).
- `render` formats the diff as `Toon`, `Text`, `Json`, `Sarif` (new Findings only, plus `runs[0].properties.newFileBudgetFailures`, `runs[0].properties.ratchetFailures`, `runs[0].properties.perFileRegressions`, `runs[0].properties.acceptedTestRemovals`, and `runs[0].properties.unmatchedTestRemovals` when present), or `Markdown` (including `## Accepted test removals`, `## Accepted test removal entries that match no removal`, `## Over New-file Budget`, `## Over Ratchet`, and `## Regressions` when present).

## Summarize history with `TrendReport`

```rust
use codeint_config::{CalendarDay, TrendFormat};
use codeint_report::{CommitMeasurement, TrendPoint, TrendReport};

let trend = TrendReport::of(vec![TrendPoint {
    commit: commit_id.to_string(),
    committed_on: CalendarDay::from_unix_seconds(timestamp),
    measurement: CommitMeasurement::of(model),
}]);
let text = trend.render(TrendFormat::Toon)?;
```

- Pass `TrendPoint` values oldest first.
- `TrendReport::of` records the four Metric ratios per Source set across commits and omits Source sets that have zero files in every commit.
- `render` formats the trend as `Toon`, `Text`, `Json`, or `Markdown`.

## Re-render a saved JSON report with `SavedReport`

```rust
use codeint_config::ReportRenderFormat;
use codeint_report::SavedReport;

let saved = SavedReport::from_json(&json_text)?;
let sarif = saved.render(ReportRenderFormat::Sarif)?;
```

- `SavedReport::from_json` accepts JSON produced by `Report::render(ReportFormat::Json)` or `DiffReport::render(ReportFormat::Json)`, preserving `metric_version` values (and defaulting missing `metric_version` fields in older saved reports to `1`).
- It rejects malformed JSON, non-object JSON, unsupported schema versions, and unrecognized payloads with `SavedReportError`.
- `render` formats the saved report as `Toon`, `Json`, `Sarif`, `Markdown`, or `Text` without re-running analysis.
- Call `with_show_all(true)` before `render(ReportRenderFormat::Text)` to match `codeint check --all --format text` and `codeint diff --all --format text` (listing every Finding, passing Workspace packages, and resolved diff Findings).
- `SavedReport::diff_base_merge_base` and `SavedReport::diff_head_commit` expose `DiffReport::base_merge_base` and `DiffReport::head_commit` when the saved report is a diff.
- `SavedReport::check_run_plan(&CheckRunRequestOptions { .. })` builds a `CheckRunPlan` (`create`, `updates`, `final_conclusion`) with annotations batched at 50 per request for Findings whose primary or related location overlaps `changed_lines`, a summary within 65,535 UTF-8 bytes that lists used and unmatched accepted test removals before gate failures and the remaining and capped Findings, a title that counts the used ones, and `as_requests()` returning the serialized `POST`/`PATCH` sequence.

## Render any serializable value as TOON with `render_toon`

```rust
use codeint_report::render_toon;

let toon = render_toon(&payload)?;
```

- `render_toon` serializes any `serde::Serialize` value as TOON and returns `Result<String, ReportError>`.

## Export and validate report JSON Schemas

```rust
use codeint_report::{
    ReportSchemaKind, all_report_schemas, report_schema, schema_for,
    validate_json_against_schema, validate_report_json,
};

let check_schema = report_schema();
let diff_schema = schema_for(ReportSchemaKind::Diff);
for (kind, text) in all_report_schemas() {
    let _path = kind.relative_path();
    let _json = text;
}
validate_report_json(ReportSchemaKind::Check, &check_json_value)?;
validate_json_against_schema(&check_json_value, &parsed_schema_value)?;
```

- `report_schema` returns the `codeint check --format json` JSON Schema (published at `schema/codeint-report.schema.json`).
- `schema_for` and `all_report_schemas` export the JSON Schema for every programmatic CLI JSON payload (`ReportSchemaKind::ALL`), mapped to `schema/codeint-report.schema.json` and `schema/reports/*.schema.json`.
- `validate_report_json` validates a parsed `serde_json::Value` against the built-in schema for a `ReportSchemaKind`, and `validate_json_against_schema` validates a value against an explicit parsed JSON Schema object or boolean.
