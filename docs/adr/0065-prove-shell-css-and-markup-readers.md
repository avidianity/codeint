---
status: accepted
---

# Prove the Shell, CSS, and markup readers with the parsers their communities use

The Owner decided this on 2027-01-02.

## Context

[ADR 0062](./0062-source-facts-from-tokens-or-trees.md) allows a hand-written lexer only while an automated check compares it with a trusted parser of that language.
Besides Batch, which [ADR 0064](./0064-prove-batch-with-reactos-and-cmd.md) covers, three hand-written readers have no such check:

- The `shell` Language plugin.
- The `css` Language plugin, for CSS, SCSS, and Less.
- The reader of Vue, Svelte, and Astro markup in the `ts` Language plugin.

A trial compared the Shell lexer with the `mvdan/sh` parser on the five pinned Shell repositories.
Four repositories matched exactly, with 3,034 functions and 17,767 decision points.
On `ohmyzsh`, codeint found 1,215 of 1,356 functions, and `mvdan/sh` could not read 23 zsh files.

## Decision

**CI compares each of these readers with the parser that its community uses, at the same bar as the other languages of the Evaluation suite.**

| Reader | Oracle |
| ------ | ------ |
| Shell, for sh and bash | `mvdan/sh` |
| Shell, for zsh | `mvdan/sh`, and the real `zsh` for the cases that `mvdan/sh` cannot decide |
| CSS, SCSS, and Less | `postcss`, `postcss-scss`, and `postcss-less` |
| Vue, Svelte, and Astro markup | `@vue/compiler-sfc`, `svelte`, and `@astrojs/compiler` |

1. The oracles run only in CI, at pinned versions; none of them enters a codeint release.
2. A reader that fails its check gets a fix before codeint calls that language proven.

## Considered options

- **Replace the hand-written readers with parser crates.**
  Rejected: the Shell trial shows that the lexer is exact on four of five repositories, and its gaps are specific and fixable.
- **Use only `mvdan/sh` for zsh.**
  Rejected: it cannot read every zsh file.
- **Trust unit tests alone.**
  Rejected: they check only the cases that their author thought of.

## Consequences

- The evaluation workflow needs Go, Node.js, and zsh, and takes longer.
- The CSS and markup readers have not been compared yet, so their checks can uncover new defects.
- The corpus needs CSS, SCSS, Less, Vue, Svelte, and Astro repositories where it has none.
- The Shell lexer needs fixes for zsh functions and for case patterns that contain escaped parentheses.
- A zsh function without a name, such as `() { echo "$1"; } hello`, counts as a function, as it does in the other languages.
  zsh gives it its own local variables, and codeint misses 69 of them in `ohmyzsh` today.
  The Shell change increments the Metric versions that it affects, as [ADR 0023](./0023-metric-versioning.md) says.
