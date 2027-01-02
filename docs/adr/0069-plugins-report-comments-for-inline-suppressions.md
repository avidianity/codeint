---
status: accepted
---

# Language plugins report comments, and only a comment can hold an Inline suppression

The Owner decided this on 2027-01-02.

## Context

One reader in `crates/model/src/suppressions.rs` finds `codeint-ignore-next-line` and `codeint-ignore-file` for every language.
It guesses where comments are from a table of comment and quote styles for each file extension.
It therefore breaks the rule of [ADR 0062](./0062-source-facts-from-tokens-or-trees.md).

On 2027-01-02 it read 48 hand-written cases, which were chosen to break it:

- It obeyed text that is not a comment in 14 of 23 cases, in Shell, SQL, PHP, PowerShell, Batch, CSS, TSX, and Vue.
- It missed a real comment in 2 of 25 cases, in TSX and Vue, where a backtick in page text hides the comments after it.

In one case, help text inside a Shell here-document hid a real `unchecked-cd` Finding in codeint 0.15.0.
The cases do not show how often this happens in real repositories.

## Decision

**A Language plugin reports the comments of each file, and codeint reads Inline suppressions only from those comments.**

1. `codeint:plugin@0.8.0` carries each comment with its first line, its last line, and its text.
   As with the facts of [ADR 0066](./0066-plugins-report-test-export-and-suppression-facts.md), a Language plugin states whether it reports comments.
2. The core keeps one parser for the words inside a comment, so the suppression syntax stays the same in every language.
3. Every built-in Language plugin reports comments, and the core no longer guesses them for its files.
4. For an external Language plugin that does not report comments, codeint keeps the old reader and prints a notice that names the plugin.
   This is the one exception to ADR 0062, and it ends when the host stops accepting contracts older than 0.8.0.
5. The oracles check comments at the 98% bars of [ADR 0067](./0067-oracles-check-test-export-and-suppression-facts.md).
   Unlike those facts, a language has no gap while it waits: it keeps the old reader until its comments pass.

## Considered options

- **Repair the shared reader.**
  Rejected: it would grow into a second lexer for every language.
- **Turn Inline suppressions off for older external plugins.**
  Rejected: hidden Findings would return and fail checks for users who changed nothing.

## Consequences

- Some hidden Findings return after the upgrade, because text that is not a comment stops hiding them.
  Some real comments start to work.
  The release notes must say both.
- The old reader stays in the code until the last older contract is dropped.
- Comment text crosses the plugin boundary, which the contract did not allow for tokens, so reports must still never print it beyond the reason of a suppression.
