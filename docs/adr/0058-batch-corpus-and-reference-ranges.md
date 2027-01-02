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

Completing a full 100-repository `200+`-star Batch panel walk initially exceeded the scope of the initial plugin turn, so this record first pinned the 5-repository CI corpus and deferred calibration.
An exhaustive [ADR 0035](./0035-stratified-100-repository-reference-panels.md) walk was then completed on `2027-01-01` against `codeint 0.15.0` (commit `c751948e`) to either publish calibrated Reference ranges or verify pool exhaustion under the `200+`-star quality floor.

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

## Exhaustive ADR 0035 calibration walk (2027-01-01 amendment)

On `2027-01-01`, an exhaustive [ADR 0035](./0035-stratified-100-repository-reference-panels.md) candidate walk ran against `codeint 0.15.0` release binaries built from baseline commit `c751948e` (`c751948e4c8262e3fd2990bbf5a8c94240174ed8`) on Apple Silicon (`macos` on `aarch64`, 10 logical CPUs, 32.0 GiB memory).

### Exhaustive GitHub candidate pool

Querying GitHub Search for `language:Batchfile fork:false archived:false` across all three star bands returned `232` total repositories with `incomplete_results: false` on every band:

- `stars:>=10000`: `3` repositories.
- `stars:1000..9999`: `43` repositories.
- `stars:200..999`: `186` repositories (cross-checked by subdividing into `stars:500..999` with `53`, `stars:300..499` with `72`, and `stars:200..299` with `61`, matching the exact same `186` repositories with zero omissions).
- GitHub language aliases `language:bat`, `language:dosbatch`, and `language:winbatch` all returned the identical `232`-repository total.

### Exclusions (203 of 232 candidates)

Walking all `232` candidates round-robin across `10,000+`, `1,000-9,999`, and `200-999` in descending star order with the canonical ADR 0035 deterministic filters and `["single", "n/a"]` shape rules skipped `203` candidates (full log in [`eval/panel-selection.json`](../../eval/panel-selection.json)):

- `101` with fewer than `10,000` bytes of Batchfile source in GitHub's Languages API (cannot reach `2,000` Production lines; maximum skipped byte count was `9,916` bytes).
- `77` cloned and measured with fewer than `2,000` Production Batch lines (`codeint check --format json --all`).
- `13` excluded by the canonical 19-keyword and excluded-topic metadata filter (`3` `excluded term book`, `1` `topic book`, `1` `topic interview`, `1` `excluded term tutorial`, `1` `topic tutorial`, `1` `excluded term awesome`, `1` `topic awesome`, `1` `topic cheatsheet`, `1` `excluded term examples`, `1` `excluded term template`, `1` `excluded term learn-`).
- `7` exceeding the `600` MB size pre-screen (`> 614,400` KB); GitHub's Languages and Trees APIs confirmed every one holds at most `25,011` bytes of Batchfile source (well below `2,000` lines).
- `3` whose tracked `.bat` files are all non-UTF-8 (`bigfangfang/IBMVPS`, `abdullah-erturk/pmas`, `abdullah-erturk/RustDesk-ID-Server-Changer`), yielding `0` measured Batch files.
- `1` where Generated plus Vendored lines exceeded Production (`Lulech23/ReplaceOSK`: `486` Generated lines vs `0` Production lines).
- `1` clone timeout (`Venomalia/UniversalDynamicInput`, `468.8` MB repository; GitHub's Trees API confirmed it holds `1` `.bat` file totaling `10,570` bytes).

### Qualifying repositories (29 of 232 candidates)

Exhausting the entire `200+`-star GitHub `language:Batchfile` pool yielded `29` qualifying repositories (`22` Small, `5` Medium, `2` Large; star bands: `1` in `10,000+`, `6` in `1,000-9,999`, `22` in `200-999`).
Every qualifying repository was verified with `codeint-eval --language batch --codeint target/release/codeint --binary-commit c751948e --runs 1 --jobs 6` (`29/29` PASS, exit code `0`, `477,478` total Production Batch lines, median throughput `88,024` Production lines per second, peak wall time `1.157` s and peak RSS `173.1` MiB on `cmontage/mas-cn`):

| Repository | Star band | Stars | Pinned commit | Bucket | Production lines | Wall time | Peak RSS | Erosion | Cognitive complexity | Duplication | Verbosity |
| ---------- | --------- | ----- | ------------- | ------ | ---------------- | --------- | -------- | ------- | -------------------- | ----------- | --------- |
| `massgravel/Microsoft-Activation-Scripts` | 10000+ | 205,376 | `6cfd6f455ffb4983ce567231d800f08c44c39f00` | Medium | 36,055 | 0.121 s | 49.7 MiB | 0.981 | 0.907 | 0.963 | 0.000 |
| `ionuttbara/windows-defender-remover` | 1000-9999 | 8,930 | `014363c9e5cbf0f2752b95a6281dfb8d94c6812c` | Small | 4,928 | 0.049 s | 19.1 MiB | 0.961 | 0.878 | 0.044 | 0.001 |
| `bmrf/tron` | 1000-9999 | 6,637 | `552aa363f17a00958125d81f4004c92a168ef3ca` | Small | 2,434 | 0.054 s | 16.6 MiB | 0.987 | 0.961 | 0.045 | 0.002 |
| `Aetherinox/pause-windows-updates` | 200-999 | 950 | `a02bbd4308dd9c14cfbb51d8601c095e67861980` | Small | 2,049 | 0.032 s | 13.8 MiB | 0.943 | 0.850 | 0.160 | 0.000 |
| `kkkgo/KMS_VL_ALL` | 1000-9999 | 3,040 | `0950210b3dc0a4e52be472c7208abf96c7e04f21` | Small | 5,552 | 0.028 s | 19.6 MiB | 0.990 | 0.955 | 0.435 | 0.000 |
| `K3V1991/ADB-and-FastbootPlusPlus` | 200-999 | 786 | `160d34320257cd9f50b5c7c278832911a5ab5a3b` | Small | 6,623 | 0.080 s | 18.6 MiB | 1.000 | 1.000 | 0.998 | 0.000 |
| `RockBlack-VPN/ip-address` | 1000-9999 | 2,402 | `6443fabdd70f43f167bd5885add6824e9c85945c` | Medium | 17,442 | 0.112 s | 31.3 MiB | 0.000 | 0.000 | 0.000 | 0.000 |
| `cmontage/mas-cn` | 1000-9999 | 1,806 | `f4a04a05521755dca82d4dab20eb0c0ee14d3cbd` | Large | 218,099 | 1.157 s | 173.1 MiB | 0.987 | 0.922 | 0.962 | 0.000 |
| `slorelee/wimbuilder2` | 200-999 | 632 | `e06c5da7eda9606581b9645557285bf6c96413d8` | Small | 9,313 | 0.665 s | 85.4 MiB | 0.496 | 0.339 | 0.027 | 0.000 |
| `pal1000/mesa-dist-win` | 1000-9999 | 1,491 | `0b7c2e3da7c582f8a0366b84d7554dd641f01650` | Small | 3,193 | 0.066 s | 17.0 MiB | 0.986 | 0.914 | 0.028 | 0.000 |
| `SillyTavern/SillyTavern-Launcher` | 200-999 | 616 | `1fa76c8e79a8d700119e4431db1785d60750c82e` | Medium | 10,203 | 0.116 s | 28.5 MiB | 0.817 | 0.788 | 0.564 | 0.005 |
| `LussacZheng/video-downloader-deploy` | 200-999 | 579 | `fa78e585381780a826930f3cd75dc5ea71d496f1` | Small | 2,032 | 0.022 s | 18.1 MiB | 0.929 | 0.906 | 0.000 | 0.000 |
| `adavak/Win_ISO_Patching_Scripts` | 200-999 | 578 | `894b1df7e3357cab48494b1e812c87cebf8bd15f` | Small | 4,328 | 0.046 s | 18.2 MiB | 0.970 | 0.865 | 0.011 | 0.001 |
| `TheBeardofKnowledge/TBOK-Win11Optimizer` | 200-999 | 531 | `7dfff865383849d6a3a887ef3362a3d1ff4d4d9c` | Medium | 20,671 | 0.096 s | 40.5 MiB | 0.904 | 0.740 | 0.768 | 0.002 |
| `e3kskoy7wqk/Chromium-for-windows-7-REWORK` | 200-999 | 506 | `d882474410c21e3decc247bf1a3f8ab943c2817e` | Small | 2,457 | 0.119 s | 43.9 MiB | 0.000 | 1.000 | 1.000 | 0.000 |
| `TairikuOokami/Windows` | 200-999 | 503 | `0d8be1396da4aa77c66017f42cfe32374c022d24` | Small | 2,136 | 0.048 s | 15.2 MiB | 0.000 | 0.000 | 0.000 | 0.000 |
| `pr0cf5/kernel-exploit-practice` | 200-999 | 419 | `7363e4eb13184b5ee0b427e37fa332f0ac726c61` | Small | 9,677 | 0.163 s | 20.4 MiB | 0.000 | 0.000 | 0.000 | 0.000 |
| `joshuacline/WinPloy` | 200-999 | 389 | `eae61408c980de5b9a6bef4039fd746dcb5a73ae` | Small | 6,520 | 0.085 s | 22.3 MiB | 1.000 | 1.000 | 0.025 | 0.001 |
| `bmrf/standalone_scripts` | 200-999 | 369 | `dd42f468fa553435eb4d91c7400ba0eeb60b6d92` | Small | 2,765 | 0.047 s | 19.5 MiB | 0.874 | 0.820 | 0.036 | 0.002 |
| `bequiet11/autodesk-complete-uninstaller` | 200-999 | 363 | `6efa5135ccf4c7d22c1856ddbf1c62928c416a7d` | Small | 4,923 | 0.039 s | 15.8 MiB | 1.000 | 1.000 | 0.133 | 0.000 |
| `AveYo/Gaming` | 200-999 | 352 | `3b9b4b29608e7d4b445a11fc71d1912f998d4c58` | Small | 4,603 | 0.037 s | 16.5 MiB | 0.988 | 0.880 | 0.122 | 0.000 |
| `KcrPL/RiiConnect24-Patcher` | 200-999 | 304 | `2048bc32d704f5c4352661f662a86a0590c58467` | Small | 7,371 | 0.090 s | 22.4 MiB | 1.000 | 0.998 | 0.154 | 0.003 |
| `Kreijstal/BatchProjects` | 200-999 | 280 | `99371a1bd4dfab03d1c1694ac6640d8caa33ffc8` | Small | 2,472 | 0.013 s | 15.1 MiB | 0.968 | 0.919 | 0.205 | 0.003 |
| `Dir3ctr1x/EzWindSLIC` | 200-999 | 273 | `fd4f1fa91852f2eb210f1840698663b6f9370fbb` | Small | 9,443 | 0.076 s | 18.3 MiB | 0.969 | 0.891 | 0.150 | 0.000 |
| `GDX-X/PFS-BatchKit-Manager` | 200-999 | 269 | `4ffa8c90037e0b0de6901e4d7b4529d03c5e63bf` | Small | 9,677 | 0.110 s | 23.0 MiB | 1.000 | 1.000 | 0.231 | 0.000 |
| `shoober420/windows11-scripts` | 200-999 | 261 | `4dc6e14ad9410da8ce88f3e6077d14ca01c17dbc` | Medium | 17,669 | 0.037 s | 38.8 MiB | 0.147 | 0.000 | 0.144 | 0.006 |
| `MarioMasta64/EverythingPortable` | 200-999 | 254 | `fedce50e475f50424948d3827555b9dd5bb05800` | Large | 50,421 | 0.296 s | 56.4 MiB | 0.826 | 0.724 | 0.909 | 0.001 |
| `ancel1x/Ancels-Performance-Batch` | 200-999 | 245 | `eb90980a9dc7f889dcecb69db99ad9bcb896e949` | Small | 2,019 | 0.066 s | 15.0 MiB | 1.000 | 1.000 | 0.043 | 0.003 |
| `sunattic/AISuperstar` | 200-999 | 223 | `f1dc6e8c04702453a4aa53a3c45e76d0bbebdb2c` | Small | 2,403 | 0.041 s | 14.4 MiB | 0.000 | 0.000 | 0.000 | 0.000 |

### Observed 29-repository distribution (unpublished)

Recorded for transparency only and not published in `codeint-lang-batch` or `docs/evaluation-summary.json`:

| Metric | Version | Mean | Median | Standard deviation | 10th percentile | 90th percentile | Lowest | Highest |
| ------ | ------- | ---- | ------ | ------------------ | --------------- | --------------- | ------ | ------- |
| Erosion | 4 | 0.749 | 0.968 | 0.383 | 0.000 | 1.000 | 0.000 | 1.000 |
| Cognitive complexity | 4 | 0.733 | 0.891 | 0.358 | 0.000 | 1.000 | 0.000 | 1.000 |
| Duplication | 4 | 0.281 | 0.133 | 0.357 | 0.000 | 0.962 | 0.000 | 1.000 |
| Verbosity | 5 | 0.001 | 0.000 | 0.002 | 0.000 | 0.003 | 0.000 | 0.006 |

Notice that even empirically, `29` repositories (heavily skewed to `22` Small and `22` in the `200-999` star band, with only `1` repository in `10,000+` and `2` Large) span the full `[0.000, 1.000]` interval on both Erosion and Cognitive complexity, confirming why ADR 0035 enforces a `30`-repository minimum and rejects lowering the `200+`-star floor.

## Decision

**Pin the 5-repository stratified Windows Batch corpus in `eval/corpus.json` and `.github/workflows/corpus-eval.yml`, record the exhaustive `232`-candidate ADR 0035 pool exhaustion (`29` qualifying repositories, below the `30`-repository minimum) in `eval/panel-selection.json` and this record, and keep `ReferenceRanges::default()` (no published Reference ranges) in `codeint-lang-batch`.**

- Reports display `no published Reference range for this language` for `batch` Metrics, matching `css` and keeping `docs/evaluation-summary.json` strictly aligned with ADR 0035.
- `batch` has no cross-platform native AST parser oracle (unlike `python`, `go`, `php`, `dart`, and `csharp`), so `corpus-eval` validates exit code `0`, zero unexpected unparsable files, and the wall-time and peak-RSS ceilings (matching `shell` and `sql`).
  Amendment, 2027-01-02: this statement is superseded by [ADR 0064](./0064-prove-batch-with-reactos-and-cmd.md), which compares `batch` with the ReactOS `cmd` parser and the real `cmd.exe`.

## Conditions for future calibration

Re-run the ADR 0035 walk only if either:

1. The public non-fork, non-archived `200+`-star `language:Batchfile` GitHub pool grows to at least `30` qualifying repositories (`>= 2,000` Production Batch lines passing all ADR 0035 filters), or
2. A future ADR amends [ADR 0035](./0035-stratified-100-repository-reference-panels.md) to define an approved multi-language or lower-star calibration protocol for niche scripting ecosystems.

## Considered options

- **Lower the star floor below `200` stars or waive the canonical 19-keyword metadata filter (such as admitting `npocmaka/batch.scripts`, excluded by `examples`) to force `30` repositories.**
  Rejected: [ADR 0035](./0035-stratified-100-repository-reference-panels.md) forbids lowering the `200+`-star quality floor and relies on deterministic exclusion rules across every language panel.
  Bending a filter to cross a sample threshold by one repository would corrupt panel integrity while still leaving a `[0.000, 1.000]` degenerate distribution.
- **Publish provisional Reference ranges from the `29` qualifying repositories or the 5-repository CI corpus.**
  Rejected: [ADR 0035](./0035-stratified-100-repository-reference-panels.md) sets `30` qualifying `200+`-star repositories as the strict minimum to publish Reference ranges.
- **Omit `batch` from `eval/corpus.json` and `corpus-eval.yml` until calibration succeeds.**
  Rejected: pinning 5 real stratified repositories gives weekly and main-branch CI continuous regression coverage over `93,816` Production lines of real Windows Batch scripts independently of Reference range publication.

## Consequences

- `.github/workflows/corpus-eval.yml` continuously validates `batch` against 5 real public repositories spanning Small, Medium, and Large buckets.
- `codeint check` keeps omitting Reference ranges for `batch` (`ReferenceRanges::default()`) with complete, reproducible pool-exhaustion evidence recorded in [`eval/panel-selection.json`](../../eval/panel-selection.json) and this ADR.
- No third-party source code, fixture, or text enters codeint; only repository identifiers, pinned commit SHAs, selection metadata, and aggregate measurements are recorded.
