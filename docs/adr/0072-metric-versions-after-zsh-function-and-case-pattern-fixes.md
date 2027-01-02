---
status: accepted
---

# Metric versions after zsh function and case pattern fixes

## Context

Ticket [#991](https://github.com/avidianity/codeint/issues/991) changes two things that the Shell Language plugin reads from unchanged code:

- A zsh function without a name, such as `() { echo "$1"; } hello`, is now its own Function.
  Before, its code belonged to the function around it or to `<script>`.
- A group in a `case` pattern, such as `(\(|\))*)` or `@(dis|en)able)`, is now part of one pattern.
  Before, the group ended the pattern early, so words of the pattern were read as commands, and `((a|b))` was read as arithmetic.

The same repositories were measured before and after the change.
In a small zsh repository that uses both forms, eleven Metrics changed a ratio or a Finding ID.
Erosion, Cognitive complexity, Duplication, and Hazards also changed in Oh My Zsh or bash-completion.

## Decision

Increment each affected Metric version once for the release, following [ADR 0023](./0023-metric-versioning.md) and [ADR 0044](./0044-metric-versions-after-resolution-and-rule-fixes.md).

| Metric | Previous version | New version | Cause |
| ------ | ---------------- | ----------- | ----- |
| Erosion | 4 | 5 | Functions and decision points |
| Cognitive complexity | 4 | 5 | Functions and decision points |
| Duplication | 4 | 5 | Pattern tokens |
| Verbosity | 5 | 6 | Commands after a grouped pattern |
| Test gap | 2 | 3 | Functions |
| Function size | 1 | 2 | Functions |
| Hazards | 4 | 5 | Commands in and after a grouped pattern |
| Policies | 1 | 2 | A banned call name in front of a pattern group |
| Unlisted binaries | 1 | 2 | Commands after a grouped pattern |
| CRAP | 1 | 2 | Functions |
| Mutation gap | 1 | 2 | Functions |

`CoreReferenceRanges` keeps the versions that `docs/evaluation-summary.json` records, because no panel was measured with the new versions.
Until Ticket [#1054](https://github.com/avidianity/codeint/issues/1054) measures the ranges again, reports say that the built-in Reference ranges of Erosion, Cognitive complexity, Duplication, and Verbosity are not shown.
`PENDING_RECALIBRATION_ISSUE_1054` in `wit_lockstep.rs` holds this exception, and a change to either version fails its test.

## Considered options

- Raise only Erosion and Cognitive complexity.
  Rejected because the other nine Metrics also change on unchanged code.
- Give the present ranges the new versions, as ADR 0044 did.
  Rejected because the evaluation record would then claim a measurement that nobody made.
- Keep a nameless function inside the code around it.
  Rejected because zsh gives it its own arguments and local scope, and runs it as a function.

## Consequences

Refresh Baseline and Ratchet entries for the affected Metrics when upgrading from v0.16.0.
Commit-measurement caches invalidate automatically.
The `zsh_nameless_functions` suite locks the Finding IDs, and the existing suites keep theirs.
A later fix in the same release does not raise these versions again.
