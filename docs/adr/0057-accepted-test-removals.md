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
- This decision adds a way to accept a Finding.
  It does not change which moved or deleted Test files are Findings, with one exception: TypeScript and JavaScript test cases now come from the parsed file.
  A deleted file with no parsed test case is no longer a Finding, for example a helper that only defines a function or method named `test`, which the text count took for a test case.
  A deleted file that holds only forms such as `it.each` is a Finding now.
- An entry has a path, the exact counts, and a reason.
  When a count differs, the Findings stay.
  A deleted Test file states its assertions too, so that an entry cannot hide them.
- codeint does not decide whether a Test file only moved.
  A Test file that leaves its path counts as deleted, as before, and a person accepts a real move with an entry for the old path and the counts of the Finding.
- An entry works only in the change that adds it: codeint compares the list at the merge base with the list at the head.
  An old entry can never accept a later removal, and only the path and the counts identify it, so a new reason does not renew it.
- Every report format lists the used entries, also when the run passes, so a reviewer sees each removal.
  Output with a size limit lists them before the Findings and shortens long reasons, so that neither can hide an entry.
- Adding an entry is not a `loosened_checks` Finding, because the report already shows it, and removing one is not a Finding, so the list can stay short.
- The TypeScript Language plugin counts test cases from the parsed file through `ProjectPolicy::count_tests`, because the text count missed `it.each` and `it.concurrent`.
  It also returns the lines with a focus modifier, because the parsed count includes `only` and the text search finds only `.only(`.
  Other languages keep the text count, and the WIT Plugin contract does not change.

## Considered options

- **Prove from the code that a test covered only deleted code.**
  Rejected for the reasons above.
- **Compare a moved Test file with its old version.**
  Rejected: similar text does not show that a test runner still selects the file or that the file still tests the same code.
  Each rule that we added for file names, folders, and imports still let some removed tests pass, and one rule reported a plain rename of a Rust module.
- **An inline comment in the Test file.**
  Rejected: a deleted Test file has no place for it, and it would stay in the code after the merge.
- **The Baseline.**
  Rejected: a Baseline entry hides a Finding for as long as the entry stays, and it has no counts or reason.

## Consequences

- A cleanup that removes tests needs one entry for each Test file.
- codeint cannot tell whether a person or a coding agent wrote an entry.
  A repository that needs a person requires code-owner review on its codeint configuration file.
- A moved Test file whose modules stay needs an entry with the counts of the whole file.
  The entry does not state how many of the test cases exist at the new path, so a reviewer checks the new file.
- A Test file that moves together with its modules is excused, also when the change removes some of its test cases, as before.
- Counts are net per file, so replacing a real test with a trivial one still passes, as before.
- A repository with parameterized TypeScript tests can see removals that earlier versions missed.
