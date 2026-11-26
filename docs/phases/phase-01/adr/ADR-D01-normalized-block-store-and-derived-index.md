# ADR-D01: Normalized `HashMap<BlockId, Block>` + Child-Owned `parent_id`

- **Status:** Accepted
- **Date:** 2026-11-26
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 01 — `crates/ravz-doc/src/model/document/`, `crates/ravz-doc/src/model/index.rs`

## Context

Block documents require constant-time lookup by `BlockId` (for selections, transactions, and FFI patches), fast subtree moves across arbitrary parents, and deterministic validation without structural drift.

A naive recursive tree (`struct Block { children: Vec<Block> }`) forces `O(n)` searches by ID, requires cloning or mutably re-borrowing ancestor chains on every edit, and makes cross-parent moves error-prone. Conversely, storing both parent-owned `child_ids: Vec<BlockId>` and child-owned `parent_id: ParentId` as dual canonical fields introduces bidirectional pointer drift whenever a mutation updates one side without the other.

## Decision

1. **Single Containment Authority:** `Document::blocks` (`HashMap<BlockId, Block>`) is the sole canonical owner of block existence, `parent_id: ParentId`, and `position: PositionKey`.
2. **Derived Hierarchy Index:** `Document::children_index` (`ChildrenIndex`, backed by `HashMap<ParentId, Vec<BlockId>>`) is strictly derived and sorted by `(PositionKey, BlockId)`. It is deterministically rebuildable at any time via `Document::rebuild_indexes()`.
3. **Invariant Enforcement:** `validate_document` checks `STR-INDEX-PARITY` (derived index matches canonical `blocks`), `STR-MISSING-PARENT`, `STR-CYCLE-DETECTED`, and `STR-MAX-DEPTH` (`MAX_NESTING_DEPTH = 32`).

## Alternatives Considered

- **Nested recursive `Vec<Block>` tree:** Rejected because ID lookup is `O(n)`, Rust borrow-checker ergonomics degrade for multi-block moves/merges, and JSON serialization cannot cheaply enforce flat block-count ceilings before allocating deep trees.
- **Dual canonical parent + child pointers:** Rejected because every structural edit must maintain two sources of truth, creating a permanent class of desynchronization bugs.
- **Arena / generational index (`slotmap`):** Rejected because external crates are prohibited (`SYS-ADR-001`) and stable 128-bit `BlockId`s must survive serialization/deserialization across sessions.

## Consequences

- **Positive:** `O(1)` block lookup (`202 ns` at 50k blocks), `O(1)` direct-children slice retrieval (`77 ns` at 50k blocks), localized subtree moves without cloning ancestors, and zero bidirectional pointer drift.
- **Negative:** Every structural mutation must keep `ChildrenIndex` synchronized incrementally (guarded by `STR-INDEX-PARITY` tests and the 1,050-seed PRNG oracle).
- **Trade-offs:** Trades slightly higher per-block hash overhead for predictable `O(1)` random access and simple serialization.

## When to Revisit

Only if profiling on real-world documents disproves flat `HashMap` locality or requires a persistent structural-sharing HAMT for multi-version branching.

## Related Decisions & Docs

- [SYS-ADR-001](../../../adr/SYS-ADR-001-pure-rust-std-zero-external-deps.md)
- [ADR-D02: Base-62 Fractional Ordering](ADR-D02-base62-fractional-ordering-and-rebalancing.md)
- [Phase 01 Architecture](../README.md) | [Phase 01 Specification](../specification.md)
