---
status: accepted
---

# C# hand-written lexer, namespace-to-folder imports, and NuGet Dependency hygiene

The Owner decided this on 2026-12-10 while planning C# support in Spec #790.

## Context

codeint measures Software entropy across eight built-in Language plugins, leaving C# and .NET repositories unmeasured.
No mature pure-Rust, zero-`unsafe` C# AST parser crate fits codeint's single-binary build and latency constraints.
`tree-sitter-c-sharp` compiles C code through FFI, which violates [ADR 0004](./0004-forbid-unsafe-code.md) and complicates cross-platform release builds.
Spawning the .NET SDK or Roslyn during `codeint check` would break codeint's zero-runtime-dependency single-binary model and add process overhead.

C# organizes code by namespace rather than by file path.
A `using` or `global using` directive imports every type declared in a namespace, and types in one namespace often span multiple `.cs` files in one folder.
.NET solutions split code across multiple `.csproj` files connected by `<ProjectReference>` elements, `.sln` or `.slnx` solution files, and shared `Directory.Build.props` or `Directory.Packages.props` manifests.

NuGet dependencies declared via `<PackageReference>` mix runtime libraries, build-only analyzers, test runners, and explicit `Microsoft.*` add-ons alongside built-in .NET and SDK namespaces.
Some runtime packages, such as dependency-injection extensions or logging sinks, register behavior without matching a `using` directive directly.

## Decision

**Build the built-in `csharp` Language plugin with a hand-written zero-`unsafe` lexer verified against Roslyn, resolve local C# namespaces to folder files through `<RootNamespace>` and `<ProjectReference>` links without changing the Plugin contract, and track NuGet Dependency hygiene from `<PackageReference>` and `Directory.Packages.props`.**

1. **Hand-written zero-`unsafe` lexer audited against Roslyn**:
   Extend [ADR 0029](./0029-hand-written-lexers.md) to `plugins/languages/csharp` (`codeint-lang-csharp`), keeping `#![forbid(unsafe_code)]` under [ADR 0004](./0004-forbid-unsafe-code.md) and zero external parser crates.
   Audit the scanner in the Evaluation suite against a Roslyn native-parser oracle running in ephemeral scratch folders outside the repository.
   Enforce at least 98% recall on functions, decision points, and runtime imports, and under 2% false positives on Flagged lines.
2. **Multi-file `<RootNamespace>` plus folder-path import resolution**:
   Extend [ADR 0019](./0019-go-imports-lead-to-packages.md) so a C# namespace import resolves to every Production `.cs` file in the matching folder, reusing the existing Plugin contract with no version bump.
   Treat each `.csproj` project directory as one Workspace package and follow `<ProjectReference>` links across projects in the repository.
   Resolve each runtime `using` directive in strict priority order:
   - Match local namespaces against the importing project and its transitive `<ProjectReference>` projects via `<RootNamespace>` plus folder path, reporting unmatched local-root prefixes as Unresolved imports.
   - Match explicit declared `<PackageReference>` package identifiers by longest prefix to external dependencies before checking built-in namespaces.
   - Classify built-in .NET and active SDK namespaces (such as `System`, `Microsoft.CSharp`, `Microsoft.VisualBasic`, `Microsoft.Win32`, and `Microsoft.AspNetCore` for web SDK projects) as built-in.
   - Classify remaining unmatched namespaces as external using their root prefix so unlisted and transitive dependencies surface.
3. **NuGet `<PackageReference>` and `Directory.Packages.props` Dependency hygiene**:
   Read `<PackageReference>` declarations from `.csproj` and centralized versions from `Directory.Packages.props` using pure-Rust, zero-`unsafe` XML parsing.
   Classify references with `PrivateAssets="all"` or non-compile assets (analyzers, build packages, test runners, and coverage collectors) as optional dependencies so build tooling produces no unused-dependency noise.
   Classify packages declared in test projects as dev dependencies, and standard library or application references as runtime dependencies.
   Match declared NuGet packages before built-in .NET or SDK namespaces so explicit `Microsoft.*` packages stay tracked.
   Keep no hardcoded plugin allow-list for runtime extension or sink packages; users ignore those packages through codeint's existing `dependencies.ignore` setting.
4. **v1 scope boundaries**:
   Measure Software entropy Metrics only in v1 and leave Hazards absent (`has-hazard-rules` is `false`, matching TypeScript, Rust, PHP, Dart, Python, and Go).
   Claim only `.cs` files in v1, declare no Dialects, and disable cross-file scope analysis (`has-scope-analysis` is `false`).
   Defer Razor and Blazor markup (`.razor`, `.cshtml`), F# (`.fs`), VB.NET (`.vb`), and XAML (`.xaml`) to future Specs.
   Ship ASP.NET Core and Entity Framework Core conventions later as isolated Framework profiles inside `codeint-lang-csharp` under [ADR 0025](./0025-framework-profiles.md).

## Considered options

- **Adopt `tree-sitter-c-sharp` for C# parsing.**
  Rejected because it introduces C compilation and FFI `unsafe` code, violating [ADR 0004](./0004-forbid-unsafe-code.md) and slowing cross-platform builds.
- **Invoke Roslyn or `dotnet` during `codeint check`.**
  Rejected because it requires a local .NET SDK installation, breaks codeint's standalone binary guarantee, and adds heavy startup latency.
- **Parse every file's declared `namespace` blocks across the repository in a new cross-file Plugin contract pass.**
  Rejected because `<RootNamespace>` plus folder layout matches standard .NET conventions, works directly with [ADR 0019](./0019-go-imports-lead-to-packages.md)'s multi-file resolution contract, and needs no WIT interface bump.
- **Hardcode a plugin allow-list for DI, middleware, and logging sink NuGet packages.**
  Rejected because ecosystem package lists drift quickly and hide real unused dependencies; `dependencies.ignore` already gives users explicit, repository-local control.
- **Include `.razor`, `.cshtml`, `.fs`, `.vb`, and `.xaml` in the first C# release.**
  Rejected because mixed markup and separate .NET languages need distinct lexers and Source set rules that belong in dedicated follow-up Specs.

## Consequences

- `codeint` remains a fast, standalone, `#![forbid(unsafe_code)]` Rust binary with built-in C# support.
- Import cycles, Import boundaries, Orphan files, and Dependency hygiene work across multi-project `.NET` solutions without changing the Plugin contract.
- Projects whose folder paths diverge from their declared namespaces can trigger Unresolved imports until their folders align or `<RootNamespace>` is set.
- Repositories that use runtime extension NuGet packages without matching `using` directives configure `dependencies.ignore` to suppress unused-dependency Findings.
- Scanner accuracy is verified objectively against Roslyn in the Evaluation suite rather than assumed, and Reference ranges calibrate later under [ADR 0035](./0035-stratified-100-repository-reference-panels.md).
