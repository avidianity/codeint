# How to use the Plugin host

## Discover built-in Language plugins

```rust
use codeint_plugin_host::{
    built_in_language_descriptors, built_in_language_flagged_line_rules,
    built_in_language_framework_profiles, built_in_language_hazard_rules,
    built_in_language_names, built_in_language_plugin, built_in_language_plugins,
};

let plugins = built_in_language_plugins();
let reserved = built_in_language_names();
let descriptors = built_in_language_descriptors();
let flagged_line_rules = built_in_language_flagged_line_rules();
let hazard_rules = built_in_language_hazard_rules();
let framework_profiles = built_in_language_framework_profiles();
let ts_plugin = built_in_language_plugin("typescript-javascript");
```

- `built_in_language_plugins` returns the static slice of all nine built-in `NamedLanguagePlugin` entries (`typescript-javascript`, `rust`, `php`, `dart`, `python`, `go`, `sql`, `shell`, `csharp`).
- `built_in_language_plugin` looks up a single built-in Language plugin by name.
- `built_in_language_names` returns the reserved built-in plugin names in registration order.
- `built_in_language_descriptors` returns each built-in Language plugin's name and claimed extensions for schema and discovery reporting.
- `built_in_language_flagged_line_rules` returns each built-in Language plugin's name mapped to the Flagged line rule names its crate declares; every built-in Language plugin has an entry.
- `built_in_language_hazard_rules` returns the map of built-in Language plugins that expose Hazard line rules to their declared rule names.
- `built_in_language_framework_profiles` returns the map of built-in Language plugins that expose Framework profiles to their declared profile names.
- `csharp_project_ownership`, `CSharpProjectOwnership::is_test_project_file`, and `CSharpProjectOwnership::owning_package_root` delegate to `codeint_lang_csharp` so `crates/cli` resolves longest matching `.csproj` ownership (including `<Compile>` membership in shared and nested folders) without depending on `codeint-lang-csharp` directly.
- `csharp_plugin_with_test_files` wraps `CSharp` in `CSharpWithTestFiles` so `crates/cli` passes the settled `SourceSet::Test` path set into C# import resolution through `resolve_runtime_imports` without altering the WIT contract or other Language plugins.
- `lower_with_type_only_imports` lowers a file and also returns type-only import edges for built-in Language plugins that distinguish type-only imports (TypeScript/JavaScript and Python) without altering the WIT contract, so Orphan files can traverse them while Import cycles stays runtime-only.

## Dialects and cross-file scope analysis

- Built-in and external Language plugins declare selectable Dialects through `LanguagePlugin::known_dialects` and receive the resolved optional Dialect name in `LanguagePlugin::lower(path, text, dialect)`.
- When `LanguagePlugin::has_scope_analysis` returns `true`, `lower` returns opaque `scope_artifact` bytes and the caller groups them by `(Workspace package, Dialect)` before calling `LanguagePlugin::analyze_scope(package_root, dialect, artifacts)` and validating the returned `ScopeAnalysis` via `codeint_model::validate_scope_analysis`.

## Resolve Framework profiles

- Built-in and external Language plugins resolve package-level Framework profiles, convention entry points, framework-generated Source set paths, and framework Reference ranges through `LanguagePlugin::known_framework_profiles` and `LanguagePlugin::resolve_framework_profiles` (`codeint:plugin@0.6.0`).
- Resolved active profile names are passed per package (`Vec<PackageFrameworkProfiles>`) into `LanguagePlugin::resolve_imports` so fallback import hints stay coupled to each package's active profiles.

## Load external plugins declared in configuration

```rust
use codeint_config::PluginHostConfig;
use codeint_plugin_host::{built_in_language_names, load_language_plugins};

let reserved = built_in_language_names();
let host_config = PluginHostConfig::default();
let external = load_language_plugins(repository.root(), &configuration.plugins, &reserved, &host_config)?;
```

- `load_language_plugins` reads each local plugin file or fetches and caches each HTTPS plugin once, verifies its SHA-256 digest against the declared `sha256` before caching, compiling, or instantiating it, and returns `Vec<(String, WasmLanguagePlugin)>`.
- Relative paths in `PluginSource::Path` resolve against `repository_root`; absolute paths are used as given.
- `PluginSource::HttpsUrl` downloads through `curl` with `--proto =https --tlsv1.2 --proto-redir =https --max-filesize <max_download_bytes>` and a bounded streaming reader (50 MiB default via `PluginHostConfig::max_download_bytes`, overridden by `CODEINT_PLUGIN_MAX_DOWNLOAD_MB`), verifies the SHA-256 digest of the downloaded bytes before atomically renaming into `<cache_dir>/<sha256>.wasm`, and reuses a valid cached entry without network I/O.
- Every `WasmLanguagePlugin` is instantiated with an empty `wasmtime::component::Linker` with zero host capabilities (no WASI, no filesystem, no network, no environment variables, no clocks).
  A component that imports any host interface fails to instantiate with `PluginHostError::Instantiate`.
- Before instantiation, the host checks that each plugin exports the matching WIT interface at `0.7.0`, `0.6.0`, or `0.5.0`.
  `0.6.0` and `0.5.0` components bind through the frozen copies in `wit-legacy-v0-6-0/` and `wit-legacy/`; their imports get `file` scope.
  An incompatible version fails with `PluginHostError::IncompatibleContractVersion`.
- Every `WasmMetricPlugin` also validates its `version()` export at load time through `validate_metric_version`, rejecting `0` with `PluginHostError::InvalidMetricVersion`.
- `verify_plugin_component` compiles component bytes and checks the exported WIT contract version and zero-capability sandbox requirements without instantiating or running untrusted guest code.
- Every `WasmLanguagePlugin` and `WasmMetricPlugin` enforces `codeint_config::PluginLimits` (linear memory cap via `wasmtime::ResourceLimiter`, host lifted-size budget via `enforce_lifted_budget`, and wall-clock time limit via `wasmtime` epoch interruption).
  Use `load_language_plugins_with_limits` and `load_metric_plugins_with_limits` to pass configured limits from the configuration file.
- All plugin loads with the same `PluginHostConfig::compiled_plugin_cache` share one process-wide `wasmtime::Engine` and a bounded in-memory compiled-component cache keyed by verified SHA-256 digest; all loads share one reference-counted epoch-ticker thread that shuts down once all loaded plugins drop.
- When `PluginHostConfig::compiled_plugin_cache` names a folder, the engine for that folder uses the wasmtime `cache` feature: a compiled Plugin is written there and later processes load it instead of compiling again.
  wasmtime keys each entry on the Plugin bytes, the compile settings, and the wasmtime version, writes it through a temporary file and a rename, and compiles again when an entry cannot be read or loaded.
  The SHA-256 check against the declaration runs before any compile or cache read.
  `None`, the default, never touches disk.
  The folder must be an absolute path; when wasmtime cannot use it, because it is relative or cannot be created, loads still succeed and compile in memory only.
- One epoch-ticker thread advances the epoch of every engine that has a loaded Plugin, so the wall-clock limit holds on every engine.
- `run_conformance` takes the same optional folder; `verify_plugin_component` never uses one.
  Every plugin call instantiates a fresh `wasmtime::Store` from pre-compiled `InstancePre` with an empty zero-capability `Linker` and `PluginLimits`, then drops the store immediately after the call so linear memory never stays pinned and guest state cannot leak across calls.
- `validate_metric_key` enforces external Metric key syntax and rejects every reserved report key from `codeint_model::is_reserved_report_key` (`Metric::ALL` and `STRUCTURAL_REPORT_KEYS`), every `SourceSet::ALL` key (`production`, `test`, `generated`, `vendored`), and the trend and top-level configuration keys (`commit`, `committed_on`, `dependencies`).
- `WasmLanguagePlugin` implements `codeint_model::LanguagePlugin: Sync` by instantiating a fresh store from its pre-compiled `InstancePre` per call, so callers can invoke `lower` concurrently across threads without shared mutable guest state.

## Verify a single plugin or compute a digest

```rust
use codeint_config::PluginHostConfig;
use codeint_plugin_host::{load_language_plugin, sha256, sha256_hex};

let digest = sha256_hex(&sha256(&wasm_bytes));
let plugin = load_language_plugin(repository.root(), &declaration, &PluginHostConfig::default())?;
```

- `sha256` is a pure-Rust, `#![forbid(unsafe_code)]`, std-only FIPS 180-4 SHA-256 implementation.
- On a hash mismatch, `load_language_plugin` returns `PluginHostError::HashMismatch` (local path) or `PluginHostError::DownloadHashMismatch` (HTTPS URL) naming the plugin, its path or URL, and both expected and actual digests, without caching or passing the bytes to `wasmtime`.

## Run the Conformance runner on one Wasm Plugin

```rust
use codeint_config::{PluginKind, PluginLimits};
use codeint_plugin_host::{ConformanceSource, run_conformance};

let sources = [ConformanceSource {
    file_name: "sample.mini".to_owned(),
    text: "alpha\nbeta\n".to_owned(),
}];
let report = run_conformance(PluginKind::Language, path, PluginLimits::default(), None, &sources)?;
if !report.passed() {
    for check in report.checks.iter().filter(|check| check.hint.is_some()) {
        eprintln!("{}: {} ({})", check.id, check.message, check.hint.as_deref().unwrap_or_default());
    }
}
```

- `run_conformance` reads the file, loads it through the same zero-capability sandbox as `codeint check`, and returns one `ConformanceCheck` per rule with `ConformanceStatus::{Pass, Fail, Skipped}`, a message, and a fix hint on every fail.
- It returns `Err(PluginHostError::Read)` only when the file cannot be read; every contract violation is a failed check, never an `Err`.
- A check that depends on a failed load or an earlier fail is `Skipped`, and so is every import check of a Language plugin whose `has-imports` is false.
- The report lists every check exactly once, in a fixed order.
- `WasmLanguagePlugin::manifest_paths_checked`, `WasmLanguagePlugin::analyze_manifests_checked`, and `WasmLanguagePlugin::analyze_scope_checked` expose a trap or a limit hit as `Err(PluginHostError)`; `LanguagePlugin::manifest_paths`, `LanguagePlugin::analyze_manifests`, `LanguagePlugin::analyze_scope`, and `LanguagePlugin::reference_ranges` propagate traps and limit hits as `Err(LanguagePluginError)`.
- `sources` adds Language plugin probe sources to the built-in ones; each file name carries the extension that the Plugin claims.
- `run_conformance` leaves `end-to-end` as `Skipped` and attaches an `EndToEndProbe` in `report.end_to_end` when earlier checks pass; callers such as `codeint` run `codeint check` on that probe and fill in the `end-to-end` entry.
- `codeint plugin test` is the command-line front end; see [docs/reference.md](../../docs/reference.md#codeint-plugin).

## Verify WIT contract lockstep

Run `cargo test --locked -p codeint-plugin-host --test integration wit_lockstep::` to verify that `wit/language.wit` and `wit/metric.wit` match `PLUGIN_INTERFACE_VERSION`, the `LanguagePlugin` and `MetricPlugin` traits in `codeint-model`, the host wrappers in `codeint-plugin-host`, and built-in Language plugin registration.
