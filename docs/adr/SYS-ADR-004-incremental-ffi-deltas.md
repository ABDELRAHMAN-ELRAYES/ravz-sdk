# SYS-ADR-004: Localized Incremental Deltas Across Platform Boundaries

- **Status:** Accepted
- **Scope:** System-Wide (`crates/*`, `bindings/ffi`, `packages/*`)

## Context

Cloning or serializing a 10,000–50,000-block document on every keystroke blows past mobile latency budgets (`p95 < 10 ms` core transaction, `p95 < 50 ms` typing-to-render, `0` unaffected block re-renders).

## Decision

Design Pillar 1 around flat O(1) `BlockId`-addressed records (`HashMap<BlockId, Block>`) and localized sibling ordering (`PositionKey`) so Pillar 2 and Pillar 3 exchange compact intents inward and targeted `ChangeSet` block deltas outward.

## Consequences

- **Positive:** Per-keystroke mutations touch only affected blocks and parents; unaffected UI block components keep referential identity.
- **Negative:** Requires maintaining derived `children_by_parent` parity (`STR-INDEX-PARITY`).

## When to Revisit

Only if zero-copy shared-memory snapshots are introduced alongside delta notifications.
