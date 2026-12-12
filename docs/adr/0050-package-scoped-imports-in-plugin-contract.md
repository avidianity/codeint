---
status: accepted
---

# Plugin contract 0.7.0 carries package-scoped imports

## Context

A C# `global using` directive in one file brings a namespace into every file of the same project.
The 0.6.0 interface ties each runtime import to the single file that declares it.
A project whose `GlobalUsings.cs` imports `App.Models` therefore leaves `Models/Widget.cs` unreached when `Program.cs` uses `Widget` without its own `using`, and codeint reports a false Orphan file.
The C# plugin lowers one file at a time, so it cannot copy the import into other files itself.

## Decision

The 0.7.0 interface adds an `import-scope` enum with the cases `file` and `package`, and a `scope` field on each `import-edge`.
A `package` import applies to every file of the same language in the same Workspace package.
Before resolution, the host turns each `package` import into one `import-request` for each such file, with that file as the importer, and drops a repeated specifier and kind for the same importer.
The C# plugin marks `global using` directives as `package` imports.
This supersedes the interface version in [ADR 0045](./0045-import-kinds-in-plugin-contract.md) and keeps its sandbox rules.
The host also accepts 0.6.0 and 0.5.0 Language and Metric components, and records every import from them as `file`.
A 0.6.0 Metric plugin receives each file's imports without the `scope` field.

## Alternatives

The CLI could special-case `GlobalUsings.cs` and treat it as an importer for the whole project.
That rule would live outside the C# plugin and would not help external plugins with the same language feature.
The C# plugin could expose a project-wide import list through its opaque scope artifact.
The artifact feeds Scope analysis, not import resolution, so the host would still need a new path to read it.

## Consequences

C# files that depend on a `global using` namespace keep their dependency edges, so Orphan files, Import cycles, and `codeint trace` see them.
Existing 0.6.0 and 0.5.0 components continue to load.
See [Plugin migration](../plugins.md#moving-a-plugin-from-060-to-070) for the steps to adopt the new interface.
