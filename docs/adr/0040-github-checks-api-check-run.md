---
status: accepted
---

# Publish GitHub Checks API check runs from `codeint report` and the Action

The Owner decided this on 2026-11-29 while planning issue #633.

## Context

The reusable `avidianity/codeint` GitHub Action can post a sticky pull-request comment and upload SARIF to GitHub code scanning.
GitHub code scanning on private repositories requires GitHub Advanced Security, so teams on private repositories without code scanning cannot see inline Findings on pull-request diffs through SARIF upload.

Repositories worked around this by writing custom scripts that read `codeint diff` output, compute changed lines from Git, batch annotations at 50 per request, and post a check run through the GitHub Checks API.
Maintaining separate check-run logic outside `codeint` duplicates Finding parsing, diff matching, batching, and error handling across every repository and separates the Action from custom single-scan workflows built on `codeint report`.

## Decision

**Build and publish GitHub Checks API check runs from one shared path inside `codeint report`, and have the GitHub Action invoke `codeint report` directly.**

- Offline stays the default.
  `codeint report` makes no network call unless `--publish-check-run` is passed.
  `--check-run` renders the exact batched Checks API request array as JSON to standard output or `--output` for inspection and offline testing.
- Authentication reads only `GITHUB_TOKEN` or `GH_TOKEN` from the environment inside `crates/config`.
  The token is never accepted as a CLI argument, never written to disk, and never printed or logged; it passes to `curl` over standard input (`--config -`).
- Transport reuses the existing system `curl` pattern from `codeint update` and adds no new Rust or JavaScript dependency.
- Line annotations cover only Findings whose file and line range overlap lines added or modified against the base ref, excluding files whose contents shifted between the target head commit SHA and the measured snapshot.
  Remaining Findings, any Findings above the total annotation cap (`250` by default), and all gate failures (Budget, new-file Budget, Ratchet, and Regression failures) appear in the check-run summary, truncated cleanly within the GitHub Checks API `65,535`-byte limit.
- Annotations batch at `50` per request: one `POST` creates the check run (starting `in_progress` when more batches follow) and subsequent `PATCH` calls append batches and complete the check run.
  If a later `PATCH` fails after creation, `codeint report` sends a best-effort completion `PATCH` so the check run is not left stuck `in_progress`.
- The Action keeps check runs opt-in (`check-run: false` by default, like `upload-sarif`), because enabling them requires `checks: write` permission.
- Conclusions follow one rule:
  - Clean (no Findings and no gate failures): `success`.
  - Findings exist and every gate passes: `neutral` by default, configurable to `failure`.
  - Any gate failed (Budget, new-file Budget, Ratchet, or Regression failure): `failure` by default, so the check run never shows `neutral` while a gate failed.
    When the Action runs with `fail-on-regression: false` (or `codeint report --check-run-conclusion neutral`), gate failures map to `neutral`.
- On pull requests from forks (where GitHub's default token cannot write check runs), the Action skips check-run publishing cleanly with an informational note.
  On same-repository GitHub API errors (such as missing `checks: write` permission), `codeint report --publish-check-run` exits `2` and fails the Action step; teams that want advisory-only step behavior set `continue-on-error: true` on that step.

## Considered options

- **Keep `codeint report` strictly offline and implement GitHub Checks API publishing in a Node.js script inside the Action.**
  Rejected: custom single-scan workflows that invoke `codeint diff --format json` and `codeint report` directly (without the composite Action) would still have to maintain their own HTTP batching, completion recovery, and diff-matching script.
- **Add an HTTP client crate (such as `reqwest` or `ureq`) to `codeint-cli`.**
  Rejected: `codeint update` and `crates/plugin-host` already use the system `curl` binary with strict TLS flags and zero HTTP crate dependencies.
  Reusing `curl` keeps compile times, binary size, and the dependency surface unchanged.
- **Default the check-run conclusion to `neutral` even when a Budget or Regression gate fails.**
  Rejected: showing a neutral `codeint` check run alongside a failed gate misleads reviewers about whether the pull request passed.
  Defaulting gate failures to `failure` (and mapping them to `neutral` when `fail-on-regression: false`) keeps the check run consistent with the gate.

## Consequences

- Both the reusable Action (`check-run: true`) and custom CI workflows (`codeint report <diff.json> --publish-check-run`) produce identical inline pull-request annotations and summaries from one implementation.
- Enabling `check-run: true` in the Action analyzes the repository once via `codeint diff --format json` and re-renders Markdown, optional SARIF, and the check run through `codeint report`.
- `crates/git` computes changed line ranges and shifted paths in pure Rust from `gix` snapshots without shelling out to `git`.
- Existing Action users who do not opt in (`check-run: false`) need no workflow permission changes and keep their exact existing behavior.
