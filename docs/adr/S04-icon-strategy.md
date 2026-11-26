# S04 — Internal Icon Strategy

- **Status:** Accepted
- **Date Verified:** 2026-11-26

## Context
An embeddable multi-platform SDK must not pull a React-only icon library (`lucide-react`, `@heroicons/react`, etc.) into runtime dependencies.

## Decision
Use a small internal SVG icon set vendored per platform with consumer override slots (no third-party icon package runtime dependency).

## Candidate License Audit (Verified 2026-11-26)
| Candidate | License | Attribution | Verdict |
| --- | --- | --- | --- |
| **Lucide Icons** | ISC | Retain ISC copyright in `NOTICE` | **Selected candidate** (permissive, tree-shakeable individual SVGs) |
| Heroicons | MIT | Retain MIT notice | Acceptable backup |
| Tabler Icons | MIT | Retain MIT notice | Acceptable backup |

## Consequences
- Zero external icon npm/Swift/Gradle dependencies; consumers can replace any toolbar/block icon via theme/slot overrides.

## When to Revisit
- In Phase 7 when finalizing the full styled UI kit icon catalog.
