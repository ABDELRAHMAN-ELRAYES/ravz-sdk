# ADR-E04: `Clock`-Injected History Grouping, Memory Ceilings & Foreign-Origin Rebasing

- **Status:** Accepted
- **Date:** 2026-11-05 (updated 2026-11-26 with `HIS-003` foreign-origin rebasing)
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 02 — `crates/ravz-editor/src/history/{clock.rs, entry.rs, stack.rs, rebase.rs}`

## Context

Core domain crates forbid `std::time::{SystemTime, Instant}` (`AGENTS.md` Law 3), yet human typing expects contiguous characters typed within a short pause to undo as one word/phrase rather than character-by-character, and mobile heaps require strict history memory ceilings. Furthermore, when remote transactions (`TransactionOrigin::Remote`) land via `apply_remote`, pressing `Undo` must **never** reverse another peer's edits (`HIS-003`) or apply stale byte offsets.

## Decision

1. **Injected `Clock` Port (`HIS-001`):** `EditorEngine` takes `C: Clock` (`fn now_millis(&self) -> u64`). Contiguous same-block `Typing` or `DeletingBackward` commits within `DEFAULT_GROUP_WINDOW_MS = 500 ms` (PROVISIONAL) coalesce into the top `HistoryEntry`; pauses `> 500 ms`, cursor jumps, switching insert/delete, IME commits, input rules, and structural commands start a new group.
2. **Dual Depth & Byte Ceilings (`HIS-002`):** `HistoryStack` evicts oldest entries when exceeding `MAX_HISTORY_DEPTH = 200` groups or `DEFAULT_MAX_HISTORY_BYTES = 16 MiB` (PROVISIONAL), emitting `TelemetryEvent::HistoryTrimmed`.
3. **Foreign-Origin Rebasing (`HIS-003`):** Foreign transactions (`TransactionOrigin::Remote`) never enter `HistoryStack`. Instead, `rebase_history_stack` maps all retained `forward_ops`, `inverse_ops`, `selection_before`, and `selection_after` through the remote `PositionMap`, dropping operations whose targets were deleted by the remote change (`TelemetryEvent::PendingDropped`).

## Alternatives Considered

- **Reading `Instant::now()` inside `HistoryStack`:** Rejected because it breaks WASM/no-OS determinism and introduces flaky wall-clock tests.
- **Clearing the entire `HistoryStack` whenever a remote edit arrives:** Rejected because a remote edit in paragraph 1 would destroy the local user's undo history in paragraph 50.
- **Full operational transformation of concurrent unapplied edits inside `HistoryStack`:** Rejected as out of Phase 02 scope; mapping-based rebasing handles sequential server-ordered remote commits cleanly.

## Consequences

- **Positive:** 100% deterministic undo grouping in unit/PRNG tests, bounded mobile RAM usage, and guaranteed preservation of remote peer edits across local undo/redo (`phase2_hardening_tests.rs`).
- **Negative:** When a remote edit deletes the exact block or text span of a prior local edit, that local history step is dropped rather than resurrected.
- **Trade-offs:** Mapping-only rebasing is simple, sound, and `O(history_ops)` without embedding a full OT engine.

## When to Revisit

When tuning the `500 ms` grouping window from user telemetry or integrating a collaborative sync adapter in Phase 10.

## Related Decisions & Docs

- [ADR-E03: Captured-Prestate Invertible Operations](ADR-E03-captured-prestate-invertible-ops.md)
- [ADR-E13: LayoutQuery Port, Snapshots & Integration Seams](ADR-E13-layout-query-port-snapshots-and-seams.md)
- [Phase 02 Specification](../specification.md)
