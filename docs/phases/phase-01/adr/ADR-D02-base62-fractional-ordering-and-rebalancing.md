# ADR-D02: Base-62 Fractional `PositionKey` + Localized Sibling Rebalancing

- **Status:** Accepted
- **Date:** 2026-11-26
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 01 — `crates/ravz-doc/src/ordering/key.rs`, `crates/ravz-doc/src/model/document/positioning.rs`

## Context

In a normalized `HashMap<BlockId, Block>` store, sibling order cannot rely solely on `Vec` indices without rewriting every trailing sibling on prepend or middle insertion (`O(k)` writes per insert). Standard fractional indexing solves `O(1)` insertion, but naive fractional strings grow without bound under adversarial repeated prepends (e.g., inserting at index 0 two hundred times in a row), inflating payload size and risking memory/CPU exhaustion.

## Decision

1. **Base-62 ASCII Alphabet (`ORD-001`):** `PositionKey` uses strictly ordered ASCII bytes `0-9A-Za-z` (`'0' < '9' < 'A' < 'Z' < 'a' < 'z'`), non-empty, `<= MAX_POSITION_KEY_LEN` (`64` bytes).
2. **Initial & Non-Trailing-Zero Rule:** The first child receives `PositionKey::initial()` (`"V"`, midpoint digit `31`). Generated keys never end with `'0'`, guaranteeing theoretical subdivisibility between any two generated keys.
3. **Deterministic Tie-Breaking (`ORD-002`):** Siblings sort by `(block.position, block.id)` so even colliding keys from external imports yield a single total order.
4. **Localized Parent-Scoped Rebalancing (`ORD-003`):** Whenever `PositionKey::between(left, right)` returns `None` (key would exceed 64 bytes or external keys have no gap such as `"A"` and `"A0"`), `PositionKey::rebalance_keys(count)` assigns compact, evenly spaced keys to **only** that single parent's direct children.

## Alternatives Considered

- **Dense integer indices (`0, 1, 2, ...`):** Rejected because every prepend rewrites all `k` siblings and bloats transaction change sets and undo records.
- **Floating-point (`f64`) ordering:** Rejected because IEEE-754 mantissas exhaust precision after ~52 consecutive bisections and have cross-language formatting subtleties.
- **Unbounded fractional strings:** Rejected because adversarial prepend loops cause quadratic payload growth without a hard ceiling.

## Consequences

- **Positive:** `O(1)` typical sibling insert (`1.07 µs` at 10k blocks); 200 consecutive prepends + rebalance completes in `129–248 µs` and keeps keys compact (`1–3` bytes); only one parent's children are ever touched.
- **Negative:** A rebalance mutates `position` on all direct siblings under the affected parent and must be recorded in transaction rollback journals.
- **Trade-offs:** 64-byte cap bounds wire/memory overhead at the cost of occasional localized sibling rewrites under adversarial insertion patterns.

## When to Revisit

When future real-time multi-user collaboration requires sequence-CRDT causal ordering metadata (e.g., LSEQ / Fugue / RGA).

## Related Decisions & Docs

- [ADR-D01: Normalized Block Store](ADR-D01-normalized-block-store-and-derived-index.md)
- [ADR-D10: Naive Tree Oracle](ADR-D10-naive-tree-oracle-and-prng-shrinking.md)
- [Phase 01 Specification](../specification.md)
