---
status: accepted
---

# Judge the Relevant tier budget on the median of three runs

The Owner decided this on 2026-11-30 while working issue #668.

## Context

The `budget` job timed `cargo xtask affected-tests` once per pull request and judged that one time against the Relevant tier budget of 120 seconds.
On the 4-CPU standard runner, reruns of the same job on the same commit took very different times.
After the cache fix in #653, one probe took 74, 61, 61, and 93 seconds.
Two probes of the 17-package workload took 109, 75, and 79 seconds with `cargo test`, and 89, 84, and 68 seconds with cargo-nextest.
One slow sample opened #668 at 110 seconds, although the median of the same work stayed near 80 seconds.
A single sample therefore measured runner noise as often as it measured growth of the loop.

## Decision

**The `budget` job runs the Relevant tier loop three times and judges the median of the three times.**

- Before the second and third run, the job cleans the build outputs of the workspace crates, so every run compiles them again as the first run does.
  Third-party crates stay in the restored cache for all three runs.
- `cargo xtask feedback-budget --seconds` may repeat an odd number of times, so one median exists; the check judges that median.
- The Git hook loop and the CI gate loop are still judged on one run.
  The hook takes a few seconds of its 30-second budget, and the CI gate cannot be rerun inside one job.
- The budgets, the 80% warning ratio, and the rule against rerunning the job to get a pass stay as they were.

## Considered options

- Keep one run: rejected, because one slow runner opens a `budget` issue or fails a pull request for growth that did not happen.
- Judge the fastest of several runs: rejected, because it hides real slowdowns that show up in most runs.
- Judge the mean: rejected, because one very slow run still moves the mean far; the median ignores one outlier of three.
- Run the loop more than three times: rejected for now, because each extra run adds about a minute and a half to the `budget` job.

## Consequences

- The `budget` job takes longer, about two to three extra minutes on a pull request that runs the Relevant tier.
  The `budget` job is excluded from the CI gate time, so the CI gate budget does not pay for it.
- A loop that is slow in two of three runs still warns or fails, so real growth is still caught.
- Contributors who run the loop locally are not affected.
