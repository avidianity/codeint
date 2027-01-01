<h1 align="center">
  <img src="./assets/branding/banner.webp" alt="codeint: see Software entropy grow before it compounds" width="100%">
</h1>

<p align="center">
  <a href="https://github.com/avidianity/codeint/actions/workflows/ci.yml"><img src="https://github.com/avidianity/codeint/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI status"></a>
  <a href="https://github.com/avidianity/codeint/releases/latest"><img src="https://img.shields.io/github/v/release/avidianity/codeint?color=275e5e" alt="GitHub Release"></a>
  <a href="https://www.npmjs.com/package/codeint"><img src="https://img.shields.io/npm/v/codeint?color=275e5e" alt="npm version"></a>
  <a href="https://pub.dev/packages/codeint"><img src="https://img.shields.io/pub/v/codeint?color=275e5e" alt="pub.dev version"></a>
  <a href="https://crates.io/crates/codeint"><img src="https://img.shields.io/crates/v/codeint?color=275e5e" alt="crates.io version"></a>
  <a href="./LICENSE"><img src="https://img.shields.io/github/license/avidianity/codeint?color=275e5e" alt="License: MIT"></a>
</p>

codeint checks your codebase for changes that make it harder to maintain.
Use it to spot duplicated code, complex functions, import cycles, package cycles, unused exports, unused members, export hygiene issues, and unused dependencies before you merge a pull request.

## Quick start

Run this inside a Git repository with Node.js installed.

```sh
npx codeint check
```

The report groups findings by metric.
Each finding points to the files involved so you can decide what to fix.

Compare your changes with the point where your branch split from `main`.

```sh
npx codeint diff main
```

## Adopt it gradually

Run `npx codeint init --adopt` to record existing findings and set limits from your current codebase.
Commit the configuration and the `.codeint/` files.
Then run `npx codeint diff main` in CI to catch regressions on pull requests.

## Languages and tools

[C# structural Policies](docs/guide/csharp.md#file-structure) can enforce one type per file, matching filenames, and namespaces that follow project folders.

codeint supports TypeScript, JavaScript, Vue, Svelte, Astro, Rust, PHP, Dart, Python, Go, SQL, Shell, C#, CSS/SCSS/Less, Windows Batch, and PowerShell.
It can also read LCOV and Cobertura reports to identify untested production code and high-CRAP functions, and `mutation-testing-report-schema` JSON reports to identify weak tests with surviving mutants.

- [Install the CLI](./docs/guide/getting-started.md) or [use an SDK](./docs/programmatic.md)
- [Configure checks](./docs/guide/configuration.md) and [add GitHub Actions or GitLab CI](./docs/guide/ci-and-github-actions.md)
- [Connect a coding agent, commit hooks, and instructions](./docs/guide/mcp.md)
- [Browse the guide](./docs/guide/README.md) or [look up a command](./docs/reference.md)

## Calibrated Reference ranges

<details>
<summary>Compare your results with public repositories</summary>

The ranges show the 10th through 90th percentiles for each language or framework.

| Language | Erosion | Cognitive complexity | Duplication | Verbosity | Import cycles |
| -------- | ------- | -------------------- | ----------- | --------- | ------------- |
| TypeScript / JavaScript | 18.7% to 67.1% | 12.1% to 53.2% | 2.0% to 32.9% | 0.0% to 0.2% | 0.0% to 18.2% |
| React (`.jsx` / `.tsx`) | 5.4% to 56.6% | 3.8% to 39.9% | 2.8% to 36.3% | 0.0% to 0.1% | 0.0% to 20.2% |
| Vue 2 (`.vue`) | 2.5% to 47.9% | 3.3% to 40.6% | 2.3% to 28.0% | 0.0% to 0.3% | 0.0% to 12.8% |
| Vue 3 (`.vue`) | 4.2% to 43.8% | 2.2% to 29.7% | 2.2% to 30.6% | 0.0% to 0.2% | 0.0% to 32.5% |
| Rust | 24.5% to 70.4% | 17.6% to 58.5% | 4.9% to 41.9% | 0.0% to 0.5% | 0.0% to 61.1% |
| PHP | 6.4% to 59.1% | 4.4% to 54.2% | 2.5% to 21.4% | 0.0% to 0.4% | 0.0% to 13.3% |
| Dart | 3.9% to 49.5% | 0.0% to 37.8% | 2.7% to 30.7% | 0.0% to 1.1% | 6.1% to 60.0% |
| Python | 23.9% to 71.7% | 24.9% to 63.7% | 1.1% to 22.6% | 0.0% to 1.1% | 0.0% to 49.2% |
| Go | 30.4% to 74.6% | 30.6% to 67.1% | 3.4% to 28.6% | 0.0% to 0.4% | 0.0% to 0.0% |
| SQL | 0.0% to 91.8% | 0.0% to 90.2% | 0.0% to 95.5% | 0.0% to 0.0% | N/A |
| Shell | 36.4% to 93.0% | 21.8% to 82.8% | 0.3% to 71.3% | 0.0% to 3.1% | N/A |
| C# | 12.2% to 70.4% | 11.6% to 57.8% | 3.5% to 27.2% | 0.1% to 1.2% | 0.0% to 38.4% |
| PowerShell | 54.0% to 96.2% | 50.7% to 92.8% | 2.1% to 62.5% | 0.0% to 1.9% | 0.0% to 0.0% |

The [calibration report](./docs/evaluation.md#reference-range-panels) covers 1127 panel entries across 1118 unique repositories in `eval/panels.json`.
The `corpus-eval` workflow checks a separate set of 55 repositories in `eval/corpus.json`.
The [Verbosity audit](./docs/evaluation.md#audit-sample) at `9e3f53053618` found 10 false positives in 88 reviewed Flagged lines.

</details>

[MIT license](./LICENSE)
