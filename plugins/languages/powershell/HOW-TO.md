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
- `has_imports`, `has_hazard_rules`, and `has_scope_analysis` are currently `false`, `flagged_line_rules` and `hazard_rules` are empty, and `reference_ranges` returns an empty set until calibration.

## Lexer

- `src/lexer.rs` and `src/lexer/strings.rs` implement a hand-written zero-`unsafe` scanner following [ADR 0029](../../../docs/adr/0029-hand-written-lexers.md).
- It strips a leading UTF-8 BOM, handles backtick escapes and line continuations, ignores `#` line comments, `#Requires` directives, and `<# ... #>` block comments when counting `source_lines`, and collects leading header comments for `Generated` Source set detection.
- It scans single-quoted strings, double-quoted strings with embedded `$(...)` subexpressions, verbatim `@'...'@` and expandable `@"..."@` here-strings, Unicode smart quotes and dashes, variables (`$var`, `${var}`, `$script:x`, `@splat`), dash operators and switches, redirections, numbers, and balanced delimiters with a 256-level nesting cap.
- Malformed constructs (unterminated strings, here-strings, block comments, braced variables, subexpressions, unmatched delimiters, or excessive nesting) return `LowerError::Unparsable` without panicking.

## Functions, complexity, and Duplication tokens

- `src/functions.rs` extracts `function`, `filter`, `workflow`, and `configuration` declarations, `class` methods and constructors (`ClassName.MethodName`), and top-level executable statements as `<script>`, excluding nested callable and type bodies from their parent `source_lines` and complexity.
- Cyclomatic `decision_points` count `if`, `elseif`, non-default `switch` clauses, `for`, `foreach` loops (excluding pipeline `| foreach` aliases), `while`, `do..while`/`do..until` (counted once), `catch`, `trap`, `-and`, `-or`, `-xor`, `&&`, `||`, `??`, `??=`, and ternary `? :` (excluding pipeline `?` aliases).
- `src/functions/cognitive.rs` computes nesting-weighted Cognitive complexity across control-flow blocks, flat `elseif`/`else`, logical operator runs, inline scriptblocks, labeled `break`/`continue`, and direct case-insensitive recursion.
- `src/lib.rs` emits Duplication tokens from non-trivia tokens, flattening embedded `$(...)` subexpressions in line order and lowercasing keywords, operators, switches, and `$true`/`$false`/`$null` literals before hashing.
- Named callables record `Some(TokenRange)` in `function_token_spans`; `<script>` records `None`.

## Source sets

- `src/source_set.rs` classifies files in priority order:
  1. `Vendored` when any folder segment is `vendor` or `third_party`.
  2. `Generated` when the filename ends with `.designer.ps1` (case-insensitive) or a leading header comment matches a generated-file marker.
  3. `Test` when any folder segment is `test`, `tests`, `spec`, or `specs` (case-insensitive) or the filename ends with `.tests.ps1`, `.test.ps1`, or `.spec.ps1` (or `.psm1`, case-insensitive).
  4. `Production` otherwise.
- `is_tooling_file` marks `build.ps1`, `psakefile.ps1`, `install.ps1`, and `*.build.ps1` (case-insensitive).
