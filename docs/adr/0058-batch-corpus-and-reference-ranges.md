---
status: accepted
---

# Windows Batch CI corpus and Reference range calibration status

This record documents the pinned Windows Batch CI corpus and the initial Reference range calibration status for Ticket #956 (Spec #946).

## Context

The built-in `batch` Language plugin (`codeint-lang-batch`) lowers `.bat` and `.cmd` scripts with a hand-written zero-`unsafe` lexer, `:Label` subroutine and `<script>` extraction, three Flagged line rules, and ten Hazard line rules.
Before shipping `batch` documentation and CI corpus validation, codeint needs real-world verification on public Windows Batch repositories and an explicit decision on whether to publish Reference ranges now or defer them until a full [ADR 0035](./0035-stratified-100-repository-reference-panels.md) stratified panel completes.

[ADR 0035](./0035-stratified-100-repository-reference-panels.md) sets strict requirements for publishing built-in Reference ranges:

- Walk `language:Batchfile fork:false archived:false` round-robin across three GitHub star bands (`10,000+`, `1,000-9,999`, and `200-999`) without dropping the `200+`-star floor.
- Target 100 repositories (`30` Small, `40` Medium, `30` Large), spilling unfilled Small or Large slots into Medium and stopping at the honest count only when at least `30` qualifying `200+`-star repositories exist.
- Retain every admitted repository in `eval/panels.json` and log every considered and excluded candidate in `eval/panel-selection.json`.
- Audit seeded Flagged line and Hazard line samples to verify false-positive accuracy before publishing Reference ranges in `docs/evaluation-summary.json`, `docs/evaluation.md`, and the plugin crate.

Completing a full 100-repository `200+`-star Batch panel walk and manual false-positive audit exceeds the scope of an automated single-session implementation turn, and publishing uncalibrated or small-sample ranges would breach ADR 0035.

## Pinned CI corpus verification

Five public `200+`-star Windows Batch repositories spanning Small (`2,000-9,999` Production lines), Medium (`10,000-49,999`), and Large (`50,000+`) buckets were pinned in [`eval/corpus.json`](../../eval/corpus.json) and wired into [`.github/workflows/corpus-eval.yml`](../../.github/workflows/corpus-eval.yml).
Each commit SHA was verified live against GitHub and measured locally with a `codeint 0.15.0` release build via `codeint-eval --language batch --runs 3 --require-oracles --max-wall-seconds 30 --max-rss-mib 2048` on Apple Silicon (`macos` on `aarch64`, 10 logical CPUs, 32.0 GiB memory):

| Repository | Pinned commit | Bucket | Production lines | Skipped files | Median wall time | Peak RSS | Erosion | Cognitive complexity | Duplication | Verbosity |
| ---------- | ------------- | ------ | ---------------- | ------------- | ---------------- | -------- | ------- | -------------------- | ----------- | --------- |
| `bmrf/tron` | `552aa363f17a00958125d81f4004c92a168ef3ca` | Small | 2,386 | 0 | 0.010 s | 15.3 MiB | 0.987 | 0.961 | 0.046 | 0.002 |
| `pal1000/mesa-dist-win` | `d0fde554bb36ed1653ecba983a8a7761a11c2fd7` | Small | 3,193 | 0 | 0.012 s | 17.1 MiB | 0.986 | 0.914 | 0.028 | 0.000 |
| `SillyTavern/SillyTavern-Launcher` | `1fa76c8e79a8d700119e4431db1785d60750c82e` | Medium | 10,203 | 0 | 0.026 s | 28.0 MiB | 0.817 | 0.789 | 0.564 | 0.005 |
| `TheBeardofKnowledge/TBOK-Win11Optimizer` | `7dfff865383849d6a3a887ef3362a3d1ff4d4d9c` | Medium | 20,671 | 0 | 0.039 s | 37.8 MiB | 0.904 | 0.740 | 0.768 | 0.002 |
| `abbodi1406/BatUtil` | `aeb3d991a928653fbc0e672e66ed1b66363414c3` | Large | 57,363 | 0 | 0.060 s | 61.5 MiB | 0.972 | 0.887 | 0.680 | 0.002 |

All 5 pinned repositories passed with exit code `0`, `0` skipped files, and `0` unexpected unparsable files across `93,816` Production Batch source lines (peak throughput `950,179` Production lines per second on `abbodi1406/BatUtil`).
An expanded screening run of 13 public Batch repositories (`200+` stars, `147,879` total Production lines) also passed `13/13` with exit code `0` under the `30` s and `2,048` MiB ceilings.

## Decision

**Pin the 5-repository stratified Windows Batch corpus in `eval/corpus.json` and `.github/workflows/corpus-eval.yml`, and keep `ReferenceRanges::default()` (no published Reference ranges) in `codeint-lang-batch` until a full ADR 0035 panel calibration completes.**

- Reports display `no published Reference range for this language` for `batch` Metrics until calibrated, matching `css` and keeping `docs/evaluation-summary.json` strictly aligned with ADR 0035.
- `batch` has no cross-platform native AST parser oracle (unlike `python`, `go`, `php`, `dart`, and `csharp`), so `corpus-eval` validates exit code `0`, zero unexpected unparsable files, and the wall-time and peak-RSS ceilings (matching `shell` and `sql`).

## Next step for full calibration

To publish calibrated Batch Reference ranges in a follow-up calibration run:

1. Walk `language:Batchfile fork:false archived:false` round-robin across `10,000+`, `1,000-9,999`, and `200-999` stars following [ADR 0035](./0035-stratified-100-repository-reference-panels.md), omitting workspace and app-versus-library shape minimums (`["single", "n/a"]`, matching SQL) and keeping the `200+`-star floor.
2. Require at least `30` qualifying repositories (targeting `100`, spilling unfilled Small/Large slots into Medium).
   If fewer than `30` repositories qualify at `200+` stars, keep Reference ranges unpublished rather than breaching ADR 0035.
3. Audit a seeded 100-line sample of Flagged lines and Hazard lines from the panel (under `2%` false positives) and log verdicts in `docs/evaluation-audit.json`.
4. Append the pinned panel to `eval/panels.json` and `eval/panel-selection.json`, update `docs/evaluation-summary.json` and `docs/evaluation.md`, embed the 10th to 90th percentile ranges for Erosion, Cognitive complexity, Duplication, and Verbosity in `plugins/languages/batch/src/lib.rs`, and supersede this record.

## Considered options

- **Publish provisional Reference ranges from the 5-repository CI corpus or 13-repository screening run.**
  Rejected: [ADR 0035](./0035-stratified-100-repository-reference-panels.md) requires at least `30` qualifying `200+`-star repositories, full candidate selection logs in `eval/panel-selection.json`, and an audit review before publishing ranges.
  Small-sample percentiles would mislead users and break the provenance invariants tested in `eval/tests/integration/doc_accuracy.rs`.
- **Omit `batch` from `eval/corpus.json` and `corpus-eval.yml` until full panel calibration completes.**
  Rejected: pinning 5 real stratified repositories now gives weekly and main-branch CI continuous regression coverage over `93,816` Production lines of real Windows Batch scripts without waiting for the 100-repository walk.

## Consequences

- `.github/workflows/corpus-eval.yml` continuously validates `batch` against 5 real public repositories spanning Small, Medium, and Large buckets.
- `codeint check` omits Reference ranges for `batch` until the ADR 0035 panel run lands and supersedes this record.
- No third-party source code, fixture, or text enters codeint; only repository identifiers, pinned commit SHAs, and aggregate measurements are recorded.
