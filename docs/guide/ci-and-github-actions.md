# CI and GitHub Actions

Run `codeint diff` on every pull request so Software entropy Regressions, Budget failures, Ratchet violations, boundary violations, orphan files, and dependency hygiene problems are caught before merge.

## One-line GitHub Action (recommended)

Use the reusable `avidianity/codeint` action to install codeint, diff against the pull-request base, and maintain one updating sticky pull-request summary comment:

```yaml
name: codeint

on:
  pull_request:

permissions:
  contents: read
  pull-requests: write

jobs:
  codeint:
    runs-on: ubuntu-24.04
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1
        with:
          fetch-depth: 0
      - uses: avidianity/codeint@main
```

### Action inputs

| Input | Default | Description |
| ----- | ------- | ----------- |
| `base-ref` | `origin/<github.base_ref>` | Base Git ref to diff against. |
| `path` | `.` | Folder inside the Git repository to run codeint from; codeint measures that whole repository. |
| `version` | `latest` | Release tag (for example `v0.10.4`) or `latest`. Pinned tags run the local pinned `$ACTION_PATH/install.sh` with `CODEINT_VERSION` to download that tag's checksums and archive, then verify `codeint --version` matches the tag. |
| `comment` | `true` | Post or update one sticky pull-request summary comment. |
| `upload-sarif` | `false` | Upload `codeint.sarif` to GitHub code scanning (requires `security-events: write`). Unexpected SARIF pass exit codes always fail the Action. |
| `check-run` | `false` | Publish a GitHub Checks API check run with inline annotations on changed lines (requires `checks: write`; needs no code scanning or GitHub Advanced Security). Skips cleanly on pull requests from forks. |
| `check-run-name` | `codeint` | Name of the GitHub check run published when `check-run` is `true`. |
| `check-run-conclusion` | `neutral` | Check run conclusion when Findings exist and every gate passes (`neutral` or `failure`). Clean runs always conclude `success`. Gate failures conclude `failure` unless `fail-on-regression` is `false`, which maps gate failures to `neutral`. |
| `fail-on-regression` | `true` | Fail the step when `codeint diff` exits `1`. Exit code `0` always passes, exit code `1` passes only when `false`, and every other exit status (including crashes, missing values, or non-numeric values) always fails. |
| `token` | `${{ github.token }}` | Token used to post or update the pull-request comment and publish the GitHub check run. |

By default, GitHub gives pull requests from forks a read-only token.
See [comment publishing](../reference.md#github-action-comment-publishing) for how the Action handles a denied comment write.

### Pull request annotations without code scanning (Checks API)

Private repositories without GitHub Advanced Security cannot use SARIF code scanning uploads.
Enable `check-run: true` and grant `checks: write` to publish inline annotations on changed lines through the GitHub Checks API using the default `GITHUB_TOKEN`:

```yaml
name: codeint

on:
  pull_request:

permissions:
  contents: read
  checks: write
  pull-requests: write

jobs:
  codeint:
    runs-on: ubuntu-24.04
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1
        with:
          fetch-depth: 0
      - uses: avidianity/codeint@main
        with:
          check-run: true
```

On pull requests from forks, where GitHub's default token cannot write check runs, the Action skips publishing cleanly with an informational note.
On same-repository API errors (such as missing `checks: write`), the check-run step fails with exit code `2`; set `continue-on-error: true` on a custom step if you want check-run publishing to remain advisory.

## Single-scan multi-format workflow with `codeint report`

To emit Markdown, SARIF, a GitHub Checks API check run, and terminal output in one CI run without analyzing the repository twice, save `codeint diff --format json` once and re-render or publish it losslessly with `codeint report`:

```yaml
name: codeint

on:
  pull_request:

permissions:
  contents: read
  checks: write

jobs:
  codeint:
    runs-on: ubuntu-24.04
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1
        with:
          fetch-depth: 0
      - name: Install codeint
        run: |
          curl -fsSL https://github.com/avidianity/codeint/releases/latest/download/install.sh | bash
          echo "$HOME/.local/bin" >> "$GITHUB_PATH"
      - name: Measure pull request once
        id: measure
        env:
          BASE_REF: ${{ github.base_ref }}
        run: |
          set +e
          codeint diff "origin/$BASE_REF" --all --format json --output codeint-diff.json
          echo "exit_code=$?" >> "$GITHUB_OUTPUT"
      - name: Render Markdown summary
        if: always() && hashFiles('codeint-diff.json') != ''
        run: |
          codeint report codeint-diff.json --format markdown >> "$GITHUB_STEP_SUMMARY"
      - name: Publish GitHub check run
        if: always() && github.event.pull_request.head.repo.full_name == github.repository && hashFiles('codeint-diff.json') != ''
        continue-on-error: true
        env:
          GITHUB_TOKEN: ${{ github.token }}
          HEAD_SHA: ${{ github.event.pull_request.head.sha }}
        run: |
          codeint report codeint-diff.json --publish-check-run --check-run-head-sha "$HEAD_SHA"
      - name: Enforce exit code
        if: steps.measure.outputs.exit_code != '0'
        run: exit "${{ steps.measure.outputs.exit_code }}"
```

Pass `--check-run-conclusion neutral` in the publish step if you want the check run itself to remain advisory (`neutral`) even when a Budget, Ratchet, or Regression gate fails.

## GitLab CI (Code Quality)

codeint emits GitLab Code Quality (CodeClimate) JSON with `--format codeclimate` on `codeint check`, `codeint diff`, and `codeint report`.
Each Finding becomes a CodeClimate issue object with `description`, `check_name` (`codeint/<metric>` or `codeint/hazards/<rule>`), stable `fingerprint`, `severity` (`info`, `minor`, `major`, or `critical`), and repository-relative `location.path` and `location.lines.begin`.
Hazard line Findings never include matched source text in any field.
`codeint diff` also adds an `info` issue for each used and each unmatched entry of [Accepted test removals](../reference.md#accepted-test-removals), with the `check_name` `codeint/accepted_test_removals` or `codeint/unmatched_test_removals`.

Include the repository's [ci/gitlab-ci.yml](../../ci/gitlab-ci.yml) template (or copy it into `.gitlab-ci.yml`) to run `codeint diff` on merge requests and `codeint check` on the default branch, uploading `gl-code-quality-report.json` as `artifacts.reports.codequality`:

```yaml
include:
  - remote: "https://raw.githubusercontent.com/avidianity/codeint/v0.13.0/ci/gitlab-ci.yml"

variables:
  CODEINT_VERSION: "v0.13.0"
```

The template sets `GIT_DEPTH: "0"` so `codeint diff` can compute the merge-base against `origin/$CI_MERGE_REQUEST_TARGET_BRANCH_NAME`, pins `CODEINT_VERSION` for reproducible installs, and uploads `gl-code-quality-report.json` with `artifacts.when: always` so GitLab renders merge request Code Quality annotations even when a gate fails.

## Scoping by `CODEOWNERS` and Workspace packages

- Pass `--owner <pattern>` to `codeint check` or `codeint diff` to report only Findings owned by a specific team or person from your repository's `CODEOWNERS` file:

  ```sh
  codeint diff origin/main --owner @org/payments
  ```

- Pass `--package <path>` in a monorepo to scope `check`, `diff`, `impact`, or `trace` to one Workspace package (whole-repository `.codeint/ratchet.json` enforcement is skipped with a `ratchet_note` on `--package` runs):

  ```sh
  codeint diff origin/main --package packages/billing
  ```

- Commit `.codeint/ratchet.json` (created and tightened with `codeint ratchet update`) so whole-repository `codeint check` and `codeint diff` runs fail in CI if any Metric rises above its recorded ceiling or if a Metric version upgrade needs re-baselining.
- Commit `.codeint/baseline.json` (created and shrunk with `codeint baseline update`) so `codeint check` in CI and coding-agent loops hides existing Findings and evaluates Budgets on new Findings only; see [`codeint baseline`](../reference.md#codeint-baseline).

- Set `"regression_limits": { "per_file": true }` in configuration when you want pull-request diffs to fail if any individual modified file worsens, even when another file deletes a larger Finding.

- Pair `codeint diff` in CI with local `codeint guard <path>` checks (or the `guard` MCP tool) so architectural boundary rules are checked before code is even written.

## Notes

- `fetch-depth: 0` fetches full branch history so `codeint diff` can compute the Git merge-base.
- Grant `pull-requests: write` for sticky pull-request comments, `checks: write` for GitHub Checks API line annotations (`check-run: true` or `codeint report --publish-check-run`), and `security-events: write` when uploading SARIF.
- To tune Budgets, Regression limits, Ratchet paths, or boundaries, edit `codeint.{json,jsonc,toml,yaml,yml}` or `.codeint/config.{json,jsonc,toml,yaml,yml}`; see [Configuration](./configuration.md).
