# S02 — Rendering Strategy: Design B vs Design A

- **Status:** Accepted with unproven assumptions (Web Design B verified; iOS/Android physical-device IME runs pending S-5/S-6)
- **Date Verified:** 2026-11-26

## Context
Hypothesis H-R compares **Design B** (Rust emits platform-neutral view model + incremental deltas; each platform draws with its native text stack) against **Design A** (SDK owns text shaping, BiDi, line breaking, and canvas painting).

## Decision
Adopt **Design B**. Rust owns canonical document, selection, history, and incremental `ChangeSet` deltas; each platform renders via native text widgets (`<Text>`/`<TextInput>` on RN, DOM/React on Web, UIKit/Android Views in Phase 6).

## Alternatives Considered
- **Design A (Custom Canvas + Shaping):** Rejected. Would require shipping HarfBuzz/Rustybuzz + Unicode BiDi + line-breaking + font fallback + hidden IME proxy + mirrored accessibility tree, multiplying WASM/native binary size (>1–3 MB extra) and degrading native autocorrect, loupe/selection handles, and VoiceOver/TalkBack.

## Evidence
- S-7 (`docs/phases/phase-00/spike-results.md`): Design B achieves `0.051 ms` p95 WASM edit latency at 1,000 blocks and `0` re-renders on 999 untouched blocks (`RND-001`).
- S-5, S-6: Not executed on physical iOS/Android hardware yet.

## Consequences
- Line wrapping and sub-pixel glyph metrics follow host OS typography (pixel-identical cross-OS line breaks are out of scope for v1).
- Native IME, RTL/BiDi, autocorrect, and screen readers work via platform stacks.

## When to Revisit
- Immediately if S-5 or S-6 proves no native text-input path on iOS or Android satisfies all `must` checklist rows.
