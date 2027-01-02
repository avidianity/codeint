---
status: accepted
---

# Every fact about source code comes from tokens or a syntax tree

The Owner decided this on 2027-01-02, after an audit of how each built-in Language plugin and the core read source code.

## Context

Every built-in Language plugin reads source through a parser crate or a hand-written lexer.
Some checks still search source text for words, and the audit reproduced wrong results from them:

- `weakened_tests` reports Laravel `->skip(5)` as an added skip marker, and misses C# `[Fact(DisplayName = "a", Skip = "flaky")]`.
- `banned_exports` reports text inside JSX and inside a PHP heredoc, and misses Python `__all__ +=`.
- The JavaScript tool config reader counts every string as a dependency, so `const message = "unused"` hides an unused `eslint-plugin-unused`.

The lexers that the Evaluation suite compares with a native parser score 99.41% or better in [evaluation.md](../evaluation.md), although PowerShell fails the bar on two files that it cannot parse.

## Decision

**Every fact that codeint reports about source code comes from the tokens or the syntax tree of that language.**

1. Searching source text for words or patterns is not allowed, in a Language plugin or in the core.
2. A hand-written lexer is allowed only while an automated check compares it with a trusted parser of that language.
3. A rule that needs language knowledge lives in the Language plugin, as [ADR 0002](./0002-plugins-as-wasm-components.md) says.

## Considered options

- **A full syntax tree for every language.**
  Rejected: it replaces lexers that measure 99.41% or better against native parsers with parser crates that are less proven here.
- **Keep text matching and fix each wrong result.**
  Rejected: each fix covers one spelling, and the next spelling is wrong again.

## Consequences

- `weakened_tests` and the other source checks of `codeint diff`, `banned_exports`, and the JavaScript tool config reader need a new source of facts.
- [ADR 0029](./0029-hand-written-lexers.md) still holds for the lexers that have a native-parser check.
- A change that alters Finding IDs on unchanged code increments the Metric version, as [ADR 0023](./0023-metric-versioning.md) says.
