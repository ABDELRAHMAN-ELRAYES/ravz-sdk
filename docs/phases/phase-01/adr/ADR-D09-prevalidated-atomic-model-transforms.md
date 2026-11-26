# ADR-D09: Pre-Validated All-or-Nothing Document Transformations

- **Status:** Accepted
- **Date:** 2026-03-01
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 01 — `crates/ravz-doc/src/model/document/`, `crates/ravz-doc/src/kernel/`

## Context

If a structural transformation (`insert_block`, `remove_block`, `move_block`, `split_block`, `merge_blocks`, `change_block_type`, `update_properties`, `update_block_content`) mutates `Document::blocks` or `ChildrenIndex` before checking every precondition (cycles, `MAX_NESTING_DEPTH`, retired IDs, UTF-8 boundaries, schema constraints), a mid-operation error leaves the document partially corrupted and breaks downstream editor state.

## Decision

1. **Single-Operation Pre-Validation:** Every direct `Document` transform validates all identity, parent existence, cycle, depth, UTF-8 boundary, URL, and `BlockRegistry` preconditions **before** mutating `blocks`, `children_index`, or `deleted_block_ids`.
2. **Multi-Operation Rollback Journal (`kernel/`):** `TransactionExecutor::execute` composes multi-operation `TransactionPlan`s with a localized rollback journal; if any step or post-transaction validation fails, every prior mutation is rolled back in reverse order so the document and its SHA-256 fingerprint remain bit-for-bit unchanged.

## Alternatives Considered

- **Clone the entire `Document` before every mutation:** Rejected because cloning a 50,000-block document on every keystroke or single edit is `O(n)` memory and latency, blowing past the `< 1 ms` transaction budget.
- **Best-effort partial mutation with post-hoc cleanup:** Rejected because partial failures leak inconsistent state to observers and complicate undo/redo invariants.

## Consequences

- **Positive:** Any failed single-step or multi-op transaction leaves `Document` and `compute_document_fingerprint(&doc)` byte-identical (`hardening_tests.rs` + 1,050 PRNG sequences), while keeping normal edits `O(1)` / localized.
- **Negative:** Every new operation primitive must implement both precondition checks and an exact rollback entry.
- **Trade-offs:** Slightly more discipline when adding new operations in exchange for zero-clone atomicity at 50k-block scale.

## When to Revisit

Only if an external structural-sharing persistent tree replaces `HashMap<BlockId, Block>` and makes whole-document snapshots `O(log n)` without a rollback journal.

## Related Decisions & Docs

- [ADR-D01: Normalized Block Store](ADR-D01-normalized-block-store-and-derived-index.md)
- [ADR-D10: Naive Tree Oracle](ADR-D10-naive-tree-oracle-and-prng-shrinking.md)
- [Phase 01 Specification](../specification.md)
