# ADR-E03: Captured-Prestate Invertible `Operation`s, `PositionMap` & Step-Map Verification

- **Status:** Accepted
- **Date:** 2026-11-05 (updated 2026-11-26)
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 02 — `crates/ravz-doc/src/ops/operation.rs`, `crates/ravz-doc/src/kernel/mapping.rs`, `crates/ravz-editor/src/selection/anchors.rs`

## Context

Forward operation arguments alone cannot invert destructive edits (`DeleteText`, `DeleteBlock` with nested children, `MergeBlocks`, `ChangeBlockType` with lifted children, or `ApplyMark` over partially formatted spans). Simultaneously, composite structural operations (`SplitBlock`, `MergeBlocks`) move text across `BlockId`s—if position mapping only saw primitive delete + insert steps, carets and anchors in the split tail would collapse to the split offset instead of riding into the new block.

## Decision

1. **Captured-Prestate Inverse Operations:** During execution, `TransactionExecutor` pairs each forward `Operation` with its exact lossless inverse in `ExecutedOp { forward, inverse }` (`DeletedSubtree`, `RestoreBlockState`, `ReplaceRichRange`, `SetBlockPlacement`). Redo operations that recreate previously undone blocks set `unretire_if_deleted: true` while normal inserts continue enforcing `ID-DUPLICATE-BLOCK`.
2. **Explicit Composite `PositionStep`s (`MAP-001`):** `PositionMap` records ordered `TextInsert`, `TextDelete`, `BlockSplit`, `BlockMerge`, and `BlockDelete` steps with `Bias::{Before, After}` semantics, verified against `MarkerPositionOracle`.
3. **Supplied Step-Map Consistency Verification (`MAP-INCONSISTENT-STEPMAP`):** `verify_supplied_step_map` validates any externally supplied `PositionMap` against `ChangeSet` touched/inserted/deleted block sets, rejecting forged or inconsistent step maps.

## Alternatives Considered

- **Storing full `Document` snapshots per undo entry:** Rejected because 200 undo entries on a 10,000-block document would consume hundreds of megabytes of RAM.
- **Deriving split/merge position mapping purely from primitive `DeleteText` + `InsertBlock`:** Rejected because primitive deltas lose the causal link that the tail text moved to `new_block_id`.

## Consequences

- **Positive:** Lossless multi-step undo/redo without snapshot memory bloat, exact cursor/anchor/decoration tracking across splits and merges, and deterministic rejection of forged step maps.
- **Negative:** Inverse operations for large subtree deletions retain the deleted `Block` structs in `HistoryStack` until evicted by `DEFAULT_MAX_HISTORY_BYTES` (`16 MiB`).
- **Trade-offs:** Explicit `RestoreBlockState` / `RestoreSubtree` variants enlarge the `Operation` enum in exchange for self-contained, serializable, replayable inverses.

## When to Revisit

When adding operational transformation or CRDT causal tombstones in an external collaboration layer.

## Related Decisions & Docs

- [ADR-E04: History Grouping, Ceilings & Foreign-Origin Rebasing](ADR-E04-clock-injected-history-grouping.md)
- [Phase 02 Specification](../specification.md)
