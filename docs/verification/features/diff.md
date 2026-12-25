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

## Tests deleted with the code they tested

The CLI integration tests cover the following states in temporary Git repositories:

| State | Expected exit | Expected visible result |
| ----- | ------------- | ----------------------- |
| Delete an export together with the only test case that used it | `0` | No `weakened_tests` Finding; `excused_test_removals` names the deleted export in every format |
| Delete an export behind a barrel together with its Test file | `0` | `excused_test_removals` names the declaring file, not the barrel |
| Rename, move, or hide the export and delete its test case | `1` | The `weakened_tests` Finding stays |
| Delete a test case that reached anything codeint cannot prove deleted: a kept export, a helper, a hook, a side-effect import, the network, a browser page, or a process | `1` | The `weakened_tests` Finding stays |
| Delete a wrapper whose inner function stays, and its test case | `1` | The `weakened_tests` Finding stays and says why |
| Excuse a removal while another Production file gains code | `0` | `code_added_elsewhere` names the file |
| Delete one assertion that used a kept export and one that used a deleted export | `1` | The Finding counts one assertion and says `1 excused` |

```sh
cargo test --locked -p codeint --test integration deleted_code_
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
