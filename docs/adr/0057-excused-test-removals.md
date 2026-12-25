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
A first version listed the shapes of code that stays and excused the rest.
A review found many shapes that the list missed: wrappers, renamed bodies, side-effect imports, browser pages, and more.

## Decision

**A removed test case or assertion is excused only when the Language plugin proves that everything it exercised is deleted in the same change.**

- The proof is a list of what is allowed, not of what is forbidden.
  Every name that the test reads must be a local name, a test primitive, a side-effect-free JavaScript built-in, or an import of a deleted export.
- The proof follows the deleted code as well: everything that a deleted export used must also be deleted.
- A module that keeps existing may only lose code.
- Everything else leaves the Finding in place, and the Finding says why.
- The proof lives behind `ProjectPolicy::deleted_export_analysis`, because imports, exports, and test syntax are rules of one language family.
  The core only counts, subtracts, and reports.
- `codeint diff` reports each excused removal with the deleted exports under `excused_test_removals`, and the Production files that gained code under `code_added_elsewhere`.
  Neither is a Finding, so neither fails a run.
- For TypeScript and JavaScript, the proof replaces the earlier rule for whole deleted Test files.
  The earlier rule stays for the other languages.

## Considered options

- **List the shapes of code that stays, and excuse the rest.**
  Rejected: each missed shape hides a weakened test.
- **Excuse a removal when any export it used is deleted.**
  Rejected: a change could delete one small export and drop the tests of everything used next to it.
- **Report excused removals as Findings with a lower severity.**
  Rejected: Findings under `weakened_tests` fail a run by default, and the Regression limit has no severity.

## Consequences

- Dead code that depends on nothing else, and its tests, can leave in one change without an exception in the configuration.
- Many honest deletions stay Findings.
  Examples are code that used a package or a kept helper, a test with setup code or mocks, a component, and a module that gains code in the same change.
- Deleting a TypeScript or JavaScript module together with its whole Test file is now a Finding when the proof fails; earlier versions excused it.
- The proof compares code, not behavior.
  It cannot see code that moved and was also rewritten, inlined into a larger function, reshaped, or moved to another language.
  It also cannot see a copy that existed before the change, so copying in one change and deleting in the next is excused.
  `code_added_elsewhere` points a reviewer at the first group; nothing points at the second.
  It also does not read the global setup files of a test runner, so it misses methods that they add to JavaScript built-ins.
- Languages other than TypeScript and JavaScript keep the Finding when a Test file stays, until their plugin implements the analysis.
