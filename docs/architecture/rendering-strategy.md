# Ravz SDK — Rendering Strategy (`ravz-render`)

> **Status:** **Implemented** in `crates/ravz-render` ([ADR-R01](../phases/phase-03/adr/ADR-R01-confirm-design-b-view-model-rendering.md)); viewport virtualization (`window/`) **Planned / Deferred** to Phases 06–08 with all 5 readiness invariants proven ([ADR-R03](../phases/phase-03/adr/ADR-R03-windowing-virtualization-gate.md)).

## 1. Confirmed Strategy: Design B with Native Islands

`ravz-render` is a pure, deterministic Rust `std` function from `EditorState` + `ChangeSet`s to inert, platform-neutral view-model data (`RenderTree`, `Update`, `PatchOp`, `DecorationPatchOp`, `SelectionView`, `Semantics`, `StyleRef`), paired with epoch-tagged `GeometryPort` and `BlockMetricsCache` boundaries.

```mermaid
flowchart LR
    Core["ravz-doc + ravz-editor (Canonical Authority - Implemented)"] -->|"RenderInput + ChangeSets"| Render["ravz-render (Platform-Neutral View Model - Implemented)"]
    Render -->|"Update (Epoch + Anchor PatchOps + DecorationOps + SelectionView)"| Host["Platform Renderers (ReferenceRenderer Implemented; Web/Mobile Planned P6-P9)"]
    Host -. "BlockMetricsReport + GeometryPort (Q26.6 FixedPx, RenderEpoch)" .-> Render
```

## 2. Core Rendering Laws

1. **Disposable Projection (`REN-005`):** Rebuilding via `build_full` always produces canonical bytes identical to incremental `RenderSession::update` patches applied to `ReferenceRenderer`.
2. **Describe What to Show, Never How to Draw (`ADR-R01`):** Zero shaping, font, line-breaking, BiDi reordering, DOM, canvas, or GPU crates (`checkNoGraphicsOrShapingDeps`).
3. **Capability Independence (`ADR-R06`):** `PlatformCapabilities` never alters `RenderTree` or `Update`; `IslandFallback` resolution happens strictly inside the consumer.
4. **Separate Channels & `O(1)` Hot Path (`ADR-R02`, `ADR-R07`, `ADR-R09`):** Content `PatchOp`s, `DecorationPatchOp`s, and `SelectionView` travel on separate channels; staged in-place commits achieve `4.24 µs` p50 typing at `100,000` blocks (`99.9975%` `Arc<BlockNode>` sharing).
5. **Float-Free `Q26.6` Contracts (`ADR-R04`, `ADR-R11`):** All geometry and token dimensions use `FixedPx(i32)` (`1/64` logical px) tagged with `RenderEpoch` and `OffsetUnit` (`utf8`, `utf16`, `scalar`).

## 3. Detailed Phase 03 Package

- [Phase 03 Architecture & Subsystem Inventory](../phases/phase-03/README.md)
- [Phase 03 Normative Specification & Platform-Renderer Contract](../phases/phase-03/specification.md)
- [Phase 03 Operations, Limits, Conformance & Benchmarks](../phases/phase-03/operations-and-testing.md)
- [Phase 03 ADRs (`ADR-R01`–`R12`)](../phases/phase-03/adr/README.md)
