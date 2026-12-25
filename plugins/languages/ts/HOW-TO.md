# How to change the rules of the TypeScript and JavaScript Language plugin

## Write a Flagged-line rule

```rust
use oxc_ast::ast::{Program, Statement};
use oxc_span::{GetSpan, Span};

use super::Rule;

pub(super) const RULE: Rule = Rule {
    id: "empty-statement",
    find: find_empty_statements,
};

fn find_empty_statements(program: &Program<'_>, _code: &str) -> Vec<Span> {
    program
        .body
        .iter()
        .filter(|statement| matches!(statement, Statement::EmptyStatement(_)))
        .map(GetSpan::span)
        .collect()
}
```

- Put each rule in its own module under `src/rules/`, and add its `RULE` to the `RULES` table in `src/rules.rs`.
- `id` is the stable identifier that the report prints next to each Flagged line.
  Use kebab case, and never change it once released.
- `find` receives the parsed program and `code`, the file text with every comment blanked out to spaces.
  `code` has the same byte offsets as the file, so search it, not the original text, for keywords between AST nodes.
- `find` returns the spans of the code that can be deleted or collapsed.
  The table flags every source line a span touches, and skips lines that hold only comments or whitespace.
- A rule passes the admission test: the flagged code can be deleted or collapsed with no behavior change.
  When a case is unsure, do not flag it.

## Prove the rule

- Add one `RuleFixtures` entry to `FIXTURES` in `tests/integration/rules.rs`, with at least one flagged fixture and one passing fixture.
- A flagged fixture lists the exact line numbers, counted from 1, that the rule flags.
- A passing fixture is code that looks close to the pattern but must not be flagged, such as a case that would change behavior if collapsed.
- The test `every_flagged_line_rule_ships_flagged_and_passing_fixtures` fails until every rule in `RULES` has both kinds of fixture.
- Keep fixtures as string literals in the test, never as files under `tests/fixtures/`, while the no-comments check scans fixture files.

## Hazard line rules

- `src/hazards.rs` (with `src/hazards/expr.rs`, `taint.rs`, `sinks.rs`, `sensitive.rs`, and `sfc_html.rs`) evaluates 6 AST-only security Hazard line rules and exports `TS_HAZARD_RULES` and `hazard_line_rules()`:
  - `ssrf-request-url`: a request-derived value reaching `fetch`, `axios`, or `http`/`https` request URLs without a fixed-origin prefix.
  - `raw-sql-interpolation`: a template literal with expressions or string concatenation passed to `sql.raw`, `knex.raw`, `Prisma.raw`, `$queryRawUnsafe`, `$executeRawUnsafe`, or a SQL `.query`/`.execute`/`.exec` call.
  - `path-traversal-sink`: a request-derived value reaching `fs` path calls, `res.sendFile`/`download`, or `path.join`/`path.resolve` without a containment check (`startsWith`, `path.relative`, `includes("..")`) or `path.basename`.
  - `open-redirect`: a request-derived value passed to `redirect`, `Location` headers, or `location.href`/`assign`/`replace` without a same-origin or relative-prefix guard.
  - `dangerous-html`: `innerHTML`, `outerHTML`, `dangerouslySetInnerHTML`, Vue `v-html`, or Svelte `{@html}` with a non-literal, unsanitized value.
  - `sensitive-data-in-log`: a logger call whose argument names a secret or personal-data field (`password`, `token`, `authorization`, `email`, and related names) without redaction.
- Every rule emits only `{ line, rule }` and never leaks matched source text.
- Prove each rule with true positives and false-positive guards in `tests/integration/hazards.rs`.

## Change the Test and Generated rules

- `src/source_set.rs` puts a file in the Generated Source set when a comment before its first token of code holds a generated marker.
  `GENERATED_MARKERS` lists the markers; the match ignores case.
  A marker in a later comment or in a string never counts.
- Otherwise it puts a file in the Test Source set when its name ends in `.test.{extension}`, `.spec.{extension}`, `.test-d.{extension}`, or `.spec-d.{extension}` after a non-empty stem, or when any of its folders, at any depth, is named `__tests__`, `test`, `tests`, `test-dts`, or `type-tests`.
  `TEST_FOLDERS` lists the folder names; the match is exact and keeps case.
  Every other file is Production.
- A file named only `test.ts` or `spec.ts` has an empty stem, so it stays Production.
- A file named `test.ts` or `tests.ts` stays Production unless one of its folders is a test folder.
- Build output folders, very long lines, and vendor folders are rules of the core, in `codeint_model::settle_source_set`; never repeat them here.
- Prove a change with `tests/integration/conformance.rs`: list each path or text that must be Test or Generated, and each look-alike that must stay Production.

## Change which tokens clone detection skips

- `src/tokens.rs` gives `TokenKind::ImportOrExport` to every token of an `import` declaration, an `import x = require()` declaration, an `export * from` declaration, an `export { a } from` declaration, and an `export { a }` declaration.
- A declaration that declares code, such as `export const` or `export default function`, keeps its usual token kinds, and so does a dynamic `import()`.
- Prove a change with `tests/integration/conformance.rs`: list each declaration whose tokens must be skipped, and each look-alike that must keep its kinds.

## Change how imports resolve

- `src/resolution.rs` resolves each import with `oxc_resolver`, the way TypeScript resolves it: relative paths, tsconfig `paths` and `baseUrl`, and the `exports`, `main`, and `index` entries of packages.
- `manifest_paths` asks the host for every `package.json` file, every file whose name starts with `tsconfig` and ends with `.json`, the `pnpm-workspace.yaml` at the repository root, and tool configuration or stylesheet files outside build/vendor folders (`components.json`, `*.css`, `postcss.config.*`, `.postcssrc*`, `tailwind.config.*`, `playwright.config.*`, `vitest.config.*`, `vite.config.*`, `commitlint.config.*`, `.commitlintrc*`, `eslint.config.*`, and `.eslintrc*`).
  A tsconfig `extends` entry that names any other file, or a package outside the repository, cannot be read; the importer then resolves without that tsconfig.
- `src/resolution/snapshot.rs` is the virtual file system that `oxc_resolver` reads: the repository paths, the `package.json` and `tsconfig*.json` manifest texts, and a `node_modules` link for each package of the repository.
  It reads no real file, so a tsconfig never reaches outside the snapshot.
- `manifest_paths` is also how the plugin asks for the `package.json` and tool configuration files that `analyze_manifests` reads, so the host reads each manifest once.
- `src/tool_configs.rs` credits declared dependencies named in those tool configuration files and CSS `@import`/`@plugin`/`@config` directives (propagating workspace member credits to the root `package.json`), and `TypeScriptAndJavaScript`'s `ProjectPolicy::extra_used_dependencies` in `src/lib.rs` credits `next` and `react-dom` when the `nextjs` Framework profile is active.
- `src/package_links.rs` selects the `package.json` of each workspace package that the workspace declares, plus the root `package.json` when its `name` does not collide with a workspace member, so an import of a workspace package follows its `exports` field (falling back to source files or `Builtin` when build outputs are absent).
  Both callers pass the workspace packages discovered by `src/workspaces.rs`, which also splits the report by package.
  A non-root package outside the declared workspaces (including subfolder packages in a repository without workspaces) is not linked, because npm, Yarn, and Bun do not install it in `node_modules`.
  Two packages with the same name are both left unlinked.
- The primary `exports` conditions include `bun`, `node`, and `default`.
  Static imports, dynamic imports, and re-exports enable `import`.
  A literal `require()` or TypeScript `import x = require()` enables `require`.
  Requests with an unknown import kind enable both.
  When primary resolution fails on a non-relative specifier, `src/resolution.rs` retries with `types` included.
  It accepts that fallback only when the resolved file is not a TypeScript declaration file (`.d.ts`, `.d.mts`, `.d.cts`, or `.d.*.ts`).
- `bun`, `bun:*`, `node:*`, `cloudflare:*`, and `deno:*` specifiers are always `Builtin` runtime modules, and `npm:` / `jsr:` specifiers strip their registry prefix and optional `@version` before normalizing the external package name.
- When `oxc_resolver` fails to resolve an import, `classify_error` falls back to `Resolution::Builtin` for framework virtual modules (`virtual:*`, `$app`, `$app/*`, `$env/*`, and `$service-worker`), so real `tsconfig.json` `paths` aliases resolve first while unbuilt framework virtual modules never trigger false `Unresolved` or `unlisted_dependencies` Findings.
- A bare specifier that fails to resolve is `External`, unless it names a linked package or matches a tsconfig `paths` key of the importer; then it is `Unresolved`.
- `src/dependencies.rs` parses `package.json` dependency sections (`dependencies` as `Runtime`, `devDependencies` as `Dev`, and `optionalDependencies` / `peerDependencies` as `Optional`), excluding `workspace:` entries and names linked by the same selection rule as import resolution.
  Ambient `@types/*` declarations emit as `Optional` so they are never flagged as unused and satisfy explicit imports without hiding undeclared `@types/*` imports.
- Prove a change with `tests/integration/conformance.rs` through `manifest_paths` and `resolve_imports`, and with a cycle test in `crates/cli/tests/integration/check.rs`.

## Change the workspace rules

- `src/workspaces.rs` finds the workspace packages from the manifests that `manifest_paths` chose.
- A `pnpm-workspace.yaml` at the repository root decides the packages, and the `workspaces` field of `package.json` is then ignored, because pnpm reads only `pnpm-workspace.yaml`.
  Without it, the `workspaces` field of the root `package.json` decides, as npm, Yarn, and Bun read it.
- `src/workspaces/pnpm.rs` matches pnpm package patterns as pnpm does: a `!` pattern excludes in any position, a wildcard skips folder names that begin with a dot unless the pattern is negated, `./`, `..`, and repeated slashes resolve first, and an absolute pattern selects nothing.
- `pnpm_package_patterns` reads `pnpm-workspace.yaml` with `serde-saphyr` into a derived struct, so YAML that does not parse and a `packages` field of the wrong shape each give an error with the line and column.
  A missing or empty `packages` field means the repository is one package.
- Prove the matching in `src/workspaces/tests.rs`, each error text in `tests/integration/conformance.rs`, and the report in `crates/cli/tests/integration/check.rs`.

## JavaScript JSX and Flow

- `source_type` in `src/lib.rs` enables JSX on every JavaScript extension (`.js`, `.mjs`, `.cjs`, and `.jsx`), while preserving each extension's module kind (`Unambiguous` for `.js` and `.jsx`, `Module` for `.mjs`, `CommonJS` for `.cjs`).
  TypeScript files enable JSX only on `.tsx`.
- `oxc_parser` does not support Flow syntax; when a JavaScript file with a `@flow` comment fails to parse, `oxc_parser` reports `Flow is not supported`, and the plugin returns `LowerError::Unparsable` so the report skips and counts it with the parse error.
- Prove JSX and Flow handling in `tests/integration/conformance.rs` and `crates/cli/tests/integration/check.rs`.

## Change which test removals are excused

- `src/deleted_exports.rs` implements `DeletedExportAnalysis`: it pairs base and head test cases, then excuses a removed one only when every export it used is `ExportFate::Deleted`.
- `src/deleted_exports/test_file.rs` collects what a case or an assertion reaches: imports, file-level helpers, hooks, parameter tables, and modules loaded at run time.
  An unknown free identifier, a computed module path, or an unresolved import makes the case unproven.
- `src/deleted_exports/fates.rs` follows a used export through barrels and aliases to its declaration, and `src/deleted_exports/arrivals.rs` finds code that the change adds, so a renamed or moved export counts as kept.
- Prove a change with a scenario in `crates/cli/tests/integration/deleted_code_tests.rs`; each new way to reach code needs one scenario where that code stays and the Finding stays.

## Framework profiles and Reference ranges

- `reference_ranges` in `src/lib.rs` returns the 10th to 90th percentile ranges from the stratified 100-repository current-codebase TypeScript/JavaScript panel under [ADR 0035](../../../docs/adr/0035-stratified-100-repository-reference-panels.md).
  The source label records the panel and [calibration provenance](../../../docs/evaluation.md#reference-range-panels) for each Metric.
- `src/frameworks/` holds isolated package-level Framework profile modules (`react.rs`, `vue2.rs`, `vue3.rs`, `svelte.rs`, `nextjs.rs`, `nuxt.rs`, `sveltekit.rs`, `angular.rs`, `nestjs.rs`, `astro.rs`) coordinated by `src/frameworks/mod.rs` ([ADR 0025](../../../docs/adr/0025-framework-profiles.md)).
  Sibling framework modules never import one another.
- `known_framework_profiles` returns `["react", "vue2", "vue3", "svelte", "nextjs", "nuxt", "sveltekit", "angular", "nestjs", "astro"]`, and `resolve_framework_profiles` evaluates strict local package signals (isolating monorepo members from root manifests and excluding `peerDependencies`-only libraries from app-only conventions; `svelte`, `sveltekit`, `nuxt`, and `astro` allow `devDependencies`).
- React, Vue 2, and Vue 3 supply calibrated Reference ranges from stratified 50-repository current-codebase panels under [ADR 0035](../../../docs/adr/0035-stratified-100-repository-reference-panels.md) when active.
  Child profiles (`nextjs` -> `react`, `nuxt` -> `vue2`/`vue3`, `sveltekit` -> `svelte`) union convention entry points, generated paths, and fallback import hints with their parents and inherit parent Reference ranges until calibrated separately.
  When two unrelated sibling profiles both supply Reference ranges in the same scope, conventions union cleanly and Reference ranges fall back to base TypeScript/JavaScript ranges with a `reference_range_note`.
- `resolve_imports` honors `active_profiles` for framework fallback import hints (`@/*` -> `src/*` for `vue2`/`vue3`; `@/*` and `~/*` -> `src/*` or `./*` for `nextjs`; `~/*`, `@/*`, `~~/*`, `@@/*`, `#shared/*` and `#imports`/`#components`/`#app`/`#build/*` virtual modules for `nuxt`; `$lib` and `$lib/*` -> `src/lib/*` and `$app/*`/`$env/*`/`$service-worker` virtual modules for `svelte`/`sveltekit`; `astro:*` virtual modules for `astro`) only after `oxc_resolver` and `tsconfig.json` `paths` fail to resolve a specifier.
- `read_exports` in the `nextjs`, `sveltekit`, and `astro` profile modules maps a package-relative path to the export names that the framework reads from that kind of file ([ADR 0055](../../../docs/adr/0055-framework-read-export-names.md)).
  `ProjectPolicy::framework_read_exports` passes the names to the core, and `duplicate_exports` does not report them.
  Take each name from the framework's current official documentation, and prove it in `tests/integration/frameworks.rs`.
- `src/sfc.rs` stays stateless and framework-blind: it extracts `<script>`, `<script setup>`, `<script context="module">`, and `<script module>` blocks from `.vue` and `.svelte` Single-File Components, plus `--- ... ---` TypeScript frontmatter and `<script>` blocks from `.astro` components, while preserving original 1-based line numbers and skipping HTML templates and CSS styles, even when no framework manifest is present.
- Measure the panel again and amend the relevant ADR whenever Metric rules, the default rule set, or Source set rules change.
- Prove a change in `tests/integration/conformance.rs`, `tests/integration/sfc.rs`, `tests/integration/frameworks.rs`, `crates/cli/tests/integration/framework_profiles.rs`, and `crates/cli/tests/integration/framework_profiles_ts.rs`.
