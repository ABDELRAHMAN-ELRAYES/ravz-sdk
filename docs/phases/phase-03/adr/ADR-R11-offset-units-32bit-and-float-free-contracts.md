# ADR-R11: Multi-Unit Host Offsets (`Utf8`/`Utf16`/`Scalar`), 32-Bit Width Parity & Float-Free Contracts

- **Status:** Accepted
- **Date:** 2026-11-28
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 03 — `crates/ravz-render/src/config.rs`, `contracts/schemas/v1/render/`, `tools/vectors/verify-vectors.mjs`

## Context

`ravz-doc` uses canonical UTF-8 byte offsets, whereas Web DOM / JS, Apple `UITextView` / `NSString`, Android `Spannable`, and Dart/Flutter index text by UTF-16 code units. Additionally, `wasm32` uses 32-bit `usize`, and IEEE-754 floats serialize inconsistently across languages.

## Decision

1. **Explicit Session `OffsetUnit::{Utf8, Utf16, Scalar}` (`REN-010`):** Declared on `RenderConfig` (default `Utf16`) and echoed on `RenderTree.context`, `Update`, `PatchOp::{TextEdit, TextRestyle}`, `ProjectedDecoration`, `SelectionFragment`, and `GeometryPort` queries. Mid-scalar and mid-surrogate offsets fail cleanly with `REN-010`.
2. **Fixed-Width Integer Wire Fields (`u32` / `i32` / `u64`):** `usize` never appears in public render structs or schemas, guaranteeing identical behavior across 64-bit native and 32-bit `wasm32` targets.
3. **Zero Floats in Render Contracts:** All 9 schemas in `contracts/schemas/v1/render/` ban floating-point fields (`FixedPx(i32)` for lengths, `{ num, den }` for aspect ratios); `tools/vectors/verify-vectors.mjs` rejects any `.` or `e`/`E` JSON number token across `contracts/vectors/render/**`.

## Alternatives Considered

- **UTF-8-only render patches:** Rejected because forcing 5 UI adapters to re-implement surrogate-pair and `U+FFFC` inline-atom offset conversion invites off-by-one selection/IME bugs.
- **`usize` offsets in Rust structs:** Rejected due to 32-bit vs 64-bit overflow behavioral divergence.

## Consequences

- **Positive:** Native UTF-16 consumption on Web/iOS/Android/Flutter with zero per-platform Unicode table duplication; exact JSON reproducibility.
- **Negative:** Native 32-bit Rust target compilation (`i686`/`armv7`) remains a CI toolchain action item (`R-15`) because this Linux host lacks 32-bit stdlib packages.
- **Trade-offs:** Performs `O(block_len)` UTF-8 ↔ UTF-16 boundary conversion on touched blocks only (`0` cost on untouched blocks).

## When to Revisit

Never expected within `RenderLimits` (`max_update_bytes <= 128 MiB`, well below `u32::MAX`).

## Related Decisions & Docs

- [ADR-D05: Canonical UTF-8 RichText & Unicode Mapping](../../phase-01/adr/ADR-D05-canonical-utf8-richtext-and-unicode-mapping.md)
- [ADR-R04: FixedPx Q26.6 Coordinates](ADR-R04-geometry-ports-and-fixed-px.md)
- [contracts/schemas/v1/render/](../../../../contracts/schemas/v1/render/)
