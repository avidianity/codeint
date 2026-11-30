# finding-id-lock

**Invariant**:
Every built-in Metric's Finding IDs stay stable on unchanged code unless that Metric increments its `metric_version` per [ADR 0023](../adr/0023-metric-versioning.md).

**Implemented by**:
Two checks enforce this invariant together:

1. The integration test `crates/cli/tests/integration/finding_id_stability.rs` runs `codeint check --format json --all` on the multi-language fixtures in `crates/cli/tests/fixtures/finding-id-stability.json` covering every built-in Language plugin and every built-in Metric across Production, Test, and Dependency sections, and compares each Metric's `metric_version` and sorted Finding IDs against `crates/cli/tests/snapshots/finding-id-stability.json`.
2. `cargo xtask finding-id-lock --staged` (or `--base {ref}`) compares the base and changed copies of `crates/cli/tests/snapshots/finding-id-stability.json`.
   It rejects any Finding ID change on an unchanged fixture suite whose `metric_version` did not increment, any `metric_version` decrease, any deleted suite or Metric entry, and any mutation of an existing suite's `input_hash` (new fixture coverage belongs in a new appended suite).

**Runs in**:

- Integration test: `cargo test` (`rust` CI job) and `cargo xtask affected-tests`.
- Snapshot lock guard: Git pre-commit hook (`cargo xtask hook`) and CI `repository` job (`cargo xtask finding-id-lock --base "$BASE"`).

**Error text**:

```text
suite "{suite}" Metric "{metric}": Finding IDs changed while metric_version stayed {version} (added: [...], removed: [...]); bump its version in crates/model/src/metric.rs per ADR 0023 before refreshing tests/snapshots/finding-id-stability.json
crates/cli/tests/snapshots/finding-id-stability.json changed Finding IDs for {suite}/{metric} on an unchanged fixture without bumping metric_version (still {version}); bump its version in crates/model/src/metric.rs per ADR 0023.
crates/cli/tests/snapshots/finding-id-stability.json changed input_hash of existing suite "{suite}" ({base} -> {head}); existing stability suites are append-only, so add a new suite to extend fixture coverage without disabling the lock.
```
