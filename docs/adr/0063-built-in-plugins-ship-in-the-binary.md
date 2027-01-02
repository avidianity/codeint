---
status: accepted
---

# Built-in Language plugins ship inside the binary

The Owner decided this on 2027-01-02, after measuring how much of a release the Language plugins take.

## Context

The Owner asked whether codeint should download and cache each Language plugin when a repository first needs it.
The two goals were a smaller release, and a fix to one Language plugin without a new codeint version.

Measured on 2027-01-02 with a local v0.16.0 release build for macOS on Apple silicon, where code is attributed by symbol name and is therefore approximate:

- The binary is 15.75 MB compressed with gzip.
- All 12 Language plugins with their parser crates take about 3.8 MB of that, or 24%.
- The WebAssembly runtime takes about 2.7 MB, and downloaded plugins would still need it.
- Full link-time optimization with `panic = "abort"` brings the binary to 12.59 MB, and the build takes 5m49s instead of 3m00s.

From v0.13.0 to v0.16.0, 16 of the 18 commits that changed a Language plugin also changed the core.

## Decision

**Every built-in Language plugin ships inside the codeint binary, and the release gets smaller through build settings.**

The release profile moves to full link-time optimization and `panic = "abort"` after the full test suite passes with those settings.

## Considered options

- **Download and cache each Language plugin on first use.**
  Rejected: it saves at most about 3.8 MB, needs the network on a first run, and lets two machines measure one commit with different plugin versions.
  Eight of the 12 Language plugins also use features that the WIT contract does not have.

## Consequences

- A fix to one built-in Language plugin needs a codeint release.
- External plugins still load as [ADR 0002](./0002-plugins-as-wasm-components.md) says.
- Reconsider this when the Language plugins pass half of the compressed binary, or when one language adds more than 5 MB.
