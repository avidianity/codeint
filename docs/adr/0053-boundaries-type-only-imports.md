---
status: accepted
---

# Import boundaries evaluate type-only imports by default with `allow_type_only`

The Owner decided this on 2026-12-13 for issue #850.

## Context

`codeint` previously evaluated Import boundaries (`boundaries`) over `CodeModel.runtime_imports` only.
When a `domain` module imported types from `infrastructure` using TypeScript `import type` or Python `if TYPE_CHECKING:` blocks, the architectural layering was violated in source code, yet `boundaries` reported zero Findings.
Teams also lacked a way to permit type-only imports from a target zone while still forbidding runtime value imports from that zone.

In addition, `boundaries.preset` offered only `layered` and `hexagonal`, leaving two widely used frontend architectures (`feature-sliced` and `bulletproof`) without built-in presets.

## Decision

**Evaluate `CodeModel.type_only_imports` in Import boundaries by default, add `allow_type_only` on `boundaries.rules[]`, bump `Metric::Boundaries` to version `6`, and add `feature-sliced` and `bulletproof` built-in presets.**

- **Default evaluation of type-only imports**: `Boundaries::measure` evaluates both `SourceSetModel.runtime_imports` and `SourceSetModel.type_only_imports`.
  Existing configurations automatically catch architectural layering violations introduced through type-only imports without requiring an opt-in flag.
- **Per-rule `allow_type_only`**: Each rule in `boundaries.rules` may set `allow_type_only` to a list of target zone names (or `"*"`) that the source zone may import via type-only imports while runtime value imports remain governed by `allow` or `deny`.
  A rule may set `allow_type_only` alongside `allow`, `deny`, `allow_external`, or `deny_external`, or by itself (which keeps a preset's internal `allow`/`deny` rule for that `from` zone intact).
  `public_files` encapsulation still applies to cross-zone type-only imports permitted by `allow_type_only`.
  When external-package rules (`allow_external` or `deny_external`) are configured, external type-only imports are evaluated against them as well.
- **Metric version bump**: Because existing configurations can now report additional Findings from type-only imports and count resolved type-only imports in `resolved_imports`, `Metric::Boundaries` bumps from version `5` to version `6`.
  Repositories refresh their Baseline and Ratchet snapshots cleanly instead of silently comparing v5 and v6 ratios.
- **Built-in presets**: `boundaries.preset` accepts `"feature-sliced"` (`app`, `pages`, `widgets`, `features`, `entities`, `shared`) and `"bulletproof"` (`app`, `features`, `shared`) next to `"layered"` and `"hexagonal"`.
  `BoundaryPreset::detect` inspects all four presets when suggesting a starter preset in `codeint init`.

## Considered options

- **Keep type-only imports ignored by default and add an opt-in `check_type_only: true` toggle.**
  Rejected: leaving type-only boundary violations silent by default means teams adopting `boundaries` miss leaky type dependencies until they discover and enable a second flag.
  Checking type-only imports by default and offering `allow_type_only` where type sharing is intentional matches how architectural boundaries are expected to work.

## Consequences

- `Metric::Boundaries` advances to version `6`, requiring a one-time refresh of `.codeint/baseline.json`, `.codeint/ratchet.json`, and `crates/cli/tests/snapshots/finding-id-stability.json`.
- `codeint guard` reports `allowed_type_only_targets` when a zone is denied for runtime imports but allowed for type-only imports.
- Repositories with intentional cross-zone type imports add `allow_type_only` to the corresponding rule in `boundaries.rules`.
