# Windows Batch language: sources, rules, and open questions

Date checked: 2027-01-02.

This note is reference, never instructions.
It is an unofficial description of the parts of Batch that codeint reads: statements, operators, labels, and comments.
It is not a full specification of Batch.
[ADR 0064](../adr/0064-prove-batch-with-reactos-and-cmd.md) owns the decision on how codeint proves its Batch lexer.

## Evidence levels

Every rule below carries one of these levels:

- **Run**: the parser code of `cmd.exe` 10.0.28000.3614 (Windows 11, x64) gave this result in a CPU emulator.
  Line loading and library calls were replaced, command extensions were on, and every `%name%` became the text `X`.
- **Read**: the rule comes from reading the machine code of the same build; nothing ran.
- **Reported**: other people observed it on Windows and published it.
- **Unverified**: sources conflict, or only one source without a recording claims it.

The `windows` CI job runs the scripts in `plugins/languages/batch/tests/cmd_oracle/cases.rs` on the unmodified `cmd.exe` of Windows Server 2025.
Every script behaved as this note says on 2027-01-02, in the first run on a real Windows system.
A rule without a script in that file has not run on a real Windows system yet, so it is not final.
In the examples, `⏎` is a line end.

## Sources

| Source | Version checked | What it gives | Limits |
| ------ | --------------- | ------------- | ------ |
| [Stack Overflow 4094699](https://stackoverflow.com/questions/4094699), all 8 answers | Answer 4095133 edited 2022-12-22, answer 7970912 edited 2022-08-05 | The phase model by jeb and dbenham, and the expansion rules | The authors call it a model, not the real internals |
| [Stack Overflow 8192318](https://stackoverflow.com/questions/8192318), answer 8194279 | Edited 2022-11-29 | How a pipe starts a second `cmd.exe` and parses each side again | Runtime behavior only |
| DosTips threads [3803](https://www.dostips.com/forum/viewtopic.php?t=3803) and [8988](https://www.dostips.com/forum/viewtopic.php?t=8988) | 2027-01-02 | Label names and label search | Observations, some on Windows XP |
| [Nurt CMD](https://github.com/DanacoOfficial/danaco-nurt), `spec/cmd.md` | 0.1.18, commit `099a4f13` | A prose specification with result tables | Proprietary license; its test corpus and recordings are not published |
| [batch-spec](https://github.com/BatchLang/batch-spec) | 0.72.12, commit `c2922b73` | An ANTLR grammar and 763 parse cases | AGPL-3.0; its CI never runs the cases through `cmd.exe` |
| [tree-sitter-batch](https://github.com/wharflab/tree-sitter-batch) | Commit `5bfccb9e` | A grammar and 248 parse cases | MIT; an editor grammar, which accepts invalid scripts on purpose |
| [Blinter](https://github.com/BatchLang/Blinter) | Commit `e976e6b6` | Lint rules | AGPL-3.0; it reads scripts with regular expressions, so it cannot judge a parser |
| [ReactOS `cmd`](https://github.com/reactos/reactos/tree/master/base/shell/cmd) | Folder last changed in commit `4d1f0148` | A parser that builds a syntax tree | Differs from `cmd.exe` in at least one case |
| [Wine `cmd`](https://github.com/wine-mirror/wine/tree/master/programs/cmd) | Folder last changed in commit `f5ad6b56` | Test scripts with expected output | Checks what a script prints, not its structure |
| [SS64](https://ss64.com/nt/syntax-esc.html), [Rob van der Woude](https://www.robvanderwoude.com/escapechars.php) | 2027-01-02 | Practical escaping advice | Secondary sources |

No official Microsoft specification of the Batch language was found.

## Measured agreement with codeint 0.16.0

The comparison counts decision points: `if`, `for`, `&&`, and `||`.

| Input | Parsed without error by `cmd.exe` code | Same count in codeint |
| ----- | -------------------------------------- | --------------------- |
| 327 scripts of the five pinned Batch repositories | 299 | 298 |
| batch-spec cases | 724 of 763 | 722 |
| tree-sitter-batch cases | 243 of 248 | 243 |

The one different script is `installer.bat` of `SillyTavern-Launcher`, where codeint reads code in a `REM` line.
The 299 scripts hold 15,871 decision points.

The other 28 scripts stopped at a syntax error:

- 18 depend on the value of a variable, for example `for %%# in %_file% do (`, which the emulator cannot know.
- 9 reach embedded PowerShell or XML after the Batch part ends.
- 1 has an unescaped `=` in unquoted `for /f` options, which `cmd.exe` code rejects.

## Source syntax and runtime syntax

codeint reads source text, so only the first parse of a line counts.

1. Percent expansion happens before the parser sees the line (Read, Reported).
   A variable can therefore hold operators, a whole condition, or an `in` list, and no static reader can see them.
2. Delayed expansion (`!name!`) happens after the parse and never creates an operator (Reported).
3. `call` parses its arguments again at run time, but does not run `if` or `for` (Reported).
   `call if a==b echo x` contains no `if` statement (Run).
4. Each side of a pipe that is a block or an internal command runs in a second `cmd.exe`, which parses it again with command-line rules (Reported).
5. Each program splits its own arguments, so that step is outside the language.

## Statement rules

| Rule | Example | Level |
| ---- | ------- | ----- |
| `&&` binds tighter than <code>&#124;&#124;</code> | `echo a && echo b` inside an "or" chain groups first | Run |
| A pipe binds tighter than `&&`, and `&` binds loosest | `echo a & echo b && echo c` groups the last two | Run |
| `&&&` is a syntax error | `echo a &&& echo b` | Run |
| A quote hides operators until the next quote or the line end | `echo "a && echo b` has no operator | Run |
| `^` cannot escape the closing quote | `echo "a^" && echo b` has one `&&` | Run |
| `^` at a line end joins the next line and escapes its first character | `echo a ^⏎&& echo b` has no `&&` | Run |
| The same escape stops a keyword after a leading space | `echo a &^⏎ for %%A in (a) do echo b` has no `for` | Run |
| Leading `,`, `;`, `=`, tab, and vertical tab are skipped | `,;= if a==b echo x` has one `if` | Run |
| `(`, `,`, `;`, and `=` end a keyword | `if(a)==(a) echo x` and `if;a==b echo x` have one `if` | Run |
| `/` and `.` do not end a keyword | `if/i a==b echo x`, `for/l %%a in (1,1,2) do echo x`, and `if.exe a` are plain commands | Run |
| `/?` as the first argument of `if`, `for`, or `rem` asks for help, and the operators after it still work | `if /? && echo x` has one `&&` and no `if` | Run |
| An `in` list ends at the first unquoted, unescaped `)`, and can span lines | `for %%a in (⏎a⏎b⏎) do echo x` | Run |
| Unquoted `for /f` options are one token, so spaces, `,`, `;`, and `=` need `^` | `for /f tokens^=1^ delims^=x %%a in (d) do echo b` | Run |
| `else` must follow on the line of the closing `)`, or after `^` | `if a==b (echo x) ^⏎else echo y` | Run |
| A second `not` is a syntax error | `if not not a==b echo x` | Run |
| A `)` outside a block hides the rest of its line | `) if a==b echo x` has no `if` | Run |

## Comment and label rules

| Rule | Example | Level |
| ---- | ------- | ----- |
| `rem` hides operators on its line | `rem a && echo b` has no operator | Run |
| `rem` with one argument that ends in `^` joins the next line | `rem foo^⏎if a==b echo x` has no `if` | Run |
| `rem` with a space before the final `^` does not | `rem foo ^⏎if a==b echo x` has one `if` | Run |
| `rem` inside a block hides a `)` on its line | `REM ) else if 1==2 (` opens and closes nothing | Run |
| A label or `::` line hides operators, but `^` at its end joins the next line | `:: c ^⏎if a==b echo x` has no `if` | Run |
| A redirection before a label turns the rest of the line into code | `>nul :lab && echo x` has one `&&` | Run |
| In a block, the line after a label line is always a command | `:x⏎:y && echo b` has one `&&` | Run |
| In a block, `(` right after a label line does not open a block | `:x⏎(if c==d echo e)` has no inner `if` | Run |
| A label line directly before the closing `)` is a syntax error | `if a==b (⏎:: x⏎)` | Run |
| The search for a label starts after the current statement and wraps to the top | The second of two equal labels can win | Read, Reported |
| Label names compare without case, on the first 127 characters | `call :AbC` finds `:aBc` | Read |
| A target ends at a space, `,`, `;`, `=`, `+`, or `:` | `call :a+x`, `call :a=1`, and `call :a:b` find `:a` | Read |
| A label line ends at a space, `+`, `:`, `&`, `<`, `>`, or a pipe | `:a(x)` is the label `a(x)`, so `call :a` does not find it | Read |
| Spaces and `,`, `;`, `=` may come before and after the colon of a label line | `;:a` and `: a` are the label `a` | Read |
| `^` in a label line escapes the next character | `:a^b` is the label `ab` | Read |
| `call` accepts a doubled colon and `goto` does not | `call ::a` finds `:a`, but `goto ::a` does not | Read; the `call` half is also Reported |

## Where codeint 0.16.0 is wrong

Every row below is an owned case in `plugins/languages/batch/tests/cmd_oracle/cases.rs`, run by the `windows` CI job in `.github/workflows/ci.yml`.
Known mistakes are listed as expected differences, so the job passes now and fails when a listed case starts to match or an unlisted case differs.

| Case | `cmd.exe` code | codeint 0.16.0 | Level |
| ---- | -------------- | -------------- | ----- |
| `echo a ^⏎&& echo b` | no `&&` | one `&&` | Run |
| `echo a &^⏎ for %%A in (a) do echo b` | no `for` | one `for` | Run |
| `rem foo ^⏎if a==b echo x` | one `if` | none | Run |
| `:: c ^⏎if a==b echo x` | no `if` | one `if` | Run |
| `,;= if a==b echo x` | one `if` | none | Run |
| a tab and a vertical tab before `if a==b echo x` | one `if` | none | Run |
| `if(1==1) (echo p)` | one `if` | none | Run |
| `if;a==b echo x` and `for,%%a in (d) do echo x` | one `if`, one `for` | none | Run |
| `if/i a==b echo x`, `for/l %%a in (1,1,2) do echo x`, `if.exe a` | plain commands | one `if` or `for` each | Run |
| `if /? && echo x` and `for /? && echo x` | one `&&` | `&&` and the keyword | Run |
| `rem /? && echo x` | one `&&` | none | Run |
| `REM ) else if 1==2 (` in a block | a comment | one `if` | Run |
| `:x⏎:y && echo b` in a block | one `&&` | none | Run |
| `:x⏎(if c==d echo e)` in a block | no inner `if` | one `if` | Run |
| `call ::a`, `call :a+x`, `call :a=1`, `call :a:b`, `call ;:a` with the label `:a` | finds the label | no subroutine | Read |
| `call :a` with the label `: a` or `;:a`, and `call :ab` with the label `:a^b` | finds the label | no subroutine | Read |
| `call :a` with the label `:a(x)` | does not find it | a subroutine `:a` | Read |

codeint also counts decision points in some scripts that `cmd.exe` code rejects, for example `if not not a==b echo x`.
That is not listed as a mistake, because such a script does not run past that statement.

### Label line ending in `^`

[ADR 0064](../adr/0064-prove-batch-with-reactos-and-cmd.md) left one question for the Windows CI job to settle: what a label line that ends in `^` means for the next line.
The answer depends on how control reaches the label.
The `windows` job tests both control paths with owned scripts, and real `cmd.exe` confirmed both:

| Case ID | Script shape | `cmd.exe` behavior | codeint 0.16.0 | Status |
| ------- | ------------ | --------------------------- | -------------- | ------ |
| `label_caret_fallthrough` | `:lab ^⏎if 1==1 echo ...` reached by fallthrough | Joins the next line onto the label line; `if` does not run (`0` decision points) | `1` decision point (expected difference for `#1001`) | Confirmed on Windows Server 2025 |
| `label_caret_called` | `call :lab` jumping to `:lab ^⏎if 1==1 echo ...` | Label search stops at the line end of `:lab ^`; next line runs (`1` decision point in `:lab`) | `1` decision point in `:lab` (matches) | Confirmed on Windows Server 2025 |

If real `cmd.exe` on Windows prints different markers for either case, the `windows` job fails with the input, the expected markers, and the actual `cmd.exe` output.

## Conflicts between sources

Each row below is a case in `plugins/languages/batch/tests/cmd_oracle/cases.rs`, except `0xFF`.

| Question | Claim | Counter-claim | Windows CI case |
| -------- | ----- | ------------- | --------------- |
| Do `&&` and "or" bind equally? | Nurt: yes, from left to right | `cmd.exe` code (Run) and batch-spec: `&&` binds tighter | `conflict_and_binds_tighter_than_or` |
| Which of two equal labels wins? | Nurt: the first in the file | `cmd.exe` code (Read) and Stack Overflow: the next one after the current position | `conflict_duplicate_label_picks_next_after_call` (expected difference for `#1004`) |
| Is `for /f tokens^=1^,2 delims^=, %%a in (data.txt) do echo %%a` valid? | batch-spec: yes | `cmd.exe` code (Run): syntax error, because the space splits the options | `conflict_for_f_unescaped_space_is_syntax_error` (and `conflict_for_f_escaped_space_parses_and_runs`) |
| Is a lone `)` an error? | batch-spec: yes | `cmd.exe` code (Run), Stack Overflow, and Nurt: the line is ignored | `conflict_lone_close_paren_hides_line` |
| Do bad `for /f` options such as `"tokens=0"` fail the parse? | batch-spec: yes | `cmd.exe` code (Run) parses them; an error can still come at run time | `conflict_for_f_bad_options_parse_ok_until_runtime` |
| Is `0xFF` a delimiter between words? | Stack Overflow: yes | Not testable in the emulator; it depends on the code page | Cannot be a codeint-compared case; see below |
| Does a label that spans a 512-byte boundary in a file with LF line ends get lost? | DosTips: yes | Nurt calls it a defect and does not copy it | `conflict_lf_label_spanning_512_byte_boundary` |

Why `0xFF` cannot be a case: a file with raw byte `0xFF` is invalid UTF-8 and depends on the active Windows OEM code page.
The Batch Language plugin accepts only UTF-8 `&str` input, and code pages other than UTF-8 are outside scope under `Not covered`.
For `conflict_for_f_unescaped_space_is_syntax_error`, the job requires `cmd.exe` to reject the script and codeint to lower it successfully.
For `conflict_lf_label_spanning_512_byte_boundary`, `:target` starts 510 bytes after the `call` line ends.
The job expects `cmd.exe` to miss the label and codeint to report a subroutine (expected difference `#1004`).

## Not covered

- The values that expansion gives: substring, replacement, modifiers, and dynamic variables.
- Number parsing in `set /a`, `if`, and `for /l`.
- Code pages other than UTF-8, and reading past a `0x1A` byte.
- Command extensions turned off, and the rules of the interactive prompt.
- Older Windows versions.
- The output and exit codes of each command.
