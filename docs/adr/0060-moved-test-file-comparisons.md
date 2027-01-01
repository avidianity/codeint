---
status: accepted
---

# Moved Test file comparisons with renamed modules

This decision amends [ADR 0057](./0057-accepted-test-removals.md) and resolves issue #944.

## Context

[ADR 0057](./0057-accepted-test-removals.md) kept the 0.14.0 rule that excuses deleting a Test file whenever its imported Production modules leave their old paths.
That rule treated a renamed Production module as deleted.
A change could rename a Production module and its Test file together while removing test cases or assertions, or rename the module and delete its Test file, and pass `weakened_tests` with no Finding.
A narrow check that treated only byte-identical module renames as surviving still left a gap: editing one line in the renamed module excused both deleting its Test file and trimming its moved Test file below the rename similarity threshold.

## Decision

**Amend [ADR 0057](./0057-accepted-test-removals.md) so `weakened_tests` compares a moved Test file against its old version when its modules leave their paths, and never excuses a deleted or unpaired Test file whose imported Production module was renamed.**

- When a Test file moves to another Test Source set path while its imported Production modules leave their old paths, and Git rename detection pairs the old and new Test file at `--rename-threshold` (`50` by default), codeint compares the new Test file against the old Test file.
  Moving the Test file without removing test cases or assertions passes.
  Removing test cases or assertions reports the exact removed counts on the new path.
- When Git rename detection pairs a deleted Production module with a new path (exact or edited above `--rename-threshold`), codeint treats that Production module as renamed rather than deleted.
  Deleting its Test file, moving its Test file out of the Test Source set, or trimming its moved Test file below `--rename-threshold` therefore reports a deleted Test file Finding on the old path.
- Deleting a Production module that Git rename detection does not pair with any surviving file still excuses deleting its Test file.
- Moving a Test file whose imported Production modules stay at their old paths still counts as a deleted Test file, as in [ADR 0057](./0057-accepted-test-removals.md), and requires an `accepted_test_removals` entry.

## Considered options

- **Keep excusing every Test file whose imported Production modules leave their paths.**
  Rejected: renaming a module and its Test file, or renaming a module and deleting its Test file, let a change strip an entire test suite with no Finding.
- **Treat only byte-identical Production module renames as surviving.**
  Rejected: editing one line in the renamed module bypassed the check whenever the Test file was deleted or trimmed below `--rename-threshold`, so removing more tests passed while removing one test failed.
- **Require an `accepted_test_removals` entry for every moved Test file, including plain module renames.**
  Rejected: renaming a module or Rust crate folder together with its intact Test file removes no tests, and flagging intact renames creates noise on routine refactors.

## Consequences

- Renaming a Production module (unchanged or edited) together with its intact Test file still passes `codeint diff` with no `accepted_test_removals` entry.
- Removing test cases or assertions during a module-and-test rename is reported, whether the Test file stays above `--rename-threshold` (reported as removed cases or assertions on the new path) or drops below it (reported as a deleted Test file on the old path).
- Deleting a Test file when its Production module is renamed (unchanged or edited above `--rename-threshold`) is reported as a deleted Test file.
- Deleting a Production module and its Test file beside a new module whose text is similar enough to pair at `--rename-threshold` now requires an `accepted_test_removals` entry.
- Pairing renamed modules and moved Test files depends on `--rename-threshold`; disabling rename detection (`--rename-threshold 0`), raising it to `100` on edited files, or rewriting a renamed module below the threshold causes codeint to treat the module as deleted.
