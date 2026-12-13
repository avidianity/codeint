---
status: accepted
---

# Function size Metric and Threshold overrides

The Owner decided this on 2026-12-13 for issue #848.

## Context

`codeint` has a file-level size Metric (`file_size.max_source_lines`, decided in [ADR 0041](./0041-file-size-metric.md)), but no per-function length limit.
Erosion weighs function length through Function mass only when a function's cyclomatic complexity exceeds 10.
A 300-line function with straight-line code has low cyclomatic complexity, so Erosion never reports it.

The complexity ceilings (cyclomatic complexity above 10 for Erosion, cognitive complexity above 15 for Cognitive complexity) are also fixed across the whole repository.
A known complex or long function can only be hidden with the Baseline, which hides further growth in that function from whole-repository checks instead of raising its ceiling.

## Decision

**Add a built-in, opt-in, Production-only Metric named Function size (`function_size`) with a default limit of 60 source lines, plus repository-level `threshold_overrides` per path glob and optional function name for Function size, Erosion, and Cognitive complexity.**

### Function size Metric

- The Metric key is `function_size`, its display name is `Function size`, its Metric version is `1`, its kind is Software entropy, and its scope is the Production Source set only.
- The user sets the Function size limit with `function_size.max_source_lines`, an integer from 1 to 1,000,000, defaulting to `60` (matching Fallow's `health.maxUnitSize`).
- `codeint` measures Function size when the `function_size` configuration section is present (including an empty `function_size: {}`) or when any Production `function_size` Budget, new-file Budget, Regression limit, or CLI `--budget production.function_size=...` gate is set.
  Existing repositories that do not configure `function_size` keep unchanged reports, diffs, Baselines, and Ratchets.
- Each Production function adds its excess lines: `source_lines` minus its effective Function size limit, or 0 at or below the limit.
  The numerator `excess_lines` is the sum of excess lines over all Production functions.
  The denominator `source_lines` is the sum of `source_lines` over all Production functions.
  The ratio is `excess_lines` divided by `source_lines`, and 0 when there are no function source lines.
  Using summed function source lines as the denominator guarantees the ratio stays in `[0, 1)` even when functions are nested.
- Each Production function with excess lines is one Oversized function Finding, carrying `source_lines`, `excess_lines`, and its effective `max_source_lines`.
  Its Finding id hashes the Metric key, the file path, and the function's tokens, matching Erosion and Cognitive complexity.
- Function size participates in every existing gate without new rules:
  - `budgets.production.function_size` sets its Budget.
  - `new_file_budgets.production.function_size` sets its new-file Budget in `codeint diff`.
  - Its default Regression rule is `numerator_rise`.
  - With `regression_limits.per_file: true`, `codeint diff` compares each modified file's function excess lines against its base.
  - The Baseline records Oversized function Findings, and the Ratchet records the Function size ratio.
- Language plugins already report `source_lines` for every function in the Code model, so the Plugin contract and its WIT files do not change.
- Function size has no Reference ranges, because typical values depend on the user's Function size limit.

### Threshold overrides

- The top-level `threshold_overrides` list lets a repository raise or tune ceilings for specific paths and optionally specific function names.
- Each entry requires a repository-relative glob `path`, an optional exact `function` name, an optional `reason`, and at least one numeric ceiling (integer from 1 to 1,000,000):
  - `max_source_lines` for Function size (default 60).
  - `max_cyclomatic_complexity` for Erosion (default 10).
  - `max_cognitive_complexity` for Cognitive complexity (default 15).
- Resolution is per metric: a matching entry that names `function` takes precedence over a path-only entry, and among entries of the same specificity the last matching entry wins.
- An override changes the ceiling only; a function that passes its overridden ceiling is still reported as a Finding and contributes to the Metric numerator.
- Every report format (JSON, TOON, text, Markdown, SARIF) shows the configured `threshold_overrides` along with how many functions matched each entry, so reviewers see active overrides.

## Considered options

- **Extend File size (`file_size`) with function-level Findings.**
  Rejected: `GLOSSARY.md` defines each Metric as one independent measurement that is never blended with another.
  Combining file excess lines and function excess lines in one ratio would double-count lines that sit in both an Oversized file and an Oversized function, and prevent independent Budgets, Baselines, and Ratchets.
- **Measure Function size by default in every repository.**
  Rejected: existing repositories would see new Findings and new `codeint diff` failures on upgrade.
  Opt-in activation with a 60-line default when enabled gives both backwards compatibility and zero-friction setup.
- **Inline source comments to override thresholds.**
  Rejected: inline comments scatter policy across source files where code reviewers and `codeint config` cannot inspect them in one place, and contradict codeint's no-comment discipline.
  Central `threshold_overrides` in the configuration file keep every ceiling reviewable in one diff and visible in every report.
- **Measure Function size on Test files as well.**
  Rejected for now: the Owner decided on 2026-12-13 to enforce function length on Production code only, matching File size.

## Consequences

- Repositories can gate Production function length with `budgets.production.function_size`, the Baseline, and the Ratchet, using the 60-line default or a custom `function_size.max_source_lines`.
- Known hot spots can receive an explicit higher ceiling in `threshold_overrides` instead of being hidden in the Baseline, while still failing if they grow past the raised ceiling.
- Reviewers see every configured override and its matched function count directly in `codeint check` output.
- Changing Function size calculation rules later increments its Metric version, as [ADR 0023](./0023-metric-versioning.md) requires.
