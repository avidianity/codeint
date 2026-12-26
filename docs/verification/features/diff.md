# Feature map: `codeint diff`

Verifies comparison against a base Git ref, `--head`, `--rename-threshold`, Regression detection, per-file Regression limits (`regression_limits.per_file`), new-file Budgets (`new_file_budgets`), result cache reuse, and operational errors.
See [codeint diff](../../reference.md#codeint-diff), [Regression limits](../../reference.md#regression-limits), and [New-file Budgets](../../reference.md#new-file-budgets) for the command specification.

## Preconditions

Run Launch and Doctor from [docs/verification/README.md](../README.md):

```sh
export CODEINT_VERIFY_OWNER="$(id -un):$$"
eval "$(docs/verification/verify.sh launch)"
docs/verification/verify.sh doctor "$RUN_DIR"
```

## States covered

| Case | State | Expected exit | Expected visible result and authoritative effect |
| ---- | ----- | ------------- | ------------------------------------------------ |
| `no_regression_1` | `main --head feature --format json` | `0` | Valid JSON comparison with no `regressions`; populates `CODEINT_CACHE_DIR` |
| `no_regression_2` | Repeat `main --head feature --format json` | `0` | Identical JSON output served with cache populated |
| `no_regression_md` | `--format markdown --output` | `0` | Writes non-empty `diff.md` |
| `no_regression_text` | `main --head feature --format text` | `0` | Monochrome text report starts with `codeint diff: PASS` and contains no ANSI escape sequences |
| `regression_json` | Working tree adds eroded `src/route.ts` | `1` | Full JSON report lists `regressions`; standard error names the Regression |
| `regression_text` | Working tree adds eroded `src/route.ts`, `codeint.json` sets `"format": "text"` | `1` | Default `codeint diff main` inherits `text`, starts with `codeint diff: FAIL`, and lists `src/route.ts` |
| `regression_sarif` | Regression with `--format sarif --output` | `1` | Writes SARIF `2.1.0` `diff.sarif` containing the new Finding |
| `per_file_regression` | `regression_limits.per_file: true` while `src/parse.ts` improves and `src/sign.ts` adds an eroded function | `1` | Full JSON report lists a per-file Regression for `src/sign.ts` in `erosion`; standard error names `file src/sign.ts regressed` |
| `per_file_clean` | `regression_limits.per_file: true` comparing `main --head feature` where no modified file regresses | `0` | Valid JSON comparison with no `regressions` |
| `new_file_budget_fail` | `new_file_budgets.production.erosion: 0` with a new eroded file `src/added.ts` | `1` | JSON report lists `over_new_file_budget` for `production` `erosion`; SARIF includes `newFileBudgetFailures`; standard error names the new-file Budget failure |
| `new_file_budget_clean` | `new_file_budgets.production.erosion: 0` modifying only an existing file with no new files added | `0` | Valid JSON comparison with no `over_new_file_budget` |
| `new_file_budget_invalid` | `new_file_budgets.test.orphan_files: 0` (allowed under `production` only) | `2` | Standard error rejects `orphan_files` under `new_file_budgets.test` |
| `rename_default_pass` | Eroded `src/legacy.ts` moved to `src/moved.ts` with `new_file_budgets.production.erosion: 0` at default `--rename-threshold 50` | `0` | JSON reports `new: []`, `resolved: []`, `unchanged >= 1`, and no `over_new_file_budget` or `regressions` |
| `rename_disabled_fail` | Same moved file with `--rename-threshold 0` | `1` | JSON reports `over_new_file_budget` for `production` `erosion`, `src/moved.ts` in `new`, and `src/legacy.ts` in `resolved` |
| `bad_ref` | Unknown base ref `no-such-branch` | `2` | Standard error reports the unknown ref |
| `unborn_head` | Empty repository with unborn `HEAD` | `2` | Standard error reports the missing ref |

## Test gap new-file Budget

The CLI integration tests cover the following states in temporary Git repositories:

| State | Expected exit | Expected visible result |
| ----- | ------------- | ----------------------- |
| Add an uncovered Production Function with a zero Test gap Budget | `1` | JSON lists a `production.test_gap` new-file Budget failure with ratio `1` |
| Give the new Function full coverage in the working-tree report | `0` | JSON shows no new-file Budget failure |
| Compare a head ref whose committed report shows the Function is uncovered | `1` | JSON shows ratio `1` even when the local report shows full coverage |
| Compare a head ref that lacks the configured report | `2` | Standard error names the missing path |
| Edit only existing files | `0` | JSON shows no new-file Budget failure |
| Add a Production Function in a language with no applicable report | `2` | Standard error names `new_file_budgets.production.test_gap` |

```sh
cargo test --locked -p codeint --test integration test_gap::diff_
```

## Accepted test removals

The CLI integration tests cover the following states in temporary Git repositories:

| State | Expected exit | Expected visible result |
| ----- | ------------- | ----------------------- |
| Remove one test case and its assertion with no entry | `1` | JSON lists both removals under `diff_checks.weakened_tests` |
| Add an entry with the exact counts in the same change | `0` | Every format lists the path, counts, and reason |
| Add an entry with other counts | `1` | Both Findings stay, and the entry is under `unmatched_test_removals` |
| Repeat the removal when the base already has the entry | `1` | Both Findings stay |
| Delete a Test file that holds only `it.each`, `test.each`, or `test.concurrent` | `1` | JSON lists the deleted test case |
| Add `only` to a case in any call form, such as `it.only.each([1])` or `it.only<object>` | `1` | JSON lists `Added focus marker` with `.only` once |
| Replace a test case with a form that does not run, such as `it('a', { skip: true }, fn)`, `it.each([])('a', fn)`, or `it('a')` | `1` | JSON lists the removed test case |
| Add the option `{ only: true }` to a case or a group, also to `describe.skipIf(slow)('g', fn)` | `1` | JSON lists `Added focus marker` |
| Delete a Test file whose only case has its function in an object or a later call, such as `test('a', { 'returns one': fn })` or `test('a').with(rows).run(fn)` | `1` | JSON lists the deleted test case |
| Move a Test file while its modules stay, in any form | `1` | One Finding names the old path with its test cases and assertions, and only an entry with both counts accepts it |
| Move a Test file together with its modules, or delete both | `0` | No Finding, and an entry for the old path is under `unmatched_test_removals` |
| Change only the reason of an entry that the base already has | `1` | Both Findings stay |
| Run `codeint report --check-run` on a report with a used entry | `0` | The title counts the accepted removal, and the summary lists the entry |
| Run `codeint report` with `--check-run` or `--format markdown` on a report with a reason of 66,000 characters, 900 other Findings, 400 gate failures, 400 broken manifests, or one broken manifest with a line of 70,000 characters | `0` | The summary and the first 60,000 characters of the Markdown list every entry |
| Run `codeint report --check-run` on a report with HTML or a `$...$` formula in the reason or the path of an entry, also after 80 backticks | `0` | The summary shows it as text, and every later entry, gate failure, and Finding stays visible |
| Add an entry whose reason has no letter or digit | `2` | Standard error names `diff_checks.accepted_test_removals[0].reason` |

```sh
cargo test --locked -p codeint --test integration -- accepted_test_removals moved_test_files test_call_forms
```

## Drive and Assert

```sh
docs/verification/verify.sh drive "$RUN_DIR" diff
docs/verification/verify.sh assert "$RUN_DIR" diff
```

Assert checks that `CODEINT_CACHE_DIR` holds at least one cache file and that `FIXTURE_REPO` has empty `git status --porcelain` and unchanged `HEAD`.

## Evidence and Cleanup

Evidence files are stored under `$EVIDENCE_DIR/diff/` and `$EVIDENCE_DIR/verdict.json`.
Clean up the isolated run workspace while keeping evidence:

```sh
docs/verification/verify.sh cleanup "$RUN_DIR"
```
