---
status: accepted
---

# Types that a used export's signature names

This decision resolves issue #937.

## Context

`unused_exports` reports an exported type that no other reachable Production file imports.
A caller often uses such a type without an import: it calls `openSetup()` and reads the returned `Enrollment`.
TypeScript needs the type exported when another module must name it, for example for declaration files, so each Finding asked for a harmful change.
`ignore_exports_used_in_file` stopped the Findings, but it also hid types and values that only a function body uses.

## Decision

**An exported type is kept when the signature or public shape of a used or kept export in the same file names it.**

- The signature covers parameters, return types, component props, public and protected class members, type arguments, `extends` and `implements` clauses, and alias bodies.
  Function bodies and private class members do not count.
- When an export has no type annotation, its initializer gives the shape: the type arguments and assertions in it, and the signatures of the local functions and components it wraps, as in `memo(Card)`.
- The props of a Vue, Svelte, or Astro component belong to the signature of its implicit default export.
- The rule follows chains, also through types that the file does not export, and it stops at an unused exported value.
- Only types are kept; exported values still need an importer.
- The Language plugin puts the links between exports in `FileExports::signature_types`, and the core follows them from the used exports.
  The core stays blind to TypeScript syntax, and the WIT Plugin contract does not change.
- `unused_exports` goes from Metric version 1 to 2, because [ADR 0023](./0023-metric-versioning.md) requires a new version when unchanged code gives a different ratio.

## Considered options

- **Turn on `ignore_exports_used_in_file` by default.**
  Rejected: it keeps every type and value that the file mentions anywhere, also in a function body.
- **Keep every type that any export's signature names.**
  Rejected: a type that only an unused export names is as unused as that export.
- **Resolve types with the TypeScript compiler.**
  Rejected: it needs a full type check of the repository, which breaks the performance budget.

## Consequences

- A repository that upgrades runs `codeint baseline update` and `codeint ratchet update` once when its state files hold `unused_exports` at version 1.
  `codeint state check` accepts that refresh and does not report the removed Findings as weakening.
- A return type that TypeScript infers from a function body is not seen, so a type that only such a body names is still a Finding.
- `export_hygiene.test_only_exports` is unchanged.
