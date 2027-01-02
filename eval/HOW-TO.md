# How to run the Evaluation suite

## Measure the pinned corpus

```sh
cargo build --release --locked -p codeint
cargo run --release --locked -p codeint-eval -- --language python --output-dir docs
```

- Run the command from the repository root.
- `codeint-eval` reads [corpus.json](./corpus.json), measures each selected repository, and writes `evaluation.md` and `evaluation-summary.json` into `--output-dir`.
- It exits with code `0` when no repository, no fact, and no case study fails, `1` when one fails, and `2` when the manifest, the `codeint` binary, or the output folder is unusable.

| Option | Default | Meaning |
| ------ | ------- | ------- |
| `--manifest <FILE>` | `eval/corpus.json` | The pinned corpus manifest |
| `--codeint <FILE>` | `target/release/codeint` | The `codeint` binary to measure |
| `--binary-commit <SHA>` | none | Git commit SHA of the measured `codeint` binary to record in calibration provenance |
| `--output-dir <DIR>` | `docs` | Where to write `evaluation.md` and `evaluation-summary.json` |
| `--language <PLUGIN>` | every Language plugin | Measure only repositories of this Language plugin; may repeat |
| `--repository <NAME>` | every repository | Measure only the repository with this name, such as `spf13/cobra`; may repeat |
| `--runs <COUNT>` | `3` | How many times to run `codeint check` per repository |
| `--jobs <COUNT>` | `1` | How many repositories to evaluate in parallel |
| `--audit-sample-size <COUNT>` | `100` | How many Findings to sample per audit category |
| `--scratch-root <DIR>` | system temporary folder | Create the `codeint-eval-*` scratch folders under this folder |
| `--oracle <PLUGIN=PROGRAM>` | none | Use `PROGRAM` instead of the built-in native-parser oracle for one Language plugin |
| `--audit-verdicts <FILE>` | none | Read a reviewer's verdicts on the audit sample and report false positive rates |
| `--apply-verdicts-to <FILE>` | none | Apply `--audit-verdicts` to an existing `evaluation-summary.json` and rewrite the reports without re-measuring; the file must have the current `schema_version` |
| `--require-oracles` | off | Fail a repository whose Language plugin has an Oracle that is skipped, instead of reporting it as "not checked" |
| `--max-wall-seconds <SECONDS>` | none | Fail a repository whose median `codeint check` wall time is above `SECONDS`, or that has no wall time |
| `--max-rss-mib <MIB>` | none | Fail a repository whose peak resident memory is above `MIB` mebibytes, or that has no peak resident memory measurement |
| `--download-attempts <COUNT>` | `3` | Maximum attempts for each remote repository clone or oracle package download |
| `--download-retry-wait-ms <MS>` | `2000` | Base wait in milliseconds between failed download attempts (multiplied by the failed attempt number) |

## Rules

- Each repository is shallow-cloned at its pinned commit into a new folder under the system temporary folder, or under `--scratch-root`.
  The folder is named `codeint-eval-{process ID}-{random}`, where the process ID is the runner's own.
  The runner exits with code `2` when the scratch folder is inside any of three repositories: the codeint checkout that the binary was built from, the repository that holds the manifest, or the repository that holds the current folder.
  It locates the codeint checkout from the crate's compile-time location, so the manifest and the current folder cannot hide it.
  It deletes the folder when the repository is measured, also when the clone, the measurement, or the oracle fails.
- A run that SIGINT, SIGTERM, or a crash ends cannot delete its folders.
  At the start of every run, the runner sweeps the scratch root for `codeint-eval-{process ID}-*` folders whose process no longer runs, deletes them, and prints `codeint-eval: removed {count} stale scratch folders of ended runs`.
  Liveness comes from `ps -p` on Unix and `tasklist` on Windows; when that program cannot run, the folder stays.
  A folder whose process ID a later process reuses stays until that process ends.
  Folders with other names stay untouched.
- A repository fails when `codeint check` does not exit `0`, when its native-parser recall or precision is measured and misses the bar, or when it breaches a ceiling.
  A failed clone, a failed measurement, or a failed oracle is recorded as that repository's `error`.
- The runner times `codeint check --format json --all` `--runs` times and reports the median wall time.
  It reads peak resident memory (RSS) from `/usr/bin/time` (`-l` on macOS, `-v` elsewhere); without that program, peak RSS is absent.
- A repository's measured size bucket comes from its Production source lines, with the bands of [ADR 0035](../docs/adr/0035-stratified-100-repository-reference-panels.md).
  The `bucket` field of the manifest is the declared bucket; the report shows both.
- Each corpus entry names a public repository, its URL, and an exact 40-digit commit SHA.
  An entry may also set `dialect` to a Dialect accepted by that Language plugin, such as `"mssql"` for `sql`.
  The runner writes a temporary `codeint.json` dialect mapping inside the clone before measuring.
  It passes that Dialect when lowering files and reports SQL statement parse coverage under `## Statement parse coverage`.
  Never commit third-party source code; the manifest holds only references.
- [mssql.json](./mssql.json) pins a 5-repository public Microsoft SQL Server (T-SQL) slice across Small, Medium, and Large buckets.
  Run it with `cargo run --release --locked -p codeint-eval -- --manifest eval/mssql.json --output-dir /tmp/codeint-mssql-report`.

## Results

The Markdown report and `evaluation-summary.json` use the same three results for each fact, language, Dialect, and repository, and for the whole run.

| Result | Meaning | Fails the run |
| ------ | ------- | ------------- |
| `PASS` | An Oracle compared codeint with a trusted parser, and nothing failed | No |
| `FAIL` | A bar, a hand-written case, a ceiling, a clone, a measurement, or a required Oracle failed | Yes |
| `not checked` | Nothing failed, but no Oracle compared the result, so nothing proves it | No |

```json
{"language":"sql","dialect":"mssql","repositories":2,"oracle_status":"not_applicable","oracle_reason":null,"recall":null,"facts":{"functions":{"result":"not checked","reason":"no Oracle compares it","cases":{"passed":0,"total":0}}},"result":"not checked"}
```

- A language or Dialect without an Oracle is `not checked` unless something else fails.
- A language whose Oracle was skipped is `not checked`, and the `Oracle` column gives the reason.
  With `--require-oracles` it is `FAIL`.
- A Dialect has its own row, such as `sql (mssql Dialect)`.
- A language is `FAIL` when one of its repositories or facts fails, `PASS` when nothing fails and at least one fact passes, and `not checked` otherwise.
- The whole run is `FAIL` when a language or a case study fails, `PASS` when nothing fails and at least one language passes, and `not checked` otherwise.

### Facts

A fact is one kind of thing that a Language plugin reads from source: functions, decision points, or static imports.
The `### Facts` table of the report scores every fact on its own, so a common fact cannot hide a rare one ([ADR 0067](../docs/adr/0067-oracles-check-test-export-and-suppression-facts.md)).

```text
| python | decision points | 99.89% (814551/815429) | 99.99% (814551/814570) | 815429 | 1 of 1 pass | PASS |
| python | static imports | 50.00% (1/2) | 100.00% (1/1) | 2 | - | FAIL: below the bar in owner/name |
```

- Found is the recall, correct is the precision, and examples is the number of times the Oracle finds the fact in the pinned repositories.
- A fact fails when a repository is below 98% found or 98% correct on it, or when one of its hand-written cases fails.
- A fact with no example in the pinned repositories passes only when a passing hand-written case holds an example of it.
  Without such a case it is `not checked`.
- A fact that the Language plugin does not report, or that the Oracle does not send, is `not checked`, and the report gives the reason.
  A fact that the Oracle sends for some files only is `FAIL`, and the hand-written cases count as files here.
- A hand-written case counts as passed only when codeint and the Oracle both state the fact as expected.
- The runner prints every fact that fails or is not checked, such as `not checked python static imports: the Oracle does not send it`.

### Hand-written cases

`fact_cases` in the manifest holds small sources that codeint owns, with the facts that each one contains.
The runner reads each case with the Language plugin and with the Oracle, and the case fails when either one differs from the stated facts.

```json
{"language":"python","name":"a condition with a boolean operator","path":"both.py","source":["def g(a, b):","    if a and b:","        return 1"],"facts":{"functions":[[1,3,2]],"imports":[]}}
```

- `source` is a list of lines, and `facts` has the shape of an Oracle record.
  A case proves only the facts that it states; `functions` states functions and decision points together.
- Set `dialect` for a case of a Dialect.
  The manifest must pin a repository of the same language and Dialect.
- Write each case yourself; never copy one from another repository.

## Run it in CI

`.github/workflows/corpus-eval.yml` validates the 55-repository pinned CI corpus in `eval/corpus.json` (5 repositories per covered built-in Language plugin) on GitHub Actions.
It does not run `eval/panels.json` (1127 panel entries across 1118 unique repositories), which is run manually to calibrate Reference ranges and publish `docs/evaluation.md`.
It starts on every pull request, on a push to `main` that changes more than Markdown, `LICENSE`, or `llms.txt`, on a weekly schedule (Monday 03:17 UTC), and on manual dispatch.
On a pull request, the `changes` job runs `scripts/corpus-eval-changes.sh` to check whether the diff changes a Language plugin, a crate that Language plugins or the Evaluation suite use, a dependency, the toolchain, the corpus manifest, an Oracle, or the workflow.
Any other pull request skips the build and evaluation, and the `corpus-eval` check still passes.
A pull request run counts toward the 10-minute Feedback budget of the CI gate.
The workflow uses read-only permissions and no secrets, so pull requests from forks run safely.

- The `changes` job runs on pull requests only and decides whether `build` and `evaluate` run.
- The `build` job checks out the repository, installs `lld`, fetches crates (`cargo fetch --locked`), builds `codeint` and `codeint-eval` offline with `cargo build --release --locked --offline`, and shares both binaries as the `corpus-eval-binaries` artifact.
- The `evaluate` job is a matrix with one job per Language plugin.
  Each job downloads the binaries, installs only that language's oracle runtime at its minimum version (Python 3.12, Go 1.24, PHP 8.1, Dart 3.11, .NET 8.0, and `pwsh` 7.4 preinstalled on `ubuntu-24.04`), and runs `codeint-eval --language {language} --require-oracles --max-wall-seconds 30 --max-rss-mib 2048`.
- The `corpus-eval` job gathers `changes`, `build`, and `evaluate` into one check named `corpus-eval`.
  It passes when a pull request cleanly skips evaluation or when every language passes, and it fails when `changes`, `build`, or any language fails or is cancelled.
  Adding a new language to the matrix keeps the same `corpus-eval` check name, so the branch rules need no update.
- Every step in `corpus-eval` that downloads something makes up to 3 attempts, with a wait between them.
  `scripts/retry-download.sh` covers the Rust toolchain, the crates, and the apt packages.
  `.github/actions/setup-eval-runtime` covers the oracle runtimes.
  `codeint-eval` itself covers remote `git fetch`, `dart pub get`, and `dotnet restore`.
  When retries are exhausted, the job fails with a message naming what could not be downloaded.
  Failed oracle comparisons and compilation failures are never retried.
- A job fails on a non-zero `codeint check` exit code, an unexpected unparsable file, a fact below 98% found or 98% correct, a failing hand-written case, a skipped Oracle, or a ceiling breach.
- Each job writes `evaluation.md` to its step summary, then checks that no `codeint-eval-*` scratch folder remains, deletes the scratch root, and fails when one does.

The ceilings hold for every repository, on `ubuntu-24.04` runners.
They come from one local run of the pinned corpus, on an Apple-silicon Mac with `--runs 1`, so each has headroom for a slower runner:

| Measure | Highest measured (repository) | Ceiling |
| ------- | ----------------------------- | ------- |
| Median wall time | 5.34 s (`flutter/packages`, 434,544 Production lines) | 30 s |
| Peak resident memory | 983 MiB (`flutter/packages`) | 2,048 MiB |

The next slowest repository takes 1.06 s (`pgpartman/pg_partman`) and the next largest peak is 588 MiB (`timescale/timescaledb`).
Tighten the ceilings from the `evaluation.md` step summaries of real runner jobs once a few runs exist.

## Native-parser oracles

| Language plugin | Oracle | Runtime |
| --------------- | ------ | ------- |
| `python` | Standard library `ast` | `python3` 3.12 or newer |
| `go` | Standard library `go/parser` | `go` 1.24 or newer |
| `php` | `PhpToken::tokenize` with `TOKEN_PARSE` | `php` 8.1 or newer |
| `dart` | `package:analyzer` 14.5.0 | `dart` 3.11 or newer, and network access for `dart pub get` |
| `csharp` | Roslyn `Microsoft.CodeAnalysis.CSharp` 5.12.0 | `dotnet` 8.0 or newer, and network access for NuGet restore |
| `powershell` | PowerShell `System.Management.Automation.Language.Parser` | `pwsh` 7.4 or newer |

The Dart minimum is 3.11 because `analyzer` 14.5.0 requires it.
The newest `analyzer` that admits Dart 3.0 is 6.4.1; it fails with "Expected an identifier." on dot shorthands and null-aware list elements, so it would mark current Dart files as oracle-unparsable.

- The oracle sources live in [oracles/](./oracles/).
  The runner writes them into a scratch folder outside the checkout, and builds the Go, Dart, and C# oracles there.
  `dart pub get` uses a `PUB_CACHE` inside that scratch folder, and `dotnet build` uses `NUGET_PACKAGES` and `DOTNET_CLI_HOME` inside that scratch folder, so nothing outlives the run.
- The C# oracle lets Roslyn evaluate every `#if` and `#elif` condition that uses only `true`, `false`, and symbols the file defines or undefines outside any `#if`.
  It rewrites a condition that uses other build symbols, including symbols set inside an `#if`, to `true` when some value of those symbols makes Roslyn take the branch, and to `false` otherwise.
  It rewrites `#if 0` to `false` and an invalid condition to `true`, as the C# Language plugin reads them.
- When a runtime is missing or too old, or an oracle does not build, the language's recall status is `skipped` with the reason.
- Oracle comparison compares each file that the oracle parses with the codeint Language plugin's model of the same file:
  functions match by first and last line, decision points count up to the oracle's count per matched function, and static imports match by specifier.
  The Python oracle groups named from-imports by module and sorts original names, including names imported with an alias.
  Actual counts are tracked alongside expected and matched counts so both recall (`matched / expected`) and precision (`matched / actual`) are measured.
  With no expected item and no actual item there is nothing to score, and the report shows `-`.
  With no expected item and some actual items, precision is `0.0` and the fact fails.
  Functions that share a first and last line pair by decision points, highest first, so the order of the two lists never changes the score.
  The report shows each percentage cut off, not rounded, at two decimals, so a value below the bar never shows as the bar.
- The bar is 98% recall and 98% precision on each fact in each repository, with no file that the Oracle parses and codeint cannot.
  Files that the oracle cannot parse leave the recall counts and are listed as oracle-unparsable.
  An oracle parses the file bytes, so a file that is valid in its own encoding, such as a Python file with a `# -*- coding: latin-1 -*-` line, is parsed and then counted as unmeasured when `codeint` cannot read it as UTF-8.
  The Go and Dart parsers accept only UTF-8, so a file in another encoding is oracle-unparsable for them.
- A file that the oracle parses and codeint did not measure, such as a file that is not UTF-8 or that is over a limit, counts every oracle function, decision point, and import in it as a miss.
  The report lists these files as unmeasured.
- The measured files are the tracked regular files of the clone, the same files that `codeint` keeps from its Git listing; the report of `codeint check` names no files to read them from.
  A tracked symlink, a submodule, or any other tracked source file that `codeint` does not measure is still sent to the oracle, then counted as unmeasured and left out of the audit sample.

An oracle program receives one argument: a file that lists repository-relative paths, each ended by a NUL byte, so a path with a newline survives.
It runs in the root of the clone and prints one JSON line per path:

```json
{"path":"app/calc.py","functions":[[4,8,2]],"imports":["os"]}
{"path":"app/broken.py","error":"invalid syntax"}
```

Each function is `[first line, last line, decision points]`.
An Oracle that finds none of a fact sends an empty list, such as `"imports":[]`.
An Oracle that leaves the key out does not send that fact, so the fact is `not checked`.

## Audit sample and verdicts

- The runner samples up to `--audit-sample-size` Findings in each of three categories: Source sets, Flagged lines, and Orphan files.
- Each candidate records its Language plugin and repository identity so drawing stratifies round-robin across participating languages and repositories instead of drawing from one flat pool.
  The seed comes from the sorted pinned commits, so the same corpus always yields the same sample.
  When more than one repository contributes to a category, each repository is capped at `min(ceil(size / unique_repositories), 5)` items (with `MAX_ITEMS_PER_REPOSITORY = 5`) so one large repository cannot dominate the sample.
  Single-repository runs draw up to `--audit-sample-size` items without the multi-repository cap.
- Source set items use the Language plugin's Source set with the core Generated and Vendored rules; Framework profile paths are not applied.
- The audit sample is a list of items for a reviewer to judge, not a verdict.
  The committed verdicts in [../docs/evaluation-audit.json](../docs/evaluation-audit.json) come from an agent review, so the report labels the rates agent-reviewed.
- `--audit-verdicts` reads a file of this shape:

```json
{"reviewer":"agent","verdicts":[{"category":"flagged_lines","item":"owner/name src/a.py:12 rule","verdict":"correct","note":"The line matches the rule."}]}
```

- Each `verdict` is `correct` or `false_positive`.
  Verdict ingestion rejects duplicate `(category, item)` keys and any verdict whose `note` is empty or has fewer than 12 non-whitespace characters.
  It also rejects mass-duplicated boilerplate notes within a category (case- and whitespace-normalized): more than 4 identical notes, 3 or more identical notes exceeding 25% of a category with at least 3 verdicts, or fewer than 75% distinct notes in a category with at least 4 verdicts.
  The report counts, per category, the sampled items, the reviewed items, the false positives, and the rate over the reviewed items.
  A verdict whose item is no longer in the sample is ignored, and a sampled item without a verdict counts as not reviewed.

## Reference range panels

```sh
cargo run --release --locked -p codeint-eval -- --manifest eval/panels.json --output-dir docs --audit-verdicts docs/evaluation-audit.json
```

- [panels.json](./panels.json) pins the stratified panels of [ADR 0035](../docs/adr/0035-stratified-100-repository-reference-panels.md): 1127 panel entries across 1118 unique repositories, with up to 100 repositories per base **Language plugin** (30 Small, 40 Medium, 30 Large) and up to 50 per calibrated **Framework profile** (15 Small, 20 Medium, 15 Large), sampled round-robin across three star bands with a `200+`-star quality floor.
  An entry with a `panel` field belongs to that Framework profile's panel, and the same repository may join several panels or base languages.
- [panel-selection.json](./panel-selection.json) is the selection log: every selected repository with its stars, star band, Production lines, and shape, and every skipped candidate with the reason.
  It also logs exhausted candidate walks that fall below the [ADR 0035](../docs/adr/0035-stratified-100-repository-reference-panels.md) `30`-repository minimum (such as `batch`, which yielded `29` qualifying repositories out of `232` `200+`-star candidates and is therefore omitted from `eval/panels.json`).
- The report prints the mean, median, standard deviation, 10th and 90th percentile (linear interpolation), lowest, and highest of each calibrated Metric (`Erosion`, `Cognitive complexity`, `Duplication`, `Verbosity`, and `Import cycles`) per panel, with the Metric version of each reading.
  The 10th and 90th percentiles become the Reference range of the Language plugin or Framework profile, rounded to three decimals.
- `case_studies` in the manifest pins before and after commits of a public repository.
  The runner measures both commits once and reports the Production Metric ratios, never source.
  It skips case studies when `--language` or `--repository` narrows the run.
- Regenerate the affected Reference ranges and the published report whenever a calibrated Metric version changes.
  Regenerate all Reference ranges before a major release.

For a partial recalibration:

1. Run the evaluator with the pinned panel manifest, the measured binary's commit (`--binary-commit`), and a scratch `--output-dir`.
   Repeat `--language` for every language with a range for the affected Metric, including languages with calibrated Framework profiles.
2. Match each fresh reading to its published entry by name, language, panel, and commit.
   Verify that every affected panel entry has a reading at the new Metric version and that its CLI measurement completed successfully.
3. In a copy of the published summary, replace that Metric's repository readings, distributions, and version.
   Record the actual run date, binary version, and commit in that Metric's `metric_calibrations` entry.
   Keep other Metrics and historical oracle, audit, and performance data as published.
   Record any calibration caveats in the optional `note` field of the Metric's calibration entry.
4. Regenerate the Markdown with `--apply-verdicts-to <merged-summary> --audit-verdicts docs/evaluation-audit.json --output-dir <scratch-dir>`.
   Review the resulting Reference range table and publish the merged summary and rendered report together.
