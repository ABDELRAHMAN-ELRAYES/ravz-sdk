# R01 — Confirmation of Design B (Platform-Neutral View-Model Rendering)

- **Status:** Accepted with unproven assumptions (Web WASM and React Native JSI host paths verified; physical iOS `UITextView` and Android OEM IME runs pending spikes S-5 and S-6)
- **Date Verified:** 2026-11-27
- **Decides:** Phase 3 escalation gate — confirm Design B (Rust emits a platform-neutral render tree and incremental patches; each platform draws and handles input with its native text stack) with native islands, vs overturning in favor of Design A (SDK-owned text shaping, line breaking, BiDi reordering, and canvas/GPU painting).

## Context

Phase 3 builds `ravz-render`, the platform-neutral rendering engine between `ravz-editor` (Phase 2) and the public facade/platform adapters (Phases 4, 6–9). Before constructing the render tree and patch protocol, Sub-Phase 3.1 requires auditing Phase 0 ADR S02 and spike results S-1 through S-8 to confirm that Design B satisfies all required platform capabilities without an unresolvable blocker.

## Decision

Confirm **Design B** with **native islands** (`ViewClass::Island`). `ravz-render` emits a deterministic, inert, platform-neutral `RenderTree`, incremental `Update` patches, `SelectionView` projections, `Decoration` projections, derived `Semantics`, and style-role/token references, while defining `GeometryPort` and `BlockMetricsReport` interfaces implemented by host platforms. `ravz-render` contains zero shaping, font, line-breaking, BiDi reordering, DOM, canvas, or GPU dependencies.

### Permitted Cross-Platform Differences (Normative)

Platforms implementing the renderer conformance contract must match the `ReferenceRenderer` canonical projection **except** for these explicitly permitted differences:
1. Line-wrapping break positions and pixel geometry (`FixedPx` heights and line boxes follow platform typography).
2. Font family fallback selection, sub-pixel glyph hinting, and glyph metrics.
3. Visual glyph shapes or localized numeral glyphs rendered for list `Marker` descriptors (the logical `Marker` descriptor `{ family, style, ordinal, depth }` itself must match identically).
4. Native OS selection handles, magnifier loupes, and caret blink/drawing styles.
5. Platform-specific focus rings, hover highlights, and native scroll physics.

All structural order, text scalars and lengths, canonical runs, attributes, style roles, decoration spans, selection views, accessibility semantics, and island/placeholder fallbacks must match 100%.

## Alternatives Considered

- **Design A (SDK-Owned Layout & Canvas/GPU Painting via HarfBuzz/Rustybuzz + Skia/wgpu):** Rejected.
  1. Violates `SYS-ADR-001` (zero external Rust dependencies) or requires maintaining multi-megabyte shaping, UAX #9 BiDi, UAX #14 line-breaking, and font-enumeration engines in pure `std`.
  2. Spike S-7 (`docs/phases/phase-00/spike-results.md`) shows Design A adds >1–3 MiB binary bloat (exceeding the 400 KiB gzipped WASM provisional budget) and breaks native OS autocorrect, dictation, spellcheck underlines, mobile selection handles, and native screen-reader trees (`UIAccessibility`, `AccessibilityNodeInfo`, ARIA).
- **Per-Platform Divergent View Models:** Rejected. Computing list ordinals, table coordinates, decoration segments, unknown-block placeholders, and accessibility semantics five separate times in TypeScript, Swift, Kotlin, and Dart guarantees behavioral drift.

## Evidence

- **ADR S02 (`docs/adr/S02-rendering-strategy-design-b.md`):** Accepted Design B (`2026-11-26`).
- **Spike S-1 (`docs/phases/phase-00/spike-results.md`):** WASM boundary single-character patch `W4` at 1,000 blocks achieves `0.024 ms` p50 / `0.051 ms` p95 (`331.6 KiB` gzipped WASM).
- **Spike S-3 (`docs/phases/phase-00/spike-results.md`):** Host C++17 JSI + C-ABI achieves `0` leaks across 1,000 lifecycles + 10,000 dispatches and `13.97 µs` p95 at 50,000 blocks.
- **Spike S-7 & S-8 (`docs/phases/phase-00/spike-results.md`):** Feature-gap matrix confirms native text stacks cover shaping, BiDi, IME, handles, and screen readers; web `beforeinput` + composition lock (`INP-002`) works across Chromium, Firefox, and Safari (verified as of `2026-11-26`).
- **Unproven Assumptions Carried Forward:** Spikes S-5 (physical iOS `UITextView` IME) and S-6 (physical Android OEM keyboard IME) were not executed on Linux host hardware (`R-01` in `docs/risk-register.md`).

## Consequences

- `ravz-render` stays small, deterministic, synchronous, and 100% pure Rust `std`.
- Geometry queries (`hit_test`, `caret_rect`, `selection_rects`, `BlockMetricsReport`) cross an explicit epoch-tagged port boundary (`ADR R04`) rather than reading an internal Rust glyph layout cache.
- Phases 6–9 platform adapters must implement projection extraction (`extractProjection()`) to pass the `render` conformance vectors.

## When to Revisit

- Immediately if physical-device execution of Spike S-5 (iOS) or Spike S-6 (Android) in Phase 8 demonstrates a `must` requirement from the 17-row text-input checklist that no native platform text view can satisfy under Design B.
