# ADR-R05: `useSyncExternalStore` Per-Block Store & Frequency-Separated Overlays

- **Status:** Accepted (Phase 03)
- **Context:** Storing the full document in React state/Context forces entire subtrees to reconcile on every keystroke (`O(n)` React work).
- **Decision:** `EditorStore` indexes frozen `BlockSnapshot` objects in a `Map<BlockId, BlockSnapshot>`, notifies **only** subscribers of `inserted ∪ updated ∪ moved ∪ deleted` block IDs (`===` identity preserved everywhere else), and wires components via `useSyncExternalStore`. High-frequency toolbar/slash/drag overlays subscribe only to selection/toolbar/geometry buckets independently of block rows.
- **Consequences:** `tests/conformance/react-native/react_native_sdk.test.mjs` verifies exact `0` notifications on 999 untouched blocks when editing block `#500` of 1,000 (`RND-001`).
- **When to Revisit:** Never.
