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
  A deleted file that holds only forms such as `it.each` is a Finding now.
  A deleted file with no running test case is no longer a Finding.
  That is a file in which every case is visibly stopped, or a file that only defines a function or method named `test`, which the text count took for a test case.
  The parsed file cannot tell such a helper from an object-style or class-style test, such as `export default { test() { ... } }`.
  Deleting a file of those tests passes too.
- An entry has a path, the exact counts, and a reason.
  When a count differs, the Findings stay.
  A deleted Test file states its assertions too, so that an entry cannot hide them.
- A reason needs a letter or a digit that shows.
  The `unicode-normalization` crate tells which characters are only marks on other characters, so codeint rejects a reason that holds nothing else.
  The Owner approved this one direct dependency, at version 0.1.26, on 2026-12-26 for pull request #943.
  It was already in `Cargo.lock` through another dependency.
- codeint does not decide whether a Test file only moved.
  A Test file that leaves its path counts as deleted, as before, and a person accepts a real move with an entry for the old path and the counts of the Finding.
- An entry works only in the change that adds it: codeint compares the list at the merge base with the list at the head.
  An old entry can never accept a later removal, and only the path and the counts identify it, so a new reason does not renew it.
- Every report format lists the used entries, also when the run passes, so a reviewer sees each removal.
  Output with a size limit lists the used and the unmatched entries before everything that has no limit, such as manifest warnings, gate failures, and Findings.
  It also shortens long reasons and paths, so that none of these can hide an entry.
- Adding an entry is not a `loosened_checks` Finding, because the report already shows it, and removing one is not a Finding, so the list can stay short.
- The TypeScript Language plugin counts test cases from the parsed file through `ProjectPolicy::count_tests`, because the text count missed `it.each` and `it.concurrent`.
  It counts assertions from the parsed file too, so `expect.soft` counts and the type `assert.AssertionError` does not.
  It also returns the lines with a focus modifier or option, because the parsed count includes `only`, and of the `only` forms the text search finds just `.only(`.
- One rule decides what a test case is: a call that starts at `it`, `test`, or `specify` counts unless something visible in the code stops it.
  The modifiers, the options, the table, the missing function, and the enclosing group can stop it.
  All of them come from one parsed form of the call, so every way to write the call gets the same answer.
  A call with an unknown member, such as `context.run({ skip: 10 }, fn)`, is not a test or a group, so its object is data.
  An option or table that is not a literal does not stop a case, because codeint does not evaluate code.
  An argument that can be a function, an object that can be data for the test, and an option that a later spread can change do not stop a case either.
  A call without a function counts when the name can be a local helper, because such a helper can register the case.
  Both sides of a change use the same answer, so a binding that only one side has does not itself change a count.
  codeint does not resolve the scope of a binding, so a file that binds such a name for another purpose counts these calls as if they had a function.
  The exception is a case with a modifier that the rule does not know, or with a called member such as `skipIf(slow)`: it does not count, as in 0.14.0.
  Such a modifier does not stop a group.
  A test crosses the call forms with the argument forms.
  It checks the verdict for every pair, and it checks that the text count, which gives the verdicts of 0.14.0, differs only where the rule says so.
  Other languages keep the text count, and the WIT Plugin contract does not change.

## Considered options

- **Prove from the code that a test covered only deleted code.**
  Rejected for the reasons above.
- **Compare a moved Test file with its old version.**
  Rejected: similar text does not show that a test runner still selects the file or that the file still tests the same code.
  Each rule that we added for file names, folders, and imports still let some removed tests pass, and one rule reported a plain rename of a Rust module.
- **An inline comment in the Test file.**
  Rejected: a deleted Test file has no place for it, and it would stay in the code after the merge.
- **Check a reason with the character classes of the standard library alone.**
  Rejected: they count some combining marks as letters, so a reason without a visible character would pass.
  A table of these marks in codeint would become stale with each Unicode version.
- **The Baseline.**
  Rejected: a Baseline entry hides a Finding for as long as the entry stays, and it has no counts or reason.
- **List each call form with its own rule.**
  Rejected: three reviews each found forms that the list missed.
- **Report a removal when either the parsed count or the text count falls.**
  Rejected: it keeps every Finding of 0.14.0, but it also reports a change from `it` to `it.concurrent` or `it.each` as a removal.

## Consequences

- A cleanup that removes tests needs one entry for each Test file.
- codeint cannot tell whether a person or a coding agent wrote an entry.
  A repository that needs a person requires code-owner review on its codeint configuration file.
- A moved Test file whose modules stay needs an entry with the counts of the whole file.
  The entry does not state how many of the test cases exist at the new path, so a reviewer checks the new file.
- A Test file that moves together with its modules is excused, also when the change removes some of its test cases, as before.
  Amendment (2027-01-01): [ADR 0060](./0060-moved-test-file-comparisons.md) amends this behavior so moved Test files are compared against their old versions when paired by Git rename detection, and deleted or unpaired Test files are reported when their tested Production module is renamed rather than deleted.
- Counts are net per file, so replacing a real test with a trivial one still passes, as before.
- A repository with parameterized TypeScript tests can see removals that earlier versions missed.
