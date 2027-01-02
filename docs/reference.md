# codeint reference

This page documents every command, option, exit code, report format, and configuration key of codeint.

See [Feedback budget](./checks/feedback-budget.md) for the checks and warning reports used by codeint's own CI.
[GLOSSARY.md](../GLOSSARY.md) defines every term on this page.
For calling codeint from JavaScript, TypeScript, Rust, or Dart, see [docs/programmatic.md](./programmatic.md).

## GitHub Action comment publishing

If GitHub returns HTTP 403 when the Action creates or updates a pull-request comment, the Action warns and continues.
The Action then enforces the analysis exit code according to `fail-on-regression`.
See the [GitHub Actions guide](./guide/ci-and-github-actions.md) for workflow setup and inputs.

## Sample repository

Every example on this page runs in the same sample repository at `/home/me/shop`.
Branch `main` has two commits:

1. `Add sign`, on 2026-11-02, adds `src/sign.ts` with a Flagged line, `src/types.d.ts` with type declarations only, and `src/broken.ts`, which does not parse.
2. `Add parse`, on 2026-11-09, adds `src/parse.ts` with an eroded function.

`origin/main` points to the same commit as `main`.
Branch `feature` starts at `main` and is checked out.
Its commit `Simplify parse`, on 2026-11-16, makes `src/parse.ts` simple and adds `src/total.ts`.
The working tree adds `src/route.ts`, an eroded function that is not committed.
It also holds a `plugins` folder with four Wasm Plugin files built from the test fixtures: `sample_mini_plugin.wasm` (a valid Language plugin that claims `.mini` files), `sample_long_functions_plugin.wasm` (a valid Metric plugin), `out_of_range_ratio_metric_plugin.wasm` (a Metric plugin that returns a ratio above 1), and `legacy_v0_3_0_language_plugin.wasm` (a Language plugin built against an older contract), plus `plugins/sample.mini`, a source file for the valid Language plugin.

## Commands

### `codeint`

| Command | Meaning |
| ------- | ------- |
| `check` | Measure the working tree and print the report; see [`codeint check`](#codeint-check) |
| `diff` | Compare the working tree, or a head Git ref, with the merge-base of a base Git ref; see [`codeint diff`](#codeint-diff) |
| `trend` | Measure each commit of the main line and print each Metric over time; see [`codeint trend`](#codeint-trend) |
| `impact` | Compute the transitive reverse-dependency blast radius of one or more repository files; see [`codeint impact`](#codeint-impact) |
| `trace` | Find the shortest runtime import path between two files in the repository; see [`codeint trace`](#codeint-trace) |
| `init` | Write a starter `codeint.jsonc`, and with `--adopt` the initial Ratchet and Baseline; see [`codeint init`](#codeint-init) |
| `update` | Update a standalone codeint binary in place from GitHub Releases; see [`codeint update`](#codeint-update) |
| `mcp` | Run a local stdio Model Context Protocol (MCP) server exposing `check`, `diff`, `trend`, `guard`, `impact`, `trace`, `churn`, `coupling`, and `explain` tools; see [`codeint mcp`](#codeint-mcp) |
| `lsp` | Run a local stdio Language Server Protocol (LSP) server publishing editor diagnostics, hover explanations, and inline suppression quickfixes; see [`codeint lsp`](#codeint-lsp) |
| `guard` | Show the architectural boundary zone, allowed and denied target zones, `public_files` constraints, allowed importers, and external-package rules for a file path; see [`codeint guard`](#codeint-guard) |
| `explain` | Explain a Metric, boundary rule, Hazard line rule, or Flagged line rule, including its default limits and remediation steps; see [`codeint explain`](#codeint-explain) |
| `fix` | Apply safe fixes for auto-fixable Findings such as unused and dev-in-production dependencies; see [`codeint fix`](#codeint-fix) |
| `schema` | Print a machine-readable capability manifest of CLI commands, flags, built-in Metrics, output formats, MCP tools, and exit codes; see [`codeint schema`](#codeint-schema) |
| `config` | Inspect the effective active configuration and where each setting came from; see [`codeint config`](#codeint-config) |
| `report` | Re-render a saved `check` or `diff` JSON report into another format or publish a GitHub Checks API check run without re-running analysis; see [`codeint report`](#codeint-report) |
| `doctor` | Run read-only diagnostics on the configuration file, Git repository status, detected languages, Workspace packages, and external Wasm Plugins; see [`codeint doctor`](#codeint-doctor) |
| `agent` | Inspect and configure codeint MCP integration for local coding agents; see [`codeint agent`](#codeint-agent) |
| `plugin` | Check an external Wasm Plugin against the codeint Plugin contract; see [`codeint plugin`](#codeint-plugin) |
| `ratchet` | Manage the repository Ratchet ceilings in `.codeint/ratchet.json`; see [`codeint ratchet`](#codeint-ratchet) |
| `baseline` | Manage the repository Baseline of existing Findings in `.codeint/baseline.json`; see [`codeint baseline`](#codeint-baseline) |
| `state` | Check repository Ratchet and Baseline state files against a base Git ref without weakening; see [`codeint state`](#codeint-state) |
| `churn` | Rank eroded and duplicated files alongside their Git commit churn independently per Metric; see [`codeint churn`](#codeint-churn) |
| `coupling` | Detect pairs of files that repeatedly change together in the same commits and flag direct runtime imports; see [`codeint coupling`](#codeint-coupling) |
| `help` | Print the help of codeint, or of the command that follows it |

| Option | Meaning |
| ------ | ------- |
| `-h, --help` | Print the help of codeint; every command also takes `-h, --help` and prints its own help |
| `-V, --version` | Print the version of codeint |

```sh exit=0
codeint --version
```

```text stdout
codeint 0.16.0
```

```sh exit=0
codeint --help
codeint -h
codeint -V
codeint help
codeint help check
```

### `codeint init`

| Option | Meaning |
| ------ | ------- |
| `--adopt` | Also enable per-file Regression checks, write a zero Budget for each Production and Test Metric that the Baseline records, suggest new-file Budgets, write `.codeint/ratchet.json` and `.codeint/baseline.json` from the current state, and print pull-request CI instructions |
| `--format <FORMAT>` | The configuration file format to write: `jsonc` (default, writes `codeint.jsonc`), `json` (strict comment-free `codeint.json`), `toml` (`codeint.toml` with `#:schema`), or `yaml` (`codeint.yaml` with `# yaml-language-server: $schema=`) |
| `-h, --help` | Print the help of `codeint init` |

`codeint init` writes a starter `codeint.jsonc` (or `codeint.json`, `codeint.toml`, or `codeint.yaml` with `--format`) at the root of the Git repository that contains the current folder:

```sh exit=0
codeint init
```

```text stdout
Wrote /home/me/shop/codeint.jsonc
```

The file links to the JSON schema of the running codeint version, so your editor completes and checks it.
It sets every key to its default, and lists under `languages` each top-level folder or file that a Language plugin measures:

```json file=codeint.jsonc
{
  "$schema": "https://raw.githubusercontent.com/avidianity/codeint/v0.16.0/schema/codeint.schema.json",
  "source_sets": {
    "production": [],
    "test": [],
    "generated": [],
    "vendored": []
  },
  "budgets": {
    "production": {
      // "test_gap": 0.2
    },
    "test": {},
    "generated": {},
    "vendored": {}
  },
  "regression_limits": {},
  "languages": [
    {
      "plugin": "typescript-javascript",
      "include": [
        "src"
      ],
      "exclude": []
    }
  ],
  "coverage_reports": []
}
```

Pass `--format` to choose `jsonc` (the default), `json` (strict comment-free JSON), `toml`, or `yaml`:

```sh exit=0
codeint init --format jsonc
```

```sh exit=0
codeint init --format json
```

```sh exit=0
codeint init --format toml
```

```sh exit=0
codeint init --format yaml
```

When no file belongs to a Language plugin, the file leaves `languages` out, so every Language plugin measures the whole repository.
When a detected Language plugin declares Dialects (such as `sql`), `codeint init` adds a commented `dialects.<language>` hint to the starter file.
`codeint init` also adds a commented-out Import boundary starter block only when high-confidence signals exist:
when built-in Language plugins discover two or more Workspace packages, it suggests commented-out `boundaries.zones` entries for each Workspace package;
in a single-package repository whose Production source files match at least two zones of the `layered`, `hexagonal`, `feature-sliced`, or `bulletproof` preset, it suggests the matching commented-out `boundaries.preset`;
in a flat or custom layout without those signals, it emits no boundary suggestions.
Because the suggested block stays commented out, `codeint check` and `codeint config` pass cleanly immediately after `codeint init`.
`codeint init --adopt` onboards an existing codebase in one step ([Adopting codeint on an existing codebase](./guide/adopting-on-an-existing-codebase.md)).
It writes the same starter `codeint.jsonc` with three differences: `regression_limits.per_file` is `true`, `budgets.production` and `budgets.test` hold a zero Budget for each Metric that the Baseline records, and a commented-out `new_file_budgets` block follows the last key.
It then measures the whole repository once, writes `.codeint/ratchet.json` as `codeint ratchet update` would on a first run, writes `.codeint/baseline.json` as `codeint baseline update` would on a first run, adds the zero Budgets to `codeint.jsonc`, and prints the next steps, including a pull-request workflow.
The zero Budgets cover the Production Metrics that the run measures without extra inputs (Erosion, Cognitive complexity, Duplication, Verbosity, Import cycles, Boundaries, Orphan files, and Hazards), the same Metrics except Orphan files under `budgets.test`, and the four Dependency hygiene Metrics under `budgets`.
A Metric that the run does not measure gets no Budget; Test gap gets none, because codeint never guesses Coverage reports, and its commented `test_gap` line stays.
Because the Baseline hides every existing Finding, `codeint check` compares each zero Budget with the non-baselined ratio, which is `0` on day one, so `codeint check` passes immediately afterward.
A new Finding of a recorded Metric makes the non-baselined ratio positive, so `codeint check` fails with exit code 1 and `the non-baselined production erosion ratio 0.4714 is over its Budget 0`.
That holds even when the same change tidies a legacy Finding, because the new Finding itself fails the Budget.
The Ratchet separately caps each whole-repository ratio, and it alone does not catch such a swap.
`codeint init --adopt` never replaces a file: it stops with exit code 2, before it writes anything, when a configuration file, `.codeint/ratchet.json`, or `.codeint/baseline.json` already exists.
When measuring or writing the state files fails, it removes the files it wrote and exits with code 2; when a removal fails too, the error names every path left behind.
Run `codeint ratchet update` or `codeint baseline update` instead to refresh an existing state file.
When a configuration file already exists, the message points to `codeint ratchet update` and `codeint baseline update`, which create the state files for it.

```sh exit=0
codeint init --adopt
```

```text stdout
Wrote /home/me/shop/codeint.jsonc
Wrote /home/me/shop/.codeint/ratchet.json (7 Metric ceilings)
Wrote /home/me/shop/.codeint/baseline.json (2 existing Findings)

Next steps:
1. Commit codeint.jsonc and the .codeint folder.
2. Run codeint check locally and in your coding agent loop; the Baseline hides the existing Findings, and the zero Budgets in codeint.jsonc (production, test, and dependency Metrics) fail on any new Finding of a Metric the Baseline records; the Ratchet separately caps each whole-repository ratio.
3. Save this as .github/workflows/codeint.yml to gate every pull request:

name: codeint

on:
  pull_request:

permissions:
  contents: read
  pull-requests: write

jobs:
  codeint:
    runs-on: ubuntu-24.04
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1
        with:
          fetch-depth: 0
      - uses: avidianity/codeint@main
        with:
          version: v0.16.0

4. After you fix legacy code, run codeint ratchet update and codeint baseline update, and commit the result.
5. To hold every new file to a strict bar, uncomment new_file_budgets in codeint.jsonc.

Guide: https://github.com/avidianity/codeint/blob/main/docs/guide/adopting-on-an-existing-codebase.md
```

`codeint init` never replaces an existing configuration file at any of the ten supported paths.
With this `codeint.json` in place:

```json codeint.json
{}
```

`codeint init` stops with exit code 2:

```sh exit=2
codeint init
```

```text stderr
codeint: /home/me/shop/codeint.json already exists, and codeint init never replaces it
Edit the existing codeint.json, or delete it and run codeint init again.
```

### `codeint check`

| Argument | Meaning |
| -------- | ------- |
| `[PATH]` | A folder inside the Git repository to measure; the current folder by default |

| Option | Meaning |
| ------ | ------- |
| `--package <PATH>` | Scope measurement and output to this Workspace package |
| `--output <FILE>` | Write the report to this file instead of standard output |
| `--all` | List every Finding instead of the 20 worst per Metric |
| `--format <FORMAT>` | The format of the report: `toon`, the default, `text`, `json`, `sarif`, `markdown`, or `codeclimate`; overrides `format` in the configuration file; see [Report formats](#report-formats) |
| `--owner <OWNER>` | Include only Findings whose `CODEOWNERS` owner matches this pattern |
| `--coverage-report <PATH>` | Path to an LCOV or Cobertura XML Coverage report; may repeat; when present, replaces `coverage_reports` from the configuration file; see [Test gap](#test-gap) |
| `--mutation-report <PATH>` | Path to a `mutation-testing-report-schema` JSON Mutation report; may repeat; when present, replaces `mutation_reports` from the configuration file; see [Mutation gap](#mutation-gap) |
| `--ignore-baseline` | Show every Finding and evaluate Budgets on every Finding, as if `.codeint/baseline.json` did not exist; see [`codeint baseline`](#codeint-baseline) |
| `-h, --help` | Print the help of `codeint check` |

`codeint check` measures the working tree, including uncommitted and untracked files, and prints the report:

```sh exit=0
codeint check
```

```text stdout
files: 4
source_lines: 39
source_sets:
  production:
    files: 4
    source_lines: 39
    erosion:
      ratio: 0.7986
      metric_version: 4
      reference_range:
        low: 0.187
        high: 0.671
        source: "codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651"
      eroded_function_mass: 67.8823
      total_function_mass: 85.0032
      findings[1]:
        - id: f0740d06c0975d68
          path: src/route.ts
          line: 1
          end_line: 18
          name: route
          cyclomatic_complexity: 16
          cognitive_complexity: 15
          source_lines: 18
          function_mass: 67.8823
          actions[2]: extract-function,simplify-branching
          auto_fixable: false
    cognitive_complexity:
      ratio: 0
      metric_version: 4
      reference_range:
        low: 0.121
        high: 0.532
        source: "codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651"
      complex_cognitive_complexity: 0
      total_cognitive_complexity: 20
      findings: []
    duplication:
      ratio: 0
      metric_version: 4
      reference_range:
        low: 0.02
        high: 0.329
        source: "codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651"
      clone_lines: 0
      clone_groups: []
    verbosity:
      ratio: 0.0256
      metric_version: 5
      reference_range:
        low: 0
        high: 0.002
        source: "codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651"
      verbose_lines: 1
      flagged_lines: 1
      findings[1]:
        - id: 2a57800b29941394
          path: src/sign.ts
          line: 4
          rule: else-after-return
          actions[3]: collapse-verbose-line,delete-redundant-code,suppress-line
          auto_fixable: false
    import_cycles:
      ratio: 0
      metric_version: 5
      reference_range:
        low: 0
        high: 0.182
        source: "codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651"
      modules_in_import_cycles: 0
      modules: 4
      findings: []
      unresolved_imports:
        count: 0
        imports: []
    unresolved_imports:
      ratio: 0
      metric_version: 1
      unresolved_imports: 0
      runtime_imports: 0
      findings: []
    hazards:
      ratio: 0
      metric_version: 4
      hazard_lines: 0
      source_lines: 39
      findings: []
test_gap_note: Test gap is not measured because no Coverage report was named.
mutation_gap_note: Mutation gap is not measured because no Mutation report was named.
crap_note: CRAP is not measured because no Coverage report was named.
skipped[1]{path,reason}:
  src/broken.ts,"cannot parse: Unexpected token at line 1, column 23"
declaration_only[1]: src/types.d.ts
```

codeint measures the files that Git does not ignore.
It measures each regular file once and follows repository-contained symbolic links when resolving imports, across both the working tree and Git commits.
Symbolic links that escape the repository, point to a missing target, or form a cycle are never followed and are named under `file_diagnostics`.
It does not measure Git submodules, and skips files that are not valid UTF-8.
It lists each file it cannot parse under `skipped`, and each file that holds only type declarations under `declaration_only`.
When `--coverage-report` or `coverage_reports` names one or more Coverage reports, `codeint check` reports Test gap (`test_gap`) for the Production Source set, per language, and per Workspace package, with Findings ordered heaviest untested Function mass first, and prints one note naming any unmatched report paths.
When no Coverage report is named, or when no report covers a language, Test gap is absent (never `0` or `1`) and the report states why in one line; see [Test gap](#test-gap).

These commands measure the same repository with other options:

```sh exit=0
codeint check src
codeint check --all
codeint check --owner @team
codeint check --coverage-report coverage/lcov.info
codeint check --mutation-report reports/mutation.json
codeint check --ignore-baseline
codeint check --format markdown --output report.md
```

A `PATH` that does not exist stops the run with exit code 2:

```sh exit=2
codeint check missing
```

```text stderr
codeint: missing does not exist
Pass a folder that exists, or leave the path out to measure the current folder.
```

Passing `--package <PATH>` in a repository without that Workspace package stops the run with exit code 2:

```sh exit=2
codeint check --package packages/missing
```

### `codeint diff`

| Argument | Meaning |
| -------- | ------- |
| `<BASE_REF>` | The base Git ref, such as `main` or `origin/main`; codeint measures its merge-base with the head |

| Option | Meaning |
| ------ | ------- |
| `--head <REF>` | Measure this Git ref from Git objects instead of the working tree; the merge-base is then taken with this ref instead of HEAD |
| `--rename-threshold <PERCENT>` | Minimum similarity percentage (`0` to `100`, default `50`) to treat a deleted and added file pair as a rename; `0` disables rename detection |
| `--package <PATH>` | Scope measurement and output to this Workspace package |
| `--output <FILE>` | Write the report to this file instead of standard output |
| `--all` | List every Finding instead of the 20 worst per Metric |
| `--format <FORMAT>` | The format of the report: `toon`, the default, `text`, `json`, `sarif`, `markdown`, or `codeclimate`; overrides `format` in the configuration file |
| `--owner <OWNER>` | Include only Findings whose `CODEOWNERS` owner matches this pattern |
| `-h, --help` | Print the help of `codeint diff` |

`codeint diff {base-ref}` compares the working tree with the merge-base of the base ref and HEAD.
In the sample repository, the working tree adds the eroded function of `src/route.ts`, so the comparison finds a [Regression](#regressions) and exits with code 1:

```sh exit=1
codeint diff main
```

```text stdout
base:
  ref: main
  merge_base: 2ef203655bd71559d3e54d1ab60a2390fb90674c
head: working tree
source_sets:
  production:
    erosion:
      base_ratio: 0.8946
      head_ratio: 0.7986
      metric_version: 4
      new[1]:
        - id: f0740d06c0975d68
          path: src/route.ts
          line: 1
          end_line: 18
          name: route
          cyclomatic_complexity: 16
          cognitive_complexity: 15
          source_lines: 18
          function_mass: 67.8823
          actions[2]: extract-function,simplify-branching
          auto_fixable: false
      resolved[1]:
        - id: 1b3d7d358ce8632e
          path: src/parse.ts
          line: 1
          end_line: 14
          name: parse
          cyclomatic_complexity: 12
          cognitive_complexity: 11
          source_lines: 14
          function_mass: 44.8999
          actions[2]: extract-function,simplify-branching
          auto_fixable: false
      unchanged: 0
    cognitive_complexity:
      base_ratio: 0
      head_ratio: 0
      metric_version: 4
      new: []
      resolved: []
      unchanged: 0
    duplication:
      base_ratio: 0
      head_ratio: 0
      metric_version: 4
      new: []
      resolved: []
      unchanged: 0
    verbosity:
      base_ratio: 0.0476
      head_ratio: 0.0256
      metric_version: 5
      new: []
      resolved: []
      unchanged: 1
    import_cycles:
      base_ratio: 0
      head_ratio: 0
      metric_version: 5
      new: []
      resolved: []
      unchanged: 0
    unresolved_imports:
      base_ratio: 0
      head_ratio: 0
      metric_version: 1
      new: []
      resolved: []
      unchanged: 0
    hazards:
      base_ratio: 0
      head_ratio: 0
      metric_version: 4
      new: []
      resolved: []
      unchanged: 0
regressions[1]{source_set,metric,rule,base,head,new_findings,ratio_rise_limit}:
  production,erosion,numerator_rise,44.8999,67.8823,1,0.01
next_steps[1]: codeint explain erosion
```

```text stderr
codeint: the production erosion numerator eroded_function_mass rose from 44.8999 to 67.8823
```

codeint reads the merge-base straight from Git objects, so it never checks out a commit and leaves the working tree and the index as they are.
The working tree side includes uncommitted and untracked changes, and leaves out the files that Git ignores, as `codeint check` does.
Commits added to the base branch after your branch started are not part of the comparison, because the merge-base comes before them.

Both sides use the configuration file of the working tree, so the comparison shows changes in the code, not in the configuration.
Both sides follow the same file rules as `codeint check`.
`codeint diff` measures Test gap only for the Production [new-file Budget](#new-file-budgets).
When a Coverage report is named, the report explains that Test gap is left out of the base and head comparison.

The report classifies each Finding by its `id`, surrounding-line context anchors, and detected file renames: new when only the head side has it, resolved when only the merge-base has it, and unchanged when both have it.
By default (`--rename-threshold 50`), `codeint diff` detects exact and similar file renames in process (for both the working tree and `--head`), keeps pre-existing Findings in renamed files classified as unchanged and hidden by `.codeint/baseline.json`, excludes rename destinations from `new_file_budgets`, and remaps `per_file` base numerators across renames.
Pass `--rename-threshold 0` to disable rename detection, or a higher percentage up to `100` to require closer similarity; values above `100` fail with exit code 2.
For each Metric of each Source set, it shows the ratio on both sides, the new and the resolved Findings, worst first, and the number of unchanged Findings.
It lists at most 20 new and 20 resolved Findings per Metric, and counts the rest in `new_left_out` and `resolved_left_out`; `--all` lists every one.
`--format text`, `--format json`, and `--format markdown` print the same comparison.
`--format sarif` and `--format codeclimate` list only the new Findings, so code scanning and GitLab Code Quality annotate what the change added.
Both also hold the used and unmatched entries of [Accepted test removals](#accepted-test-removals): SARIF as properties of the run, and Code Climate as `info` issues.

```sh exit=1
codeint diff origin/main --all
codeint diff main --rename-threshold 50
codeint diff main --format text
codeint diff main --format json
codeint diff main --format markdown
codeint diff main --format sarif --output diff.sarif
codeint diff main --format codeclimate --output gl-code-quality-report.json
```

A base ref that names no commit stops the run with exit code 2 and names the ref:

```sh exit=2
codeint diff no-such-branch
```

```text stderr
codeint: the Git ref "no-such-branch" does not name a commit in this repository: couldn't parse revision, input="no-such-branch": Reference "no-such-branch" could not be found: NotFound
Pass a branch, tag, or commit that exists in this repository; fetch it first when it lives on a remote: git fetch origin main
```

Passing `--package <PATH>` for a Workspace package that does not exist stops the run with exit code 2:

```sh exit=2
codeint diff main --package packages/missing
```

#### Compare two refs

`--head {ref}` measures a second ref instead of the working tree, so you can compare two commits or two branches.
The commit of `feature` only makes `src/parse.ts` simpler, so this comparison passes:

```sh exit=0
codeint diff main --head feature
```

```text stdout
base:
  ref: main
  merge_base: 2ef203655bd71559d3e54d1ab60a2390fb90674c
head:
  ref: feature
  commit: e3bc223e22791aa541f8104438ce1606515231ce
source_sets:
  production:
    erosion:
      base_ratio: 0.8946
      head_ratio: 0
      metric_version: 4
      new: []
      resolved[1]:
        - id: 1b3d7d358ce8632e
          path: src/parse.ts
          line: 1
          end_line: 14
          name: parse
          cyclomatic_complexity: 12
          cognitive_complexity: 11
          source_lines: 14
          function_mass: 44.8999
          actions[2]: extract-function,simplify-branching
          auto_fixable: false
      unchanged: 0
    cognitive_complexity:
      base_ratio: 0
      head_ratio: 0
      metric_version: 4
      new: []
      resolved: []
      unchanged: 0
    duplication:
      base_ratio: 0
      head_ratio: 0
      metric_version: 4
      new: []
      resolved: []
      unchanged: 0
    verbosity:
      base_ratio: 0.0476
      head_ratio: 0.0476
      metric_version: 5
      new: []
      resolved: []
      unchanged: 1
    import_cycles:
      base_ratio: 0
      head_ratio: 0
      metric_version: 5
      new: []
      resolved: []
      unchanged: 0
    unresolved_imports:
      base_ratio: 0
      head_ratio: 0
      metric_version: 1
      new: []
      resolved: []
      unchanged: 0
    hazards:
      base_ratio: 0
      head_ratio: 0
      metric_version: 4
      new: []
      resolved: []
      unchanged: 0
```

codeint reads the head ref from Git objects too, so neither the working tree nor HEAD takes part.
The merge-base is the merge-base of the base ref and the head ref.
Both sides still use the configuration file of the working tree, never the one in a commit.
So the classification matches running `codeint check` on a checkout of each side, when each checkout has that same configuration file.

A head ref that names no commit, or that shares no history with the base ref, stops the run with exit code 2:

```sh exit=2
codeint diff main --head no-such-branch
```

```text stderr
codeint: the Git ref "no-such-branch" does not name a commit in this repository: couldn't parse revision, input="no-such-branch": Reference "no-such-branch" could not be found: NotFound
Pass a branch, tag, or commit that exists in this repository; fetch it first when it lives on a remote: git fetch origin main
```

When a repository has a `CODEOWNERS` file (`.github/CODEOWNERS`, `CODEOWNERS`, or `docs/CODEOWNERS`), codeint attaches matched owners to Findings and `--owner <OWNER>` filters Findings to those matching the pattern:

```sh exit=1
codeint diff main --owner @team
```

#### Regressions

A Regression is a Metric that got worse from the merge-base to the head side by more than its limit.
`codeint diff` checks each Metric of each Source set against three default rules:

- Any new Finding on Import cycles, Boundaries, Orphan files, Unresolved imports, Unused exports, Export hygiene, Hazards, or Dependency hygiene is a Regression (`any_new_finding`, plus numerator rise).
- A ratio rise over 0.01 is a Regression.
  codeint compares the ratios as the report shows them, rounded to four decimal places, so a rise of exactly 0.01 passes when the numerator does not rise.
- Any numerator rise (rounded to four decimal places) is a Regression (`numerator_rise`), even when no new Finding identifier appeared.
  The numerator is `eroded_function_mass`, `complex_cognitive_complexity`, `clone_lines`, `verbose_lines`, `modules_in_import_cycles`, `boundary_findings`, `orphan_files`, `unresolved_imports`, `unused_exports`, `unused_members`, `export_hygiene_findings`, `excess_lines`, `hazard_lines`, `unused`, `unlisted`, or `dev_in_production`.
  A Finding that only moves to another file, so the numerator stays the same, is not a Regression under `numerator_rise`.
- When `regression_limits.per_file` is `true` (`false` by default), `codeint diff` also compares file-level Metric numerators and Findings for every modified file.
  If any individual modified file worsens, `codeint diff` reports a per-file Regression naming that file, Metric, base value, and head value even when another file shrank enough to keep the repository total flat or lower.

[`regression_limits`](#regression-limits) in the configuration file changes these limits.
`codeint diff` also applies the [Budgets](#budgets) of the configuration file to the head side, as `codeint check` does.

When a Budget or a Regression fails, codeint still writes the whole report, lists each failure under `over_budget` or `regressions`, names it on standard error, and exits with code 1.
Each Regression names its rule and its base and head values: the ratios for `ratio_rise` and `new_findings`, the repository numerators for `numerator_rise`, and the file-level numerators alongside `file` for `per_file_numerator_rise` and `per_file_new_findings`.
In SARIF output, per-file Regressions also appear under `runs[0].properties.perFileRegressions`.
`ratio_rise_limit` is the ratio rise limit of the Metric in that Source set.
The output of `codeint diff main` [above](#codeint-diff) shows a Regression.
With no failure, the report has no `over_budget` or `regressions` key, and codeint exits with code 0.

### `codeint trend`

| Option | Meaning |
| ------ | ------- |
| `--since <YYYY-MM-DD>` | Measure every main-line commit committed on or after this day, in UTC, instead of the latest 20 |
| `--commits <COUNT>` | Measure at most this many latest main-line commits from HEAD instead of the latest 20 |
| `--output <FILE>` | Write the report to this file instead of standard output |
| `--format <FORMAT>` | The format of the report: `toon`, the default, `text`, `json`, or `markdown`; overrides `format` in the configuration file |
| `-h, --help` | Print the help of `codeint trend` |

`codeint trend` measures each commit of the main line of the current branch and prints each Metric over time, oldest commit first:

```sh exit=0
codeint trend
```

```text stdout
commits: 3
metric_versions:
  cognitive_complexity: 4
  duplication: 4
  erosion: 4
  hazards: 4
  import_cycles: 5
  unresolved_imports: 1
  verbosity: 5
source_sets:
  production[3]{commit,committed_on,files,erosion,cognitive_complexity,duplication,verbosity,import_cycles,unresolved_imports,hazards}:
    2864291867e0e3a3ef91cd050c1893d5ae9eb809,2026-11-02,1,0,0,0,0.1429,0,0,0
    2ef203655bd71559d3e54d1ab60a2390fb90674c,2026-11-09,2,0.8946,0,0,0.0476,0,0,0
    e3bc223e22791aa541f8104438ce1606515231ce,2026-11-16,3,0,0,0,0.0476,0,0,0
```

The main line is the first-parent history of HEAD: a merge commit is a row, and the commits of the branch it merged are not.
Without `--since` or `--commits`, codeint measures the latest 20 commits of the main line.
`--commits <COUNT>` measures at most `<COUNT>` latest main-line commits from HEAD (for counts below, equal to, or above 20):

```sh exit=0
codeint trend --commits 2
```

Passing `--commits 0` or combining `--since` and `--commits` stops the run with exit code 2.
`--since {YYYY-MM-DD}` measures every main-line commit committed on or after the start of that day in UTC, with no limit on the count:

```sh exit=0
codeint trend --since 2026-11-05
```

```text stdout
commits: 2
metric_versions:
  cognitive_complexity: 4
  duplication: 4
  erosion: 4
  hazards: 4
  import_cycles: 5
  unresolved_imports: 1
  verbosity: 5
source_sets:
  production[2]{commit,committed_on,files,erosion,cognitive_complexity,duplication,verbosity,import_cycles,unresolved_imports,hazards}:
    2ef203655bd71559d3e54d1ab60a2390fb90674c,2026-11-09,2,0.8946,0,0,0.0476,0,0,0
    e3bc223e22791aa541f8104438ce1606515231ce,2026-11-16,3,0,0,0,0.0476,0,0,0
```

codeint compares the committer date, the date that `git log --since` uses, and scans up to 14 days earlier than that day before stopping so out-of-order commit timestamps do not truncate newer commits.
In a shallow clone, the trend stops at the oldest commit the clone has.

The report has one table per Source set, with one row per commit.
Each row shows the commit, the day it was committed in UTC, the number of measured files, and the ratio of each Metric.
A Source set appears only when at least one commit of the trend has a file in it.
`--format text`, `--format json`, and `--format markdown` print the same rows:

```sh exit=0
codeint trend --format text
codeint trend --format markdown
codeint trend --format json --output trend.json
```

A trend lists no Findings, so it has no SARIF format; run `codeint diff` for the Findings of a change.
A trend applies no Budget and no Regression limit, and exits with code 0 when it measures every commit.
`codeint trend` computes Test gap for no commit; when a Coverage report is named, it prints one line stating that Test gap is left out because a Coverage report exists only for the code under measurement.
A day that is not a real day stops the run with exit code 2:

```sh exit=2
codeint trend --since 2026-02-30
```

```text stderr
error: invalid value '2026-02-30' for '--since <YYYY-MM-DD>': "2026-02-30" is not a real day written as YYYY-MM-DD, such as 2026-01-31

For more information, try '--help'.
```

codeint reads each commit from Git objects, so it never checks out a commit and never touches the working tree; uncommitted changes are not part of a trend.
Every commit uses the configuration file of the working tree, as `codeint diff` does.
Each commit goes through the [result cache](#result-cache), so a repeated trend measures only the commits that are new since the last run.

### `codeint impact`

| Argument | Meaning |
| -------- | ------- |
| `[PATH]...` | Repository file paths to analyze |

| Option | Meaning |
| ------ | ------- |
| `--changed <BASE_REF>` | Analyze files changed since the merge-base of this Git ref and HEAD |
| `--depth <N>` | Maximum reverse-dependency hop distance to traverse |
| `--package <PATH>` | Scope reported dependents to this Workspace package |
| `--output <FILE>` | Write the report to this file instead of standard output |
| `--format <FORMAT>` | The format of the report: `toon`, the default, `json`, or `text` |
| `-h, --help` | Print the help of `codeint impact` |

`codeint impact` computes the transitive reverse-dependency blast radius of one or more repository files, distinguishing direct dependents (distance 1) from transitive dependents (distance 2 or more), separating Production dependents from Test dependents, and listing affected Workspace packages.
When `--changed <BASE_REF>` includes files deleted since the merge-base, `codeint impact` includes those deleted measured files as targets and resolves their reverse dependents from the merge-base import graph:

```sh exit=0
codeint impact src/sign.ts
codeint impact --changed main
codeint impact src/sign.ts --depth 1 --format text
codeint impact src/sign.ts --format toon
codeint impact src/sign.ts --format json --output impact.json
```

Passing `--package <PATH>` for a Workspace package that does not exist stops the run with exit code 2:

```sh exit=2
codeint impact src/sign.ts --package packages/missing
```

### `codeint trace`

TypeScript and JavaScript trace paths follow the package export condition for each runtime import.
Static imports, re-exports, and `import()` match `import`.
Literal `require()` calls and TypeScript import assignments with `require()` match `require`.

| Argument | Meaning |
| -------- | ------- |
| `<FROM>` | Repository-relative path of the starting module, or `PATH:EXPORT` to trace an exported symbol |
| `[TO]` | Repository-relative path of the target module (omit when tracing an export) |

| Option | Meaning |
| ------ | ------- |
| `--export <NAME>` | Trace why an exported symbol in `<FROM>` is used or unused |
| `--all` | List all shortest runtime import paths up to `--max-paths` |
| `--max-paths <COUNT>` | Maximum number of shortest paths to list when `--all` is set |
| `--package <PATH>` | Scope the query to this Workspace package |
| `--output <FILE>` | Write the report to this file instead of standard output |
| `--format <FORMAT>` | The format of the report: `toon`, the default, `json`, or `text` |
| `-h, --help` | Print the help of `codeint trace` |

`codeint trace` finds the shortest runtime import path connecting two measured files in the working tree.
PHP PSR-4 imports follow the closest `composer.json` and its declared local Composer path dependencies.
When applications resolve a shared package's import to different files, codeint keeps all of those targets.
When `<FROM>` or `<TO>` is a Production file that its Language plugin marks as a program start, the report names `"program-start mark"` as the entry-point reason in `from_entry_point` or `to_entry_point` (and `Entry point: <path> (program-start mark)` in `text` format).
When a step on a traced path comes from one import that leads to several files, the report lists that import and every file it leads to in `multi_file_imports` (and `Import <specifier> in <importer> leads to: <targets>` in `text` format).
When no runtime import path connects them, it reports `connected: false` and exits with code 0:

```sh exit=0
codeint trace src/sign.ts src/parse.ts
```

```text stdout
from: src/sign.ts
to: src/parse.ts
connected: false
shortest_distance: null
paths: []
truncated: false
```

These commands exercise `--all`, `--max-paths`, `--output`, and each output format:

```sh exit=0
codeint trace src/sign.ts src/parse.ts --format toon
codeint trace src/sign.ts src/parse.ts --format text
codeint trace src/sign.ts src/parse.ts --all --max-paths 5 --format json --output trace.json
codeint trace src/parse.ts --export parse --format text
```

Passing `--package <PATH>` for a Workspace package that does not exist stops the run with exit code 2:

```sh exit=2
codeint trace src/sign.ts src/parse.ts --package packages/missing
```

### `codeint update`

| Option | Meaning |
| ------ | ------- |
| `--check` | Check whether a newer release is available without modifying the binary |
| `--version <TAG>` | Install this release tag, such as `v0.1.0`, instead of the latest release |
| `-h, --help` | Print the help of `codeint update` |

`codeint update` downloads the matching platform archive and `SHA256SUMS` from GitHub Releases, verifies the SHA-256 digest before touching the binary, and atomically replaces a standalone `codeint` executable in place.
When run inside a repository whose configuration file uses the codeint schema URL (`$schema` in JSON/JSONC, `#:schema` or top-level `$schema` in TOML, or `# yaml-language-server: $schema=` or top-level `$schema` in YAML), `codeint update` also updates that schema tag to match the installed release.
If the running binary lives inside `node_modules`, `codeint update` refuses to overwrite it and exits `2` with the package-manager update command instead.

```sh exit=0
codeint update --check --version v0.11.0
```

```text stdout
Update available: v0.16.0 -> v0.11.0
```

### `codeint mcp`

| Option | Meaning |
| ------ | ------- |
| `-h, --help` | Print the help of `codeint mcp` |

`codeint mcp` runs a local Model Context Protocol (MCP) server over standard input and standard output with no open network port.
It exposes nine read-only tools (`check`, `diff`, `trend`, `guard`, `impact`, `trace`, `churn`, `coupling`, and `explain`) so coding agents can measure Software entropy and Hazards, inspect architectural boundaries, reverse-dependency blast radius, and import paths, rank high-churn eroded or duplicated files, detect co-change coupling, explain Metrics and rules, and fix Regressions before opening a pull request.
Every MCP tool accepts an optional `format` argument (`"toon"`, the default, or `"json"`) and ignores the repository-configured `format` key so coding agents receive compact TOON output by default while callers that require strict JSON can pass `"format": "json"`.
Invalid `format` values and `trace` calls with `max_paths` less than `1` are rejected during argument validation, and all nine tools return MCP-tailored error remedies that name MCP arguments instead of CLI flags.
The `check` MCP tool takes `path`, `package`, `coverage_reports`, `all`, `ignore_baseline` (boolean, `false` by default; the same meaning as `codeint check --ignore-baseline`), and `format`.
Its stale-Baseline error names `ignore_baseline: true` as the way to show every Finding.
It uses `coverage_reports` from the configuration file, returning Test gap (or its absent form and reason), Test gap Findings ordered heaviest untested Function mass first, any Test gap Budget failure, and the missing-report error when `budgets.production.test_gap` is set with Test gap absent.
When a measured language defines Hazard line rules (such as SQL), `check`, `diff`, and `trend` also return `hazards`, `check` and `diff` return Hazard line Findings (path, line, and rule name only), and `check` returns `scope_summaries` and `file_diagnostics`.
When standard input closes, the server exits with code 0:

```sh exit=0
codeint mcp
```

### `codeint lsp`

| Option | Meaning |
| ------ | ------- |
| `-h, --help` | Print the help of `codeint lsp` |

`codeint lsp` runs a local Language Server Protocol (LSP) server over standard input and standard output using JSON-RPC 2.0 `Content-Length` framing with no open network port.
It publishes diagnostics (`textDocument/publishDiagnostics`) for Findings in open files on `textDocument/didOpen` and `textDocument/didSave`, and clears diagnostics on `textDocument/didClose`.
The server keeps loaded configuration, plugins, and per-file lowering outputs in memory so saving a file re-lowers only changed files.
`textDocument/hover` explains the Metric at the cursor and links the matching section of `docs/reference.md`.
`textDocument/codeAction` offers a `quickfix` action that inserts an inline suppression comment (`codeint-ignore-next-line` or `codeint-ignore-file`) using the file language's comment syntax.
When standard input closes or the client sends `exit`, the server exits with code 0:

```sh exit=0
codeint lsp
```

### `codeint guard`

| Argument | Meaning |
| -------- | ------- |
| `<PATH>` | Path to an existing or planned file inside the Git repository |

| Option | Meaning |
| ------ | ------- |
| `--format <FORMAT>` | The format of the output: `text`, the default, `toon`, or `json` |
| `-h, --help` | Print the help of `codeint guard` |

`codeint guard <path>` evaluates the architectural boundary rules (both internal zone rules and `allow_external`/`deny_external` external-package rules) in the configuration file for an existing or planned file path without requiring the file to exist on disk.

```sh exit=0
codeint guard src/route.ts
codeint guard src/route.ts --format text
codeint guard src/route.ts --format toon
codeint guard src/route.ts --format json
```

### `codeint explain`

| Argument | Meaning |
| -------- | ------- |
| `<TOPIC>` | Metric key, boundary rule kind, Hazard line rule, or Flagged line rule to explain |

| Option | Meaning |
| ------ | ------- |
| `--format <FORMAT>` | The format of the output: `text`, the default, `toon`, or `json` |
| `-h, --help` | Print the help of `codeint explain` |

`codeint explain <topic>` prints the meaning, default limits, machine-readable remediation `actions`, `auto_fixable` flag, and ordered fix steps for a built-in Metric, boundary rule kind (`zone_rule`, `external_package`, `public_files`, `unzoned_file`), Hazard line rule, or Flagged line rule.
It works offline and outside a Git repository.

```sh exit=0
codeint explain erosion
codeint explain erosion --format text
codeint explain erosion --format toon
codeint explain erosion --format json
```

### `codeint fix`

| Argument | Meaning |
| -------- | ------- |
| `[PATH]` | A folder inside the Git repository to fix; the current folder by default |

| Option | Meaning |
| ------ | ------- |
| `--dry-run` | Print a unified diff of every planned fix without modifying any file |
| `--only <METRIC>` | Limit fixes to the given Metric: `unused_dependencies` or `dev_in_production_dependencies`; may repeat or use commas |
| `-h, --help` | Print the help of `codeint fix` |

`codeint fix` applies safe manifest edits for auto-fixable dependency Findings while preserving formatting and comments.
It removes unused dependencies from `package.json`, `pubspec.yaml`, `Cargo.toml`, `pyproject.toml`, `composer.json`, `go.mod`, and `.csproj`.
It moves dev-in-production dependencies to the runtime section in `package.json`, `pubspec.yaml`, `Cargo.toml`, `pyproject.toml`, and `composer.json`.
Pass `--dry-run` to preview every change as a unified diff without writing to disk.

```sh exit=0
codeint fix --dry-run
codeint fix --dry-run --only unused_dependencies
codeint fix --dry-run --only dev_in_production_dependencies
codeint fix --dry-run --only unused_dependencies,dev_in_production_dependencies
codeint fix . --dry-run
```

### `codeint schema`

| Option | Meaning |
| ------ | ------- |
| `--output <FILE>` | Write the schema manifest to this file instead of standard output |
| `--format <FORMAT>` | The format of the schema manifest: `json`, the default, or `toon` |
| `-h, --help` | Print the help of `codeint schema` |

`codeint schema` prints a deterministic, machine-readable manifest describing the running binary version, every CLI command and flag, built-in Metrics, Source sets, built-in Language plugins, output formats, MCP tools, and exit codes.
It is derived directly from live CLI and MCP definitions, works outside a Git repository, and stays 100% local and offline.

```sh exit=0
codeint schema
codeint schema --format json
codeint schema --format toon
codeint schema --output schema.json
```

### `codeint config`

| Argument | Meaning |
| -------- | ------- |
| `[PATH]` | A folder inside the Git repository to inspect; the current folder by default |

| Option | Meaning |
| ------ | ------- |
| `--resolved` | Print the effective active configuration and per-field provenance |
| `--format <FORMAT>` | The format of the output: `text`, the default, `toon`, or `json` |
| `--budget <SPEC>` | Override a Budget ratio as `SOURCE_SET.METRIC=RATIO` |
| `--source-set <SPEC>` | Override a Source set glob as `SOURCE_SET=GLOB` |
| `--plugin-memory-mb <MB>` | Override the memory limit in MiB of each Plugin call, `plugin_limits.memory_mb` (1 to 4096) |
| `--plugin-timeout-ms <MS>` | Override the time limit in milliseconds of each Plugin call, `plugin_limits.timeout_ms` (1 to 300000) |
| `-h, --help` | Print the help of `codeint config` |

`codeint config --resolved` prints every effective active setting merged from built-in defaults, the configuration file, and CLI overrides alongside its provenance (`default`, `file`, or `cli`).

```sh exit=0
codeint config --resolved
codeint config --resolved src --format text
codeint config --resolved --format toon
codeint config --resolved --format json --budget production.erosion=0.25 --source-set test=spec/** --plugin-memory-mb 128 --plugin-timeout-ms 10000
```

### `codeint report`

| Argument | Meaning |
| -------- | ------- |
| `<INPUT>` | Path to a saved `check` or `diff` JSON report, or `-` to read from standard input |

| Option | Meaning |
| ------ | ------- |
| `--output <FILE>` | Write the report to this file instead of standard output |
| `--all` | List every Finding in text output instead of capping at 5 per Metric (and include passing Workspace packages on `check` and resolved Findings on `diff`) |
| `--format <FORMAT>` | The format of the report: `toon`, the default, `text`, `json`, `sarif`, `markdown`, or `codeclimate`; overrides `format` in the configuration file |
| `--check-run` | Render GitHub Checks API check run requests as JSON without calling the network |
| `--publish-check-run` | Publish a GitHub Checks API check run using `GITHUB_TOKEN` or `GH_TOKEN` from the environment |
| `--check-run-base <REF>` | Base Git ref used to find changed lines for check run annotations (defaults to the saved diff report's `base.merge_base` or `origin/$GITHUB_BASE_REF`) |
| `--check-run-head-sha <SHA>` | Commit SHA or Git ref to attach the check run to (defaults to `GITHUB_SHA`, the diff report's head commit, or `HEAD`) |
| `--check-run-name <NAME>` | Name of the GitHub check run (`codeint` by default) |
| `--check-run-conclusion <MODE>` | Check run conclusion when Findings or gate failures exist: `auto` (the default: `neutral` for Findings with passing gates, `failure` when a gate fails), `neutral`, or `failure`; clean runs always conclude `success` |
| `--check-run-limit <COUNT>` | Maximum total line annotations across all 50-annotation Checks API requests (`250` by default); overflow Findings appear in the summary |
| `--check-run-repo <REPO>` | GitHub repository (`owner/repo`) for `--publish-check-run` (defaults to `GITHUB_REPOSITORY`) |
| `-h, --help` | Print the help of `codeint report` |

`codeint report` re-renders a saved `codeint check --format json` or `codeint diff --format json` payload into another format without re-running analysis, or builds and optionally publishes a GitHub Checks API check run ([ADR 0040](./adr/0040-github-checks-api-check-run.md)).
Pass `-` as `<INPUT>` to read the JSON payload from standard input.
`--format text` prints the same concise monochrome text summary as `codeint check --format text` and `codeint diff --format text`, and `--all` matches `check --all --format text` and `diff --all --format text` byte for byte.
When `--format` is omitted inside a Git working tree, `codeint report` reads `format` from the repository's configuration; outside any Git repository or inside a bare Git repository, it falls back to `toon`.
Offline mode stays the default: `--check-run` prints the batched Checks API `POST` and `PATCH` requests (50 annotations per request) as JSON with no network calls, annotating only Findings on lines changed against the base ref and listing remaining Findings, overflow Findings, and gate failures in the summary.
`--publish-check-run` sends those requests to GitHub using `GITHUB_TOKEN` or `GH_TOKEN` from the environment (never as a CLI argument) and requires `checks: write` permission.

```sh exit=0
codeint report report.json --format toon
codeint report report.json --format json
codeint report report.json --format sarif --output report.sarif
codeint report report.json --format codeclimate --output gl-code-quality-report.json
codeint report report.json --format markdown
codeint report report.json --format text
codeint report report.json --format text --all
codeint report report.json --check-run --check-run-base main --check-run-head-sha HEAD --check-run-name codeint --check-run-conclusion auto --check-run-limit 50
codeint report report.json --check-run --check-run-base main --check-run-conclusion neutral
codeint report report.json --check-run --check-run-base main --check-run-conclusion failure
```

An input file that does not exist, malformed JSON, an unsupported report schema version, or `--publish-check-run` without `GITHUB_TOKEN` or `GH_TOKEN` stops the run with exit code 2:

```sh exit=2
codeint report missing.json --format sarif
GITHUB_TOKEN= GH_TOKEN= codeint report report.json --publish-check-run --check-run-base main --check-run-repo owner/repo
```

### `codeint doctor`

| Argument | Meaning |
| -------- | ------- |
| `[PATH]` | A folder to inspect; the current folder by default |

| Option | Meaning |
| ------ | ------- |
| `--format <FORMAT>` | The format of the output: `text`, the default, `json`, or `toon` |
| `-h, --help` | Print the help of `codeint doctor` |

`codeint doctor` runs strictly read-only, offline diagnostics on Git repository status, configuration file validity, `$schema` version compatibility, detected Language plugins, Workspace packages, and external Wasm Plugin paths, SHA-256 digests, and interface compatibility.
It separates passing checks, warnings, and blocking errors, exiting with code 0 when no blocking error is found and code 1 when at least one blocking error is found.

```sh exit=0
codeint doctor
codeint doctor src
codeint doctor --format text
codeint doctor --format json
codeint doctor --format toon
```

### `codeint agent`

| Command | Meaning |
| ------- | ------- |
| `status` | Report detected local coding agents and whether `codeint mcp` is registered for each |
| `install` | Register `codeint mcp`, optional managed Git hooks, and agent instructions |
| `uninstall` | Remove codeint-managed Git hooks and agent instructions sections |
| `help` | Print the help of `codeint agent`, or of the subcommand that follows it |

| Option | Meaning |
| ------ | ------- |
| `-h, --help` | Print the help of `codeint agent` |

`codeint agent` manages local `codeint mcp` registration for Claude Code (`claude-code`, `.claude.json`), Cursor (`cursor`, `.cursor/mcp.json`), and Codex (`codex`, `.codex/config.toml`).
Both `status` and `install` accept `--client <claude-code|cursor|codex>`, `--format <text|toon|json>`, and `--config-root <DIR>` (or the `CODEINT_AGENT_HOME` environment variable) to override the home folder.
`codeint agent install` also accepts `--dry-run` to preview the exact resulting configuration, hook, and instruction changes without modifying any file on disk.
When writing a configuration file, `codeint agent install` preserves unrelated keys and existing MCP servers, writes atomically via a temporary file rename, and leaves already-registered configurations untouched on repeated runs.

`codeint agent install` can also install managed Git hooks and repository agent instructions:

- `--hook <pre-commit|pre-push>` (repeatable) writes an executable hook delimited by `# codeint:start` and `# codeint:end` that runs `codeint diff <base>`.
  If a hook already exists without codeint's managed markers, `codeint agent install` refuses with exit code 2 without modifying it.
- `--base <REF>` sets the Git base ref used in managed hooks and instructions (defaults to `origin/main`).
- `--instructions [FILE]` writes or updates a marker-delimited section (`<!-- codeint:start -->` ... `<!-- codeint:end -->`) in the target file (defaults to `AGENTS.md`) while preserving all surrounding content.
- `--path <DIR>` selects the repository folder for `--hook` and `--instructions` (defaults to the current folder).

`codeint agent uninstall` accepts `--hook <pre-commit|pre-push>`, `--instructions [FILE]`, `--path <DIR>`, `--dry-run`, and `--format <text|toon|json>`.
It removes only codeint-managed hooks and marker-delimited instruction sections, leaving user content and unmanaged hooks untouched.

```sh exit=0
CODEINT_AGENT_HOME=.agent-home codeint agent status
CODEINT_AGENT_HOME=.agent-home codeint agent status --format json
CODEINT_AGENT_HOME=.agent-home codeint agent status --format toon
CODEINT_AGENT_HOME=.agent-home codeint agent install --dry-run --client claude-code
CODEINT_AGENT_HOME=.agent-home codeint agent install --dry-run --hook pre-commit --instructions AGENTS.md
CODEINT_AGENT_HOME=.agent-home codeint agent uninstall --dry-run
codeint agent help
```

### `codeint plugin`

| Command | Meaning |
| ------- | ------- |
| `test` | Run the Conformance runner against a Wasm Plugin and report each violated rule with a fix hint |
| `help` | Print the help of `codeint plugin`, or of the subcommand that follows it |

| Option | Meaning |
| ------ | ------- |
| `-h, --help` | Print the help of `codeint plugin` |

`codeint plugin test <WASM>` loads one Wasm Plugin through the same sandboxed Plugin host that `codeint check` uses and runs the Conformance runner against it.
It needs no repository, no configuration file, and no network access.
The runner checks a Language plugin for the following rules:

- It is a valid WebAssembly component that exports `codeint:plugin/language@0.7.0`, `codeint:plugin/language@0.6.0`, or `codeint:plugin/language@0.5.0` and imports no WASI or host interface.
- It claims at least one valid extension: not empty, no leading dot, and no `/` or whitespace, because such an extension never matches a repository file.
  Duplicate extensions are allowed.
- Its `known-dialects` list holds no empty or duplicate dialect names.
- Its `flagged-line-rules` list holds no empty or duplicate rule names.
- Its Hazard rule list matches `has-hazard-rules` and holds no empty rule name.
- Its Framework profile names are not empty, because an empty name can never be selected in config.
- `lower` is deterministic and stateless on built-in probe sources, which the runner writes once for every extension the Plugin claims, and on every `--source` file (and for each known dialect), returns lines counted from 1 inside the file for both LF and CRLF line endings, returns functions and tokens in source order, reports valid diagnostics, lists every Hazard rule it uses in `hazard-rules`, and rejects a file it does not claim.
- Its Framework profiles resolve for the disabled, auto, exclude, and only selections, for the root package and a member package, with every known profile, with each profile alone, and, for three or more profiles, with the first two, sent the real package files and only the manifests `manifest-paths` chose, each with the content of the probe file it names, for the packages of the workspace that `analyze-manifests` reports and for a fixed member package, with entry points and generated paths that are files of the repository, the same inputs and checks `codeint check` uses.
  When `known-framework-profiles` is empty, codeint never resolves Framework profiles, so the runner reports `framework-profiles` as skipped.
- When `has-imports` is true, it answers `manifest-paths`, `analyze-manifests`, `resolve-imports` (with per-package active Framework profiles: none, each known profile, and, for two or more profiles, every known profile active at once), and `entry-points` without a trap and with valid data; `analyze-manifests` returns only package roots that `codeint check` accepts, and returns no `invalid-manifests` entry for no manifests or for a manifest it chose with valid content, and `plugin test` sends it only manifests that `manifest-paths` chose, because `codeint check` skips each invalid manifest with a warning and stops on any unknown path or trap.
  The `end-to-end` check fails when `codeint check` skips a valid probe manifest with a warning.
  When `has-imports` is false, codeint never calls these four, so the runner reports them as skipped.
- When `has-scope-analysis` is true, it answers `analyze-scope` without a trap and with valid extra Hazard lines and scope summaries; when `has-scope-analysis` is false, the runner reports `scope-analysis` as skipped.
- It answers `reference-ranges` with valid data: bounds within `0..=1`, at most one range per Metric, and every range for a built-in Metric at that Metric's current `metric_version`.
  A stale range (version 0 or a mismatch) fails with a hint to recalibrate or update it, because `codeint check` hides such a range behind a note.
  Ranges for keys that are not built-in Metrics are not version-checked.
- `codeint check` accepts it end to end: the runner writes the probe files and the manifests `manifest-paths` chose to a temporary Git repository, declares only this Plugin in its `codeint.json`, and runs the real measurement pipeline once with no Framework profile configured and once with `framework_profiles` set to each known profile.
  Any error that makes `codeint check` exit with code 2 fails `end-to-end` with the error text, and the temporary folder is removed on every path.
- It stays within the memory and time limits of each call; a call that hits a limit fails `limits`.

The runner checks a Metric plugin for the following rules:

- It is a valid WebAssembly component that exports `codeint:plugin/metric@0.7.0`, `codeint:plugin/metric@0.6.0`, or `codeint:plugin/metric@0.5.0` and imports no WASI or host interface.
- Its key is a valid snake_case key that collides with no built-in Metric or reserved report key, its version is 1 or higher, and its name and description are not empty.
- `measure` is deterministic and stateless on an empty Code model and on Code models with functions, tokens, Hazard lines, runtime imports, several Production and Test files, and a Code model with function Coverage, Generated and Vendored files, anonymous functions, every token kind, and a program start, and it returns a ratio between 0 and 1, finite and non-negative numbers, Findings with a non-empty id, lines counted from 1, and paths relative to the repository root.
- `codeint check` accepts it end to end: the real measurement pipeline measures a small TypeScript probe repository in a temporary Git repository that declares only this Plugin, and any error that makes `codeint check` exit with code 2 fails `end-to-end`.
- It stays within the memory and time limits of each call.

Each check prints as pass, fail, or skipped.
A fail names the rule and a fix hint.
A check that needs a Plugin that did not load, a call that codeint never makes for the Plugin, or a measurement that an earlier fail stopped, prints as skipped.
Checks print in a fixed order, and each check appears once.
`codeint plugin test` exits with code 0 when no check fails and code 1 when at least one check fails.
A path that names no readable file stops the run with exit code 2.

| Option of `codeint plugin test` | Meaning |
| ------------------------------- | ------- |
| `<WASM>` | The path to the Wasm Plugin to check |
| `--kind <KIND>` | The kind of Plugin to check: `language`, the default, or `metric` |
| `--source <FILE>` | A source file for a Language plugin to lower in addition to the built-in probe sources; may repeat |
| `--plugin-memory-mb <MB>` | The memory limit in MiB for each Plugin call, from 1 to 4096; 64 by default |
| `--plugin-timeout-ms <MS>` | The time limit in milliseconds for each Plugin call, from 1 to 300000; 5000 by default |
| `--format <FORMAT>` | The format of the output: `text`, the default, `json`, or `toon` |

The built-in probe sources run once for every extension that the Plugin claims.
A Plugin whose Hazard rules or Flagged lines fire only on specific text needs a `--source` file that holds that text, or the runner cannot check those rules.

```sh exit=0
codeint plugin test plugins/sample_mini_plugin.wasm
codeint plugin test plugins/sample_mini_plugin.wasm --kind language --source plugins/sample.mini
codeint plugin test plugins/sample_mini_plugin.wasm --plugin-memory-mb 128 --plugin-timeout-ms 10000
codeint plugin test plugins/sample_long_functions_plugin.wasm --kind metric
codeint plugin test plugins/sample_mini_plugin.wasm --format json
codeint plugin test plugins/sample_long_functions_plugin.wasm --kind metric --format toon
codeint plugin help
```

A Plugin that breaks a rule exits with code 1, and the report names the rule and the fix:

```sh exit=1
codeint plugin test plugins/out_of_range_ratio_metric_plugin.wasm --kind metric
codeint plugin test plugins/legacy_v0_3_0_language_plugin.wasm --format json
```

```sh exit=2
codeint plugin test plugins/missing.wasm
```

### `codeint ratchet`

| Command | Meaning |
| ------- | ------- |
| `update` | Create or monotonically tighten `.codeint/ratchet.json` from the current working tree |
| `help` | Print the help of `codeint ratchet`, or of the subcommand that follows it |

| Option | Meaning |
| ------ | ------- |
| `-h, --help` | Print the help of `codeint ratchet` |

`codeint ratchet update` measures the whole repository and writes each measured Metric's ceiling ratio (rounded to 4 decimal places) alongside its positive integer Metric version to `.codeint/ratchet.json` (or the configured `ratchet.path`).
It creates the Ratchet file on the first run, lowers ceilings whenever a Metric improves, keeps equal ceilings unchanged, and automatically refreshes entries whose Metric version changed.
Without `--reset`, it preserves existing entries for Metrics not measured in the current run (such as Production Test gap when no Coverage report is passed) and counts them in `unchanged` with `removed` equal to `0`.
With `--reset`, it prunes unmeasured entries and reports them in `removed`.
When any unchanged-version Metric has risen above its stored ceiling, `codeint ratchet update` stops with exit code 2 without modifying the file unless you pass `--reset`.
When the existing Ratchet file is not valid JSON or fails validation, `codeint ratchet update --reset` replaces it with a regenerated file and says so; without `--reset` it stops with exit code 2.
`codeint ratchet update` accepts an optional `[PATH]` folder inside the repository, `--reset`, `--coverage-report <PATH>` (repeatable), `--mutation-report <PATH>` (repeatable), and `--format <text|toon|json>` (`text` by default).

```sh exit=0
codeint ratchet update
codeint ratchet update --format json
codeint ratchet update --reset --format toon
codeint ratchet help
```

### `codeint baseline`

| Command | Meaning |
| ------- | ------- |
| `update` | Create `.codeint/baseline.json`, or remove fixed Findings from it, from the current working tree |
| `help` | Print the help of `codeint baseline`, or of the subcommand that follows it |

| Option | Meaning |
| ------ | ------- |
| `-h, --help` | Print the help of `codeint baseline` |

A **Baseline** is a committed list of existing Findings in `.codeint/baseline.json` that `codeint check` hides and removes permanently as those Findings are fixed ([ADR 0030](./adr/0030-finding-baseline.md), [ADR 0032](./adr/0032-context-anchored-finding-matching.md)).
In `schema_version` `2`, each recorded Finding stores its `id`, its occurrence-free content hash, optional one-way hashes of the nearest preceding and following non-empty token lines, and a 1-based line hint (never raw source text), alongside each Metric's positive integer Metric version per Source set and for Dependency hygiene.
An unchanged Duplication Clone group keeps its Baseline coverage when the lines around its fragments change.
When several occurrences share the same content, codeint uses the surrounding lines to choose which occurrence the Baseline covers.
`codeint check` and `codeint baseline update` still read `schema_version` `1` files cleanly using exact `id` matching, and `codeint baseline update` upgrades them to `schema_version` `2`.
A repository without `.codeint/baseline.json` reports exactly as before.

`codeint baseline update` measures the whole repository and writes `.codeint/baseline.json`:

- On the first run, it records every current Finding of every measured Metric.
- When a run measures a Metric that has no entry in the Baseline yet, such as Test gap on the first run with a Coverage report, it records that Metric's current Findings, as the first run would.
- For a Metric that already has an entry, it removes each Finding that is fixed and never adds a new Finding; it names the count of new Findings it left out.
- When a Metric's Metric version changed, it replaces that Metric's Findings with the current Findings and records the new Metric version.
- With `--reset`, it replaces every measured Metric's Findings with the current Findings, so new Findings join the Baseline.
- It keeps the entries of Metrics that this run does not measure, such as Test gap without a Coverage report.

When the existing Baseline file is not valid JSON or fails validation, `codeint baseline update --reset` replaces it with a regenerated file and says so; without `--reset` it stops with exit code 2.
The file is committed, so the old content is recoverable from Git.
`codeint baseline update` accepts an optional `[PATH]` folder inside the repository, `--reset`, `--coverage-report <PATH>` (repeatable), `--mutation-report <PATH>` (repeatable), and `--format <text|toon|json>` (`text` by default).

```sh exit=0
codeint baseline update
codeint baseline update --format json
codeint baseline update --reset --format toon
codeint baseline help
```

When `.codeint/baseline.json` exists, `codeint check` (including `--package` runs and the MCP `check` tool):

- hides every Finding that matches an entry in the Baseline for that Metric and Source set (pairing identical-content Findings by their hashed surrounding-line context anchors so inserting a duplicate above a legacy Finding blames the new line, while a single untouched Finding still matches when neighboring lines change), and counts hidden Findings in `baselined_findings` on the Metric and in the top-level `baseline` object (`path` and `hidden_findings`);
- keeps every Metric ratio as measured, so Reference ranges and the Ratchet still see the whole repository;
- compares each Budget with the non-baselined ratio: the measured ratio scaled by the share of the Metric's Finding weight that the Baseline does not hide, and marks such Budget failures with `non_baselined`;
- stops with exit code 2 and names `codeint baseline update` when a Metric version in the Baseline differs from the current Metric version.

`codeint check --ignore-baseline` ignores `.codeint/baseline.json`: it shows every Finding, evaluates Budgets on every Finding, and skips the Metric version check.

When `.codeint/baseline.json` exists, `codeint diff` also compares each head Budget with the non-baselined ratio.
New Duplication Baseline entries store hashed clone line occurrences.
An unchanged occurrence stays covered when a Clone group loses a member, overlapping spans combine, or removing an adjacent duplicated block shrinks or re-keys a neighbouring Clone group whose surviving lines already existed in the same files.
`codeint diff` also treats those re-keyed Clone groups as unchanged rather than new.
The Duplication Budget counts only uncovered clone lines, and the report hides groups whose lines are all covered.
Older entries still match by Clone group.
Run `codeint baseline update` on the existing Baseline before editing clone spans to record anchors for unchanged Clone group IDs.
This upgrade keeps the same Metric version and adds no Finding IDs for Duplication.
Zero Budgets written by `codeint init --adopt` therefore pass on clean pull requests and fail on any new Finding.
When a Baseline Metric version differs from the current Metric version, `codeint diff` stops with exit code 2 and names `codeint baseline update`.
Base-versus-head Finding classification, Regressions, per-file checks, new-file Budgets, and Ratchet enforcement stay unchanged.

### `codeint state`

| Command | Meaning |
| ------- | ------- |
| `check` | Verify that `.codeint/ratchet.json` and `.codeint/baseline.json` were not weakened relative to a base Git ref |
| `help` | Print the help of `codeint state`, or of the subcommand that follows it |

| Option | Meaning |
| ------ | ------- |
| `-h, --help` | Print the help of `codeint state` |

`codeint state check <BASE_REF> [PATH]` compares each revision's configured Ratchet file (`.codeint/ratchet.json` by default, or `ratchet.path` from that revision's configuration file) and `.codeint/baseline.json` in the working tree, or at `--head <REF>`, against the merge-base of `<BASE_REF>`.
It reads state files without parsing source files, except when verifying a legacy Duplication Baseline upgrade.
For the upgrade, it measures the base commit with built-in Language plugins to check that new anchors cover existing clone lines.
When the head configuration declares external Metric plugins, `codeint state check` loads them to read their current Metric versions.
Repository-contained file and directory symlinks resolve consistently across Git commits and the working tree, while escaping or broken symlinks fail with exit code 2.
It passes with exit code 0 when state files are adopted for the first time, when a newly enabled Metric absent from both the base Baseline and the base Ratchet is added to both the head Baseline and the head Ratchet, unchanged, tightened, upgraded to the current binary's Metric version (`head_version > base_version` matching the running binary's built-in or loaded external Metric plugin version), re-keyed or occurrence-shifted for Duplication without adding uncovered clone lines or growing Findings or unique clone lines, or when `.codeint/baseline.json` is deleted.
It fails with exit code 1 when `.codeint/ratchet.json` is deleted, a recorded Ratchet entry is removed, a Ratchet ceiling is raised without a valid Metric version upgrade (including forged, downgraded, unknown, or non-current Metric version edits), or `.codeint/baseline.json` adds unmatched Findings without a valid Metric version upgrade (including adding Findings for a Metric already tracked by the base Ratchet or without a matching head Ratchet entry).
When both base and head Baselines exist and `--rename-threshold` is greater than `0` (`50` by default; `0` disables rename detection), `codeint state check` detects renamed files in process so moved Baseline Findings stay matched.
`codeint state check` accepts `--head <REF>`, `--rename-threshold <PERCENT>` (`0` to `100`, default `50`), `--output <FILE>`, and `--format <toon|text|json>` (`toon` by default).

```sh exit=0
codeint state check main
codeint state check main --format json
codeint state check main --head feature --format text
codeint state help
```

### `codeint churn`

| Option | Meaning |
| ------ | ------- |
| `--since <WINDOW>` | Lookback window in days (such as `90d`) or a UTC date (`YYYY-MM-DD`); defaults to `90d` |
| `--commits <COUNT>` | Walk at most this many main-line commits from HEAD |
| `--output <FILE>` | Write the report to this file instead of standard output |
| `--all` | List every Finding instead of the 20 worst per Metric |
| `--format <FORMAT>` | The format of the report: `toon`, the default, `text`, `json`, or `markdown` |
| `-h, --help` | Print the help of `codeint churn` |

`codeint churn` walks main-line Git history natively via `gix` to count per-file commit touches over the configured window, then ranks eroded and duplicated files independently per Metric without any blended score.
When filtering by `--since`, codeint compares the committer date and scans up to 14 days earlier than the cutoff before stopping so out-of-order commit timestamps do not truncate newer commits.
In a shallow clone, `codeint churn` stops at the shallow boundary and includes a structured warning in the report.

```sh exit=0
codeint churn
codeint churn --since 90d --format text
codeint churn --commits 10 --all --format toon
codeint churn --format json --output churn.json
codeint churn --format markdown
```

### `codeint coupling`

| Option | Meaning |
| ------ | ------- |
| `--since <WINDOW>` | Lookback window in days (such as `90d`) or a UTC date (`YYYY-MM-DD`); defaults to `90d` |
| `--commits <COUNT>` | Walk at most this many main-line commits from HEAD |
| `--output <FILE>` | Write the report to this file instead of standard output |
| `--all` | List every Finding instead of the 20 worst per Metric |
| `--format <FORMAT>` | The format of the report: `toon`, the default, `text`, `json`, or `markdown` |
| `--max-commit-files <COUNT>` | Exclude commits touching more than this many files from co-change pair accumulation; defaults to `50` |
| `--min-co-changes <COUNT>` | Report only pairs that changed together in at least this many commits; defaults to `3` |
| `--min-ratio <RATIO>` | Report only pairs whose coupling ratio is at least this value between 0 and 1; defaults to `0.3` |
| `--include-tests` | Include Test Source set files alongside Production files |
| `-h, --help` | Print the help of `codeint coupling` |

`codeint coupling` walks main-line Git history natively via `gix` to find pairs of files that repeatedly change together in the same commits, excludes bulk commits above `--max-commit-files`, and flags whether each coupled pair has a direct runtime import edge.
When filtering by `--since`, codeint compares the committer date and scans up to 14 days earlier than the cutoff before stopping so out-of-order commit timestamps do not truncate newer commits.
By default it measures Production files only; pass `--include-tests` to include Test files as well.

```sh exit=0
codeint coupling
codeint coupling --since 90d --max-commit-files 50 --min-co-changes 3 --min-ratio 0.3 --format text
codeint coupling --commits 10 --include-tests --all --format toon
codeint coupling --format json --output coupling.json
codeint coupling --format markdown
```

## Exit codes

| Exit code | Meaning |
| --------- | ------- |
| `0` | The run succeeded, and no Budget, Ratchet, Regression, `codeint state check` violation, blocking doctor error, or failed `codeint plugin test` check occurred |
| `1` | The run succeeded, and at least one Budget, Ratchet, Regression, `codeint state check` violation, blocking doctor error, or `codeint plugin test` check failed; codeint still writes the whole report and names each failure on standard error |
| `2` | An operational error stopped the run, such as an unknown option, a Git ref that names no commit, a Ratchet or Baseline Metric version mismatch, or an invalid configuration file; codeint names the error on standard error |

## `codeint.json`

codeint reads one dedicated configuration file at the root of the Git repository from ten supported paths: `codeint.json`, `codeint.jsonc`, `codeint.toml`, `codeint.yaml`, `codeint.yml`, `.codeint/config.json`, `.codeint/config.jsonc`, `.codeint/config.toml`, `.codeint/config.yaml`, or `.codeint/config.yml` ([ADR 0034](./adr/0034-config-file-formats.md)).
JSON and JSONC files accept `//` line comments, `/* ... */` block comments, and trailing commas before `}` or `]`.
TOML and YAML files use the same configuration keys and schema: empty or comment-only files resolve to defaults, while non-mapping top-level values, duplicate keys, multi-document YAML streams, non-string YAML mapping keys, YAML anchors or aliases, YAML merge keys, non-finite floats, and TOML native date-time values stop the run with exit code 2.
TOML and YAML recognize both a leading schema comment directive (`#:schema <url>` for TOML, `# yaml-language-server: $schema=<url>` for YAML) and a top-level `$schema` key; specifying both with different URLs stops the run with exit code 2.
Keep only one of those ten files in the repository; having more than one stops the run with exit code 2 and names every conflicting file.
Without any configuration file, codeint uses the default of every key.
[`codeint init`](#codeint-init) writes a starter `codeint.jsonc` by default (or `codeint.json`, `codeint.toml`, or `codeint.yaml` with `--format`, never replacing an existing configuration file at any of the ten paths), and [schema/codeint.schema.json](../schema/codeint.schema.json) is its JSON schema.

In the key paths below, `[]` stands for each item of a list, and a name in braces stands for each of its values:

| Placeholder | Values |
| ----------- | ------ |
| `{source_set}` | `production`, `test`, `generated`, `vendored` |
| `{metric}` | `erosion`, `cognitive_complexity`, `duplication`, `verbosity`, `import_cycles` |
| `{dependency_metric}` | `unused_dependencies`, `unlisted_dependencies`, `dev_in_production_dependencies`, `type_only_dependencies`, `test_only_dependencies`, `unused_optional_dependencies`, `dependency_catalogs_and_overrides`, `unlisted_binaries` |

| Key | Type | Meaning |
| --- | ---- | ------- |
| `$schema` | string | The address of the JSON schema, for editors; when it points to a newer official codeint release tag than the running binary, codeint exits with code 2 |
| `format` | string | Default output format for `check`, `diff`, `trend`, `report`, `impact`, `trace`, `churn`, and `coupling`: `toon` (default), `text`, `json`, `sarif`, `markdown`, or `codeclimate`; CLI `--format` always overrides it; see [Default output format](#default-output-format) |
| `source_sets` | object | Globs that put files into a Source set; see [Source sets](#source-sets) |
| `source_sets.{source_set}` | list of strings | Globs of repository-relative paths that belong to this Source set; empty by default |
| `budgets` | object | The Budgets of each Source set and dependency hygiene Metric; see [Budgets](#budgets) |
| `budgets.{source_set}` | object | The Budgets of this Source set; empty by default |
| `budgets.{source_set}.{metric}` | number from 0 to 1 | The highest ratio of this Metric in this Source set |
| `budgets.{source_set}.boundaries` | number from 0 to 1 | The highest Boundaries ratio in this Source set |
| `budgets.production.orphan_files` | number from 0 to 1 | The highest Orphan files ratio in the Production Source set; setting `orphan_files` under any other Source set stops the run with exit code 2 |
| `budgets.{source_set}.unresolved_imports` | number from 0 to 1 | The highest Unresolved imports ratio in this Source set; see [Unresolved imports](#unresolved-imports) |
| `budgets.production.unused_exports` | number from 0 to 1 | The highest Unused exports ratio in the Production Source set; setting `unused_exports` under any other Source set stops the run with exit code 2; see [Unused exports](#unused-exports) |
| `budgets.production.unused_members` | number from 0 to 1 | The highest Unused members ratio in the Production Source set; setting `unused_members` under any other Source set stops the run with exit code 2; see [Unused members](#unused-members) |
| `budgets.production.export_hygiene` | number from 0 to 1 | The highest Export hygiene ratio in the Production Source set; setting `export_hygiene` under any other Source set stops the run with exit code 2; see [Export hygiene](#export-hygiene) |
| `budgets.{source_set}.hazards` | number from 0 to 1 | The highest Hazards ratio in this Source set; passes when Hazards is absent; see [Hazards](#hazards) |
| `budgets.{source_set}.policies` | number from 0 to 1 | The highest Policies ratio in this Source set; see [Policies](#policies) |
| `budgets.production.test_gap` | number from 0 to 1 | The highest Test gap ratio in the Production Source set; setting `test_gap` under any other Source set stops the run with exit code 2 |
| `budgets.production.mutation_gap` | number from 0 to 1 | The highest Mutation gap ratio in the Production Source set; setting `mutation_gap` under any other Source set stops the run with exit code 2 |
| `budgets.production.crap` | number from 0 to 1 | The highest CRAP ratio in the Production Source set; setting `crap` under any other Source set stops the run with exit code 2; see [CRAP](#crap) |
| `budgets.production.file_size` | number from 0 to 1 | The highest File size ratio in the Production Source set; setting `file_size` under any other Source set stops the run with exit code 2; see [File size](#file-size) |
| `budgets.production.function_size` | number from 0 to 1 | The highest Function size ratio in the Production Source set; setting `function_size` under any other Source set stops the run with exit code 2; see [Function size](#function-size) |
| `budgets.production.package_cycles` | number from 0 to 1 | The highest Package cycles ratio in the Production Source set; setting `package_cycles` under any other Source set stops the run with exit code 2; see [Package cycles](#package-cycles) |
| `budgets.production.client_server_boundaries` | number from 0 to 1 | The highest Client-server boundaries ratio in the Production Source set; setting `client_server_boundaries` under any other Source set stops the run with exit code 2; see [Client-server boundaries](#client-server-boundaries) |
| `budgets.{dependency_metric}` | number from 0 to 1 | The highest ratio of this Dependency hygiene Metric across workspace packages |
| `budgets.languages` | object | Per-Language-plugin Budgets keyed by Language plugin name; each entry accepts the same Source set and Dependency hygiene keys as top-level `budgets`; empty by default; see [Budgets](#budgets) |
| `new_file_budgets` | object | The Budgets enforced across newly added files in `codeint diff`, per Source set; see [New-file Budgets](#new-file-budgets) |
| `new_file_budgets.{source_set}` | object | The new-file Budgets of this Source set; empty by default |
| `new_file_budgets.{source_set}.{metric}` | number from 0 to 1 | The highest ratio of this Metric across newly added files in this Source set |
| `new_file_budgets.{source_set}.boundaries` | number from 0 to 1 | The highest Boundaries ratio across newly added files in this Source set |
| `new_file_budgets.production.orphan_files` | number from 0 to 1 | The highest Orphan files ratio across newly added Production files; setting `orphan_files` under any other Source set stops the run with exit code 2 |
| `new_file_budgets.{source_set}.unresolved_imports` | number from 0 to 1 | The highest Unresolved imports ratio across newly added files in this Source set |
| `new_file_budgets.production.unused_exports` | number from 0 to 1 | The highest Unused exports ratio across newly added Production files; setting `unused_exports` under any other Source set stops the run with exit code 2 |
| `new_file_budgets.production.unused_members` | number from 0 to 1 | The highest Unused members ratio across newly added Production files; setting `unused_members` under any other Source set stops the run with exit code 2 |
| `new_file_budgets.production.export_hygiene` | number from 0 to 1 | The highest Export hygiene ratio across newly added Production files; setting `export_hygiene` under any other Source set stops the run with exit code 2 |
| `new_file_budgets.{source_set}.hazards` | number from 0 to 1 | The highest Hazards ratio across newly added files in this Source set; passes when Hazards is absent; see [Hazards](#hazards) |
| `new_file_budgets.{source_set}.policies` | number from 0 to 1 | The highest Policies ratio across newly added files in this Source set; see [Policies](#policies) |
| `new_file_budgets.production.test_gap` | number from 0 to 1 | The highest Test gap ratio across newly added Production files; setting `test_gap` under any other Source set stops the run with exit code 2 |
| `new_file_budgets.production.mutation_gap` | number from 0 to 1 | The highest Mutation gap ratio across newly added Production files; setting `mutation_gap` under any other Source set stops the run with exit code 2 |
| `new_file_budgets.production.crap` | number from 0 to 1 | The highest CRAP ratio across newly added Production files; setting `crap` under any other Source set stops the run with exit code 2 |
| `new_file_budgets.production.file_size` | number from 0 to 1 | The highest File size ratio across newly added Production files; setting `file_size` under any other Source set stops the run with exit code 2 |
| `new_file_budgets.production.function_size` | number from 0 to 1 | The highest Function size ratio across newly added Production files; setting `function_size` under any other Source set stops the run with exit code 2 |
| `new_file_budgets.production.package_cycles` | number from 0 to 1 | The highest Package cycles ratio across newly added Production files; setting `package_cycles` under any other Source set stops the run with exit code 2 |
| `new_file_budgets.production.client_server_boundaries` | number from 0 to 1 | The highest Client-server boundaries ratio across newly added Production files; setting `client_server_boundaries` under any other Source set stops the run with exit code 2 |
| `new_file_budgets.languages` | object | Per-Language-plugin new-file Budgets keyed by Language plugin name; each entry accepts the same Source set keys as top-level `new_file_budgets`; empty by default; see [New-file Budgets](#new-file-budgets) |
| `regression_limits` | object | How much each Metric may get worse in `codeint diff`; see [Regression limits](#regression-limits) |
| `regression_limits.per_file` | boolean | When `true`, `codeint diff` compares file-level Metric numerators and Findings for every modified file and fails if any modified file worsens; `false` by default |
| `regression_limits.{metric}` | object | The Regression limit of this Metric in every Source set |
| `regression_limits.{metric}.ratio_rise` | number from 0 to 1 | The highest ratio rise that passes |
| `regression_limits.{metric}.new_findings` | string | When new Findings or a numerator rise are a Regression: `any_new_finding`, `numerator_rise` (or deprecated alias `numerator_rise_with_new_findings`), or `never` |
| `regression_limits.boundaries` | object | The Regression limit of Boundaries in every Source set |
| `regression_limits.boundaries.ratio_rise` | number from 0 to 1 | The highest Boundaries ratio rise that passes |
| `regression_limits.boundaries.new_findings` | string | When new Boundaries Findings or a numerator rise are a Regression: `any_new_finding` (default), `numerator_rise`, or `never` |
| `regression_limits.orphan_files` | object | The Regression limit of Orphan files in the Production Source set |
| `regression_limits.orphan_files.ratio_rise` | number from 0 to 1 | The highest Orphan files ratio rise that passes |
| `regression_limits.orphan_files.new_findings` | string | When new Orphan files Findings or a numerator rise are a Regression: `any_new_finding` (default), `numerator_rise`, or `never` |
| `regression_limits.unresolved_imports` | object | The Regression limit of Unresolved imports in every Source set; see [Unresolved imports](#unresolved-imports) |
| `regression_limits.unresolved_imports.ratio_rise` | number from 0 to 1 | The highest Unresolved imports ratio rise that passes; `0.01` by default |
| `regression_limits.unresolved_imports.new_findings` | string | When new Unresolved imports Findings or a numerator rise are a Regression: `any_new_finding` (default), `numerator_rise`, or `never` |
| `regression_limits.unused_exports` | object | The Regression limit of Unused exports in the Production Source set |
| `regression_limits.unused_exports.ratio_rise` | number from 0 to 1 | The highest Unused exports ratio rise that passes |
| `regression_limits.unused_exports.new_findings` | string | When new Unused exports Findings or a numerator rise are a Regression: `any_new_finding` (default), `numerator_rise`, or `never` |
| `regression_limits.unused_members` | object | The Regression limit of Unused members in the Production Source set |
| `regression_limits.unused_members.ratio_rise` | number from 0 to 1 | The highest Unused members ratio rise that passes |
| `regression_limits.unused_members.new_findings` | string | When new Unused members Findings or a numerator rise are a Regression: `any_new_finding` (default), `numerator_rise`, or `never` |
| `regression_limits.export_hygiene` | object | The Regression limit of Export hygiene in the Production Source set |
| `regression_limits.export_hygiene.ratio_rise` | number from 0 to 1 | The highest Export hygiene ratio rise that passes |
| `regression_limits.export_hygiene.new_findings` | string | When new Export hygiene Findings or a numerator rise are a Regression: `any_new_finding` (default), `numerator_rise`, or `never` |
| `regression_limits.hazards` | object | The Regression limit of Hazards in every Source set; see [Hazards](#hazards) |
| `regression_limits.hazards.ratio_rise` | number from 0 to 1 | The highest Hazards ratio rise that passes; `0.01` by default |
| `regression_limits.hazards.new_findings` | string | When new Hazards Findings or a numerator rise are a Regression: `any_new_finding` (default), `numerator_rise`, or `never` |
| `regression_limits.policies` | object | The Regression limit of Policies in every Source set; see [Policies](#policies) |
| `regression_limits.policies.ratio_rise` | number from 0 to 1 | The highest Policies ratio rise that passes; `0.01` by default |
| `regression_limits.policies.new_findings` | string | When new Policies Findings or a numerator rise are a Regression: `any_new_finding` (default), `numerator_rise`, or `never` |
| `regression_limits.{dependency_metric}` | object | The Regression limit of this Dependency hygiene Metric |
| `regression_limits.{dependency_metric}.ratio_rise` | number from 0 to 1 | The highest ratio rise that passes |
| `regression_limits.{dependency_metric}.new_findings` | string | When new Dependency hygiene Findings or a numerator rise are a Regression: `any_new_finding` (default), `numerator_rise`, or `never` |
| `regression_limits.weakened_tests` | object | The Regression limit of weakened tests reported by `codeint diff`; see [Diff checks](#diff-checks) |
| `regression_limits.weakened_tests.ratio_rise` | number from 0 to 1 | The highest ratio rise that passes; `0.01` by default |
| `regression_limits.weakened_tests.new_findings` | string | When weakened test Findings are a Regression: `any_new_finding` (default), `numerator_rise`, or `never` |
| `regression_limits.added_suppressions` | object | The Regression limit of added suppression comments reported by `codeint diff`; see [Diff checks](#diff-checks) |
| `regression_limits.added_suppressions.ratio_rise` | number from 0 to 1 | The highest ratio rise that passes; `0.01` by default |
| `regression_limits.added_suppressions.new_findings` | string | When added suppression Findings are a Regression: `any_new_finding` (default), `numerator_rise`, or `never` |
| `regression_limits.loosened_checks` | object | The Regression limit of loosened checks reported by `codeint diff`; see [Diff checks](#diff-checks) |
| `regression_limits.loosened_checks.ratio_rise` | number from 0 to 1 | The highest ratio rise that passes; `0.01` by default |
| `regression_limits.loosened_checks.new_findings` | string | When loosened check Findings are a Regression: `any_new_finding` (default), `numerator_rise`, or `never` |
| `regression_limits.test_only_branches` | object | The Regression limit of added test-only branches reported by `codeint diff`; see [Diff checks](#diff-checks) |
| `regression_limits.test_only_branches.ratio_rise` | number from 0 to 1 | The highest ratio rise that passes; `0.01` by default |
| `regression_limits.test_only_branches.new_findings` | string | When added test-only branch Findings are a Regression: `any_new_finding` (default), `numerator_rise`, or `never` |
| `regression_limits.{source_set}` | object | The Regression limits of this Source set only |
| `regression_limits.{source_set}.{metric}` | object | The Regression limit of this Metric in this Source set |
| `regression_limits.{source_set}.{metric}.ratio_rise` | number from 0 to 1 | The highest ratio rise that passes |
| `regression_limits.{source_set}.{metric}.new_findings` | string | When new Findings or a numerator rise are a Regression: `any_new_finding`, `numerator_rise` (or deprecated alias `numerator_rise_with_new_findings`), or `never` |
| `regression_limits.{source_set}.boundaries` | object | The Regression limit of Boundaries in this Source set |
| `regression_limits.{source_set}.boundaries.ratio_rise` | number from 0 to 1 | The highest Boundaries ratio rise that passes |
| `regression_limits.{source_set}.boundaries.new_findings` | string | When new Boundaries Findings or a numerator rise are a Regression: `any_new_finding` (default), `numerator_rise`, or `never` |
| `regression_limits.production.orphan_files` | object | The Regression limit of Orphan files in the Production Source set; setting `orphan_files` under any other Source set stops the run with exit code 2 |
| `regression_limits.production.orphan_files.ratio_rise` | number from 0 to 1 | The highest Orphan files ratio rise that passes |
| `regression_limits.production.orphan_files.new_findings` | string | When new Orphan files Findings or a numerator rise are a Regression: `any_new_finding` (default), `numerator_rise`, or `never` |
| `regression_limits.{source_set}.unresolved_imports` | object | The Regression limit of Unresolved imports in this Source set; see [Unresolved imports](#unresolved-imports) |
| `regression_limits.{source_set}.unresolved_imports.ratio_rise` | number from 0 to 1 | The highest Unresolved imports ratio rise that passes in this Source set |
| `regression_limits.{source_set}.unresolved_imports.new_findings` | string | When new Unresolved imports Findings or a numerator rise are a Regression in this Source set: `any_new_finding` (default), `numerator_rise`, or `never` |
| `regression_limits.production.unused_exports` | object | The Regression limit of Unused exports in the Production Source set; setting `unused_exports` under any other Source set stops the run with exit code 2 |
| `regression_limits.production.unused_exports.ratio_rise` | number from 0 to 1 | The highest Unused exports ratio rise that passes |
| `regression_limits.production.unused_exports.new_findings` | string | When new Unused exports Findings or a numerator rise are a Regression: `any_new_finding` (default), `numerator_rise`, or `never` |
| `regression_limits.production.unused_members` | object | The Regression limit of Unused members in the Production Source set; setting `unused_members` under any other Source set stops the run with exit code 2 |
| `regression_limits.production.unused_members.ratio_rise` | number from 0 to 1 | The highest Unused members ratio rise that passes |
| `regression_limits.production.unused_members.new_findings` | string | When new Unused members Findings or a numerator rise are a Regression: `any_new_finding` (default), `numerator_rise`, or `never` |
| `regression_limits.production.export_hygiene` | object | The Regression limit of Export hygiene in the Production Source set; setting `export_hygiene` under any other Source set stops the run with exit code 2 |
| `regression_limits.production.export_hygiene.ratio_rise` | number from 0 to 1 | The highest Export hygiene ratio rise that passes |
| `regression_limits.production.export_hygiene.new_findings` | string | When new Export hygiene Findings or a numerator rise are a Regression: `any_new_finding` (default), `numerator_rise`, or `never` |
| `regression_limits.file_size` | object | The Regression limit of File size in the Production Source set; see [File size](#file-size) |
| `regression_limits.file_size.ratio_rise` | number from 0 to 1 | The highest File size ratio rise that passes; `0.01` by default |
| `regression_limits.file_size.new_findings` | string | When new Oversized files or a numerator rise are a Regression: `any_new_finding`, `numerator_rise` (default), or `never` |
| `regression_limits.production.file_size` | object | The Regression limit of File size in the Production Source set; setting `file_size` under any other Source set stops the run with exit code 2 |
| `regression_limits.production.file_size.ratio_rise` | number from 0 to 1 | The highest File size ratio rise that passes |
| `regression_limits.production.file_size.new_findings` | string | When new Oversized files or a numerator rise are a Regression: `any_new_finding`, `numerator_rise` (default), or `never` |
| `regression_limits.function_size` | object | The Regression limit of Function size in the Production Source set; see [Function size](#function-size) |
| `regression_limits.function_size.ratio_rise` | number from 0 to 1 | The highest Function size ratio rise that passes; `0.01` by default |
| `regression_limits.function_size.new_findings` | string | When new Oversized functions or a numerator rise are a Regression: `any_new_finding`, `numerator_rise` (default), or `never` |
| `regression_limits.production.function_size` | object | The Regression limit of Function size in the Production Source set; setting `function_size` under any other Source set stops the run with exit code 2 |
| `regression_limits.production.function_size.ratio_rise` | number from 0 to 1 | The highest Function size ratio rise that passes |
| `regression_limits.production.function_size.new_findings` | string | When new Oversized functions or a numerator rise are a Regression: `any_new_finding`, `numerator_rise` (default), or `never` |
| `regression_limits.package_cycles` | object | The Regression limit of Package cycles in the Production Source set; see [Package cycles](#package-cycles) |
| `regression_limits.package_cycles.ratio_rise` | number from 0 to 1 | The highest Package cycles ratio rise that passes; `0.01` by default |
| `regression_limits.package_cycles.new_findings` | string | When new Package cycles or a numerator rise are a Regression: `any_new_finding` (default), `numerator_rise`, or `never` |
| `regression_limits.production.package_cycles` | object | The Regression limit of Package cycles in the Production Source set; setting `package_cycles` under any other Source set stops the run with exit code 2 |
| `regression_limits.production.package_cycles.ratio_rise` | number from 0 to 1 | The highest Package cycles ratio rise that passes |
| `regression_limits.production.package_cycles.new_findings` | string | When new Package cycles or a numerator rise are a Regression: `any_new_finding` (default), `numerator_rise`, or `never` |
| `regression_limits.client_server_boundaries` | object | The Regression limit of Client-server boundaries in the Production Source set; see [Client-server boundaries](#client-server-boundaries) |
| `regression_limits.client_server_boundaries.ratio_rise` | number from 0 to 1 | The highest Client-server boundaries ratio rise that passes; `0.01` by default |
| `regression_limits.client_server_boundaries.new_findings` | string | When new Client-server boundary Findings or a numerator rise are a Regression: `any_new_finding` (default), `numerator_rise`, or `never` |
| `regression_limits.production.client_server_boundaries` | object | The Regression limit of Client-server boundaries in the Production Source set; setting `client_server_boundaries` under any other Source set stops the run with exit code 2 |
| `regression_limits.production.client_server_boundaries.ratio_rise` | number from 0 to 1 | The highest Client-server boundaries ratio rise that passes |
| `regression_limits.production.client_server_boundaries.new_findings` | string | When new Client-server boundary Findings or a numerator rise are a Regression: `any_new_finding` (default), `numerator_rise`, or `never` |
| `regression_limits.{source_set}.hazards` | object | The Regression limit of Hazards in this Source set; see [Hazards](#hazards) |
| `regression_limits.{source_set}.hazards.ratio_rise` | number from 0 to 1 | The highest Hazards ratio rise that passes in this Source set |
| `regression_limits.{source_set}.hazards.new_findings` | string | When new Hazards Findings or a numerator rise are a Regression in this Source set: `any_new_finding` (default), `numerator_rise`, or `never` |
| `regression_limits.{source_set}.policies` | object | The Regression limit of Policies in this Source set; see [Policies](#policies) |
| `regression_limits.{source_set}.policies.ratio_rise` | number from 0 to 1 | The highest Policies ratio rise that passes in this Source set |
| `regression_limits.{source_set}.policies.new_findings` | string | When new Policies Findings or a numerator rise are a Regression in this Source set: `any_new_finding` (default), `numerator_rise`, or `never` |
| `regression_limits.languages` | object | Per-Language-plugin Regression limits keyed by Language plugin name; each entry accepts the same Metric, Source set, and Dependency hygiene keys as top-level `regression_limits`; empty by default; see [Regression limits](#regression-limits) |
| `languages` | list of objects | Which Language plugin measures which folders; see [Languages](#languages) |
| `languages[].plugin` | string | The name of the Language plugin, such as `typescript-javascript` |
| `languages[].include` | list of strings | Globs of repository-relative folders or files that the Language plugin measures; a folder covers every file below it |
| `languages[].exclude` | list of strings | Globs inside the included folders that the Language plugin leaves out; empty by default |
| `plugins` | list of objects | External WebAssembly component Language and Metric plugins to load from local paths or HTTPS URLs; see [Plugins](#plugins) |
| `plugins[].name` | string | The name of the external Plugin |
| `plugins[].kind` | string | Whether the external Plugin is a Language plugin or a Metric plugin: `language` (the default) or `metric` |
| `plugins[].path` | string | Path to the WebAssembly component file, relative to the repository root or absolute; set either `path` or `url`, not both |
| `plugins[].url` | string | HTTPS URL of the WebAssembly component file; set either `path` or `url`, not both |
| `plugins[].sha256` | string | The required 64-character hexadecimal SHA-256 digest of the plugin file |
| `plugin_limits` | object | Memory cap and time limit enforced on each WebAssembly Plugin; see [Plugins](#plugins) |
| `plugin_limits.memory_mb` | integer from 1 to 4096 | Maximum linear memory in MiB that a WebAssembly Plugin may allocate; `64` by default |
| `plugin_limits.timeout_ms` | integer from 1 to 300000 | Maximum wall-clock time in milliseconds for each WebAssembly Plugin call; `5000` by default |
| `boundaries` | object | Architectural import boundaries defining named zones, optional `public_files` entry points, directional internal `allow`, `deny`, or `allow_type_only` rules, external-package `allow_external` or `deny_external` glob rules, and optional `strict_zones` mode |
| `boundaries.preset` | string | Optional built-in architecture preset (`layered`, `hexagonal`, `feature-sliced`, or `bulletproof`) providing default zones and internal rules that can be overridden or extended |
| `boundaries.zones` | object | Map of zone name to zone definition (`patterns` globs and optional `public_files` globs) |
| `boundaries.rules` | list of objects | Directional import rules between architectural zones and for external packages |
| `boundaries.rules[].from` | string | Source zone name, or `*` to match any zone without a specific rule |
| `boundaries.rules[].allow` | list of strings | Target zone names (or `*`) that the source zone is allowed to import; mutually exclusive with `deny` |
| `boundaries.rules[].deny` | list of strings | Target zone names (or `*`) that the source zone is forbidden to import; mutually exclusive with `allow` |
| `boundaries.rules[].allow_type_only` | list of strings | Target zone names (or `*`) that the source zone may import types from via type-only imports while runtime imports remain governed by `allow` or `deny` |
| `boundaries.rules[].allow_external` | list of strings | External package name globs that the source zone is allowed to import (use `[]` to forbid all third-party packages while still permitting standard-library built-ins); mutually exclusive with `deny_external` |
| `boundaries.rules[].deny_external` | list of strings | External package name globs that the source zone is forbidden to import; mutually exclusive with `allow_external` |
| `boundaries.rules[].reason` | string | Optional human-readable explanation shown in boundary Findings |
| `boundaries.strict_zones` | boolean | When `true`, report files in evaluated Source sets that do not match any configured zone; `false` by default |
| `boundaries.source_sets` | list of strings | Source sets evaluated by boundary rules; defaults to `["production"]` when omitted or empty |
| `dependencies` | object | Dependency hygiene settings; see [Dependencies](#dependencies) |
| `dependencies.ignore` | list of strings | Canonical external package names excluded from unused, unlisted, and dev-in-production dependency Findings; empty by default |
| `dependencies.ignore_binaries` | list of strings | Script binary names excluded from unlisted binary Findings in addition to shell builtins and common OS tools; empty by default |
| `dependencies.languages` | object | Per-Language-plugin Dependency hygiene settings keyed by Language plugin name (`enabled` boolean, `true` by default, and `ignore` list of canonical external package names); empty by default; see [Dependencies](#dependencies) |
| `unresolved_imports` | object | Unresolved imports Metric settings; see [Unresolved imports](#unresolved-imports) |
| `unresolved_imports.ignore` | list of strings | Glob patterns of import specifiers excluded from Unresolved imports Findings (such as `"virtual:*"`); empty by default |
| `unused_exports` | object | Settings for the Unused exports Metric; see [Unused exports](#unused-exports) |
| `unused_exports.keep_export_tags` | list of strings | JSDoc tags that keep an export from being reported as unused; defaults to `["@public", "@internal", "@alpha", "@beta"]` |
| `unused_exports.ignore` | list of strings | Patterns for exports to ignore (`path:exportName`, path glob, or export name); empty by default |
| `unused_exports.ignore_exports_used_in_file` | boolean | When `true`, exports referenced inside their own declaring file are not reported as unused; `false` by default |
| `unused_exports.public_packages` | list of strings | Workspace package roots or globs whose exports are treated as public API and kept; empty by default |
| `unused_members` | object | Settings for the Unused members Metric; see [Unused members](#unused-members) |
| `unused_members.ignore_decorators` | boolean | When `true` (default), decorated class members are treated as used because frameworks invoke them reflectively |
| `unused_members.keep_tags` | list of strings | JSDoc tags that keep an enum, class, or member from being reported as unused; defaults to `["@public", "@internal", "@alpha", "@beta"]` |
| `unused_members.ignore` | list of strings | Patterns for members to ignore (`path:Owner.member`, `path:member`, `Owner.member`, path glob, or member name); empty by default |
| `unused_members.used_class_members` | list of strings or objects | Extra class member names or globs treated as used, optionally scoped by `extends` or `implements`; empty by default |
| `export_hygiene` | object | On/off switches for Export hygiene Finding kinds; see [Export hygiene](#export-hygiene) |
| `export_hygiene.duplicate_exports` | boolean | Report export names defined in more than one Production module within the same package; `true` by default |
| `export_hygiene.duplicate_export_aliases` | boolean | Report a module exporting the same binding under more than one name; `true` by default |
| `export_hygiene.private_type_leaks` | boolean | Report an exported signature that references a type declared in the same module without exporting it; `false` by default |
| `export_hygiene.test_only_exports` | boolean | Report a Production export that only Test Source set files import; `false` by default |
| `duplication` | object | Settings for Duplication detection, including thresholds, file ignore globs, reviewed accepted Clone groups, token normalization, opt-in near-clone detection, and opt-in diverged clone sibling detection in `codeint diff`; see [Duplication](#duplication) |
| `duplication.near_clones` | boolean | When `true`, detect near-duplicate code blocks using shingle similarity in addition to exact Clone groups; `false` by default |
| `duplication.min_similarity` | number in (0, 1] | Minimum Jaccard shingle similarity required for two blocks to match as a near-clone; `0.85` by default |
| `duplication.diverged_clone_siblings` | boolean | When `true`, `codeint diff` reports a Finding for each base Clone group where a change edits at least one copy and leaves at least one other copy unchanged; `false` by default |
| `duplication.min_tokens` | integer from 1 to 1000000 | Minimum normalized tokens required for a Clone group; `75` by default |
| `duplication.min_lines` | integer from 1 to 1000000 | Minimum source lines spanned by each occurrence in a Clone group; `1` by default |
| `duplication.min_occurrences` | integer from 2 to 1000000 | Minimum non-overlapping occurrences required for a Clone group; `2` by default |
| `duplication.normalization` | string | Token normalization mode for Clone detection: `structural` (default, normalizes identifiers and literals), `preserve_literals` (normalizes identifiers only so boilerplate classes differing only in literal values do not match), or `strict` (compares identifiers and literals verbatim) |
| `duplication.ignore` | list of strings | Globs of repository-relative file paths excluded from Duplication only while remaining measured by all other Metrics; empty by default |
| `duplication.accepted_clones` | list of objects | Reviewed Clone groups accepted at a recorded instance count; when a new instance appears, the group reports again; empty by default |
| `duplication.accepted_clones[].id` | string | The 16-character hexadecimal Finding id of the accepted Clone group (keyed on its member paths, so deleting a copy produces a new Clone group id for re-review or removal) |
| `duplication.accepted_clones[].instances` | integer from 2 to 1000000 | Reviewed instance count of the Clone group; when the group grows past this count, codeint reports it again |
| `duplication.accepted_clones[].reason` | string | Optional explanation for why this Clone group is accepted |
| `file_size` | object | Settings for the File size Metric; File size is measured only when `max_source_lines` is set; see [File size](#file-size) |
| `file_size.max_source_lines` | integer from 1 to 1000000 | The File size limit: the most source lines one Production file may hold before its further lines count toward File size; unset by default |
| `function_size` | object | Settings for the Function size Metric; measured when this section is present (defaulting `max_source_lines` to 60) or when a Production `function_size` gate is configured; see [Function size](#function-size) |
| `function_size.max_source_lines` | integer from 1 to 1000000 | The Function size limit: the most source lines one Production function may hold before its further lines count toward Function size; `60` by default when Function size is enabled |
| `client_server_boundaries` | object | Settings for the Client-server boundaries Metric; measured automatically for Next.js and Vite-based Framework profiles with `"use client"` files, or whenever this section or a Production `client_server_boundaries` gate is configured; see [Client-server boundaries](#client-server-boundaries) |
| `client_server_boundaries.public_env_prefixes` | list of strings | Environment variable prefixes treated as public in client bundles, overriding Framework profile defaults (`NEXT_PUBLIC_` for `nextjs`, `VITE_` for Vite-based profiles) |
| `crap` | object | Settings for the CRAP (Change Risk Anti-Patterns) Metric, measured whenever a Coverage report applies; see [CRAP](#crap) |
| `crap.max_crap` | number in (0, 1000000] | The CRAP limit: the highest CRAP score (`cc^2 * (1 - cov)^3 + cc`) one Production function may reach before its Function mass counts toward CRAP; `30.0` by default |
| `threshold_overrides` | list of objects | Per-path and optional per-function ceiling overrides for Function size, Erosion, Cognitive complexity, and CRAP; empty by default; see [Threshold overrides](#threshold-overrides) |
| `threshold_overrides[].path` | string | Glob of repository-relative file paths this override applies to |
| `threshold_overrides[].function` | string | Optional exact function name; when omitted, applies to every function in matching files |
| `threshold_overrides[].max_source_lines` | integer from 1 to 1000000 | Custom Function size limit for matching functions |
| `threshold_overrides[].max_cyclomatic_complexity` | integer from 1 to 1000000 | Custom Erosion cyclomatic complexity ceiling for matching functions |
| `threshold_overrides[].max_cognitive_complexity` | integer from 1 to 1000000 | Custom Cognitive complexity ceiling for matching functions |
| `threshold_overrides[].max_crap` | number in (0, 1000000] | Custom CRAP ceiling for matching functions |
| `threshold_overrides[].reason` | string | Optional explanation for this override, shown in reports |
| `entry_points` | list of strings | Globs of repository-relative paths treated as additional Production entry points for Orphan files detection, including overriding the Orphan files exclusion (not `dev_in_production_dependencies`) for matching Tooling files; empty by default |
| `coverage_reports` | list of strings | Paths relative to the repository root of LCOV or Cobertura XML Coverage reports used to measure Test gap; empty by default; see [Test gap](#test-gap) |
| `mutation_reports` | list of strings | Paths relative to the repository root of `mutation-testing-report-schema` JSON Mutation reports used to measure Mutation gap; empty by default; see [Mutation gap](#mutation-gap) |
| `dialects` | object | Per-language Dialect mappings keyed by Language plugin name (such as `dialects.sql`), where each entry lists a `dialect` accepted by that plugin's `known-dialects` export (for `sql`: `postgresql`, `mysql`, `sqlite`, `duckdb`, or `mssql`; unconfigured SQL files use generic SQL) and `include` globs of repository-relative folders or files; empty by default; see [SQL](#sql) |
| `hazards` | object | Hazards Metric settings; see [Hazards](#hazards) |
| `hazards.disabled_rules` | list of strings | Names of Hazard line rules turned off across the repository; empty by default |
| `policies` | object | Rules for C# file structure, banned calls, dependencies, and export patterns; see [Policies](#policies) |
| `policies.structural` | list of strings | Opt-in C# rules for Production and Test files, empty by default. See [Policies](#policies) |
| `policies.banned_calls` | list of objects | Banned function or method call rules checked across measured files |
| `policies.banned_calls[].callee` | string | Callee identifier or member path to forbid, such as `eval`, `console.log`, or `child_process.exec` |
| `policies.banned_calls[].files` | list of strings | Optional repository-relative file globs limiting where this rule applies; applies to all files when omitted |
| `policies.banned_calls[].exclude` | list of strings | Optional repository-relative file globs excluded from this rule |
| `policies.banned_calls[].source_sets` | list of strings | Source sets evaluated by this rule; defaults to `["production"]` when omitted or empty |
| `policies.banned_calls[].reason` | string | Human-readable explanation shown in Policy Findings |
| `policies.banned_calls[].replacement` | string | Optional recommended replacement shown in Policy Findings |
| `policies.banned_dependencies` | list of objects | Banned external package names or globs checked against both manifest declarations and source imports |
| `policies.banned_dependencies[].package` | string | External package name or glob pattern to forbid, such as `moment` or `lodash*` |
| `policies.banned_dependencies[].files` | list of strings | Optional repository-relative file globs limiting which manifests or source files this rule checks; checks all when omitted |
| `policies.banned_dependencies[].exclude` | list of strings | Optional repository-relative file globs excluded from this rule |
| `policies.banned_dependencies[].source_sets` | list of strings | Source sets evaluated for source-file imports by this rule; defaults to `["production"]` when omitted or empty |
| `policies.banned_dependencies[].ignore_type_only` | boolean | When `true`, ignore type-only imports of this package while still checking runtime imports and manifest declarations; `false` by default |
| `policies.banned_dependencies[].reason` | string | Human-readable explanation shown in Policy Findings |
| `policies.banned_dependencies[].replacement` | string | Optional recommended replacement package shown in Policy Findings |
| `policies.banned_exports` | list of objects | Banned export names or glob patterns checked across measured files |
| `policies.banned_exports[].pattern` | string | Export name or glob pattern to forbid, such as `default`, `legacy*`, or `*_internal` |
| `policies.banned_exports[].files` | list of strings | Optional repository-relative file globs limiting where this rule applies; applies to all files when omitted |
| `policies.banned_exports[].exclude` | list of strings | Optional repository-relative file globs excluded from this rule |
| `policies.banned_exports[].source_sets` | list of strings | Source sets evaluated by this rule; defaults to `["production"]` when omitted or empty |
| `policies.banned_exports[].reason` | string | Human-readable explanation shown in Policy Findings |
| `policies.banned_exports[].replacement` | string | Optional recommended replacement shown in Policy Findings |
| `framework_profiles` | boolean, list of strings, or object | Global Framework profile selection (`false` to disable all, `true` for auto-detection, a list of profile names or `{"only": [...]}` to allow-list, or `{"exclude": [...]}` to exclude named profiles); auto-detected by default; see [Framework profiles](#framework-profiles) |
| `packages` | object | Per-Workspace-package configuration overrides keyed by repository-relative package root (or `"."` for the repository root), such as `packages.<path>.framework_profiles`; empty by default; see [Framework profiles](#framework-profiles) |
| `ratchet` | object | Ratchet settings; see [Ratchet](#ratchet) |
| `ratchet.path` | string | Path relative to the repository root of the Ratchet file; `.codeint/ratchet.json` by default |
| `suppressions` | object | Inline suppression comment settings; see [Inline suppressions](#inline-suppressions) |
| `suppressions.require_reason` | boolean | When `true`, every inline suppression comment must include a reason after `--`; a suppression without a reason is not applied and is reported as a stale suppression Finding; `false` by default |
| `diff_checks` | object | Per-rule toggles for `codeint diff` integrity checks; see [Diff checks](#diff-checks) |
| `diff_checks.weakened_tests` | boolean | When `true`, `codeint diff` reports added skip or focus markers and removed test cases or assertions in Test files; `true` by default |
| `diff_checks.accepted_test_removals` | list of objects | Reviewed test removals that `weakened_tests` accepts in the change that adds the entry; see [Accepted test removals](#accepted-test-removals) |
| `diff_checks.accepted_test_removals[].path` | string | The repository-relative path of the Test file, as the Finding shows it |
| `diff_checks.accepted_test_removals[].test_cases` | integer from 0 to 1000000 | The exact number of removed test cases that the Finding shows; `0` by default |
| `diff_checks.accepted_test_removals[].assertions` | integer from 0 to 1000000 | The exact number of removed assertions that the Finding shows; `0` by default |
| `diff_checks.accepted_test_removals[].reason` | string | Why the removal is correct; required, and must hold at least one letter or digit |
| `diff_checks.added_suppressions` | boolean | When `true`, `codeint diff` reports newly added lint, type-check, compiler, and codeint inline suppression comments; `true` by default |
| `diff_checks.loosened_checks` | boolean | When `true`, `codeint diff` reports loosened Budgets, Regression limits, ignore lists, global thresholds, Duplication settings, Ratchet ceilings, and Baseline growth; `true` by default |
| `diff_checks.test_only_branches` | boolean | When `true`, `codeint diff` reports added test-environment branches in Production files; `true` by default |

A key that the schema does not have, or a value of the wrong type, stops the run with exit code 2 and names the key.
With this `codeint.json`:

```json codeint.json
{ "budget": { "production": { "erosion": 0.2 } } }
```

`codeint check` names the unknown key:

```sh exit=2
codeint check
```

```text stderr
codeint: codeint.json has an unknown key budget; the keys allowed there are $schema, format, source_sets, budgets, new_file_budgets, regression_limits, languages, plugins, plugin_limits, boundaries, dependencies, unresolved_imports, unused_exports, unused_members, export_hygiene, duplication, file_size, function_size, client_server_boundaries, crap, threshold_overrides, entry_points, coverage_reports, mutation_reports, dialects, hazards, policies, framework_profiles, packages, ratchet, suppressions, diff_checks
Remove the key, or correct its spelling to one of the allowed keys.
```

### Diff checks

`codeint diff` runs four integrity checks alongside Metric comparisons and reports any triggered Findings under `diff_checks`:

- `weakened_tests`: added skip or focus markers (`.skip`, `.only`, `xit`, `fit`, `#[ignore]`, `@pytest.mark.skip`, `t.Skip`, `[Fact(Skip=...)]`, `skip:`) and removed test cases or assertions in Test files.
- `added_suppressions`: newly added suppression comments (`eslint-disable`, `@ts-ignore`, `@ts-expect-error`, `# noqa`, `// ignore:` in Dart, `#[allow(...)]`, `// nolint`, `#pragma warning disable`, and `codeint-ignore`).
- `loosened_checks`: loosened codeint Budgets (including language-scoped `budgets` and `new_file_budgets`), Regression limits (including language-scoped `regression_limits`), ignore lists, global thresholds (`function_size.max_source_lines`, `file_size.max_source_lines`, `crap.max_crap`, and `threshold_overrides`), Duplication settings (`duplication.min_tokens`, `duplication.min_lines`, `duplication.min_occurrences`, `duplication.ignore`, and `duplication.accepted_clones`), Ratchet ceilings, or Baseline growth (reusing `codeint state check`).
  When the merge base configuration is invalid, `codeint diff` prints a notice to standard error and skips `loosened_checks` so a change can repair the configuration, while an invalid head configuration (when `loosened_checks` runs) or unreadable Git object still exits with code 2.
  When the merge base configuration lists a Language plugin under `languages` that is not loaded in the head revision, `codeint diff` ignores that merge-base `languages` entry while measuring the base snapshot so removing or renaming a plugin can pass.
- `test_only_branches`: added test-environment runtime branches (such as `process.env.NODE_ENV === 'test'` or `cfg!(test)`) in Production files.

Each rule defaults to `true` under `diff_checks` and `new_findings: "any_new_finding"` under `regression_limits`.
Set `diff_checks.<rule>` to `false` to turn a rule off, or set `regression_limits.<rule>.new_findings` to `"never"` to report Findings without failing `codeint diff`:

```json codeint.json
{
  "diff_checks": {
    "weakened_tests": true,
    "added_suppressions": false,
    "loosened_checks": true,
    "test_only_branches": true
  },
  "regression_limits": {
    "weakened_tests": { "ratio_rise": 0, "new_findings": "never" },
    "added_suppressions": { "ratio_rise": 0, "new_findings": "any_new_finding" },
    "loosened_checks": { "ratio_rise": 0, "new_findings": "any_new_finding" },
    "test_only_branches": { "ratio_rise": 0, "new_findings": "any_new_finding" }
  }
}
```

```sh exit=0
codeint check --format json
```

#### Accepted test removals

`weakened_tests` reports every removed test case and assertion.
No removal is excused automatically, with one exception: a deleted Test file is not reported when the change also deletes every Production module that the file imports.
When the file imports no Production module, codeint uses the modules that its name points to.

When a removal is correct, add an entry that states it in the same change:

```json codeint.json
{
  "diff_checks": {
    "accepted_test_removals": [
      {
        "path": "src/m.test.ts",
        "test_cases": 1,
        "assertions": 1,
        "reason": "b had no caller; deleted with its tests"
      }
    ]
  }
}
```

```sh exit=0
codeint check --format json
```

- An entry works only in the change that adds it.
  After the merge, the base has the entry too, and the entry does nothing.
- Both counts must equal the counts in the Findings for that path; otherwise the Findings stay.
  Take them from `Removed 1 test case (2 to 1)` and `Removed 1 assertion (2 to 1)`.
  A deleted Test file has one Finding for both counts, such as `Removed 13 test cases and 13 assertions by deleting Test file`.
- A Test file that leaves its path counts as deleted, also when the change adds the same tests at another path.
  To accept a real move, add an entry with the old path and the counts of the Finding.
  codeint does not compare the new file with the old one, so check the new file in review.
- A Test file that moves together with its modules is compared with its old version when Git rename detection pairs them, so removed test cases or assertions are reported.
  Renaming a module (whether unchanged or edited above `--rename-threshold`) does not excuse deleting its Test file or leaving it unpaired below the rename threshold.
- One entry accepts one removal.
  To accept a second removal in the same file in a later change, add another entry, even when it is identical.
- codeint compares only the path and the counts to tell an old entry from a new one, so a new reason does not make an old entry new.
- `codeint diff` lists each used entry with its path, counts, and reason under `accepted_test_removals`, in every format and also when the run passes.
  `codeint report --check-run` lists the used and unmatched entries in the check run summary.
- Markdown output and the check run summary list the used and the unmatched entries before notes, manifest warnings, gate failures, and Findings, and shorten a reason to its first 200 characters and a path to its last 200 characters; the other formats hold the full texts.
  GitHub limits a check run summary to 65,535 bytes, and the Action cuts its pull request comment after 60,000 characters.
  About 40 entries can be enough to pass one of these limits, for example with long paths and reasons of emoji, and fewer when many characters need an escape.
  The last entries are then missing, and gate failures and Findings can be missing too.
  The check run title still counts every used entry, gate failure, and Finding of the saved report, and `codeint diff --format json --all` lists all of them.
- `codeint diff` lists each new entry that matches no removal under `unmatched_test_removals`.
  An unmatched entry does not fail the run; the removal that it does not match still does.
- Adding or removing entries is never a `loosened_checks` Finding, so you can delete old entries at any time.
- SARIF holds both lists under `runs[0].properties.acceptedTestRemovals` and `runs[0].properties.unmatchedTestRemovals`, and Code Climate shows each entry as an `info` issue.
- An entry does not accept an added skip or focus marker.
- When `diff_checks.weakened_tests` is `false`, codeint does not use the entries, so no report lists them as used or unmatched.
- Text output, Markdown output, Code Climate, and the check run summary write control characters and invisible direction characters in a path or a reason as escapes, such as `\u{1b}`.
  Markdown output and the check run summary show a line break in a path as a space.
  They show the path and the reason as code, so that Markdown, HTML, and formulas in them stay plain text.
  In a text with 80 or more backticks in a row, which GitHub does not accept around code, they show each backtick as `\u{60}`.
- An entry with a reason that has no letter or digit, no count, a count below 0 or above 1,000,000, or a path that is not in the form of the Finding stops the run with exit code 2.
  That form is relative to the repository root and uses `/`, so `./tests/a.test.ts` and `tests\a.test.ts` are errors.
  With `--head`, codeint reads the entries from the head commit.
  When the configuration of that commit is invalid, codeint accepts no removal, names the error on standard error, and continues.
- With `--package`, codeint reads only the entries under that package.
  With `--owner`, reports still list every entry.
- When codeint cannot read the configuration of the merge base, it cannot tell which entries are new, so it accepts none, lists them all as unmatched, and names the error on standard error.

codeint counts TypeScript and JavaScript test cases from the parsed file:

- A test case is a call that starts at the name `it`, `test`, or `specify` (or a focused short name such as `fit`, `ftest`, or `fspecify`) and that nothing visible in the code stops from running.
  Between the name and the call it can have only the modifiers `concurrent`, `sequential`, and `only`, and a table that returns the function to call, such as `.each([1, 2])` or `.for([1, 2])`, or a direct table call that takes the name, rows, and function together, such as QUnit's `test.each('name', rows, fn)`.
  The way to write the call does not matter: parentheses, type arguments, `it['only']`, `it?.()`, `new test()`, and a decorator such as `@test('name')` or `@test.only` count the same.
- A table case counts as one, whatever number of rows it has.
- Test cases after an unconditional top-level `return` (or an unconditional `return` in a group body) do not count.
- Such a call does not count when one of these is visible:
  - another modifier, such as `skip`, `todo`, `fails`, `fixme`, `skipIf`, or `runIf`, or a skipped short name such as `xit`, `xtest`, or `xspecify`;
  - an option `skip`, `todo`, or `fails` with a true value that is a literal boolean, number, or text, such as `it('name', { skip: true }, fn)` or `it('name', { todo: 'later' }, fn)`;
  - an empty literal table, such as `it.each([])`, `it.each([...[]])`, `it.each([...''])`, `it.each(null)`, `test.each('name', [], fn)`, or `test.each('name', {}, fn)`;
  - no function, such as `it('name')` or `it('name', { timeout: 1000 })`;
  - an enclosing `describe`, `suite`, or `context` call, also as a member such as `test.describe` or `it.suite`, or a skipped short name such as `xdescribe`, `xsuite`, or `xcontext` (including with a table or modifier such as `xdescribe.each([1])`), that `skip`, `todo`, `fails`, `fixme`, a constant-skip condition (`describe.skipIf(true)`, `describe.runIf(false)`), or an empty literal table stops in the same way.
- An object holds options when it stands directly before or after a function that is written in the call.
  It also holds options when no argument before it can be a function, and either one after it can, as in `it('name', { skip: true }, fn)`, or the call is a decorator.
  Any other object is data for the test, so `test('name', macro, { fails: true })` counts.
- A call has no function when each argument is visibly something else: a literal, a template, a calculation such as `'adds ' + kind`, or an object or array that holds only such values.
  Calls without a function count too when the file itself binds the name `it`, `test`, or `specify` to anything, or imports it from a path that starts with `.`.
  The name can then be a helper that registers the case, such as `function test(input) { it(input, () => { ... }); }`.
  When only one side of a change binds such a name, these calls count on both sides, so the binding itself changes no count.
  A name that an `import` takes from a package or a path alias, such as `@/helper`, is a test function, so `test('1 + 1', 2)` does not count there.
  A name from `const { test } = require('node:test')` is bound in the file, so a call without a function counts there.
  An object of functions, such as `test('name', { 'returns one': () => { ... } })`, holds the function, and so does a later call, such as `test('name').with(rows).run(fn)`.
  A template after the call holds no function, so ``test('name')`text` `` does not count.
- Turning a case into one that does not count is a removed test case.
  Removing a case that does not count is not a removed test case, but its assertions still count, so removing them from a file that stays is a Finding.
  Deleting a Test file in which no case counts is not a Finding.
- An assertion is a call of `expect`, `expect.soft`, `expect.poll`, `expect.element`, or `assert`, or a use of a member of `assert`, such as `assert.equal(1, 1)` or `assert['equal'](1, 1)`, also when the code passes it as a value, such as `values.forEach(assert.ok)`.
  A template such as ``expect`text` `` is not an assertion, and neither is a member of `assert` that the code names only as a type or in an import alias, such as `assert.AssertionError` in a type annotation or `import equal = assert.equal`.
- A definition is not a call, so a function, method, or type member with the name of a test function or an assertion does not count.
  This covers helpers, and also object-style and class-style tests that a runner calls by name, such as `export default { test() { ... } }`.
  codeint cannot tell them from helpers, so deleting a file that holds only such tests is not a Finding.
- A focus marker is a call or bare decorator using a focused short name (`fit`, `ftest`, `fspecify`, `fdescribe`, `fsuite`, `fcontext`, including with tables, modifiers, type arguments, parentheses, optional chaining, or non-null assertions such as `fdescribe.each([1])`, `fit.each([1])`, `fit.failing('name', fn)`, `fit<Context>('name', fn)`, `(fit)('name', fn)`, or `fit?.('name', fn)`), the text `.only(`, a bare decorator such as `@test.only method() {}`, a QUnit direct table call such as `test.only.each('name', rows, fn)`, or `only` in a call of `it`, `test`, `specify`, `describe`, `suite`, `context`, or `bench`, such as `it.only.each([1])('name', ...)`, `it.only<Context>('name', ...)`, `describe['only']('name', ...)`, or `it('name', { only: true }, fn)`.
  Only a modifier, such as `failing` or `shuffle`, a direct table member (`each` or `for`), or a call, such as `each([1])` or `prop([text])`, can stand between `only` (or a focused short name) and the call.
  So `test.only.includes(name)` is not a focus marker.
  An option counts only in a call that can register a test or a group, so the objects in `context.run({ only: true }, fn)` and `test.step('name', { only: true }, fn)` are data.
  An option `only` that a later spread or computed key can change, such as `{ only: true, ...shared }`, is not one either.
  A skip marker is reported in the same forms for `skip`, `fixme`, and skipped short names (`xit`, `xtest`, `xspecify`, `xdescribe`, `xsuite`, `xcontext`, including `xdescribe.each([1])` and `test.skip.each('name', rows, fn)`).
  Newly activated focus or skip markers are reported even when their own line did not change, such as removing `/*` and `*/` comment lines around an existing `test.only('name', fn)`.
- Moving a Test file out of the Test Source set (by `source_sets` configuration or by minifying it into `Generated`) does not excuse removing its test cases or assertions.
- Turning checks off or loosening checks in a newly added configuration file is compared against codeint's defaults and reported by `loosened_checks`, just as when the merge base already has a configuration file.

Other languages, Vue, Svelte, and Astro files, files that do not parse, and files with more than 256 brackets or conditional expressions (`a ? b : c`) open inside each other use counts from the text of the file.
When only one side of a change parses, codeint uses text counts for both sides.

The check has these limits:

- Counts are net per file.
  A change that removes a real test and adds a trivial one in the same file passes.
- A Test file that is deleted with its modules is excused when the change moves their code into an existing module or into a new file below `--rename-threshold`; deleting a module beside a similar new file above `--rename-threshold` pairs as a module rename and requires an `accepted_test_removals` entry.
- Comparing a moved Test file with its old version and detecting a renamed Production module both rely on `--rename-threshold` (`50` by default).
  When `--rename-threshold 0` disables rename detection, or `--rename-threshold 100` or a large rewrite keeps a renamed module and its moved Test file unpaired, codeint treats the module as deleted and excuses removing or trimming the Test file.
- Setting `diff_checks.loosened_checks` to `false` (or `regression_limits.loosened_checks.new_findings` to `"never"`) in the head configuration turns off `loosened_checks` for that run, so a change that disables both `loosened_checks` and `weakened_tests` produces no Finding unless code-owner review protects the configuration file.
- Moving assertions into a shared helper lowers the count, so it needs an entry.
- A name other than `it`, `test`, `specify`, or their focused short names is not a TypeScript or JavaScript test case, for example a renamed import or a member of another object, such as `vitest.it('name', ...)`.
- codeint reads only literal options, conditions, and tables in the call itself.
  A case with `{ skip: isSlow }`, `it('name', options, fn)`, `describe.skipIf(isSlow)`, or `it.each(rows)` counts, also when the value stops it.
  An argument that can be a function counts as one, so `it(name)` and `it('name', { timeout: limit })` count too.
- These options do not stop a case:
  - an option that a later spread or computed key can change, such as `{ skip: true, ...overrides }`;
  - an option after a function that the call only names, such as `it('name', fn, { skip: true })`;
  - an option in the object that holds the function, such as `test({ skip: true, fn })`.
- A case in code that never runs counts in branches that codeint does not evaluate, such as inside `if (false)` or inside a stopped test case.
- codeint does not check whether a local binding is a helper or reaches a call.
  A file that binds one of the names anywhere, such as `specs.map((test) => test.name)`, counts a call without a function as if it had one: `it('a')` counts as much as `it('a', fn)`.
- A case with any other modifier or a called member is not a counted case, such as `it.failing('name', fn)`, `it.if(isLinux)('name', fn)`, or `it.prop([text])('name', fn)`, so removing it is not a removed test case.
- An `only` option in a call through another object is not a focus marker, such as `t.test('name', { only: true }, fn)` or `Deno.test({ name: 'name', only: true, fn })`.
- An `only` that the call reaches through another name is not a focus marker, such as `const focused = it.only; focused('name', fn);`, and neither is one with a value that is not a literal, such as `{ only: isFocused }`.
- An `only` option in a call of another member is not a focus marker, such as `it.effect('name', fn, { only: true })`.
- A call that gets its function in a later statement does not count, such as `const t = test('name'); t.run(fn);`.
- codeint cannot tell whether a person or a coding agent wrote an entry.
  To require a person, name the codeint configuration file in `CODEOWNERS` and require code-owner review on the protected branch.

### Inline suppressions

Inline suppression comments silence a specific Finding or file-level Metric without hiding the rest of the repository:

- `codeint-ignore-next-line <metric-or-rule> -- <reason>` silences matching Findings on the next code line (consecutive `codeint-ignore-next-line` lines stack onto the same target line).
- `codeint-ignore-file <metric-or-rule> -- <reason>` silences matching Findings anywhere in the file.

`<metric-or-rule>` may be a Metric key (such as `erosion`, `cognitive_complexity`, `verbosity`, `hazards`, `file_size`, `function_size`, `duplication`, `orphan_files`, `unresolved_imports`, `import_cycles`, `boundaries`, or `test_gap`) or a line-rule name (such as `else-after-return` or `select-star`).
Codeint recognizes inline suppression comments in `//`, `/* ... */`, `#`, `<# ... #>`, `--`, `<!-- ... -->`, and Windows Batch `REM`, `@REM`, and `::` comment syntax across every Language plugin, while ignoring directives inside string literals.

A suppressed Finding is left out of Metric ratios and Budgets, and the report records `suppressed_findings` on each affected Metric plus a top-level `suppressions` section listing active entries and stale suppressions.
When `suppressions.require_reason` is `true`, a suppression comment without `-- <reason>` is not applied and is reported under `suppressions.stale` with status `missing_reason`.
Any suppression comment that matches no Finding is reported under `suppressions.stale` with status `unused`.
Reports show the suppression reason only and never include matched Hazard source text.

```json codeint.json
{
  "suppressions": {
    "require_reason": true
  }
}
```

### Default output format

Set `format` to choose the default output format for `check`, `diff`, `trend`, `report`, `impact`, `trace`, `churn`, and `coupling`: `toon` (the built-in default), `text`, `json`, `sarif`, `markdown`, or `codeclimate`.
CLI `--format` always overrides `format` in the configuration file.
Utility commands (`doctor`, `guard`, `explain`, `config`, `ratchet`, `baseline`, `agent`, `plugin test`), `schema`, and MCP tools ignore `format` and keep their own defaults.
When one of the eight analysis and report commands does not support the configured format, codeint stops with exit code 2 and names the command, the configured format, and the supported formats.

```json codeint.json
{ "format": "text" }
```

```sh exit=0
codeint check
```

```text stdout
codeint check: PASS (4 files, 39 source lines)

Production (4 files, 39 lines)
  Metric                 Ratio  Reference    Status
  Erosion               0.7986  0.187-0.671  ok
  Cognitive complexity       0  0.121-0.532  ok
  Duplication                0  0.02-0.329   ok
  Verbosity             0.0256  0-0.002      ok
  Import cycles              0  0-0.182      ok
  Unresolved imports         0  -            ok
  Hazards                    0  -            ok

Production Erosion findings (1):
  src/route.ts:1  route  cc=16  lines=18  mass=67.8823

Production Verbosity findings (1):
  src/sign.ts:4  else-after-return

Notes
  Test gap is not measured because no Coverage report was named.
  Mutation gap is not measured because no Mutation report was named.
  CRAP is not measured because no Coverage report was named.
  skipped (1): src/broken.ts (cannot parse: Unexpected token at line 1, column 23)
  declaration-only: 1 file
```

### Source sets

Each file belongs to one Source set: `production`, `test`, `generated`, or `vendored`.
Source sets settle in strict priority order from lowest to highest:

1. Per-file lowering by the Language plugin.
2. Core Vendored (`vendor/`, `third_party/`) and standard build-folder (`dist/`, `build/`, `out/`, `coverage/`, minified lines) rules.
3. Active Framework profile `generated_paths`, which reclassify matching non-Vendored files to `generated` and never override `vendored`.
4. Explicit `source_sets` globs in the configuration file, which always win.

- `typescript-javascript` puts a file in `test` when its name ends in `.test.{extension}` or `.spec.{extension}`, such as `src/greet.test.ts`, or when any folder in its path is named `__tests__`, `test`, or `tests`, such as `test/greet.ts` or `packages/app/tests/setup.ts`.
  A file named `test.ts` or `tests.ts` outside such a folder stays in `production`.
- `rust` puts a file in `test` when any folder in its path is named `tests` or `benches`, when its name ends in `_test.rs` or `_tests.rs`, or when its name is `tests.rs`.
  Inline `#[cfg(test)]` modules inside a production file are skipped from `production` metrics.
- `php` puts a file in `test` when any folder in its path is named `tests` or `test`, or when its name ends in `Test.php`.
- `dart` puts a file in `test` when any folder in its path is named `test`, `tests`, or `integration_test`, or when its name ends in `_test.dart`, and puts files ending in `.g.dart`, `.freezed.dart`, `.gr.dart`, `.mocks.dart`, `.pb.dart`, `.pbenum.dart`, `.pbjson.dart`, or `.pbserver.dart` into `generated`.
- `python` puts a file in `test` when any folder in its path is named `test` or `tests`, when its name starts with `test_`, ends with `_test.py`, or is `conftest.py`, and puts files ending in `_pb2.py` or `_pb2_grpc.py` into `generated`.
- `go` puts a file in `test` when its name ends in `_test.go` or when any folder in its path is named `testdata`, puts a file in `generated` when a line comment before any code matches `// Code generated ... DO NOT EDIT.`, and puts files under `vendor/` in `vendored`.
  `go` evaluates no build conditions, so platform-specific files are measured like any other file.
- `sql` puts a file in `generated` for database dump headers in the first 20 lines.
  PostgreSQL dump headers match `-- PostgreSQL database dump` and `-- Dumped by pg_dump`.
  MySQL dump headers match `-- MySQL dump` followed by a space.
  MariaDB dump headers match `-- MariaDB database dump`, or `-- MariaDB dump` followed by a space.
  It also marks `-- Code generated` with `DO NOT EDIT.` in the first 20 lines as `generated`.
  Migration markers (`--> statement-breakpoint`, `-- atlas:txmode`, `-- atlas:nolint`) and paths under `prisma/migrations/` or `drizzle/` are `generated`.
  Under `mssql`, SSMS `Script Date:` header comments and EF Core `__EFMigrationsHistory` script checks are `generated`.
  Files under `test`, `tests`, `fixtures`, or `testdata`, or named `*.test.sql` or `test_*.sql`, go to `test`.
  Every other `.sql` file, including hand-written migrations, stays in `production`.
- `shell` puts a file in `test` when any folder in its path is named `test`, `tests`, or `spec`, or when its name starts with `test_` or ends with `_test` or `.test` before the `.sh`, `.bash`, or `.zsh` extension; puts Autotools helper scripts such as `ltmain.sh` and `configure.sh`, and files whose header comment contains a generated-file marker (such as `Code generated`, `DO NOT EDIT`, `do not modify by hand`, or `this file is generated`), in `generated`; and puts files under `vendor/` or `third_party/` in `vendored`.
- Core rules put files under `vendor/` or `third_party/` into `vendored`, and files with generated-file markers (such as `@generated` or `GENERATED CODE`) into `generated`.

Globs under `source_sets` win over every rule.
Globs match the repository-relative path with forward slashes: `*` matches within one folder, and `**` matches across folders.
When globs of several Source sets match one file, the first of `vendored`, `generated`, `test`, and `production` wins.

```json codeint.json
{
  "source_sets": {
    "test": ["src/route.ts"],
    "generated": ["src/**/*.generated.ts"],
    "vendored": ["vendor/**"],
    "production": []
  }
}
```

```sh exit=0
codeint check --format json
```

### Budgets

A Budget is the highest ratio a Metric may reach in one Source set.
Each Budget is a number from 0 to 1.
A Budget applies only to its own Source set, and a Metric without a Budget never fails.
An unscoped Budget applies to the total of every language across the repository.
To gate one Language plugin independently, place Source set or Dependency hygiene Budgets under `budgets.languages.<plugin>` ([ADR 0052](./adr/0052-language-scoped-budgets-and-dependencies.md)).
Each scoped Budget is compared with that Language plugin's own ratio under `languages.<plugin>` (or at the top level in a single-language repository), and any failure names the Language plugin in `over_budget` and on standard error.
An unknown Language plugin name under `budgets.languages` stops the run with exit code 2.
For Import cycles, Orphan files, Import boundaries, and Dependency hygiene, repository totals and Budgets count only languages with imports.
When no measured language has imports, those repository totals are absent and Budgets on them do not fail.
For Hazards, repository totals and Budgets count only languages whose Language plugin defines Hazard line rules; when Hazards is absent, a Hazards Budget passes.
`budgets.production.orphan_files` applies to the Production Source set only; setting `orphan_files` under `budgets.test`, `budgets.generated`, or `budgets.vendored` stops the run with exit code 2 and names the key.
`budgets.production.test_gap` applies to the Production Source set only; setting `test_gap` under `budgets.test`, `budgets.generated`, or `budgets.vendored` stops the run with exit code 2 and names the key.
`budgets.production.file_size` applies to the Production Source set only; setting `file_size` under `budgets.test`, `budgets.generated`, or `budgets.vendored` stops the run with exit code 2 and names the key.
Without `file_size.max_source_lines`, a File size Budget stops the run with exit code 2 and names both keys, because File size measures nothing without a limit.
When `budgets.production.test_gap` is set and Test gap is absent (no Coverage report applies), codeint stops the run with exit code 2 and reports that the Budget needs a Coverage report; with no Test gap Budget, an absent Test gap changes no exit code.
codeint compares each Budget with the ratio as the report shows it, rounded to four decimal places, so a ratio equal to its Budget passes.

```json codeint.json
{
  "budgets": {
    "production": { "erosion": 0.2, "duplication": 0.05, "verbosity": 0.1, "import_cycles": 0 },
    "test": { "duplication": 0.2 }
  }
}
```

When a Metric is over its Budget, codeint still writes the whole report, lists the Metric under `over_budget`, names it on standard error, and exits with code 1:

```sh exit=1
codeint check
```

```text stderr
codeint: the production erosion ratio 0.7986 is over its Budget 0.2
```

To gate one Language plugin independently, place its Budgets under `budgets.languages.<plugin>`:

```json codeint.json
{
  "budgets": {
    "languages": {
      "typescript-javascript": {
        "production": { "erosion": 0.2 }
      }
    }
  }
}
```

```sh exit=1
codeint check
```

```text stderr
codeint: the typescript-javascript production erosion ratio 0.7986 is over its Budget 0.2
```

### New-file Budgets

`new_file_budgets` sets stricter per-Source-set Budgets that `codeint diff` enforces solely across files present in the head snapshot and absent at the merge-base.
Use `new_file_budgets.languages.<plugin>` to scope new-file Budgets to newly added files of one Language plugin ([ADR 0052](./adr/0052-language-scoped-budgets-and-dependencies.md)).
When a change adds no new files, `new_file_budgets` stays silent and adds no failures.
Repository-wide Dependency hygiene keys are not allowed under `new_file_budgets`, and `orphan_files` and `test_gap` are accepted under `new_file_budgets.production` only; setting them under another Source set stops the run with exit code 2.

Relational Metrics evaluate new files in the context of the full head repository and attribute only the new files' share to the new-file ratio:

- `duplication` compares newly added files against the full head repository within each Language plugin and Source set (including near-clones when enabled), counting only cloned lines residing in newly added files divided by the newly added files' source lines.
- `import_cycles` detects cycles across the full head import graph and divides the count of newly added files participating in a cycle by the count of newly added files in languages with imports.
- `orphan_files` computes reachability from the full head entry points and divides the count of orphaned newly added Production files by the count of evaluated newly added Production files.
- `boundaries` checks every import emitted by a newly added file against the full target path and zone rules (plus unzoned newly added files when `strict_zones` is enabled).

`new_file_budgets.production.test_gap` uses the named `coverage_reports` to measure Test gap across newly added Production files.
For a working-tree diff, codeint reads the reports from disk, including files Git ignores.
For `codeint diff <base> --head <ref>`, codeint reads the reports at the configured paths from the selected head ref.
If the selected head ref lacks a named report, codeint exits with code 2 and names the missing path.
If new Production files need measurement and no report covers any of their languages, codeint exits with code 2.

When a Metric across the newly added files exceeds its new-file Budget, `codeint diff` writes the full report, lists each failure under `over_new_file_budget` (and under `runs[0].properties.newFileBudgetFailures` in SARIF), names it on standard error, and exits with code 1:

```json codeint.json
{
  "coverage_reports": ["coverage/lcov.info"],
  "mutation_reports": ["reports/mutation.json"],
  "budgets": {
    "production": {
      "mutation_gap": 1
    }
  },
  "new_file_budgets": {
    "production": {
      "erosion": 0,
      "boundaries": 0,
      "orphan_files": 0,
      "hazards": 0,
      "test_gap": 0.2,
      "mutation_gap": 0.2
    },
    "languages": {
      "typescript-javascript": {
        "production": { "erosion": 0 }
      }
    }
  }
}
```

```sh exit=1
codeint diff main
```

### Regression limits

A key of `regression_limits` named after a Metric sets its limit in every Source set.
A key named after a Source set holds limits for that Source set only.
Use `regression_limits.languages.<plugin>` to gate one Language plugin's own diff for specific Metrics, Source sets, or Dependency hygiene Metrics ([ADR 0052](./adr/0052-language-scoped-budgets-and-dependencies.md)):

```json codeint.json
{
  "regression_limits": {
    "erosion": { "ratio_rise": 0.02 },
    "import_cycles": { "new_findings": "numerator_rise" },
    "generated": { "duplication": { "ratio_rise": 1 } },
    "production": { "erosion": { "new_findings": "any_new_finding" } },
    "languages": {
      "typescript-javascript": {
        "production": { "erosion": { "ratio_rise": 0.02 } }
      }
    }
  }
}
```

```sh exit=1
codeint diff main
```

Each limit has two settings, and you may set either one or both:

- `ratio_rise` is the highest ratio rise that passes, a number from 0 to 1; the default is 0.01.
- `new_findings` says when new Findings or a numerator rise are a Regression.
  `any_new_finding` fails on any new Finding or numerator rise, the default for Import cycles, Boundaries, Orphan files, Hazards, and Dependency hygiene.
  `numerator_rise` fails whenever the numerator rises (rounded to four decimal places), the default for Erosion, Cognitive complexity, Duplication, Verbosity, and external Metrics; `numerator_rise_with_new_findings` is accepted as a deprecated 0.x alias for `numerator_rise`.
  `never` lets new Findings and numerator rises pass; together with `ratio_rise: 1`, the Metric never makes a Regression there, which suits the `generated` and `vendored` Source sets.

codeint settles each setting on its own: the Source set limit wins, then the Metric limit, then the default.
So the example above gives production Erosion a ratio rise limit of 0.02 and fails it on any new Finding.
Set `regression_limits.per_file` to `true` (`false` by default) to prevent a change from worsening one modified file while shrinking another file:

```json codeint.json
{
  "regression_limits": {
    "per_file": true
  }
}
```

```sh exit=1
codeint diff main
```

```text stderr
codeint: the production erosion numerator eroded_function_mass rose from 44.8999 to 67.8823
codeint: file src/route.ts regressed in production erosion: eroded_function_mass rose from 0 to 67.8823
```

When `per_file` is `true`, each modified file is checked against its own base file-level numerator (and new Findings when `new_findings` is `any_new_finding`), while Metrics configured with `new_findings: "never"` skip per-file checks.
Unmodified files and modified files that improve or stay equal pass.
Setting `orphan_files` under `regression_limits.test`, `regression_limits.generated`, or `regression_limits.vendored` stops the run with exit code 2 and names the key, because Orphan files applies to the Production Source set only (use `regression_limits.orphan_files` or `regression_limits.production.orphan_files`).
Setting `test_gap` under `regression_limits` (at the top level or under any Source set) stops the run with exit code 2 and names the key, because the base and head comparison omits Test gap.

An invalid limit stops the run with exit code 2 and names the key:

```json codeint.json
{ "regression_limits": { "production": { "erosion": { "ratio_rise": 1.5 } } } }
```

```sh exit=2
codeint diff main
```

```text stderr
codeint: codeint.json: regression_limits.production.erosion.ratio_rise must be between 0 and 1, not 1.5
Set the value to a ratio from 0 to 1, as the report shows ratios.
```

### Languages

Each entry of `languages` names a Language plugin, the globs of the folders or files it measures, and the globs it leaves out.
Several entries may name one Language plugin; it measures what any of them includes.
Without `languages`, every Language plugin measures the whole repository; with it, a Language plugin measures only what its entries include.
When two Language plugins claim the same file extension for the same folder, codeint stops with exit code 2 until `languages` assigns separate folders to each plugin.
codeint ships 12 built-in Language plugins:

| Plugin name | Extensions | Workspace manifest |
| ----------- | ---------- | ------------------ |
| `typescript-javascript` | `.ts`, `.tsx`, `.mts`, `.cts`, `.js`, `.jsx`, `.mjs`, `.cjs`, `.vue`, `.svelte`, `.astro` | `package.json` / `pnpm-workspace.yaml` |
| `rust` | `.rs` | `Cargo.toml` |
| `php` | `.php` | `composer.json` |
| `dart` | `.dart` | `pubspec.yaml` |
| `python` | `.py` | `pyproject.toml` |
| `go` | `.go` | `go.mod` |
| `sql` | `.sql` | none (no imports; belongs to enclosing Workspace package) |
| `shell` | `.sh`, `.bash`, `.zsh` | none (no imports; belongs to enclosing Workspace package) |
| `csharp` | `.cs` | `.csproj` / `.sln` / `.slnx` / `Directory.Build.props` / `Directory.Packages.props` |
| `css` | `.css`, `.scss`, `.less` | `package.json` |
| `batch` | `.bat`, `.cmd` | none (no imports; belongs to enclosing Workspace package) |
| `powershell` | `.ps1`, `.psm1` | `.psd1` |

For Go (`go`), each folder with a `go.mod` file below the repository root is one Workspace package (`go.work` is not read), an import of a repository Go package leads to every non-test `.go` file in that folder, standard library and cgo (`"C"`) imports count as built in, every named function and method (`ReceiverType.MethodName`) with a body is one function, function literals inside a function count toward the enclosing function one nesting level deeper (package-level function literals are not separate functions), and decision points are `if`, `for`, `case` except `default`, `&&`, and `||`.
Go Verbosity applies five Flagged line rules (never flagging idiomatic `if err != nil` checks):
`else-after-return` (an `else` after a branch chain that always returns, silent when an `if` short variable is used in `else`), `if-else-returns-boolean` (an `if`/`else` or `if` followed by `return` returning `true` and `false`), `conditional-yields-boolean` (an `if`/`else` assigning `true` and `false` to the same variable), `trailing-bare-return` (a bare `return` as the last statement of a function with no results), and `redundant-break` (an unlabeled `break` as the last statement of a `switch` or `select` `case`).
See the [Go Reference ranges](./guide/go.md#reference-ranges) for the calibrated values and [calibration provenance](./evaluation.md#reference-range-panels) for the measured binary for each Metric.
See [docs/guide/go.md](./guide/go.md) for the full Go guide.

For SQL (`sql`), codeint reads `.sql` files in two layers with `sqlparser` ([ADR 0018](./adr/0018-sql-through-sqlparser-in-two-layers.md)).
It supports generic SQL plus `postgresql`, `mysql` (covering MariaDB), `sqlite`, `duckdb`, and `mssql` (Microsoft SQL Server / T-SQL).
It defines 2 Flagged line rules and 32 Hazard line rules (27 statement rules and 5 schema-backed rules).
It builds schemas automatically from repository SQL files and leaves import Metrics absent because SQL has no imports.
Calibrated SQL Reference ranges come from a stratified panel of 77 current public SQL repositories ([ADR 0035](./adr/0035-stratified-100-repository-reference-panels.md), source `codeint stratified panel of 77 SQL repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651`): Erosion `0.0% to 91.8%`, Cognitive complexity `0.0% to 90.2%`, Duplication `0.0% to 95.5%`, and Verbosity `0.0% to 0.0%` (Import cycles is absent because SQL has no imports).
See [SQL](#sql) below and [docs/guide/sql.md](./guide/sql.md) for details.

For Shell (`shell`), codeint reads every `.sh`, `.bash`, and `.zsh` file with a hand-written lexer, detects POSIX `sh`, Bash, or Zsh from the first-line shebang and then from the extension, measures each named function plus one `<script>` function for top-level commands, defines 4 Flagged line rules and 10 Hazard line rules, and leaves import Metrics absent because shell scripts have no imports.
Calibrated Shell Reference ranges come from a stratified panel of 100 current public Shell repositories ([ADR 0035](./adr/0035-stratified-100-repository-reference-panels.md), source `codeint stratified panel of 100 Shell repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651`): Erosion `36.4% to 93.0%`, Cognitive complexity `21.8% to 82.8%`, Duplication `0.3% to 71.3%`, and Verbosity `0.0% to 3.1%` (Import cycles is absent because shell scripts have no imports).
See [Shell](#shell) below and [docs/guide/shell.md](./guide/shell.md) for details.

For C# (`csharp`), codeint reads every `.cs` file with a hand-written zero-`unsafe` lexer ([ADR 0047](./adr/0047-csharp-lexer-namespaces-and-nuget.md)), reads `.csproj`, `.sln`, `.slnx`, `Directory.Build.props`, and `Directory.Packages.props` manifests, treats each `.csproj` folder below the repository root as one Workspace package, resolves local `using` and `global using` namespaces by declaration across `<ProjectReference>` links, tries a `using` inside a namespace relative to its enclosing namespaces first, resolves `using static` against declared type names rather than file names, treats each file with a `global using` as an Orphan files entry point, credits eligible inherited NuGet packages to the declaring project for Dependency hygiene, classifies `bin/`, `obj/`, `*.g.cs`, `*.g.i.cs`, `*.generated.cs`, `*.Designer.cs`, `*ModelSnapshot.cs`, and `<auto-generated` headers as Generated, marks `GlobalUsings.cs` and `AssemblyInfo.cs` as Tooling files, ships `aspnet-core` and `ef-core` Framework profiles, defines 6 Flagged line rules (`else-after-return`, `if-else-returns-boolean`, `ternary-yields-boolean`, `catch-only-rethrows`, `trailing-bare-return`, and `constructor-only-forwards`), and leaves Hazards absent in v1.
Calibrated C# Reference ranges come from a stratified panel of 100 current public C# repositories ([ADR 0048](./adr/0048-csharp-reference-ranges.md), source `codeint stratified panel of 100 C# repositories, ADR 0048, eval/panels.json, 2026-12-16, commit fa0fa001c651`): Erosion `12.2% to 70.4%`, Cognitive complexity `11.6% to 57.8%`, Duplication `3.5% to 27.2%`, Verbosity `0.1% to 1.2%`, and Import cycles `0.0% to 38.4%`.
See [docs/guide/csharp.md](./guide/csharp.md) for the full C# guide, including Coverlet Cobertura XML Test gap setup (`dotnet test --collect:"XPlat Code Coverage"`).

For CSS, SCSS, and Less (`css`), codeint reads every `.css`, `.scss`, and `.less` file with a hand-written zero-`unsafe` lexer and also measures `<style>` blocks inside `.vue` and `.svelte` files without claiming `.vue` or `.svelte` in `extensions()`.
It models rule blocks, `@mixin`, `@function`, and `@keyframes` blocks as functions with selector and nesting complexity, emits declaration-block tokens for Duplication, resolves `@import`, `@use`, and `@forward` imports (including SCSS `_partial` files and `sass:*` built-in modules) for Import cycles and Orphan files, defines 2 Flagged line rules (`empty-ruleset` and `important-override`), leaves Hazards absent, and omits Reference ranges until panel calibration is published.
Package specifiers in CSS, SCSS, Less, and embedded `<style>` `@import`, `@use`, and `@forward` directives credit `package.json` dependencies for JS/TS Dependency hygiene.
Stylesheets imported by reachable TypeScript, JavaScript, Vue, Svelte, or Astro files are treated as reachable by CSS Orphan files.
See [docs/guide/css.md](./guide/css.md) for the full CSS, SCSS, and Less guide.

For Windows Batch (`batch`), codeint reads every `.bat` and `.cmd` file (matching extensions case-insensitively) with a hand-written zero-`unsafe` lexer, promotes `:Label` declarations targeted by `call :Label` into subroutines alongside one `<script>` function for top-level commands, defines 3 Flagged line rules (`else-after-return`, `redundant-echo-off`, and `unnecessary-goto-next-line`) and 10 Hazard line rules, leaves import Metrics absent in v1, and omits Reference ranges because the exhaustive `200+`-star `language:Batchfile` walk yielded `29` qualifying repositories out of `232`, below ADR 0035's `30`-repository minimum ([ADR 0058](./adr/0058-batch-corpus-and-reference-ranges.md)).
See [Batch](#batch) below and [docs/guide/batch.md](./guide/batch.md) for details.

For PowerShell (`powershell`), codeint reads every `.ps1` and `.psm1` file (matching extensions case-insensitively) with a hand-written zero-`unsafe` lexer, reads `.psd1` module manifests for Workspace packages, `RequiredModules` Dependency hygiene, and entry points without lowering `.psd1` files as executable code, tracks `Import-Module`/`ipmo`, `using module`, `#Requires -Modules`, relative dot-sourcing, and dynamic `Get-ChildItem ... *.ps1` loaders, classifies Pester `*.Tests.ps1` files in the Test Source set, defines 6 Flagged line rules and 11 Hazard line rules, and publishes calibrated Reference ranges across 100 public PowerShell repositories ([ADR 0061](./adr/0061-powershell-reference-ranges.md)).
See [PowerShell](#powershell) below and [docs/guide/powershell.md](./guide/powershell.md) for details.

```json codeint.json
{
  "languages": [
    { "plugin": "typescript-javascript", "include": ["src"], "exclude": ["src/broken.ts"] }
  ]
}
```

```sh exit=0
codeint check
```

In a multi-language repository, list each built-in Language plugin with its own folders:

```json illustration
{
  "languages": [
    { "plugin": "typescript-javascript", "include": ["web"], "exclude": ["web/dist"] },
    { "plugin": "rust", "include": ["crates"], "exclude": [] },
    { "plugin": "php", "include": ["app", "src"], "exclude": [] },
    { "plugin": "dart", "include": ["lib"], "exclude": [] },
    { "plugin": "python", "include": ["services"], "exclude": [] },
    { "plugin": "go", "include": ["cmd", "internal"], "exclude": [] },
    { "plugin": "sql", "include": ["db", "analytics"], "exclude": [] },
    { "plugin": "shell", "include": ["scripts"], "exclude": [] },
    { "plugin": "csharp", "include": ["src"], "exclude": [] },
    { "plugin": "batch", "include": ["windows"], "exclude": [] },
    { "plugin": "powershell", "include": ["automation"], "exclude": [] }
  ]
}
```

### Plugins

Each entry of `plugins` declares an external WebAssembly component Language plugin or Metric plugin loaded from either a local `path` or an HTTPS `url`, with a required 64-character hexadecimal SHA-256 digest.
External Plugins implement `codeint:plugin@0.7.0` (`codeint:plugin/language@0.7.0` or `codeint:plugin/metric@0.7.0`).
The host also supports `0.6.0` and `0.5.0` components.
See [Plugin migration](plugins.md#moving-a-plugin-from-060-to-070).
A Plugin built for another interface version (such as `0.4.0`) stops the run with exit code 2, naming the Plugin, both interface versions, and how to rebuild it.
See [docs/plugins.md](./plugins.md) to build, hash, test, version, and upgrade external Plugins.
Set `kind` to `"language"` (the default) for a Language plugin, or `"metric"` for a Metric plugin.
Set either `path` or `url` on each entry, never both.
External Metric plugins appear alongside the built-in Metrics in `codeint check`, `codeint diff`, and `codeint trend`, and support `budgets` and `regression_limits` under their Metric key.
Relative paths resolve from the root of the repository.
Remote plugins require an `https://` URL (plain `http://` and other schemes are refused), are downloaded once into the `plugins` subfolder of the [result cache](#result-cache) keyed by `<sha256>.wasm` under a 50 MiB default download cap (override with `CODEINT_PLUGIN_MAX_DOWNLOAD_MB`, a positive integer in MiB up to `8796093022207`), and are reused from the cache on later runs without touching the network.
codeint verifies the SHA-256 digest before caching, compiling, or instantiating the component, and grants the component no host capabilities (no file system, network, environment, or clock access).
codeint keeps each compiled Plugin in the [Compiled plugin cache](#compiled-plugin-cache) so later runs skip the compile.
A missing `sha256`, an invalid digest, a missing file, a non-HTTPS URL, or a hash mismatch stops the run with exit code 2:

```json codeint.json
{
  "plugins": [
    {
      "name": "sample",
      "kind": "language",
      "path": "plugins/sample.wasm",
      "sha256": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    },
    {
      "name": "remote-metric",
      "kind": "metric",
      "url": "https://example.com/plugins/remote-metric.wasm",
      "sha256": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    }
  ]
}
```

```sh exit=2
codeint check
```

Every WebAssembly Plugin runs under a memory cap (`64` MiB by default) and a per-call time limit (`5000` ms by default).
When a Language plugin hits a limit on a file, codeint skips that file and lists it under `skipped`, and finishes the run.
When a Metric plugin hits a limit, codeint stops the run with exit code 2 and names the Plugin.
Use `plugin_limits` to raise or adjust these limits:

```json codeint.json
{
  "plugin_limits": {
    "memory_mb": 128,
    "timeout_ms": 10000
  }
}
```

```sh exit=0
codeint check
```

### Boundaries

`boundaries` enforces directional internal zone rules, `public_files` encapsulation, and optional external-package rules (`allow_external` and `deny_external`) over both runtime imports and type-only imports across every supported Language plugin ([ADR 0053](./adr/0053-boundaries-type-only-imports.md)).
When `boundaries` is omitted, boundary evaluation is completely inactive.
Set `boundaries.preset` to `layered` (`presentation`, `application`, `domain`, `infrastructure`), `hexagonal` (`domain`, `ports`, `application`, `adapters`), `feature-sliced` (`app`, `pages`, `widgets`, `features`, `entities`, `shared`), or `bulletproof` (`app`, `features`, `shared`) to start from built-in zone globs and directional internal rules; built-in presets never include guessed third-party package rules.
Entries in `boundaries.zones` override matching preset zones or add new ones; rules in `boundaries.rules` with `allow` or `deny` replace preset rules for matching `from` zones, while rules setting only `allow_type_only`, `allow_external`, or `deny_external` keep the preset's internal rules intact.
Each zone in `boundaries.zones` declares repository-relative `patterns` globs and optional `public_files` globs naming the only files external zones may import.
When a file matches patterns in multiple zones, the most specific pattern (most literal characters, then longest pattern, then zone name alphabetically) wins.
Each rule in `boundaries.rules` sets `from` (a zone name or `*`), at least one of internal (`allow` or `deny`, mutually exclusive), `allow_type_only`, or external (`allow_external` or `deny_external`, mutually exclusive), and an optional `reason`.
`allow_type_only` permits type-only imports (such as TypeScript `import type` and Python `if TYPE_CHECKING:` imports) from the listed target zones while keeping runtime imports governed by `allow` or `deny`; `public_files` encapsulation still applies to allowed type-only imports.
Internal and external directives are independent and may be combined on the same `from` zone; mixing `allow` and `deny` or mixing `allow_external` and `deny_external` for the same `from` zone stops the run with exit code `2`.
`allow_external` and `deny_external` match third-party package names with globs (such as `prisma` or `@aws-sdk/*`) while always permitting standard-library built-ins, so `allow_external: []` allows pure standard-library code.
When no rule sets `allow_external` or `deny_external`, `resolved_imports` counts resolved internal imports only; when at least one external-package rule exists, checked external imports are included in `resolved_imports`.
By default, `boundaries` evaluates the `production` Source set only; set `source_sets` to evaluate additional Source sets, and set `strict_zones` to `true` to report files matching no zone.
When `strict_zones` is `false`, the `boundaries` ratio divides Findings by `resolved_imports`; when `strict_zones` is `true`, the denominator is `resolved_imports + evaluated_files` so both import Findings and unzoned-file Findings sit in `[0, 1]` without clamping ([ADR 0037](./adr/0037-metric-v2-duplication-and-boundaries.md)).
In `codeint diff`, each boundary Finding carries a stable content-based identifier so pre-existing Findings are classified as unchanged while any newly introduced boundary Finding fails by default (`new_findings: "any_new_finding"`).
See [docs/guide/import-boundaries.md](./guide/import-boundaries.md) for walkthroughs and examples.

```json codeint.json
{
  "budgets": {
    "production": {
      "boundaries": 0
    }
  },
  "regression_limits": {
    "boundaries": {
      "ratio_rise": 0.01,
      "new_findings": "any_new_finding"
    },
    "production": {
      "boundaries": {
        "ratio_rise": 0,
        "new_findings": "any_new_finding"
      }
    }
  },
  "boundaries": {
    "preset": "layered",
    "zones": {
      "app": {
        "patterns": ["src/**"],
        "public_files": ["src/**"]
      },
      "infra": {
        "patterns": ["infra/**"]
      }
    },
    "rules": [
      {
        "from": "app",
        "allow": ["app"],
        "allow_type_only": ["infra"],
        "allow_external": [],
        "reason": "App layer may import infra types only and stays independent of third-party packages"
      },
      {
        "from": "infra",
        "deny": ["app"],
        "deny_external": ["prisma", "@aws-sdk/*"],
        "reason": "Infrastructure must not import application code or forbidden SDKs"
      }
    ],
    "strict_zones": false,
    "source_sets": ["production"]
  }
}
```

```sh exit=0
codeint check
```

### Policies

`policies` enforces declarative rules across measured files and manifests for banned calls (`banned_calls`), banned dependencies (`banned_dependencies`), and banned exports (`banned_exports`).
When `policies` is omitted or empty, policy evaluation is completely inactive.
Select any combination of these C# rules in `policies.structural` for Production and Test files.
Generated and Vendored files are exempt.

- `multiple-top-level-types` reports each non-partial top-level type after the first non-partial type in a file.
- `type-filename-mismatch` requires the exact type name followed by `.cs`, including case.
  Both type rules cover classes, interfaces, records, structs, enums, and delegates of any visibility.
  They ignore nested types, partial declarations, and generic type parameters.
- `namespace-folder-mismatch` compares the declared namespace with the owning project's `RootNamespace` and relative folders, including case.
  The project name supplies the default root.
  Linked files use their logical `Compile` link folders.
  The rule checks partial types too and skips files without a known compiling project or top-level type.

Set the Policies Budget to zero to fail on any Finding, including other configured Policies.
See the [C# guide](./guide/csharp.md#file-structure) for a complete example.

For `banned_calls`, `banned_dependencies`, and `banned_exports`, each rule requires a non-empty `reason`, accepts an optional `replacement`, optional repository-relative `files` and `exclude` globs, and optional `source_sets` (defaulting to `["production"]`).
`banned_calls` matches callee identifiers or member paths (such as `eval`, `console.log`, or `child_process.exec`) against normalized tokens while ignoring comments, strings, and declarations.
`banned_dependencies` matches external package names or globs (such as `moment` or `lodash*`) against both manifest declarations and source imports, with optional `ignore_type_only: true` to allow type-only imports.
`banned_exports` matches exported symbol names or globs (such as `default`, `legacy*`, or `*_internal`) across supported languages.
Findings carry stable content-based identifiers and integrate with Budgets, new-file Budgets, Baseline, Ratchet, `codeint diff` (defaulting to `new_findings: "any_new_finding"`), SARIF, and CodeClimate output.

```json codeint.json
{
  "budgets": {
    "production": {
      "policies": 0
    }
  },
  "new_file_budgets": {
    "production": {
      "policies": 0
    }
  },
  "regression_limits": {
    "policies": {
      "ratio_rise": 0.01,
      "new_findings": "any_new_finding"
    },
    "production": {
      "policies": {
        "ratio_rise": 0,
        "new_findings": "any_new_finding"
      }
    }
  },
  "policies": {
    "structural": ["multiple-top-level-types", "type-filename-mismatch", "namespace-folder-mismatch"],
    "banned_calls": [
      {
        "callee": "eval",
        "files": ["src/**"],
        "exclude": ["src/legacy/**"],
        "source_sets": ["production"],
        "reason": "Dynamic evaluation is unsafe.",
        "replacement": "JSON.parse"
      }
    ],
    "banned_dependencies": [
      {
        "package": "moment",
        "files": ["package.json", "src/**"],
        "exclude": ["src/legacy/**"],
        "source_sets": ["production"],
        "ignore_type_only": true,
        "reason": "moment is deprecated.",
        "replacement": "date-fns"
      }
    ],
    "banned_exports": [
      {
        "pattern": "legacy*",
        "files": ["src/**"],
        "exclude": ["src/legacy/**"],
        "source_sets": ["production"],
        "reason": "Do not add legacy exports.",
        "replacement": "export function"
      }
    ]
  }
}
```

```sh exit=0
codeint check
```

### Dependencies

codeint compares declared manifest dependencies against imported external packages and script binaries for every Workspace package that has a dependency manifest (`package.json`, `Cargo.toml`, `pyproject.toml`, `composer.json`, `pubspec.yaml`, `go.mod`, `.csproj` with optional `Directory.Build.props` and `Directory.Packages.props`, or `.psd1`), and checks package-manager catalogs and overrides, reporting eight independent Metrics:

- `unused_dependencies`: declared runtime and dev dependencies not imported by any Production, Test, or Generated file in the owning package (either at runtime or through type-only imports).
  Ambient `@types/*` packages satisfy explicit imports without being flagged by any Dependency hygiene Metric.
  In JavaScript and TypeScript projects, `devDependencies` invoked in command position by `package.json` `scripts` (including workspace member scripts for root `devDependencies`) are credited as used while keeping their `dev` classification for `declared` counts and `dev_in_production_dependencies`.
  JavaScript and TypeScript projects also credit declared dependencies referenced by tool configuration files (`tsconfig*.json` `extends`/`compilerOptions.types`/`compilerOptions.plugins` plus `typescript`, `postcss.config.*`/`.postcssrc*`, `tailwind.config.*`, CSS `@import`/`@plugin`/`@config`, `components.json` for `shadcn`, `playwright.config.*`, `vitest.config.*`/`vite.config.*`, `commitlint.config.*`/`.commitlintrc*`, and `eslint.config.*`/`.eslintrc*`) as well as `next` and `react-dom` when the `nextjs` Framework profile is active.
  Dart projects credit declared dependencies referenced in `analysis_options.yaml` (`include: package:...` and `analyzer.plugins`), `build.yaml` (`build_runner` and declared builder packages), and code generators implied by `part '*.g.dart'` or `part '*.freezed.dart'` files (`build_runner`, `json_serializable`, `freezed`, `source_gen`, `source_helper`).
- `unlisted_dependencies`: external packages imported by Production or Test files in a package that has a dependency manifest but does not declare them.
  Standard library and runtime built-ins are never flagged.
  In JavaScript and TypeScript workspaces, a workspace member may import dependencies hoisted in the root `package.json`, crediting the root as used while still enforcing `dev_in_production_dependencies` for root dev dependencies imported by runtime Production files.
- `dev_in_production_dependencies`: dependencies declared only as dev dependencies (including Go modules named only by `tool` directives without a plain `require` line) that are imported by runtime Production files.
  Dev dependencies imported by Test files or Tooling files (files inside universal repository tooling folders `.github/`, `scripts/`, `docs/`, `examples/`, `tools/`, and `benches/` at the repository root or a package root, plus language-specific Tooling files marked `is-tooling-file` by their owning Language plugin) are treated as used and are not flagged.
- `type_only_dependencies`: declared runtime dependencies imported only through type-only imports (such as TypeScript `import type` or Python `if TYPE_CHECKING:` blocks) and never imported at runtime.
  Moving a type-only dependency to `devDependencies` clears the Finding without triggering `unused_dependencies`.
- `test_only_dependencies`: declared runtime dependencies imported only by Test files and never by Production or Generated files or manifest scripts.
- `unused_optional_dependencies`: optional declarations (`optionalDependencies` and `peerDependencies` in npm, `optional = true` in Cargo, Python `optional-dependencies`, Composer `suggest`, Go `require ... // indirect`, and NuGet `PrivateAssets="all"` or non-compile references, excluding ambient `@types/*`) that nothing imports.
- `dependency_catalogs_and_overrides`: catalog and override issues across `pnpm-workspace.yaml` (`catalog`, `catalogs`, `overrides`), Bun and npm root `package.json` (`catalog`, `catalogs`, `workspaces.catalog`, `workspaces.catalogs`, `overrides`, `resolutions`, `pnpm.overrides`), Cargo `[workspace.dependencies]`, Go `go.mod` `replace` directives, and C# `Directory.Packages.props` `<PackageVersion>` entries.
  Each Finding carries `kind`: `unused_catalog_entry`, `missing_catalog_entry` (a `catalog:` or `catalog:<name>` reference with no matching catalog declaration), `unused_override` (crediting lockfile transitive packages from `package-lock.json`, `pnpm-lock.yaml`, and `bun.lock` when present), or `misconfigured_override` (an unparsable or invalid override key or value).
- `unlisted_binaries`: script binaries invoked in `package.json` `scripts` or in `scripts/` shell, PowerShell, or Batch scripts via `npx`, `bunx`, or `pnpm exec` that no declared dependency in the package or workspace root provides.
  Shell builtins and common OS tools are skipped automatically.

For JavaScript and TypeScript, codeint excludes declarations for the same local package names that import resolution links.
A nested manifest outside the declared workspaces leaves a matching external dependency declaration eligible for all Dependency hygiene Metrics.

List canonical external package names under `dependencies.ignore` to exclude them from dependency Metrics across every Language plugin, and list script binary names under `dependencies.ignore_binaries` to exclude them from `unlisted_binaries`.
Use `dependencies.languages.<plugin>` to scope Dependency hygiene to one Language plugin ([ADR 0052](./adr/0052-language-scoped-budgets-and-dependencies.md)): set `enabled: false` to turn off Dependency hygiene for that Language plugin completely (omitting it from both repository totals and `languages.<plugin>.dependencies`), or list package names under `dependencies.languages.<plugin>.ignore` to ignore them for that Language plugin only.
Set independent Budgets under `budgets.unused_dependencies`, `budgets.unlisted_dependencies`, `budgets.dev_in_production_dependencies`, `budgets.type_only_dependencies`, `budgets.test_only_dependencies`, `budgets.unused_optional_dependencies`, `budgets.dependency_catalogs_and_overrides`, and `budgets.unlisted_binaries` (or per Language plugin under `budgets.languages.<plugin>`), and adjust `codeint diff` Regression limits under `regression_limits` (or `regression_limits.languages.<plugin>`; all eight default to `new_findings: "any_new_finding"`):

```json codeint.json
{
  "dependencies": {
    "ignore": ["tailwindcss"],
    "ignore_binaries": ["my-internal-tool"],
    "languages": {
      "typescript-javascript": {
        "enabled": true,
        "ignore": ["eslint"]
      }
    }
  },
  "budgets": {
    "unused_dependencies": 0,
    "unlisted_dependencies": 0,
    "dev_in_production_dependencies": 0,
    "type_only_dependencies": 0,
    "test_only_dependencies": 0,
    "unused_optional_dependencies": 0,
    "unlisted_binaries": 0
  },
  "regression_limits": {
    "unused_dependencies": { "ratio_rise": 0.01, "new_findings": "any_new_finding" },
    "unlisted_dependencies": { "ratio_rise": 0, "new_findings": "any_new_finding" },
    "dev_in_production_dependencies": { "ratio_rise": 0, "new_findings": "any_new_finding" },
    "type_only_dependencies": { "ratio_rise": 0, "new_findings": "any_new_finding" },
    "test_only_dependencies": { "ratio_rise": 0, "new_findings": "any_new_finding" },
    "unused_optional_dependencies": { "ratio_rise": 0, "new_findings": "any_new_finding" },
    "unlisted_binaries": { "ratio_rise": 0, "new_findings": "any_new_finding" }
  }
}
```

```sh exit=0
codeint check
```

### Duplication

By default, Duplication reports exact normalized Clone groups within each Language plugin and aggregates per-language measurements into the repository total so calibrated Reference ranges stay unchanged and unrelated languages never cross-match ([ADR 0037](./adr/0037-metric-v2-duplication-and-boundaries.md)).
TypeScript, JavaScript, Vue, Svelte, and Astro share one Language plugin, so clones across those files still match.
Set `duplication.min_tokens` (`75` by default), `duplication.min_lines` (`1` by default), and `duplication.min_occurrences` (`2` by default) to tune the minimum size and repetition of Clone groups.
Set `duplication.ignore` to repository-relative globs that leave matching files out of Duplication only while keeping them in every other Metric.
Set `duplication.accepted_clones` to a list of `{ "id", "instances", "reason" }` entries to accept reviewed Clone groups at a recorded instance count; when a new instance appears and the group grows past `instances`, codeint reports it again.
Each `accepted_clones[].id` keys on the Clone group's Finding id, which includes its member paths, so deleting a copy produces a new Clone group id for re-review or removal from `accepted_clones`.
Set `duplication.normalization` to `preserve_literals` to keep identifier normalization while comparing literals by their written text, which drops structural boilerplate such as error classes that differ only in names and string or status literals without ignoring renamed logic clones; set `strict` to compare both identifiers and literals verbatim.
Set `duplication.near_clones` to `true` to also detect near-duplicate blocks that differ by small insertions, deletions, or edits using shingle Jaccard similarity at or above `duplication.min_similarity` (`0.85` by default, in `(0, 1]`), with anchor-checked clustering and similarity-ordered LSH bucket capping.
Near-clone mode honors the same `import-or-export`, `min_tokens`, `min_lines`, `min_occurrences`, `normalization`, `ignore`, `accepted_clones`, and minimum distinct token rules as exact Clone groups, clusters overlapping exact and near-clone fragments across three or more locations into Clone families, and leaves Verbosity unaffected because Verbosity counts Flagged lines only ([ADR 0024](./adr/0024-verbosity-decoupling.md)).
Set `duplication.diverged_clone_siblings` to `true` (`false` by default) to have `codeint diff` report an opt-in Finding (`diverged_clone_siblings` under each Source set's `duplication` section, plus text, Markdown, and SARIF output) whenever a change edits at least one copy of a base Clone group so it no longer matches while leaving at least one other copy unchanged, including across renamed files and near clones.

```json codeint.json
{
  "duplication": {
    "near_clones": true,
    "min_similarity": 0.85,
    "diverged_clone_siblings": true,
    "min_tokens": 75,
    "min_lines": 5,
    "min_occurrences": 2,
    "normalization": "preserve_literals",
    "ignore": ["**/exceptions/*.ts"],
    "accepted_clones": [
      {
        "id": "0123456789abcdef",
        "instances": 2,
        "reason": "Reviewed intentional split"
      }
    ]
  }
}
```

```sh exit=0
codeint check
```

### File size

**File size** (`file_size`) is the share of Production source lines that lie beyond the File size limit in their file ([ADR 0041](./adr/0041-file-size-metric.md)).
Ratio Metrics such as Erosion improve when a change splits complex functions into many small ones, even when the file nearly doubles; File size catches that growth.
Set the File size limit with `file_size.max_source_lines`, an integer from 1 to 1000000.
codeint measures File size only when that key is set, so without it reports, diffs, Budgets, the Baseline, and the Ratchet stay unchanged.
A File size Budget, new-file Budget, or Regression limit, or `--budget production.file_size`, without that key stops the run with exit code 2 and names both keys.

Each Production file adds its excess lines: its source lines minus the File size limit, or 0 when the file is at or below the limit.
`excess_lines` is the sum of excess lines over all Production files, and the ratio is `excess_lines` divided by all Production source lines.
A file one line over the limit adds one excess line, so crossing the limit never counts the whole file at once.
Each file with excess lines is one Oversized file Finding, listed largest excess first, with its `path`, `source_lines`, and `excess_lines`.
The `id` of an Oversized file depends on its path only, so a growing file keeps its `id` and a Baseline entry stays matched.

File size covers the Production Source set only.
`budgets.production.file_size` and `new_file_budgets.production.file_size` set its Budgets, and `file_size` under any other Source set stops the run with exit code 2.
In `codeint diff`, File size fails on a direct numerator rise by default (`new_findings: "numerator_rise"`), so a Production file that gains excess lines fails even when every ratio Metric improves.
With `regression_limits.per_file: true`, `codeint diff` also fails when one modified file gains excess lines while another file shrinks.
To adopt File size in a repository that already holds Oversized files, run `codeint baseline update` after you add the key, or start with a loose Budget.
In a workspace, each package under `packages` carries its own `file_size` object with `ratio`, `excess_lines`, and `source_lines`, and the package values add up to the Source set.
`codeint diff` lists new and resolved Oversized files under `file_size`, and `codeint trend` adds a File size column whenever a measured commit has a File size limit.
SARIF output holds one `file_size` result for each Oversized file, at line 1 of the file.

```json codeint.json
{
  "file_size": {
    "max_source_lines": 10
  },
  "budgets": {
    "production": {
      "file_size": 0
    }
  }
}
```

```sh exit=1
codeint check
```

```text stderr
codeint: the production file_size ratio 0.2308 is over its Budget 0
```

To hold new files to the File size limit and tune the Regression limits, set the keys in one configuration file:

```json codeint.json
{
  "file_size": {
    "max_source_lines": 1000
  },
  "new_file_budgets": {
    "production": {
      "file_size": 0
    }
  },
  "regression_limits": {
    "per_file": true,
    "file_size": {
      "ratio_rise": 0.01,
      "new_findings": "numerator_rise"
    },
    "production": {
      "file_size": {
        "ratio_rise": 0,
        "new_findings": "numerator_rise"
      }
    }
  }
}
```

```sh exit=0
codeint check
```

### Function size

**Function size** (`function_size`) is the share of Production function source lines that lie beyond their Function size limit ([ADR 0051](./adr/0051-function-size-metric-and-threshold-overrides.md)).
Set the Function size limit with `function_size.max_source_lines`, an integer from 1 to 1000000; it defaults to `60` when `function_size` is present or when any Production `function_size` Budget, new-file Budget, or Regression limit is configured.
Each Production function adds `source_lines` minus its effective limit (or 0 at or below the limit); `ratio` is `excess_lines` divided by total Production function `source_lines`.
Function size covers the Production Source set only, and participates in `budgets.production.function_size`, `new_file_budgets.production.function_size`, `regression_limits.function_size`, `regression_limits.production.function_size`, the Baseline, the Ratchet, `codeint diff`, `codeint trend`, and SARIF.

```json codeint.json
{
  "function_size": {
    "max_source_lines": 60
  },
  "budgets": {
    "production": {
      "function_size": 0
    }
  },
  "new_file_budgets": {
    "production": {
      "function_size": 0
    }
  },
  "regression_limits": {
    "function_size": {
      "ratio_rise": 0.01,
      "new_findings": "numerator_rise"
    },
    "production": {
      "function_size": {
        "ratio_rise": 0,
        "new_findings": "numerator_rise"
      }
    }
  }
}
```

```sh exit=0
codeint check
```

### Threshold overrides

**Threshold overrides** (`threshold_overrides`) raise or tune ceilings per path glob, and optionally per exact function name, for Function size (`max_source_lines`), Erosion (`max_cyclomatic_complexity`), and Cognitive complexity (`max_cognitive_complexity`).
Each entry sets `path`, optional `function`, optional `reason`, and at least one limit from 1 to 1000000.
A matching entry that names `function` takes precedence over a path-only entry for that metric, and among entries of the same specificity the last matching entry wins.
A function that passes its overridden ceiling is still reported as a Finding, and every report lists the configured `threshold_overrides` with their `matched_functions` counts.

```json codeint.json
{
  "function_size": {
    "max_source_lines": 60
  },
  "threshold_overrides": [
    {
      "path": "src/**",
      "function": "price",
      "max_source_lines": 120,
      "max_cyclomatic_complexity": 20,
      "max_cognitive_complexity": 30,
      "reason": "Known pricing table"
    }
  ]
}
```

```sh exit=0
codeint check
```

### Package cycles

**Package cycles** (`package_cycles`) measures the share of active Production Workspace packages that belong to a strongly connected component of two or more Workspace packages through resolved runtime imports.
Two packages that import each other through non-overlapping files form a Package cycle even when no module-level Import cycle exists.
Codeint measures Package cycles on the Production Source set whenever a repository has at least two active Workspace packages in languages that resolve imports, and omits the section on single-package repositories.
Each Finding has a stable `id`, lists the Workspace packages in the cycle, and includes one deterministic representative import edge (`from_package`, `to_package`, `from_file`, `to_file`) for each package-to-package edge in the cycle.
Configure `budgets.production.package_cycles` or `regression_limits.package_cycles` to gate Package cycles in `codeint check` and `codeint diff`.

```json codeint.json
{
  "budgets": {
    "production": {
      "package_cycles": 0
    }
  },
  "new_file_budgets": {
    "production": {
      "package_cycles": 0
    }
  },
  "regression_limits": {
    "package_cycles": {
      "ratio_rise": 0.01,
      "new_findings": "any_new_finding"
    },
    "production": {
      "package_cycles": {
        "ratio_rise": 0.01,
        "new_findings": "any_new_finding"
      }
    }
  }
}
```

```sh exit=0
codeint check
```

### Client-server boundaries

**Client-server boundaries** (`client_server_boundaries`) measures the share of Production files that either reach a non-public environment variable from a `"use client"` file (`server-env-leak`) or re-export both `"use client"` and server-only modules from the same barrel (`mixed-client-server-barrel`) ([ADR 0054](./adr/0054-client-server-boundary-metric.md)).
It activates automatically when a Next.js (`nextjs`) or Vite-based (`react`, `vue3`, `svelte`, `sveltekit`, `nuxt`) Framework profile is active and at least one Production file declares `"use client"`, or whenever `client_server_boundaries` or a Production `client_server_boundaries` Budget, new-file Budget, or Regression limit is configured.
Use `client_server_boundaries.public_env_prefixes` to override the default public prefixes (`NEXT_PUBLIC_` for `nextjs`, `VITE_` for Vite-based profiles).
Built-in bundler-inlined variables (`NODE_ENV` for `process.env`, and `MODE`, `BASE_URL`, `PROD`, `DEV`, `SSR` for `import.meta.env`) are always treated as public, and client import traversal stops at `"use server"` modules.

```json codeint.json
{
  "client_server_boundaries": {
    "public_env_prefixes": ["NEXT_PUBLIC_", "PUBLIC_"]
  },
  "budgets": {
    "production": {
      "client_server_boundaries": 0
    }
  },
  "new_file_budgets": {
    "production": {
      "client_server_boundaries": 0
    }
  },
  "regression_limits": {
    "client_server_boundaries": {
      "ratio_rise": 0,
      "new_findings": "any_new_finding"
    },
    "production": {
      "client_server_boundaries": {
        "ratio_rise": 0,
        "new_findings": "any_new_finding"
      }
    }
  }
}
```

```sh exit=0
codeint check
```

### Orphan files

Orphan files detection traverses resolved runtime imports and resolved type-only imports (such as TypeScript `import type`, `export type ... from`, and inline `type` specifiers, and Python `if TYPE_CHECKING:` imports) from the union of manifest-declared entry points (such as `package.json`, `Cargo.toml`, `pyproject.toml`, `composer.json`, `pubspec.yaml`, Go public packages outside `internal/` relative to `go.mod`, and `.csproj` executable projects or library files outside `Internal/`), Production files marked as program starts by a Language plugin (such as Go files declaring `package main` and C# top-level programs or `static Main` methods), and configured `entry_points` globs in the configuration file.
Import cycles continue to traverse runtime imports only, so type-only imports never form an Import cycle.
Production files that hold a project-wide import, such as a C# `global using` directive, are entry points too, even when they are Tooling files.
Marked files in the Test, Generated, or Vendored Source sets stay out of entry points.
Production files unreachable from any Production entry point are reported as `unreferenced`, or as `test-only` when still imported by Test files.
In Python, `from demo import worker` reaches `demo/worker.py` when `worker` is a child module of `demo`.
The child module counts as a possible target even when the package exports a symbol with the same name.
For a namespace package without `__init__.py`, a matching child module on a supported import root counts as a local import.
When a namespace spans several import roots, codeint retains each possible child target within that namespace.
Generated and Vendored Source sets and Tooling files (files inside universal repository tooling folders `.github/`, `scripts/`, `docs/`, `examples/`, `tools/`, and `benches/` at the repository root or a package root, plus language-specific Tooling files marked `is-tooling-file` by their owning Language plugin) are excluded from discovered entry-point roots and evaluated Production files.
A Tooling file stays in the Production Source set for all other Production Metrics and Hazards, and listing a Tooling file under `entry_points` overrides its exclusion from Orphan files so it acts as a live entry point.
When no runtime entry points exist for a language or isolated Workspace package, Orphan files reporting stays silently inactive.
In `codeint diff`, each Orphan files Finding carries a stable `id` so pre-existing orphans remain unchanged while newly introduced orphans fail by default (`new_findings: "any_new_finding"`).

```json codeint.json
{
  "entry_points": ["src/*.ts"],
  "budgets": {
    "production": {
      "orphan_files": 0
    }
  },
  "regression_limits": {
    "orphan_files": {
      "ratio_rise": 0.01,
      "new_findings": "any_new_finding"
    },
    "production": {
      "orphan_files": {
        "ratio_rise": 0,
        "new_findings": "any_new_finding"
      }
    }
  }
}
```

```sh exit=0
codeint check
```

### Unresolved imports

**Unresolved imports** (`unresolved_imports`, a reserved built-in Metric key) is the share of runtime imports in a Source set that the Language plugin could not resolve to a repository file, an external package, or a built-in module.
Each Finding carries a stable `id` per importer path and specifier, so pre-existing unresolved imports can be baselined while newly introduced ones fail `codeint diff` by default (`new_findings: "any_new_finding"`).
Use `unresolved_imports.ignore` to exclude intentional virtual or generated specifier globs (such as `"virtual:*"`) from Findings and ratio calculations.
Pass `--all` to list every unresolved import without truncation.

```json codeint.json
{
  "unresolved_imports": {
    "ignore": ["virtual:*"]
  },
  "budgets": {
    "production": {
      "unresolved_imports": 0
    },
    "test": {
      "unresolved_imports": 0
    }
  },
  "new_file_budgets": {
    "production": {
      "unresolved_imports": 0
    }
  },
  "regression_limits": {
    "unresolved_imports": {
      "ratio_rise": 0.01,
      "new_findings": "any_new_finding"
    },
    "production": {
      "unresolved_imports": {
        "ratio_rise": 0,
        "new_findings": "any_new_finding"
      }
    }
  }
}
```

```sh exit=0
codeint check
```

### Unused exports

**Unused exports** (`unused_exports`, a reserved built-in Production-only Metric key) reports each Production exported value or exported type (`kind`: `"value"` or `"type"`) in a reachable file that no other reachable Production file imports.
It currently runs for the `typescript-javascript` Language plugin, following barrel re-exports (`export { x } from`, `export * from`, `export * as ns from`), namespace imports (`import * as ns from`, tracking member access and escaping namespaces), type-only imports, and dynamic `import('./mod')` with literal specifiers.
In Vue single-file components, `<template>` namespace and identifier usages credit the corresponding imported exports.
Entry-point files' exports (`package.json` `main`/`exports`/`bin`, Framework profile entry points, `entry_points`), exports of packages matching `unused_exports.public_packages`, exports carrying a JSDoc tag in `unused_exports.keep_export_tags` (`@public`, `@internal`, `@alpha`, `@beta` by default), exports matching `unused_exports.ignore`, and same-file-used exports when `unused_exports.ignore_exports_used_in_file` is `true` are kept.
An exported type is also kept when the signature or public shape of a used or kept export in the same file names it: parameters, return types, component props, public and protected class members, type arguments, `extends` and `implements` clauses, and alias bodies.
When an export has no type annotation, only the types in the type of its initializer count: an assertion, a type argument, the return type of a called local function, the source of a value read from an imported library, or the whole signature of a function that the initializer holds or passes to a wrapper, as in `memo(Card)`.
The rule follows chains, so a type that only another kept type names is kept too.
A type that only an unused export, a private class member, the implementation signature of an overload, or a function body names is still a Finding, and exported values must still have an importer of their own.
A read from a built-in or local object, such as `cache.size`, does not keep the types of that object.
When a type and a value share one exported name, a signature keeps only the type, so an unused value is still a Finding.
Use `codeint trace path/to/file.ts:exportName` or `codeint trace path/to/file.ts --export exportName` to inspect why a specific export is used, kept, or unused.
For a type that a signature keeps, the trace names the export: `named in the signature of export "openSetup"`.
The same language-neutral `FileExports` model can be implemented by other Language plugins with import resolution (Dart, Python, Go, PHP, C#, and Rust) in follow-up work.

```json codeint.json
{
  "unused_exports": {
    "keep_export_tags": ["@public", "@internal", "@alpha", "@beta"],
    "ignore": ["src/generated.ts:*"],
    "ignore_exports_used_in_file": false,
    "public_packages": ["packages/sdk"]
  },
  "budgets": {
    "production": {
      "unused_exports": 0
    }
  },
  "new_file_budgets": {
    "production": {
      "unused_exports": 0
    }
  },
  "regression_limits": {
    "unused_exports": {
      "ratio_rise": 0.01,
      "new_findings": "any_new_finding"
    },
    "production": {
      "unused_exports": {
        "ratio_rise": 0,
        "new_findings": "any_new_finding"
      }
    }
  }
}
```

```sh exit=0
codeint check
```

### Unused members

**Unused members** (`unused_members`, a reserved built-in Production-only Metric key) reports each TypeScript enum member (`enum_member`) and class member (`class_method`, `class_property`, `class_getter`, or `class_setter`) in a reachable Production file that no reachable Production code reads.
Decorated class members (when `unused_members.ignore_decorators` is `true`, the default), standard JavaScript and Web Component protocol methods, lifecycle hooks for active Framework profiles (React/Next.js, Angular, Vue/Nuxt, and NestJS), members carrying a JSDoc tag in `unused_members.keep_tags`, members matching `unused_members.ignore`, and members listed in `unused_members.used_class_members` (plain names or `{ "extends": "...", "implements": "...", "members": [...] }` entries) are kept.
Enums that escape as runtime values (for example `Object.values(MyEnum)`) and public API enums or classes exported from entry points or `unused_exports.public_packages` keep their non-private members.

```json codeint.json
{
  "unused_members": {
    "ignore_decorators": true,
    "keep_tags": ["@public", "@internal", "@alpha", "@beta"],
    "ignore": ["src/legacy.ts:LegacyEnum.*"],
    "used_class_members": [
      "serialize",
      { "extends": "BaseHandler", "members": ["handle"] },
      { "implements": "Serializable", "members": ["toWire"] }
    ]
  },
  "budgets": {
    "production": {
      "unused_members": 0
    }
  },
  "new_file_budgets": {
    "production": {
      "unused_members": 0
    }
  },
  "regression_limits": {
    "unused_members": {
      "ratio_rise": 0.01,
      "new_findings": "any_new_finding"
    },
    "production": {
      "unused_members": {
        "ratio_rise": 0,
        "new_findings": "any_new_finding"
      }
    }
  }
}
```

```sh exit=0
codeint check
```

### Export hygiene

**Export hygiene** (`export_hygiene`, a reserved built-in Production-only Metric key) reports export API hygiene problems for the `typescript-javascript` Language plugin.
Each Finding kind has its own on/off switch under `export_hygiene`:

- `duplicate_exports` (`true` by default): reports the same non-default export name defined in more than one Production module within the same package.
  An active Framework profile exempts each export name that its framework reads by that name from that kind of file, because renaming the export breaks the route:
  - `nextjs`: `metadata`, `generateMetadata`, `viewport`, and `generateViewport` in `page`, `layout`, `default`, `not-found`, `global-not-found`, `forbidden`, and `unauthorized` files; route segment options such as `dynamic` and `revalidate`, and `generateStaticParams`, in `page`, `layout`, `default`, and `route` files; HTTP methods in `route` files; `proxy`, `middleware`, and `config` in the `proxy` and `middleware` files; `config` and the data functions such as `getServerSideProps` in `pages/` files; and the named exports of metadata image, `sitemap`, `instrumentation`, and `mdx-components` files.
    Next.js ignores `src/app` and `src/pages` when `app` or `pages` exists in the package root, and it ignores folders under `app` whose name starts with `_`, so names in those files are still Findings.
  - `sveltekit`: `load`, `actions`, `entries`, and page options in `+page` and `+layout` modules; HTTP methods, `fallback`, and page options in `+server` files; the props and `snapshot` in `+page.svelte` and `+layout.svelte`; and the hooks in `src/hooks` files.
  - `astro`: `prerender`, `partial`, and `getStaticPaths` in `src/pages/` files; HTTP methods and `ALL` in endpoint files; and the named exports of the middleware, actions, and content configuration files.
  The same name in any other file is still a Finding, and it lists the exempt files among its other definitions.
- `duplicate_export_aliases` (`true` by default): reports a module exporting the same local binding or re-exported source symbol under more than one name.
- `private_type_leaks` (`false` by default): reports an exported signature that names a type declared in the same module without exporting it.
- `test_only_exports` (`false` by default): reports a Production export that no reachable Production file imports, while at least one Test Source set file imports it directly or through a barrel.

```json codeint.json
{
  "export_hygiene": {
    "duplicate_exports": true,
    "duplicate_export_aliases": true,
    "private_type_leaks": true,
    "test_only_exports": true
  },
  "budgets": {
    "production": {
      "export_hygiene": 0
    }
  },
  "new_file_budgets": {
    "production": {
      "export_hygiene": 0
    }
  },
  "regression_limits": {
    "export_hygiene": {
      "ratio_rise": 0.01,
      "new_findings": "any_new_finding"
    },
    "production": {
      "export_hygiene": {
        "ratio_rise": 0,
        "new_findings": "any_new_finding"
      }
    }
  }
}
```

```sh exit=0
codeint check
```

### Test gap

**Test gap** (`test_gap`, a reserved built-in Metric key) is the share of total Production Function mass that tests do not execute.
codeint never runs tests and never guesses where a Coverage report is.
Name one or more Coverage reports in `coverage_reports` (paths relative to the repository root) or with the repeatable `--coverage-report <PATH>` option on `codeint check`.
When `--coverage-report` is present on the command line, `coverage_reports` from the configuration file is not used for that run.
See [docs/guide/test-gap.md](./guide/test-gap.md) for copy-paste setup commands for each supported test tool.

Test gap computes from the Code model alone after codeint fills per-function coverage facts from the named reports (Metric version `2`, [ADR 0039](./adr/0039-metric-v2-test-gap.md)):

- Each listed line in a covered file is attributed only to the innermost enclosing function span across all languages, excluding lines inside strictly nested child functions or closures from enclosing parent functions.
  Functions sharing identical start and end lines both retain those lines because line-based Coverage reports carry no column information.
- For each Production function, `untested_share` is its owned listed lines with hit count `0` divided by all its owned listed lines.
  Lines that no report lists count on neither side.
- Test gap is the sum over Production functions of `Function mass * untested_share`, divided by the total Function mass of those functions.
- A function whose file appears in no named report, in a language that at least one named report covers, counts as fully untested (`untested_share = 1`).
- A function whose file appears in a report, but that owns no listed line after excluding strictly nested child spans, is left out of Test gap on both sides.
- When several Coverage reports (or several Cobertura `<class>` entries for one file) list the same line, the line counts as executed when any of them has a hit count above `0`.
- Test gap covers the Production Source set only (repository total, each covered language, and each Workspace package) and never appears for Test, Generated, or Vendored files.
- Test gap has no Reference range, and no Language plugin publishes one.
- With no Coverage report named, or for a language covered by no named report, Test gap is absent (never `0` or `1`) and the report states why in one line.

codeint detects the format of each named file from its content, so the file name does not matter, and one run may mix LCOV and Cobertura XML reports:

- **LCOV**: reads `SF`, `DA`, and `end_of_record`; ignores `TN`, `FN`, `FNDA`, `FNF`, `FNH`, `BRDA`, `BRF`, `BRH`, `LF`, and `LH`; stops with exit code 2 on any other record, naming the file and line.
- **Cobertura XML**: reads XML documents whose root element is `<coverage>`, reading `<source>` roots, `<class filename="...">`, and `<line number="..." hits="...">`, while ignoring branch facts, rates, and `<methods>` (covering PHPUnit, Pest, `coverage.py`, .NET Coverlet via `dotnet test --collect:"XPlat Code Coverage"`, and Pester via `$config.CodeCoverage.OutputFormat = 'Cobertura'`).
- Any file that does not exist, cannot be read, contains invalid UTF-8, has broken XML, or is neither LCOV nor Cobertura XML stops the run with exit code 2 and names the file (listing both LCOV and Cobertura XML when the format is not recognized).

Coverage reports are untrusted input and enforce these bounds:

- Maximum report size: `64` MiB (`67,108,864` bytes).
- Maximum Cobertura XML element nesting depth: `64`.
- Cobertura XML rejects `DOCTYPE` declarations, `ENTITY` declarations, custom or external entities (only predefined XML entities and character references are allowed), and processing instructions other than the XML declaration, so a report can never read other files or make network requests.
- Report paths and Cobertura `<source>` roots never resolve to files outside the repository.

Path matching and stale-report checks apply identically to LCOV and Cobertura XML:

- For Cobertura XML, each `<source>` root is tried as a prefix of each `filename` before matching.
- codeint matches each report path to a repository file by the longest matching ending, handling absolute paths, repository-relative paths, and package-relative paths.
- Every report path that matches no repository file, or matches several files equally well, is named in one unmatched-path note in the report; with no unmatched path, the note is omitted.
- A report line beyond the end of its matched file stops the run with exit code 2, naming the report, the file, and the line; a line equal to the file's line count is accepted.

```json codeint.json
{
  "coverage_reports": ["coverage/lcov.info", "api/coverage.xml"],
  "budgets": {
    "production": {
      "test_gap": 0.25
    }
  }
}
```

Pass reports on the command line to override `coverage_reports` for a single run:

```text illustration
codeint check --coverage-report coverage/lcov.info --coverage-report api/coverage.xml
```

### Mutation gap

**Mutation gap** (`mutation_gap`, a reserved built-in Metric key) is the share of valid mutants in Production functions that survive testing.
Name one or more Mutation reports in the open `mutation-testing-report-schema` JSON format (written by Stryker and compatible tools) in `mutation_reports` (paths relative to the repository root) or with the repeatable `--mutation-report <PATH>` option on `codeint check`, `codeint ratchet update`, and `codeint baseline update`.
When `--mutation-report` is present on the command line, `mutation_reports` from the configuration file is not used for that run.
codeint never runs tests, never mutates code, and never guesses report paths.

- `Killed` and `Timeout` mutants count as killed; `Survived` and `NoCoverage` mutants count as surviving; `CompileError`, `RuntimeError`, `Ignored`, and `Pending` mutants are excluded from the denominator.
- Each mutant is attributed to the innermost Production function containing its `location.start.line`.
- Mutation gap covers the Production Source set only (repository total, each covered language, and each Workspace package) and never appears for Test, Generated, or Vendored files.
- With no Mutation report named, or for a language covered by no named report, Mutation gap is absent (never `0` or `1`) and the report states why in one line.
- Enforce a Mutation gap Budget with `budgets.production.mutation_gap` in `codeint check` or `new_file_budgets.production.mutation_gap` in `codeint diff`.

### CRAP

**CRAP** (`crap`, a reserved built-in Metric key) measures Change Risk Anti-Patterns for the Production Source set whenever a Coverage report applies.
Each measured Production function receives `CRAP(f) = cc(f)^2 * (1 - cov(f))^3 + cc(f)`, where `cc(f)` is cyclomatic complexity and `cov(f)` is the line coverage ratio in `[0, 1]`.
The CRAP ratio is the share of total Production Function mass held by functions whose CRAP score exceeds the CRAP limit (`crap.max_crap`, `30.0` by default, or the matching `threshold_overrides[].max_crap`).
Each Finding lists `id`, `path`, `line`, `end_line`, `name`, `cyclomatic_complexity`, `coverage`, `crap`, and `function_mass`, sorted highest CRAP score first.
When no Coverage report applies, CRAP is absent and the report includes `crap_note` explaining why.
Set `budgets.production.crap` for `codeint check` or `new_file_budgets.production.crap` for newly added Production files in `codeint diff`; `regression_limits.crap` is not supported because historical base commits have no Coverage report.

```json codeint.json
{
  "coverage_reports": ["coverage/lcov.info"],
  "crap": {
    "max_crap": 30.0
  },
  "threshold_overrides": [
    {
      "path": "src/parsers/**",
      "max_crap": 50.0,
      "reason": "parser state machine"
    }
  ],
  "budgets": {
    "production": {
      "crap": 0.2
    }
  },
  "new_file_budgets": {
    "production": {
      "crap": 0.1
    }
  }
}
```

### SQL

The built-in `sql` Language plugin measures `.sql` files in two layers with `sqlparser` ([ADR 0018](./adr/0018-sql-through-sqlparser-in-two-layers.md)): a tokenizer layer for source lines, functions, decision points, Cognitive complexity, and Duplication, and a per-statement parser layer for Flagged line rules, Hazard line rules, and SQL schemas.
See [docs/guide/sql.md](./guide/sql.md) for a walkthrough and monorepo examples.

- **Statements and names**: each top-level statement is one function spanning its first and last line.
  A `CREATE` statement for a `TABLE`, `VIEW`, `INDEX`, `FUNCTION`, `PROCEDURE`, `TRIGGER`, `TYPE`, or `MACRO` takes the object's name, keeping schema prefixes; other statements have no name.
  Under `mssql`, `CREATE OR ALTER` definitions, `PROC`, and `ALTER` routines (`PROC`, `PROCEDURE`, `FUNCTION`, `TRIGGER`) take names too.
  If a T-SQL procedure, function, or trigger header fails to parse, codeint checks the body separately.
  Schema analysis accepts guarded tables with SSMS index options and `ON [PRIMARY]`.
- **Decision points and Cognitive complexity**: each `CASE` `WHEN`, `JOIN`, `STRAIGHT_JOIN`, subquery, and set operation (`UNION`, `INTERSECT`, `EXCEPT`) adds `1`.
  Each conditional `AND` and `OR` adds `1`.
  An `INSERT` that joins literal rows with `UNION ALL` scores like `VALUES`.
  Those literal rows may give each value a column alias, with or without `AS`.
  A chain that reads a table or filters rows keeps its set operation decisions.
  `BETWEEN ... AND`, `AND CHAIN`, `CREATE OR REPLACE`, wildcard `EXCEPT`, `mssql` `CREATE OR ALTER`, and `GROUP BY` add `0`.
  Window functions also add `0`.
  Inside stored routines and `mssql` blocks, `IF`, `ELSIF`/`ELSEIF`, loops (`WHILE`, `FOR`, `REPEAT`, `LOOP`), and handlers add `1`.
  Handlers (`EXCEPTION`, `HANDLER`, `CATCH`), routine blocks, and `mssql` `ELSE` blocks deepen Cognitive complexity block nesting.
  Cognitive complexity uses subquery depth plus routine block depth.
- **Dialects (`dialects.sql`)**: map folder or file globs to `postgresql`, `mysql` (covers MariaDB), `sqlite`, `duckdb`, or `mssql` (T-SQL).
  Files covered by no entry use generic SQL; ClickHouse, Oracle, BigQuery, and Snowflake stay generic SQL.
  An unknown Dialect name, an empty `include` list, or one file matched by entries with different Dialects stops the run with exit code 2.
  PostgreSQL `psql` backslash commands and DuckDB CLI dot-commands count as source lines and are not parsed as statements.
  Under `mssql`, `sqlcmd` colon directives (lines starting with `:` plus a letter or `!!`) follow the same rule.
  Under `mssql`, standalone `GO` and `GO <count>` lines separate batches, with or without `--` and `/* */` comments on the line.
  Top-level `mssql` statements split even without trailing semicolons.
- **Templated SQL**: codeint skips `.sql` files with `{{`, `{%`, `%}`, `<%`, or `%>` outside strings and comments.
  Under `mssql`, that scan respects nested block comments and `[bracket]` identifiers.
  Skipped template files report `cannot parse: templated SQL`.
  A single statement that the parser rejects still counts in every token-layer Metric, receives no Flagged line or Hazard line rules, and is listed under `file_diagnostics` with `path`, `line`, `kind` (`rejected-statement`), and `message`.
- **SQL Schema (`scope_summaries`)**: built automatically in repository-relative path order from `CREATE TABLE` (excluding `CREATE TEMP` / `CREATE TEMPORARY TABLE`), `CREATE INDEX`, `ALTER TABLE`, `DROP TABLE`, and `DROP INDEX` across Production, Test, and Generated SQL (never Vendored, and skipping rollback down-migration files named `down.sql` or ending in `.down.sql`), scoped per Workspace package and Dialect (plus root per Dialect; generic SQL is its own Dialect).
  Quoted PostgreSQL identifiers preserve case.
  Unquoted PostgreSQL identifiers and all identifiers (including `[...]` brackets) in other Dialects fold to ASCII lowercase.
  DDL inside a stored routine body (`CREATE`, `ALTER`, or `CREATE OR ALTER` `PROCEDURE`, `FUNCTION`, or `TRIGGER`) never changes the Schema; the body still gets its Hazard line rules.
  Under `mssql`, `dbo` is the default schema so `[dbo].[Orders]`, `dbo.Orders`, and `Orders` resolve to `dbo.orders`.
  Non-`dbo` schemas stay separate, and unqualified lookups prefer `dbo` before a unique non-`dbo` match.
  Reports list each scope's table count under `scope_summaries`.
  The 5 schema-backed Hazard line rules stay silent when a table is unknown or an unqualified column is ambiguous.
- **Flagged line rules (Verbosity)**:
  - `or-chain-collapses-to-in`: three or more `OR` equality comparisons of the same column against constant literals.
  - `having-without-aggregate`: a `HAVING` condition that contains no aggregate function (excluding implicit aggregate groups without `GROUP BY`).
- **Reference ranges**: calibrated across a stratified panel of 77 current public SQL repositories ([ADR 0035](./adr/0035-stratified-100-repository-reference-panels.md), source `codeint stratified panel of 77 SQL repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651`): Erosion `0.0% to 91.8%`, Cognitive complexity `0.0% to 90.2%`, Duplication `0.0% to 95.5%`, and Verbosity `0.0% to 0.0%` (Import cycles is absent).

All 32 built-in SQL Hazard line rules (27 statement rules and 5 schema-backed rules):

| Rule | Kind | Matches |
| ---- | ---- | ------- |
| `select-star` | statement | `SELECT *` or `SELECT t.*` (outside direct `EXISTS` subqueries) |
| `leading-wildcard-like` | statement | `LIKE` or `ILIKE` string literal starting with `%` or `_` |
| `large-offset` | statement | `OFFSET` constant above `1,000` |
| `tables-without-join-condition` | statement | Non-lateral `CROSS JOIN`, a join without a constraint, or multiple non-lateral `FROM` tables with no linking condition |
| `distinct-with-order-by` | statement | `SELECT DISTINCT` paired with `ORDER BY` |
| `subquery-in-select-list` | statement | A subquery inside a `SELECT` projection expression |
| `function-on-filter-column` | statement | A function call (or `TRIM`/`SUBSTRING`/`EXTRACT`/`CEIL`/`FLOOR`/`POSITION`/`OVERLAY`) applied to a column in a filter (excluding aggregates in `HAVING`) |
| `not-in-subquery` | statement | `NOT IN` with a subquery |
| `union-without-all` | statement | `UNION` without `ALL` |
| `select-without-filter-or-limit` | statement | `SELECT` from a table with no `WHERE`/`PREWHERE` and no `LIMIT`/`FETCH`/`TOP` (outside `CREATE VIEW`) |
| `count-without-filter` | statement | `COUNT(*)` from a table with no `WHERE`/`PREWHERE` and no `FILTER` clause (outside `CREATE VIEW`) |
| `order-by-random` | statement | `ORDER BY` calling `RANDOM()`, `RAND()`, `NEWID()`, or `GEN_RANDOM_UUID()` |
| `distinct-over-join` | statement | `DISTINCT` over two or more joined tables (excluding `DISTINCT ON`) |
| `table-read-twice` | statement | The same non-CTE table read more than once in one statement |
| `subquery-refers-to-outer-table` | statement | A correlated subquery referencing a table or alias from an outer scope |
| `long-in-list` | statement | An `IN` list with more than `100` items |
| `deep-subquery-nesting` | statement | Subqueries nested three levels or more |
| `join-without-aliases` | statement | A join of two or more tables where at least one table lacks an alias |
| `column-position` | statement | An integer column position in `ORDER BY` or `GROUP BY` |
| `update-without-filter` | statement | `UPDATE` with no `WHERE` clause and no filtering `INNER JOIN` |
| `delete-without-filter` | statement | `DELETE` with no `WHERE` clause and no filtering `INNER JOIN` |
| `truncate` | statement | `TRUNCATE` statement |
| `drop` | statement | `DROP` statement for any object |
| `grant-or-revoke` | statement | `GRANT` or `REVOKE` statement |
| `always-true-condition` | statement | A tautological filter condition such as `OR 1 = 1`, `TRUE`, or `NOT FALSE` (excluding `LEFT [OUTER] JOIN ... ON TRUE` and `INSERT ... SELECT ... WHERE TRUE ON CONFLICT`) |
| `sql-built-at-run-time` | statement | Dynamic SQL execution such as `EXECUTE IMMEDIATE`, `EXEC`/`EXECUTE` with a string or variable expression (`EXEC(@sql)`, `EXECUTE '...'`), or `sp_executesql` |
| `plain-text-secret` | statement | A non-empty string literal in a password/secret clause (including `CREATE LOGIN ... WITH PASSWORD` behind an `IF NOT EXISTS` guard under `mssql`), or written to a column whose name contains `password`, `passwd`, `pwd`, `secret`, `token`, `api_key`, `apikey`, `private_key`, or `access_key` |
| `filter-on-unindexed-column` | schema | A filter condition on a known table's column not covered by its primary key, index prefix, or a leading indexed column in the same `AND` chain |
| `order-by-unindexed-column` | schema | An `ORDER BY` on a known table's column not covered by its primary key or composite index prefix (excluding aggregates and `CASE` in grouped queries) |
| `join-on-unindexed-column` | schema | A join condition (`ON` or `USING`) on a known table's column not covered by its primary key, index prefix, or a leading indexed column in the same `AND` chain |
| `unknown-column` | schema | A reference or assignment to a column not present on a known table in the built schema |
| `text-compared-to-number` | schema | A text-typed column in a known table compared to a bare numeric literal |

```json codeint.json
{
  "dialects": {
    "sql": [
      {
        "dialect": "postgresql",
        "include": ["db/postgres"]
      },
      {
        "dialect": "duckdb",
        "include": ["analytics"]
      },
      {
        "dialect": "mssql",
        "include": ["db/sqlserver"]
      }
    ]
  }
}
```

```sh exit=0
codeint check
```

### Shell

The built-in `shell` Language plugin measures `.sh`, `.bash`, and `.zsh` files with a hand-written lexer and no external parser dependency.
codeint dispatches files by extension, so extensionless scripts are not measured.
See [docs/guide/shell.md](./guide/shell.md) for a walkthrough.

- **Flavors**: a first-line shebang naming `sh`, `dash`, or `ash` selects POSIX `sh`, one naming `bash` selects Bash, and one naming `zsh` selects Zsh, directly or through `env`.
  Without a recognized shebang, `.bash` selects Bash, `.zsh` selects Zsh, and `.sh` selects POSIX `sh`.
- **Functions and names**: each `name() { ... }` and `function name { ... }` definition is one function with its own name.
  Commands outside named functions form one function named `<script>` when any exist.
- **Decision points and Cognitive complexity**: `if`, `elif`, `for`, `while`, `until`, `select`, each `case` branch except a lone `*)` wildcard, `&&`, and `||` each add `1`; Cognitive complexity adds nesting depth for nested control flow.
- **Source lines**: comments and blank lines are not source lines; single-quoted, double-quoted, and ANSI-C `$'...'` strings, nested `$(...)` substitutions, heredocs (`<<EOF`, `<<-EOF`, `<<'EOF'`), and line continuations are read as code.
  An unterminated quote, substitution, or heredoc makes the file unparsable.
- **No imports**: Import cycles, Import boundaries, Orphan files, and Dependency hygiene are absent for shell scripts.
- **Flagged line rules (Verbosity)**:
  - `useless-cat`: `cat file | command` with exactly one plain file operand.
  - `legacy-backticks`: command substitution written with backticks instead of `$(...)`.
  - `redundant-exit-status-check`: a `[ ... ]`, `[[ ... ]]`, or `test` comparison of `$?` with `0`.
  - `else-after-return`: an `else` after an `if` branch that always ends in `return` or `exit`.
- **Reference ranges**: Erosion `36.4% to 93.0%`, Cognitive complexity `21.8% to 82.8%`, Duplication `0.3% to 71.3%`, and Verbosity `0.0% to 3.1%` from a stratified panel of 100 current public Shell repositories ([ADR 0035](./adr/0035-stratified-100-repository-reference-panels.md)).

All 10 built-in Shell Hazard line rules:

| Rule | Matches |
| ---- | ------- |
| `missing-strict-mode` | A script with top-level commands but no `set -e` and `set -u` (POSIX `sh`), or no `set -e`, `set -u`, and `set -o pipefail` (Bash and Zsh), from `set`, Zsh `setopt`, or shebang flags |
| `unquoted-variable` | An unquoted `$VAR` or `${VAR}` expansion in a command name, argument, or redirection target |
| `eval-with-variable` | `eval` with an argument that expands a variable |
| `pipe-download-to-shell` | `curl` or `wget` piped into a shell interpreter, or a shell reading `<(curl ...)` or `<(wget ...)` |
| `unchecked-cd` | `cd` outside a condition and not followed by `&&` or `\|\|`, in a script without `set -e` |
| `unguarded-rm-rf` | Recursive forced `rm` on a path that starts with `$VAR/` or `${VAR}/` without a `${VAR:?}` guard |
| `hardcoded-secret` | A non-placeholder literal assigned to a name containing `password`, `passwd`, `secret`, `token`, `api_key`, `apikey`, `private_key`, `access_key`, or a similar word, or a literal with a known secret shape such as an AWS access key, a `ghp_` token, or a private key block |
| `read-without-r` | `read` without `-r` |
| `posix-sh-bashism` | Bash-only syntax in a POSIX `sh` script: `[[`, `declare`, `function`, `mapfile`, `readarray`, `select`, `shopt`, `source`, `typeset`, `((`, array assignment, `<<<`, `\|&`, `&>`, `&>>`, or process substitution |
| `insecure-tls-download` | `curl -k`, `curl --insecure`, or `wget --no-check-certificate` |

### Batch

The built-in `batch` Language plugin measures `.bat` and `.cmd` files (case-insensitive extension matching) with a hand-written zero-`unsafe` lexer and no external parser dependency.
See [docs/guide/batch.md](./guide/batch.md) for a walkthrough.

- **Functions and names**: each `:Label` declaration at parenthesis depth `0` targeted by `call :Label` (case-insensitive) in the same file is one function named `:Label` (excluding `:eof`).
  Top-level commands outside `:Label` subroutines form one function named `<script>` when any exist.
- **Decision points and Cognitive complexity**: `if`, `for`, `&&`, and `||` each add `1`; nested parenthesized `if`, `else`, `else if`, and `for` blocks add nesting depth to Cognitive complexity, and non-`:eof` `goto` jumps and recursive `call :Label` invocations each add `1`.
- **Source lines**: `REM` / `@REM` comments, `::` comments, and blank lines are not source lines; a leading UTF-8 BOM is stripped, and caret (`^`) continuations, double-quoted strings, parenthesized blocks, and `%var%`, `%%i`, `%~dp0`, and `!var!` expansions are read as code.
  Unclosed parenthesized blocks or parenthesized blocks nested deeper than 256 levels make the file unparsable.
- **No imports**: Import cycles, Import boundaries, Orphan files, and Dependency hygiene are absent for Batch scripts in v1.
- **Flagged line rules (Verbosity)**:
  - `else-after-return`: an `else` (not `else if`) after an `if (...)` branch that unconditionally ends in `exit` or `goto :eof`.
  - `redundant-echo-off`: a top-level unconditional `echo off` after echo is already off.
  - `unnecessary-goto-next-line`: an unconditional `goto` (other than `goto :eof`) jumping to a `:Label` on the immediately following code line.
- **Reference ranges**: omitted from reports because the exhaustive [ADR 0035](./adr/0035-stratified-100-repository-reference-panels.md) `200+`-star walk of all `232` `language:Batchfile` repositories yielded `29` qualifying repositories, below the `30`-repository publication minimum ([ADR 0058](./adr/0058-batch-corpus-and-reference-ranges.md)).

All 10 built-in Batch Hazard line rules:

| Rule | Matches |
| ---- | ------- |
| `missing-setlocal` | The first top-level `set` variable assignment outside `setlocal` / `endlocal` |
| `double-colon-in-block` | A `::` comment inside a parenthesized `(...)` block |
| `bare-exit-without-b` | `exit` without `/b` |
| `if-errorlevel-zero` | `if errorlevel 0` (including `if not errorlevel 0`) |
| `percent-var-in-block` | Reading `%VAR%` inside a parenthesized `(...)` block after `set VAR=...` modified that variable in the same or an enclosing block without delayed expansion (`!VAR!`) |
| `unguarded-destructive-delete` | `rmdir`/`rd /s /q` or `del`/`erase /s /q` (or `/f`) targeting an unquoted or unguarded variable path (excluding `%~dp0`-anchored paths) |
| `unchecked-cd` | `cd` or `chdir` with a target directory not followed by `&&`, `\|\|`, or an immediate `if` check on `errorlevel`, `%ERRORLEVEL%`, or `!ERRORLEVEL!` |
| `hardcoded-secret` | A non-placeholder literal assigned with `set` to a sensitive variable name or a word containing a known secret token prefix |
| `insecure-tls-download` | `curl -k`, `curl --insecure`, `wget --no-check-certificate`, or `powershell`/`pwsh` certificate-bypass flags |
| `pipe-download-to-shell` | `curl`/`wget` piped into `cmd`/`powershell`/`pwsh`, `powershell`/`pwsh` download-and-execute, or `certutil -urlcache` chained into execution |

### PowerShell

The built-in `powershell` Language plugin measures `.ps1` and `.psm1` files (case-insensitive extension matching) with a hand-written zero-`unsafe` lexer and no external parser dependency.
See [docs/guide/powershell.md](./guide/powershell.md) for a walkthrough, including Pester Cobertura XML Test gap setup.

- **Functions and names**: each `function`, `filter`, `workflow`, and `configuration` declaration is one function with its own name; class methods and constructors are named `ClassName.MethodName`.
  Top-level executable statements outside named callables and classes form one function named `<script>` when any exist.
- **Decision points and Cognitive complexity**: `if`, `elseif`, non-default `switch` clauses, `for`, `foreach` loops, `while`, `do..while`/`do..until`, `catch`, `trap`, `-and`, `-or`, `-xor`, `&&`, `||`, `??`, `??=`, and ternary `? :` each add `1`.
  Nested control-flow blocks and inline scriptblocks add nesting depth to Cognitive complexity, `elseif`/`else` stay flat, logical operator runs add `1` per operator switch, and labeled `break`/`continue` and direct case-insensitive recursion each add `1`.
- **Source lines**: `#` line comments, `#Requires` directives, `<# ... #>` block comments, and blank lines are not source lines; a leading UTF-8 BOM is stripped, and backtick escapes, line continuations, single/double/here-strings, `$(...)` subexpressions, and Unicode smart quotes and dashes are read as code.
  Inside `$(...)` in a double-quoted string, a backtick or a second double quote before a double quote is removed first, and then the code is read, as PowerShell does; smart double quotes count as double quotes.
  PowerShell ends `$(...)` in a string by counting parentheses, even inside quotes and comments, so `"$(')')"` is unparsable in both PowerShell and codeint.
  A bare `]` in a command name needs no matching `[`.
  Generic type arguments can span lines, including nested types such as `List[int]`.
  Unterminated strings, here-strings, block comments, braced variables, subexpressions, unmatched delimiters, or nesting deeper than 256 levels make the file unparsable.
  A double quote that stays escaped through more than 16 nested `$(...)` strings also makes the file unparsable.
- **Manifests, imports, and entry points**: `.psd1` module manifests are read for Workspace packages, `RequiredModules` Dependency hygiene, and `RootModule`/`NestedModules`/`ScriptsToProcess` entry points without lowering `.psd1` files as executable code.
  Runtime imports track `Import-Module`/`ipmo`, `using module`, `#Requires -Modules`/`#Requires -Module`, relative dot-sourcing, relative `&` script invocations, and `Get-ChildItem ... *.ps1` loaders paired with dynamic dot-sourcing; standard PowerShell modules classify as built-in.
- **Source sets and Tooling files**: `test/`, `tests/`, `spec/`, `specs/`, `*.Tests.ps1`, `*.Test.ps1`, and `*.Spec.ps1` (and `.psm1` equivalents) classify as Test; `*.designer.ps1` and generated header comments classify as Generated; `build.ps1`, `psakefile.ps1`, `install.ps1`, and `*.build.ps1` are Tooling files.
- **Flagged line rules (Verbosity)**:
  - `else-after-return`: an `else` block after an `if`/`elseif` chain whose branches exit unconditionally via `return`, `throw`, or `exit`.
  - `if-else-returns-boolean`: an `if`/`else` (or `if` followed by `return`) that only returns opposite `$true` and `$false` literals.
  - `ternary-yields-boolean`: a ternary expression yielding opposite `$true` and `$false` literals.
  - `redundant-boolean-comparison`: an explicit `-eq` or `-ne` comparison against `$true` or `$false`.
  - `useless-get-content`: `Get-Content` (or `gc`, `cat`, `type`) of a single plain file piped directly to `Select-String` (`sls`).
  - `catch-only-rethrows`: a terminal `catch` block whose sole action is `throw`, `throw $_`, or `throw $PSItem`.
- **Reference ranges**: calibrated from a stratified panel of 100 public PowerShell repositories (`eval/panels.json`, 10th to 90th percentile, [ADR 0061](./adr/0061-powershell-reference-ranges.md)): Erosion `54.0% to 96.2%`, Cognitive complexity `50.7% to 92.8%`, Duplication `2.1% to 62.5%`, Verbosity `0.0% to 1.9%`, and Import cycles `0.0% to 0.0%`.

All 11 built-in PowerShell Hazard line rules:

| Rule | Matches |
| ---- | ------- |
| `invoke-expression` | Dynamic `Invoke-Expression` or `iex` with a variable, interpolated string, subexpression, or pipeline input |
| `download-to-invoke-expression` | Remote download (`Invoke-RestMethod`, `Invoke-WebRequest`, `irm`, `iwr`, `curl`, `wget`, `DownloadString`, etc.) piped or passed directly into `Invoke-Expression` or `iex` |
| `execution-policy-bypass` | `Set-ExecutionPolicy` or `powershell`/`pwsh`/`Start-Process` disabling script execution policy with `Bypass` or `Unrestricted` |
| `null-comparison-on-right` | Equality or inequality comparison (`-eq`, `-ne`, `-ieq`, `-ine`, `-ceq`, `-cne`) with `$null` on the right-hand side instead of `$null -eq $var` |
| `suppressed-error-action` | `-ErrorAction SilentlyContinue`/`Ignore`/`0` without `-ErrorVariable`, or assigning `$ErrorActionPreference` to `SilentlyContinue`, `Ignore`, or `0` |
| `empty-catch-block` | A `catch` block with no statements that silently swallows exceptions |
| `insecure-tls` | `-SkipCertificateCheck`, permissive `ServerCertificateValidationCallback` returning `$true`, `CheckCertificateRevocationList = $false`, weak `SecurityProtocol` (`Ssl3`, `Tls`, `Tls11`), or `curl -k` / `curl --insecure` / `wget --no-check-certificate` |
| `plaintext-credential` | `ConvertTo-SecureString -AsPlainText`, or `NetworkCredential`/`PSCredential` constructed with a string literal password |
| `hardcoded-secret` | A non-placeholder secret literal assigned to a sensitive variable or hashtable key, or a literal matching a known secret token prefix |
| `array-addition-in-loop` | `+=` on an array-initialized variable or explicit array/object literal inside a loop or `ForEach-Object` block |
| `unguarded-remove-item` | Recursive forced `Remove-Item` (or `ri`, `rm`, `del`, `rd`, `erase`, `rmdir`) on a variable path without a prior null or empty guard |

### Hazards

**Hazards** (`hazards`, a reserved built-in Metric key) is the share of source lines that are Hazard lines (`hazard_lines / source_lines`), sitting next to Software entropy ([ADR 0016](./adr/0016-hazards-next-to-software-entropy.md)).
See [docs/guide/hazards.md](./guide/hazards.md) for the full guide.

- **Absent when no rules exist**: for languages whose Language plugin defines no Hazard line rules (`rust`, `php`, `dart`, `python`, `go`, `csharp`, and `css`), Hazards is absent (never `0`).
  Repository totals count only files of languages with Hazard line rules on both numerator and denominator.
- **Built-in TypeScript and JavaScript rules**: `typescript-javascript` defines 6 AST-only security Hazard line rules (plus `.vue` `v-html` and `.svelte` `{@html}` template checks): `ssrf-request-url`, `raw-sql-interpolation`, `path-traversal-sink`, `open-redirect`, `dangerous-html`, and `sensitive-data-in-log`.
- **Equal weight and AST-only**: every Hazard line carries equal weight with no severity levels, and every rule matches parsed statements rather than raw text.
  A line matching several rules counts as one Hazard line and produces one Finding per rule.
- **Strict non-leakage**: a Hazard line Finding holds only `id`, `path`, `line`, `rule`, and optional `owners`; no report format, log line, or error message prints the matched source text.
- **Disabling rules (`hazards.disabled_rules`)**: list rule names to turn off across the repository.
  A turned-off rule adds no Hazard line and no Finding on either side of `codeint diff`; an unknown rule name stops the run with exit code 2 and names it.
- **Budgets and Regression limits**: `budgets.{source_set}.hazards` accepts a number from `0` to `1` and passes when Hazards is absent.
  `regression_limits.hazards` and `regression_limits.{source_set}.hazards` accept `ratio_rise` (default `0.01`) and `new_findings` (default `any_new_finding`, plus numerator rise where the numerator is `hazard_lines`).
- **No Reference range**: Hazards has no published Reference range.

```json codeint.json
{
  "hazards": {
    "disabled_rules": ["select-star"]
  },
  "budgets": {
    "production": {
      "hazards": 0.05
    }
  },
  "regression_limits": {
    "hazards": {
      "ratio_rise": 0.01,
      "new_findings": "any_new_finding"
    },
    "production": {
      "hazards": {
        "ratio_rise": 0,
        "new_findings": "any_new_finding"
      }
    }
  }
}
```

```sh exit=0
codeint check
```

### Framework profiles

A **Framework profile** is a package-level rule set inside a Language plugin that adds framework detection, convention entry points, framework-generated Source set paths, fallback import hints, and optional Reference ranges while keeping per-file lowering framework-blind ([ADR 0025](./adr/0025-framework-profiles.md)).
`typescript-javascript` ships built-in Framework profiles for `react`, `vue2`, `vue3`, `svelte`, `nextjs`, `nuxt`, `sveltekit`, `angular`, `nestjs`, and `astro`, `php` ships `laravel`, `symfony`, `cakephp`, and `codeigniter`, `python` ships `django`, `fastapi`, and `flask`, `dart` ships `flutter`, `csharp` ships `aspnet-core` and `ef-core`, and external WebAssembly Language plugins may expose their own Framework profiles through `codeint:plugin@0.6.0`.
Active Framework profile names appear under `framework_profiles` per language and per Workspace package in TOON, JSON, Markdown, and text reports (omitted when none are active).

- **Automatic detection (default)**: each Workspace package resolves Framework profiles strictly from its own local manifest and files; a monorepo root manifest never activates a profile on a child package without a local signal, and `peerDependencies`-only UI libraries do not activate app-only conventions (`svelte`, `sveltekit`, `nuxt`, and `astro` allow `devDependencies`).
  For C# projects, MSBuild `Directory.Build.props` files in ancestor folders inherit into child `.csproj` packages.
- **Global override (`framework_profiles`)**: set `false` to disable all profiles, `true` to use automatic detection, a list of profile names (or `{"only": [...]}`) to activate only those profiles, or `{"exclude": [...]}` to exclude named profiles.
- **Per-package override (`packages.<path>.framework_profiles`)**: override `framework_profiles` for one Workspace package keyed by its repository-relative root (or `"."` for the repository root).
- **Fail-fast validation**: every configured profile name is validated against the union of `known_framework_profiles()` across all loaded Language plugins; an unknown name stops the run with exit code 2.
- **Disabling import hints**: disabling a profile also disables its fallback import hints during import resolution.

```json codeint.json
{
  "framework_profiles": { "exclude": ["svelte"] },
  "packages": {
    ".": { "framework_profiles": false }
  }
}
```

```sh exit=0
codeint check
```

### Ratchet

A **Ratchet** file (`.codeint/ratchet.json` by default, or `ratchet.path` in configuration) stores each measured Metric's ceiling ratio (rounded to 4 decimal places) alongside its positive integer Metric version across per-Source-set Metrics, Dependency hygiene, Production Test gap when `coverage_reports` are configured, and loaded external Metric plugins ([ADR 0026](./adr/0026-regression-and-ratchet.md)).
When the Ratchet file exists, whole-repository `codeint check` and `codeint diff` enforce it automatically, failing with exit code 1 (`over_ratchet`) if any measured Metric rises above its recorded ceiling and failing with exit code 2 on any Metric version mismatch while naming `codeint ratchet update`.
Single-package runs (`--package`) skip Ratchet enforcement and emit a `ratchet_note` explaining why.
Paths escaping the repository (absolute paths, `..` traversal, or escaping symlinks) stop the run with exit code 2.

```json codeint.json
{
  "ratchet": {
    "path": ".codeint/ratchet.json"
  }
}
```

```sh exit=0
codeint ratchet update
```

## Invalid manifests

When a Language plugin reports that one manifest is invalid, such as an empty `go.mod` or a `pyproject.toml` that is not valid TOML, `codeint check`, `codeint diff`, `codeint trend`, the MCP `check` and `diff` tools, and the other measuring commands skip that manifest and measure the rest.
codeint asks the plugin again for the Workspace packages without the invalid manifest, and repeats this for each further invalid manifest.
Files under a skipped manifest count toward the surrounding Workspace package, as if the manifest did not exist.
A skipped manifest is also left out of dependency, import, and entry-point resolution.

Each skipped manifest adds one entry to `manifest_warnings` in JSON and TOON reports of `codeint check`, and one line in Markdown reports.
`codeint diff` keeps the two sides apart: `manifest_warnings.base` lists the manifests skipped in the base commit, and `manifest_warnings.head` lists those skipped in the head, so a manifest that you fixed in the head still shows as a base warning.
The Markdown report of `codeint diff` prefixes each line with `Base commit:` or `Head commit:`.
`codeint trend` lists the warnings of each commit that skipped a manifest under `manifest_warnings`, as entries with the `commit` and its `warnings`, and prefixes each Markdown line with `Commit {id}:`.
codeint writes each warning on one line and escapes control characters in it, such as ESC, as `\u{1b}`.
Markdown output shortens a warning of more than 500 characters to its first 300 and its last 200 characters, because a parser can repeat a long line of the manifest in its message; text, JSON, and TOON output hold the full text:

```text illustration
Skipped the invalid go manifest internal/warpc/genwebp/go.mod: missing module directive. Files under it count toward the surrounding Workspace package.
```

A warning never changes the exit code by itself.
`codeint check --package {folder}` names the skipped manifest and the plugin's reason when `{folder}` holds a skipped manifest, because the manifest never made that folder a Workspace package.
`codeint doctor` reports the `workspace` check as `warn` and lists each skipped manifest.
A plugin trap, an error that names a path codeint did not pass, and an error that is not about a manifest still stop the run with exit code 2.

## Result cache

codeint caches the measurement of each commit it reads from Git objects, so a second `codeint diff` against the same base reads it back instead of measuring the commit again.
That covers the merge-base, the head ref of `--head`, and each commit of `codeint trend`.
An entry keys on one commit and the settings that shape its measurement.
Those settings are the codeint version, Plugin interface version, all Metric versions, all Language plugin versions, and the configuration file.
See [ADR 0046](./adr/0046-metric-versions-after-composer-and-package-resolution-fixes.md) for the Metric versions changed by the Composer and package resolution fixes.
Any Metric version bump measures again, and so does a change to the configuration file.
A change to only `$schema`, `format`, `diff_checks.accepted_test_removals`, or the `reason` of an entry in `duplication.accepted_clones` does not measure again, because codeint leaves these out of the cache key.
Changing local working-tree Coverage reports never invalidates cached historical commits.
The working tree is never cached, because it has no commit.

The cache lives in the `codeint` folder of your user cache folder:

| Platform | Folder |
| -------- | ------ |
| Linux and macOS | `$XDG_CACHE_HOME/codeint`, or `~/.cache/codeint` when `XDG_CACHE_HOME` is unset, empty, or relative |
| Windows | `%LOCALAPPDATA%\codeint` |

Set `CODEINT_CACHE_DIR` to use another folder; a relative path starts at the current folder:

```sh exit=0
CODEINT_CACHE_DIR=.cache/codeint codeint trend
```

Without any of these variables, codeint runs without a cache.

You can delete the cache files to force codeint to measure again.
In a shared folder, codeint only prunes files with its reserved result cache names, beginning with `codeint-result-` or `.codeint-result-writing-`.
codeint can still read older results with unprefixed names but never prunes those files because other tools can use the same names.
codeint prunes entries untouched for more than 30 days.
When more than 5,000 entries accumulate, it evicts the oldest-touched entries.
codeint ignores an entry it cannot read or parse and writes it again.
When it cannot write an entry, it prints a warning to standard error and the run still succeeds:

```text illustration
codeint: cannot write the cache entry /home/me/.cache/codeint: File exists (os error 17); the next run measures commit b4e728dff30ac8b8e4967849530b9322716748c4 again
```

### Compiled plugin cache

codeint also keeps each external WebAssembly Plugin it compiles in the `plugins-compiled` subfolder of the result cache folder.
The next `codeint check`, `codeint diff`, `codeint trend`, or `codeint plugin test` that loads the same Plugin reads it from there instead of compiling it again.
An entry keys on the Plugin's bytes, the compiler settings, and the version of wasmtime, the WebAssembly runtime inside codeint, so a rebuilt Plugin or a new codeint release compiles again.
codeint still checks each Plugin's SHA-256 digest against `codeint.json` before it compiles the Plugin or reads the cache.
An entry that cannot be read or loaded costs only a fresh compile, and concurrent runs share the folder safely.
`codeint doctor` never writes to it.
wasmtime, not codeint, removes old entries from this folder, and it never warns when it cannot write one.

The cache holds native machine code that codeint runs outside the WebAssembly sandbox.
Anyone who can write to the folder can make codeint run code as you, so keep it as private as your home folder.
Set `CODEINT_NO_PLUGIN_COMPILE_CACHE` to any non-empty value to turn the Compiled plugin cache off; codeint then compiles every Plugin in memory on every run:

```sh exit=0
CODEINT_NO_PLUGIN_COMPILE_CACHE=1 codeint check
```

## Report formats

Every command that prints a report takes `--format` and `--output {file}`.
`--output` writes the report in the chosen format to a file instead of standard output.
`codeint check`, `codeint diff`, and `codeint report` print TOON by default (or the configured `format` in the configuration file), and also print Text, JSON, SARIF, and Markdown.
`codeint trend` prints TOON by default (or the configured `format` in the configuration file), and also prints Text, JSON, and Markdown.

### Text report

`--format text` prints a concise, monochrome, summary-first report without ANSI color codes.
On `codeint check` and `codeint report`, it lists the `PASS`/`FAIL` status header, aligned per-Source-set Metric tables, per-language summaries when multiple languages are measured, failing Workspace packages (or all with `--all`), up to 5 worst Findings per non-zero Metric (all with `--all`), and concise notes.
On `codeint diff`, it lists the `PASS`/`FAIL` header, aligned comparison tables, new Findings, and resolved Findings only under `--all`.
On `codeint trend`, it prints an aligned per-Source-set commit table with short 7-character commit hashes, oldest first.

```sh exit=0
codeint check --format text
```

```text stdout
codeint check: PASS (4 files, 39 source lines)

Production (4 files, 39 lines)
  Metric                 Ratio  Reference    Status
  Erosion               0.7986  0.187-0.671  ok
  Cognitive complexity       0  0.121-0.532  ok
  Duplication                0  0.02-0.329   ok
  Verbosity             0.0256  0-0.002      ok
  Import cycles              0  0-0.182      ok
  Unresolved imports         0  -            ok
  Hazards                    0  -            ok

Production Erosion findings (1):
  src/route.ts:1  route  cc=16  lines=18  mass=67.8823

Production Verbosity findings (1):
  src/sign.ts:4  else-after-return

Notes
  Test gap is not measured because no Coverage report was named.
  Mutation gap is not measured because no Mutation report was named.
  CRAP is not measured because no Coverage report was named.
  skipped (1): src/broken.ts (cannot parse: Unexpected token at line 1, column 23)
  declaration-only: 1 file
```

### TOON report

`--format toon` prints [TOON](https://github.com/toon-format/toon), a compact text form of the JSON report with the same fields and values.
It is the default, so these commands print the same reports as they print without `--format`:

```sh exit=0
codeint check --format toon
codeint diff main --head feature --format toon
codeint trend --format toon
```

The output of `codeint check` [above](#codeint-check) is a TOON report.

### JSON report

`--format json` prints one JSON object with the same fields and values as the TOON report.
Tools can build on this shape: the [compatibility rule](#compatibility-rule) says how it may change.
JSON Schemas for `codeint check` live in [schema/codeint-report.schema.json](../schema/codeint-report.schema.json), and schemas for the other 16 JSON report commands live in `schema/reports/*.schema.json` (see [docs/programmatic.md](./programmatic.md)).

```sh exit=0
codeint check --format json
```

```json stdout
{
  "files": 4,
  "source_lines": 39,
  "source_sets": {
    "production": {
      "files": 4,
      "source_lines": 39,
      "erosion": {
        "ratio": 0.7986,
        "metric_version": 4,
        "reference_range": {
          "low": 0.187,
          "high": 0.671,
          "source": "codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651"
        },
        "eroded_function_mass": 67.8823,
        "total_function_mass": 85.0032,
        "findings": [
          {
            "id": "f0740d06c0975d68",
            "path": "src/route.ts",
            "line": 1,
            "end_line": 18,
            "name": "route",
            "cyclomatic_complexity": 16,
            "cognitive_complexity": 15,
            "source_lines": 18,
            "function_mass": 67.8823,
            "actions": [
              "extract-function",
              "simplify-branching"
            ],
            "auto_fixable": false
          }
        ]
      },
      "cognitive_complexity": {
        "ratio": 0.0,
        "metric_version": 4,
        "reference_range": {
          "low": 0.121,
          "high": 0.532,
          "source": "codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651"
        },
        "complex_cognitive_complexity": 0,
        "total_cognitive_complexity": 20,
        "findings": []
      },
      "duplication": {
        "ratio": 0.0,
        "metric_version": 4,
        "reference_range": {
          "low": 0.02,
          "high": 0.329,
          "source": "codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651"
        },
        "clone_lines": 0,
        "clone_groups": []
      },
      "verbosity": {
        "ratio": 0.0256,
        "metric_version": 5,
        "reference_range": {
          "low": 0.0,
          "high": 0.002,
          "source": "codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651"
        },
        "verbose_lines": 1,
        "flagged_lines": 1,
        "findings": [
          {
            "id": "2a57800b29941394",
            "path": "src/sign.ts",
            "line": 4,
            "rule": "else-after-return",
            "actions": [
              "collapse-verbose-line",
              "delete-redundant-code",
              "suppress-line"
            ],
            "auto_fixable": false
          }
        ]
      },
      "import_cycles": {
        "ratio": 0.0,
        "metric_version": 5,
        "reference_range": {
          "low": 0.0,
          "high": 0.182,
          "source": "codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651"
        },
        "modules_in_import_cycles": 0,
        "modules": 4,
        "findings": [],
        "unresolved_imports": {
          "count": 0,
          "imports": []
        }
      },
      "unresolved_imports": {
        "ratio": 0.0,
        "metric_version": 1,
        "unresolved_imports": 0,
        "runtime_imports": 0,
        "findings": []
      },
      "hazards": {
        "ratio": 0.0,
        "metric_version": 4,
        "hazard_lines": 0,
        "source_lines": 39,
        "findings": []
      }
    }
  },
  "test_gap_note": "Test gap is not measured because no Coverage report was named.",
  "mutation_gap_note": "Mutation gap is not measured because no Mutation report was named.",
  "crap_note": "CRAP is not measured because no Coverage report was named.",
  "skipped": [
    {
      "path": "src/broken.ts",
      "reason": "cannot parse: Unexpected token at line 1, column 23"
    }
  ],
  "declaration_only": [
    "src/types.d.ts"
  ]
}
```

The top-level object has these fields:

| Field | Type | Meaning |
| ----- | ---- | ------- |
| `files` | integer | Number of measured source files, in every Source set |
| `source_lines` | integer | Source lines of the measured files; blank and comment-only lines do not count |
| `import_metrics_note` | string, optional | One line explaining why import Metrics are absent when the measured language has no imports |
| `test_gap_note` | string, optional | One line explaining why Test gap is absent when no Coverage report covers the measured code |
| `mutation_gap_note` | string, optional | One line explaining why Mutation gap is absent when no Mutation report covers the measured code |
| `crap_note` | string, optional | One line explaining why CRAP is absent when no Coverage report covers the measured code |
| `coverage_unmatched_note` | string, optional | One note naming every Coverage report path that matched no repository file or matched several files equally well |
| `mutation_unmatched_note` | string, optional | One note naming every Mutation report path that matched no repository file or matched several files equally well |
| `manifest_warnings` | array of strings, optional | One warning for each invalid manifest that codeint skipped, naming the manifest path and the Language plugin's reason |
| `source_sets` | object | One section per Source set, under the keys `production`, `test`, `generated`, and `vendored` |
| `dependencies` | object, optional | Dependency hygiene Metrics (`unused_dependencies`, `unlisted_dependencies`, `dev_in_production_dependencies`, `type_only_dependencies`, `test_only_dependencies`, `unused_optional_dependencies`, `dependency_catalogs_and_overrides`, and `unlisted_binaries`) when manifests are present for a language with imports |
| `languages` | object, optional | One section per Language plugin, under its name, when files of two or more Language plugins were measured; each section has `files`, `source_lines`, `source_sets`, and optional `import_metrics_note`, `test_gap_note`, and `dependencies` for that plugin's files |
| `skipped` | array, optional | Files that codeint could not measure, each with its `path` and the `reason` (such as `cannot parse: templated SQL`) |
| `file_diagnostics` | array, optional | Non-fatal per-file diagnostics emitted while lowering source files (such as unparsed SQL statements), each with `path`, `line`, `kind`, and `message` |
| `scope_summaries` | array, optional | Language-neutral summaries emitted by cross-file scope analysis per Workspace package (optional `package`, omitted for root) and optional `dialect`, each with `language`, `kind`, and `fields` |
| `declaration_only` | array of strings, optional | Paths of files that hold only type declarations and add no source lines |
| `over_budget` | array, optional | Metrics over their Budget, each with its `source_set`, `metric`, the `ratio` as the report shows it, and the `budget` |

When a Duplication Budget fails with a Baseline, JSON and TOON include every contributing Clone group ID in `over_budget[].finding_ids`, in report order.
Standard error shows up to ten IDs and the number of remaining IDs.

A Source set section has `files` and `source_lines` for that Source set, and one object per measured Metric: `erosion`, `cognitive_complexity`, `duplication`, `verbosity`, (in `production` when covered by a Coverage report) `test_gap`, (when at least one measured language defines Hazard line rules) `hazards`, and (for languages with imports) `import_cycles`, `boundaries`, `orphan_files`, and `unresolved_imports`.
Each Metric object has these fields:

- `ratio`: the Metric value, a number from 0 to 1, rounded to four decimal places.
- `metric_version`: positive integer Metric version identifying the calculation rules of this Metric (`codeint diff` includes `metric_version` on each Metric change object, and `codeint trend` includes a top-level `metric_versions` map).
- `reference_range`: either an object with `low`, `high`, and `source`, or a string that says why no Reference range is shown.
  The top-level Source sets show a Reference range only when one Language plugin measured every file; a section under `languages` always shows its own plugin's ranges.
  `test_gap`, `file_size`, and `hazards` have no published Reference range.
- The counts behind the ratio:
  `eroded_function_mass` and `total_function_mass` for Erosion, `complex_cognitive_complexity` and `total_cognitive_complexity` for Cognitive complexity, `untested_function_mass` and `total_function_mass` for Test gap, `clone_lines` for Duplication, `verbose_lines` for Verbosity, `hazard_lines` and `source_lines` for Hazards, `excess_lines` and `source_lines` for File size, and `modules_in_import_cycles` and `modules` for Import cycles.
  Duplication and Verbosity divide by the `source_lines` of the Source set; Hazards divides by the `source_lines` of languages with Hazard line rules in that Source set.
  Verbosity reports both `verbose_lines` and `flagged_lines`, equal to the distinct Flagged lines in that Source set (independent of Duplication, [ADR 0024](./adr/0024-verbosity-decoupling.md)).
- The Findings, worst first:
  `clone_groups` for Duplication, and `findings` for every other Metric.
- `near_clones`, optional on `duplication`: present with `min_similarity` when near-clone detection is enabled in the configuration file; Duplication's `reference_range` then notes that Reference ranges are calibrated for exact Clone groups.
- `clone_families`, optional on `duplication`: unified Clone families when overlapping or transitively related Clone groups span three or more locations, ordered worst-first by `duplicated_lines`, with `clone_families_left_out` when truncated without `--all`, and `unlisted_clone_family_group_ids` when listed `clone_groups` belong to unlisted Clone families.
- `findings_left_out`, optional: how many Findings the list leaves out; `--all` lists every Finding.
- `baselined_findings`, optional: how many Findings of the Metric the [Baseline](#codeint-baseline) hides.

`import_cycles` also has `unresolved_imports`: the runtime imports that the Language plugin could not resolve, so no Import cycle passes through them.
It has `count`, the list `imports`, and the optional `imports_left_out`.
Each import has `importer`, the path of the importing file, `specifier`, the text of the import, and `reason`.

For a language with no imports, TOON and JSON reports omit `import_cycles`, `boundaries`, `orphan_files`, `unresolved_imports`, `unused_exports`, `unused_members`, `export_hygiene`, `package_cycles`, `client_server_boundaries`, and `dependencies` (`unused_dependencies`, `unlisted_dependencies`, `dev_in_production_dependencies`, `type_only_dependencies`, `test_only_dependencies`, `unused_optional_dependencies`, `dependency_catalogs_and_overrides`, and `unlisted_binaries`) from that language's section and its Workspace package entries.
Those seventeen Metrics are absent rather than `0`.
The section includes `import_metrics_note` as a single line stating that the language has no imports.
In a multi-language repository, the repository totals for those import Metrics and `dependencies` (including Workspace package entries and Budget checks) count only files and manifests of languages with imports on both sides of each ratio.
When every measured language has no imports, those repository totals are absent, `import_metrics_note` is included at the top level, and Budgets on those Metrics do not fail.

Each Finding is an object with an `id`, followed by fields that depend on its kind:

- An eroded function has `path`, `line`, `end_line`, optional `name` (omitted for anonymous closures), `cyclomatic_complexity`, `cognitive_complexity`, `source_lines`, and `function_mass`.
- A complex function (Cognitive complexity) has `path`, `line`, `end_line`, optional `name` (omitted for anonymous closures), `cognitive_complexity`, `cyclomatic_complexity`, and `source_lines`.
- A Test gap Finding has `path`, `line`, `end_line`, optional `name` (omitted for anonymous closures), `function_mass`, `untested_share`, and optional `owners`; Findings are ordered by `function_mass * untested_share`, largest first, and fully tested functions produce no Finding.
- A Clone group has `tokens`, optional `similarity` (present on near-clone Findings as a ratio in `(0, 1]`), and `locations`; each location has `path`, `start_line`, and `end_line`.
- A Clone family has `duplicated_lines` (unique source lines across the family without double-counting overlaps), `clone_group_ids`, and canonical `locations` ordered by `path` then `start_line`.
- A Flagged line has `path`, `line`, and `rule`.
- A Hazard line has `path`, `line`, `rule`, and optional `owners`, and never includes source text.
- An Import cycle has `modules`, the paths of the modules in the cycle.
- An Import boundary Finding has `kind` (`zone_rule`, `external_package`, `public_files`, or `unzoned_file`), `importer`, `message`, optional `target` (internal target path), optional `external_package` (canonical third-party package name for `external_package` Findings), optional `specifier`, optional `source_zone`, optional `target_zone`, optional `reason`, and optional `owners`.

The `id` of a Finding is a string of 16 lowercase hexadecimal digits.
It comes from the Metric, the file or files of the Finding, and their content, never from a line number, so it stays the same when a Finding moves within its file.
It is the same in every run and on every operating system, and CRLF line endings do not change it.
Two Findings with the same content in one file get different ids, numbered in the order they appear.
The content behind the `id` of each kind:

- An eroded, complex, or untested (Test gap) function: every token from its first line to its last line, so a change to the function's code gives it a new `id`; whitespace and comments do not count.
- A Clone group: the token sequence that its copies share, with every name and every literal value treated alike, and the path of each copy.
- A Clone family: the sorted normalized token sequences of its constituent Clone groups and the canonical path of each member location.
- A Flagged line or Hazard line: the rule and the tokens of the line.
- An Import cycle: the paths of its modules.

Every `path` is relative to the root of the Git repository and uses `/` as the separator.
Line numbers start at 1.

An optional field is left out when it has no content: a Source set without files, an empty `skipped`, `file_diagnostics`, `scope_summaries`, `declaration_only`, or `over_budget` list, `hazards` when no measured language defines Hazard line rules, import Metrics for a language with no imports, `findings_left_out` when no Finding is left out, `baselined_findings` when the Baseline hides no Finding of the Metric, `suppressed_findings` when no inline suppression hides a Finding of the Metric, `suppressions` when the repository has no inline suppression comments, and `baseline` when `.codeint/baseline.json` is absent or `--ignore-baseline` is passed.

#### Compatibility rule

Later versions of codeint change the JSON report only in ways that keep existing readers working:

- They only add fields, and never rename or remove a field.
- A field keeps its type and its meaning, including its unit and its scale.
- A field that is always present stays always present.
- They may add a Source set key, a Metric object, or a kind of Finding.

Readers ignore fields they do not know, and treat a missing optional field as empty.

### SARIF report

`--format sarif` prints a [SARIF 2.1.0](https://docs.oasis-open.org/sarif/sarif/v2.1.0/errata01/os/sarif-v2.1.0-errata01-os-complete.html) log, so code scanning tools such as GitHub code scanning show each Finding as an annotation.
The log has one run, and the run has one result per Finding of the report.
It takes the Findings from the total, never from the sections under `languages`, so a Finding appears once.
For a language with no imports, the log holds no Import cycle, Import boundary, Orphan file, or Dependency hygiene Finding for files of that language.
`--all` and `--output` work as they do for every other format: without `--all`, the log holds the 20 worst Findings per Metric and Source set.

```sh exit=0
codeint check --format sarif
```

```json stdout
{
  "$schema": "https://docs.oasis-open.org/sarif/sarif/v2.1.0/errata01/os/schemas/sarif-schema-2.1.0.json",
  "version": "2.1.0",
  "runs": [
    {
      "tool": {
        "driver": {
          "name": "codeint",
          "version": "0.16.0",
          "informationUri": "https://github.com/avidianity/codeint",
          "rules": [
            {
              "id": "erosion",
              "name": "Erosion",
              "shortDescription": {
                "text": "A function with cyclomatic complexity over 10"
              },
              "fullDescription": {
                "text": "Erosion is the share of total Function mass held by functions whose cyclomatic complexity is greater than 10. Function mass is cyclomatic complexity times the square root of source lines."
              },
              "help": {
                "text": "Split the function into smaller functions, each with a cyclomatic complexity of 10 or less."
              }
            },
            {
              "id": "duplication",
              "name": "Duplication",
              "shortDescription": {
                "text": "A Clone group: code fragments with the same token sequence"
              },
              "fullDescription": {
                "text": "Duplication is the share of source lines that belong to at least one Clone group. A Clone group is two or more code fragments with the same token sequence once identifiers and literals are normalized."
              },
              "help": {
                "text": "Extract the fragments of the Clone group into one shared function or module."
              }
            },
            {
              "id": "verbosity",
              "name": "Verbosity",
              "shortDescription": {
                "text": "A Flagged line: code that can be deleted or collapsed"
              },
              "fullDescription": {
                "text": "Verbosity is the share of source lines that are Flagged lines. A Flagged line matches a verbose-code pattern of the source language, and the result names the rule it matches."
              },
              "help": {
                "text": "Delete or collapse the line as its rule describes; the behavior stays the same."
              }
            },
            {
              "id": "import_cycles",
              "name": "Import cycles",
              "shortDescription": {
                "text": "An Import cycle among runtime imports"
              },
              "fullDescription": {
                "text": "Import cycles is the share of modules that belong to at least one Import cycle. An Import cycle is a group of modules in which every module can reach every other module through runtime imports."
              },
              "help": {
                "text": "Break the Import cycle, for example by moving the code that the modules share into a module that imports none of them."
              }
            },
            {
              "id": "cognitive_complexity",
              "name": "Cognitive complexity",
              "shortDescription": {
                "text": "A function with cognitive complexity over 15"
              },
              "fullDescription": {
                "text": "Cognitive complexity is the share of total cognitive complexity held by functions whose cognitive complexity is greater than 15. Cognitive complexity weights control-flow structures by nesting depth."
              },
              "help": {
                "text": "Flatten nested control flow or split the function into smaller functions, each with a cognitive complexity of 15 or less."
              }
            }
          ]
        }
      },
      "originalUriBaseIds": {
        "SRCROOT": {
          "description": {
            "text": "The root of the Git repository"
          }
        }
      },
      "results": [
        {
          "ruleId": "erosion",
          "ruleIndex": 0,
          "level": "note",
          "message": {
            "text": "Eroded function route: cyclomatic complexity 16, over 10; 18 source lines; Function mass 67.8823."
          },
          "locations": [
            {
              "physicalLocation": {
                "artifactLocation": {
                  "uri": "src/route.ts",
                  "uriBaseId": "SRCROOT"
                },
                "region": {
                  "startLine": 1
                }
              }
            }
          ],
          "partialFingerprints": {
            "codeintFindingId": "f0740d06c0975d68"
          },
          "properties": {
            "sourceSet": "production"
          }
        },
        {
          "ruleId": "verbosity",
          "ruleIndex": 2,
          "level": "note",
          "message": {
            "text": "Flagged line: rule else-after-return."
          },
          "locations": [
            {
              "physicalLocation": {
                "artifactLocation": {
                  "uri": "src/sign.ts",
                  "uriBaseId": "SRCROOT"
                },
                "region": {
                  "startLine": 4
                }
              }
            }
          ],
          "partialFingerprints": {
            "codeintFindingId": "2a57800b29941394"
          },
          "properties": {
            "sourceSet": "production"
          }
        }
      ]
    }
  ]
}
```

The tool lists one rule per Metric, and each result names its Metric in `ruleId`:

| `ruleId` | Finding | Location |
| -------- | ------- | -------- |
| `erosion` | An eroded function | The line where the function starts |
| `cognitive_complexity` | A function with cognitive complexity over 15 | The line where the function starts |
| `test_gap` | An untested or partly tested Production function | The line where the function starts; the message names the Function mass and the untested share (omitted when Test gap is absent) |
| `mutation_gap` | A Production function with surviving mutants | The line where the function starts; the message names surviving, total, and killed mutants (omitted when Mutation gap is absent) |
| `crap` | A Production function whose CRAP score exceeds the CRAP limit | The line where the function starts; the message names the CRAP score, cyclomatic complexity, coverage, and Function mass (omitted when CRAP is absent) |
| `file_size` | An Oversized file | Line 1 of the file; the message names its source lines, its excess lines, and the File size limit (omitted when File size is absent) |
| `duplication` | A Clone group or Clone family | The first fragment or canonical location, from its start line to its end line; the other fragments or locations are related locations |
| `verbosity` | A Flagged line | The line; the message names the Flagged-line rule |
| `<hazard-rule>` | A Hazard line | The line; one SARIF rule per matched Hazard line rule name; the message is `Hazard line: rule <rule>.` and never prints source text |
| `import_cycles` | An Import cycle | Line 1 of the first module; the other modules are related locations |

Each result has the level `note`, and its `properties.sourceSet` names its Source set: `production`, `test`, `generated`, or `vendored`.

Each `uri` is the path that the other formats print, relative to the root of the Git repository, with `/` as the separator.
A character that a URI cannot hold, such as a space, is percent-encoded: `src/my sign.ts` becomes `src/my%20sign.ts`.
`uriBaseId` is `SRCROOT`, the root of the Git repository; the log does not print its absolute path, so the log is the same on every machine.

### CodeClimate report

`--format codeclimate` prints a GitLab Code Quality (CodeClimate) JSON array with one issue object per Finding, for `codeint check`, `codeint diff`, and `codeint report`.
On `codeint diff`, it lists only the newly introduced Findings so GitLab merge request widgets annotate what the change added.
It also holds one issue object for each used and each unmatched entry of [Accepted test removals](#accepted-test-removals).
Each issue object holds:

- `description`: human-readable Finding summary.
  Hazard line Findings print only `Hazard line: rule <rule>.` and never include matched source text.
  An accepted test removal entry prints its path, counts, and reason.
- `check_name`: `codeint/<metric>` for built-in and external Metrics, `codeint/hazards/<rule>` for Hazard lines, `codeint/accepted_test_removals` for a used entry, or `codeint/unmatched_test_removals` for an unmatched entry.
- `fingerprint`: the Finding's stable `id` (falling back to a deterministic 16-character hex hash if absent, and always such a hash for an entry).
- `severity`: CodeClimate severity mapped from the Finding kind: `critical` for Hazards; `major` for `boundaries`, `import_cycles`, `unresolved_imports`, `unlisted_dependencies`, `dev_in_production_dependencies`, and `unlisted_binaries`; `info` for `verbosity`, `orphan_files`, `unused_dependencies`, `dependency_catalogs_and_overrides`, and accepted test removal entries; and `minor` for `erosion`, `cognitive_complexity`, `duplication`, `file_size`, `function_size`, `test_gap`, and external Metrics.
- `location`: `{ "path": "<repo-relative path>", "lines": { "begin": <line> } }` using the literal repository-relative path (not URI-encoded) and a 1-based start line, which is always 1 for an accepted test removal entry.

```sh exit=0
codeint check --format codeclimate --output gl-code-quality-report.json
```

See [ci/gitlab-ci.yml](../ci/gitlab-ci.yml) and the [GitLab CI guide](./guide/ci-and-github-actions.md#gitlab-ci-code-quality) for a ready-to-use GitLab CI template.

### Markdown report

`--format markdown` prints a report to paste into a pull request comment.
It starts with one table: each Metric's value per Source set, the counts behind the value, and the Reference range.
Next come each Metric over its Budget and a table of the ratios of each workspace package, when there are any.
When files of two or more Language plugins were measured, a section per Language plugin follows, with that plugin's Metric table and workspace package table.
For a language with no imports, the report omits the six import Metrics and prints the one-line reason.
For Test gap, the report shows Production totals (repository, per language, and per Workspace package), lists Test gap Findings heaviest untested Function mass first under `Production Findings`, or prints the one-line absent reason when no Coverage report applies.
When languages emit scope summaries, per-file diagnostics, or Hazard line rules (such as SQL), the report also includes `Hazards` rows and Findings tables (showing `Path`, `Line`, and `Rule`, never source text), `## Scope summaries` before the Source set Findings sections, and `## File diagnostics` before `## Files not measured`.
Then it lists the Findings of each Source set, worst first, and last the files that codeint did not measure.
It lists at most 20 Findings per Metric, so the comment stays short; `--all` lists every Finding.

```sh exit=0
codeint check --format markdown
```

```markdown stdout
# codeint report

codeint measured 4 files with 39 source lines.

Test gap is not measured because no Coverage report was named.

Mutation gap is not measured because no Mutation report was named.

CRAP is not measured because no Coverage report was named.

| Source set | Metric | Value | Behind the value | Reference range |
| ---------- | ------ | ----- | ---------------- | --------------- |
| Production | Erosion | 0.7986 | 67.8823 of 85.0032 Function mass in eroded functions | 0.187 to 0.671, source: codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651 |
| Production | Cognitive complexity | 0 | 0 of 20 cognitive complexity in functions over 15 | 0.121 to 0.532, source: codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651 |
| Production | Duplication | 0 | 0 clone lines of 39 source lines | 0.02 to 0.329, source: codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651 |
| Production | Verbosity | 0.0256 | 1 Flagged line of 39 source lines | 0 to 0.002, source: codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651 |
| Production | Import cycles | 0 | 0 of 4 modules in an Import cycle | 0 to 0.182, source: codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-16, commit fa0fa001c651 |
| Production | Unresolved imports | 0 | 0 of 0 runtime imports unresolved | not applicable |
| Production | Hazards | 0 | 0 of 39 Hazard lines | not applicable |

## Production Findings

### Erosion

| Function | Cyclomatic complexity | Source lines | Function mass |
| -------- | --------------------- | ------------ | ------------- |
| `route` (`src/route.ts:1`) | 16 | 18 | 67.8823 |

### Verbosity

| Flagged line | Rule |
| ------------ | ---- |
| `src/sign.ts:4` | else-after-return |

## Files not measured

- `src/broken.ts`: cannot parse: Unexpected token at line 1, column 23
- `src/types.d.ts`: declaration only
```
