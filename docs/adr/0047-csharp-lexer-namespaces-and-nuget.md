---
status: accepted
---

# C# hand-written lexer, namespace-to-folder imports, and NuGet Dependency hygiene

The Owner decided this on 2026-12-10 while planning C# support in Spec #790.

## Context

codeint measures Software entropy across eight built-in Language plugins, leaving C# and .NET repositories unmeasured.
No mature pure-Rust, zero-`unsafe` C# AST parser crate fits codeint's single-binary and latency constraints.
`tree-sitter-c-sharp` compiles C code through FFI, violating [ADR 0004](./0004-forbid-unsafe-code.md) and complicating release builds.
Spawning the .NET SDK or Roslyn during `codeint check` breaks the standalone binary model and adds startup latency.

C# organizes code by namespace rather than by file path.
A `using` or `global using` directive imports every type in a namespace.
Types in one namespace often span multiple `.cs` files in one folder.
.NET solutions connect `.csproj` files via `<ProjectReference>` elements, `.sln` or `.slnx` files, and `Directory.Build.props` or `Directory.Packages.props`.

NuGet `<PackageReference>` entries mix runtime libraries, analyzers, test runners, and `Microsoft.*` add-ons alongside built-in SDK namespaces.
Some runtime packages, such as DI extensions or logging sinks, register behavior without a matching `using` directive.

## Decision

**Build the `csharp` Language plugin with a hand-written zero-`unsafe` lexer verified against Roslyn.**
**Resolve local C# namespaces to folder files via `<RootNamespace>` and `<ProjectReference>` links without changing the Plugin contract.**
**Track NuGet Dependency hygiene from `<PackageReference>` and `Directory.Packages.props`.**

1. **Hand-written zero-`unsafe` lexer audited against Roslyn**:
   Extend [ADR 0029](./0029-hand-written-lexers.md) to `plugins/languages/csharp` (`codeint-lang-csharp`).
   Keep `#![forbid(unsafe_code)]` under [ADR 0004](./0004-forbid-unsafe-code.md) and zero external parser crates.
   Audit the scanner in the Evaluation suite against a Roslyn oracle in ephemeral scratch folders.
   Enforce at least 98% recall on functions, decision points, and runtime imports, and under 2% Flagged-line false positives.
2. **Multi-file `<RootNamespace>` plus folder-path import resolution**:
   Extend [ADR 0019](./0019-go-imports-lead-to-packages.md) so a C# namespace import resolves to every eligible `.cs` file in the folder.
   Reuse the existing Plugin contract with no version bump.
   Treat each `.csproj` project directory as one Workspace package and follow `<ProjectReference>` links across projects.
   Resolve each runtime `using` directive in strict priority order:
   - Match local namespaces across the importing project and transitive `<ProjectReference>` projects via `<RootNamespace>` plus folder path.
     Report unmatched local-root prefixes as Unresolved imports.
   - Match explicit declared `<PackageReference>` names by longest prefix before checking built-in namespaces.
   - Classify built-in .NET and active Web or Worker SDK namespaces as built-in.
   - Amendment (2026-12-10): when no built-in matches, match a direct one-segment child `<PackageReference>` package (for example `Microsoft.Extensions.Logging` to `Microsoft.Extensions.Logging.Abstractions`).
     Prefer non-optional packages over optional packages.
     Exclude bare vendor roots such as `Microsoft` and deeper transitive sub-packages from this fallback.
   - Classify remaining unmatched namespaces as external using their root prefix so unlisted dependencies surface.
3. **NuGet `<PackageReference>` and `Directory.Packages.props` Dependency hygiene**:
   Read `<PackageReference>` declarations and `Directory.Packages.props` versions using pure-Rust, zero-`unsafe` XML parsing.
   Classify `PrivateAssets="all"` and non-compile assets (analyzers, build tools, test runners, coverage collectors) as optional dependencies.
   Classify packages declared in test projects as dev dependencies, and all other references as runtime dependencies.
   Match declared NuGet prefixes before built-in namespaces so explicit `Microsoft.*` packages stay tracked.
   Keep no hardcoded allow-list for runtime extension or sink packages; users configure `dependencies.ignore` explicitly.
4. **v1 scope boundaries**:
   Measure Software entropy Metrics only in v1 and leave Hazards absent (`has-hazard-rules` is `false`).
   Claim only `.cs` files in v1, declare no Dialects, and set `has-scope-analysis` to `false`.
   Defer `.razor`, `.cshtml`, `.fs`, `.vb`, and `.xaml` to future Specs.
   Ship ASP.NET Core and EF Core conventions as isolated Framework profiles inside `codeint-lang-csharp` ([ADR 0025](./0025-framework-profiles.md)).

## Considered options

- **Adopt `tree-sitter-c-sharp` for C# parsing.**
  Rejected because C compilation and FFI `unsafe` code violate [ADR 0004](./0004-forbid-unsafe-code.md) and slow cross-platform builds.
- **Invoke Roslyn or `dotnet` during `codeint check`.**
  Rejected because it requires a local .NET SDK, breaks the standalone binary model, and adds startup latency.
- **Parse every file's declared `namespace` blocks in a new cross-file Plugin contract pass.**
  Rejected because `<RootNamespace>` plus folder layout matches .NET conventions and needs no WIT interface bump.
- **Hardcode a plugin allow-list for DI, middleware, and logging sink NuGet packages.**
  Rejected because ecosystem package lists drift and hide real unused dependencies; `dependencies.ignore` gives explicit control.
- **Include `.razor`, `.cshtml`, `.fs`, `.vb`, and `.xaml` in the first C# release.**
  Rejected because mixed markup and separate .NET languages need distinct lexers and Source set rules in follow-up Specs.

## Consequences

- `codeint` remains a fast, standalone, `#![forbid(unsafe_code)]` Rust binary with built-in C# support.
- Import cycles, Import boundaries, Orphan files, and Dependency hygiene work across multi-project `.NET` solutions without a contract bump.
- Projects whose folder paths diverge from declared namespaces can trigger Unresolved imports until folders align or `<RootNamespace>` is set.
- Repositories using runtime extension NuGet packages without matching `using` directives configure `dependencies.ignore`.
- Scanner accuracy is verified objectively against Roslyn in the Evaluation suite.
- Reference ranges calibrate under [ADR 0035](./0035-stratified-100-repository-reference-panels.md).
