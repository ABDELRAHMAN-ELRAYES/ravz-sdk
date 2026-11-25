# ADR-D02: Base-62 Fractional `PositionKey` + Localized Sibling Rebalancing

- **Status:** Accepted
- **Phase:** Phase 01 (`crates/ravz-doc/src/ordering.rs`)

## Context

Integer sibling indices require rewriting every subsequent sibling on prepend/insert. Unbounded fractional keys can grow arbitrarily long under adversarial consecutive prepends.

## Decision

Use base-62 ASCII (`0-9A-Za-z`, `<= 64` bytes) `PositionKey`s that never end in `'0'`, break ties deterministically via `(PositionKey, BlockId)`, and trigger a **parent-scoped rebalance** (`rebalance_children(parent)`) whenever a midpoint/prepend would exceed `MAX_POSITION_KEY_LEN` (`64` bytes) or exhaust gap space.

## Consequences

- **Positive:** O(1) typical sibling insert; adversarial prepend bursts rebalance only the affected parent's direct children into compact 1–3 byte keys.
- **Negative:** Rebalancing updates sibling `PositionKey`s under that single parent.

## When to Revisit

When future real-time collaboration requires sequence-CRDT causal ordering metadata.
