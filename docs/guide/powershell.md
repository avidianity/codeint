# PowerShell

codeint ships a built-in `powershell` Language plugin that measures every `.ps1` and `.psm1` file with no configuration required.
Extension matching is ASCII case-insensitive, so `.PS1` and `.PSM1` files are measured alongside lowercase files on every platform.
It measures Erosion, Cognitive complexity, Duplication, Verbosity, Import cycles, Import boundaries, Orphan files, Unresolved imports, File size, Function size, Test gap, Dependency hygiene, and Hazards.
The `powershell` plugin uses a hand-written zero-`unsafe` lexer and adds no external parser dependency.

## What counts as a function

- **Named callables**: each `function`, `filter`, `workflow`, and `configuration` declaration is one function with its own name.
  Class methods and constructors are named `ClassName.MethodName`.
  Nested callable and type bodies are excluded from their parent's `source_lines` and complexity.
- **Top-level script body**: executable statements outside named callables and classes form one extra function named `<script>`.
  A flat script with no function definitions still appears in Erosion and Cognitive complexity.
- **Decision points**: `if`, `elseif`, non-default `switch` clauses, `for`, `foreach` loops (excluding pipeline `| foreach` aliases), `while`, `do..while` and `do..until` (counted once), `catch`, `trap`, `-and`, `-or`, `-xor`, `&&`, `||`, `??`, `??=`, and ternary `? :` (excluding pipeline `?` aliases) each add `1`.
- **Cognitive complexity**: nested control-flow blocks and inline scriptblocks add nesting depth weight.
  `elseif` and `else` stay flat, logical operator runs add `1` per operator switch, and labeled `break`/`continue` and direct case-insensitive recursion each add `1`.
- **Source lines**: `#` line comments, `#Requires` directives, `<# ... #>` block comments, and blank lines are not source lines.
  A leading UTF-8 BOM is stripped, and backtick escapes, line continuations, single-quoted strings, double-quoted strings with `$(...)` subexpressions, verbatim `@'...'@` and expandable `@"..."@` here-strings, and Unicode smart quotes and dashes are read without false syntax errors.
  For example, ``"ids: $($ids -join `", ")"`` uses a backtick to open the separator string inside `$(...)`.
  A doubled quote does the same, so `"ids: $($ids -join "", "")"` is read the same way, and `"$($ids -join "")"` is unparsable, as it is in PowerShell.
  Unterminated strings, here-strings, block comments, braced variables, subexpressions, unmatched delimiters, or nesting deeper than 256 levels make the file unparsable.
  A double quote that stays escaped through more than 16 nested `$(...)` strings also makes the file unparsable.
- **Duplication**: `using`, `Import-Module`/`ipmo`, and `Export-ModuleMember` statements are excluded from clone matching.
  Keywords, operators, switches, and `$true`/`$false`/`$null` literals are lowercased before hashing so case variations match identically.

codeint dispatches files by extension, so extensionless scripts with `#!/usr/bin/env pwsh` shebangs are not measured.

## Module manifests (`.psd1`) and imports

codeint reads `.psd1` module manifests as metadata rather than lowering them as executable code, so manifest tables never skew Erosion, Cognitive complexity, or Duplication.
Plain data `.psd1` files without module keys are ignored, and malformed `.psd1` files are reported in `manifest_warnings` without stopping the run.

- **Workspace packages**: each non-root folder holding a module manifest `.psd1` becomes one Workspace package, selectable with `--package <path>`.
  Standalone `.ps1` files outside module folders belong to any enclosing Workspace package declared by another Language plugin.
- **Manifest fields**: codeint reads `RootModule` (falling back to `ModuleToProcess`), `NestedModules`, `ScriptsToProcess`, `RequiredModules` (both module name strings and `ModuleSpecification` hashtables), `FunctionsToExport`, `CmdletsToExport`, and `AliasesToExport`.
- **Tracked imports**: `Import-Module` (and alias `ipmo`), `using module`, `#Requires -Modules` / `#Requires -Module`, relative dot-sourcing (`. .\helper.ps1`, `. "$PSScriptRoot/lib/util.ps1"`, `. (Join-Path $PSScriptRoot 'lib' 'util.ps1')`), relative `&` script invocations, and `Get-ChildItem ... *.ps1` loaders paired with dynamic dot-sourcing.
- **Resolution and Dependency hygiene**: relative paths and directories resolve case-insensitively to canonical repository paths, and workspace module names map to their root and nested module files.
  Standard PowerShell modules (such as `Microsoft.PowerShell.*`, `CimCmdlets`, `PSReadLine`, `PowerShellGet`, `PackageManagement`, and `ThreadJob`) classify as built-in so they are never flagged as unlisted dependencies.
  External non-builtin `RequiredModules` entries become declared runtime dependencies for Dependency hygiene.
- **Entry points and Orphan files**: `RootModule` / `ModuleToProcess`, `NestedModules`, `ScriptsToProcess`, and unmanifested standalone `.psm1` files outside internal folders (`private`, `internal`, `lib`, `helpers`, `classes`, `build`, `dist`, `out`) are entry points.
  Any `.ps1` file with top-level executable statements outside declarations and imports receives `program_start`, so standalone scripts are not flagged as Orphan files while unused helper scripts still surface.
- **Script binaries**: in repositories with `scripts/*.ps1` or `scripts/*.psm1`, codeint extracts `npx`, `bunx`, and `pnpm exec` invocations for `unlisted_binaries` checks.

## Source sets and Tooling files

After checking any `source_sets` globs in the configuration file (which always override built-in rules), the `powershell` plugin classifies each file as follows:

- **Vendored**: any file under a `vendor/` or `third_party/` folder.
- **Generated**: any file ending in `.designer.ps1` (case-insensitive), or any file whose leading header comment contains a generated-file marker (`code generated`, `do not modify by hand`, `this file is generated`, `@generated`, `GENERATED CODE`, or `DO NOT EDIT`).
- **Test**: any file under a `test/`, `tests/`, `spec/`, or `specs/` folder (case-insensitive), or any file ending in `.Tests.ps1`, `.Test.ps1`, or `.Spec.ps1` (and `.psm1` equivalents, case-insensitive).
- **Production**: every other `.ps1` or `.psm1` file.

`build.ps1`, `psakefile.ps1`, `install.ps1`, and `*.build.ps1` (case-insensitive) are **Tooling files** (`is_tooling_file`).
They stay in the Production Source set for all Production Metrics and Hazards except Orphan files and `dev_in_production_dependencies`.

## Pester tests and Cobertura Test gap

Pester test suites (`*.Tests.ps1`) classify automatically into the Test Source set, and `codeint diff` counts active `It` blocks and `Should` / `Assert-MockCalled` / `Assert-VerifiableMock` assertions (excluding `-Skip`, `-Pending`, pending bodiless `It`, and empty `-ForEach @()` / `-TestCases @()` cases) for the `weakened_tests` Diff check.

codeint measures PowerShell **Test gap** from Pester Cobertura XML Coverage reports without running Pester.
Pester defaults to `JaCoCo`, which codeint does not support, so set `CodeCoverage.OutputFormat` to `Cobertura`:

```powershell
$config = New-PesterConfiguration
$config.CodeCoverage.Enabled = $true
$config.CodeCoverage.Path = './src'
$config.CodeCoverage.OutputFormat = 'Cobertura'
$config.CodeCoverage.OutputPath = './coverage/cobertura.xml'
Invoke-Pester -Configuration $config
```

Pass the report with `--coverage-report` or list it in `coverage_reports`:

```jsonc
{
  "coverage_reports": ["coverage/cobertura.xml"],
  "budgets": {
    "production": {
      "test_gap": 0.2,
    },
  },
}
```

See [Test gap](./test-gap.md) for path matching, nested function attribution, and new-file Budgets.

## Inline suppressions

Inline suppressions use standard PowerShell line or block comments:

```powershell
# codeint-ignore-next-line suppressed-error-action -- best-effort cleanup
Remove-Item $tempFile -ErrorAction SilentlyContinue
```

Both `#` line comments and `<# ... #>` block comments support `codeint-ignore-next-line` and `codeint-ignore-file`.

## Flagged line rules (Verbosity)

| Rule | Matches |
| ---- | ------- |
| `else-after-return` | An `else` block after an `if`/`elseif` chain whose branches exit unconditionally via `return`, `throw`, or `exit` |
| `if-else-returns-boolean` | An `if`/`else` statement (or `if` followed by `return`) that only returns opposite `$true` and `$false` literals |
| `ternary-yields-boolean` | A ternary expression yielding opposite `$true` and `$false` literals |
| `redundant-boolean-comparison` | An explicit `-eq` or `-ne` (including `-ieq`, `-ine`, `-ceq`, `-cne`) comparison against `$true` or `$false` |
| `useless-get-content` | `Get-Content` (or `gc`, `cat`, `type`) of a single plain file piped directly to `Select-String` (`sls`) |
| `catch-only-rethrows` | A terminal `catch` block whose sole action is `throw`, `throw $_`, or `throw $PSItem` |

## Hazard line rules (Hazards)

| Rule | Matches |
| ---- | ------- |
| `invoke-expression` | Dynamic `Invoke-Expression` or `iex` with a variable, interpolated string, subexpression, or pipeline input |
| `download-to-invoke-expression` | Remote download (`Invoke-RestMethod`, `Invoke-WebRequest`, `irm`, `iwr`, `curl`, `wget`, `DownloadString`, etc.) piped or passed directly into `Invoke-Expression` or `iex` |
| `execution-policy-bypass` | `Set-ExecutionPolicy` or `powershell` / `pwsh` / `Start-Process` disabling script execution policy with `Bypass` or `Unrestricted` |
| `null-comparison-on-right` | Equality or inequality comparison (`-eq`, `-ne`, `-ieq`, `-ine`, `-ceq`, `-cne`) with `$null` on the right-hand side instead of `$null -eq $var` |
| `suppressed-error-action` | `-ErrorAction SilentlyContinue` / `Ignore` / `0` without `-ErrorVariable`, or assigning `$ErrorActionPreference` to `SilentlyContinue`, `Ignore`, or `0` |
| `empty-catch-block` | A `catch` block with no statements that silently swallows exceptions |
| `insecure-tls` | `-SkipCertificateCheck`, permissive `ServerCertificateValidationCallback` returning `$true`, `CheckCertificateRevocationList = $false`, weak `SecurityProtocol` (`Ssl3`, `Tls`, `Tls11`), or `curl -k` / `curl --insecure` / `wget --no-check-certificate` |
| `plaintext-credential` | `ConvertTo-SecureString -AsPlainText`, or `NetworkCredential` / `PSCredential` constructed with a string literal password |
| `hardcoded-secret` | A non-placeholder secret literal assigned to a sensitive variable or hashtable key, or a literal matching a known secret token prefix |
| `array-addition-in-loop` | `+=` on an array-initialized variable or explicit array/object literal inside a loop or `ForEach-Object` block |
| `unguarded-remove-item` | Recursive forced `Remove-Item` (or `ri`, `rm`, `del`, `rd`, `erase`, `rmdir`) on a variable path without a prior null or empty guard |

Each Hazard line Finding reports only its path, line, and rule name, never the source text, so `hardcoded-secret` and `plaintext-credential` never copy a secret into a report or CI log.
Turn off any rule in `hazards.disabled_rules`:

```jsonc
{
  "hazards": {
    "disabled_rules": ["suppressed-error-action", "array-addition-in-loop"],
  },
}
```

## Reference ranges

Calibrated PowerShell Reference ranges come from a stratified panel of 100 public PowerShell repositories (10th to 90th percentile, [ADR 0061](../adr/0061-powershell-reference-ranges.md)):

| Metric | Reference range |
| ------ | --------------- |
| Erosion | 54.0% to 96.2% |
| Cognitive complexity | 50.7% to 92.8% |
| Duplication | 2.1% to 62.5% |
| Verbosity | 0.0% to 1.9% |
| Import cycles | 0.0% to 0.0% |

See [calibration provenance](../evaluation.md#reference-range-panels) for the dataset, `pwsh` oracle audit, and measured binary commit.
