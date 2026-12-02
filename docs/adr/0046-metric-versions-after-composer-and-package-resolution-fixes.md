---
status: accepted
---

# Metric versions after Composer and package resolution fixes

## Context

The fixes for PHP Composer applications, TypeScript package exports and workspace links, and Python submodule imports change import targets on unchanged source code.
See [#768](https://github.com/avidianity/codeint/pull/768), [#770](https://github.com/avidianity/codeint/pull/770), [#771](https://github.com/avidianity/codeint/pull/771), [#774](https://github.com/avidianity/codeint/pull/774), and [#775](https://github.com/avidianity/codeint/pull/775).

An import can form a different cycle, cross a different zone, or reach a different file.
It can also switch between a local file and an external dependency.
The fixes for result cache pruning, Test gap Budgets, clone Baseline matching, and GitHub Action comments leave Metric calculation rules unchanged.

## Decision

Increment each affected Metric version once for this release, following [ADR 0023](./0023-metric-versioning.md) and [ADR 0044](./0044-metric-versions-after-resolution-and-rule-fixes.md).

| Metric | Previous version | New version |
| ------ | ---------------- | ----------- |
| Import cycles | 2 | 3 |
| Import boundaries | 3 | 4 |
| Orphan files | 1 | 2 |
| Unused dependencies | 1 | 2 |
| Unlisted dependencies | 1 | 2 |
| Dev dependencies in production | 1 | 2 |

## Considered options

- Keep the old versions. Rejected because an upgrade could classify changed Findings as new decay on unchanged source code.
- Increment a version for every resolution fix. Rejected because the intermediate versions never ship and would create unnecessary version changes.

## Consequences

Refresh Baseline and Ratchet entries for the affected Metrics when upgrading from v0.10.4.
Commit-measurement caches invalidate automatically.
Built-in Import cycles Reference ranges use version 3 and record their new calibration.
The other Metrics keep their previous measurements and provenance.
Finding ID stability checks exercise the PHP application case and keep existing fixture inputs intact.
