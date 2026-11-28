# ADR-R09: Separate Decoration/Selection Channels, `O(k log k)` Sweep-Line Merge & Lazy `fragments()`

- **Status:** Accepted
- **Date:** 2026-11-28
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 03 — `crates/ravz-render/src/tree/decorations.rs`, `crates/ravz-render/src/selection.rs`, `crates/ravz-editor/src/plugins/decorations.rs`

## Context

Search highlights, lint diagnostics, and remote collaboration cursors update at high frequency without mutating document content, while selection ownership belongs strictly to `ravz-editor` (`ownership.md`). Mixing transient overlays or selection into `BlockNode` runs destroys structural sharing.

## Decision

1. **Decoupled Update Channels:** `Update` separates `contentOps: Vec<PatchOp>`, `decorationOps: Vec<DecorationPatchOp>`, and `selection: Option<SelectionView>` (emitted only when changed).
2. **Clamping, Dropping & Priority Tie-Breaking (`REN-011`, `REN-022`):** `project_decorations` enforces set/per-block caps (`REN-022`), drops missing-block/inverted/mid-scalar/mid-atom decorations with `REN-011`, end-clamps `start < len < end` ranges with `REN-011`, and sorts per block by `(Reverse(priority), ascending DecorationId)`.
3. **`O(k log k)` Sweep-Line Partition (`segments_for_block`, `REN-023`):** Merges styled `Run`s and inline `ProjectedDecoration`s into non-overlapping `DecorationSegment`s in the host `OffsetUnit`, verified against `naive_per_scalar_segments`.
4. **Additive Widget Seam (`DecorationTarget::Widget`):** Added `DecorationTarget::Widget { block_id, offset, bias }` to `ravz-editor` (§22.4 seam) for zero-width remote carets and inline markers.
5. **Lazy `SelectionView::fragments()` (`REN-017`, `REN-028`):** Projects `Selection` into `SelectionView` with `CaretAffinity` and yields per-block `SelectionFragment`s lazily in pre-order without eager `Vec` allocation.

## Alternatives Considered

- **Splitting `BlockNode.content` runs directly for decorations/selection:** Rejected because clearing 10,000 search matches would force rebuilding 10,000 `BlockNode`s.
- **Eager `Vec<SelectionFragment>` on `SelectAll`:** Rejected because `100,000` selected blocks would allocate unnecessarily when a windowed renderer only inspects visible blocks.

## Consequences

- **Positive:** `0.41 µs` p50 selection-only updates (`0` content ops); `11.24 ms` p50 full projection + sweep-line merge across `10,000` search decorations.
- **Negative:** Platform text renderers merge `DecorationSegment`s (or call `segments_for_block`) at paint/span-construction time.
- **Trade-offs:** Keeps `BlockNode` 100% pure document+schema projection at the cost of a lightweight per-visible-block sweep-line pass when decorations are present.

## When to Revisit

If future inline widget decorations require multi-line block-flow height reservation outside `BlockMetricsReport`.

## Related Decisions & Docs

- [ADR-E01: Block-Addressed Selection](../../phase-02/adr/ADR-E01-block-addressed-selection.md)
- [ADR-E09: Transient Mapped Decorations](../../phase-02/adr/ADR-E09-transient-mapped-decorations.md)
- [Phase 03 Specification](../specification.md)
