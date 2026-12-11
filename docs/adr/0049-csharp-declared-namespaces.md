---
status: proposed
---

# Resolve C# imports from declared namespaces

## Context

[ADR 0047](./0047-csharp-lexer-namespaces-and-nuget.md) maps namespaces to folders because import resolution receives paths without source text.
A file under `Models/Billing/` can declare `App.Models`, while a file under `Models/` can declare a different namespace.
Folder matching can therefore miss a real import and hide an Orphan file in the same project.

## Decision

Supersede the folder matching rule in ADR 0047 for files with declaration data.
During lowering, collect block-scoped and file-scoped namespaces in the existing opaque file artifact.
Pass those declarations through the built-in C# adapter alongside the settled Test files.
Resolve each namespace to eligible files in the importing project and its reachable project references.
An empty declaration list means the file belongs to the global namespace.
Retain folder matching for callers that supply only repository paths.

## Alternatives

A recursive folder search would include unrelated namespaces.
A new cross-file Plugin interface would require every host to change even though the built-in adapter already sees lowered files.

## Consequences

The Plugin contract stays unchanged.
The CLI retains declaration data for each measured C# file.
A namespace import reaches all eligible files declaring the namespace, even when only one type is used.
