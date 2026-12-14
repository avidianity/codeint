# CSS, SCSS, and Less

codeint ships a built-in `css` Language plugin that measures every `.css`, `.scss`, and `.less` file with no configuration required.
It also measures `<style>` blocks inside `.vue` and `.svelte` single-file components alongside `typescript-javascript` without extension conflicts.
It measures Erosion, Cognitive complexity, Duplication, Verbosity, File size, Import cycles, and Orphan files.
The `css` plugin uses a hand-written zero-`unsafe` lexer and adds no external parser dependency.

## What counts as a function

- **Rule blocks and at-rules**: each top-level (or `@media` / `@supports` / `@container` nested) selector rule block, `@mixin`, `@function`, and `@keyframes` block is one function entry.
- **Selector and nesting complexity**: each combinator (`>`, `+`, `~`, or descendant space), selector list branch (`,`), ID selector (`#id`), pseudo-class (`:hover`, `:not(...)`, `:is(...)`, `:where(...)`, `:has(...)`), attribute selector (`[...]`), and nested rule or control-flow at-rule (`@media`, `@supports`, `@container`, `@if`, `@else`, `@for`, `@each`, `@while`) adds `1` decision point.
  Nested blocks also raise Cognitive complexity by their nesting depth.
- **Declaration-block Duplication**: declaration property names and punctuation stay exact while numeric dimensions, colors, strings, and URLs are tokenized as literals, so both exact and near-duplicate declaration blocks are detected.
- **Source lines**: comments (`/* ... */`, plus `// ...` in SCSS and Less) and blank lines are not source lines.

## Imports, cycles, and Orphan files

- **Import directives**: `@import` (including `url(...)` and Less import options such as `@import (reference)`), `@use`, and `@forward` form stylesheet import edges.
- **Resolution**: local relative imports resolve exact paths, SCSS partials (`_name.scss`), omitted `.scss`/`.css`/`.less` extensions, and directory index files (`_index.scss`, `index.scss`, `index.css`, `_index.less`, `index.less`).
  Sass built-in modules (`sass:*`) resolve as built-in, and remote URLs (`http://`, `https://`, `//`, `data:`) or bare package specifiers resolve as external.
- **Entry points**: stylesheets named `index`, `main`, `app`, `style`, `styles`, `global`, `globals`, or `application` (excluding `_`-prefixed Sass partials), stylesheets referenced by `package.json` (`style`, `sass`, `main`), and `.vue`/`.svelte` files with `<style>` blocks act as entry points for Orphan files.

## Embedded `<style>` blocks in `.vue` and `.svelte`

The `css` plugin claims `.css`, `.scss`, and `.less`, while `typescript-javascript` claims `.vue` and `.svelte`.
During lowering, when `css` covers a `.vue` or `.svelte` file, codeint extracts every `<style>` block (supporting default CSS, `lang="scss"`, `lang="less"`, `lang="postcss"`, and `<style src="...">`), preserves the original 1-based line numbers, and marks the component as a CSS program start so stylesheets imported from `<style>` blocks are not flagged as Orphan files.
Components without `<style>` blocks are omitted from `css` measurements.

## Source sets

After checking any `source_sets` globs in the configuration file (which always override built-in rules), the `css` plugin classifies each file as follows:

- **Vendored**: any file under `vendor/` or `third_party/`.
- **Generated**: files under `dist/`, `build/`, `.next/`, `.nuxt/`, or `.svelte-kit/`, files ending in `.min.css`, `.generated.css`, `.generated.scss`, `.generated.less`, or `.g.css`, and files whose header comment contains a generated-file marker (`@generated`, `GENERATED CODE`, `DO NOT EDIT`, `sourceMappingURL=`, `compiled from`, or `auto-generated`).
- **Test**: files under `test/`, `tests/`, `spec/`, `__tests__/`, or `fixtures/`, or files named `*.test.*`, `*.spec.*`, `*_test.*`, or `*_spec.*`.
- **Production**: every other `.css`, `.scss`, `.less`, or embedded `<style>` file.

## Flagged line rules (Verbosity)

| Rule | Matches |
| ---- | ------- |
| `empty-ruleset` | A selector block with no declarations and no nested rules |
| `important-override` | A declaration that uses `!important` |

## Hazards and Reference ranges

The `css` plugin defines no Hazard line rules, so Hazards is absent for CSS, SCSS, and Less.
Reference ranges are currently uncalibrated and are omitted from reports until a panel calibration run is published.
