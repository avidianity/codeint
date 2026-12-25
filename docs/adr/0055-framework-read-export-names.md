---
status: accepted
---

# Framework-read export names

This decision resolves issue #936.

## Context

`export_hygiene.duplicate_exports` reports a non-default export name that more than one Production module of a package defines.
Next.js reads fixed export names from its route files: every page may export `metadata`, and every route handler exports `GET` or `POST`.
The developer cannot rename or remove these exports, so each Finding was permanent noise.
SvelteKit and Astro read fixed names from their route files in the same way.
The only setting that stopped the Findings also hid real duplicates.

## Decision

**A Framework profile lists the export names that its framework reads from each kind of file, and `duplicate_exports` does not report those exports.**

- The `nextjs`, `sveltekit`, and `astro` profile modules in `plugins/languages/ts/src/frameworks/` each map a package-relative path to names.
  The other profiles read only default exports or no exports, so they have no such map.
- `ProjectPolicy::framework_read_exports` gives the core one map from file to names, which `CodeModel::framework_read_exports` holds.
  The core stays blind to frameworks, and the WIT Plugin contract does not change.
- `nextjs` first finds the directory that holds the router from the package's file list, because Next.js ignores `src/app` and `src/pages` when `app` or `pages` exists in the package root.
  It reads `proxy`, `middleware`, and `instrumentation` only next to that router, and it skips private folders such as `app/_lib`.
- A listed name counts only in the file kind that the framework reads it from.
  `metadata` in a route handler, or `GET` in a page, is still a Finding.
- An exempt export still counts as another definition of the name.
  An ordinary module that exports `metadata` next to a page is still a Finding, because the developer can rename that export.
- `export_hygiene` goes from Metric version 1 to 2, because [ADR 0023](./0023-metric-versioning.md) requires a new version when unchanged code gives a different ratio.

The names come from the framework documentation, checked on 2026-12-25:

- the Next.js file conventions, `src` folder, project structure, route segment config, and Pages Router pages on nextjs.org, `resolve-metadata.ts` in the Next.js source for `viewport` and the error files, and `find-pages-dir.ts` and `build/index.ts` for the router directory;
- the SvelteKit routing, page options, hooks, and snapshots pages on svelte.dev, and `exports.js` in the SvelteKit source;
- the Astro routing reference, endpoints, middleware, actions, and content collections pages on docs.astro.build.

## Considered options

- **Exempt the names in every file of a package with the profile.**
  Rejected: `config` and `metadata` are common names, and two ordinary modules that both define them are real duplicates.
- **Exempt every export of a Framework profile entry point.**
  Rejected: a helper that two pages both define and export is a real duplicate, and Next.js does not read it.
- **Drop exempt exports before the comparison.**
  Rejected: an ordinary module that repeats a framework name once would then lose its Finding.
- **Let the user list ignored names.**
  Rejected: every Next.js repository would need the same list, and it could not tell file kinds apart.

## Consequences

- A repository that upgrades runs `codeint baseline update` and `codeint ratchet update` once when its state files hold `export_hygiene` at version 1.
  `codeint state check` accepts that refresh and does not report the removed Findings as weakening.
- A new framework file convention needs a new entry in the profile's list; until then, its repeated names are Findings.
- `duplicate_export_aliases` is unchanged.
