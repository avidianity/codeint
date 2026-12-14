---
status: accepted
---

# Client-server boundaries Metric

The Owner decided this on 2026-12-13 for issue #846.

## Context

In Next.js and Vite applications, a `"use client"` module ships its runtime import closure to the browser.
If any module in that closure reads a non-public `process.env` or `import.meta.env` variable, the bundle either leaks a secret or receives `undefined` at runtime.
Barrel files that re-export both `"use client"` modules and server-only modules pull server-only code across the client boundary whenever a client file imports from the barrel.

`codeint` already builds the runtime import graph, resolves Framework profiles, and traces import paths between files.
It had no check for client-server boundary leaks or mixed client/server barrels.

## Decision

**Add a built-in, Production-only Metric named Client-server boundaries (`client_server_boundaries`) with two Finding kinds: `server-env-leak` and `mixed-client-server-barrel`.**

### Why a dedicated Metric instead of Hazards

- `Hazards` Findings are single-file, single-line `(path, line, rule)` records with no import-path chain, no reading-file reference, and no variable names.
- A `server-env-leak` Finding is a whole-graph property that must name the client file, the reading file, the leaked environment variable names, and the shortest runtime import path between them.
- A `mixed-client-server-barrel` Finding is a file-level import-graph property that names the barrel file alongside its conflicting `"use client"` and server-only re-export targets.
- Keeping Client-server boundaries as a dedicated Metric gives repositories independent Budgets, Baselines, Ratchets, and `any_new_finding` Regression limits without mixing multi-file graph Findings into single-line `Hazards`.

### Metric definition

- The Metric key is `client_server_boundaries`, its display name is `Client-server boundaries`, its Metric version is `1`, its kind is Software entropy, its scope is the Production Source set only, and its required capability is `Imports`.
- Its default Regression rule is `any_new_finding`.
- `codeint` measures Client-server boundaries when either:
  - the `client_server_boundaries` configuration section is present, or any Production `client_server_boundaries` Budget, new-file Budget, Regression limit, or CLI `--budget production.client_server_boundaries=...` gate is set; or
  - a package in the measured scope has an active Next.js (`nextjs`) or Vite-based (`react`, `vue3`, `svelte`, `sveltekit`, `nuxt`) Framework profile and at least one Production file in that scope has a `"use client"` directive.
  Repositories without a matching Framework profile or `"use client"` files keep unchanged reports, diffs, Baselines, and Ratchets.
- The numerator `violating_files` counts distinct Production files with at least one Client-server boundary Finding.
  The denominator `files` counts Production files in eligible packages.
  The ratio is `violating_files` divided by `files`, or `0` when `files` is `0`, so the ratio stays in `[0, 1]`.

### Finding kinds and boundary rules

- **`server-env-leak`**: reported once per `(client_file, reading_file)` pair when a Production `"use client"` file reaches a Production file reading a non-public environment variable through runtime imports.
  - Traversal stops at `"use server"` modules, because bundlers replace `"use server"` modules with RPC stubs rather than shipping their implementation to the browser.
  - The Finding records `client_file`, `reading_file`, `line` (first non-public read line in `reading_file`), `env_vars` (sorted distinct non-public variable names, or `process.env` / `import.meta.env` for dynamic access), and `import_path` (the deterministic shortest runtime import chain from `client_file` to `reading_file`).
  - Its Finding id hashes the Metric key, the kind `server-env-leak`, `client_file`, and `reading_file`.
- **`mixed-client-server-barrel`**: reported once per Production barrel file whose runtime re-exports (`export { ... } from` or `export * from`) include at least one `"use client"` module and at least one server-only module.
  - A Production module without `"use client"` is server-only if it has a `"use server"` directive, imports the `server-only` package, or reaches a non-public environment variable read through its non-client runtime import closure.
  - The Finding records `path` (the barrel file), `client_exports`, and `server_exports`.
  - Its Finding id hashes the Metric key, the kind `mixed-client-server-barrel`, and the barrel file path.
- Default public environment variable prefixes:
  - `nextjs` packages check `process.env` and `import.meta.env` with default prefix `["NEXT_PUBLIC_"]`.
  - Vite-based packages (`react`, `vue3`, `svelte`, `sveltekit`, `nuxt`, without `nextjs`) check `import.meta.env` with default prefix `["VITE_"]`.
  - Explicitly configured repositories without a matching Framework profile check both `process.env` and `import.meta.env` with default prefixes `["NEXT_PUBLIC_", "VITE_"]`.
  - `client_server_boundaries.public_env_prefixes` overrides the default prefix list with custom prefixes.
  - Built-in bundler-inlined variables (`NODE_ENV` for `process.env`; `MODE`, `BASE_URL`, `PROD`, `DEV`, `SSR` for `import.meta.env`) are always treated as public.

### Plugin contract preservation

- The TypeScript/JavaScript Language plugin encodes per-file boundary facts (`"use client"`, `"use server"`, `"server-only"` import, environment variable reads, and runtime re-export specifiers) into the existing opaque `FileModel::scope_artifact` byte field with a `TSB1` magic header.
- The Plugin contract (`codeint:plugin@0.7.0`) and its WIT files do not change.

## Considered options

- **Report client-server boundary leaks as `Hazards` rules.**
  Rejected: `Hazards` Findings carry only `(path, line, rule)` and cannot represent a multi-file import chain, reading file, or conflicting barrel exports without distorting the Hazards schema.
- **Extend the WIT `FileModel` record with dedicated client-server fields.**
  Rejected: changing WIT requires a new Plugin contract version and breaks compatibility with existing Language plugins when `FileModel::scope_artifact` already carries opaque per-file analysis data cleanly.
- **Measure Client-server boundaries in every TypeScript repository regardless of Framework profile.**
  Rejected: plain Node.js libraries and CLI tools do not have a browser/server split, so automatic activation requires a Next.js or Vite-based Framework profile with `"use client"` files unless explicitly configured.

## Consequences

- Next.js and Vite applications using `"use client"` get automatic detection of server environment variable leaks and mixed client/server barrels with full shortest import chains.
- Repositories can configure custom `public_env_prefixes`, set Budgets, track Baselines and Ratchets, and fail `codeint diff` on any new boundary violation.
- Non-Next/Vite repositories remain unaffected.
- Changing Client-server boundary rules later increments its Metric version, as [ADR 0023](./0023-metric-versioning.md) requires.
