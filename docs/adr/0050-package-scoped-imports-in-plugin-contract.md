---
status: accepted
---

# Plugin contract 0.7.0 carries package-scoped imports

## Context

A C# `global using` directive in one file brings a namespace into every file of the same project.
The 0.6.0 interface cannot say that an import applies beyond its own file.
`GlobalUsings.cs` is a Tooling file, and Tooling files are not Orphan files entry points.
So when `GlobalUsings.cs` imports `App.Models`, nothing reachable imports `Models/Widget.cs`.
codeint then reports `Models/Widget.cs` as a false Orphan file.

## Decision

The 0.7.0 interface adds an `import-scope` enum with the cases `file` and `package`, and a `scope` field on each `import-edge`.
A `package` import applies to every file of the same language in the same Workspace package.
codeint resolves a `package` import once, from the file that contains it, like any other import.
Orphan files treats each Production file that contains a `package` import as an entry point, even when it is a Tooling file.
The C# plugin marks `global using` directives as `package` imports.
This supersedes the interface version in [ADR 0045](./0045-import-kinds-in-plugin-contract.md) and keeps its sandbox rules.
The host also accepts 0.6.0 and 0.5.0 Language and Metric components, and records every import from them as `file`.
A 0.6.0 Metric plugin receives each file's imports without the `scope` field.

## Alternatives

The host could copy each `package` import into every file of the package before resolution.
Every file would then import every file of each globally imported namespace.
Those edges point both ways, so they form false Import cycles and hide unused files from Orphan files.
They also multiply resolution work by the number of files, which took a 4,000-file project from under a second to over 20 seconds.

The CLI could special-case `GlobalUsings.cs` by name.
That rule would live outside the C# plugin and would miss a `global using` in any other file.

## Consequences

A namespace imported only through a `global using` counts as used, and the directive adds no Import cycle.
Dependency hygiene names the file with the directive as the importer of a package.
`codeint trace` shows no path from another file through a `global using`, because only the declaring file imports the namespace.
An unused file inside a globally imported namespace still counts as used.
Existing 0.6.0 and 0.5.0 components continue to load.
See [Plugin migration](../plugins.md#moving-a-plugin-from-060-to-070) for the steps to adopt the new interface.
