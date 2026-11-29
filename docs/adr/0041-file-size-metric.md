---
status: accepted
---

# File size Metric

The Owner decided this on 2026-11-29 for issue #632.

## Context

Every Production Metric before this decision is a ratio of Software entropy to the size of the code that holds it.
Erosion divides eroded Function mass by total Function mass, and Verbosity divides Flagged lines by source lines.
No Metric measures how large one file is.

So a change can split a few complex functions into many small ones inside one file and improve every ratio while the file nearly doubles.
In a real repository on codeint 0.9.0, with `regression_limits.per_file: true` and every Production Budget at 0, one pull request grew a file from 720 to 1,248 source lines.
`codeint check` and `codeint diff` both passed it, and `codeint diff` reported Erosion falling from 0.171 to 0.1698 with three Findings resolved.
A human reviewer rejected the change for its growth.

Function mass does not catch this case either.
Function mass is cyclomatic complexity times the square root of source lines, so one complex function split into many small functions holds less total Function mass than before.

## Decision

**Add a built-in, opt-in, Production-only Metric named File size: the share of Production source lines that lie beyond the File size limit in their file.**

- The user sets the File size limit with `file_size.max_source_lines`, an integer from 1 to 1,000,000.
  The upper bound rejects values that can only be typing mistakes.
  codeint measures File size only when that key is set, so existing reports, diffs, Budgets, Baselines, and Ratchets do not change.
  There is no default File size limit.
- Each file adds its excess lines: its source lines minus the File size limit, or 0 when the file is at or below the limit.
  The numerator `excess_lines` is the sum of excess lines over all Production files.
  The ratio is `excess_lines` divided by all Production source lines, and 0 when there are no source lines.
- Counting excess lines, not the whole file, avoids a cliff: one added line never makes a whole file count at once, and every further line of growth raises the numerator by one.
- Each file with excess lines is one Oversized file Finding, carrying its `source_lines` and `excess_lines`.
- The Finding id hashes the Metric key and the file path, and no file content.
  A growing Oversized file keeps its Finding id, so a Baseline entry stays matched while `codeint diff` still fails on numerator rise.
  Path-only Finding ids rely on the rename-aware diff that issue #631 built, so `codeint diff` keeps a moved Oversized file unchanged and out of `new_file_budgets`.
  This decision builds no rename handling of its own.
- The Metric key is `file_size`, its Metric version is 1, its kind is Software entropy, and its scope is the Production Source set only.
- File size takes part in every existing gate without new rules:
  - `budgets.production.file_size` sets its Budget.
  - `new_file_budgets.production.file_size` sets its new-file Budget in `codeint diff`.
  - Its default Regression rule is `numerator_rise`, as for the other core Metrics in [ADR 0026](./0026-regression-and-ratchet.md).
  - With `regression_limits.per_file: true`, `codeint diff` also compares each modified file's excess lines against its base.
  - A File size Budget, new-file Budget, or Regression limit without `file_size.max_source_lines` stops the run with exit code 2 and names both keys, as a Test gap Regression limit does (#296), because a gate on a Metric that is never measured would always pass.
  - The Baseline records Oversized file Findings, and the Ratchet records the File size ratio.
    A Ratchet file written before File size existed has no `file_size` entry, and the Ratchet skips a Metric it has no entry for.
- Language plugins already report source lines for every file in the Code model, so the Plugin contract and its WIT files do not change.
- File size has no Reference ranges, because a Reference range is optional for each Metric and typical values depend on the user's File size limit.

## Considered options

- **Function mass per file.**
  Rejected: splitting one complex function into many small ones lowers total Function mass, so the case in Context would still pass.
- **A per-file Regression rule on absolute size, outside the Metric registry.**
  Rejected: it would need its own configuration, report fields, Baseline and Ratchet handling, and client SDK types, while a Metric reuses every existing gate.
- **Count every source line of an Oversized file.**
  Rejected: one added line would make a whole file count at once, so a file crossing the limit would jump from 0 to hundreds of lines.
- **A default File size limit, measured for every repository.**
  Rejected: every existing user would see new Findings and new diff failures on upgrade, and a default limit would need calibration across languages.
- **Measure every Source set.**
  Rejected for now: test files are often long by design, and widening the scope later is easier than narrowing it.

## Consequences

- A repository that sets `file_size.max_source_lines` fails `codeint diff` when any Production file grows beyond the File size limit, even when every ratio Metric improves.
- Splitting the same code into new files at or below the File size limit adds no excess lines, so the split passes `codeint diff` and a new-file Budget of 0.
- Repositories that already hold Oversized files adopt File size through the Baseline or a loose Budget, then tighten the Budget over time.
- Changing the calculation rules of File size later increments its Metric version, as [ADR 0023](./0023-metric-versioning.md) requires.
