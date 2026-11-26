# ADR-E02: Localized `RollbackJournal` Over Full-Document Cloning

- **Status:** Accepted
- **Date:** 2026-11-05 (verified 2026-11-26)
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 02 — `crates/ravz-doc/src/kernel/journal.rs`, `crates/ravz-doc/src/kernel/executor/`

## Context

Every editor dispatch must be strictly all-or-nothing (`TX-001`): a failure on the 4th operation of a multi-step command or on pass 5 of an extension normalizer must leave `Document` and `EditorState` bit-for-bit unchanged. However, cloning the entire `Document.blocks` (`HashMap<BlockId, Block>`) and `ChildrenIndex` before every keystroke is `O(n)` in document size and violates constant-time per-keystroke latency on 50,000-block documents.

## Decision

1. **First-Touch Localized Journal:** `RollbackJournal` records pre-mutation snapshots of **only** first-touched `Block` entries, first-touched `ParentId` child vectors (including sibling `PositionKey`s when localized base-62 rebalancing fires), `DocumentMetadata`, and `deleted_block_ids` transitions.
2. **Targeted Post-Check (`TX-002`):** Run `Document::validate_targeted(touched_blocks, touched_parents)` (`O(touched)`) before commit; on any error, replay `RollbackJournal` in reverse order.
3. **Differential Oracle Proof:** Verify `TransactionExecutor` + `RollbackJournal` step-by-step against `FullCloneTxOracle` (which clones the entire `Document` and runs full `validate_document`) across 1,050 seeded PRNG sequences.

## Alternatives Considered

- **Full `Document::clone()` per transaction:** Rejected because cloning 50,000 blocks per keystroke adds multi-millisecond latency and megabytes of transient allocations.
- **Persistent structural-sharing HAMT (`im` crate):** Rejected because external crates are prohibited (`SYS-ADR-001`) and hand-rolled HAMTs add complexity and cache-miss overhead for normal lookups.

## Consequences

- **Positive:** Measured `InsertText` latency on 50,000 blocks is **`4.95 µs` median / `8.10 µs` p95** (identical to 1,000 blocks), with proven bit-identical rollback on failure (`phase2_hardening_tests.rs`).
- **Negative:** Every mutating primitive in `TransactionExecutor` must record its pre-state in `RollbackJournal` prior to mutating `Document`.
- **Trade-offs:** Slightly higher implementation care inside `kernel/executor/` in exchange for `O(ops_in_tx)` memory and latency at any document scale.

## When to Revisit

Only if a pure-`std` persistent B-tree/HAMT is benchmarked faster than `HashMap` + `RollbackJournal` for both random lookup and snapshot capture.

## Related Decisions & Docs

- [SYS-ADR-001](../../../adr/SYS-ADR-001-pure-rust-std-zero-external-deps.md)
- [ADR-D09: Pre-Validated Atomic Transforms](../../phase-01/adr/ADR-D09-prevalidated-atomic-model-transforms.md)
- [Phase 02 Operations & Testing](../operations-and-testing.md)
