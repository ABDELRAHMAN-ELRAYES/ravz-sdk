# ADR-E12: Granular `ChangeSet`, Topic-Filtered `ChangeSubscriber` & Non-Reentrant `DeferredCommandQueue`

- **Status:** Accepted
- **Date:** 2026-11-05 (updated 2026-11-26 with `DeferredCommandQueue` & `RecentChangeLog`)
- **Owners:** Ravz Core Engine Team
- **Scope:** Phase 02 — `crates/ravz-doc/src/kernel/changeset.rs`, `crates/ravz-editor/src/dispatch/subscribers.rs`, `crates/ravz-editor/src/state/snapshot.rs`

## Context

Re-rendering or serializing an entire 10,000-block document on every keystroke breaks 60/120 FPS mobile budgets, and pointer-equality checks cannot cross C-ABI / WASM / JSI boundaries. Additionally, subscribers that trigger follow-up commands synchronously during `on_change` risk re-entrant `&mut EditorEngine` aliasing or unbounded recursion.

## Decision

1. **Granular `ChangeSet`:** Every commit emits disjoint sorted `inserted_blocks`, `updated_blocks`, `deleted_blocks`, `moved_blocks`, `affected_parents`, `revision`, `kind`, `origin`, and boolean state flags (`selection_changed`, `active_marks_changed`, `history_changed`, `composition_changed`). Failed dispatches emit **zero** notifications.
2. **Topic Filtering & Non-Reentrant Deferred Queue:** `ChangeSubscriber` filters via `SubscriberTopics` and may optionally implement `on_change_with_defer(&mut self, cs, defer_queue)` to enqueue follow-up `Command`s (`DEFAULT_MAX_DEFERRED_COMMANDS = 64`, overflow emits `TelemetryEvent::SubscriberDeferredOverflow`) executed in FIFO order **after** the current notification round finishes.
3. **Boundary-Friendly `RecentChangeLog` (`changes_since`):** Retains up to `DEFAULT_MAX_CHANGE_LOG = 256` commits so late or cross-FFI consumers can query `changes_since(rev)` without pointer identity, returning `EDT-RESYNC-REQUIRED` when evicted or after `replace_document`.

## Alternatives Considered

- **Full-document diffing in UI layers on every commit:** Rejected because `O(blocks)` diffing violates mobile frame budgets.
- **Passing `&mut EditorEngine` into subscriber callbacks:** Rejected because Rust's borrow rules prevent re-entrant mutable aliasing and re-entrant dispatch breaks notification ordering.

## Consequences

- **Positive:** `0` unaffected block re-renders on localized edits (verified in React Native `EditorStore`), safe non-reentrant follow-up commands, and clean cross-FFI resync semantics.
- **Negative:** Subscribers must handle `EDT-RESYNC-REQUIRED` by capturing a fresh `EditorSnapshot`.
- **Trade-offs:** Small bounded ring buffer (`256` entries) trades negligible RAM for reliable cross-boundary incremental sync.

## When to Revisit

When adding binary FFI framing or per-block change stamps if `RecentChangeLog` memory/lookup ever shows up in profiling.

## Related Decisions & Docs

- [SYS-ADR-004: Incremental FFI Deltas](../../../adr/SYS-ADR-004-incremental-ffi-deltas.md)
- [ADR-E13: LayoutQuery Port, Snapshots & Integration Seams](ADR-E13-layout-query-port-snapshots-and-seams.md)
- [Phase 02 Specification](../specification.md)
