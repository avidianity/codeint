---
status: accepted
---

# Language-scoped Budgets, Regression limits, and Dependency hygiene

The Owner decided this on 2026-12-13 for issue #840.

## Context

In polyglot repositories, every Budget, new-file Budget, and Regression limit applied only to the combined repository total across all measured Language plugins.
`dependencies.ignore` and the three Dependency hygiene Metrics (`unused_dependencies`, `unlisted_dependencies`, and `dev_in_production_dependencies`) also applied to every ecosystem at once.

As a result, a polyglot repository could not gate Dart and SQL with `codeint` while letting another tool own npm, nor set stricter Budgets or Dependency hygiene rules on one Language plugin without affecting the rest of the repository.

## Decision

**Allow Budgets, new-file Budgets, Regression limits, and Dependency hygiene settings to be scoped to a Language plugin under a `languages` map in each section: `budgets.languages.<plugin>`, `new_file_budgets.languages.<plugin>`, `regression_limits.languages.<plugin>`, and `dependencies.languages.<plugin>`.**

### Configuration shape

- `budgets.languages.<plugin>` accepts the same Source set keys (`production`, `test`, `generated`, `vendored`) and Dependency hygiene keys (`unused_dependencies`, `unlisted_dependencies`, `dev_in_production_dependencies`) as top-level `budgets`.
- `new_file_budgets.languages.<plugin>` accepts the same Source set keys as top-level `new_file_budgets`.
- `regression_limits.languages.<plugin>` accepts the same Metric keys, Source set keys, and Dependency hygiene keys as top-level `regression_limits` (without `per_file`, which remains a top-level diff option).
- `dependencies.languages.<plugin>` accepts:
  - `enabled` (boolean, `true` by default): when `false`, `codeint` skips Dependency hygiene for that Language plugin completely, omitting it from both the repository-wide `dependencies` section and `languages.<plugin>.dependencies`.
  - `ignore` (list of canonical external package names): excluded from Dependency hygiene for that Language plugin in addition to top-level `dependencies.ignore`.
- Every `<plugin>` key under `budgets.languages`, `new_file_budgets.languages`, `regression_limits.languages`, and `dependencies.languages` must name a known loaded Language plugin (built-in or declared in `plugins`); unknown plugin names fail with exit code 2.
- All unscoped keys keep their exact existing meaning and report output.

### Enforcement and reporting

- In `codeint check` and `codeint diff`, each Budget under `budgets.languages.<plugin>` is compared with that Language plugin's own ratio (shown under `languages.<plugin>` in multi-language reports, or at the top level in a single-language repository).
- In `codeint diff`, each new-file Budget under `new_file_budgets.languages.<plugin>` is compared with newly added files belonging to that Language plugin.
- In `codeint diff`, each configured entry under `regression_limits.languages.<plugin>` gates that Language plugin's own diff for the configured Metric and Source set (or Dependency hygiene Metric); unconfigured Metrics under `<plugin>` do not duplicate repository-wide Regressions.
- Scoped `BudgetFailure`, `NewFileBudgetFailure`, and `Regression` entries carry an optional `language` field in JSON and TOON (omitted for unscoped failures) and include the Language plugin name in text, Markdown, and standard error messages.

## Considered options

- **Nest `languages` inside each Source set (`budgets.<source_set>.languages.<plugin>`).**
  Rejected: `budgets.<source_set>` already uses `additionalProperties` for external Metric plugins, and Dependency hygiene Metrics do not live under a Source set.
  Placing `languages` directly under `budgets`, `new_file_budgets`, `regression_limits`, and `dependencies` keeps one uniform shape that covers both Source set Metrics and Dependency hygiene Metrics and mirrors `languages.<plugin>` in the report.
- **Place Budgets inside `languages[]` glob entries.**
  Rejected: `languages` in `codeint.json` is an array where one Language plugin may appear in multiple entries, and repositories that omit `languages` to measure all plugins would have to declare glob entries just to scope a Budget.
- **Key Dependency hygiene by manifest filename (`package.json`, `pubspec.yaml`, `Cargo.toml`) instead of Language plugin name.**
  Rejected: every built-in Language plugin with imports maps one-to-one to its manifest ecosystem, and keying by Language plugin name works uniformly for external WebAssembly Language plugins and matches `budgets.languages.<plugin>`, `dialects.<plugin>`, and `languages.<plugin>` in reports.

## Consequences

- Polyglot repositories can disable Dependency hygiene for one Language plugin (such as `typescript-javascript`) while enforcing Budgets and Regression limits on another (such as `dart` or `sql`).
- Unscoped configurations remain 100% backwards-compatible in both behavior and serialized report format.
- `CommitMeasurement` records per-language measurements when language-scoped Budgets or Regression limits are configured, bumping `MEASUREMENT_CACHE_VERSION` so cached commits stay consistent.
