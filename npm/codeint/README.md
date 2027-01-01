# codeint

Official JavaScript and TypeScript client SDK and CLI package for [codeint](https://github.com/avidianity/codeint).

`codeint` measures the Software entropy of a codebase and reports Hazards next to Software entropy across TypeScript, JavaScript, Rust, PHP, Dart, Python, Go, SQL, Shell, C#, CSS/SCSS/Less, Windows Batch, and PowerShell.

## Installation

Install `codeint` as a dev dependency:

```sh
npm install --save-dev codeint
```

Run the CLI directly through npm or npx:

```sh
npx codeint check
```

The package ships dual ESM and CommonJS modules, TypeScript declarations, zero runtime dependencies, and per-platform native binary `optionalDependencies` (`@avidian/codeint-{os}-{arch}`).

## Programmatic usage

```ts
import { check, diff, stateCheck } from "codeint";

const checked = await check({ cwd: process.cwd() });
if (!checked.passed) {
  throw new Error(`codeint failed: ${checked.failures.join(", ")}`);
}

const diffed = await diff("origin/main", {
  cwd: process.cwd(),
  format: "markdown",
  renameThreshold: 50,
});
if (diffed.rendered) {
  console.log(diffed.rendered);
}

const state = await stateCheck("origin/main", {
  cwd: process.cwd(),
  renameThreshold: 50,
});
if (!state.passed) {
  console.error("State violations:", state.report.violations);
}
```

The package exports all 19 non-interactive operations: `check`, `diff`, `trend`, `impact`, `trace`, `init`, `guard`, `schema`, `config`, `report`, `doctor`, `agentStatus`, `agentInstall`, `churn`, `coupling`, `ratchetUpdate`, `baselineUpdate`, `stateCheck`, and `pluginTest`, plus `CodeintError` and `resolveBinary`.

- `diff(baseRef, { format, renameThreshold })` runs `codeint diff` once, parses the typed `DiffReport`, and pipes the raw JSON into `codeint report -` so `result.rendered` holds the formatted output alongside `result.report`.
- `stateCheck(baseRef, { path, headRef, renameThreshold, output })` returns `GatedResult<StateCheckReport>` with typed `StateCheckViolation` entries on exit `0` or `1` and rejects with `CodeintError` on exit `2`.
- Pass `binaryPath` in any options object, or set `CODEINT_BIN`, to override the native executable path.

See [docs/programmatic.md](../../docs/programmatic.md) for the full API reference, typed report models, and failure semantics.
