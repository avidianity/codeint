---
status: accepted
---

# Metric version bumps after import resolution and rule accuracy fixes

The Owner approved this on 2026-12-02 after v0.10.3 bug fixes changed import edges, Verbosity rules, and PostgreSQL schema lookup on unchanged code.

## Context

After v0.10.3, five Language plugin fixes changed reported ratios or Finding IDs on unchanged source code:

- **#711 (PR #726)**: `codeint-lang-ts` prefers runtime workspace package exports over `.d.ts` declaration files.
- **#714 (PR #729)**: `codeint-lang-rust` resolves custom `[lib] path` targets for workspace path dependencies.
- **#715 (PR #739)**: `codeint-lang-shell` skips `else-after-return` when a following command preserves or reads the `if` branch exit status.
- **#716 (PR #730)**: `codeint-lang-sql` skips `having-without-aggregate` on implicit single-group aggregates without `GROUP BY`.
- **#717 (PR #735)**: `codeint-lang-sql` preserves PostgreSQL quoted identifier case during schema extraction and lookup.

Comparing `codeint 0.10.3` against `main` (`0b46e804`) across targeted multi-language fixtures and the codeint repository showed that four built-in Metrics changed ratios or Finding IDs on unchanged code:

- **Verbosity** (`3` to `4`): #715 removed false-positive Shell `else-after-return` Findings and #716 removed false-positive SQL `having-without-aggregate` Findings.
- **Import cycles** (`1` to `2`): #711 and #714 resolved runtime TypeScript package exports and custom Rust `[lib] path` dependencies into internal import edges, exposing cycles that previously did not resolve.
- **Import boundaries** (`2` to `3`): #711 changed cross-zone TypeScript import target paths from `.d.ts` to runtime files (altering Finding IDs) and #714 added resolved cross-zone Rust path-dependency edges (adding boundary Findings).
- **Hazards** (`1` to `2`): #717 changed PostgreSQL schema-backed Hazards ratios and Finding IDs when quoted and unquoted identifiers differ in case (such as `"Price"` vs `price`).

The other nine built-in Metrics (`erosion`, `cognitive_complexity`, `duplication`, `orphan_files`, `test_gap`, `file_size`, `unused_dependencies`, `unlisted_dependencies`, `dev_in_production_dependencies`) produced identical ratios and Finding IDs across the upgrade.
The other post-v0.10.3 fixes (#712, #713, #718, #719, #720, #721, #722, #723, and #724 provenance) changed no Metric values or Finding IDs on unchanged code.

Per [ADR 0023](./0023-metric-versioning.md) and [ADR 0043](./0043-metric-versions-after-parser-fixes.md), every Metric whose ratios or Finding IDs change on unchanged code increments its positive integer Metric version once for the release.

## Decision

**Bump Verbosity to Metric version `4`, Import cycles to Metric version `2`, Import boundaries to Metric version `3`, and Hazards to Metric version `2`, and extend the Finding ID stability fixtures to cover all five fixes.**

1. **Metric version increments**:
   - `Metric::Verbosity`: `3` to `4`.
   - `Metric::ImportCycles`: `1` to `2`.
   - `Metric::Boundaries`: `2` to `3`.
   - `Metric::Hazards`: `1` to `2`.
2. **Lockstep Reference ranges**:
   Update `CoreReferenceRanges` and calibrated TypeScript Framework profiles (`react`, `vue2`, `vue3`) to match `verbosity` v4 and `import_cycles` v2 so built-in Reference ranges stay active per [ADR 0023](./0023-metric-versioning.md) ahead of full panel recalibration (#724).
3. **Extended Finding ID stability coverage**:
   Append five new suites (`rust_path_deps`, `shell_exit_status`, `sql_implicit_having`, `sql_postgres_case`, `ts_runtime_exports`) to `crates/cli/tests/fixtures/finding-id-stability.json` while keeping the original eight suites append-only per `xtask finding-id-lock`.

## Considered options

- **Bump only `verbosity`, `import_cycles`, and `hazards`, leaving `boundaries` at version `2`.**
  Rejected: empirical comparison of `codeint 0.10.3` against `main` showed that both #711 and #714 change `boundaries` Finding IDs and ratios on unchanged code (`cfd0e0d9b279233a` to `f551647d2f5cbcd1` on TypeScript, and `0.0` to `0.5` on Rust).
- **Edit the existing eight suites in `finding-id-stability.json` instead of appending new suites.**
  Rejected: `xtask finding-id-lock` requires existing suites to stay append-only so fixture edits cannot silently disable the Finding ID lock.

## Consequences

- `Metric::DESCRIPTORS` declares `verbosity` v4, `import_cycles` v2, `boundaries` v3, and `hazards` v2.
- Consumers upgrading from v0.10.3 cross a Metric version boundary for every affected Metric, so `codeint state check` accepts refreshed `.codeint/ratchet.json` and `.codeint/baseline.json` files and commit caches invalidate automatically.
- Full 11-panel Reference range recalibration (#724) runs on the merged result so published panels record these exact Metric versions.
