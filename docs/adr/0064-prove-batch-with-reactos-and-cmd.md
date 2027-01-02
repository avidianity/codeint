---
status: accepted
---

# Prove the Batch lexer with the ReactOS parser and the real cmd.exe

The Owner decided this on 2027-01-02.

## Context

[ADR 0062](./0062-source-facts-from-tokens-or-trees.md) allows a hand-written lexer only while an automated check compares it with a trusted parser of that language.
The `batch` Language plugin has a hand-written lexer and no such check.

No official Batch specification was found in a search of Microsoft's current and archived documentation.
The documentation that exists contradicts itself on `rem`, on `for` variable names, and on redirecting `call`, so it cannot settle what is correct.

ReactOS, an open-source Windows clone, has a `cmd` parser that builds a syntax tree.
A trial compared codeint with it on the 327 scripts of the five pinned Batch repositories:

- All 30,824 decision points that ReactOS found matched (`if`, `for`, `&&`, `||`).
- codeint counted 3 extra, because it reads `REM ) else if "%c%"=="2" (` inside a block as code.
- ReactOS rejected 193 statements; the sampled ones were mostly embedded PowerShell, VBScript, and XML.
- The trial did not compare where subroutines start and end.

Hand-written cases showed more differences.
The parser code of `cmd.exe` 10.0.28000.3614 (Windows 11) ran on them in a CPU emulator, with line loading and library calls replaced and without percent expansion.
ReactOS gives the same result for the first six rows.
In this table, `⏎` is a line end:

| Case | `cmd.exe` parser code | codeint 0.16.0 |
| ---- | --------------------- | -------------- |
| `echo a ^⏎&& echo b` | no `&&` operator | counts `&&` |
| `rem foo ^⏎if a==b echo x` | one `if` | none |
| `:: c ^⏎if a==b echo x` | no `if` | one `if` |
| `,;= if a==b echo x` | one `if` | none |
| `if(a)==(a) echo x` | one `if` | none |
| a tab and a vertical tab before `if a==b echo x` | one `if` | none |
| `if /? && echo x` | one `&&`, no `if` | both |
| `for /? && echo x` | one `&&`, no `for` | both |
| `rem /? && echo x` | one `&&` | none |

ReactOS is not always right: it rejects `if /? && echo x`, which the `cmd.exe` parser accepts.
None of these cases has run on Windows yet.

The same `cmd.exe` parser code then ran on the 327 scripts.
It parsed 299 without a syntax error, and codeint counted the same decision points in 298 of them.
The remaining script has the `REM` mistake above.
More hand-written cases found further mistakes, mostly in label matching and in what may follow a keyword.
[The Batch research note](../research/batch-language.md) lists every known case, its evidence, and the questions on which published sources conflict.

## Decision

**CI proves the Batch lexer in two parts, and the real `cmd.exe` wins every disagreement.**

1. The Evaluation suite compares codeint with the ReactOS `cmd` parser on the pinned Batch repositories, for subroutine ranges and decision points, at the same bar as the other native parsers.
2. A Windows CI job runs small scripts that codeint owns through the unmodified `cmd.exe`.
   Each script prints a marker when a branch runs, and the job compares the markers with what codeint reads.
3. CI downloads and builds the ReactOS parser at a pinned commit.
   No ReactOS code and no result of the `cmd.exe` analysis enters codeint or its releases.
4. Batch counts as proven only when both parts pass.

## Considered options

- **Label Batch as unproven.**
  Rejected by the Owner: codeint must be reliable in every language it ships.
- **Remove Batch until it is proven.**
  Rejected: a proof is available.
- **Use only the ReactOS parser.**
  Rejected: it differs from `cmd.exe` in at least one case.
- **Use only `cmd.exe`.**
  Rejected: it runs scripts instead of reporting their structure, and running scripts from other repositories is unsafe.
- **Turn on the hidden parse-tree output of `cmd.exe`.**
  Rejected: nothing found in the analyzed build turns it on, so CI would have to modify `cmd.exe`.
- **Run the `cmd.exe` parser code in an emulator in CI.**
  Rejected: it depends on the internal addresses of one Windows build, and real Windows is already available in CI.
- **Use the `cmd` tests of Wine as the oracle.**
  Rejected: they check what a script prints, not its structure.
  They remain a source of ideas for cases, never of copied text.

## Consequences

- The Batch lexer needs fixes for the cases above, for the `REM` line inside a block, and for the other mistakes in the research note.
- A label line that ends in `^` joins the next line when control falls through, but the next line runs after `call`.
  The Windows job must settle what codeint reports for it.
- A fix that alters Finding IDs on unchanged code increments the Metric version, as [ADR 0023](./0023-metric-versioning.md) says.
- This record supersedes the statement in [ADR 0058](./0058-batch-corpus-and-reference-ranges.md) that Batch has no native parser to compare with.
  The corpus and Reference range decisions of that record still hold.
