---
status: accepted
---

# The oracles run on pull requests and block a merge

The Owner decided this on 2027-01-02.

## Context

The `corpus-eval` workflow compares each Language plugin with its oracle on the pinned repositories.
It runs after a merge to `main`, weekly, and by hand.
A change that breaks a Language plugin is therefore in `main` before an oracle reads it.

On 2026-12-14 the workflow failed 26 times in a row on `main`, from 00:43 to 08:58 UTC, while work kept merging.
Two of those runs were opened, and both failed on the memory ceiling for `flutter/packages`, not on accuracy.
A later run that day failed because a package server refused a download.

The last run took 7 minutes 34 seconds.
The slowest check on the latest merged pull request took 10 minutes 34 seconds.

## Decision

**A pull request that can change what an oracle measures runs the `corpus-eval` workflow, and a failure blocks the merge.**

1. It runs when a pull request changes a Language plugin, a crate that Language plugins or the Evaluation suite use, a dependency, the toolchain, the corpus manifest, an oracle, or the workflow.
   Other pull requests skip it, and the skip counts as a pass.
2. One required check named `corpus-eval` gathers every language, so a new language needs no change to the branch rules.
3. Every download in the workflow retries before it fails.
4. The runs on `main` and the weekly run stay.

## Considered options

- **Keep the run after the merge.**
  Rejected: a failure on `main` did not stop further merges.
- **Run it on a pull request without blocking.**
  Rejected: a red check that nobody must act on has the same result.
- **Run it on every pull request.**
  Rejected: a documentation change cannot change a measurement.

## Consequences

- The Owner must add `corpus-eval` to the required checks in the branch rules, because the repository files cannot do it.
- A new oracle adds time to a pull request, so languages keep running side by side.
- An outage that outlasts the retries blocks a merge until a rerun passes.
- This closes the gap that [ADR 0067](./0067-oracles-check-test-export-and-suppression-facts.md) describes.
