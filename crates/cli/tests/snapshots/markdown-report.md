# codeint report

codeint measured 1 file with 7 source lines.

Test gap is not measured because no Coverage report was named.

Mutation gap is not measured because no Mutation report was named.

CRAP is not measured because no Coverage report was named.

| Source set | Metric | Value | Behind the value | Reference range |
| ---------- | ------ | ----- | ---------------- | --------------- |
| Production | Erosion | 0 | 0 of 5.2915 Function mass in eroded functions | not shown, because the Reference range targets Metric version 3, which does not match Metric version 4 |
| Production | Cognitive complexity | 0 | 0 of 2 cognitive complexity in functions over 15 | not shown, because the Reference range targets Metric version 3, which does not match Metric version 4 |
| Production | Duplication | 0 | 0 clone lines of 7 source lines | not shown, because the Reference range targets Metric version 3, which does not match Metric version 4 |
| Production | Verbosity | 0.1429 | 1 Flagged line of 7 source lines | 0 to 0.002, source: codeint stratified panel of 100 TypeScript and JavaScript repositories, ADR 0035, eval/panels.json, 2026-12-12, commit 9a169b2b12ca |
| Production | Import cycles | 0 | 0 of 1 module in an Import cycle | not shown, because the Reference range targets Metric version 4, which does not match Metric version 5 |
| Production | Unresolved imports | 0 | 0 of 0 runtime imports unresolved | not applicable |
| Production | Hazards | 0 | 0 of 7 Hazard lines | not applicable |

## Production Findings

### Verbosity

| Flagged line | Rule |
| ------------ | ---- |
| `src/sign.ts:4` | else-after-return |

## Files not measured

- `src/broken.ts`: cannot parse: Unexpected token at line 1, column 14
- `src/types.d.ts`: declaration only
