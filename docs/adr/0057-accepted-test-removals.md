---
status: accepted
---

# Accepted test removals

This decision resolves issue #938.

## Context

`weakened_tests` reports every test case and assertion that a change removes.
It excuses one situation: a deleted Test file whose imported Production modules the change deletes too.
A change that deletes unused functions and their tests, but keeps the module, therefore fails `codeint diff`, and the developer had only two answers: turn the rule off, or keep the dead code.
We built an engine that excused a removed test case when the change also deleted every declaration that the test used.
It excused none of the 17 removed test cases in a real cleanup, because those tests also used helpers, mocks, and functions that stayed.
It also needed more than 3,000 lines, and every rule that would have let it excuse more would have opened a way to hide a weakened test.

## Decision

**A person states a correct removal in `diff_checks.accepted_test_removals`, and codeint checks the statement but does not judge the removal.**

- No removal is excused automatically, except the deleted Test file above, whose rule does not change.
- An entry has a path, the exact counts, and a reason.
  When a count differs, the Findings stay.
  A deleted Test file states its assertions too, so that an entry cannot hide them.
- A renamed Test file is compared with its old version under its new path.
  A move to another language, another Source set, or a file name that no longer marks a Test file is a deletion, because a test runner no longer runs the file.
- An entry works only in the change that adds it: codeint compares the list at the merge base with the list at the head.
  An old entry can never accept a later removal, and only the path and the counts identify it, so a new reason does not renew it.
- Every report format lists the used entries, also when the run passes, so a reviewer sees each removal.
- Adding an entry is not a `loosened_checks` Finding, because the report already shows it, and removing one is not a Finding, so the list can stay short.
- The TypeScript Language plugin counts test cases from the parsed file through `ProjectPolicy::count_tests`, because the text count missed `it.each` and `it.concurrent`.
  It also returns the lines with a focus modifier, because the parsed count includes `only` and the text search finds only `.only(`.
  Other languages keep the text count, and the WIT Plugin contract does not change.

## Considered options

- **Prove from the code that a test covered only deleted code.**
  Rejected for the reasons above.
- **An inline comment in the Test file.**
  Rejected: a deleted Test file has no place for it, and it would stay in the code after the merge.
- **The Baseline.**
  Rejected: a Baseline entry hides a Finding for as long as the entry stays, and it has no counts or reason.

## Consequences

- A cleanup that removes tests needs one entry for each Test file.
- codeint cannot tell whether a person or a coding agent wrote an entry.
  A repository that needs a person requires code-owner review on its codeint configuration file.
- Counts are net per file, so replacing a real test with a trivial one still passes, as before.
- A repository with parameterized TypeScript tests can see removals that earlier versions missed.
