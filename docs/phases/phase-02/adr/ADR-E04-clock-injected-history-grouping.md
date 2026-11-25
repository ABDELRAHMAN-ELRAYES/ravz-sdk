# ADR-E04: `Clock`-Injected History Grouping & Memory Ceiling

- **Status:** Accepted
- **Phase:** Phase 02 (`crates/ravz-editor/src/history`)

## Context

Pure `core/*` domain crates forbid `SystemTime` / `Instant` globals, yet contiguous typing needs time-window grouping and bounded RAM on mobile devices.

## Decision

Inject `pub trait Clock { fn now_millis(&self) -> u64; }` into `EditorEngine` (with `MockClock` in `test-kit`), coalesce contiguous same-block typing/deletion within `500 ms`, and bound `HistoryStack` to `MAX_HISTORY_DEPTH = 200` and `DEFAULT_MAX_HISTORY_BYTES = 16 MiB` via oldest-first eviction.

## Consequences

- **Positive:** 100% deterministic undo grouping in tests and bounded mobile heap consumption.
- **Negative:** Platform adapters must supply a monotonic millisecond `Clock` in Part 3.

## When to Revisit

When tuning UX coalescing windows from user feedback.
