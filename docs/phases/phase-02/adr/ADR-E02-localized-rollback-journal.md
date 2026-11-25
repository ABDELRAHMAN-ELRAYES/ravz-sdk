# ADR-E02: Localized `RollbackJournal` Over Full-Document Cloning

- **Status:** Accepted
- **Phase:** Phase 02 (`crates/ravz-doc/src/kernel`, `crates/ravz-doc`)

## Context

Cloning `Document.blocks` (`HashMap<BlockId, Block>`) and `ChildrenIndex` on every keystroke scales `O(n)` with document size and threatens the `< 10 ms` local transaction budget on 50,000-block documents.

## Decision

Record only first-touch `Block` slots, `ParentId` child lists (including direct siblings if a base-62 rebalance fires), and `deleted_block_ids` flags inside `RollbackJournal`, paired with `Document::validate_targeted()` (`O(touched)`). Verify parity against `FullCloneTxOracle` across 1,050 PRNG seeds.

## Consequences

- **Positive:** Measured `InsertText` p95 stays **`18.27 µs`** at 50,000 blocks—independent of document size—while rolling back bit-for-bit on any failure.
- **Negative:** Every mutating branch in `TransactionExecutor` must snapshot touched slots before mutation.

## When to Revisit

Only if persistent structural-sharing HAMT maps are adopted and benchmarked faster.
