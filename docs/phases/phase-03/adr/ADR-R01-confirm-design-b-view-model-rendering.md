# ADR-R01: Confirmation of Design B (Platform-Neutral View-Model Rendering with Native Islands)

- **Status:** Accepted with unproven assumptions (Web WASM and React Native JSI host paths verified; physical iOS `UITextView` and Android OEM IME device runs pending spikes `S-5` and `S-6`)
- **Date:** 2026-11-28
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 03 — `crates/ravz-render`, `contracts/schemas/v1/render/`

## Context

Phase 03 sits between `crates/ravz-editor` (Phase 02) and platform bindings/adapters (Phases 04, 06–09). Before implementing `ravz-render`, Phase 00 ADR `S02` and spike results `S-1`..`S-8` had to be audited to decide whether to confirm **Design B** (Rust emits a platform-neutral render tree and incremental patches; each platform draws and handles IME/input via its native text stack) or overturn it in favor of **Design A** (SDK-owned glyph shaping, line breaking, BiDi reordering, and canvas/GPU painting).

## Decision

1. **Confirm Design B with Native Islands (`ViewClass::Island`):** `crates/ravz-render` is a pure, deterministic projection from `EditorState` to inert platform-neutral data (`RenderTree`, `Update`, `PatchOp`, `DecorationPatchOp`, `SelectionView`, `Semantics`, `StyleRef`) plus epoch-tagged `GeometryPort` and `BlockMetricsCache` boundaries.
2. **Zero Shaping or Graphics Coupling:** `crates/ravz-render` contains zero font, text-shaping, line-breaking, UAX #9 BiDi reordering, DOM, canvas, or GPU dependencies—enforced automatically in `tools/arch-check/verify-phase0-rules.mjs` (`checkNoGraphicsOrShapingDeps`).
3. **Five Permitted Cross-Platform Differences (Normative):** Platform renderers must match `ReferenceRenderer` canonical projections identically except for:
   - Line-wrapping break offsets and platform pixel heights (`FixedPx` line boxes follow platform typography).
   - Font fallback selection, sub-pixel hinting, and glyph metrics.
   - Localized glyph rendering of logical `Marker { family, style, ordinal, depth }` descriptors.
   - Native OS selection handles, loupes, and caret blink animations.
   - Platform focus rings, hover states, and scroll physics.

## Alternatives Considered

- **Design A (SDK-owned HarfBuzz/Rustybuzz + Skia/wgpu canvas rendering):** Rejected because it violates `SYS-ADR-001` (zero external Rust crates), bloats WASM/mobile binaries by `1–3+ MiB` (exceeding the `400 KiB` gzipped WASM budget), and breaks native OS autocorrect, dictation, spellcheck underlines, mobile selection handles, and native accessibility trees (`UIAccessibility`, `AccessibilityNodeInfo`, ARIA).
- **Per-platform ad-hoc view models in TS/Swift/Kotlin/Dart:** Rejected because computing list ordinals, table coordinates, sweep-line decoration segments, unknown-block placeholders, and accessibility states five separate times guarantees cross-platform drift.

## Consequences

- **Positive:** `ravz-render` remains compact, synchronous, deterministic, `Send + Sync`, and 100% pure Rust `std`; platforms retain native text fidelity and IME behavior.
- **Negative:** Visual line motion and hit-testing must cross `GeometryPort` tagged with `RenderEpoch` rather than querying an in-process Rust glyph buffer.
- **Trade-offs:** Trades pixel-identical cross-OS line breaks (explicitly a non-goal in `S02`) for native IME, accessibility, and small binary size.

## When to Revisit

Immediately if physical-device execution of Spike `S-5` (iOS) or Spike `S-6` (Android) in Phase 08 reveals a mandatory text-input requirement that native platform text views cannot satisfy under Design B.

## Related Decisions & Docs

- [S02: Rendering Strategy Design B](../../../adr/S02-rendering-strategy-design-b.md)
- [ADR-R04: GeometryPort & FixedPx](ADR-R04-geometry-ports-and-fixed-px.md)
- [Phase 03 Specification](../specification.md)
