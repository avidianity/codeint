# Philosophy and Architecture

This page explains why codeint exists, the logic behind its Metrics, and how the tool is implemented.

## Why Software entropy matters

Coding agents write locally valid code very quickly.
Each pull request can pass tests and linters while quietly adding copied blocks, redundant branches, deeper functions, unused dependencies, and tangled imports.
Over dozens of changes, that structural drag compounds until both humans and agents slow down.

codeint measures **Software entropy** directly from the shape of source code so teams see it grow before it compounds, and reports **Hazards** next to Software entropy ([ADR 0016](../adr/0016-hazards-next-to-software-entropy.md)).

## Core design principles

### 1. Independent Metrics, never one blended score

codeint reports every Metric side by side and never collapses them into a single grade or index ([ADR 0003](../adr/0003-no-combined-score.md)).
A combined score hides regressions when one Metric improves while another worsens.

Five core Metrics are calibrated against stratified panels of current public repositories ([ADR 0035](../adr/0035-stratified-100-repository-reference-panels.md)):

- **Erosion**: the share of total **Function mass** (`cyclomatic_complexity * sqrt(source_lines)`) held by functions with cyclomatic complexity over 10, reported with function names.
  Weighting by both complexity and size highlights the few large, tangled functions that hurt maintainability most.
- **Cognitive complexity**: the share of total nesting-weighted cognitive complexity held by functions scoring over 15.
- **Duplication**: the share of source lines inside **Clone groups** (two or more fragments matching at least 75 normalized tokens and 14 distinct normalized tokens, [ADR 0007](../adr/0007-default-minimum-clone-size.md)), measured per Language plugin and aggregated into the repository total ([ADR 0037](../adr/0037-metric-v2-duplication-and-boundaries.md)).
  Normalizing identifiers and literals catches renamed copy-paste while ignoring import blocks and repetitive data tables, clusters three or more overlapping locations into **Clone families**, and supports opt-in shingle-based near-clone detection.
- **Verbosity**: the share of source lines that are **Flagged lines** (independent of Duplication, [ADR 0024](../adr/0024-verbosity-decoupling.md)).
  Each Flagged-line rule targets a narrow redundant construct (such as `else` after an unconditional `return` or `if (c) return true; else return false;`).
  See the [published audit sample](../evaluation.md#audit-sample) for historical false-positive counts per category (10 of 88 reviewed Flagged lines of 100 sampled, 3 of 100 Source sets, and 79 of 100 Orphan files at commit `9e3f53053618`).
- **Import cycles**: the share of modules that belong to at least one runtime **Import cycle** (strongly connected component of size 2 or more).

Additional independent Metrics and structural checks run alongside them:

- **Test gap**: the share of total Production Function mass not executed by tests, computed from user-named LCOV or Cobertura XML Coverage reports ([ADR 0017](../adr/0017-test-gap-from-coverage-reports.md), [Test gap](./test-gap.md)).
  codeint never runs tests, leaves Test gap absent without a Coverage report, and publishes no Reference range for it.
- **Orphan files**: Production files unreachable through runtime or type-only imports from manifest-declared, program-start, and configured `entry_points`, classified as `unreferenced` or `test-only`.
- **File size**: the share of Production source lines that lie beyond the File size limit in their file; opt-in through `file_size.max_source_lines`, so ratio Metrics cannot hide a file that nearly doubles.
- **Function size**: the share of Production function source lines that lie beyond their Function size limit (default 60 lines); opt-in through `function_size` or a Production `function_size` gate, with per-path and per-function `threshold_overrides`.
- **Dependency hygiene**: four independent Metrics (`unused_dependencies`, `unlisted_dependencies`, `dev_in_production_dependencies`, and `unlisted_binaries`) comparing package manifests against imported external packages and script binaries while excluding standard-library built-ins, shell builtins, and common OS tools.
- **Import boundaries**: directional `allow`/`deny` rules and `public_files` encapsulation across named architectural zones, paired with pre-edit `codeint guard <path>` checks.
- **Hazards**: the share of source lines that are **Hazard lines** (patterns likely to cause wrong results, slow execution, or a security exposure), reported next to Software entropy with equal weight, AST-only matching, and strict non-leakage ([ADR 0016](../adr/0016-hazards-next-to-software-entropy.md), [Hazards](./hazards.md)).
  Hazards is absent (never `0`) for languages whose Language plugin defines no Hazard line rules.

### 2. Strict Source-set separation

Every file belongs to exactly one **Source set**: `production`, `test`, `generated`, or `vendored`.
Test fixtures, generated code (`*.g.dart`, `*.pb.dart`, `@generated`), and third-party vendor code are measured separately so they never distort Production ratios.

### 3. Stratified current-codebase Reference ranges

Raw ratios are hard to interpret without context.
For each built-in language, codeint measures a stratified panel of up to 100 current public repositories across small, medium, and large codebases sampled round-robin across three star bands (and 50 current public repositories for each calibrated Framework profile) and publishes the 10th to 90th percentile as its **Reference range** ([ADR 0035](../adr/0035-stratified-100-repository-reference-panels.md)).

### 4. Budgets and Regressions

- A **Budget** (`codeint check` and `codeint diff`) sets a hard ceiling for a Metric in a Source set (or for a top-level Dependency hygiene Metric).
  For Import cycles, Orphan files, Import boundaries, and Dependency hygiene, repository totals and Budgets count only languages with imports, and stay absent when no measured language has imports.
- A **Regression** (`codeint diff <base>`) compares the working tree against the Git merge-base and fails when a change introduces new Findings or raises a ratio past its limit.
  Together, Budgets cap absolute entropy while Regressions act as a ratchet on every pull request.

### 5. Version-free language parsing

codeint is a structural entropy tool, not a compiler.
Every built-in Language plugin parses the modern superset of its language family and uses version-agnostic Flagged-line rules, so older and newer codebases work without version pins in the configuration file.

## How codeint is implemented

codeint is built in safe Rust (`#![forbid(unsafe_code)]` across every host, core, CLI, and built-in Plugin crate, [ADR 0004](../adr/0004-forbid-unsafe-code.md); isolated WebAssembly guest runtime shims only in `crates/plugin-sdk`, [ADR 0027](../adr/0027-plugin-sdk-guest-runtime-unsafe.md)) around two clean seams:

```text
Source files + Git history (crates/git)
          │
          ▼  Seam 2: Language plugin (built-in Rust or Wasm component)
Language-neutral Code model (crates/model)
          │
          ▼  Seam 3: Metric plugin (built-in Rust or Wasm component)
Metrics + Findings + Diff + Trend + Graph/History queries (crates/metrics, crates/report)
          │
          ▼
CLI + MCP + Rust SDK (crates/cli)  &  JS/TS SDK (npm/codeint)
```

- **Git-native measurement (`crates/git`)**: reads tracked working-tree files and historical commits directly from Git objects via `gix`, never modifying the working tree during `diff`, `trend`, `churn`, or `coupling`, with a content-addressed result cache for fast repeated runs.
- **Language plugins (`plugins/languages/*`)**: own every language-specific rule (parsing, named functions, decision points, cognitive complexity, tokens, Flagged lines, Hazard lines, imports, workspaces, entry points, declared dependencies, Source-set defaults) and lower files into the language-neutral **Code model** (`crates/model`).
  TypeScript/JavaScript (including `.vue`, `.svelte`, and `.astro` components) uses `oxc_parser`; Rust uses `syn` and `proc-macro2`; PHP, Dart, Python, Go, and C# ([ADR 0047](../adr/0047-csharp-lexer-namespaces-and-nuget.md)) use pure-Rust zero-FFI lexers and parsers sharing common helpers in `crates/model/src/scan.rs`; Shell uses a pure-Rust hand-written lexer; SQL uses `sqlparser` in two layers ([ADR 0018](../adr/0018-sql-through-sqlparser-in-two-layers.md)).
- **WebAssembly plugin host (`crates/plugin-host`) and Rust SDK (`crates/plugin-sdk`)**: loads third-party Language and Metric plugins as WebAssembly components implementing `codeint:plugin@0.7.0` ([ADR 0002](../adr/0002-plugins-as-wasm-components.md)) with mandatory SHA-256 verification, zero host capabilities (no filesystem, network, env, or clock access), and configurable memory and timeout caps; `codeint-plugin-sdk` lets authors write safe Rust Plugins for `wasm32-wasip2` (`no_std`) or `wasm32-unknown-unknown` (`std` + `wasm-tools component new`) with zero WASI imports.
- **Zero-duplication programmatic surfaces**: `crates/cli/src/lib.rs` exposes the Rust library API directly, and `npm/codeint` wraps the bundled native binary with zero-dependency ESM, CommonJS, and TypeScript declarations.
