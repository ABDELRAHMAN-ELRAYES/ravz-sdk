# ADR-E03: Captured-Prestate Invertible `Operation`s

- **Status:** Accepted
- **Phase:** Phase 02 (`crates/ravz-doc/src/kernel`, `crates/ravz-editor/src/history`)

## Context

Forward arguments alone cannot invert destructive mutations (`DeleteText`, `DeleteBlock`, `ApplyMark` over partial marks, `ChangeBlockType`), and redo after undo must reinstate the exact `BlockId` that was temporarily retired.

## Decision

Every executed operation captures exact minimal pre-state (`DeletedSubtree`, removed `RichText` slices, prior `PropertyMap`s, prior `(ParentId, PositionKey)`) into `ExecutedOp { forward, inverse }`. Forward `Redo` ops for block creation (`InsertPositionedBlock`, `SplitBlock`) set `unretire_if_deleted: true` while new forward edits continue enforcing `ID-DUPLICATE-BLOCK`.

## Consequences

- **Positive:** Lossless undo/redo across marks, nested subtrees, and split/merge cycles without full document snapshots.
- **Negative:** `HistoryEntry` tracks approximate payload bytes to bound memory (`HIS-003`).

## When to Revisit

When adding multi-user operational transformation / CRDT rebasing.
