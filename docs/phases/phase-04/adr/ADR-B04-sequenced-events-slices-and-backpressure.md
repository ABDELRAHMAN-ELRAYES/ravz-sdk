# ADR-B04: Gapless `(epoch, seq)` Event Stream, Slice-Flagged Store & Backpressure

- **Status:** Accepted (`2026-12-01`)
- **Owners:** Event Streaming & `@ravz/core` Store (`crates/ravz-api/src/events.rs`, `packages/core/src/`)
- **Implements:** `BND-003`, `BND-004`, `BND-005`, `BND-016`

## Context
Platform UIs need incremental `RenderTree` patches without re-rendering unchanged subtrees or re-evaluating unrelated UI selectors (e.g., toolbar bold button vs selection caret vs document tree). Meanwhile, background or unconsumed events must never grow unboundedly in memory if a host consumer stalls.

## Decision
1. **Gapless `(epoch, seq)` sequencing (`BND-003`):** `EventStreamManager` maintains a gapless boundary `epoch` (`1, 2, ...`, incremented only on full `snapshot` resets such as `create`, `load_document`, `replace_document`, or `query_snapshot`) and a per-epoch `seq` (`1, 2, ...` for each `snapshot` or `patch`). Any gap or out-of-order `seq` observed by a host triggers immediate `query_snapshot` resynchronization.
2. **Inline-first delivery + `SliceFlags` (`§8.3`, `§13.6`):** Synchronous `call` returns all events produced by that batch inline in `BatchResult.events` alongside boolean `SliceFlags` (`selection`, `capabilities`, `mode`, `history`, `composition`, `metadata`) and only the mutated `StateSlices`. `@ravz/core`'s `CoreStoreController` skips selector functions whose `SliceKey` bit did not change (proven in `W5′`: `0` document selector evaluations across `200` selection moves).
3. **Bounded pending queue, coalescing & `RESYNC_REQUIRED` (`BND-005`):** Unconsumed background events buffered for `drain` are capped by `maxPendingEvents` (`256`) and `maxPendingEventBytes` (`8 MiB`). Adjacent selection/patch bursts coalesce when safe; if byte or count limits are still exceeded, pending patches are dropped and replaced by a single `resync_required` event (`RESYNC_REQUIRED`), which `@ravz/core` heals via `resyncSnapshot()`.

## Consequences
- Applying `snapshot` + incremental `patch` events in `@ravz/core` yields a `RenderTree` identical to a fresh `query_snapshot` (`BND-004`).
- Memory per editor remains strictly bounded under event floods.

## When to Revisit
In Phase 10 when introducing high-frequency remote collaborator presence overlays.
