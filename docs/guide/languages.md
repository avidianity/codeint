# Built-in Languages

codeint ships twelve built-in Language plugins in pure, safe Rust (`#![forbid(unsafe_code)]`).
Each plugin parses the modern superset of its language family with no language-version pin needed in the configuration file.

Every built-in Language plugin extracts:

- **Function names and complexity**: named functions (with `none` for anonymous lambdas or unnamed SQL statements) for Erosion and nesting-weighted Cognitive complexity Findings.
- **Workspaces and entry points**: for languages with imports, Workspace package roots and standard entry-point files discovered from language manifests for `--package` scoping and Orphan files detection; Language plugins can also mark Production files as program starts from source text.
  A manifest that a Language plugin finds invalid is skipped with a warning instead of stopping the run; see [Invalid manifests](../reference.md#invalid-manifests).
- **Dependency manifests and built-ins**: for languages with imports, declared runtime, dev, and optional dependencies from each ecosystem's manifest, plus standard-library and runtime built-in classification so built-in imports are never flagged as unlisted dependencies.
- **Hazard line rules**: Language plugins may also define AST-only Hazard line rules; `typescript-javascript` ships 6 security Hazard line rules, `sql` ships 32 Hazard line rules (including 5 schema-backed rules), `shell` ships 10, `batch` ships 10, and `powershell` ships 11, while the other seven built-in Language plugins define none (leaving Hazards absent rather than `0`).

## Summary

| Plugin name | Extensions | Workspace & dependency manifest | Default Test / Generated rules |
| ----------- | ---------- | ------------------------------- | ------------------------------ |
| `typescript-javascript` | `.ts`, `.tsx`, `.mts`, `.cts`, `.js`, `.jsx`, `.mjs`, `.cjs`, `.vue`, `.svelte`, `.astro` | `package.json` (npm, Yarn, Bun) / `pnpm-workspace.yaml`, plus tool configs (`tsconfig*.json`, PostCSS, Tailwind/CSS, `components.json`, Playwright, Vitest/Vite, commitlint, ESLint) | `*.test.*`, `*.test-d.*`, `*.spec.*`, `__tests__/`, `test/`, `tests/`; 6 security Hazard line rules (`ssrf-request-url`, `raw-sql-interpolation`, `path-traversal-sink`, `open-redirect`, `dangerous-html`, `sensitive-data-in-log`); built-in Framework profiles (`react`, `vue2`, `vue3`, `svelte`, `nextjs`, `nuxt`, `sveltekit`, `angular`, `nestjs`, `astro`) add package-level entry points, generated paths, fallback import hints, and calibrated Reference ranges while `.vue`, `.svelte`, and `.astro` lowering stays framework-blind |
| `rust` | `.rs` | `Cargo.toml` | `tests/`, `benches/`, `examples/`, `tests.rs`, `*_test.rs`, `*_tests.rs`; inline `#[cfg(test)]` and `#[cfg(all(test, ...))]` excluded from Production |
| `php` | `.php` | `composer.json` (`repositories` of type `path`) | `tests/`, `test/`, `*Test.php`, `*.test.php`; built-in Framework profiles (`laravel`, `symfony`, `cakephp`, `codeigniter`) add package-level entry points, generated paths, and PSR-4 fallback import hints |
| `dart` | `.dart` | `pubspec.yaml` (`workspace`), plus `analysis_options.yaml` and `build.yaml` | `test/`, `tests/`, `integration_test/`, `*_test.dart`; `*.g.dart`, `*.freezed.dart`, `*.gr.dart`, `*.mocks.dart`, `*.pb*.dart` -> Generated; built-in Framework profile (`flutter`) adds app vs package/plugin entry points, Flutter-generated paths (`.dart_tool/`, `build/`, `lib/generated_plugin_registrant.dart`, `*.gen.dart`, `lib/l10n/app_localizations*.dart`), and fallback import hints |
| `python` | `.py` | `pyproject.toml` (`[tool.uv.workspace].members`), `requirements*.txt`, `setup.cfg`, `Pipfile` | `test/`, `tests/`, `test_*.py`, `*_test.py`, `conftest.py`; `*_pb2.py`, `*_pb2_grpc.py` -> Generated; `if TYPE_CHECKING:` imports excluded from Import cycles; built-in Framework profiles (`django`, `fastapi`, `flask`) add convention entry points, generated paths (`**/migrations/[0-9][0-9][0-9][0-9]_*.py`, `staticfiles/`, `instance/`), and fallback import hints |
| `go` | `.go` | `go.mod` | `*_test.go`, `testdata/`; `// Code generated ... DO NOT EDIT.` -> Generated; `vendor/` -> Vendored; see [Go](./go.md) |
| `sql` | `.sql` | none (no imports; joins enclosing Workspace package) | `test/`, `tests/`, `fixtures/`; dump headers, migration markers, `prisma/migrations/`, `drizzle/`, plus `mssql` SSMS `Script Date:` and EF Core `__EFMigrationsHistory` headers -> Generated; generic SQL by default plus `postgresql`, `mysql`, `sqlite`, `duckdb`, `mssql` Dialects; 32 Hazard line rules; see [SQL](./sql.md) |
| `shell` | `.sh`, `.bash`, `.zsh` | none (no imports; joins enclosing Workspace package) | `test/`, `tests/`, `spec/`, `test_*.sh`, `*_test.sh`; `ltmain.sh`, `configure.sh`, generated-file headers -> Generated; POSIX `sh`, Bash, or Zsh from the shebang or extension; 10 Hazard line rules; see [Shell](./shell.md) |
| `csharp` | `.cs` | `.csproj`, `.sln`, `.slnx`, `Directory.Build.props`, `Directory.Packages.props` | `test/`, `tests/`, `spec/`, `specs/`, `fixtures/`, `testdata/`, `*.Tests/`, `*Tests.cs`, `*Test.cs`, `*Spec.cs`, `*Specs.cs`, `[Fact]`/`[Test]`/`[TestMethod]`; `bin/`, `obj/`, `*.g.cs`, `*.g.i.cs`, `*.generated.cs`, `*.Designer.cs`, `*ModelSnapshot.cs`, `<auto-generated` -> Generated; `GlobalUsings.cs` and `AssemblyInfo.cs` -> Tooling files; built-in Framework profiles (`aspnet-core`, `ef-core`); see [C#](./csharp.md) |
| `css` | `.css`, `.scss`, `.less` (plus `<style>` blocks in `.vue` and `.svelte`) | `package.json` | `test/`, `tests/`, `spec/`, `__tests__/`, `fixtures/`, `*.test.*`, `*.spec.*`; `dist/`, `build/`, `*.min.css`, `*.generated.*`, `sourceMappingURL=` -> Generated; `@import`/`@use`/`@forward` imports with SCSS partial resolution; selector and nesting complexity; declaration-block Duplication; see [CSS, SCSS, and Less](./css.md) |
| `batch` | `.bat`, `.cmd` | none (no imports; joins enclosing Workspace package) | `test/`, `tests/`, `spec/`, `test_*.bat`, `*_test.bat`, `*.test.bat` (and `.cmd`); generated-file `REM`/`::` headers -> Generated; `:Label` subroutines plus `<script>`; 3 Flagged line rules and 10 Hazard line rules; see [Windows Batch](./batch.md) |
| `powershell` | `.ps1`, `.psm1` | `.psd1` | `test/`, `tests/`, `spec/`, `specs/`, `*.Tests.ps1`, `*.Test.ps1`, `*.Spec.ps1` (and `.psm1`); `*.designer.ps1` and generated-file headers -> Generated; `build.ps1`, `psakefile.ps1`, `install.ps1`, `*.build.ps1` -> Tooling files; `Import-Module`, `using module`, `#Requires`, and dot-sourcing; 6 Flagged line rules and 11 Hazard line rules; see [PowerShell](./powershell.md) |

Core rules also classify files under `vendor/` or `third_party/` as `vendored` and files with generated-file header comments (`@generated`, `GENERATED CODE`, `DO NOT EDIT`) as `generated`.
See [`codeint trace`](../reference.md#codeint-trace) for how codeint resolves PHP PSR-4 imports across Composer packages.
See [Go](./go.md) for Go terminology mapping, multi-file Go package imports, entry points, Flagged line rules, and `go.mod` Dependency hygiene.
See [SQL](./sql.md) for generic SQL measurement, Dialects, templated SQL and rejected statements, automatic SQL schemas, and [Hazards](./hazards.md) for the Hazards Metric.
See [Shell](./shell.md) for shell flavor detection, top-level `<script>` functions, Flagged line rules, and Hazard line rules.
See [C#](./csharp.md) for MSBuild manifests, declared namespace imports, NuGet Dependency hygiene, `aspnet-core` and `ef-core` Framework profiles, Flagged line rules, and Coverlet Cobertura Test gap.
See [CSS, SCSS, and Less](./css.md) for stylesheet selector complexity, declaration-block Duplication, `@import`/`@use`/`@forward` resolution, and `<style>` blocks in `.vue` and `.svelte` files.
See [Windows Batch](./batch.md) for `:Label` subroutine extraction, `<script>` measurement, Flagged line rules, and Hazard line rules.
See [PowerShell](./powershell.md) for `.psd1` manifests, module and dot-source imports, Pester Cobertura Test gap setup, Flagged line rules, and Hazard line rules.

## Calibrated Reference ranges

Measured across stratified panels of up to 100 current public repositories per built-in language (77 for SQL under the `200+`-star floor) and 50 current public repositories per calibrated Framework profile, sampled round-robin across three star bands (10th to 90th percentile, [ADR 0035](../adr/0035-stratified-100-repository-reference-panels.md)):

| Language | Erosion | Cognitive complexity | Duplication | Verbosity | Import cycles | Record |
| -------- | ------- | -------------------- | ----------- | --------- | ------------- | ------ |
| TypeScript / JavaScript | 18.7% to 67.1% | 12.1% to 53.2% | 2.0% to 32.9% | 0.0% to 0.2% | 0.0% to 18.2% | [ADR 0035](../adr/0035-stratified-100-repository-reference-panels.md) |
| React (`.jsx` / `.tsx`) | 5.4% to 56.6% | 3.8% to 39.9% | 2.8% to 36.3% | 0.0% to 0.1% | 0.0% to 20.2% | [ADR 0035](../adr/0035-stratified-100-repository-reference-panels.md) |
| Vue 2 (`.vue`) | 2.5% to 47.9% | 3.3% to 40.6% | 2.3% to 28.0% | 0.0% to 0.3% | 0.0% to 12.8% | [ADR 0035](../adr/0035-stratified-100-repository-reference-panels.md) |
| Vue 3 (`.vue`) | 4.2% to 43.8% | 2.2% to 29.7% | 2.2% to 30.6% | 0.0% to 0.2% | 0.0% to 32.5% | [ADR 0035](../adr/0035-stratified-100-repository-reference-panels.md) |
| Rust | 24.5% to 70.4% | 17.6% to 58.5% | 4.9% to 41.9% | 0.0% to 0.5% | 0.0% to 61.1% | [ADR 0035](../adr/0035-stratified-100-repository-reference-panels.md) |
| PHP | 6.4% to 59.1% | 4.4% to 54.2% | 2.5% to 21.4% | 0.0% to 0.4% | 0.0% to 13.3% | [ADR 0035](../adr/0035-stratified-100-repository-reference-panels.md) |
| Dart | 3.9% to 49.5% | 0.0% to 37.8% | 2.7% to 30.7% | 0.0% to 1.1% | 6.1% to 60.0% | [ADR 0035](../adr/0035-stratified-100-repository-reference-panels.md) |
| Python | 23.9% to 71.7% | 24.9% to 63.7% | 1.1% to 22.6% | 0.0% to 1.1% | 0.0% to 49.2% | [ADR 0035](../adr/0035-stratified-100-repository-reference-panels.md) |
| Go | 30.4% to 74.6% | 30.6% to 67.1% | 3.4% to 28.6% | 0.0% to 0.4% | 0.0% to 0.0% | [ADR 0035](../adr/0035-stratified-100-repository-reference-panels.md) |
| SQL | 0.0% to 91.8% | 0.0% to 90.2% | 0.0% to 95.5% | 0.0% to 0.0% | N/A | [ADR 0035](../adr/0035-stratified-100-repository-reference-panels.md) |
| Shell | 36.4% to 93.0% | 21.8% to 82.8% | 0.3% to 71.3% | 0.0% to 3.1% | N/A | [ADR 0035](../adr/0035-stratified-100-repository-reference-panels.md) |
| C# | 12.2% to 70.4% | 11.6% to 57.8% | 3.5% to 27.2% | 0.1% to 1.2% | 0.0% to 38.4% | [ADR 0048](../adr/0048-csharp-reference-ranges.md) |
| PowerShell | 54.0% to 96.2% | 50.7% to 92.8% | 2.1% to 62.5% | 0.0% to 1.9% | 0.0% to 0.0% | [ADR 0061](../adr/0061-powershell-reference-ranges.md) |

See the [calibration provenance](../evaluation.md#reference-range-panels) for the dataset and measured binary for each Metric.
Windows Batch (`batch`) omits Reference ranges because an exhaustive `200+`-star GitHub `language:Batchfile` walk yielded `29` qualifying repositories out of `232` candidates, below ADR 0035's `30`-repository minimum ([ADR 0058](../adr/0058-batch-corpus-and-reference-ranges.md)).

To add another language as an external WebAssembly plugin, see [docs/plugins.md](../plugins.md).

## Sample repository measurements and speed

Sample Production measurements from `codeint check` (release build, Apple Silicon):

| Language | Repository | Files | Prod lines | Erosion | Duplication | Verbosity | Import cycles | Time |
| -------- | ---------- | ----- | ---------- | ------- | ----------- | --------- | ------------- | ---- |
| React (TSX) | `ant-design/ant-design` | 2,424 | 175,216 | 32.9% | 7.6% | 7.6% | 0.0% | 0.34s |
| React (TSX) | `mantinedev/mantine` | 5,230 | 331,943 | 38.2% | 22.0% | 22.0% | 0.8% | 0.74s |
| React (JSX) | `gethomepage/homepage` | 582 | 29,325 | 63.2% | 19.9% | 19.9% | 0.0% | 0.14s |
| Rust | `avidianity/codeint` | 176 | 43,487 | 10.1% | 1.2% | 1.3% | 1.7% | 0.11s |
| Rust | `BurntSushi/ripgrep` | 105 | 24,961 | 36.4% | 31.1% | 31.3% | 29.3% | 0.07s |
| Rust | `sharkdp/fd` | 25 | 3,423 | 44.6% | 0.0% | 0.1% | 56.5% | 0.02s |
| Rust | `dtolnay/serde` | 189 | 19,425 | 45.7% | 40.2% | 40.2% | 0.0% | 0.06s |
| PHP | `laravel/laravel` | 29 | 762 | 0.0% | 0.0% | 0.0% | 8.0% | 0.03s |
| PHP | `laravel/framework` | 3,208 | 132,791 | 16.9% | 8.1% | 8.2% | 4.4% | 0.47s |
| Dart | `dart-lang/pub` | 547 | 26,170 | 44.4% | 0.5% | 1.7% | 78.6% | 0.88s |
| Dart | `flutter/packages` | 4,137 | 434,407 | 45.9% | 23.1% | 23.3% | 18.5% | 3.68s |
| Python | `django/django` | 865 | 116,838 | 42.3% | 1.8% | 2.9% | 18.6% | 0.33s |
| Python | `home-assistant/core` | 5,592 | 671,942 | 23.4% | 8.2% | 8.3% | 2.6% | 0.73s |

See the [20-repository React (JSX and TSX) evaluation](../research/react-jsx-tsx-panel.md) for full JSX and TSX verification results across 15,058 JSX/TSX files and 2.1M Production lines.
