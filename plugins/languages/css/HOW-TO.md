# CSS, SCSS, and Less Language plugin (`codeint-lang-css`)

Use `Css` directly through `codeint_model::LanguagePlugin`, or call `lower_embedded_styles` for `<style>` blocks inside `.vue` and `.svelte` files.

```rust
use codeint_lang_css::{Css, lower_embedded_styles};
use codeint_model::{LanguagePlugin, RepoPath};

let path = RepoPath::new("src/styles/main.scss").unwrap();
let model = Css.lower(&path, "@use \"./tokens\";\n.card > .title { color: #111; }\n", None).unwrap();

let vue_path = RepoPath::new("src/App.vue").unwrap();
let style_model = lower_embedded_styles(&vue_path, "<style>.app { padding: 8px; }</style>\n").unwrap();
```

## Contract

- `Css.extensions()` returns `["css", "scss", "less"]`.
- `Css.has_imports()` is `true`; `Css.has_hazard_rules()` is `false`.
- `Css.flagged_line_rules()` returns `["empty-ruleset", "important-override"]`.
- `Css.reference_ranges()` returns an empty `ReferenceRanges` until panel calibration is published.
- `is_embedded_style_host(path)` returns `true` for `.vue` and `.svelte` paths.
- `lower_embedded_styles(path, text)` returns `Ok(None)` when the file is not a `.vue`/`.svelte` host or contains no non-empty `<style>` blocks or `<style src="...">` imports.
