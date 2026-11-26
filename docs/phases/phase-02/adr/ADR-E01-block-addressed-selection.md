# ADR-E01: Block-Addressed `TextPosition(BlockId, usize)`, Grapheme Snapping & Tracked Anchors

- **Status:** Accepted
- **Date:** 2026-11-05 (updated 2026-11-26)
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 02 — `crates/ravz-doc/src/kernel/selection.rs`, `crates/ravz-editor/src/selection/`

## Context

Global tree-flattened integer offsets (ProseMirror-style) shift on every edit in any preceding block, break under virtualized or partially mounted mobile block views, and couple selection coordinates to tree traversal. Furthermore, platform adapters (JS, Android, iOS, Flutter) report UTF-16 code-unit offsets that may land mid-grapheme cluster (e.g., inside Emoji ZWJ sequences or Arabic combining marks), while persistent UI features (search highlights, comments, composition spans) need handles that track edits automatically.

## Decision

1. **Block-Addressed Canonical Unit (`SEL-001`, `SEL-006`):** Represent every text coordinate as `TextPosition { block_id: BlockId, offset: usize }` (canonical UTF-8 byte offset inside that block), translated to/from UTF-16 at platform boundaries via Phase 01's zero-allocation converters. Non-text leaf blocks (`TextCapability::None`) use `Selection::Block(Vec<BlockId>)` (`SEL-CAPABILITY-INVALID` if addressed by text selection).
2. **Contiguous Sibling Rule (`SEL-003`):** `validate_contiguous_block_selection` requires `Selection::Block` IDs to exist, share one `ParentId`, and form a contiguous sibling slice (`SEL-NON-CONTIGUOUS-BLOCKS`).
3. **Grapheme Snapping (`SEL-002`):** `normalize_selection_grapheme` snaps mid-grapheme offsets in `SnapDirection::{Backward, Forward}` and emits `TelemetryEvent::SelectionRepaired`—exempting the active composing block during IME composition.
4. **Tracked `AnchorTable` (`MAX_ANCHORS = 4,096`):** `AnchorId` handles carry `Bias::{Before, After}`, map across every `PositionMap`, mark `deleted = true` when their span/block is removed, and enforce `EDT-LIMIT-EXCEEDED`.

## Alternatives Considered

- **Flattened document-wide integer positions:** Rejected because any edit at the top of a 50,000-block document shifts every subsequent position and breaks per-block React/native view binding.
- **Storing UTF-16 offsets inside `EditorState`:** Rejected because canonical `RichText` in `ravz-doc` is UTF-8; storing a second unit in core creates dual-coordinate conversion drift.

## Consequences

- **Positive:** Moving or editing one block never invalidates positions in untouched blocks; exact grapheme safety across ZWJ Emoji and Arabic tashkeel; `O(1)` per-block view binding.
- **Negative:** Cross-block `TextRange` operations must resolve endpoint order via pre-order traversal (`ordered_range_endpoints`).
- **Trade-offs:** Trades `O(blocks)` endpoint ordering on cross-block selections for `O(1)` single-block locality on the 99% typing path.

## When to Revisit

When adding `core.table` rectangular `Selection::Cell` support alongside `TextRange` and `Block`.

## Related Decisions & Docs

- [ADR-D05: Canonical UTF-8 RichText & Unicode Mapping](../../phase-01/adr/ADR-D05-canonical-utf8-richtext-and-unicode-mapping.md)
- [ADR-E02: Localized Rollback Journal](ADR-E02-localized-rollback-journal.md)
- [Phase 02 Specification](../specification.md)
