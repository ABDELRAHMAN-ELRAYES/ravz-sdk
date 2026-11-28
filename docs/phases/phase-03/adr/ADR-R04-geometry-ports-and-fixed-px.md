# ADR-R04: `GeometryPort`, `BlockMetricsCache` & `Q26.6` `FixedPx(i32)` Coordinate Contract

- **Status:** Accepted
- **Date:** 2026-11-28
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 03 — `crates/ravz-render/src/config.rs`, `crates/ravz-render/src/ports/{geometry.rs,measure.rs}`, `contracts/schemas/v1/render/geometry.schema.json`

## Context

Under Design B (`ADR-R01`), host platforms shape glyphs and wrap lines, while the SDK requires deterministic coordinates for hit-testing, caret rectangles, selection highlight boxes, scroll-into-view resolution, and block height caching. IEEE-754 floats in contracts introduce NaN/Inf hazards and cross-language serialization drift.

## Decision

1. **Signed `Q26.6` Fixed-Point Logical Pixels (`FixedPx(i32)`):** `FIXED_PX_SCALE = 64` subdivisions per density-independent pixel (`-33,554,432` to `+33,554,431.984375` px), serialized as exact `*64` integers (`x64`, `y64`, `width64`, `height64`).
2. **Epoch-Tagged Pull `GeometryPort` + Push `BlockMetricsCache` (`REN-018`):**
   - Pull queries (`hit_test`, `caret_rect`, `selection_rects`, `resolve_scroll_offset`, `line_boxes`, `measure_text`) carry `RenderEpoch` and `OffsetUnit`.
   - Mismatched epochs fail with `STALE_GEOMETRY` (`REN-018`); unmaterialized/unmeasured blocks return `GEOMETRY_UNAVAILABLE` (never fabricated zeros).
3. **Grapheme & Affinity Discipline (`REN-010`):** `HitTestResult::validate` rejects mid-scalar, mid-surrogate, and mid-grapheme offsets; `CaretAffinity::{Upstream, Downstream}` disambiguates soft-wrap line boundaries.
4. **Deterministic Test Double (`testing::FakeLayout`):** Monospace soft-wrapping, island-aware, BiDi/RTL-capable `GeometryPort` implementation gated behind `feature = "testing"`.

## Alternatives Considered

- **IEEE-754 `f64` coordinates:** Rejected due to cross-runtime JSON formatting drift, `-0.0` / `NaN` edge cases, and float-free contract rules (`ADR-R11`).
- **Whole integer pixels (`i32`):** Rejected due to sub-pixel precision loss on `2x`/`3x` Retina and fractional display scale factors.

## Consequences

- **Positive:** Bit-exact cross-platform geometry vectors (`render-geom-001`..`004`), checked arithmetic (`checked_add`/`checked_sub`), and clean async metric push support.
- **Negative:** Platform adapters must multiply/divide logical px by `64` at the port boundary.
- **Trade-offs:** Caps single-document height at `~33.5M` logical px (`> 1.6M` lines at `20 px`) in exchange for compact 32-bit integer layout.

## When to Revisit

Only if documents exceeding `33.5M` logical pixels in height require widening `FixedPx` to `i64` (`Q57.6`).

## Related Decisions & Docs

- [ADR-E13: LayoutQuery Port](../../phase-02/adr/ADR-E13-layout-query-port-snapshots-and-seams.md)
- [ADR-R11: Offset Units & Float-Free Contracts](ADR-R11-offset-units-32bit-and-float-free-contracts.md)
- [Phase 03 Specification](../specification.md)
