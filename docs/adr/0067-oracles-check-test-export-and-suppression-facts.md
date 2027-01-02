---
status: accepted
---

# Native parsers check the test, export, and suppression facts

The Owner decided this on 2027-01-02.

## Context

[ADR 0066](./0066-plugins-report-test-export-and-suppression-facts.md) lets a Language plugin report test cases, assertions, skip markers, focus markers, suppressions, test-only branches, and exported names.
The Evaluation suite compares a Language plugin with an oracle, which is the language's own or its community's parser.
Today an oracle checks only functions, decision points, and imports, so nothing would check the new facts.

These facts also need a definition, not only a parser.
A trial on 2027-01-02 compared the TypeScript test reader with the TypeScript compiler on the five pinned TypeScript repositories.
Both found the same 36 skip markers.
The compiler-based reader listed one more, a call to `it.todo` with a name and no function.
Neither parser was wrong: codeint has never written down whether that call is a skip marker.

## Decision

**An oracle also checks every fact of ADR 0066 that its Language plugin reports, at the same bar: at least 98% found and at least 98% correct.**

1. The bar applies to each fact separately, so a common fact cannot hide a rare one.
2. codeint writes one definition of each fact for each language before either side is built.
   The oracle implements that definition from the native parser's tree, and shares no code or word list with the Language plugin.
3. A fact ships for a language only after it passes.
   Until then the Language plugin states that it does not report the fact.
4. Some facts are rare in five repositories.
   Each fact also has hand-written cases, and the report shows how many examples the percentage rests on.
   A fact with no example in the pinned repositories does not pass on the percentage alone.

## Considered options

- **Test the new facts with hand-written cases only.**
  Rejected: the author of the reader also writes the cases, so both share the same blind spots.
- **Use a lower bar for the new facts.**
  Rejected: a missed skip marker hides a weakened test.

## Consequences

- Every oracle has more to read, and every language needs written definitions.
- A language loses these checks when the text search goes away, and gets each one back when its fact passes.
- The corpus workflow ran only after a merge to `main`, weekly, and by hand when this was decided.
  [ADR 0070](./0070-oracles-run-on-pull-requests.md) moves it onto pull requests.
