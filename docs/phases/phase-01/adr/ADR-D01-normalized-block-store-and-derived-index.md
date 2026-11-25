# ADR-D01: Normalized `HashMap<BlockId, Block>` + Child-Owned `parent_id`

- **Status:** Accepted
- **Phase:** Phase 01 (`crates/ravz-doc`)

## Context

Recursive `Vec<Block>` trees require O(n) block lookup by ID, complicate cross-parent subtree moves, and force ancestor cloning. Storing both parent-owned `child_ids` and child-owned `parent_id` as dual canonical fields risks pointer drift.

## Decision

Store all active blocks in `HashMap<BlockId, Block>` where each child owns `parent_id: ParentId` and `position: PositionKey`. Maintain `ChildrenIndex` (`HashMap<ParentId, Vec<BlockId>>`) strictly as a derived index deterministically rebuildable via `Document::rebuild_indexes()`.

## Consequences

- **Positive:** O(1) block lookup, O(1) child slice retrieval, localized edits, and zero bidirectional pointer drift (`STR-INDEX-PARITY`).
- **Negative:** Structural mutations must keep `ChildrenIndex` synchronized incrementally.

## When to Revisit

Never unless real-world profiling disproves flat-map locality.
