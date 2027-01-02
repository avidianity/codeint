# codeint

codeint measures the Software entropy of a codebase (Erosion, Cognitive complexity, Test gap, Mutation gap, CRAP, Duplication, Verbosity, Import cycles, Package cycles, Import boundaries, Policies, Orphan files, Unresolved imports, Unused exports, Unused members, Export hygiene, File size, Function size, Client-server boundaries, and Dependency hygiene) and reports Hazards next to Software entropy, in any language that has a Language plugin.
It is for developers whose code is increasingly written by coding agents, so they see Software entropy grow before it compounds.
Built-in Language plugins cover TypeScript/JavaScript/Vue/Svelte, Rust, PHP, Dart, Python, Go, SQL, Shell, C#, CSS/SCSS/Less, Windows Batch, and PowerShell.

## Language

### Measurement

**Software entropy**:
The maintainability cost carried in the shape of code: duplication, needless verbosity, complexity concentrated in a few large functions, and weight that tests do not reach.
_Avoid_: structural debt, tech debt, code quality

**Metric**:
One named measurement of a codebase, reported on its own and never blended with other Metrics into a combined score.
_Avoid_: score, index, grade, rating

**Metric version**:
A positive integer that identifies the calculation rules of one Metric and increases whenever those rules change.
_Avoid_: formula revision, schema version

**Erosion**:
The share of total Function mass held by functions whose cyclomatic complexity is greater than 10.
_Avoid_: complexity score, hotspot ratio

**Function mass**:
The weight of one function, equal to its cyclomatic complexity times the square root of its source lines.
_Avoid_: function weight

**Cognitive complexity**:
The share of total nesting-weighted cognitive complexity held by functions whose cognitive complexity is greater than 15.
_Avoid_: readability score, nesting score

**Test gap**:
The share of total Function mass that tests do not execute.
Each function adds its Function mass times the share of it that the Coverage report shows as not executed.

**CRAP**:
The share of total Production Function mass held by functions whose Change Risk Anti-Patterns score (`cc^2 * (1 - cov)^3 + cc`) exceeds the CRAP limit (`30.0` by default).
CRAP combines cyclomatic complexity with line coverage from Coverage reports and is measured only when a Coverage report applies.
_Avoid_: CRAP, change risk, coverage score

**Coverage report**:
A file, written by the user's own test run, that records which source lines the tests executed.
_Avoid_: coverage data, test report

**Mutation gap**:
The share of valid mutants in Production functions that survive testing, read from a Mutation report.
_Avoid_: mutation score, mutant rate

**Mutation report**:
A JSON file in the open `mutation-testing-report-schema` format, written by the user's own mutation testing run, that records mutant statuses and source locations.
_Avoid_: stryker log, mutant dump

**Verbosity**:
The share of source lines that are Flagged lines.
_Avoid_: bloat, wordiness

**Flagged line**:
A source line that matches a verbose-code pattern of the source language.
_Avoid_: lint hit, violation, smell

**Hazards**:
The share of source lines that are Hazard lines.
_Avoid_: lint score, defect rate

**Hazard line**:
A source line that matches a pattern of the source language that is likely to cause wrong results, slow execution, or a security exposure.
_Avoid_: violation, vulnerability, anti-pattern

**Duplication**:
The share of source lines that belong to at least one Clone group.
_Avoid_: copy-paste, redundancy

**Clone group**:
Two or more code fragments with the same token sequence under the active Duplication normalization mode (by default, identifiers and literals normalized).
The fragments leave out import and export declarations, and use enough different tokens to be logic rather than a list of the same shape.
_Avoid_: duplicate, copy

**Clone family**:
Three or more overlapping exact or near-clone fragments clustered together across locations in a codebase.
_Avoid_: duplicate cluster, copy group

**Evaluation suite**:
The repeatable accuracy, performance, memory, and Reference range calibration harness built from owned synthetic planted-defect suites and a pinned manifest of public repositories measured only in ephemeral scratch folders outside codeint.
_Avoid_: benchmark pack, test corpus, validation set

**Oracle**:
A trusted parser of a language that the Evaluation suite compares a Language plugin with.
An Oracle runs only in CI and never ships in codeint.
_Avoid_: judge, reference parser, ground truth

**Import cycle**:
A group of modules in which every module can reach every other module through runtime imports.
The Import cycles Metric is the share of modules that belong to at least one Import cycle.
_Avoid_: circular dependency, dependency loop

**Import boundary**:
A directional rule or public-file constraint governing which architectural zones may import modules from another zone or which third-party external packages a zone may import.
_Avoid_: layer rule, module fence

**Policies**:
Declarative rules that enforce file structure or forbid named function or method calls (`banned_calls`), external packages in manifests and imports (`banned_dependencies`), or export name patterns (`banned_exports`), reporting each match with its configured reason and optional replacement.
_Avoid_: custom lint rules, rule packs

**Orphan file**:
A Production source file unreachable through runtime imports from any entry point, classified as unreferenced or test-only.
_Avoid_: dead file, unused file

**Unused export**:
A Production exported value or exported type in a reachable file that no other reachable Production file imports.
_Avoid_: dead export, unused symbol

**Unused member**:
A Production enum member or class member (method, property, getter, or setter) in a reachable file that no reachable Production code reads.
_Avoid_: dead member, unused method

**Export hygiene**:
The set of Production export API hygiene checks reporting duplicate export names across modules (`duplicate_exports`), duplicate export aliases in one module (`duplicate_export_aliases`), exported signatures referencing unexported local types (`private_type_leaks`), and Production exports imported only by Test Source set files (`test_only_exports`).
_Avoid_: export lint, API smell

**Dependency hygiene**:
The set of eight independent Metrics checking package manifests against imported external packages, script binaries, catalogs, and overrides: unused dependencies, unlisted dependencies, dev dependencies imported in Production, type-only runtime dependencies, test-only runtime dependencies, unused optional dependencies, dependency catalogs and overrides, and unlisted binaries.
_Avoid_: package audit, dependency audit

**File size**:
The share of Production source lines that lie beyond the File size limit in their file.
A file adds its source lines above the File size limit; a file at or below the limit adds nothing.
_Avoid_: file length, line count, bloat

**File size limit**:
The most source lines one file may hold before its further lines count toward File size, set by the user.
_Avoid_: max lines, line budget, file threshold

**Oversized file**:
A Production source file that holds more source lines than the File size limit.
_Avoid_: large file, big file, god file

**Function size**:
The share of Production function source lines that lie beyond the Function size limit in their function.
A function adds its source lines above its Function size limit; a function at or below its limit adds nothing.
_Avoid_: function length, method size

**Function size limit**:
The most source lines one Production function may hold before its further lines count toward Function size, defaulting to 60 when Function size is enabled.
_Avoid_: max unit size, function line budget

**Oversized function**:
A Production function that holds more source lines than its Function size limit.
_Avoid_: long function, large function, big function

**Threshold override**:
A configuration rule that sets a custom Function size limit, Erosion cyclomatic complexity ceiling, or Cognitive complexity ceiling for functions matching a repository-relative path glob and optional function name.
_Avoid_: exception rule, inline suppression, custom threshold

**Package cycles**:
The share of active Production Workspace packages that belong to a strongly connected component of two or more Workspace packages through resolved runtime imports.
_Avoid_: workspace cycles, crate cycles, monorepo cycles

**Package cycle**:
A strongly connected component of two or more Workspace packages where each package can reach every other package through resolved Production runtime imports, reported with one representative file import edge per package-to-package edge.
_Avoid_: circular package dependency, inter-package ring

**Client-server boundaries**:
The share of Production files that either reach a non-public environment variable from a `"use client"` file or re-export both `"use client"` and server-only modules from the same barrel.
_Avoid_: client leak, env leak, server leak

**Unresolved imports**:
The share of runtime imports in a Source set that the Language plugin could not resolve to a repository file, an external package, or a built-in module, excluding specifiers matched by `unresolved_imports.ignore`.
_Avoid_: broken imports ratio, missing imports metric

**Unresolved import**:
A runtime import that the Language plugin could not match to a repository file or classify as external.
_Avoid_: broken import, missing import

**Workspace package**:
A package declared by a repository workspace or by a module manifest such as `go.mod`, measured on its own alongside the repository total.
_Avoid_: subpackage, member package, workspace member

**Finding**:
One located piece of evidence behind a Metric value, such as an eroded function, an untested function, an Oversized file, an Oversized function, a Clone group, a Flagged line, a Hazard line, or an Import cycle.
_Avoid_: issue, violation, warning, hotspot

**Reference range**:
The published typical value of a Metric for a class of codebases in one language family, shown next to a measured value for context.
_Avoid_: benchmark, target, threshold

**Source set**:
One of four groups a source file belongs to: Production, Test, Generated, or Vendored.
_Avoid_: file kind, file category

**Tooling file**:
A Production source file that builds, tests, lints, or configures the repository rather than shipping as application or library runtime code, classified either by its Language plugin (`is-tooling-file`) or by a universal repository tooling folder (`.github/`, `scripts/`, `docs/`, `examples/`, `tools/`, `benches/`).
_Avoid_: build script, config file, helper script, non-runtime file

**Budget**:
The highest value a Metric may reach in one Source set before codeint reports a failure.
_Avoid_: limit, threshold, quota

**Ratchet**:
A repository file (`.codeint/ratchet.json` by default) that records each Metric's ceiling ratio alongside its Metric version so whole-repository checks fail if Software entropy or Hazards rise above the recorded ceiling.
_Avoid_: lockfile, snapshot, baseline file

**Baseline**:
A committed list of existing Findings in `.codeint/baseline.json` that `codeint check` hides and removes permanently as those Findings are fixed.
_Avoid_: ignore list, suppression file, debt file

**Regression**:
An increase in a Metric, from the merge-base of a base Git ref to the code under measurement, that exceeds the allowed limit.
_Avoid_: degradation, drift

**Inline suppression**:
A source-code comment (`codeint-ignore-next-line` or `codeint-ignore-file`) that excludes matching Findings from Metric ratios and Budgets, with an optional or required `-- <reason>`.
_Avoid_: pragma, lint ignore, mute comment

**Stale suppression**:
An **Inline suppression** that matches no Finding or omits a required reason when `suppressions.require_reason` is `true`, reported as a Finding under `suppressions.stale`.
_Avoid_: dead ignore, orphan comment

**Diff checks**:
The four integrity checks that `codeint diff` runs alongside Metric comparisons (`weakened_tests`, `added_suppressions`, `loosened_checks`, and `test_only_branches`), each configurable under `diff_checks` and `regression_limits`.
_Avoid_: diff audit, anti-gaming checks

**Accepted test removal**:
An entry in `diff_checks.accepted_test_removals` that states a removed number of test cases and assertions in one Test file with a reason, and that `codeint diff` honors only in the change that adds it.
_Avoid_: test waiver, removal exemption

### Extension

**Plugin**:
A unit that extends codeint with either support for one source language or one Metric.
_Avoid_: extension, add-on, provider

**Code model**:
The language-neutral description of a codebase that Language plugins produce, codeint completes with Coverage report facts, and Metric plugins read.
_Avoid_: AST, IR, inventory, syntax tree

**Language plugin**:
A Plugin that owns every rule specific to one language family and lowers its source files into the Code model.
_Avoid_: parser plugin, language adapter, language provider

**Conformance runner**:
The built-in `codeint plugin test` command that loads one Wasm **Plugin** through the Plugin host and checks it against the Plugin contract, printing each violated rule with a fix hint.
_Avoid_: plugin linter, plugin validator, plugin test suite

**Compiled plugin cache**:
The `plugins-compiled` folder of the result cache, where codeint keeps each Wasm **Plugin** it has compiled, so a later run loads it instead of compiling it again.
_Avoid_: module cache, wasm cache, plugin cache

**Dialect**:
One variant of a language that its Language plugin reads with different rules, such as PostgreSQL or SQLite within SQL.
_Avoid_: flavor, variant, engine

**Framework profile**:
A package-level rule set inside a **Language plugin** that adds framework detection, convention entry points, framework-generated **Source set** paths, fallback import hints, and optional **Reference ranges** while keeping per-file reading framework-blind.
_Avoid_: framework plugin, preset, adapter

**Metric plugin**:
A Plugin that computes one Metric from the Code model alone, without knowing the source language.
_Avoid_: analyzer, detector, rule

## Relationships

- A **Language plugin** supports exactly one language family.
- A language family may have several **Dialects**; one **Language plugin** reads them all.
- A **Metric plugin** works on every language that has a **Language plugin**.
- A **Metric plugin** computes exactly one **Metric**.
- Every **Metric** except **Hazards** measures **Software entropy**.
- **Verbosity** counts **Flagged lines** only and is independent of **Duplication**.
- **Test gap** reads test execution from a **Coverage report**; codeint never runs tests.
- **Test gap** covers the Production **Source set** only.
- **Mutation gap** reads mutant outcomes from a **Mutation report**; codeint never runs tests or mutates code.
- **Mutation gap** covers the Production **Source set** only.
- **CRAP** reads test execution from a **Coverage report** and covers the Production **Source set** only.
- **File size** covers the Production **Source set** only, and codeint measures it only when the user sets a **File size limit**.
- **Function size** covers the Production **Source set** only, and codeint measures it only when `function_size` or a Production `function_size` gate is configured.
- **Package cycles** covers the Production **Source set** only, and codeint omits it when fewer than two **Workspace** packages hold Production files.
- A **Language plugin** may report **Hazard lines**; **Hazards** counts them without knowing the language.
- A **Metric** may have one or more **Reference ranges**, each for one language family.
- Everything that differs between languages belongs to a **Language plugin**: decision points, imports, workspaces, **Source set** rules, **Flagged line** rules, and **Hazard line** rules.
- A **Metric** value is backed by zero or more **Findings**.
- Every **Metric** carries a positive integer **Metric version** that increases whenever its calculation rules change.
- A **Budget** applies to one **Metric** in one **Source set**.
- A **Ratchet** stores one ceiling and **Metric version** per measured **Metric** and applies to whole-repository runs only.
- A **Baseline** stores the **Finding** identifiers and **Metric version** of each measured **Metric**; a **Budget** applies to the **Findings** that the **Baseline** does not hide.
- Every source file belongs to exactly one **Source set**.
- A **Tooling file** stays in the Production **Source set** for all Production **Metrics** and **Hazards** except **Orphan files** and **Dependency hygiene** dev-in-production checks.
  Listing a **Tooling file** under `entry_points` overrides the **Orphan files** exclusion (not `dev_in_production_dependencies`).

## Flagged ambiguities

- "plugin" and "extension" were both used for the same idea.
  Resolved: **Plugin** is the term; "extension" is avoided.
- "score" was used for both a single Metric value and a blended index.
  Resolved: codeint reports **Metrics** only; it has no blended score.
