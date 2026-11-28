# ADR-R02: Two-Channel Anchor-Addressed Patch Vocabulary, Economy Reset & Closure of `D06` Hash Gate

- **Status:** Accepted
- **Date:** 2026-11-28
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 03 — `crates/ravz-render/src/patch/`, `crates/ravz-render/src/session/`

## Context

`RenderSession` must convert `ravz-doc` `ChangeSet`s into minimal, deterministic, atomic updates without full-document scans on localized edits. In addition, Phase 01 (`ADR-D11` / `D06`) deferred deciding whether `ravz-doc` needed a per-block content hash to accelerate render tree dirty detection.

## Decision

1. **Two-Channel Anchor-Addressed Patch Vocabulary (`REN-004`):**
   - **Content channel (`PatchOp`):** 8 closed variants (`BlockInsert`, `BlockRemove`, `BlockMove`, `BlockRetag`, `BlockAttrs`, `TextEdit`, `TextRestyle`, `ContentReplace`). Sibling placement uses `SiblingAnchor::{FirstChild, AfterSibling(BlockId)}` — never array indices — so unmaterialized offscreen siblings never shift indices.
   - **Decoration channel (`DecorationPatchOp`):** 3 variants (`Set(ProjectedDecoration)`, `Clear { block_id, id }`, `ClearAll`) decoupling transient overlay churn from `BlockNode` allocations.
2. **Primary `ChangeSet` Path + LIS `diff_trees` Oracle/Fallback (`REN-005`):**
   - `RenderSession::update` compacts frame `ChangeSet`s (`CompactedChanges`, cancelling same-turn create+delete) and rebuilds only `dirty_self` (`touched ∪ dependency_closure`) plus ancestor spines.
   - `diff_trees` (`O(n log n)` patience-LIS sibling differ with `Arc::ptr_eq` fast skip) serves as continuous test oracle and structural fallback.
3. **Canonical-Byte Economy Reset (`should_emit_economy_reset`):** Emits `UpdateBody::Reset` (`ResetReason::EconomyRule`) when `patch_bytes >= reset_tree_bytes`, guarded by an exact `O(1)` lower-bound short-circuit (`patch_buf.len() < root_count * 160`) so localized edits never serialize the full tree.
4. **Closure of Phase 01 Per-Block Content Hash Gate (`D06`):** **Closed — NOT needed.** `ChangeSet` provides exact mutated block IDs and `Arc::ptr_eq` provides `O(1)` subtree identity; hashing blocks on every keystroke adds overhead with zero benefit.

## Alternatives Considered

- **Positional child array indices (`insertAt(index)`):** Rejected because partial-mirror windowing (`ADR-R03`) omits offscreen siblings, invalidating positional indices.
- **Full-tree diff on every update:** Rejected because scanning 100,000 nodes violates `O(1)` typing latency.
- **Per-block SHA-256 hashes in `ravz-doc`:** Rejected as redundant with `ChangeSet` + `Arc::ptr_eq`.

## Consequences

- **Positive:** Single-char typing at `100,000` blocks emits 1 `TextEdit` (`476 B`) in `4.24 µs` p50; `apply_patches` guarantees total atomic rollback on `PATCH_INVALID`.
- **Negative:** Consumers must maintain a `BlockId -> node` lookup to resolve `SiblingAnchor::AfterSibling(BlockId)`.
- **Trade-offs:** Slightly richer patch op union (`8` ops vs `3` generic tree ops) in exchange for surgical `TextEdit` / `TextRestyle` preservation of native platform text views and IME state.

## When to Revisit

If a future external-store import path mutates `Document` in bulk without producing `ChangeSet`s and requires sub-millisecond diffing without `ResetUpdate`.

## Related Decisions & Docs

- [ADR-D11: Fingerprints & Snapshots](../../phase-01/adr/ADR-D11-fingerprints-snapshots-recovery-and-persistence-port.md)
- [ADR-R07: Render Tree Memory & Arc Sharing](ADR-R07-render-tree-memory-and-arc-sharing.md)
- [Phase 03 Specification](../specification.md)
