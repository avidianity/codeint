---
status: accepted
---

# TypeScript, Rust, and SQL get an oracle

The Owner decided this on 2027-01-02.

## Context

The Evaluation suite has no oracle for TypeScript and JavaScript, Rust, or SQL.
The reason was that these Language plugins use a parser crate.
A parser crate proves the tree, and not what codeint reads from it.
The report shows "no oracle" for these languages and still prints PASS.

Throwaway oracles ran on the pinned repositories on 2027-01-02:

| Language | Oracle | Functions or statements | Decision points |
| --- | --- | --- | --- |
| TypeScript and JavaScript | TypeScript compiler 5.9 | 43,844 of 43,844 | 36,029 of 36,029 |
| Rust | `ra_ap_syntax` 0.0.374 | 10,791 of 10,791 that both read | the same in each of them |
| SQL, as `postgresql` | PostgreSQL 18 parser, through `pglast` 8.9 | 15,961 of 15,961 | 98.4% found, 99.4% correct |

The SQL run has limits.
The oracle could not read 457 of 974 files, and the errors seen came from template marks and `psql` variables.
Decision points inside 386 stored routines and `DO` blocks were not compared.

[ADR 0018](./0018-sql-through-sqlparser-in-two-layers.md) takes SQL decision points from tokens, by the words around them.
The oracle found words that it counts wrongly:

- `OR` in `CREATE TRIGGER ... BEFORE UPDATE OR DELETE`.
- `JOIN` in `CREATE OPERATOR ... (JOIN = scalarltjoinsel)`.
- `AND` in the `WHEN` clause of a `MERGE` statement counts in codeint and did not count in the trial oracle, so the definition must say which one is right.
- `TABLE a EXCEPT TABLE b` inside `EXISTS` is a subquery that codeint does not count.

The parser also rejected 275 statements that PostgreSQL accepts, so no rule read them.

## Decision

**TypeScript and JavaScript, Rust, and SQL each get an oracle in the Evaluation suite, at the same 98% bars as the other languages.**

1. TypeScript and JavaScript use the TypeScript compiler.
2. Rust uses the parser of rust-analyzer, which shares no code with `syn`.
3. SQL gets one oracle for each Dialect, and PostgreSQL comes first, with PostgreSQL's own parser.
   SQL Server can follow with Microsoft's ScriptDom parser, which is open source under the MIT license.
   MySQL, SQLite, and DuckDB follow when a trustworthy parser for each is found.
4. The SQL mistakes above are fixed when the oracle is added.
5. Statements that the oracle accepts and codeint rejects are counted in the report.
6. A language or Dialect with no oracle shows "not checked" in the report, and never PASS.

The oracles run only in the Evaluation suite, so the codeint binary does not grow.

## Considered options

- **Trust the parser crates.**
  Rejected: SQL shows that codeint can misread source that the crate handles correctly.
- **Add an oracle for SQL only.**
  Rejected: TypeScript and Rust also need one for the facts of [ADR 0067](./0067-oracles-check-test-export-and-suppression-facts.md), and it guards each parser upgrade.

## Consequences

- The corpus workflow needs Node.js for the TypeScript oracle.
- The current TypeScript release is 7, and the trial used 5.9.
  The implementer must check which release offers a supported parser interface, and pin it.
- Fixing SQL decision points changes Metrics, so their versions increment as [ADR 0023](./0023-metric-versioning.md) says, and the SQL Reference range must be checked again.
