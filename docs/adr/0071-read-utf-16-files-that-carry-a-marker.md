---
status: accepted
---

# codeint reads UTF-16 source files that start with a byte order mark

The Owner decided this on 2027-01-02.

## Context

codeint reads source files as UTF-8.
It lists any other file under `skipped` and exits with code 0, so the code in it is not measured.
Some Windows tools save scripts as UTF-16.

In the 100-repository PowerShell panel, the oracle read 47 files that codeint did not.
Of these, 41 start with the UTF-16 little-endian byte order mark `FF FE`.
After conversion to UTF-8, the PowerShell Language plugin parsed all 41.
The other 6 are in some other encoding and carry no mark.

## Decision

**codeint decodes a source file as UTF-16 when it starts with a UTF-16 byte order mark, for every language and every command that reads source.**

1. `FF FE` means little-endian and `FE FF` means big-endian.
   `FF FE 00 00` is the UTF-32 mark, and that file stays skipped.
2. Decoding happens once, before any Language plugin runs, so the Plugin contract still carries only UTF-8 text.
3. A file with a mark and invalid UTF-16 after it is skipped and listed with that reason.
4. A file that is not UTF-8 and has no mark stays skipped and listed.
   codeint does not guess an encoding.

## Considered options

- **Keep skipping the files.**
  Rejected: the code in them is real, and a passing check says nothing about it.
- **Guess the encoding from the bytes.**
  Rejected: a wrong guess changes names and strings without a sign.
- **Decode UTF-16 for PowerShell only.**
  Rejected: the encoding does not depend on the language.

## Consequences

- Repositories with such files report more source lines, and can report new Findings, after the upgrade.
  The release notes must say so.
- The oracles must read the same files, so the Evaluation suite compares them as it does any other.
- The Diff checks and the Policies rules each turn file bytes into text in their own code, so they must move to the one shared decoder.
- The evaluation still fails PowerShell on two other files, which the oracle parses and codeint does not.
  They need their own fix.
