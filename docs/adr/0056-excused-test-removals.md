---
status: accepted
---

# Excused test removals

Issue #938 asked for this behavior; the change that closes it records the decision.

## Context

The `weakened_tests` Diff check counts test cases and assertions on both sides of a change.
It reported a removed test case even when the change deleted the code that the case tested, so removing dead code failed `codeint diff`.
An earlier rule excused a whole deleted Test file when every Production module it tested was deleted, but it did not see one export of a file, or a barrel.

An excuse is also a way to hide a weakened test, so it needs proof.

## Decision

**A removed test case or assertion is excused only when the Language plugin proves that every repository export it used is deleted in the same change.**

- The proof lives behind `ProjectPolicy::deleted_export_analysis`, because imports, exports, and test syntax are rules of one language family.
  The core only counts, subtracts, and reports.
- Everything that the plugin cannot prove leaves the Finding in place.
- An export counts as kept when its name, its file, or similar code appears elsewhere in the change, or when its module gains any other export.
- `codeint diff` reports each excused removal with the deleted exports under `excused_test_removals`.
  The rows are not Findings, so they never fail a run.
- The rule for whole deleted Test files stays for every language.
  For TypeScript and JavaScript it no longer applies when the tested export is found elsewhere in the change.

## Considered options

- **Excuse a removal when any export it used is deleted.**
  Rejected: a change could delete one small export and drop the tests of everything used next to it.
- **Match deleted exports by name only.**
  Rejected: a rename would then excuse the removal of a test that still has code to test.
- **Report excused removals as Findings with a lower severity.**
  Rejected: Findings under `weakened_tests` fail a run by default, and the Regression limit has no severity.

## Consequences

- Dead code and its tests can leave in one change without an exception in the configuration.
- Languages other than TypeScript and JavaScript keep the Finding when a Test file stays, until their plugin implements the analysis.
- An export that is moved, renamed, and also rewritten cannot be told apart from a deletion, so the report names the deleted exports for a reviewer.
- Some honest deletions stay Findings, such as a deletion in a module that gains a new export in the same change.
