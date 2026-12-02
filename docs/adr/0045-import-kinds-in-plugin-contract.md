---
status: accepted
---

# Plugin contract 0.6.0 carries runtime import kinds

## Context

The 0.5.0 Language plugin interface carries each runtime import as a specifier string.
An ES module import and a CommonJS require can use the same specifier in the same file.
Giving both requests the same package export conditions can select the wrong target for either request.

## Decision

The 0.6.0 interface carries an import kind with each runtime import and passes that kind back to the Language plugin during resolution.
The 0.6.0 Metric interface uses the typed file model as input.
This supersedes the interface version in [ADR 0036](./0036-plugin-contract-0-5-0.md) and keeps its sandbox rules.

The host also accepts 0.5.0 Language and Metric components.
It represents old Language plugin imports with an unknown kind and sends 0.5.0 Metric plugins their original specifier strings.
Both versions use the same verification, capabilities, and resource limits.

## Alternatives

Encoding the kind inside the specifier would overload a field that callers use as source text.
Supporting only the new version would require every external plugin to rebuild before upgrading codeint.

## Consequences

TypeScript and JavaScript resolve each edge with the package condition for its syntax.
Existing 0.5.0 components continue to load.
See [Plugin migration](../plugins.md#moving-a-plugin-from-050-to-060) for the steps to adopt the new interface.
