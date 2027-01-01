# Windows Batch

codeint ships a built-in `batch` Language plugin that measures every `.bat` and `.cmd` file with no configuration required.
Extension matching is ASCII case-insensitive, so `.BAT` and `.CMD` files are measured alongside lowercase files on every platform.
It measures Erosion, Cognitive complexity, Duplication, Verbosity, File size, Function size, and Hazards.
Batch has no imports in v1, so Import cycles, Import boundaries, Orphan files, and Dependency hygiene are absent for Batch scripts rather than `0`.
The `batch` plugin uses a hand-written zero-`unsafe` lexer and adds no external parser dependency.

## What counts as a function

- **Subroutines**: each `:Label` declaration at parenthesis depth `0` targeted by `call :Label` (case-insensitive) in the same file is one function named `:Label` (excluding `:eof`).
  Its span runs from `:Label` through its terminating top-level `goto :eof` or `exit` (unless immediately followed by a local `goto` label), or to the line before the next subroutine label or end of file.
  Plain `goto` labels that are never called via `call :Label` stay inside `<script>` or their enclosing subroutine.
- **Top-level script body**: executable commands outside `:Label` subroutines form one extra function named `<script>`.
  A flat script with no subroutines still appears in Erosion and Cognitive complexity.
- **Decision points**: `if`, `for`, `&&`, and `||` each add `1`.
  Nested parenthesized `if`, `else`, `else if`, and `for` blocks raise Cognitive complexity by their nesting depth, and non-`:eof` `goto` jumps and recursive `call :Label` invocations each add `1`.
- **Source lines**: `REM` and `@REM` comments, `::` comments, and blank lines are not source lines.
  A leading UTF-8 BOM is stripped, and caret (`^`) line continuations, double-quoted strings, parenthesized blocks, and `%var%`, `%%i`, `%~dp0`, and delayed `!var!` expansions are read without false syntax errors.
  Unclosed parenthesized blocks and parenthesized blocks nested deeper than 256 levels make the file unparsable.

## Source sets

After checking any `source_sets` globs in the configuration file (which always override built-in rules), the `batch` plugin classifies each file as follows:

- **Vendored**: any file under a `vendor/` or `third_party/` folder.
- **Generated**: any file whose leading `REM` or `::` header comment contains a generated-file marker (`code generated`, `do not modify by hand`, `this file is generated`, `@generated`, `GENERATED CODE`, or `DO NOT EDIT`).
- **Test**: any file under a `test/`, `tests/`, or `spec/` folder, or any file named `test_*.bat`, `*_test.bat`, or `*.test.bat` (and the same names with `.cmd`, case-insensitive).
- **Production**: every other `.bat` or `.cmd` file.

## Workspace packages and script binaries

Batch files have no manifest of their own.
Each Batch file belongs to the enclosing Workspace package that another Language plugin declares, such as a `package.json` workspace, a `Cargo.toml` member, or a `.csproj` folder.
Select one Workspace package with `--package <path>`.
In repositories with `scripts/*.bat` or `scripts/*.cmd`, codeint extracts `npx`, `bunx`, and `pnpm exec` invocations (including `call`-wrapped commands) for `unlisted_binaries` checks.

## Inline suppressions

Inline suppressions use standard Batch comment prefixes:

```bat
REM codeint-ignore-next-line unchecked-cd -- caller verifies working directory
cd build
```

Both `REM` (or `@REM`) and `::` prefixes support `codeint-ignore-next-line` and `codeint-ignore-file`.

## Flagged line rules (Verbosity)

| Rule | Matches |
| ---- | ------- |
| `else-after-return` | An `else` (not `else if`) after an `if (...)` branch that unconditionally ends in `exit` or `goto :eof` |
| `redundant-echo-off` | A top-level unconditional `echo off` after echo is already off (reset by `echo on`) |
| `unnecessary-goto-next-line` | An unconditional `goto` (other than `goto :eof`) whose target `:Label` sits on the immediately following code line |

## Hazard line rules (Hazards)

| Rule | Matches |
| ---- | ------- |
| `missing-setlocal` | The first top-level `set` variable assignment outside `setlocal` / `endlocal`, leaking environment variables into the caller's shell |
| `double-colon-in-block` | A `::` comment inside a parenthesized `(...)` block, which causes `cmd.exe` parse failures and dropped commands |
| `bare-exit-without-b` | `exit` without `/b`, terminating the caller's shell or CI runner instead of returning an exit code |
| `if-errorlevel-zero` | `if errorlevel 0` (including `if not errorlevel 0`), which tests `errorlevel >= 0` rather than equality with `0` |
| `percent-var-in-block` | Reading `%VAR%` inside a parenthesized `(...)` block after `set VAR=...` modified that variable in the same or an enclosing block without delayed expansion (`!VAR!`) |
| `unguarded-destructive-delete` | `rmdir` or `rd` with `/s` and `/q`, or `del` or `erase` with `/s` and `/q` or `/f`, targeting a variable expansion (other than `%~dp0`-anchored paths) that is unquoted or lacks an `if defined` or empty-string guard |
| `unchecked-cd` | `cd` or `chdir` with a target directory not followed by `&&`, `\|\|`, or an immediate `if` check on `errorlevel`, `%ERRORLEVEL%`, or `!ERRORLEVEL!` |
| `hardcoded-secret` | A non-placeholder literal assigned with `set` to a sensitive variable name (such as `password`, `secret`, `token`, or `api_key`), or a word with a known secret token prefix |
| `insecure-tls-download` | `curl -k`, `curl --insecure`, `wget --no-check-certificate`, or `powershell` / `pwsh` arguments containing `SkipCertificateCheck` or `ServerCertificateValidationCallback` |
| `pipe-download-to-shell` | `curl` or `wget` piped into `cmd`, `powershell`, or `pwsh`, `powershell` / `pwsh` download-and-execute (`irm` / `iwr` / `Invoke-RestMethod` / `Invoke-WebRequest` / `DownloadString` with `iex` / `Invoke-Expression`), or `certutil -urlcache` chained into `cmd`, `call`, `start`, `powershell`, or `pwsh` |

Each Hazard line Finding reports only its path, line, and rule name, never the source text, so `hardcoded-secret` never copies a secret into a report or CI log.
Turn off any rule in `hazards.disabled_rules`:

```jsonc
{
  "hazards": {
    "disabled_rules": ["unchecked-cd", "bare-exit-without-b"]
  }
}
```

## Reference ranges

Batch Reference ranges remain unpublished (`ReferenceRanges::default()`) and are omitted from reports.
An exhaustive [ADR 0035](../adr/0035-stratified-100-repository-reference-panels.md) walk of all `232` public non-fork, non-archived `200+`-star `language:Batchfile` repositories on GitHub (`2027-01-01`) yielded `29` qualifying repositories (`22` Small, `5` Medium, `2` Large), below ADR 0035's `30`-repository publication minimum.
Following ADR 0035, codeint keeps the `200+`-star quality floor rather than publishing sub-threshold ranges.
See [ADR 0058](../adr/0058-batch-corpus-and-reference-ranges.md) for the pinned CI corpus verification and full candidate walk.
