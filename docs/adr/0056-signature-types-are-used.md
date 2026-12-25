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
  When a function or a method has overloads, only the overloads count, because callers cannot see the implementation signature.
  A parameter property in an overloaded constructor still counts, because it declares a class member.
- When an export has a type annotation, only the annotation counts.
- When an export has no type annotation, the initializer gives the shape, and only the types in the type of the initializer count:
  - The type of an assertion, a type argument, and the whole signature of a function or class that the initializer holds.
  - For a direct call of a local function, only its return type; for `new` with a local class, the class.
  - A library is a name that the file imports, or a constant that the file reads or calls from one.
    For a direct call of a library function, the type arguments, the local functions, classes, and components passed to it, as in `memo(Card)`, assertions in the arguments, and only the return type of an inline callback.
    `memo`, `forwardRef`, and `defineComponent` return the component they get, so the props of an inline component also count.
  - For a method call such as `rows.map(toId)`, and for a call of any function that is neither local nor from a library, such as `Number(value as Entry)`, `setTimeout(tick, 1)`, or a constant that renames a built-in, only the type arguments and the return type of the callback.
    The rule asks only whether the function comes from a library, so codeint needs no list of built-ins.
  - A property read or a method call keeps the types of its object only when the object comes from a library, because library builders such as `rpc.procedure` carry their types.
    For every other object, such as `cache` in `cache.size` or `cache.has(key)`, neither its type nor an assertion inside it counts.
  - Destructuring is a property read, except that a destructured call of a local function gives the return type of that function.
  - `satisfies` checks a value but does not give the value its type, so its type does not count.
- A type and a value with the same exported name are separate parts.
  A signature keeps the type part, `typeof` names the value part, and an unused value stays a Finding in either declaration order.
- A name from `infer`, a type parameter, or a type declared in a namespace hides an outer export with the same name.
- The props of a Vue, Svelte, or Astro component belong to the signature of its implicit default export.
- The rule follows chains, also through types that the file does not export, and it stops at an unused exported value.
- Only types are kept; exported values still need an importer.
- The Language plugin puts one graph for each file in `FileExports::signatures`, and it includes the names that the file does not export.
  The names of one destructured declaration share one node, so the plugin reads the initializer once.
  The core walks that graph once from all used exports, so the cost grows with the size of the file and not with the number of exports times the number of types.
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
- The call rules read names and import statements, not types.
  A type that reaches an export only through the generic result of a library call, or through a local wrapper function without a return type annotation, is still a Finding.
  The same is true for a type that a read from a built-in container returns, as in `cache.get(key)`, and for a type that only an argument gives to a built-in, as in `new Set(rows as Entry[])`.
- A read of a primitive member from a library result, such as `client.get<Entry>().status`, still keeps `Entry`.
- A type that a signature reaches only through an unexported interface inside a namespace is still a Finding, because the plugin reads only the exported members of a namespace.
- Three more shapes are not read, so a type that only they name is still a Finding: `f.bind(null)`, an asserted value inside a destructured literal such as `export const [used] = [value as Entry]`, and a `declare module` block.
- `export_hygiene.private_type_leaks` reads the same signatures, so it no longer reports a type that only the initializer of an annotated export or parameter, or the implementation signature of an overload, names.
  It can also report more: a private type that an arrow function in a class property names, as in `run = (job: Job) => job.id`, is now a leak, because callers see that property.
- `export_hygiene.test_only_exports` is unchanged.
