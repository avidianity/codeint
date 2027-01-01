# How to use and change the Windows Batch Language plugin

## Call the plugin

```rust
use codeint_lang_batch::{
    BATCH_FLAGGED_RULES, BATCH_HAZARD_RULES, Batch, flagged_line_rules, hazard_line_rules,
};
use codeint_model::{LanguagePlugin, RepoPath};

let plugin = Batch;
let path = RepoPath::new("scripts/build.bat")?;
let source = "@echo off\nsetlocal\necho ok\n";
let model = plugin.lower(&path, source, None)?;
```

- `plugins/languages/batch` (`codeint-lang-batch`, plugin name `batch`) is a built-in Language plugin for `.bat` and `.cmd` files under `#![forbid(unsafe_code)]`.
- Extension checks match `.bat` and `.cmd` case-insensitively while `extensions()` reports canonical lowercase `["bat", "cmd"]`.
- `has_imports` is `false`, `has_hazard_rules` is `true`, `has_scope_analysis` is `false`, `known_dialects` is empty, and `known_framework_profiles` is empty.
- `lower` ignores the optional `dialect` argument and returns `LowerError::UnsupportedFile` for unsupported paths.

## Lexing and Source sets

- `src/lexer.rs` is a zero-`unsafe` hand-written lexer for Windows Batch scripts.
- It strips a leading UTF-8 BOM, handles `REM` / `@REM` and `::` comments, caret `^` escapes and line continuations, `%var%` / `%%i` / `%~dp0` / delayed `!var!` expansions, double-quoted strings, parenthesized `if` / `for` blocks, and `:Label` declarations.
- Unclosed parenthesized blocks and parenthesized blocks nested deeper than 256 levels return `LowerError::Unparsable`.
- `src/source_set.rs` classifies each file in this priority order:
  1. `Vendored` when any folder segment is `vendor` or `third_party` (case-insensitive).
  2. `Generated` when a leading `REM` or `::` header comment matches a generated-file marker (`code generated`, `do not modify by hand`, `this file is generated`, or the shared markers in `codeint-model`).
  3. `Test` when any folder segment is `test`, `tests`, `spec`, or `specs`, or when the stem starts with `test_`, ends with `_test`, or ends with `.test` (case-insensitive).
  4. `Production` otherwise.

## Subroutines, tokens, and Flagged lines

- `src/functions.rs` promotes `:Label` declarations targeted by `call :Label` (case-insensitive) into subroutine `Function` entries and groups remaining top-level executable lines into `<script>`.
- Plain `goto` targets stay part of `<script>` or their enclosing subroutine rather than becoming separate functions.
- `src/functions/cognitive.rs` computes nesting-weighted Cognitive complexity across `if`, `else if`, `else`, `for`, `&&`/`||` chains, non-`:eof` `goto` jumps, and recursive `call :Label` invocations.
- `src/lib.rs` emits normalized Duplication tokens with ASCII-lowercased hashes for Batch keywords, operators, redirects, and short switches, excluding comments and newlines.
- `src/flagged.rs` exports `BATCH_FLAGGED_RULES` and `flagged_line_rules()` with three Flagged line rules:
  - `else-after-return`
  - `redundant-echo-off`
  - `unnecessary-goto-next-line`

## Hazard line rules

- `src/hazards.rs` exports `BATCH_HAZARD_RULES` and `hazard_line_rules()` with ten Hazard line rules:
  - `missing-setlocal`
  - `double-colon-in-block`
  - `bare-exit-without-b`
  - `if-errorlevel-zero`
  - `percent-var-in-block`
  - `unguarded-destructive-delete`
  - `unchecked-cd`
  - `hardcoded-secret`
  - `insecure-tls-download`
  - `pipe-download-to-shell`

## Project policy and Reference ranges

- `Batch` implements `codeint_model::ProjectPolicy::file_script_binaries` (`src/script_binaries.rs`) to extract `npx`, `bunx`, and `pnpm exec` invocations (including `call`-wrapped commands) from `scripts/*.bat` and `scripts/*.cmd`.
- `reference_ranges` returns an empty set (`ReferenceRanges::default()`) because the exhaustive `200+`-star `language:Batchfile` walk yielded `29` qualifying repositories out of `232`, below the `30`-repository minimum in [ADR 0035](../../../docs/adr/0035-stratified-100-repository-reference-panels.md) ([ADR 0058](../../../docs/adr/0058-batch-corpus-and-reference-ranges.md)).
