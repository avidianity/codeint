---
status: accepted
---

# Language plugins report test, export, and suppression facts

The Owner decided this on 2027-01-02.

## Context

[ADR 0062](./0062-source-facts-from-tokens-or-trees.md) forbids searching source text for words.
Two places in the core still do it, because the Plugin contract gives them nothing better:

- The Diff checks `weakened_tests`, `added_suppressions`, and `test_only_branches` keep word lists for 11 languages in `crates/cli`.
  Only test counts can already come from a parser, through a path that is not part of the contract.
- The Policies rule `banned_exports` strips comments and strings and then searches for export keywords for seven languages in `crates/metrics`.

Both lists sit in the core, so an external Language plugin cannot add its language to these checks.

## Decision

**The next Plugin contract, `codeint:plugin@0.8.0`, lets a Language plugin report these facts for each file, and the core stops searching source text for them.**

1. The facts are:
   - each test case, assertion, skip marker, and focus marker;
   - each comment or attribute that suppresses a finding of another tool, such as `# noqa` or `#[allow(...)]`;
   - each branch that runs only under test, such as `cfg!(test)`;
   - each exported name.
2. Each fact carries its line, and its name or kind where a check needs one.
3. A Language plugin states which of these facts it reports.
   "None found" and "not reported" are different answers.
4. When a check needs a fact that the Language plugin does not report, codeint says that the check is not supported for that language.
   It does not guess, and the missing support alone does not fail a run.
5. The host keeps accepting 0.7.0, 0.6.0, and 0.5.0 components.
   It treats these facts as not reported for them.

This supersedes the interface version in [ADR 0050](./0050-package-scoped-imports-in-plugin-contract.md) and keeps its sandbox rules.

## Considered options

- **Give the core the text of every token, and keep the word lists there.**
  Rejected: the core would still hold language knowledge, and an external Language plugin could not correct it.
- **Use a path that only built-in Language plugins have.**
  Rejected: external Language plugins would lose these checks.
- **Fall back to text search when a Language plugin reports nothing.**
  Rejected: it keeps the wrong results that ADR 0062 removes.

## Consequences

- The word lists in `crates/cli` and the export search in `crates/metrics` go away.
- Files measured by an external Language plugin that claims one of the built-in file extensions lose these checks until the plugin moves to 0.8.0.
- The JavaScript tool config reader needs no contract change, because it is already inside its Language plugin.
- codeint finds its own `codeint-ignore` comments by searching text too.
  [ADR 0069](./0069-plugins-report-comments-for-inline-suppressions.md) decides that case.
- Findings of these checks can appear or disappear on unchanged code.
  Where a Finding belongs to a Metric, its version increments as [ADR 0023](./0023-metric-versioning.md) says.
