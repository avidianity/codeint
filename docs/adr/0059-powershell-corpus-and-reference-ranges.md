---
status: accepted
---

# PowerShell CI corpus and Reference range calibration status

This record documents the pinned PowerShell CI corpus, the `pwsh` native-parser oracle status, and the initial Reference range calibration status for Ticket #953 (Spec #946).

## Context

The built-in `powershell` Language plugin (`codeint-lang-powershell`) lowers `.ps1` and `.psm1` files with a hand-written zero-`unsafe` lexer, reads `.psd1` module manifests without measuring manifest tables as executable code, extracts named callables (`function`, `filter`, `workflow`, `configuration`, and `class` methods/constructors) plus `<script>`, resolves module and dot-source imports, classifies Pester `*.Tests.ps1` files into the Test Source set, and defines six Flagged line rules and eleven Hazard line rules.
Before publishing calibrated Reference ranges for `powershell`, codeint requires both native-parser oracle verification ([ADR 0029](./0029-hand-written-lexers.md)) and a full stratified 100-repository panel calibration ([ADR 0035](./0035-stratified-100-repository-reference-panels.md)):

- Run the native PowerShell AST oracle (`eval/oracles/powershell/oracle.ps1`, using `[System.Management.Automation.Language.Parser]::ParseFile` under `pwsh` `7.4` or newer) across every Production `.ps1` and `.psm1` file to enforce at least `98%` recall and `98%` precision on functions, decision points, and static imports with `0` unexpected unparsable files.
- Walk `language:PowerShell fork:false archived:false` round-robin across three GitHub star bands (`10,000+`, `1,000-9,999`, and `200-999`) without dropping the `200+`-star floor.
- Target 100 repositories (`30` Small, `40` Medium, `30` Large), spilling unfilled Small or Large slots into Medium, applying mechanical library-versus-app and multi-versus-single module package rules.
- Retain every admitted repository in `eval/panels.json` and log every considered and excluded candidate in `eval/panel-selection.json`.
- Audit seeded Flagged line and Hazard line samples to verify false-positive accuracy (under `2%`) before publishing Reference ranges in `docs/evaluation-summary.json`, `docs/evaluation.md`, and `plugins/languages/powershell/src/lib.rs`.

Completing a full 100-repository `200+`-star PowerShell panel walk and manual false-positive audit exceeds the scope of an automated single-session implementation turn, and `pwsh` is not installed on the local development host.
Publishing uncalibrated, small-sample, or unverified ranges would breach ADR 0029 and ADR 0035.

## Pinned CI corpus verification

Five public `200+`-star PowerShell repositories spanning Small (`2,000-9,999` Production lines), Medium (`10,000-49,999`), and Large (`50,000+`) buckets are pinned in [`eval/corpus.json`](../../eval/corpus.json) and wired into [`.github/workflows/corpus-eval.yml`](../../.github/workflows/corpus-eval.yml).
Each commit SHA was verified live against GitHub and measured locally with a `codeint 0.15.0` release build via `codeint-eval --language powershell --runs 3 --max-wall-seconds 30 --max-rss-mib 2048` on Apple Silicon (`macos` on `aarch64`, 10 logical CPUs, 32.0 GiB memory):

| Repository | Pinned commit | Bucket | Production lines | Skipped files | Median wall time | Peak RSS | Erosion | Cognitive complexity | Duplication | Verbosity | Import cycles |
| ---------- | ------------- | ------ | ---------------- | ------------- | ---------------- | -------- | ------- | -------------------- | ----------- | --------- | ------------- |
| `dahlbyk/posh-git` | `bbc5ac380018239e0ac70411a59f4e367ca87f2d` | Small | 2,724 | 0 | 0.009 s | 17.8 MiB | 0.769 | 0.684 | 0.087 | 0.003 | 0.000 |
| `ScoopInstaller/Scoop` | `fdd8f6a77e42e9650a53b0a6f033b92f263e6dc5` | Small | 8,331 | 0 | 0.013 s | 23.0 MiB | 0.718 | 0.643 | 0.021 | 0.016 | 0.065 |
| `devblackops/Terminal-Icons` | `46866e45a602566bb8a52af5a04dac1d69482c29` | Medium | 12,277 | 0 | 0.023 s | 25.8 MiB | 0.409 | 0.748 | 0.011 | 0.000 | 0.000 |
| `pester/Pester` | `3c2bdb56b5f2af72b65d6d6b694aa0a9c1a5e7f6` | Medium | 32,014 | 0 | 0.037 s | 47.2 MiB | 0.800 | 0.770 | 0.154 | 0.005 | 0.000 |
| `dsccommunity/SqlServerDsc` | `fd4251dd90862c1d421c7a0ccd173537992a6790` | Large | 52,455 | 0 | 0.227 s | 152.8 MiB | 0.801 | 0.791 | 0.173 | 0.005 | 0.000 |

All 5 pinned repositories passed with exit code `0` and `0` skipped files across `107,801` Production PowerShell source lines (peak throughput `874,344` Production lines per second on `pester/Pester`, largest peak RSS `152.8` MiB on `dsccommunity/SqlServerDsc`, well under the `30` s and `2,048` MiB ceilings).

### Native-parser oracle status

The PowerShell native-parser oracle (`eval/oracles/powershell/oracle.ps1`) is wired into `eval/src/oracle.rs` and requires `pwsh` `7.4` or newer (`pwsh -NoProfile -NonInteractive -File oracle.ps1`).
Because `pwsh` is not installed on the local development host, the local corpus measurement ran without `--require-oracles` and reported oracle status `skipped`.
In GitHub Actions, [`.github/workflows/corpus-eval.yml`](../../.github/workflows/corpus-eval.yml) runs the `powershell` matrix job on `ubuntu-24.04` (which ships `pwsh` `7.4+` preinstalled), verifies `pwsh -Version`, and runs `codeint-eval --language powershell --require-oracles` so CI enforces the `98%` recall and precision bars and `0` unexpected unparsable files on `oracle.ps1`.

## Decision

**Pin the 5-repository stratified PowerShell corpus in `eval/corpus.json`, enforce the `pwsh` native-parser oracle in `.github/workflows/corpus-eval.yml`, and keep `ReferenceRanges::default()` (no published Reference ranges) in `codeint-lang-powershell` until the `pwsh` oracle gate and full ADR 0035 100-repository panel calibration complete.**

- Reports display `no published Reference range for this language` for `powershell` Metrics until calibrated, matching `css` and `batch` ([ADR 0058](./0058-batch-corpus-and-reference-ranges.md)) and keeping `docs/evaluation-summary.json` strictly aligned with ADR 0035.
- Reference range numbers are never fabricated or extrapolated from the 5-repository CI corpus.

## Next step for full calibration

To publish calibrated PowerShell Reference ranges in a follow-up calibration run:

1. Run `.github/workflows/corpus-eval.yml` on `ubuntu-24.04` (or an environment with `pwsh` `7.4+`) with `--require-oracles` and confirm `>=98%` recall and `>=98%` precision on functions, decision points, and static imports with `0` unexpected unparsable files across all 5 pinned repositories, adding owned synthetic regression tests for any oracle discrepancies.
2. Walk `language:PowerShell fork:false archived:false` round-robin across `10,000+`, `1,000-9,999`, and `200-999` stars following [ADR 0035](./0035-stratified-100-repository-reference-panels.md), targeting `100` repositories (`30` Small, `40` Medium, `30` Large) with mechanical library-versus-app and multi-versus-single package shape classification and without dropping the `200+`-star floor.
3. Run `codeint-eval --manifest eval/panels.json --language powershell --require-oracles` with `pwsh` `7.4+` to verify oracle recall and precision across the full 100-repository panel.
4. Audit a seeded 100-line sample of Flagged lines and Hazard lines from the panel (under `2%` false positives) and log verdicts in `docs/evaluation-audit.json`.
5. Append the pinned panel to `eval/panels.json` and `eval/panel-selection.json`, update `docs/evaluation-summary.json`, `docs/evaluation.md`, and `eval/tests/integration/doc_accuracy.rs`, embed the 10th to 90th percentile ranges for Erosion, Cognitive complexity, Duplication, Verbosity, and Import cycles in `plugins/languages/powershell/src/lib.rs`, and supersede this record.

## Considered options

- **Publish provisional Reference ranges from the 5-repository CI corpus.**
  Rejected: [ADR 0035](./0035-stratified-100-repository-reference-panels.md) requires at least `30` (targeting `100`) qualifying `200+`-star repositories, full candidate selection logs in `eval/panel-selection.json`, native-parser oracle verification, and an audit review before publishing ranges.
  Small-sample percentiles would mislead users and break the provenance invariants tested in `eval/tests/integration/doc_accuracy.rs`.
- **Omit `powershell` from `eval/corpus.json` and `corpus-eval.yml` until full panel calibration completes.**
  Rejected: pinning 5 real stratified repositories and wiring `oracle.ps1` now gives weekly and main-branch CI continuous parser, oracle, and performance regression coverage over `107,801` Production lines of real PowerShell code without waiting for the 100-repository walk.

## Consequences

- `.github/workflows/corpus-eval.yml` continuously validates `powershell` on `ubuntu-24.04` against 5 real public repositories spanning Small, Medium, and Large buckets with `pwsh` oracle enforcement.
- `codeint check` omits Reference ranges for `powershell` until the `pwsh` oracle-verified ADR 0035 panel run lands and supersedes this record.
- No third-party source code, fixture, or text enters codeint; only repository identifiers, pinned commit SHAs, and aggregate measurements are recorded.
