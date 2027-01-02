# How to use and change the PowerShell Language plugin

## Call the plugin

```rust
use codeint_lang_powershell::PowerShell;
use codeint_model::{LanguagePlugin, RepoPath};

let plugin = PowerShell;
let path = RepoPath::new("scripts/Deploy.ps1")?;
let source = "function Invoke-Deploy { Write-Output 'ok' }\n";
let model = plugin.lower(&path, source, None)?;
```

- `plugins/languages/powershell` (`codeint-lang-powershell`, plugin name `powershell`) is a built-in Language plugin for `.ps1` and `.psm1` files under `#![forbid(unsafe_code)]`.
- Extension matching accepts `.ps1` and `.psm1` ASCII case-insensitively while `extensions()` reports canonical lowercase `["ps1", "psm1"]`.
- `lower` ignores the optional `dialect` argument and returns `LowerError::UnsupportedFile` for unsupported paths (such as `.psd1` manifests or non-PowerShell files).
- `has_imports` and `has_hazard_rules` are `true`, `has_scope_analysis` is `false`, and `reference_ranges` returns the calibrated 100-repository PowerShell Reference ranges ([ADR 0061](../../../docs/adr/0061-powershell-reference-ranges.md)).

## Lexer

- `src/lexer.rs` and `src/lexer/strings.rs` implement a hand-written zero-`unsafe` scanner following [ADR 0029](../../../docs/adr/0029-hand-written-lexers.md).
- It strips a leading UTF-8 BOM, handles backtick escapes and line continuations, excludes `#` line comments, `#Requires` directives, and `<# ... #>` block comments when counting `source_lines`, records `#Requires` directives for import extraction, and collects leading header comments for `Generated` Source set detection.
- It scans single-quoted strings, double-quoted strings with embedded `$(...)` subexpressions, verbatim `@'...'@` and expandable `@"..."@` here-strings, Unicode smart quotes and dashes, variables (`$var`, `${var}`, `$script:x`, `@splat`), dash operators and switches, redirections, numbers, and balanced delimiters with a 256-level nesting cap.
- `src/lexer/strings.rs` takes the body of each `$(...)` in an expandable string by counting parentheses, and removes one level of double-quote escaping when a double-quoted string holds it. A nested `Scanner` then reads that body, so no other scanner handles outer escapes.
- Malformed constructs (unterminated strings, here-strings, block comments, braced variables, subexpressions, unmatched delimiters, or excessive nesting) return `LowerError::Unparsable` without panicking.

## Functions, complexity, and Duplication tokens

- `src/functions.rs` extracts `function`, `filter`, `workflow`, and `configuration` declarations, `class` methods and constructors (`ClassName.MethodName`), and top-level executable statements as `<script>`, excluding nested callable and type bodies from their parent `source_lines` and complexity.
- Cyclomatic `decision_points` count `if`, `elseif`, non-default `switch` clauses, `for`, `foreach` loops (excluding pipeline `| foreach` aliases), `while`, `do..while`/`do..until` (counted once), `catch`, `trap`, `-and`, `-or`, `-xor`, `&&`, `||`, `??`, `??=`, and ternary `? :` (excluding pipeline `?` aliases).
- `src/functions/cognitive.rs` computes nesting-weighted Cognitive complexity across control-flow blocks, flat `elseif`/`else`, logical operator runs, inline scriptblocks, labeled `break`/`continue`, and direct case-insensitive recursion.
- `src/lib.rs` emits Duplication tokens from non-trivia tokens, marking `using`, `Import-Module`/`ipmo`, and `Export-ModuleMember` statements as `TokenKind::ImportOrExport`, flattening embedded `$(...)` subexpressions in line order, and lowercasing keywords, operators, switches, and `$true`/`$false`/`$null` literals before hashing.
- Named callables record `Some(TokenRange)` in `function_token_spans`; `<script>` records `None`.

## Manifests, imports, and entry points

- `src/manifest.rs` claims `.psd1` files through `manifest_paths` (excluding `vendor`, `third_party`, `node_modules`, and `.git`) and parses module manifests in `analyze_manifests` without lowering `.psd1` files as executable code.
- Valid module manifests parse `RootModule` (falling back to legacy `ModuleToProcess`), `NestedModules`, `ScriptsToProcess`, `RequiredModules` (strings and `ModuleSpecification` hashtables), `FunctionsToExport`, `CmdletsToExport`, and `AliasesToExport`; plain data `.psd1` tables without module keys are ignored, and malformed `.psd1` files are reported in `invalid_manifests`.
- Non-root module folders are reported as `workspace_packages`; external non-builtin, non-workspace `RequiredModules` entries become `DeclaredDep` (`DepKind::Runtime`) records.
- `src/imports.rs` extracts `runtime_imports` from `Import-Module` / `ipmo`, `using module`, `#Requires -Modules` / `#Requires -Module`, relative dot-sourcing (`. .\foo.ps1`, `. "$PSScriptRoot/foo.ps1"`, `. (Join-Path $PSScriptRoot ...)`), relative `&` script invocations, and `Get-ChildItem ... *.ps1` loaders paired with dynamic dot-sourcing.
- `src/resolution.rs` resolves relative files and directories case-insensitively to canonical repository paths, maps `.psd1` imports and workspace module names to their root/nested module files, classifies standard PowerShell modules as `Resolution::Builtin`, and resolves external modules while preserving declared `RequiredModules` casing.
- `src/entry_points.rs` discovers `RootModule` / `ModuleToProcess`, `NestedModules`, `ScriptsToProcess`, and unmanifested standalone `.psm1` files; `lower` sets `program_start = true` on `.ps1` scripts with top-level executable statements outside declarations and imports so active standalone scripts are not flagged as Orphan files.

## ProjectPolicy

- `src/test_counts.rs` implements `ProjectPolicy::count_tests` for Pester suites, counting active `It` blocks inside `Describe` / `Context` groups and `Should` / `Assert-MockCalled` / `Assert-VerifiableMock` assertions while excluding `-Skip`, `-Pending`, pending bodiless `It`, and empty `-ForEach @()` / `-TestCases @()` cases.
- `src/script_binaries.rs` implements `ProjectPolicy::file_script_binaries` for `npx`, `bunx`, and `pnpm exec` invocations inside `scripts/*.ps1` and `scripts/*.psm1` files.

## Source sets

- `src/source_set.rs` classifies files in priority order:
  1. `Vendored` when any folder segment is `vendor` or `third_party`.
  2. `Generated` when the filename ends with `.designer.ps1` (case-insensitive) or a leading header comment matches a generated-file marker.
  3. `Test` when any folder segment is `test`, `tests`, `spec`, or `specs` (case-insensitive) or the filename ends with `.tests.ps1`, `.test.ps1`, or `.spec.ps1` (or `.psm1`, case-insensitive).
  4. `Production` otherwise.
- `is_tooling_file` marks `build.ps1`, `psakefile.ps1`, `install.ps1`, and `*.build.ps1` (case-insensitive).

## Flagged line rules

- `src/flagged.rs` exports `POWERSHELL_FLAGGED_RULES`, `POWERSHELL_FLAGGED_RULE_CATALOG`, and `flagged_line_rules()` with six Flagged line rules:
  - `else-after-return`: `else` block after an `if`/`elseif` chain whose branches exit unconditionally via `return`, `throw`, or `exit`.
  - `if-else-returns-boolean`: `if`/`else` (or `if` followed by `return`) that only returns opposite `$true` and `$false` literals.
  - `ternary-yields-boolean`: ternary expression yielding opposite `$true` and `$false` literals.
  - `redundant-boolean-comparison`: explicit `-eq` or `-ne` comparison against `$true` or `$false`.
  - `useless-get-content`: `Get-Content` (or `gc`/`cat`/`type`) of a single plain file piped directly to `Select-String` (`sls`).
  - `catch-only-rethrows`: terminal `catch` block whose sole action is `throw`, `throw $_`, or `throw $PSItem`.

## Hazard line rules

- `src/hazards.rs` (with submodules `commands`, `blocks`, and `secrets`) exports `POWERSHELL_HAZARD_RULES`, `POWERSHELL_HAZARD_RULE_CATALOG`, and `hazard_line_rules()` with eleven Hazard line rules:
  - `invoke-expression`: dynamic `Invoke-Expression` or `iex` with a variable, interpolated string, subexpression, or pipeline input.
  - `download-to-invoke-expression`: remote download (`Invoke-RestMethod`, `Invoke-WebRequest`, `DownloadString`, etc.) piped or passed directly into `Invoke-Expression` or `iex`.
  - `execution-policy-bypass`: `Set-ExecutionPolicy` or `powershell`/`pwsh` disabling script execution policy with `Bypass` or `Unrestricted`.
  - `null-comparison-on-right`: equality or inequality comparison with `$null` on the right-hand side.
  - `suppressed-error-action`: `-ErrorAction SilentlyContinue`/`Ignore` without `-ErrorVariable`, or assigning `$ErrorActionPreference` to `SilentlyContinue`/`Ignore`.
  - `empty-catch-block`: `catch` block with no statements.
  - `insecure-tls`: `-SkipCertificateCheck`, permissive `ServerCertificateValidationCallback`, disabled `CheckCertificateRevocationList`, weak `SecurityProtocol` (`Ssl3`, `Tls`, `Tls11`), or `curl -k` / `wget --no-check-certificate`.
  - `plaintext-credential`: `ConvertTo-SecureString -AsPlainText` or `NetworkCredential`/`PSCredential` constructed with a string literal password.
  - `hardcoded-secret`: non-placeholder secret literal assigned to a sensitive variable or hashtable key, or matching a known secret prefix.
  - `array-addition-in-loop`: `+=` on an array-initialized variable or object/array literal inside a loop or `ForEach-Object` block.
  - `unguarded-remove-item`: `Remove-Item -Recurse -Force` on an unguarded variable path.
