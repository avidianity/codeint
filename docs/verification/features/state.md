# Feature map: `codeint state`

Verifies `codeint state check <base-ref>` governance rules for `.codeint/ratchet.json` and `.codeint/baseline.json`, including first-time adoption, tightening, Baseline deletion, Metric version upgrades, Ratchet weakening detection, Baseline addition detection, rename-aware matching, `--head`, `--output`, and exit code 2 operational errors.
See [codeint state](../../reference.md#codeint-state) for the command specification.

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
| `first_time_adoption` | Base commit has no state files; head adds `.codeint/ratchet.json` and `.codeint/baseline.json` | `0` | JSON reports `passed: true` and `violations: []` conforming to `schema/reports/state-check.schema.json` |
| `tighten_and_upgrade` | Head lowers Ratchet ceilings, removes Baseline Findings, deletes `.codeint/baseline.json`, or upgrades Metric versions | `0` | Report prints `state check: PASS` in text and `passed: true` in JSON and TOON |
| `ratchet_weakening` | Head raises a Ratchet ceiling, drops a Ratchet entry, or deletes `.codeint/ratchet.json` at the same Metric version | `1` | Report lists `ratchet_ceiling_raised`, `ratchet_entry_removed`, or `ratchet_file_deleted` violations |
| `baseline_additions` | Head adds new or swapped Baseline Findings at the same Metric version | `1` | Report lists `baseline_findings_added` with `base_count`, `head_count`, `added_count`, `added_ids`, and `metric_version` |
| `rename_matching` | Source file is renamed (`git mv`) after real `codeint baseline update` and `.codeint/baseline.json` is refreshed with `codeint baseline update --reset`; run with default `--rename-threshold 50` and `--rename-threshold 0` | `0` then `1` | Passes with `--rename-threshold 50` via `body` and remapped `paths` without parsing source files, and fails with `--rename-threshold 0` |
| `head_and_output` | Compare two commits with `--head <ref> --output <file>` while working tree has weakened state | `0` | Writes valid JSON to `<file>`, leaves stdout empty, and sets `head.kind == "commit"` |
| `operational_errors` | Unknown ref, non-Git directory, invalid state JSON, invalid `codeint.json`, or `--rename-threshold 101` | `2` | Standard error prints the error and an actionable remedy |

## Drive and Assert

```sh
docs/verification/verify.sh drive "$RUN_DIR" state
docs/verification/verify.sh assert "$RUN_DIR" state
```

The CLI integration suite also exercises every state-check edge case:

```sh
cargo test --locked -p codeint-cli --test integration state_check::
```

## Evidence and Cleanup

Evidence files are stored under `$EVIDENCE_DIR/state/` and `$EVIDENCE_DIR/verdict.json`.
Clean up the isolated run workspace while keeping evidence:

```sh
docs/verification/verify.sh cleanup "$RUN_DIR"
```
