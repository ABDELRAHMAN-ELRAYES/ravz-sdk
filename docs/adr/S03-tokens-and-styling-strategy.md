# S03 — Design Token Format and Styling Strategy

- **Status:** Accepted
- **Date Verified:** 2026-11-26

## Context
Visual tokens must stay consistent across Web, React Native, iOS, Android, and Flutter without forcing Tailwind or any external CSS runtime onto host apps.

## Decision
- Author canonical tokens in `contracts/tokens/tokens.json` (validated against `contracts/schemas/v1/tokens.schema.json`) with `primitives` + `semantics` + `modes` (`light`, `dark`, `high-contrast`).
- Generate per-platform outputs via `tools/tokens-gen/generate.mjs`:
  - Web: plain CSS custom properties with `--ravz-` prefix (`tokens.css`) + typed TS map (`tokens.ts`). No Tailwind inside SDK packages.
  - Native: raw value constants (`RavzTokens.swift`, `RavzTokens.kt`, `ravz_tokens.dart`) with **zero UI framework imports**.

## Evidence
- `tools/tokens-gen/test-tokens-gen.mjs`: deterministic byte-identical output, `@generated` SHA-256 headers, zero UI imports in Swift/Kotlin/Dart, rejects invalid values, missing aliases, and circular aliases.
- `tools/arch-check/test-enforcement.mjs`: proves drift check fails when a generated file is hand-edited.

## Consequences
- Zero runtime styling dependencies; trivial host theming via CSS variables or `createTheme()`.

## When to Revisit
- If DTCG (Design Tokens Community Group) JSON spec reaches final stable tooling that adds value without violating zero-dep core rules.
