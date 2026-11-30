---
status: accepted
---

# Metric version bumps after v0.10.0 parser fixes and Finding ID stability check

The Owner approved this on 2026-11-30 after v0.10.0 shipped parser fixes without bumping affected Metric versions (#675).

## Context

In v0.10.0, #667 fixed Dart string interpolation tokenization, Dart 3 logical patterns, primary constructors, `new` constructors, and ternary arrow spans in `codeint-lang-dart`.
In the same release line, #622 narrowed the TypeScript `constructor-only-forwards` Verbosity rule in `codeint-lang-ts`.

Comparing v0.9.0 against v0.10.0 on unchanged Dart and TypeScript code showed that five built-in Metrics changed ratios or Finding IDs:

- **Erosion** (v1): Dart decision points, function spans, and function token hashes changed, altering both ratios and Finding IDs.
- **Cognitive complexity** (v1): Dart cognitive complexity scores, function spans, and function token hashes changed, altering both ratios and Finding IDs.
- **Duplication** (v2): tokenizing Dart `${...}` string interpolations split single string literals into expression tokens, altering Dart Clone groups and Finding IDs.
- **Verbosity** (v2): tokenizing Dart `${...}` exposed Flagged line rules inside interpolations and changed line token hashes on flagged lines, and #622 removed false-positive TypeScript `constructor-only-forwards` Findings.
- **Test gap** (v1 to v2): Dart function spans and token hashes changed, and [ADR 0039](./0039-metric-v2-test-gap.md) already bumped Test gap from `1` to `2` in v0.10.0.

The other built-in Metrics (`import_cycles`, `boundaries`, `orphan_files`, `hazards`, `unused_dependencies`, `unlisted_dependencies`, `dev_in_production_dependencies`) produced identical ratios and Finding IDs across the upgrade, and `file_size` was introduced at version `1` in v0.10.0.

Because Erosion, Cognitive complexity, Duplication, and Verbosity kept their v0.9.0 `metric_version`, consumers upgrading from v0.9.0 saw new Finding IDs on unchanged code without a Metric version change.
`codeint state check` and downstream Baseline guards treat changed Finding IDs at the same Metric version as newly introduced decay rather than a measurement upgrade.

Per [ADR 0023](./0023-metric-versioning.md), any calculation or parser change that alters Finding IDs or reported values on unchanged code increments that Metric's positive integer Metric version.

## Decision

**Bump Erosion to Metric version `2`, Cognitive complexity to Metric version `2`, Duplication to Metric version `3`, and Verbosity to Metric version `3`, and enforce Finding ID stability in CI.**

1. **Metric version increments**:
   - `Metric::Erosion`: `1` to `2`.
   - `Metric::CognitiveComplexity`: `1` to `2`.
   - `Metric::Duplication`: `2` to `3`.
   - `Metric::Verbosity`: `2` to `3`.
   - `Metric::TestGap` remains `2` because [ADR 0039](./0039-metric-v2-test-gap.md) already incremented it between v0.9.0 and v0.10.0.
2. **Lockstep Reference ranges**:
   Update `CoreReferenceRanges` and calibrated TypeScript Framework profiles (`react`, `vue2`, `vue3`) to match the new Metric versions so built-in Reference ranges stay active per [ADR 0023](./0023-metric-versioning.md).
3. **Automated Finding ID stability guard**:
   Commit deterministic multi-language stability fixtures covering every built-in Language plugin and every built-in Metric (`crates/cli/tests/fixtures/finding-id-stability.json`) alongside a locked snapshot (`crates/cli/tests/snapshots/finding-id-stability.json`).
   Run `finding_id_stability` in `cargo test` to fail whenever a fixture's Finding IDs drift while `metric_version` stays the same, and run `cargo xtask finding-id-lock` in hooks and CI to reject snapshot edits that update Finding IDs on an unchanged fixture without incrementing `metric_version`.

## Considered options

- **Bump only Duplication from `2` to `3` and leave Erosion, Cognitive complexity, and Verbosity unchanged.**
  Rejected: #667 changed Dart Finding IDs and ratios for Erosion, Cognitive complexity, and Verbosity as well, and #622 changed TypeScript Verbosity Findings.
  Leaving those three at their v0.9.0 versions would trigger the same false Baseline failure on repositories with Dart or TypeScript findings in those Metrics.
- **Bump Test gap from `2` to `3` as well.**
  Rejected: v0.9.0 used Test gap version `1` and v0.10.0 already shipped version `2` ([ADR 0039](./0039-metric-v2-test-gap.md)) together with #667, so upgrading from v0.9.0 already crosses a Metric version boundary and v0.10.0 to v0.10.1 does not change Test gap output.
- **Rely on manual PR review to remember `metric_version` bumps on parser fixes.**
  Rejected: #667 and #622 both passed review without bumping `metric_version`.
  Locking deterministic fixture Finding IDs against `metric_version` in tests and `xtask` turns this class of mistake into an automated CI failure.

## Consequences

- `Metric::DESCRIPTORS` declares `erosion` v2, `cognitive_complexity` v2, `duplication` v3, and `verbosity` v3.
- Consumers upgrading from v0.9.0 to v0.10.1 cross a Metric version change for every affected Metric, so `codeint state check` accepts refreshed `.codeint/ratchet.json` and `.codeint/baseline.json` files and commit caches invalidate automatically.
- Any future Language plugin or Metric change that alters Finding IDs on the stability fixtures without bumping `metric_version` fails CI immediately.
