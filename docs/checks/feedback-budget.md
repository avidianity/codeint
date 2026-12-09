# feedback-budget

**Invariant**:
Each Feedback loop finishes within its Feedback budget, measured in CI on the Project's standard runner.
The Default budgets are 30 seconds for the Git hook, 2 minutes for the Relevant tier, and 10 minutes for the CI gate.
When a loop takes 80% of its budget or more, the check opens one issue with the `budget` label for that loop, or updates the open one.
When a loop takes more than its budget, the check fails.

**Implemented by**:
`cargo xtask feedback-budget --loop {hook|relevant|ci-gate} ... --report`.
The budget file is the `feedback_budget` table in [checks.toml](../../checks.toml).
At 80% of a budget it opens or updates one issue labelled `budget`; over the budget it fails.

**Runs in**:
CI, `budget-measure` job of the `ci` workflow, on every pull request that changes non-documentation files (skipped on docs-only pull requests).
It times the Git hook on the changed files, `cargo xtask affected-tests`, and the wall clock across every gating workflow run on the pull request's head commit, excluding Feedback budget jobs and the non-gating `CodeQL` workflow.
It runs `cargo xtask affected-tests` three times, cleaning the workspace crates' build outputs before the second and third run so each run compiles them again, and judges the median of the three times; see [ADR 0042](../adr/0042-relevant-tier-budget-judges-a-median.md).
`--seconds` may repeat an odd number of times; the check judges the median of the given times.
The `budget-report` job receives near-budget measurements and reports them only for pull requests from this repository.
It runs one filer at a time for each loop across the repository.
A newer queued warning can replace an older queued warning for the same loop.
The required `budget` check fails if measurement or reporting fails.
The filer lists open issues labelled `budget`, falling back to all open issues when the label filter finds no match, and matches the loop's key in the body, with the original title as a fallback for older issues.
Closing an issue allows a later warning for the loop to open a new issue.

**Error text**:

```text
{loop} took {seconds} seconds; its Feedback budget is {budget} seconds. Make the loop faster in this pull request. Never raise the budget to pass; see docs/agents/testing.md.
```

Spec: [Factory Kit v0.4.0](https://github.com/avidianity/factory/blob/v0.4.0/checks/feedback-budget.md).
