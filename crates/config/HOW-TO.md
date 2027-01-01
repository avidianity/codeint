# How to read the configuration

## Read the configuration file

```rust
use codeint_config::read_configuration;

let repository = Repository::discover(&folder)?;
let configuration = read_configuration(repository.root())?;
```

- `read_configuration` reads `codeint.json`, `codeint.jsonc`, `codeint.toml`, `codeint.yaml`, `codeint.yml`, `.codeint/config.json`, `.codeint/config.jsonc`, `.codeint/config.toml`, `.codeint/config.yaml`, or `.codeint/config.yml` at the root of the repository, so pass the root of the working tree, never the folder the user named.
  JSON and JSONC files accept JSONC syntax (`//` line comments, `/* ... */` block comments, and trailing commas before `}` or `]`); TOML is parsed with `toml` and YAML with `serde-saphyr` under strict static-config rules (empty or comment-only files resolve to defaults; non-mapping roots, duplicate keys, multi-document YAML, non-string YAML keys, YAML anchors/aliases/merge keys, non-finite floats, and TOML date-time values fail with exit code 2).
  Having more than one of those ten files present fails with `ConfigurationFileError::AmbiguousConfigFiles` (exit code 2) naming every conflicting file.
  Leading schema comment directives (`#:schema <url>` in TOML and `# yaml-language-server: $schema=<url>` in YAML) and top-level `$schema` keys are both recognized for version checks and `rewrite_schema_tag`; conflicting URLs between them fail with `ConfigurationFileError::ConflictingSchemaDirectives` (exit code 2).
- `read_resolved_configuration` runs the same merge pipeline with `ConfigOverrides` and returns both the merged `Configuration` and per-field `ResolvedSetting` entries with `ConfigProvenance` (`default`, `file`, or `cli`).
- `configuration.format` holds the configured `OutputFormat` (`Toon` by default, or `Text`, `Json`, `Sarif`, `Markdown`, `Codeclimate`), used as the fallback when CLI `--format` is omitted on `check`, `diff`, `trend`, `report`, `impact`, `trace`, `churn`, and `coupling`.
- `Command::{Check, Diff, Trend, Impact, Trace, Churn, Coupling}` carry `format: Option<...>` so callers distinguish an explicit CLI `--format` override from an omitted flag.
- `Command::Report` carries `mode: ReportMode`: `ReportMode::Render { all, format }` for standard re-rendering, or `ReportMode::CheckRun(CheckRunConfig)` when `--check-run` (offline preview, `publish: None`) or `--publish-check-run` (`publish: Some(CheckRunPublishConfig)`) is passed.
  `CheckRunConfig` resolves `GITHUB_SHA` (`head_sha`) and `GITHUB_BASE_REF` (`env_base_ref`), while `CheckRunPublishConfig` holds `repository` (`GITHUB_REPOSITORY`), `api_url` (`GITHUB_API_URL`), `token` (`GITHUB_TOKEN`, then `GH_TOKEN`, redacted in `Debug`), and curl timeouts strictly inside `crates/config`.
- It returns `Configuration::default()` when no configuration file is present; codeint runs with defaults.
- Every other failure is a `ConfigurationFileError`, which stops the run with exit code 2.
  Its message names the key with its path, such as `source_sets.test[1]`, and the expected JSON type.
- Only this crate reads the repository configuration file; every other crate receives the typed `Configuration`.
- `codeint diff` reads the configuration file of the working tree once and measures both the merge-base and the working tree with it, so a comparison shows changes in the code, not in the configuration.
  Never measure with a configuration file from a commit; only the `loosened_checks` rule and `diff_checks.accepted_test_removals` compare the configuration of the two revisions.
- `parse_configuration_files` parses configuration entries read from a Git commit or working-tree revision (returning `Configuration::default()` for an empty slice and `ConfigurationFileError::AmbiguousConfigFiles` when more than one configuration file is present) so `codeint state check` resolves each revision's own `ratchet.path`.

## Apply Source set overrides

```rust
use codeint_model::settle_source_set;

let mut model = plugins[0].lower(&path, text, None)?;
model.source_set = configuration
    .source_set_overrides
    .source_set(&path, settle_source_set(&path, text, model.source_set));
```

- Apply the overrides once per lowered file, last, on the Source set that the Language plugin and the core rules settled.
  An override wins over every rule.
- `source_set` returns the settled Source set unchanged when no override glob matches the path.
- Globs match the repository-relative path with forward slashes: `*` matches within one folder, `**` matches across folders.
- When globs of several Source sets match one file, the first of Vendored, Generated, Test, and Production wins.

## Read Budgets

```rust
use codeint_model::{Metric, SourceSet};

if let Some(budget) = configuration.budgets.budget(SourceSet::Production, Metric::Erosion) {
    let passes = budget.admits(displayed_ratio);
}
```

- `budget` returns `None` when the configuration file sets no Budget for that Metric in that Source set; that Metric then never fails.
- `production_test_gap` reads `budgets.production.test_gap` as `Option<f64>`, and `budget_for_key(SourceSet::Production, "test_gap")` returns the corresponding `Option<Budget>`.
- Setting `orphan_files` under `budgets.test`, `budgets.generated`, or `budgets.vendored` fails with `ConfigurationFileError::MetricBudgetOutsideProduction` (exit code 2), and setting `orphan_files` under `regression_limits.test`, `regression_limits.generated`, or `regression_limits.vendored` fails with `ConfigurationFileError::MetricRegressionLimitOutsideProduction` (exit code 2), because Orphan files applies to the Production Source set only.
- Setting `test_gap` under `budgets.test`, `budgets.generated`, or `budgets.vendored` fails with `ConfigurationFileError::TestGapBudgetOutsideProduction` (exit code 2), because Test gap covers only the Production Source set.
- Setting `test_gap` under `regression_limits` (top-level or under any Source set) fails with `ConfigurationFileError::TestGapRegressionLimit` (exit code 2), because Test gap has no Regression check.
- `dependency_budget` reads top-level Dependency hygiene Budgets (`unused_dependencies`, `unlisted_dependencies`, `dev_in_production_dependencies`, `type_only_dependencies`, `test_only_dependencies`, and `unused_optional_dependencies`).
- Unscoped Budgets apply to the total of every Language plugin; `budgets.languages.<plugin>` (`language_budget`, `language_budget_for_key`, `language_dependency_budget`) and `new_file_budgets.languages.<plugin>` scope Budgets to one Language plugin ([ADR 0052](../../docs/adr/0052-language-scoped-budgets-and-dependencies.md)).
- `regression_limits.languages.<plugin>` (`language_limit`, `language_limit_for_key`, `language_dependency_limit`) scopes Regression limits to one Language plugin, returning `Option<RegressionLimit>` (`Some` only for explicitly configured Metrics).
- `dependencies.languages.<plugin>` (`is_enabled_for_language`, `is_ignored_for_language`, `ignored_for_language`) lets a repository disable Dependency hygiene or extend `dependencies.ignore` for one Language plugin; `Configuration::validate_scoped_languages` rejects unknown plugin names across all four `languages` maps with exit code 2.
- A Budget is a ratio from 0 to 1; the shape check rejects any other number with exit code 2.
- `admits` passes a ratio equal to the Budget.
  Pass the ratio rounded as the report shows it, so that a ratio the user sees as equal to its Budget passes.
- `configuration.new_file_budgets` uses the same `Budgets` type for per-Source-set ceilings enforced on newly added files in `codeint diff`.
  It rejects repository-wide Dependency hygiene keys, unknown keys, and Production-only keys (`orphan_files`, `test_gap`) outside `production` with exit code 2, and `is_empty()` returns `true` when unset.

## Read Regression limits

```rust
use codeint_config::NewFindingsRule;
use codeint_model::{Metric, SourceSet};

let limit = configuration
    .regression_limits
    .limit(SourceSet::Production, Metric::Erosion);
let rise_passes = limit.ratio_rise.admits(displayed_head_ratio_minus_displayed_base_ratio);
let any_new_finding_fails = limit.new_findings == NewFindingsRule::AnyNewFinding;
```

- `limit` always returns a `RegressionLimit`; without a setting it uses `RegressionLimit::default_for(metric)` (`NewFindingsRule::NumeratorRise` for Erosion, Cognitive complexity, Duplication, Verbosity, and external Metrics; `NewFindingsRule::AnyNewFinding` for Import cycles, Boundaries, Orphan files, Hazards, and Dependency hygiene).
- The configuration file sets a limit under `regression_limits.{metric}` for every Source set, and under `regression_limits.{source_set}.{metric}` for one Source set.
  `limit` settles each of `ratio_rise` and `new_findings` on its own: the Source set setting wins, then the Metric setting, then the default.
- `RatioRise::DEFAULT` is 0.01, and `admits` passes a rise equal to the limit.
  Round the difference of the two displayed ratios to four places before you pass it, because the plain floating-point difference of 0.0142 and 0.0042 is above 0.01.
- `NewFindingsRule::AnyNewFinding` fails on any new Finding or numerator rise; `NewFindingsRule::NumeratorRise` fails whenever the numerator rises (rounded to four decimal places), so a Finding that only moves passes; `NewFindingsRule::Never` never fails on new Findings or numerator rises, so only `ratio_rise` can still make a Regression.
  In the configuration file the canonical values are `any_new_finding`, `numerator_rise`, and `never`, and `numerator_rise_with_new_findings` is accepted as a deprecated alias for `numerator_rise`.
- `regression_limits.per_file()` defaults to `false`; when `true`, `codeint diff` also compares file-level Metric numerators and Findings for every modified file and fails if any modified file worsens (respecting `NewFindingsRule::Never`).

## Limit each Language plugin to its folders

```rust
let names: Vec<&str> = plugins.iter().map(|plugin| plugin.name).collect();
let coverage = configuration.languages.coverage_of(&names)?;
if !coverage[index].covers(&path) {
    continue;
}
```

- `coverage_of` takes the name of every Language plugin of the run and returns one `LanguageCoverage` per name, in the same order.
- It fails with `ConfigurationFileError::UnknownLanguagePlugin` when an entry of `languages` names a plugin outside that list; the message names the plugin, its key, and the known plugins.
- Without the `languages` key, every `LanguageCoverage` covers the whole repository.
  With it, a Language plugin covers only what its entries include; a plugin without an entry covers nothing.
- An entry covers a file when an `include` glob matches the file or a folder above it, and no `exclude` glob of that entry does.
  So `packages/web` covers every file below that folder.
- Several entries for one plugin add up: the plugin covers what any of its entries covers.
- Call `covers` before reading a file; a file that its Language plugin does not cover is not measured and not listed.

## Declare external Language plugins

```rust
for declaration in &configuration.plugins {
    let hex = declaration.sha256.to_hex();
}
```

- Each entry of `plugins` in the configuration file requires `name`, `sha256`, and either `path` or `url` (mutually exclusive).
- A missing `sha256` fails the shape check with `ConfigurationFileError::MissingKey` (exit code 2).
- A `sha256` that is not 64 hexadecimal characters fails with `ConfigurationFileError::InvalidSha256` (exit code 2).
- A `url` that does not use `https://` fails with `ConfigurationFileError::NonHttpsPluginUrl` (exit code 2).
- `plugins` is empty by default and omitted when serialized as empty, so `codeint init` leaves it out.

## Configure Duplication detection

- `configuration.duplication.near_clones` is `false` by default, keeping exact Clone groups as the default behavior.
- `configuration.duplication.min_similarity` is a validated `MinSimilarity` in `(0.0, 1.0]`, defaulting to `0.85`.
- Any `min_similarity` outside `(0.0, 1.0]` fails `read_configuration` with `ConfigurationFileError::OutOfExclusiveMinRange` (exit code 2).
- `min_tokens` (`75` by default), `min_lines` (`1` by default), and `min_occurrences` (`2` by default) configure minimum Clone group size and repetition; `normalization` defaults to `DuplicationNormalization::Structural` (`preserve_literals` and `strict` are opt-in).
- `ignore` holds repository-relative globs excluded from Duplication only (`configuration.duplication.is_ignored(&path)`), rejecting empty entries with `ConfigurationFileError::EmptyDuplicationIgnore`.
- `accepted_clones` pairs a 16-character hexadecimal Clone group `id` with its reviewed `instances` count (>= 2) and optional `reason`, rejecting malformed or duplicate ids with `ConfigurationFileError::InvalidAcceptedCloneId` or `DuplicateAcceptedCloneId`.

## Read accepted test removals

- `configuration.diff_checks.accepted_test_removals` is a list of `AcceptedTestRemoval` values and is empty by default.
- Each entry holds the repository-relative `path` of a Test file, the exact `test_cases` and `assertions` counts, which are 0 by default, and a required `reason`.
- A path that `RepoPath` rejects, such as an absolute path or `./tests/a.test.ts`, two counts of 0, and a reason without a letter or digit fail `read_configuration` with `ConfigurationFileError::InvalidAcceptedTestRemoval` (exit code 2), which names the key.
- A count outside 0 to 1,000,000 fails with `ConfigurationFileError::OutOfRange`.
- Parsing turns each run of white space in a reason into one space.
- `Display` writes one entry as one line of plain text for text output, Code Climate, and the check run summary, and escapes control and direction characters.
- `escape_disguises` applies the same escapes to one text, for output that formats the path and the reason itself, such as Markdown.
- The configuration text that keys the result cache leaves the list out, so an entry never causes a new measurement.

## Read Coverage report paths

- `configuration.coverage_reports` holds the repository-relative paths declared under `coverage_reports` in configuration, and defaults to an empty list.
- Empty entries, absolute paths, and `..` parent traversal segments fail `read_configuration` with `ConfigurationFileError` (exit code 2) naming `coverage_reports[i]`.

## Read and update a Ratchet file

- `configuration.ratchet.path` holds the repository-relative Ratchet file path (`".codeint/ratchet.json"` by default) and rejects empty, absolute, and `..` paths with `ConfigurationFileError` (exit code 2).
- `Ratchet::exists` and `Ratchet::load_optional` verify repository containment (including symlinks) before reading, returning `Ok(None)` when the Ratchet file is absent.
- `Ratchet::check` compares each measured Metric's `metric_version` first (returning `Err(Vec<RatchetVersionMismatch>)`, an alias of `MetricVersionMismatch`, on any mismatch) and then checks each rounded 4-decimal ratio against its stored ceiling.
- `Ratchet::update` creates on first run, monotonically lowers ceilings on improvement, auto-refreshes version-changed Metrics, preserves entries of unmeasured Metrics (counting them in `unchanged` with `removed == 0`), and refuses to loosen unchanged-version Metrics unless `reset` is `true` (which loosens regressed ceilings and prunes unmeasured entries into `removed`); `Ratchet::write_atomic` creates parent directories and writes via a sibling temporary file rename.

## Read and update the Baseline

```rust
use codeint_config::Baseline;

let baseline = Baseline::load_optional(repository.root())?;
let (updated, summary) = Baseline::update(baseline.as_ref(), &report.baseline_metrics(), reset);
updated.write_atomic(repository.root())?;
```

- The Baseline always lives at `BASELINE_PATH` (`.codeint/baseline.json`); `Baseline::load_optional` returns `Ok(None)` when it is absent and shares the Ratchet's repository-containment rules.
- `Baseline::parse` accepts `schema_version` `2` (structured `FindingAnchor` entries with hashed surrounding-line context anchors plus optional path-free `body` hashes and sorted hashed `paths` for rename-aware matching on opaque hashed IDs without storing raw source paths) and `schema_version` `1` (id-only strings, falling back to exact `id` matching).
- `Baseline::match_findings(source_set, metric, candidates)` and `match_anchors(references, candidates)` match Findings by occurrence-free content hash and context anchors (exact `id` matching for id-only entries); pass `None` as the Source set for Dependency hygiene Metrics.
- `remap_anchor_paths`, `match_anchors_with_renames`, `match_anchors_with_aliases`, `Baseline::match_findings_with_renames`, and `Baseline::match_findings_with_aliases` preserve both `schema_version` `1` and `schema_version` `2` Baseline matches across detected file renames (`old_path -> new_path`), matching opaque hashed anchors via `body` plus remapped `paths` and context-anchor disambiguation without parsing source files.
- `Baseline::update` always writes `schema_version` `2`, records every Finding on the first run, later only removes fixed Findings (refreshing matched anchors and counting new ones in `skipped_new`), refreshes Metrics whose Metric version changed, replaces every measured Metric's Findings when `reset` is `true`, and keeps entries of unmeasured Metrics.
- `BaselineEntry::has_clone_lines` reports whether the entry stores Duplication occurrence anchors.
- `BaselineEntry::covered_clone_lines` returns stored Duplication occurrence anchors, with detected renames applied to the hashed paths.
- `BaselineEntry::covered_clone_lines_for` and `covered_clone_lines_for` map stored Duplication coverage onto measured occurrences, aligning shifted occurrences across unchanged Clone groups and covering re-keyed Clone groups whose lines all existed in the same files within the stored multiplicity.
- A regular Duplication Baseline update retains only the stored clone line anchors claimed by surviving Clone groups.

## Compare Ratchet and Baseline state files

```rust
use codeint_config::compare_state;
use codeint_model::Metric;

let current_metric_versions = Metric::versions_with_plugins(&metric_plugins);
let comparison = compare_state(
    &configuration.ratchet.path,
    base_ratchet.as_ref(),
    head_ratchet.as_ref(),
    base_baseline.as_ref(),
    head_baseline.as_ref(),
    &renames,
    &current_metric_versions,
);
if !comparison.passed() {
    for violation in &comparison.violations {
        eprintln!("{violation}");
    }
}
```

- `compare_state` verifies that neither `.codeint/ratchet.json` (or configured `ratchet.path`) nor `.codeint/baseline.json` was weakened between base and head without parsing any source files.
- First-time adoption (`base` absent) passes for both files, first-time adoption of a newly enabled Metric (absent from both `base_baseline` and `base_ratchet`, and added to both `head_baseline` and `head_ratchet`) passes, and deleting `.codeint/baseline.json` passes because it drops exemptions.
- Adding a Metric with Findings to `head_baseline` without a matching `head_ratchet` entry, or for a Metric already present in `base_ratchet`, still produces `BaselineFindingsAdded`.
- Deleting the Ratchet file (`RatchetFileDeleted`), removing a recorded Ratchet entry (`RatchetEntryRemoved`), raising a Ratchet ceiling without a valid Metric version upgrade (`RatchetCeilingRaised`), or adding unmatched Baseline Findings without a valid Metric version upgrade (`BaselineFindingsAdded`, matching moved files via `match_anchors_with_renames` and accepting re-keyed or occurrence-shifted Duplication entries whose lines are all covered when neither Finding count nor unique clone lines grow) produces structured `StateCheckViolation` entries.
- Entries are allowed as Metric version upgrades only when `head_version > base_version` and `head_version` matches the current binary's Metric version in `current_metric_versions` (built via `Metric::versions_with_plugins`); forged, downgraded, unknown, or non-current Metric version changes do not bypass weakening checks.

## Add a setting

- Add a field to `ConfigurationFile` in `src/config_file/schema.rs`, with `#[serde(default)]` and a `#[schemars(description = ...)]` that tells the user what it does.
- Convert it into a typed field of `Configuration`; never hand the raw JSON to another crate.
- Run `cargo test -p codeint-config`.
  The schema test rewrites `schema/codeint.schema.json` when it drifts from the types and fails once; review and commit the rewritten file.
- The shape check reads the generated schema to name the bad key and the expected type.
  It also names a key that the schema lists under `required` and the file leaves out.
  When a new type makes schemars write a keyword the shape check does not understand, `the_shape_check_understands_every_keyword_of_the_configuration_schema` fails; teach `src/config_file/shape.rs` that keyword first.

## Write a starter codeint.jsonc

```rust
use codeint_config::{DetectedLanguage, StarterBoundaries, write_starter_configuration};

let languages = vec![DetectedLanguage {
    plugin: "typescript-javascript".to_owned(),
    include: vec![RepoPath::new("packages")?],
    known_dialects: Vec::new(),
}];
let written = write_starter_configuration(tree.root(), &languages, None)?;
```

- Pass the root of the working tree; `write_starter_configuration` writes `{root}/codeint.jsonc`, and `write_starter_configuration_in_format` writes `codeint.jsonc`, `codeint.json`, `codeint.toml`, or `codeint.yaml` according to `InitFormat` (strict `InitFormat::Json` omits commented hints).
- It fails with `StarterConfigurationError::AlreadyExists` when any of the ten configuration files (`codeint.{json,jsonc,toml,yaml,yml}` or `.codeint/config.{json,jsonc,toml,yaml,yml}`) already exists, and never replaces it.
- `write_adoption_starter_configuration` takes the same arguments plus `InitFormat` and writes the starter file with `regression_limits.per_file` set to `true` and (for comment-capable formats) a commented-out `new_file_budgets` block; `codeint init --adopt` calls it.
- `write_adoption_zero_budgets` takes the same arguments plus the `MeasuredBaselineMetric` list of a run and `InitFormat`, and rewrites the adoption starter at `{root}/{format.file_name()}` with a zero Budget under `budgets.production` for each recorded Production Metric (Erosion, Cognitive complexity, Duplication, Verbosity, Import cycles, Boundaries, Orphan files, Hazards), a zero Budget under `budgets` for each recorded Dependency hygiene Metric, and (for comment-capable formats) the commented `test_gap` line kept; it never adds a Test gap Budget.
- `include` holds repository-relative paths, not globs; the writer escapes glob characters, so `[draft]` covers that folder only.
- An empty `languages` slice leaves the `languages` key out, so every Language plugin covers the whole repository.
- Pass `Some(&StarterBoundaries::WorkspaceZones(...))` (from `StarterBoundaries::from_workspace_packages`) or `Some(&StarterBoundaries::Preset(...))` (from `BoundaryPreset::detect`) to append commented-out starter `boundaries` hints that keep `boundaries` inactive until uncommented.
- The `$schema` value is `published_schema_address()`: the raw GitHub address of `schema/codeint.schema.json` at the tag `v{version}` of the running codeint.

## Find the result cache folder

```rust
if let Command::Diff { result_cache, .. } | Command::Trend { result_cache, .. } =
    read_invocation()?.command
{
    let cache = result_cache.map(ResultCache::in_folder);
}
```

- `codeint diff` and `codeint trend` find the folder by the same rules.
- `CODEINT_CACHE_DIR` names the folder itself; a relative path starts at the current folder.
- Otherwise the folder is `codeint` inside the user cache folder: `$XDG_CACHE_HOME`, else `$HOME/.cache`, on Linux and macOS, and `%LOCALAPPDATA%` on Windows.
  An empty or relative `XDG_CACHE_HOME` is ignored, as the XDG Base Directory Specification says.
- `None` means no variable gives a folder; codeint then runs without a cache.
- Every test that runs `codeint diff` or `codeint trend` sets `CODEINT_CACHE_DIR` to a temporary folder, so no test touches the user cache.

## Read the range of a trend

```rust
use codeint_config::{CalendarDay, TrendRange};

let unix_seconds = match range {
    TrendRange::Latest(count) => None,
    TrendRange::Since(day) => Some(day.start_unix_seconds()),
};
let shown_day = CalendarDay::containing(committed_at_unix_seconds).to_string();
```

- Without `--since` or `--commits`, the range is `TrendRange::Latest(20)`.
- `--commits` takes a positive integer (`NonZeroUsize`) and resolves to `TrendRange::Latest(count)`; `--commits 0` and combining `--since` with `--commits` both fail with exit code 2.
- `--since` takes a plain `YYYY-MM-DD` day; codeint parses it itself, with no date-time library, and rejects a day that does not exist, such as `2026-02-30`, with exit code 2.
- A `CalendarDay` is a day in UTC: `start_unix_seconds` is its first second, and `containing` gives the UTC day of a Unix time.
- `TrendFormat` lists the formats `codeint trend` supports: TOON, Text, JSON, and Markdown.

## Key a cached result by the configuration

- `Configuration` serializes as the effective configuration: every key with its default filled in, without the `$schema` address, `format`, `diff_checks.accepted_test_removals`, or the `reason` of a `duplication.accepted_clones` entry, because none of them affects commit analysis.
  A file that only differs in these keys, or in keys set to their defaults, serializes the same.
- Put the whole `Configuration` in the settings of a cached result, not chosen keys, so that a new setting can never leave a stale entry.
